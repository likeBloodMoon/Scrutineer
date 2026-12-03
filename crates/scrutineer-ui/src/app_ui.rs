use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Id, Key, Layout, Margin, Modifiers, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2,
};
use scrutineer_content::{
    Car, CarSort, FacetCounts, ParsedQuery, SearchEngine, SourceKind, Track, TrackFilter,
    TrackSort, autocomplete_query, build_auto_brand_map, build_car_brands, evaluate_car_query,
};

use crate::components::{
    ButtonVariant, StatusKind, button, callout, debug_hud, empty_state, error_state, filter_chip,
    paint_focus_ring, search_bar, sidebar_nav_item, skeleton_card, status_badge, status_bar,
};
use crate::filters::{
    BrandPickerEvent, BrandPickerState, facet_chip, show_active_filter_chips,
    show_brand_picker_popover, show_extended_filters,
};
use crate::fonts::semibold_family;
use crate::gamepad::{GamepadInput, NavAction};
use crate::i18n::{Locale, tr, trf};
use crate::theme::{Motion, Palette, Radius, Spacing, ThemeMode, TypeScale, apply_theme};
use scrutineer_launch::{DriveOutcome, DriveRequest, GameFeatures, WeatherPreset};

mod drive;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Section {
    Drive,
    #[default]
    Library,
    Online,
    Mods,
    Evo,
    Settings,
}

impl Section {
    pub const ALL: [Self; 6] = [
        Self::Drive,
        Self::Library,
        Self::Online,
        Self::Mods,
        Self::Evo,
        Self::Settings,
    ];

    fn index(self) -> usize {
        match self {
            Self::Drive => 0,
            Self::Library => 1,
            Self::Online => 2,
            Self::Mods => 3,
            Self::Evo => 4,
            Self::Settings => 5,
        }
    }

    fn from_index(i: usize) -> Self {
        Self::ALL[i % Self::ALL.len()]
    }

    fn msg_id(self) -> &'static str {
        match self {
            Self::Drive => "nav-drive",
            Self::Library => "nav-library",
            Self::Online => "nav-online",
            Self::Mods => "nav-mods",
            Self::Evo => "nav-evo",
            Self::Settings => "nav-settings",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum LibraryTab {
    #[default]
    Cars,
    Tracks,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Grid,
    List,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum SourceFilter {
    #[default]
    All,
    Official,
    Mod,
}

/// Commands emitted by the pure UI layer for `apps/desktop` to execute off the UI thread.
#[derive(Debug, Clone)]
pub enum UiAction {
    ConfirmFirstRun,
    SetAcPath(String),
    Rescan,
    OpenFolder(PathBuf),
    CopyText(String),
    ToggleFavoriteCar(String),
    ToggleFavoriteTrack(String),
    SetDetailPanelWidth(f32),
    SetBrandAlias {
        key: String,
        display_name: String,
    },
    PinSmartList {
        name: String,
        query: String,
    },
    RemoveSmartList(usize),
    /// Appearance / language settings changed and should be persisted.
    SetPreferences(Preferences),
    /// Write `race.ini` and start Assetto Corsa with this session.
    StartDrive(Box<DriveRequest>),
}

/// State of the Quick Drive game process, owned by the host.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum DriveStatus {
    #[default]
    Idle,
    Running,
    Finished(DriveOutcome),
    /// `key` is an i18n message ID; `detail` is untranslated technical detail (e.g. an OS error).
    Failed {
        key: &'static str,
        detail: Option<String>,
    },
}

/// User-facing appearance and language settings, persisted by `apps/desktop`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preferences {
    pub theme_mode: ThemeMode,
    pub ui_scale: f32,
    pub reduce_motion: bool,
    pub locale: Locale,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
            ui_scale: 1.0,
            reduce_motion: false,
            locale: Locale::En,
        }
    }
}

/// Read-only snapshot passed from `apps/desktop` (`scrutineer-core`) into `scrutineer-ui`.
pub struct UiSnapshot<'a> {
    /// Bumped by the host whenever `cars` / `tracks` are replaced (e.g. after a rescan).
    pub data_generation: u64,
    /// Bumped by the host whenever favourites or brand aliases change.
    pub state_generation: u64,
    pub first_run_complete: bool,
    pub detected_ac_dir: Option<&'a Path>,
    pub detected_docs_dir: Option<&'a Path>,
    /// Message ID (see `i18n::tr`) describing why the chosen AC folder was rejected.
    pub path_error: Option<&'static str>,
    pub scanning: bool,
    pub last_elapsed: Option<Duration>,
    pub platform_label: &'a str,
    pub cars: &'a [Car],
    pub tracks: &'a [Track],
    pub warnings: &'a [String],
    pub favorite_cars: &'a HashSet<String>,
    pub favorite_tracks: &'a HashSet<String>,
    pub thumb_cache_mb: f32,
    pub active_jobs: usize,
    pub detail_panel_width: Option<f32>,
    pub brand_aliases: &'a HashMap<String, String>,
    pub smart_lists: &'a [(String, String)],
    pub drive_status: &'a DriveStatus,
    /// Installed weather presets (`content/weather`).
    pub weathers: &'a [WeatherPreset],
    /// Custom Shaders Patch / Pure capabilities of the installed game.
    pub features: GameFeatures,
    /// Car and track IDs used in Quick Drive, most recent first.
    pub recent_cars: &'a [String],
    pub recent_tracks: &'a [String],
    /// The last session started, for "Drive again".
    pub last_drive: Option<&'a DriveRequest>,
    /// Driver name / nationality to use (from the player's existing `race.ini`).
    pub driver_name: &'a str,
    pub nationality: &'a str,
}

/// Pure UI state machine — performs zero disk or network I/O.
pub struct ScrutineerUi {
    pub theme_mode: ThemeMode,
    pub ui_scale: f32,
    pub reduce_motion: bool,
    pub locale: Locale,
    pub section: Section,
    pub library_tab: LibraryTab,
    pub view_mode: ViewMode,

    pub first_run_path_input: String,
    pub show_first_run_picker: bool,
    pub settings_path_input: String,

    pub query: String,
    pub parsed_query: ParsedQuery,
    pub selected_country: Option<String>,
    pub source_filter: SourceFilter,
    pub favorites_only: bool,
    pub car_sort: CarSort,
    pub track_sort: TrackSort,
    pub brand_picker: BrandPickerState,
    brand_picker_anchor: Pos2,
    pub show_more_filters: bool,

    car_brands: Vec<(String, String)>,
    pub facets: FacetCounts,
    countries: Vec<String>,
    search: SearchEngine,
    filtered_cars: Vec<usize>,
    filtered_tracks: Vec<usize>,
    filters_dirty: bool,
    last_data_generation: Option<u64>,
    last_state_generation: Option<u64>,
    /// IDs of the selected car/track, so selection survives rescans that reorder the library.
    selected_car_id: Option<String>,
    selected_track_id: Option<String>,
    synced_selection: (Option<usize>, Option<usize>),
    scroll_to_focus: bool,
    last_scroll_offset: f32,
    last_view_height: f32,
    cmd_cache_query: Option<String>,
    cmd_car_hits: Vec<usize>,
    cmd_track_hits: Vec<usize>,
    /// Quick Drive form; seeded from the last session or the current selection.
    pub drive_form: DriveRequest,
    drive_form_seeded: bool,
    drive_ui: drive::DriveUiState,

    pub selected_car: Option<usize>,
    pub selected_skin: usize,
    pub show_all_skins: bool,
    pub expand_description: bool,
    pub selected_track: Option<usize>,
    pub selected_layout: usize,
    pub multi_selected_cars: HashSet<usize>,
    pub focused_pos: usize,
    last_cols: usize,
    last_detail_width: f32,

    pub show_warnings: bool,
    pub show_cmd_palette: bool,
    pub cmd_query: String,
    pub show_shortcuts: bool,
    pub show_debug_hud: bool,

    gamepad: GamepadInput,
    last_frame: Instant,
    smoothed_frame_ms: f32,
    last_visible_items: usize,
    copied_until: Option<Instant>,
}

impl Default for ScrutineerUi {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrutineerUi {
    pub fn new() -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
            ui_scale: 1.0,
            reduce_motion: false,
            locale: Locale::En,
            section: Section::Library,
            library_tab: LibraryTab::Cars,
            view_mode: ViewMode::Grid,
            first_run_path_input: String::new(),
            show_first_run_picker: false,
            settings_path_input: String::new(),
            query: String::new(),
            parsed_query: ParsedQuery::default(),
            selected_country: None,
            source_filter: SourceFilter::All,
            favorites_only: false,
            car_sort: CarSort::Name,
            track_sort: TrackSort::Name,
            brand_picker: BrandPickerState::default(),
            brand_picker_anchor: Pos2::new(220.0, 96.0),
            show_more_filters: false,
            car_brands: Vec::new(),
            facets: FacetCounts::default(),
            countries: Vec::new(),
            search: SearchEngine::new(),
            filtered_cars: Vec::new(),
            filtered_tracks: Vec::new(),
            filters_dirty: true,
            last_data_generation: None,
            last_state_generation: None,
            selected_car_id: None,
            selected_track_id: None,
            synced_selection: (None, None),
            scroll_to_focus: false,
            last_scroll_offset: 0.0,
            last_view_height: 0.0,
            cmd_cache_query: None,
            cmd_car_hits: Vec::new(),
            cmd_track_hits: Vec::new(),
            drive_form: DriveRequest::default(),
            drive_form_seeded: false,
            drive_ui: drive::DriveUiState::default(),
            selected_car: None,
            selected_skin: 0,
            show_all_skins: false,
            expand_description: false,
            selected_track: None,
            selected_layout: 0,
            multi_selected_cars: HashSet::new(),
            focused_pos: 0,
            last_cols: 3,
            last_detail_width: 540.0,
            show_warnings: false,
            show_cmd_palette: false,
            cmd_query: String::new(),
            show_shortcuts: false,
            show_debug_hud: false,
            gamepad: GamepadInput::new(),
            last_frame: Instant::now(),
            smoothed_frame_ms: 4.0,
            last_visible_items: 0,
            copied_until: None,
        }
    }

    /// Current appearance / language settings.
    pub fn preferences(&self) -> Preferences {
        Preferences {
            theme_mode: self.theme_mode,
            ui_scale: self.ui_scale,
            reduce_motion: self.reduce_motion,
            locale: self.locale,
        }
    }

    /// Restore persisted settings (call once at startup, before the first frame).
    pub fn apply_preferences(&mut self, ctx: &egui::Context, prefs: Preferences) {
        self.theme_mode = prefs.theme_mode;
        self.ui_scale = prefs.ui_scale.clamp(0.5, 3.0);
        self.reduce_motion = prefs.reduce_motion;
        self.locale = prefs.locale;
        apply_theme(ctx, self.theme_mode);
    }

    pub fn update<'a, F>(
        &mut self,
        ctx: &egui::Context,
        snap: &UiSnapshot<'a>,
        get_thumb: F,
    ) -> Vec<UiAction>
    where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let prefs_before = self.preferences();
        let mut actions = self.update_frame(ctx, snap, get_thumb);

        let prefs = self.preferences();
        if prefs != prefs_before {
            actions.push(UiAction::SetPreferences(prefs));
        }

        // Remember the selected IDs so the selection survives a rescan that reorders data.
        if self.synced_selection != (self.selected_car, self.selected_track) {
            self.synced_selection = (self.selected_car, self.selected_track);
            self.selected_car_id = self
                .selected_car
                .and_then(|i| snap.cars.get(i))
                .map(|c| c.id.clone());
            self.selected_track_id = self
                .selected_track
                .and_then(|i| snap.tracks.get(i))
                .map(|t| t.id.clone());
        }

        // egui only repaints on window input; keep polling while a controller is attached.
        if self.gamepad.is_connected() {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        actions
    }

    fn update_frame<'a, F>(
        &mut self,
        ctx: &egui::Context,
        snap: &UiSnapshot<'a>,
        mut get_thumb: F,
    ) -> Vec<UiAction>
    where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let dt_ms = self.last_frame.elapsed().as_secs_f32() * 1000.0;
        self.last_frame = Instant::now();
        self.smoothed_frame_ms = self.smoothed_frame_ms * 0.85 + dt_ms.min(100.0) * 0.15;

        let mut actions = Vec::new();

        // Refresh facets & filtered indices whenever scan data, favourites or aliases change.
        let data_changed = self.last_data_generation != Some(snap.data_generation);
        let state_changed = self.last_state_generation != Some(snap.state_generation);
        if data_changed {
            self.last_data_generation = Some(snap.data_generation);
            self.countries = unique_sorted(snap.tracks.iter().map(|t| t.country.as_str()));
            // Indices are only valid for the previous data: re-resolve selection by ID.
            self.selected_car = self
                .selected_car_id
                .as_deref()
                .and_then(|id| snap.cars.iter().position(|c| c.id == id))
                .or((!snap.cars.is_empty()).then_some(0));
            self.selected_track = self
                .selected_track_id
                .as_deref()
                .and_then(|id| snap.tracks.iter().position(|t| t.id == id))
                .or((!snap.tracks.is_empty()).then_some(0));
            if self
                .selected_car
                .is_none_or(|i| snap.cars[i].skins.len() <= self.selected_skin)
            {
                self.selected_skin = 0;
            }
            if self
                .selected_track
                .is_none_or(|i| snap.tracks[i].layouts.len() <= self.selected_layout)
            {
                self.selected_layout = 0;
            }
            self.multi_selected_cars.clear();
            self.focused_pos = 0;
            self.cmd_cache_query = None;
            if let Some(dir) = snap.detected_ac_dir {
                let s = dir.to_string_lossy().into_owned();
                if self.first_run_path_input.is_empty() {
                    self.first_run_path_input = s.clone();
                }
                if self.settings_path_input.is_empty() {
                    self.settings_path_input = s;
                }
            }
        }
        if data_changed || state_changed {
            self.last_state_generation = Some(snap.state_generation);
            let auto_brands = build_auto_brand_map(snap.cars);
            self.car_brands = build_car_brands(snap.cars, &auto_brands, snap.brand_aliases);
            self.filters_dirty = true;
        }
        if self.filters_dirty {
            self.refresh_filters(snap);
            self.filters_dirty = false;
        }

        let p = Palette::for_mode(self.theme_mode);
        let motion = Motion::new(self.reduce_motion);

        // Global F12 debug HUD & ? shortcut help & Ctrl+K command palette
        let search_id = Id::new("library_search_input");
        self.handle_input(ctx, snap, search_id, &mut actions);

        if !snap.first_run_complete {
            self.show_first_run(ctx, &p, snap, &mut actions);
            if self.show_debug_hud {
                debug_hud(
                    ctx,
                    &p,
                    self.smoothed_frame_ms,
                    0,
                    snap.cars.len(),
                    snap.active_jobs,
                    snap.thumb_cache_mb,
                );
            }
            return actions;
        }

        // Persistent bottom status bar
        egui::TopBottomPanel::bottom("scrutineer_status_bar")
            .exact_height(28.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .inner_margin(Margin::symmetric(12, 5)),
            )
            .show(ctx, |ui| {
                let job_text = if snap.scanning {
                    tr(self.locale, "status-scanning").to_string()
                } else if let Some(d) = snap.last_elapsed {
                    trf(
                        self.locale,
                        "status-ready",
                        &[
                            ("cars", &snap.cars.len().to_string()),
                            ("tracks", &snap.tracks.len().to_string()),
                            ("ms", &format!("{:.0}", d.as_secs_f64() * 1000.0)),
                        ],
                    )
                } else {
                    tr(self.locale, "status-idle").to_string()
                };
                status_bar(
                    ui,
                    &p,
                    &job_text,
                    snap.scanning.then_some(0.5),
                    "AC1",
                    snap.platform_label,
                );
            });

        // Left sidebar (6 sections)
        let sidebar_w = if ctx.screen_rect().width() <= 1320.0 {
            188.0
        } else {
            220.0
        };
        egui::SidePanel::left("scrutineer_sidebar")
            .resizable(false)
            .exact_width(sidebar_w)
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .inner_margin(Margin::same(Spacing::LG as i8)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("SCRUTINEER")
                        .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("v0.1")
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
                ui.add_space(Spacing::LG);

                for sec in Section::ALL {
                    if sidebar_nav_item(
                        ui,
                        &p,
                        motion,
                        tr(self.locale, sec.msg_id()),
                        None,
                        self.section == sec,
                    )
                    .clicked()
                    {
                        self.section = sec;
                    }
                }

                if !snap.smart_lists.is_empty() {
                    ui.add_space(Spacing::LG);
                    ui.label(
                        RichText::new("SMART LISTS")
                            .font(FontId::new(TypeScale::CAPTION, semibold_family()))
                            .color(p.text_muted),
                    );
                    ui.add_space(Spacing::XS);
                    for (i, (name, q)) in snap.smart_lists.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let active =
                                self.section == Section::Library && self.query.trim() == q.trim();
                            if filter_chip(ui, &p, name, active).clicked() {
                                self.section = Section::Library;
                                self.library_tab = LibraryTab::Cars;
                                self.set_query_string(q.clone());
                            }
                            if button(ui, &p, ButtonVariant::Subtle, "×", true, false).clicked() {
                                actions.push(UiAction::RemoveSmartList(i));
                            }
                        });
                    }
                }

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(
                        RichText::new("Ctrl+K palette · ? help · F12 perf")
                            .font(TypeScale::caption())
                            .color(p.text_muted),
                    );
                    ui.add_space(Spacing::SM);
                    if button(
                        ui,
                        &p,
                        ButtonVariant::Secondary,
                        tr(self.locale, "btn-rescan"),
                        !snap.scanning && snap.detected_ac_dir.is_some(),
                        false,
                    )
                    .clicked()
                    {
                        actions.push(UiAction::Rescan);
                    }
                });
            });

        // Right detail panel on Library screen (default 540 px, user-resizable, remembered)
        if self.section == Section::Library {
            let default_w = snap.detail_panel_width.unwrap_or(540.0).clamp(360.0, 720.0);
            let panel_resp = egui::SidePanel::right("library_detail_panel")
                .resizable(true)
                .default_width(default_w)
                .min_width(360.0)
                .max_width(720.0)
                .frame(
                    egui::Frame::NONE
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border_subtle))
                        .inner_margin(Margin::same(Spacing::LG as i8)),
                )
                .show(ctx, |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false; 2])
                        .show(ui, |ui| match self.library_tab {
                            LibraryTab::Cars => self.show_car_detail(
                                ui,
                                &p,
                                motion,
                                snap,
                                &mut get_thumb,
                                &mut actions,
                            ),
                            LibraryTab::Tracks => self.show_track_detail(
                                ui,
                                &p,
                                motion,
                                snap,
                                &mut get_thumb,
                                &mut actions,
                            ),
                        });
                });
            let actual_w = panel_resp.response.rect.width();
            if actual_w >= 359.0 && (actual_w - self.last_detail_width).abs() > 2.0 {
                self.last_detail_width = actual_w;
                if snap
                    .detail_panel_width
                    .is_none_or(|saved| (saved - actual_w).abs() > 2.0)
                    && !ctx.input(|i| i.pointer.any_down())
                {
                    actions.push(UiAction::SetDetailPanelWidth(actual_w));
                }
            }
        }

        // Central workspace
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_canvas)
                    .inner_margin(Margin::same(Spacing::LG as i8)),
            )
            .show(ctx, |ui| match self.section {
                Section::Library => {
                    self.show_library(ui, &p, motion, search_id, snap, &mut get_thumb, &mut actions)
                }
                Section::Settings => self.show_settings(ui, ctx, &p, snap, &mut actions),
                Section::Drive => {
                    self.last_visible_items = 0;
                    self.show_drive(ui, &p, motion, snap, &mut get_thumb, &mut actions);
                }
                Section::Online => {
                    self.last_visible_items = 0;
                    let _ = empty_state(
                        ui,
                        &p,
                        "Online Server Browser — Phase 4",
                        "Server listing, favourites, and missing-content checks will be added in Phase 4.",
                        None,
                    );
                }
                Section::Mods => {
                    self.last_visible_items = 0;
                    let _ = empty_state(
                        ui,
                        &p,
                        "Mod Installer & Manager — Phase 3",
                        "Drag-and-drop zip/7z installs, conflict previews, and Undo-backed disabling will arrive in Phase 3.",
                        None,
                    );
                }
                Section::Evo => {
                    self.last_visible_items = 0;
                    callout(
                        ui,
                        &p,
                        StatusKind::Info,
                        "EVO Car Mods Only",
                        tr(self.locale, "evo-track-scope-notice"),
                    );
                    ui.add_space(Spacing::MD);
                    let _ = empty_state(
                        ui,
                        &p,
                        "Assetto Corsa EVO — Phase 6",
                        "Manage .kspkg car mods from Saved Games/ACE/mods once Phase 6 begins.",
                        None,
                    );
                }
            });

        // Brand picker popover (anchored below Brand button in Library)
        if self.section == Section::Library
            && self.library_tab == LibraryTab::Cars
            && let Some(ev) = show_brand_picker_popover(
                ctx,
                &p,
                self.brand_picker_anchor,
                &mut self.brand_picker,
                &mut self.parsed_query,
                &self.facets.brands,
                &mut get_thumb,
            )
        {
            match ev {
                BrandPickerEvent::QueryChanged => {
                    self.query = self.parsed_query.to_query_string();
                    self.filters_dirty = true;
                }
                BrandPickerEvent::SetAlias { key, display_name } => {
                    actions.push(UiAction::SetBrandAlias { key, display_name });
                    self.filters_dirty = true;
                }
            }
        }

        self.show_overlays(ctx, &p, snap, &mut actions);

        if self.show_debug_hud {
            debug_hud(
                ctx,
                &p,
                self.smoothed_frame_ms,
                self.last_visible_items,
                match self.library_tab {
                    LibraryTab::Tracks => self.filtered_tracks.len(),
                    LibraryTab::Cars => self.filtered_cars.len(),
                },
                snap.active_jobs,
                snap.thumb_cache_mb,
            );
        }

        actions
    }

    pub fn set_query_string(&mut self, raw: String) {
        self.parsed_query = ParsedQuery::parse(&raw);
        self.query = raw;
        self.filters_dirty = true;
    }

    fn refresh_filters(&mut self, snap: &UiSnapshot<'_>) {
        self.parsed_query = ParsedQuery::parse(&self.query);
        let src = match self.source_filter {
            SourceFilter::All => SourceKind::All,
            SourceFilter::Official => SourceKind::Official,
            SourceFilter::Mod => SourceKind::Mod,
        };
        if self.car_brands.len() != snap.cars.len() {
            let auto_brands = build_auto_brand_map(snap.cars);
            self.car_brands = build_car_brands(snap.cars, &auto_brands, snap.brand_aliases);
        }
        let (cars, facets) = evaluate_car_query(
            snap.cars,
            &self.car_brands,
            &self.parsed_query,
            src,
            self.favorites_only.then_some(snap.favorite_cars),
            self.car_sort,
        );
        self.filtered_cars = cars;
        self.facets = facets;
        let len = self.active_list_len();
        self.focused_pos = self.focused_pos.min(len.saturating_sub(1));

        // Car-only tokens (brand:, power>, …) must not leak into the track text search.
        let track_text = self.parsed_query.free_text();
        self.filtered_tracks = self.search.filter_tracks(
            snap.tracks,
            &TrackFilter {
                query: &track_text,
                country: self.selected_country.as_deref(),
                favorites: self.favorites_only.then_some(snap.favorite_tracks),
                sort: self.track_sort,
            },
        );
    }

    fn handle_input(
        &mut self,
        ctx: &egui::Context,
        snap: &UiSnapshot<'_>,
        search_id: Id,
        actions: &mut Vec<UiAction>,
    ) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F12)) {
            self.show_debug_hud = !self.show_debug_hud;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            self.show_cmd_palette = !self.show_cmd_palette;
            self.cmd_query.clear();
            return;
        }

        let typing = ctx.wants_keyboard_input();
        if !typing && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Questionmark)) {
            self.show_shortcuts = !self.show_shortcuts;
        }
        // The brand picker popover owns Escape and the arrow keys while it is open.
        let picker_open = (self.brand_picker.open
            && self.section == Section::Library
            && self.library_tab == LibraryTab::Cars)
            || (self.section == Section::Drive && self.drive_ui.picker.is_some());
        if !picker_open && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if self.show_cmd_palette {
                self.show_cmd_palette = false;
            } else if self.show_shortcuts {
                self.show_shortcuts = false;
            } else if typing {
                ctx.memory_mut(|m| m.surrender_focus(search_id));
            } else if !self.query.is_empty() {
                self.query.clear();
                self.filters_dirty = true;
            }
        }

        if !typing && snap.first_run_complete && !self.show_cmd_palette {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Slash)) {
                self.section = Section::Library;
                ctx.memory_mut(|m| m.request_focus(search_id));
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::G)) {
                self.view_mode = match self.view_mode {
                    ViewMode::Grid => ViewMode::List,
                    ViewMode::List => ViewMode::Grid,
                };
            }
            // Left/Right cycles skins on the selected car in Library.
            if !picker_open
                && self.section == Section::Library
                && self.library_tab == LibraryTab::Cars
                && let Some(car) = self.selected_car.and_then(|i| snap.cars.get(i))
                && !car.skins.is_empty()
            {
                if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
                    self.selected_skin = (self.selected_skin + 1) % car.skins.len();
                } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
                    self.selected_skin =
                        (self.selected_skin + car.skins.len() - 1) % car.skins.len();
                }
            }
            for (k, sec) in [
                (Key::Num1, Section::Drive),
                (Key::Num2, Section::Library),
                (Key::Num3, Section::Online),
                (Key::Num4, Section::Mods),
                (Key::Num5, Section::Evo),
                (Key::Num6, Section::Settings),
            ] {
                if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k)) {
                    self.section = sec;
                }
            }
        }

        // Poll gilrs gamepad
        let gp_actions = self.gamepad.poll();
        if !gp_actions.is_empty() {
            self.scroll_to_focus = true;
            for act in gp_actions {
                match act {
                    NavAction::PrevSection => {
                        let i =
                            (self.section.index() + Section::ALL.len() - 1) % Section::ALL.len();
                        self.section = Section::from_index(i);
                    }
                    NavAction::NextSection => {
                        self.section = Section::from_index(self.section.index() + 1);
                    }
                    NavAction::Left => self.focused_pos = self.focused_pos.saturating_sub(1),
                    NavAction::Right => {
                        let max = self.active_list_len().saturating_sub(1);
                        self.focused_pos = (self.focused_pos + 1).min(max);
                    }
                    NavAction::Up => {
                        self.focused_pos = self.focused_pos.saturating_sub(self.last_cols.max(1));
                    }
                    NavAction::Down => {
                        let max = self.active_list_len().saturating_sub(1);
                        self.focused_pos = (self.focused_pos + self.last_cols.max(1)).min(max);
                    }
                    NavAction::Activate => {
                        if !snap.first_run_complete && snap.detected_ac_dir.is_some() {
                            actions.push(UiAction::ConfirmFirstRun);
                        } else if self.section == Section::Drive {
                            self.drive_ui.start_requested = true;
                        } else if self.section == Section::Library {
                            match self.library_tab {
                                LibraryTab::Cars => {
                                    if let Some(&idx) = self.filtered_cars.get(self.focused_pos) {
                                        self.selected_car = Some(idx);
                                        self.selected_skin = 0;
                                    }
                                }
                                LibraryTab::Tracks => {
                                    if let Some(&idx) = self.filtered_tracks.get(self.focused_pos) {
                                        self.selected_track = Some(idx);
                                        self.selected_layout = 0;
                                    }
                                }
                            }
                        }
                    }
                    NavAction::Back => {
                        if self.drive_ui.picker.is_some() {
                            self.drive_ui.picker = None;
                        } else if self.show_cmd_palette {
                            self.show_cmd_palette = false;
                        } else if self.show_shortcuts {
                            self.show_shortcuts = false;
                        } else if !self.query.is_empty() {
                            self.query.clear();
                            self.filters_dirty = true;
                        }
                    }
                }
            }
            ctx.request_repaint();
        }
    }

    fn active_list_len(&self) -> usize {
        match self.library_tab {
            LibraryTab::Tracks => self.filtered_tracks.len(),
            LibraryTab::Cars => self.filtered_cars.len(),
        }
    }

    fn show_first_run(
        &mut self,
        ctx: &egui::Context,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.bg_canvas))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.16).max(32.0));
                    egui::Frame::NONE
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border_subtle))
                        .corner_radius(CornerRadius::same(Radius::LG))
                        .inner_margin(Margin::same(Spacing::XL as i8))
                        .show(ui, |ui| {
                            ui.set_max_width(540.0);
                            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                ui.label(
                                    RichText::new(tr(self.locale, "first-run-title"))
                                        .font(FontId::new(TypeScale::DISPLAY, semibold_family()))
                                        .color(p.text_primary),
                                );
                                ui.add_space(Spacing::XS);
                                ui.label(
                                    RichText::new(
                                        "Scrutineer checked your Steam libraries for Assetto Corsa.",
                                    )
                                    .font(TypeScale::body())
                                    .color(p.text_secondary),
                                );
                                ui.add_space(Spacing::LG);

                                if let Some(ac) = snap.detected_ac_dir {
                                    status_badge(ui, p, StatusKind::Success, "Assetto Corsa found");
                                    ui.add_space(Spacing::XS);
                                    ui.label(
                                        RichText::new(ac.to_string_lossy())
                                            .font(TypeScale::mono_body())
                                            .color(p.text_secondary),
                                    );
                                } else {
                                    callout(
                                        ui,
                                        p,
                                        StatusKind::Warning,
                                        "Couldn't find Assetto Corsa automatically",
                                        "Enter the path to your assettocorsa folder containing content/.",
                                    );
                                    self.show_first_run_picker = true;
                                }

                                ui.add_space(Spacing::MD);
                                if let Some(docs) = snap.detected_docs_dir {
                                    status_badge(ui, p, StatusKind::Success, "Documents / cfg found");
                                    ui.add_space(Spacing::XS);
                                    ui.label(
                                        RichText::new(docs.to_string_lossy())
                                            .font(TypeScale::mono_body())
                                            .color(p.text_secondary),
                                    );
                                } else if snap.detected_ac_dir.is_some() {
                                    callout(
                                        ui,
                                        p,
                                        StatusKind::Warning,
                                        "Documents/cfg not detected",
                                        "You can browse your library now and configure Documents/cfg later in Settings.",
                                    );
                                }

                                if self.show_first_run_picker {
                                    ui.add_space(Spacing::MD);
                                    ui.horizontal(|ui| {
                                        let resp = ui.add(
                                            egui::TextEdit::singleline(&mut self.first_run_path_input)
                                                .desired_width(360.0)
                                                .hint_text(r"C:\Steam\steamapps\common\assettocorsa"),
                                        );
                                        let enter = resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(Key::Enter));
                                        if button(ui, p, ButtonVariant::Secondary, "Apply", true, false)
                                            .clicked()
                                            || enter
                                        {
                                            actions.push(UiAction::SetAcPath(
                                                self.first_run_path_input.clone(),
                                            ));
                                        }
                                    });
                                }

                                if let Some(err) = snap.path_error {
                                    ui.add_space(Spacing::SM);
                                    callout(
                    ui,
                    p,
                    StatusKind::Error,
                    tr(self.locale, "err-invalid-folder-title"),
                    tr(self.locale, err),
                );
                                }

                                ui.add_space(Spacing::XL);
                                ui.horizontal(|ui| {
                                    let can_confirm = snap.detected_ac_dir.is_some();
                                    let confirm = button(
                                        ui,
                                        p,
                                        ButtonVariant::Primary,
                                        tr(self.locale, "first-run-confirm"),
                                        can_confirm,
                                        can_confirm,
                                    );
                                    let enter = can_confirm
                                        && !ctx.wants_keyboard_input()
                                        && ui.input(|i| i.key_pressed(Key::Enter));
                                    if confirm.clicked() || enter {
                                        actions.push(UiAction::ConfirmFirstRun);
                                    }

                                    if button(
                                        ui,
                                        p,
                                        ButtonVariant::Secondary,
                                        tr(self.locale, "first-run-pick-folder"),
                                        true,
                                        false,
                                    )
                                    .clicked()
                                    {
                                        self.show_first_run_picker = !self.show_first_run_picker;
                                    }
                                });
                            });
                        });
                });
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn show_library<'a, F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        search_id: Id,
        snap: &UiSnapshot<'a>,
        get_thumb: &mut F,
        actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        // Sub-view tabs (Level 2) + View toggle
        ui.horizontal(|ui| {
            for (tab, id, count) in [
                (LibraryTab::Cars, "lib-cars", snap.cars.len()),
                (LibraryTab::Tracks, "lib-tracks", snap.tracks.len()),
            ] {
                let label = format!("{} ({count})", tr(self.locale, id));
                if filter_chip(ui, p, &label, self.library_tab == tab).clicked() {
                    self.library_tab = tab;
                    self.focused_pos = 0;
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if filter_chip(ui, p, "List", self.view_mode == ViewMode::List).clicked() {
                    self.view_mode = ViewMode::List;
                }
                if filter_chip(ui, p, "Grid", self.view_mode == ViewMode::Grid).clicked() {
                    self.view_mode = ViewMode::Grid;
                }
            });
        });

        ui.add_space(Spacing::SM);

        // Search & primary controls row
        let mut changed = false;
        let search_w = if ui.available_width() < 620.0 {
            210.0
        } else {
            280.0
        };
        ui.horizontal_wrapped(|ui| {
            if search_bar(
                ui,
                p,
                search_id,
                &mut self.query,
                tr(self.locale, "search-placeholder"),
                search_w,
            ) {
                self.parsed_query = ParsedQuery::parse(&self.query);
                changed = true;
            }

            match self.library_tab {
                LibraryTab::Cars => {
                    // Brand picker popover button
                    let brand_label = if self.parsed_query.brands.is_empty() {
                        "Brand".to_string()
                    } else {
                        format!("Brand ({})", self.parsed_query.brands.len())
                    };
                    let brand_resp = filter_chip(
                        ui,
                        p,
                        &brand_label,
                        self.brand_picker.open || !self.parsed_query.brands.is_empty(),
                    );
                    self.brand_picker_anchor = brand_resp.rect.left_bottom();
                    if brand_resp.clicked() {
                        self.brand_picker.open = !self.brand_picker.open;
                        if self.brand_picker.open {
                            self.brand_picker.just_opened = true;
                            self.brand_picker.search.clear();
                        }
                    }

                    // More filters (Country flags + Year/Power/Weight sliders + Tag chips)
                    if filter_chip(ui, p, "Filters", self.show_more_filters).clicked() {
                        self.show_more_filters = !self.show_more_filters;
                    }

                    let before = self.car_sort;
                    egui::ComboBox::from_id_salt("car_sort_ui")
                        .selected_text(self.car_sort.label())
                        .width(136.0)
                        .show_ui(ui, |ui| {
                            for opt in CarSort::ALL {
                                ui.selectable_value(&mut self.car_sort, opt, opt.label());
                            }
                        });
                    changed |= self.car_sort != before;

                    if filter_chip(ui, p, "★ Favourites", self.favorites_only).clicked() {
                        self.favorites_only = !self.favorites_only;
                        changed = true;
                    }
                }
                LibraryTab::Tracks => {
                    changed |= combo_opt(
                        ui,
                        "country_f",
                        "Country",
                        &mut self.selected_country,
                        &self.countries,
                    );
                    let before = self.track_sort;
                    egui::ComboBox::from_id_salt("track_sort_ui")
                        .selected_text(self.track_sort.label())
                        .width(140.0)
                        .show_ui(ui, |ui| {
                            for opt in TrackSort::ALL {
                                ui.selectable_value(&mut self.track_sort, opt, opt.label());
                            }
                        });
                    changed |= self.track_sort != before;
                    if filter_chip(ui, p, "★ Favourites", self.favorites_only).clicked() {
                        self.favorites_only = !self.favorites_only;
                        changed = true;
                    }
                }
            }
        });

        // Search autocomplete suggestions when focused on search bar
        if self.library_tab == LibraryTab::Cars && ui.memory(|m| m.has_focus(search_id)) {
            let suggestions = autocomplete_query(&self.query, &self.facets);
            if !suggestions.is_empty() {
                ui.add_space(Spacing::XS);
                ui.horizontal_wrapped(|ui| {
                    for s in suggestions {
                        if button(ui, p, ButtonVariant::Subtle, &s, true, false).clicked() {
                            let mut tokens: Vec<&str> = self.query.split_whitespace().collect();
                            if !tokens.is_empty() {
                                tokens.pop();
                            }
                            let mut next = tokens.join(" ");
                            if !next.is_empty() {
                                next.push(' ');
                            }
                            next.push_str(&s);
                            if !s.ends_with(':') && !s.ends_with('>') && !s.ends_with('<') {
                                next.push(' ');
                            }
                            self.set_query_string(next);
                        }
                    }
                });
            }
        }

        // Class chips row (with live cross-faceted counts, zero-count greyed out)
        if self.library_tab == LibraryTab::Cars && !self.facets.classes.is_empty() {
            ui.add_space(Spacing::XS);
            ui.horizontal_wrapped(|ui| {
                for opt in &self.facets.classes {
                    let active = self
                        .parsed_query
                        .classes
                        .iter()
                        .any(|c| c.eq_ignore_ascii_case(&opt.name));
                    let zero = opt.count == 0 && !active;
                    let label = format!("{} ({})", opt.name, opt.count);
                    if facet_chip(ui, p, &label, active, zero).clicked() {
                        self.parsed_query.toggle_class(&opt.name);
                        self.query = self.parsed_query.to_query_string();
                        changed = true;
                    }
                }
            });
        }

        // Active removable filter chips directly under search/class row ("Clear all" only when active)
        if self.library_tab == LibraryTab::Cars {
            let mut clear_src = false;
            let (chips_changed, pin_req) = show_active_filter_chips(
                ui,
                p,
                &mut self.parsed_query,
                &mut self.favorites_only,
                self.source_filter != SourceFilter::All,
                &mut clear_src,
            );
            if clear_src {
                self.source_filter = SourceFilter::All;
            }
            if chips_changed {
                self.query = self.parsed_query.to_query_string();
                changed = true;
            }
            if pin_req {
                let q = self.parsed_query.to_query_string();
                if !q.is_empty() {
                    let name = truncate_chars(&q, 20);
                    actions.push(UiAction::PinSmartList { name, query: q });
                }
            }
        }

        // Extended filters drawer (Country flags, Year/Power/Weight sliders, Tag chips)
        if self.library_tab == LibraryTab::Cars && self.show_more_filters {
            ui.add_space(Spacing::XS);
            if show_extended_filters(ui, p, &mut self.parsed_query, &self.facets) {
                self.query = self.parsed_query.to_query_string();
                changed = true;
            }
        }

        if changed {
            self.filters_dirty = true;
        }

        // Calm partial-metadata banner if any broken files exist
        if !snap.warnings.is_empty() {
            ui.add_space(Spacing::SM);
            let n = snap.warnings.len();
            let banner_text = if n == 1 {
                tr(self.locale, "warn-broken-metadata-one").to_string()
            } else {
                trf(
                    self.locale,
                    "warn-broken-metadata",
                    &[("n", &n.to_string())],
                )
            };
            ui.horizontal(|ui| {
                status_badge(ui, p, StatusKind::Warning, &banner_text);
                if button(
                    ui,
                    p,
                    ButtonVariant::Subtle,
                    tr(self.locale, "btn-view"),
                    true,
                    false,
                )
                .clicked()
                {
                    self.show_warnings = true;
                }
            });
        }

        ui.add_space(Spacing::MD);

        // Error state if AC folder missing
        if snap.detected_ac_dir.is_none() {
            self.last_visible_items = 0;
            if error_state(
                ui,
                p,
                tr(self.locale, "err-ac-not-set-title"),
                tr(self.locale, "err-ac-not-set-body"),
                tr(self.locale, "btn-open-settings"),
            ) {
                self.section = Section::Settings;
            }
            return;
        }

        // Loading skeleton state on cold scan
        if snap.scanning && snap.cars.is_empty() && snap.tracks.is_empty() {
            self.last_visible_items = 0;
            ui.horizontal_wrapped(|ui| {
                for _ in 0..6 {
                    skeleton_card(ui, p, Vec2::new(236.0, 190.0), 132.0);
                }
            });
            return;
        }

        match self.library_tab {
            LibraryTab::Cars => self.show_car_collection(ui, p, motion, snap, get_thumb, actions),
            LibraryTab::Tracks => {
                self.show_track_collection(ui, p, motion, snap, get_thumb, actions)
            }
        }
    }

    /// Vertical collection scroll area that, after gamepad navigation, scrolls just enough
    /// to bring the focused row (`stride` px per row) into view.
    fn focus_scroll_area(&mut self, stride: f32, focus_row: usize) -> ScrollArea {
        let mut area = ScrollArea::vertical().auto_shrink([false; 2]);
        if std::mem::take(&mut self.scroll_to_focus) {
            let top = focus_row as f32 * stride;
            let bottom = top + stride;
            if top < self.last_scroll_offset {
                area = area.vertical_scroll_offset(top);
            } else if self.last_view_height > 0.0
                && bottom > self.last_scroll_offset + self.last_view_height
            {
                area = area.vertical_scroll_offset(bottom - self.last_view_height);
            }
        }
        area
    }

    fn record_scroll<R>(&mut self, out: &egui::scroll_area::ScrollAreaOutput<R>) {
        self.last_scroll_offset = out.state.offset.y;
        self.last_view_height = out.inner_rect.height();
    }

    fn show_car_collection<'a, F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'a>,
        get_thumb: &mut F,
        _actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        if self.filtered_cars.is_empty() {
            self.last_visible_items = 0;
            if empty_state(
                ui,
                p,
                tr(self.locale, "empty-cars-title"),
                tr(self.locale, "empty-cars-body"),
                Some(tr(self.locale, "btn-clear-filters")),
            ) {
                self.query.clear();
                self.parsed_query = ParsedQuery::default();
                self.source_filter = SourceFilter::All;
                self.favorites_only = false;
                self.filters_dirty = true;
            }
            return;
        }

        let ctrl_down = ui.input(|i| i.modifiers.command);
        let mut visible = 0usize;

        match self.view_mode {
            ViewMode::Grid => {
                let gap = Spacing::MD;
                let avail_w = (ui.available_width() - 12.0).max(230.0);
                let cols = ((avail_w + gap) / (236.0 + gap)).floor().max(1.0) as usize;
                self.last_cols = cols;
                let card_w = (avail_w - gap * (cols as f32 - 1.0)) / cols as f32;
                let img_h = (card_w * 9.0 / 16.0).round();
                let card_h = img_h + 58.0;
                let total_rows = self.filtered_cars.len().div_ceil(cols);

                let area = self.focus_scroll_area(
                    card_h + gap + ui.spacing().item_spacing.y,
                    self.focused_pos / cols,
                );
                let out = area.show_rows(ui, card_h + gap, total_rows, |ui, range| {
                    for row in range {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for col in 0..cols {
                                let pos = row * cols + col;
                                let Some(&car_idx) = self.filtered_cars.get(pos) else {
                                    break;
                                };
                                visible += 1;
                                let car = &snap.cars[car_idx];
                                let subtitle = join_meta(&[&car.brand, &car.class, &car.specs.bhp]);
                                let tex = car.preview.as_deref().and_then(&mut *get_thumb);
                                let resp = draw_real_card(
                                    ui,
                                    p,
                                    motion,
                                    Id::new(("car_card", car_idx)),
                                    &car.name,
                                    &subtitle,
                                    tex.as_ref(),
                                    self.selected_car == Some(car_idx),
                                    self.multi_selected_cars.contains(&car_idx),
                                    self.focused_pos == pos,
                                    Vec2::new(card_w, card_h),
                                    img_h,
                                );
                                if resp.clicked() {
                                    self.focused_pos = pos;
                                    if ctrl_down {
                                        if !self.multi_selected_cars.remove(&car_idx) {
                                            self.multi_selected_cars.insert(car_idx);
                                        }
                                    } else {
                                        self.selected_car = Some(car_idx);
                                        self.selected_skin = 0;
                                        self.show_all_skins = false;
                                        self.expand_description = false;
                                    }
                                }
                            }
                        });
                        ui.add_space(gap - ui.spacing().item_spacing.y);
                    }
                });
                self.record_scroll(&out);
            }
            ViewMode::List => {
                self.last_cols = 1;
                let row_h = 60.0;
                let area =
                    self.focus_scroll_area(row_h + ui.spacing().item_spacing.y, self.focused_pos);
                let out = area.show_rows(ui, row_h, self.filtered_cars.len(), |ui, range| {
                    for pos in range {
                        let car_idx = self.filtered_cars[pos];
                        visible += 1;
                        let car = &snap.cars[car_idx];
                        let subtitle = join_meta(&[&car.brand, &car.class, &car.specs.bhp]);
                        let tex = car.preview.as_deref().and_then(&mut *get_thumb);
                        if draw_real_row(
                            ui,
                            p,
                            motion,
                            Id::new(("car_row", car_idx)),
                            &car.name,
                            &subtitle,
                            &format!("{} skins", car.skins.len()),
                            tex.as_ref(),
                            self.selected_car == Some(car_idx),
                            self.focused_pos == pos,
                            row_h - 6.0,
                        )
                        .clicked()
                        {
                            self.focused_pos = pos;
                            self.selected_car = Some(car_idx);
                            self.selected_skin = 0;
                            self.show_all_skins = false;
                            self.expand_description = false;
                        }
                    }
                });
                self.record_scroll(&out);
            }
        }
        self.last_visible_items = visible;
    }

    fn show_track_collection<'a, F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'a>,
        get_thumb: &mut F,
        _actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        if self.filtered_tracks.is_empty() {
            self.last_visible_items = 0;
            if empty_state(
                ui,
                p,
                tr(self.locale, "empty-tracks-title"),
                tr(self.locale, "empty-tracks-body"),
                Some(tr(self.locale, "btn-clear-filters")),
            ) {
                self.query.clear();
                self.selected_country = None;
                self.favorites_only = false;
                self.filters_dirty = true;
            }
            return;
        }

        let mut visible = 0usize;
        match self.view_mode {
            ViewMode::Grid => {
                let gap = Spacing::MD;
                let avail_w = (ui.available_width() - 12.0).max(230.0);
                let cols = ((avail_w + gap) / (236.0 + gap)).floor().max(1.0) as usize;
                self.last_cols = cols;
                let card_w = (avail_w - gap * (cols as f32 - 1.0)) / cols as f32;
                let img_h = (card_w * 9.0 / 16.0).round();
                let card_h = img_h + 58.0;
                let total_rows = self.filtered_tracks.len().div_ceil(cols);

                let area = self.focus_scroll_area(
                    card_h + gap + ui.spacing().item_spacing.y,
                    self.focused_pos / cols,
                );
                let out = area.show_rows(ui, card_h + gap, total_rows, |ui, range| {
                    for row in range {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for col in 0..cols {
                                let pos = row * cols + col;
                                let Some(&track_idx) = self.filtered_tracks.get(pos) else {
                                    break;
                                };
                                visible += 1;
                                let track = &snap.tracks[track_idx];
                                let subtitle =
                                    join_meta(&[&track.country, &track.city, &track.length]);
                                let tex = track.preview.as_deref().and_then(&mut *get_thumb);
                                let resp = draw_real_card(
                                    ui,
                                    p,
                                    motion,
                                    Id::new(("track_card", track_idx)),
                                    &track.name,
                                    &subtitle,
                                    tex.as_ref(),
                                    self.selected_track == Some(track_idx),
                                    false,
                                    self.focused_pos == pos,
                                    Vec2::new(card_w, card_h),
                                    img_h,
                                );
                                if resp.clicked() {
                                    self.focused_pos = pos;
                                    self.selected_track = Some(track_idx);
                                    self.selected_layout = 0;
                                }
                            }
                        });
                        ui.add_space(gap - ui.spacing().item_spacing.y);
                    }
                });
                self.record_scroll(&out);
            }
            ViewMode::List => {
                self.last_cols = 1;
                let row_h = 60.0;
                let area =
                    self.focus_scroll_area(row_h + ui.spacing().item_spacing.y, self.focused_pos);
                let out = area.show_rows(ui, row_h, self.filtered_tracks.len(), |ui, range| {
                    for pos in range {
                        let track_idx = self.filtered_tracks[pos];
                        visible += 1;
                        let track = &snap.tracks[track_idx];
                        let subtitle = join_meta(&[&track.country, &track.city, &track.length]);
                        let tex = track.preview.as_deref().and_then(&mut *get_thumb);
                        let right = if track.layouts.len() > 1 {
                            format!("{} layouts", track.layouts.len())
                        } else {
                            String::new()
                        };
                        if draw_real_row(
                            ui,
                            p,
                            motion,
                            Id::new(("track_row", track_idx)),
                            &track.name,
                            &subtitle,
                            &right,
                            tex.as_ref(),
                            self.selected_track == Some(track_idx),
                            self.focused_pos == pos,
                            row_h - 6.0,
                        )
                        .clicked()
                        {
                            self.focused_pos = pos;
                            self.selected_track = Some(track_idx);
                            self.selected_layout = 0;
                        }
                    }
                });
                self.record_scroll(&out);
            }
        }
        self.last_visible_items = visible;
    }

    fn show_car_detail<'a, F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'a>,
        get_thumb: &mut F,
        actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let Some(car_idx) = self.selected_car.filter(|&i| i < snap.cars.len()) else {
            let _ = empty_state(
                ui,
                p,
                "No car selected",
                "Pick a car from the library to inspect.",
                None,
            );
            return;
        };
        let car = &snap.cars[car_idx];
        let active_preview = car
            .skins
            .get(self.selected_skin)
            .and_then(|s| s.preview.as_deref())
            .or(car.preview.as_deref());
        let tex = active_preview.and_then(&mut *get_thumb);

        // 1. Hero image (shows selected skin)
        let w = ui.available_width();
        let h = (w * 9.0 / 16.0).round();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        paint_image_or_placeholder(
            ui,
            p,
            motion,
            Id::new(("hero_car", car_idx, self.selected_skin)),
            rect,
            CornerRadius::same(Radius::LG),
            tex.as_ref(),
        );

        // 2. Name, brand · class
        ui.add_space(Spacing::MD);
        ui.label(
            RichText::new(&car.name)
                .font(FontId::new(TypeScale::TITLE, semibold_family()))
                .color(p.text_primary),
        );
        ui.label(
            RichText::new(join_meta(&[&car.brand, &car.class]))
                .font(TypeScale::body())
                .color(p.text_secondary),
        );

        // 3. Primary "Drive" + secondary Favourite / Open folder + overflow "⋯" (Copy ID)
        ui.add_space(Spacing::MD);
        let is_fav = snap.favorite_cars.contains(&car.id);
        let copied = self.copied_until.is_some_and(|t| Instant::now() < t);
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                p,
                ButtonVariant::Primary,
                tr(self.locale, "nav-drive"),
                true,
                false,
            )
            .clicked()
            {
                self.drive_form.car_id = car.id.clone();
                self.drive_form.skin_id = car
                    .skins
                    .get(self.selected_skin)
                    .map(|s| s.id.clone())
                    .unwrap_or_default();
                self.drive_form_seeded = true;
                self.section = Section::Drive;
            }
            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                if is_fav {
                    "★ Favourited"
                } else {
                    "☆ Favourite"
                },
                true,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::ToggleFavoriteCar(car.id.clone()));
            }
            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                tr(self.locale, "btn-open-folder"),
                true,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::OpenFolder(car.dir.clone()));
            }
            ui.menu_button(
                RichText::new(if copied { "✓" } else { "…" })
                    .font(FontId::new(TypeScale::BODY, semibold_family()))
                    .color(p.text_primary),
                |ui| {
                    if ui
                        .button(if copied { "Copied ID" } else { "Copy ID" })
                        .clicked()
                    {
                        actions.push(UiAction::CopyText(car.id.clone()));
                        self.copied_until = Some(Instant::now() + Duration::from_millis(1400));
                        ui.close_menu();
                    }
                },
            );
        });

        // 4. Skins: wrapping grid, 3 per row, ~150 px thumbnails, first 6 then "Show all N"
        if !car.skins.is_empty() {
            ui.add_space(Spacing::LG);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Skins ({})", car.skins.len()))
                        .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                        .color(p.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("← / →")
                            .font(TypeScale::caption())
                            .color(p.text_muted),
                    );
                });
            });
            ui.add_space(Spacing::SM);

            let skin_count = car.skins.len();
            let visible_count = if self.show_all_skins {
                skin_count
            } else {
                skin_count.min(6)
            };
            let gap = Spacing::SM;
            let cols = 3usize;
            let avail_w = ui.available_width().max(240.0);
            let tile_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
            let img_h = (tile_w * 9.0 / 16.0).round();
            let max_label_chars = ((tile_w / 7.2) as usize).max(10);

            for row_start in (0..visible_count).step_by(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for offset in 0..cols {
                        let i = row_start + offset;
                        let Some(skin) = car.skins.get(i) else {
                            break;
                        };
                        let stex = skin.preview.as_deref().and_then(&mut *get_thumb);
                        let selected = self.selected_skin == i;
                        let tile_size = Vec2::new(tile_w, img_h + 24.0);
                        let (trect, tresp) = ui.allocate_exact_size(tile_size, Sense::click());

                        let bg = if selected {
                            p.accent_subtle
                        } else if tresp.hovered() {
                            p.bg_elevated
                        } else {
                            p.bg_canvas
                        };
                        ui.painter()
                            .rect_filled(trect, CornerRadius::same(Radius::MD), bg);

                        let img_rect = Rect::from_min_size(trect.min, Vec2::new(tile_w, img_h));
                        paint_image_or_placeholder(
                            ui,
                            p,
                            motion,
                            Id::new(("skin_t", car_idx, i)),
                            img_rect,
                            CornerRadius {
                                nw: Radius::MD,
                                ne: Radius::MD,
                                sw: 0,
                                se: 0,
                            },
                            stex.as_ref(),
                        );

                        ui.painter().text(
                            Pos2::new(trect.left() + 6.0, img_rect.bottom() + 5.0),
                            Align2::LEFT_TOP,
                            truncate_chars(&skin.name, max_label_chars),
                            TypeScale::caption(),
                            if selected {
                                p.text_primary
                            } else {
                                p.text_secondary
                            },
                        );

                        let stroke = if selected {
                            Stroke::new(1.5, p.focus_ring)
                        } else {
                            Stroke::new(1.0, p.border_subtle)
                        };
                        ui.painter().rect_stroke(
                            trect,
                            CornerRadius::same(Radius::MD),
                            stroke,
                            StrokeKind::Inside,
                        );
                        if tresp.on_hover_text(&skin.name).clicked() {
                            self.selected_skin = i;
                        }
                    }
                });
                ui.add_space(gap);
            }

            if skin_count > 6 {
                let toggle_label = if self.show_all_skins {
                    "Show fewer".to_string()
                } else {
                    format!("Show all {skin_count}")
                };
                if button(ui, p, ButtonVariant::Subtle, &toggle_label, true, false).clicked() {
                    self.show_all_skins = !self.show_all_skins;
                }
            }
        }

        // 5. Specs: 2-column grid in Inter with normalized units, hide empty rows, no monospace
        let specs: Vec<(&str, String)> = [
            ("Power", crate::specs::normalize_bhp(&car.specs.bhp)),
            ("Torque", crate::specs::normalize_torque(&car.specs.torque)),
            ("Weight", crate::specs::normalize_weight(&car.specs.weight)),
            (
                "Power / weight",
                crate::specs::normalize_pwratio(&car.specs.pwratio),
            ),
            (
                "Top speed",
                crate::specs::normalize_topspeed(&car.specs.topspeed),
            ),
            (
                "0–100",
                crate::specs::normalize_accel(&car.specs.acceleration),
            ),
        ]
        .into_iter()
        .filter_map(|(k, v)| v.map(|val| (k, val)))
        .collect();

        if !specs.is_empty() {
            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Specifications")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::XS);
            egui::Grid::new("ui_car_specs")
                .num_columns(2)
                .spacing(Vec2::new(Spacing::XL, Spacing::XS))
                .show(ui, |ui| {
                    for (label, val) in specs {
                        ui.label(
                            RichText::new(label)
                                .font(TypeScale::body())
                                .color(p.text_secondary),
                        );
                        ui.label(
                            RichText::new(val)
                                .font(FontId::new(TypeScale::BODY, semibold_family()))
                                .color(p.text_primary),
                        );
                        ui.end_row();
                    }
                });
        }

        // Interactive Dyno Chart (powerCurve / torqueCurve from ui_car.json)
        if car.power_curve.len() >= 2 || car.torque_curve.len() >= 2 {
            ui.add_space(Spacing::MD);
            crate::dyno::show_dyno_chart(
                ui,
                p,
                motion,
                &car.id,
                &car.power_curve,
                &car.torque_curve,
            );
        }

        // 6. Description clamped to 3 lines with "More"
        if !car.description.trim().is_empty() {
            ui.add_space(Spacing::LG);
            let cleaned = car
                .description
                .replace("<br/>", "\n")
                .replace("<br />", "\n")
                .replace("<br>", "\n");
            let text = cleaned.trim();
            let avail_w = ui.available_width();
            let full_galley = ui.painter().layout(
                text.to_string(),
                TypeScale::body(),
                p.text_secondary,
                avail_w,
            );
            let needs_clamp = full_galley.rows.len() > 3;

            if needs_clamp && !self.expand_description {
                let clamped = clamp_to_lines(text, &full_galley, 3);
                ui.label(
                    RichText::new(clamped)
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                if button(ui, p, ButtonVariant::Subtle, "More", true, false).clicked() {
                    self.expand_description = true;
                }
            } else {
                ui.label(
                    RichText::new(text)
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                if needs_clamp
                    && button(ui, p, ButtonVariant::Subtle, "Less", true, false).clicked()
                {
                    self.expand_description = false;
                }
            }
        }

        // 7. Folder path / author
        ui.add_space(Spacing::LG);
        if !car.author.is_empty() {
            ui.label(
                RichText::new(format!("Author: {}", car.author))
                    .font(TypeScale::caption())
                    .color(p.text_muted),
            );
        }
        ui.label(
            RichText::new(car.dir.to_string_lossy())
                .font(TypeScale::caption())
                .color(p.text_muted),
        );
    }

    fn show_track_detail<'a, F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'a>,
        get_thumb: &mut F,
        actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let Some(track_idx) = self.selected_track.filter(|&i| i < snap.tracks.len()) else {
            let _ = empty_state(
                ui,
                p,
                "No track selected",
                "Pick a track from the library to inspect.",
                None,
            );
            return;
        };
        let track = &snap.tracks[track_idx];
        let active_layout = track.layouts.get(self.selected_layout);
        let active_preview = active_layout
            .and_then(|l| l.preview.as_deref())
            .or(track.preview.as_deref());
        let tex = active_preview.and_then(&mut *get_thumb);

        let w = ui.available_width();
        let h = (w * 9.0 / 16.0).round();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        paint_image_or_placeholder(
            ui,
            p,
            motion,
            Id::new(("hero_track", track_idx, self.selected_layout)),
            rect,
            CornerRadius::same(Radius::LG),
            tex.as_ref(),
        );

        ui.add_space(Spacing::MD);
        ui.label(
            RichText::new(&track.name)
                .font(FontId::new(TypeScale::TITLE, semibold_family()))
                .color(p.text_primary),
        );
        ui.label(
            RichText::new(join_meta(&[&track.country, &track.city]))
                .font(TypeScale::body())
                .color(p.text_secondary),
        );

        ui.add_space(Spacing::MD);
        let is_fav = snap.favorite_tracks.contains(&track.id);
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                p,
                ButtonVariant::Primary,
                tr(self.locale, "drive-here"),
                true,
                false,
            )
            .clicked()
            {
                self.drive_form.track_id = track.id.clone();
                self.drive_form.layout_id = active_layout.map(|l| l.id.clone());
                self.drive_form_seeded = true;
                self.section = Section::Drive;
            }
            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                if is_fav {
                    "★ Favourited"
                } else {
                    "☆ Favourite"
                },
                true,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::ToggleFavoriteTrack(track.id.clone()));
            }
            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                tr(self.locale, "btn-open-folder"),
                true,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::OpenFolder(track.dir.clone()));
            }
        });

        // Layout picker: one tile per layout showing its track map (outline), 3 per row.
        if !track.layouts.is_empty() {
            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new(format!("Layouts ({})", track.layouts.len()))
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::SM);

            let gap = Spacing::SM;
            let cols = 3usize;
            let avail_w = ui.available_width().max(240.0);
            let tile_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
            let img_h = (tile_w * 0.62).round();
            let max_label_chars = ((tile_w / 7.2) as usize).max(10);
            let img_radius = CornerRadius {
                nw: Radius::MD,
                ne: Radius::MD,
                sw: 0,
                se: 0,
            };

            for row_start in (0..track.layouts.len()).step_by(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (i, layout) in track.layouts.iter().enumerate().skip(row_start).take(cols) {
                        let selected = self.selected_layout == i;
                        let (trect, tresp) =
                            ui.allocate_exact_size(Vec2::new(tile_w, img_h + 24.0), Sense::click());
                        let bg = if selected {
                            p.accent_subtle
                        } else if tresp.hovered() {
                            p.bg_elevated
                        } else {
                            p.bg_canvas
                        };
                        ui.painter()
                            .rect_filled(trect, CornerRadius::same(Radius::MD), bg);

                        let img_rect = Rect::from_min_size(trect.min, Vec2::new(tile_w, img_h));
                        let outline_tex = layout.outline.as_deref().and_then(&mut *get_thumb);
                        if let Some(t) = outline_tex.as_ref() {
                            let tint = if selected {
                                p.accent_text
                            } else {
                                p.text_primary
                            };
                            paint_outline(ui, p, img_rect, img_radius, t, tint, 8.0);
                        } else {
                            // No outline image: fall back to the layout's preview photo.
                            let ptex = layout.preview.as_deref().and_then(&mut *get_thumb);
                            paint_image_or_placeholder(
                                ui,
                                p,
                                motion,
                                Id::new(("layout_t", track_idx, i)),
                                img_rect,
                                img_radius,
                                ptex.as_ref(),
                            );
                        }

                        ui.painter().text(
                            Pos2::new(trect.left() + 6.0, img_rect.bottom() + 5.0),
                            Align2::LEFT_TOP,
                            truncate_chars(&layout.name, max_label_chars),
                            TypeScale::caption(),
                            if selected {
                                p.text_primary
                            } else {
                                p.text_secondary
                            },
                        );
                        let stroke = if selected {
                            Stroke::new(1.5, p.focus_ring)
                        } else {
                            Stroke::new(1.0, p.border_subtle)
                        };
                        ui.painter().rect_stroke(
                            trect,
                            CornerRadius::same(Radius::MD),
                            stroke,
                            StrokeKind::Inside,
                        );
                        if tresp.on_hover_text(&layout.name).clicked() {
                            self.selected_layout = i;
                        }
                    }
                });
                ui.add_space(gap);
            }
        }

        // Single-layout tracks get no layout tiles, so show their map on its own.
        let map_path = track
            .layouts
            .is_empty()
            .then_some(track.outline.as_deref())
            .flatten();
        if let Some(map_tex) = map_path.and_then(&mut *get_thumb) {
            ui.add_space(Spacing::MD);
            ui.label(
                RichText::new("Track map")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::SM);
            let w = ui.available_width();
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(w, (w * 0.45).round()), Sense::hover());
            paint_outline(
                ui,
                p,
                rect,
                CornerRadius::same(Radius::LG),
                &map_tex,
                p.text_primary,
                Spacing::LG,
            );
        }

        let length_raw = active_layout
            .map(|l| l.length.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(track.length.as_str());
        let length_m = active_layout.and_then(|l| l.length_m).or(track.length_m);
        let length = format_track_length(length_raw, length_m);
        let length = length.as_str();
        let pitboxes = active_layout
            .map(|l| l.pitboxes.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(track.pitboxes.as_str());
        if !length.is_empty() || !pitboxes.is_empty() {
            ui.add_space(Spacing::MD);
            egui::Grid::new("ui_track_specs")
                .num_columns(2)
                .spacing(Vec2::new(Spacing::LG, Spacing::XS))
                .show(ui, |ui| {
                    if !length.is_empty() {
                        ui.label(
                            RichText::new("Length")
                                .font(TypeScale::body())
                                .color(p.text_secondary),
                        );
                        ui.label(
                            RichText::new(length)
                                .font(TypeScale::mono_body())
                                .color(p.text_primary),
                        );
                        ui.end_row();
                    }
                    if !pitboxes.is_empty() {
                        ui.label(
                            RichText::new("Pitboxes")
                                .font(TypeScale::body())
                                .color(p.text_secondary),
                        );
                        ui.label(
                            RichText::new(pitboxes)
                                .font(TypeScale::mono_body())
                                .color(p.text_primary),
                        );
                        ui.end_row();
                    }
                });
        }

        ui.add_space(Spacing::MD);
        ui.label(
            RichText::new(track.dir.to_string_lossy())
                .font(TypeScale::mono_caption())
                .color(p.text_muted),
        );
    }

    fn show_settings(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        self.last_visible_items = 0;
        ScrollArea::vertical().show(ui, |ui| {
            ui.set_max_width(680.0);
            ui.label(
                RichText::new(tr(self.locale, "nav-settings"))
                    .font(FontId::new(TypeScale::TITLE, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::MD);

            // Folders
            ui.label(
                RichText::new("Assetto Corsa Folder")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.settings_path_input).desired_width(400.0),
                );
                if button(ui, p, ButtonVariant::Primary, "Save & Rescan", true, false).clicked() {
                    actions.push(UiAction::SetAcPath(self.settings_path_input.clone()));
                }
            });
            if let Some(err) = snap.path_error {
                ui.add_space(Spacing::XS);
                callout(
                    ui,
                    p,
                    StatusKind::Error,
                    tr(self.locale, "err-invalid-folder-title"),
                    tr(self.locale, err),
                );
            }

            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Appearance")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.horizontal(|ui| {
                if filter_chip(ui, p, "Dark", self.theme_mode == ThemeMode::Dark).clicked() {
                    self.theme_mode = ThemeMode::Dark;
                    apply_theme(ctx, self.theme_mode);
                }
                if filter_chip(ui, p, "Light", self.theme_mode == ThemeMode::Light).clicked() {
                    self.theme_mode = ThemeMode::Light;
                    apply_theme(ctx, self.theme_mode);
                }
            });
            ui.add_space(Spacing::SM);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("UI Scale:")
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                for &(label, s) in &[("75%", 0.75), ("100%", 1.0), ("150%", 1.5), ("200%", 2.0)] {
                    if filter_chip(ui, p, label, (self.ui_scale - s).abs() < 0.01).clicked() {
                        self.ui_scale = s;
                    }
                }
            });
            ui.add_space(Spacing::XS);
            ui.checkbox(&mut self.reduce_motion, "Reduce motion");

            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Language")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.horizontal_wrapped(|ui| {
                for loc in Locale::ALL {
                    if filter_chip(ui, p, loc.label(), self.locale == loc).clicked() {
                        self.locale = loc;
                    }
                }
            });

            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Controls (Gamepad)")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            let gp = self
                .gamepad
                .connected_name()
                .unwrap_or_else(|| "No controller connected".into());
            ui.label(
                RichText::new(gp)
                    .font(TypeScale::body())
                    .color(p.text_secondary),
            );

            ui.add_space(Spacing::LG);
            callout(
                ui,
                p,
                StatusKind::Info,
                "In-game settings",
                "In-game graphics, audio, and FFB settings are planned for after v1.0.",
            );
        });
    }

    fn show_overlays(
        &mut self,
        ctx: &egui::Context,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        if self.show_cmd_palette {
            egui::Window::new("Command Palette")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 72.0))
                .default_width(540.0)
                .show(ctx, |ui| {
                    let id = Id::new("cmd_palette_input");
                    search_bar(
                        ui,
                        p,
                        id,
                        &mut self.cmd_query,
                        tr(self.locale, "cmd-palette-placeholder"),
                        500.0,
                    );
                    ui.memory_mut(|m| m.request_focus(id));
                    ui.add_space(Spacing::SM);

                    let q = self.cmd_query.trim().to_ascii_lowercase();
                    // Fuzzy-rank cars and tracks once per query change, not every frame.
                    if self.cmd_cache_query.as_deref() != Some(q.as_str()) {
                        self.cmd_car_hits = self
                            .search
                            .rank(&q, snap.cars.iter().map(|c| c.search_text.as_str()));
                        self.cmd_car_hits.truncate(10);
                        self.cmd_track_hits = self
                            .search
                            .rank(&q, snap.tracks.iter().map(|t| t.search_text.as_str()));
                        self.cmd_track_hits.truncate(6);
                        self.cmd_cache_query = Some(q.clone());
                    }
                    ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        // Quick actions
                        if (q.is_empty() || "rescan library".contains(&q))
                            && button(
                                ui,
                                p,
                                ButtonVariant::Subtle,
                                "Action · Rescan library",
                                true,
                                false,
                            )
                            .clicked()
                        {
                            actions.push(UiAction::Rescan);
                            self.show_cmd_palette = false;
                        }
                        if (q.is_empty() || "toggle theme dark light".contains(&q))
                            && button(
                                ui,
                                p,
                                ButtonVariant::Subtle,
                                "Action · Toggle Dark / Light theme",
                                true,
                                false,
                            )
                            .clicked()
                        {
                            self.theme_mode = match self.theme_mode {
                                ThemeMode::Dark => ThemeMode::Light,
                                ThemeMode::Light => ThemeMode::Dark,
                            };
                            apply_theme(ctx, self.theme_mode);
                            self.show_cmd_palette = false;
                        }
                        for &i in &self.cmd_car_hits {
                            let Some(car) = snap.cars.get(i) else {
                                continue;
                            };
                            let label = format!("Car · {} ({})", car.name, car.brand);
                            if button(ui, p, ButtonVariant::Subtle, &label, true, false).clicked() {
                                self.section = Section::Library;
                                self.library_tab = LibraryTab::Cars;
                                self.selected_car = Some(i);
                                self.selected_skin = 0;
                                self.show_cmd_palette = false;
                            }
                        }
                        for &i in &self.cmd_track_hits {
                            let Some(track) = snap.tracks.get(i) else {
                                continue;
                            };
                            let label = format!("Track · {}", track.name);
                            if button(ui, p, ButtonVariant::Subtle, &label, true, false).clicked() {
                                self.section = Section::Library;
                                self.library_tab = LibraryTab::Tracks;
                                self.selected_track = Some(i);
                                self.selected_layout = 0;
                                self.show_cmd_palette = false;
                            }
                        }
                    });
                });
        }

        if self.show_shortcuts {
            egui::Window::new("Keyboard & Gamepad Shortcuts")
                .open(&mut self.show_shortcuts)
                .resizable(false)
                .default_width(440.0)
                .show(ctx, |ui| {
                    egui::Grid::new("shortcuts_grid")
                        .num_columns(2)
                        .striped(true)
                        .show(ui, |ui| {
                            for (k, desc) in [
                                ("Ctrl+K", "Open Command Palette"),
                                ("?", "Toggle this help overlay"),
                                ("F12", "Toggle Performance Debug HUD"),
                                ("1 – 6", "Switch Sidebar section"),
                                ("/", "Focus Library search"),
                                ("G", "Toggle Grid / List view"),
                                ("Esc", "Close overlay / clear search"),
                                ("D-Pad / Stick", "Move gamepad focus"),
                                ("A / B", "Select / Back"),
                                ("LB / RB", "Previous / Next sidebar section"),
                            ] {
                                ui.label(
                                    RichText::new(k)
                                        .font(TypeScale::mono_body())
                                        .color(p.accent_text),
                                );
                                ui.label(
                                    RichText::new(desc)
                                        .font(TypeScale::body())
                                        .color(p.text_primary),
                                );
                                ui.end_row();
                            }
                        });
                });
        }

        if self.show_warnings {
            egui::Window::new("Metadata Warnings")
                .open(&mut self.show_warnings)
                .default_size([560.0, 320.0])
                .show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| {
                        for w in snap.warnings {
                            ui.label(
                                RichText::new(format!("• {w}"))
                                    .font(TypeScale::body())
                                    .color(p.text_secondary),
                            );
                        }
                    });
                });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_real_card(
    ui: &mut Ui,
    p: &Palette,
    motion: Motion,
    id: Id,
    title: &str,
    subtitle: &str,
    tex: Option<&TextureHandle>,
    selected: bool,
    multi_selected: bool,
    focused: bool,
    size: Vec2,
    img_h: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if selected || multi_selected {
        p.accent_subtle
    } else if resp.hovered() {
        p.bg_elevated
    } else {
        p.bg_surface
    };
    let border = if selected || multi_selected {
        Stroke::new(1.5, p.focus_ring)
    } else {
        Stroke::new(1.0, p.border_subtle)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(Radius::LG), bg);

    let img_rect = Rect::from_min_size(rect.min, Vec2::new(size.x, img_h));
    paint_image_or_placeholder(
        ui,
        p,
        motion,
        id.with("img"),
        img_rect,
        CornerRadius {
            nw: Radius::LG,
            ne: Radius::LG,
            sw: 0,
            se: 0,
        },
        tex,
    );

    let tx = rect.left() + Spacing::MD;
    ui.painter().text(
        Pos2::new(tx, img_rect.bottom() + 10.0),
        Align2::LEFT_TOP,
        truncate_chars(title, 28),
        FontId::new(TypeScale::SUBHEAD, semibold_family()),
        p.text_primary,
    );
    ui.painter().text(
        Pos2::new(tx, img_rect.bottom() + 31.0),
        Align2::LEFT_TOP,
        truncate_chars(subtitle, 34),
        TypeScale::body(),
        p.text_secondary,
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(Radius::LG),
        border,
        StrokeKind::Inside,
    );
    if focused || resp.has_focus() {
        paint_focus_ring(ui, p, rect, CornerRadius::same(Radius::LG));
    }
    resp
}

#[allow(clippy::too_many_arguments)]
fn draw_real_row(
    ui: &mut Ui,
    p: &Palette,
    motion: Motion,
    id: Id,
    title: &str,
    subtitle: &str,
    right_meta: &str,
    tex: Option<&TextureHandle>,
    selected: bool,
    focused: bool,
    height: f32,
) -> egui::Response {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let bg = if selected {
        p.accent_subtle
    } else if resp.hovered() {
        p.bg_elevated
    } else {
        p.bg_surface
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(Radius::MD),
        bg,
        Stroke::new(
            1.0,
            if selected {
                p.focus_ring
            } else {
                p.border_subtle
            },
        ),
        StrokeKind::Inside,
    );
    let thumb_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, rect.top() + 5.0),
        Vec2::new(82.0, height - 10.0),
    );
    paint_image_or_placeholder(
        ui,
        p,
        motion,
        id.with("img"),
        thumb_rect,
        CornerRadius::same(Radius::SM),
        tex,
    );

    let tx = thumb_rect.right() + Spacing::MD;
    ui.painter().text(
        Pos2::new(tx, rect.top() + 10.0),
        Align2::LEFT_TOP,
        title,
        FontId::new(TypeScale::SUBHEAD, semibold_family()),
        p.text_primary,
    );
    ui.painter().text(
        Pos2::new(tx, rect.top() + 30.0),
        Align2::LEFT_TOP,
        subtitle,
        TypeScale::body(),
        p.text_secondary,
    );
    if !right_meta.is_empty() {
        ui.painter().text(
            Pos2::new(rect.right() - Spacing::MD, rect.center().y),
            Align2::RIGHT_CENTER,
            right_meta,
            TypeScale::mono_caption(),
            p.text_secondary,
        );
    }
    if focused || resp.has_focus() {
        paint_focus_ring(ui, p, rect, CornerRadius::same(Radius::MD));
    }
    resp
}

fn paint_image_or_placeholder(
    ui: &mut Ui,
    p: &Palette,
    motion: Motion,
    id: Id,
    rect: Rect,
    rounding: CornerRadius,
    tex: Option<&TextureHandle>,
) {
    ui.painter().rect_filled(rect, rounding, p.bg_elevated);
    if let Some(t) = tex {
        let alpha = ui.ctx().animate_bool_with_time(id, true, motion.standard());
        let tint = Color32::from_rgba_unmultiplied(255, 255, 255, (alpha * 255.0) as u8);
        egui::Image::new(t)
            .fit_to_exact_size(rect.size())
            .corner_radius(rounding)
            .tint(tint)
            .paint_at(ui, rect);
    }
}

/// Paint a track outline (white line art on transparency) aspect-fit inside `rect`,
/// tinted so it reads in both light and dark themes.
fn paint_outline(
    ui: &Ui,
    p: &Palette,
    rect: Rect,
    rounding: CornerRadius,
    tex: &TextureHandle,
    tint: Color32,
    padding: f32,
) {
    ui.painter().rect_filled(rect, rounding, p.bg_elevated);
    let inner = rect.shrink(padding);
    let size = tex.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 || inner.width() <= 0.0 || inner.height() <= 0.0 {
        return;
    }
    let scale = (inner.width() / size.x).min(inner.height() / size.y);
    let fitted = Rect::from_center_size(inner.center(), size * scale);
    ui.painter().image(
        tex.id(),
        fitted,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        tint,
    );
}

/// Show a track length with units: keep modder text that already has a unit
/// (`"5.8 km"`, `"3.6 mi"`), otherwise format the parsed metres (`"5167"` → `"5.17 km"`).
fn format_track_length(raw: &str, length_m: Option<f32>) -> String {
    let raw = raw.trim();
    let has_unit = raw.chars().any(|c| c.is_alphabetic());
    match length_m {
        Some(m) if !has_unit && m > 0.0 => {
            if m >= 1000.0 {
                format!("{:.2} km", m / 1000.0)
            } else {
                format!("{m:.0} m")
            }
        }
        _ => raw.to_string(),
    }
}

fn combo_opt(
    ui: &mut Ui,
    id: &str,
    label: &str,
    selected: &mut Option<String>,
    options: &[String],
) -> bool {
    let before = selected.clone();
    let display = selected.as_deref().unwrap_or(label);
    egui::ComboBox::from_id_salt(id)
        .selected_text(display)
        .width(120.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, None, format!("All ({label})"));
            for opt in options {
                ui.selectable_value(selected, Some(opt.clone()), opt);
            }
        });
    *selected != before
}

/// Distinct non-empty values, merged case-insensitively (first spelling wins), sorted.
fn unique_sorted<'a>(iter: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for s in iter.map(str::trim).filter(|s| !s.is_empty()) {
        seen.entry(s.to_lowercase())
            .or_insert_with(|| s.to_string());
    }
    seen.into_values().collect()
}

fn join_meta(parts: &[&str]) -> String {
    parts
        .iter()
        .copied()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn clamp_to_lines(text: &str, galley: &egui::Galley, max_lines: usize) -> String {
    let char_count: usize = galley
        .rows
        .iter()
        .take(max_lines)
        .map(|r| r.glyphs.len())
        .sum();
    let trimmed: String = text
        .chars()
        .take(char_count.saturating_sub(2))
        .collect::<String>()
        .trim_end()
        .to_string();
    format!("{trimmed}…")
}

#[cfg(test)]
mod tests {
    use super::*;
    use scrutineer_content::CarSpecs;

    fn car(id: &str, brand: &str) -> Car {
        Car {
            id: id.into(),
            dir: PathBuf::new(),
            name: format!("{brand} {id}"),
            brand: brand.into(),
            class: "race".into(),
            country: String::new(),
            author: String::new(),
            year: None,
            year_num: None,
            tags: Vec::new(),
            description: String::new(),
            specs: CarSpecs::default(),
            power_curve: Vec::new(),
            torque_curve: Vec::new(),
            skins: Vec::new(),
            preview: None,
            badge: None,
            search_text: format!("{brand} {id}"),
        }
    }

    fn track(id: &str) -> Track {
        Track {
            id: id.into(),
            dir: PathBuf::new(),
            name: id.into(),
            country: "Italy".into(),
            city: String::new(),
            length: String::new(),
            length_m: None,
            pitboxes: String::new(),
            pitboxes_num: None,
            tags: Vec::new(),
            description: String::new(),
            layouts: Vec::new(),
            preview: None,
            outline: None,
            search_text: id.into(),
        }
    }

    struct Host {
        ctx: egui::Context,
        cars: Vec<Car>,
        tracks: Vec<Track>,
        favs: HashSet<String>,
        aliases: HashMap<String, String>,
        data_generation: u64,
        state_generation: u64,
    }

    impl Host {
        fn new(cars: Vec<Car>, tracks: Vec<Track>) -> Self {
            let ctx = egui::Context::default();
            crate::fonts::install_fonts(&ctx);
            Self {
                ctx,
                cars,
                tracks,
                favs: HashSet::new(),
                aliases: HashMap::new(),
                data_generation: 1,
                state_generation: 1,
            }
        }

        fn frame(&self, ui: &mut ScrutineerUi) -> Vec<UiAction> {
            let snap = UiSnapshot {
                data_generation: self.data_generation,
                state_generation: self.state_generation,
                first_run_complete: true,
                detected_ac_dir: Some(Path::new("C:/ac")),
                detected_docs_dir: None,
                path_error: None,
                scanning: false,
                last_elapsed: None,
                platform_label: "test",
                cars: &self.cars,
                tracks: &self.tracks,
                warnings: &[],
                favorite_cars: &self.favs,
                favorite_tracks: &self.favs,
                thumb_cache_mb: 0.0,
                active_jobs: 0,
                detail_panel_width: None,
                brand_aliases: &self.aliases,
                smart_lists: &[],
                drive_status: &DriveStatus::Idle,
                weathers: &[],
                features: GameFeatures::default(),
                recent_cars: &[],
                recent_tracks: &[],
                last_drive: None,
                driver_name: "Player",
                nationality: "",
            };
            let mut actions = Vec::new();
            let _ = self.ctx.run(egui::RawInput::default(), |ctx| {
                actions = ui.update(ctx, &snap, |_| None);
            });
            actions
        }
    }

    #[test]
    fn selection_follows_car_id_across_rescan_with_same_count() {
        let mut host = Host::new(vec![car("a", "Abarth"), car("b", "BMW")], vec![]);
        let mut ui = ScrutineerUi::new();
        host.frame(&mut ui);
        ui.selected_car = Some(1);
        host.frame(&mut ui);

        // Rescan: same number of cars, different order.
        host.cars = vec![car("b", "BMW"), car("a", "Abarth")];
        host.data_generation += 1;
        host.frame(&mut ui);
        assert_eq!(ui.selected_car, Some(0));
        assert_eq!(host.cars[ui.selected_car.unwrap()].id, "b");
    }

    #[test]
    fn unfavouriting_refreshes_favourites_filter() {
        let mut host = Host::new(vec![car("a", "Abarth"), car("b", "BMW")], vec![]);
        host.favs.insert("a".into());
        let mut ui = ScrutineerUi::new();
        ui.favorites_only = true;
        host.frame(&mut ui);
        assert_eq!(ui.filtered_cars, vec![0]);

        host.favs.clear();
        host.state_generation += 1;
        host.frame(&mut ui);
        assert!(ui.filtered_cars.is_empty());
    }

    #[test]
    fn car_only_tokens_do_not_empty_track_results() {
        let host = Host::new(
            vec![car("a", "Ferrari")],
            vec![track("monza"), track("imola")],
        );
        let mut ui = ScrutineerUi::new();
        ui.set_query_string("brand:Ferrari power>500".into());
        host.frame(&mut ui);
        assert_eq!(ui.filtered_tracks.len(), 2);
    }

    #[test]
    fn track_length_gets_units() {
        assert_eq!(format_track_length("5167", Some(5167.0)), "5.17 km");
        assert_eq!(format_track_length("850", Some(850.0)), "850 m");
        assert_eq!(format_track_length("5.8 km", Some(5800.0)), "5.8 km");
        assert_eq!(format_track_length("", None), "");
    }

    #[test]
    fn preferences_roundtrip_and_clamp_scale() {
        let ctx = egui::Context::default();
        let mut ui = ScrutineerUi::new();
        assert_eq!(ui.preferences(), Preferences::default());
        let prefs = Preferences {
            theme_mode: ThemeMode::Light,
            ui_scale: 9.0,
            reduce_motion: true,
            locale: Locale::Hu,
        };
        ui.apply_preferences(&ctx, prefs);
        assert_eq!(
            ui.preferences(),
            Preferences {
                ui_scale: 3.0,
                ..prefs
            }
        );
    }
}

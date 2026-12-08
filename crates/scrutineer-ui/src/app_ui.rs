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
    paint_focus_ring, search_bar, segmented_tabs, sidebar_nav_item_with, skeleton_card,
    status_badge, status_bar_with_update, toggle_switch,
};
use crate::copy::{txt, txtf};
use crate::filters::{
    BrandPickerEvent, BrandPickerState, facet_chip, show_active_filter_chips,
    show_brand_picker_popover, show_extended_filters,
};
use crate::fonts::semibold_family;
use crate::gamepad::{GamepadInput, NavAction};
use crate::theme::{Motion, Palette, Radius, Spacing, ThemeMode, TypeScale, apply_theme};
use scrutineer_evo::EvoMod;
use scrutineer_install::{ArchivePreview, DisabledMod, ModKind, ReplayEntry, SetupEntry};
use scrutineer_launch::{
    AcFfbSettings, AcGameSettings, AcVideoAudio, AssistsConfig, DriveOutcome, DriveRequest,
    GameFeatures, WeatherPreset,
};
use scrutineer_online::{ServerInfo, ServerLiveDetails};

mod chrome;
mod detail;
mod drive;
mod evo;
mod first_run;
mod library;
mod mods;
mod online;
mod settings;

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

    fn icon(self) -> crate::icons::NavIcon {
        match self {
            Self::Drive => crate::icons::NavIcon::Drive,
            Self::Library => crate::icons::NavIcon::Library,
            Self::Online => crate::icons::NavIcon::Online,
            Self::Mods => crate::icons::NavIcon::Mods,
            Self::Evo => crate::icons::NavIcon::Evo,
            Self::Settings => crate::icons::NavIcon::Settings,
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
    /// Open a native OS folder picker dialog for the Assetto Corsa install directory.
    BrowseAcPath,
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
    /// Appearance settings changed and should be persisted.
    SetPreferences(Preferences),
    /// Write `race.ini` and start Assetto Corsa with this session.
    StartDrive(Box<DriveRequest>),
    /// Inspect a dropped `.zip` / `.7z` archive in the background.
    DropArchive(PathBuf),
    /// Toggle whether an item in the pending archive preview is selected for install.
    ToggleArchiveItem(usize),
    /// Extract the selected items from the pending archive.
    InstallPendingArchive,
    /// Clear the pending archive preview without extracting.
    DismissArchivePreview,
    /// Move a car/track/app between active and disabled folders.
    SetModEnabled {
        kind: ModKind,
        id: String,
        enabled: bool,
    },
    /// Permanently delete a disabled mod folder.
    DeleteDisabledMod {
        kind: ModKind,
        id: String,
    },
    /// Undo the last disable/enable/install action shown in the toast.
    UndoLastToast,
    /// Refresh the Kunos online lobby list (or cache) and probe pings.
    RefreshOnline,
    /// Query a server directly by `ip:http_port`.
    ProbeDirectServer(String),
    /// Star / unstar an online server by `ip:port` key.
    ToggleFavoriteServer(String),
    /// Join an online server via `[REMOTE]` in `race.ini`.
    JoinServer {
        server: Box<ServerInfo>,
        car_id: String,
        skin_id: String,
        password: String,
        extended_physics: bool,
        csp_features: Option<String>,
    },
    /// Open an external `http://` or `https://` URL (e.g. server mod download link).
    OpenUrl(String),
    /// Fetch live player list and car slots from `http://<ip>:<cport>/JSON|`.
    InspectServer {
        ip: String,
        cport: u16,
    },
    /// Clear SQLite scan cache, disk thumbnails, and online server cache, then rescan.
    ClearCaches,
    /// Save Assetto Corsa `video.ini` and `audio.ini` losslessly.
    SaveVideoAudio(AcVideoAudio),
    /// Save Assetto Corsa `controls.ini` `[FF]` losslessly.
    SaveFfb(AcFfbSettings),
    /// Save Assetto Corsa `assists.ini` losslessly.
    SaveAssists(AssistsConfig),
    /// Update a single CSP extension setting (`cfg/extension/<file>` `[section] key=value`).
    SaveCspSetting {
        file: String,
        section: String,
        key: String,
        value: String,
    },
    /// Delete a replay file from `Documents/Assetto Corsa/replay`.
    DeleteReplay(PathBuf),
    /// Install a dropped `.kspkg` car mod into AC EVO's `Saved Games/ACE/mods`.
    InstallEvoKspkg(PathBuf),
    /// Enable or disable an AC EVO `.kspkg` car mod.
    SetEvoModEnabled {
        file_name: String,
        enabled: bool,
    },
    /// Permanently delete a disabled AC EVO `.kspkg` file.
    DeleteDisabledEvoMod(String),
    /// Check GitHub Releases in the background for a newer version of Scrutineer.
    CheckForUpdates,
}

/// Non-blocking GitHub Releases update-check state, owned by the host.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        url: String,
    },
    Error(String),
}

/// State of the Quick Drive game process, owned by the host.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum DriveStatus {
    #[default]
    Idle,
    Running,
    Finished(DriveOutcome),
    /// `key` is a copy ID (see `copy::txt`); `detail` is untranslated technical detail (e.g. an OS error).
    Failed {
        key: &'static str,
        detail: Option<String>,
    },
}

/// User-facing appearance & input settings, persisted by `apps/desktop`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preferences {
    pub theme_mode: ThemeMode,
    pub ui_scale: f32,
    pub reduce_motion: bool,
    pub gamepad_enabled: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
            ui_scale: 1.0,
            reduce_motion: false,
            gamepad_enabled: true,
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
    /// Message ID (see `copy::txt`) describing why the chosen AC folder was rejected.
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
    /// Disabled mods in `cars_disabled` / `tracks_disabled` / `apps/python_disabled`.
    pub disabled_mods: &'a [DisabledMod],
    /// Archive currently inspected and awaiting user confirmation.
    pub pending_archive: Option<&'a ArchivePreview>,
    /// True while inspecting or extracting a mod archive in the background.
    pub installing: bool,
    /// Last mod install / disable / delete error, if any.
    pub install_error: Option<&'a str>,
    /// Active undoable toast message (e.g. "Disabled Nissan Skyline").
    pub undo_toast: Option<&'a str>,
    /// Online servers from the lobby or direct probe.
    pub online_generation: u64,
    pub online_servers: &'a [ServerInfo],
    pub online_loading: bool,
    pub online_notice: Option<&'a str>,
    pub favorite_servers: &'a HashSet<String>,
    pub server_details: Option<&'a ServerLiveDetails>,
    pub server_details_loading: bool,
    /// Personal best valid lap times (ms) keyed by `(car_id, track_id, layout_id)`.
    pub best_laps: &'a HashMap<(String, String, String), u32>,
    /// Phase 6: AC EVO `.kspkg` car mods.
    pub evo_mods_dir: Option<&'a Path>,
    pub evo_mods: &'a [EvoMod],
    pub evo_error: Option<&'a str>,
    /// Core AC & CSP settings loaded from `cfg/*.ini`.
    pub ac_settings: &'a AcGameSettings,
    /// Per-mod disk sizes in bytes, keyed by `"car:<id>"` or `"track:<id>"`.
    pub mod_sizes: &'a HashMap<String, u64>,
    /// Replays in `Documents/Assetto Corsa/replay`.
    pub replays: &'a [ReplayEntry],
    /// Car setups in `Documents/Assetto Corsa/setups`.
    pub setups: &'a [SetupEntry],
    /// Extracted dominant livery accent colors per thumbnail path (for ambient hero glow).
    pub thumb_accents: &'a HashMap<PathBuf, Color32>,
    /// GitHub Releases update-check status.
    pub update_status: &'a UpdateStatus,
}

/// Pure UI state machine — performs zero disk or network I/O.
pub struct ScrutineerUi {
    pub theme_mode: ThemeMode,
    pub ui_scale: f32,
    pub reduce_motion: bool,
    pub gamepad_enabled: bool,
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
    cmd_hits: Vec<chrome::CmdHit>,
    cmd_selected: usize,
    /// Quick Drive form; seeded from the last session or the current selection.
    pub drive_form: DriveRequest,
    drive_form_seeded: bool,
    drive_ui: drive::DriveUiState,
    evo_ui: evo::EvoUiState,
    mods_ui: mods::ModsUiState,
    online_ui: online::OnlineUiState,
    pub(crate) settings_tab: settings::SettingsTab,
    settings_ui: settings::SettingsUiState,
    pub(crate) ac_settings: AcGameSettings,
    ac_settings_seeded: bool,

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
            gamepad_enabled: true,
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
            cmd_hits: Vec::new(),
            cmd_selected: 0,
            drive_form: DriveRequest::default(),
            drive_form_seeded: false,
            drive_ui: drive::DriveUiState::default(),
            evo_ui: evo::EvoUiState::default(),
            mods_ui: mods::ModsUiState::default(),
            online_ui: online::OnlineUiState::default(),
            settings_tab: settings::SettingsTab::General,
            settings_ui: settings::SettingsUiState::default(),
            ac_settings: AcGameSettings::default(),
            ac_settings_seeded: false,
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

    /// Current appearance settings.
    pub fn preferences(&self) -> Preferences {
        Preferences {
            theme_mode: self.theme_mode,
            ui_scale: self.ui_scale,
            reduce_motion: self.reduce_motion,
            gamepad_enabled: self.gamepad_enabled,
        }
    }

    /// Restore persisted settings (call once at startup, before the first frame).
    pub fn apply_preferences(&mut self, ctx: &egui::Context, prefs: Preferences) {
        self.theme_mode = prefs.theme_mode;
        self.ui_scale = prefs.ui_scale.clamp(0.5, 3.0);
        self.reduce_motion = prefs.reduce_motion;
        self.gamepad_enabled = prefs.gamepad_enabled;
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
        if self.gamepad_enabled && self.gamepad.is_connected() {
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
        // Boost mouse-wheel scroll step (~2.2×) when not Ctrl-zooming so long pages
        // like Drive and Library scroll comfortably in a few notches.
        ctx.input_mut(|i| {
            if !i.modifiers.ctrl && !i.modifiers.command {
                i.smooth_scroll_delta.y *= 2.2;
                i.raw_scroll_delta.y *= 2.2;
            }
        });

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
            if !self.ac_settings_seeded
                || data_changed
                || (state_changed
                    && self.ac_settings.csp_modules.len() != snap.ac_settings.csp_modules.len())
            {
                self.ac_settings = snap.ac_settings.clone();
                self.ac_settings_seeded = true;
            }
        }
        if self.filters_dirty {
            self.refresh_filters(snap);
            self.filters_dirty = false;
        }

        let p = Palette::for_mode(self.theme_mode);
        let motion = Motion::new(self.reduce_motion);
        crate::motion::set_reduced(ctx, self.reduce_motion);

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
                    txt("status-scanning").to_string()
                } else if let Some(d) = snap.last_elapsed {
                    txtf(
                        "status-ready",
                        &[
                            ("cars", &snap.cars.len().to_string()),
                            ("tracks", &snap.tracks.len().to_string()),
                            ("ms", &format!("{:.0}", d.as_secs_f64() * 1000.0)),
                        ],
                    )
                } else {
                    txt("status-idle").to_string()
                };
                let update_ver = match snap.update_status {
                    UpdateStatus::Available { version, .. } => Some(version.as_str()),
                    _ => None,
                };
                if status_bar_with_update(
                    ui,
                    &p,
                    &job_text,
                    snap.scanning.then_some(0.5),
                    "AC1",
                    snap.platform_label,
                    update_ver,
                ) && let UpdateStatus::Available { url, .. } = snap.update_status
                {
                    actions.push(UiAction::OpenUrl(url.clone()));
                }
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
                ui.horizontal(|ui| {
                    let (bar_r, _) = ui.allocate_exact_size(Vec2::new(3.0, 28.0), Sense::hover());
                    ui.painter()
                        .rect_filled(bar_r, CornerRadius::same(2), p.accent_fill);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new("SCRUTINEER")
                                .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new("AC Launcher · v0.1")
                                .font(TypeScale::caption())
                                .color(p.text_muted),
                        );
                    });
                });
                ui.add_space(Spacing::MD);
                ui.separator();
                ui.add_space(Spacing::SM);

                // One indicator glides between items; painted under them via a placeholder.
                let indicator_bg = ui.painter().add(egui::Shape::Noop);
                let indicator_origin = ui.cursor().min;
                let indicator_bar = ui.painter().add(egui::Shape::Noop);
                for sec in Section::ALL {
                    let resp = sidebar_nav_item_with(
                        ui,
                        &p,
                        motion,
                        txt(sec.msg_id()),
                        Some(sec.icon()),
                        None,
                        self.section == sec,
                        false,
                    );
                    if self.section == sec {
                        let r = crate::motion::spring_rect_in(
                            ctx,
                            Id::new("sidebar_indicator"),
                            resp.rect,
                            indicator_origin,
                            crate::motion::SpringConfig::SNAPPY,
                        );
                        ui.painter().set(
                            indicator_bg,
                            egui::Shape::rect_filled(
                                r,
                                CornerRadius::same(Radius::MD),
                                p.accent_subtle,
                            ),
                        );
                        let bar = Rect::from_min_size(
                            Pos2::new(r.left(), r.top() + 6.0),
                            Vec2::new(3.0, (r.height() - 12.0).max(0.0)),
                        );
                        ui.painter().set(
                            indicator_bar,
                            egui::Shape::rect_filled(bar, CornerRadius::same(2), p.focus_ring),
                        );
                    }
                    if resp.clicked() {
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
                        txt("btn-rescan"),
                        !snap.scanning && snap.detected_ac_dir.is_some(),
                        false,
                    )
                    .clicked()
                    {
                        actions.push(UiAction::Rescan);
                    }
                });
            });

        // Right detail panel on Library, Mods (Installed), and Online screens
        let show_mod_detail =
            self.section == Section::Mods && self.mods_ui.tab == mods::ModsTab::Installed;
        let show_online_detail = self.section == Section::Online && !snap.online_servers.is_empty();
        if self.section == Section::Library || show_mod_detail || show_online_detail {
            let mod_sel = if show_mod_detail {
                self.resolve_selected_mod(snap)
            } else {
                None
            };
            let screen_w = ctx.screen_rect().width();
            let min_panel_w = if screen_w < 1100.0 { 320.0 } else { 360.0 };
            let max_panel_w = (screen_w * 0.38).clamp(min_panel_w, 560.0);
            let default_w = snap
                .detail_panel_width
                .unwrap_or(440.0)
                .clamp(min_panel_w, max_panel_w);
            let panel_resp = egui::SidePanel::right("library_detail_panel")
                .resizable(true)
                .default_width(default_w)
                .min_width(min_panel_w)
                .max_width(max_panel_w)
                .frame(
                    egui::Frame::NONE
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border_subtle))
                        .inner_margin(Margin::same(Spacing::LG as i8)),
                )
                .show(ctx, |ui| {
                    let detail_scroll_key: (&str, &str) = if show_online_detail {
                        (
                            "online",
                            self.online_ui.selected_key.as_deref().unwrap_or(""),
                        )
                    } else if show_mod_detail {
                        match mod_sel {
                            Some((ModKind::Car, idx)) => (
                                "mod_car",
                                snap.cars.get(idx).map(|c| c.id.as_str()).unwrap_or(""),
                            ),
                            Some((ModKind::Track, idx)) => (
                                "mod_track",
                                snap.tracks.get(idx).map(|t| t.id.as_str()).unwrap_or(""),
                            ),
                            _ => ("mod_none", ""),
                        }
                    } else {
                        match self.library_tab {
                            LibraryTab::Cars => (
                                "car",
                                self.selected_car
                                    .and_then(|i| snap.cars.get(i))
                                    .map(|c| c.id.as_str())
                                    .unwrap_or(""),
                            ),
                            LibraryTab::Tracks => (
                                "track",
                                self.selected_track
                                    .and_then(|i| snap.tracks.get(i))
                                    .map(|t| t.id.as_str())
                                    .unwrap_or(""),
                            ),
                        }
                    };
                    ScrollArea::vertical()
                        .id_salt(("detail_scroll", detail_scroll_key))
                        .auto_shrink([false; 2])
                        .show(ui, |ui| {
                            if show_online_detail {
                                self.show_online_detail(
                                    ui,
                                    &p,
                                    motion,
                                    snap,
                                    &mut get_thumb,
                                    &mut actions,
                                );
                            } else if show_mod_detail {
                                match mod_sel {
                                    Some((ModKind::Car, idx)) => {
                                        if self.selected_car != Some(idx) {
                                            self.selected_car = Some(idx);
                                            self.selected_skin = 0;
                                            self.show_all_skins = false;
                                            self.expand_description = false;
                                        }
                                        self.show_car_detail(
                                            ui,
                                            &p,
                                            motion,
                                            snap,
                                            &mut get_thumb,
                                            &mut actions,
                                        );
                                    }
                                    Some((ModKind::Track, idx)) => {
                                        if self.selected_track != Some(idx) {
                                            self.selected_track = Some(idx);
                                            self.selected_layout = 0;
                                            self.expand_description = false;
                                        }
                                        self.show_track_detail(
                                            ui,
                                            &p,
                                            motion,
                                            snap,
                                            &mut get_thumb,
                                            &mut actions,
                                        );
                                    }
                                    _ => {
                                        let _ = empty_state(
                                            ui,
                                            &p,
                                            "No mod selected",
                                            "Click any installed mod on the left to inspect its skins, layouts, and specs.",
                                            None,
                                        );
                                    }
                                }
                            } else {
                                match self.library_tab {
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
                                }
                            }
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
            .show(ctx, |ui| {
                // Page change: fade in and rise a few points.
                let t = crate::motion::appear(
                    ctx,
                    Id::new("page").with(self.section.index()),
                    0.0,
                    crate::motion::PAGE,
                );
                let mut child;
                let ui: &mut Ui = if t < 1.0 {
                    let rect = ui.max_rect().translate(crate::motion::rise(t, 14.0));
                    child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    child.multiply_opacity(t);
                    &mut child
                } else {
                    ui
                };
                match self.section {
                    Section::Library => self.show_library(
                        ui,
                        &p,
                        motion,
                        search_id,
                        snap,
                        &mut get_thumb,
                        &mut actions,
                    ),
                    Section::Settings => self.show_settings(ui, ctx, &p, snap, &mut actions),
                    Section::Drive => {
                        self.last_visible_items = 0;
                        self.show_drive(ui, &p, motion, snap, &mut get_thumb, &mut actions);
                    }
                    Section::Online => {
                        self.show_online(ui, &p, snap, &mut actions);
                    }
                    Section::Mods => {
                        self.show_mods(ui, &p, motion, snap, &mut get_thumb, &mut actions);
                    }
                    Section::Evo => {
                        self.show_evo(ui, &p, snap, &mut actions);
                    }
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

        // Global drag-and-drop archive install (anywhere in the window).
        let (hovered_files, dropped_files) = ctx.input(|i| {
            let hovered = !i.raw.hovered_files.is_empty();
            let dropped: Vec<PathBuf> = i
                .raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect();
            (hovered, dropped)
        });
        if hovered_files {
            let screen = ctx.screen_rect();
            egui::Area::new(Id::new("scrutineer_drop_overlay"))
                .order(egui::Order::Foreground)
                .fixed_pos(Pos2::new(screen.center().x - 220.0, screen.top() + 28.0))
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(p.bg_elevated)
                        .stroke(Stroke::new(2.0, p.focus_ring))
                        .corner_radius(CornerRadius::same(Radius::LG))
                        .inner_margin(Margin::symmetric(24, 14))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("Drop .zip, .7z, or EVO .kspkg file to install")
                                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                                    .color(p.text_primary),
                            );
                        });
                });
        }
        if let Some(path) = dropped_files.into_iter().next() {
            let is_kspkg = path
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("kspkg"));
            if is_kspkg {
                self.section = Section::Evo;
                actions.push(UiAction::InstallEvoKspkg(path));
            } else {
                self.section = Section::Mods;
                self.mods_ui.tab = mods::ModsTab::Queue;
                actions.push(UiAction::DropArchive(path));
            }
        }

        // Undo toast (bottom-right) + Ctrl+Z when not editing text.
        if let Some(msg) = snap.undo_toast {
            if !ctx.wants_keyboard_input()
                && ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Z))
            {
                actions.push(UiAction::UndoLastToast);
            }
            let screen = ctx.screen_rect();
            egui::Area::new(Id::new("scrutineer_undo_toast"))
                .order(egui::Order::Foreground)
                .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -44.0))
                .constrain_to(screen)
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(p.bg_elevated)
                        .stroke(Stroke::new(1.0, p.border_strong))
                        .corner_radius(CornerRadius::same(Radius::LG))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(msg)
                                        .font(TypeScale::body())
                                        .color(p.text_primary),
                                );
                                ui.add_space(Spacing::SM);
                                if button(
                                    ui,
                                    &p,
                                    ButtonVariant::Secondary,
                                    "Undo (Ctrl+Z)",
                                    true,
                                    false,
                                )
                                .clicked()
                                {
                                    actions.push(UiAction::UndoLastToast);
                                }
                            });
                        });
                });
        }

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

        // Keep detail selection in sync with the filtered car list.
        if self.filtered_cars.is_empty() {
            self.selected_car = None;
        } else if self
            .selected_car
            .is_none_or(|c| !self.filtered_cars.contains(&c))
        {
            self.selected_car = Some(self.filtered_cars[0]);
            self.selected_skin = 0;
            self.show_all_skins = false;
            self.expand_description = false;
        }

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

        // Keep detail selection in sync with the filtered track list.
        if self.filtered_tracks.is_empty() {
            self.selected_track = None;
        } else if self
            .selected_track
            .is_none_or(|t| !self.filtered_tracks.contains(&t))
        {
            self.selected_track = Some(self.filtered_tracks[0]);
            self.selected_layout = 0;
        }

        let len = self.active_list_len();
        self.focused_pos = self.focused_pos.min(len.saturating_sub(1));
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
            self.cmd_selected = 0;
            self.cmd_cache_query = None;
            return;
        }

        let typing = ctx.wants_keyboard_input();
        if !typing
            && ctx.input_mut(|i| {
                let hit = i.consume_key(Modifiers::NONE, Key::Questionmark);
                if hit {
                    i.events
                        .retain(|e| !matches!(e, egui::Event::Text(s) if s == "?"));
                }
                hit
            })
        {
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
            } else if self.show_warnings {
                self.show_warnings = false;
            } else if typing {
                ctx.memory_mut(|m| m.surrender_focus(search_id));
            } else if !self.query.is_empty() {
                self.query.clear();
                self.filters_dirty = true;
            }
        }

        if !typing && snap.first_run_complete && !self.show_cmd_palette {
            if ctx.input_mut(|i| {
                let hit = i.consume_key(Modifiers::NONE, Key::Slash);
                if hit {
                    i.events
                        .retain(|e| !matches!(e, egui::Event::Text(s) if s == "/"));
                }
                hit
            }) {
                self.section = Section::Library;
                ctx.memory_mut(|m| m.request_focus(search_id));
            }
            if ctx.input_mut(|i| {
                let hit = i.consume_key(Modifiers::NONE, Key::G);
                if hit {
                    i.events.retain(
                        |e| !matches!(e, egui::Event::Text(s) if s.eq_ignore_ascii_case("g")),
                    );
                }
                hit
            }) {
                self.view_mode = match self.view_mode {
                    ViewMode::Grid => ViewMode::List,
                    ViewMode::List => ViewMode::Grid,
                };
            }
            // Left/Right cycles skins on the selected car (Library or Mods) or layouts on a track mod.
            let inspecting_car = (self.section == Section::Library
                && self.library_tab == LibraryTab::Cars)
                || (self.section == Section::Mods
                    && self.mods_ui.tab == mods::ModsTab::Installed
                    && matches!(self.mods_ui.selected, Some((ModKind::Car, _))));
            let inspecting_track = (self.section == Section::Library
                && self.library_tab == LibraryTab::Tracks)
                || (self.section == Section::Mods
                    && self.mods_ui.tab == mods::ModsTab::Installed
                    && matches!(self.mods_ui.selected, Some((ModKind::Track, _))));
            if !picker_open
                && inspecting_car
                && let Some(car) = self.selected_car.and_then(|i| snap.cars.get(i))
                && !car.skins.is_empty()
            {
                if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
                    self.selected_skin = (self.selected_skin + 1) % car.skins.len();
                } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
                    self.selected_skin =
                        (self.selected_skin + car.skins.len() - 1) % car.skins.len();
                }
            } else if !picker_open
                && inspecting_track
                && let Some(track) = self.selected_track.and_then(|i| snap.tracks.get(i))
                && track.layouts.len() > 1
            {
                if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
                    self.selected_layout = (self.selected_layout + 1) % track.layouts.len();
                } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
                    self.selected_layout =
                        (self.selected_layout + track.layouts.len() - 1) % track.layouts.len();
                }
            }
            for (k, ch, sec) in [
                (Key::Num1, "1", Section::Drive),
                (Key::Num2, "2", Section::Library),
                (Key::Num3, "3", Section::Online),
                (Key::Num4, "4", Section::Mods),
                (Key::Num5, "5", Section::Evo),
                (Key::Num6, "6", Section::Settings),
            ] {
                if ctx.input_mut(|i| {
                    let hit = i.consume_key(Modifiers::NONE, k);
                    if hit {
                        i.events
                            .retain(|e| !matches!(e, egui::Event::Text(s) if s == ch));
                    }
                    hit
                }) {
                    self.section = sec;
                }
            }
        }

        // Poll gilrs gamepad (when enabled in Settings)
        let gp_actions = if self.gamepad_enabled {
            self.gamepad.poll()
        } else {
            Vec::new()
        };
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
        // Fade in when the picture arrives (and again if it scrolled away and back).
        let alpha = crate::motion::appear(ui.ctx(), id.with(t.id()), 0.0, motion.standard());
        let tint = Color32::from_rgba_unmultiplied(255, 255, 255, (alpha * 255.0) as u8);
        egui::Image::new(t)
            .fit_to_exact_size(rect.size())
            .corner_radius(rounding)
            .tint(tint)
            .paint_at(ui, rect);
    }
}

/// Paint a track outline (white line art on transparency) aspect-fit inside `rect`,
/// tinted so it reads crisply in both light and dark themes.
fn paint_outline(
    ui: &Ui,
    p: &Palette,
    rect: Rect,
    rounding: CornerRadius,
    tex: &TextureHandle,
    tint: Color32,
    padding: f32,
) {
    let is_light = p.bg_surface.r() > 200;
    let bg = if is_light {
        p.bg_surface
    } else {
        p.bg_elevated
    };
    ui.painter().rect_filled(rect, rounding, bg);
    if is_light {
        ui.painter().rect_stroke(
            rect,
            rounding,
            Stroke::new(1.0, p.border_subtle),
            StrokeKind::Inside,
        );
    }
    let inner = rect.shrink(padding);
    let size = tex.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 || inner.width() <= 0.0 || inner.height() <= 0.0 {
        return;
    }
    let scale = (inner.width() / size.x).min(inner.height() / size.y);
    let fitted = Rect::from_center_size(inner.center(), size * scale);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter().image(tex.id(), fitted, uv, tint);
    // Many AC outline PNGs use thin semi-transparent anti-aliased strokes (alpha ~80–160);
    // a second pass in Light mode lifts contrast sharply without jagged edges.
    if is_light {
        ui.painter().image(tex.id(), fitted, uv, tint);
    }
}

/// Format a track length consistently as `X.XX km` (or `XXX m` for short tracks under 1 km).
fn format_track_length(raw: &str, length_m: Option<f32>) -> String {
    let raw = raw.trim();
    let meters = length_m
        .filter(|m| *m > 0.0)
        .or_else(|| scrutineer_content::parse_length_meters(raw));
    match meters {
        Some(m) if m >= 1000.0 => format!("{:.2} km", m / 1000.0),
        Some(m) if m > 0.0 => format!("{m:.0} m"),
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
                disabled_mods: &[],
                pending_archive: None,
                installing: false,
                install_error: None,
                undo_toast: None,
                online_generation: 0,
                online_servers: &[],
                online_loading: false,
                online_notice: None,
                favorite_servers: &self.favs,
                server_details: None,
                server_details_loading: false,
                best_laps: &HashMap::new(),
                evo_mods_dir: None,
                evo_mods: &[],
                evo_error: None,
                ac_settings: &AcGameSettings::default(),
                mod_sizes: &HashMap::new(),
                replays: &[],
                setups: &[],
                thumb_accents: &HashMap::new(),
                update_status: &UpdateStatus::Idle,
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
        assert_eq!(format_track_length("5.8 km", Some(5800.0)), "5.80 km");
        assert_eq!(format_track_length("150km", None), "150.00 km");
        assert_eq!(format_track_length("5281 m", None), "5.28 km");
        assert_eq!(format_track_length("4300m", None), "4.30 km");
        assert_eq!(format_track_length("4.592 m", None), "4.59 km");
        assert_eq!(format_track_length("6.299 Km", None), "6.30 km");
        assert_eq!(format_track_length("4655", None), "4.66 km");
        assert_eq!(format_track_length("10000", None), "10.00 km");
        assert_eq!(format_track_length("6.213km", None), "6.21 km");
        assert_eq!(format_track_length("", None), "");
    }

    #[test]
    fn slash_shortcut_focuses_search_without_leaking_slash() {
        let host = Host::new(vec![car("a", "Ferrari")], vec![track("monza")]);
        let mut ui = ScrutineerUi::new();
        ui.section = Section::Drive;
        host.frame(&mut ui);

        let snap = UiSnapshot {
            data_generation: host.data_generation,
            state_generation: host.state_generation,
            first_run_complete: true,
            detected_ac_dir: Some(Path::new("C:/ac")),
            detected_docs_dir: None,
            path_error: None,
            scanning: false,
            last_elapsed: None,
            platform_label: "test",
            cars: &host.cars,
            tracks: &host.tracks,
            warnings: &[],
            favorite_cars: &host.favs,
            favorite_tracks: &host.favs,
            thumb_cache_mb: 0.0,
            active_jobs: 0,
            detail_panel_width: None,
            brand_aliases: &host.aliases,
            smart_lists: &[],
            drive_status: &DriveStatus::Idle,
            weathers: &[],
            features: GameFeatures::default(),
            recent_cars: &[],
            recent_tracks: &[],
            last_drive: None,
            driver_name: "Player",
            nationality: "",
            disabled_mods: &[],
            pending_archive: None,
            installing: false,
            install_error: None,
            undo_toast: None,
            online_generation: 0,
            online_servers: &[],
            online_loading: false,
            online_notice: None,
            favorite_servers: &host.favs,
            server_details: None,
            server_details_loading: false,
            best_laps: &HashMap::new(),
            evo_mods_dir: None,
            evo_mods: &[],
            evo_error: None,
            ac_settings: &AcGameSettings::default(),
            mod_sizes: &HashMap::new(),
            replays: &[],
            setups: &[],
            thumb_accents: &HashMap::new(),
            update_status: &UpdateStatus::Idle,
        };
        let raw = egui::RawInput {
            events: vec![
                egui::Event::Key {
                    key: Key::Slash,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                },
                egui::Event::Text("/".into()),
            ],
            ..Default::default()
        };
        let _ = host.ctx.run(raw, |ctx| {
            let _ = ui.update(ctx, &snap, |_| None);
        });
        assert_eq!(ui.section, Section::Library);
        assert_eq!(ui.query, "");
    }

    #[test]
    fn detail_selection_follows_filtered_list_and_clears_when_empty() {
        let host = Host::new(
            vec![car("abarth500", "Abarth"), car("f40", "Ferrari")],
            vec![track("nohesi_415"), track("monza")],
        );
        let mut ui = ScrutineerUi::new();
        host.frame(&mut ui);
        assert_eq!(ui.selected_car, Some(0));
        assert_eq!(ui.selected_track, Some(0));

        // Repro A: searching for nothing clears selected_car.
        ui.set_query_string("zzqx".into());
        host.frame(&mut ui);
        assert!(ui.filtered_cars.is_empty());
        assert_eq!(ui.selected_car, None);

        // Repro B: searching for monza updates selected_track to Monza (index 1).
        ui.set_query_string("monza".into());
        host.frame(&mut ui);
        assert_eq!(ui.filtered_tracks, vec![1]);
        assert_eq!(ui.selected_track, Some(1));
    }

    #[test]
    fn command_palette_ranks_exact_track_above_fuzzy_cars() {
        let mut c1 = car("vrc_p49", "VRC");
        c1.name = "VRC Ferrenzo P49".into();
        c1.search_text = "VRC Ferrenzo P49 monaco zandvoort".into();
        let mut c2 = car("rx7", "Mazda");
        c2.name = "Mazda RX-7".into();
        c2.search_text = "Mazda RX-7 drift".into();
        let mut t1 = track("monza");
        t1.name = "Monza".into();
        t1.search_text = "Monza Italy".into();

        let hits = chrome::rank_command_palette("monza", &[c1, c2], &[t1]);
        assert_eq!(hits.first(), Some(&chrome::CmdHit::Track(0)));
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
            gamepad_enabled: false,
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

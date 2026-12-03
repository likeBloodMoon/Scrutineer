#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dyno;
mod state;
mod theme;
mod thumbs;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Key, Layout, Margin, Modifiers, Pos2,
    Rect, RichText, ScrollArea, Sense, Stroke, Vec2,
};
use scrutineer_content::{
    Car, CarFilter, CarSort, ScanReport, SearchEngine, Track, TrackFilter, TrackSort, scan_library,
};
use scrutineer_paths::AcPaths;

use crate::state::{UserState, open_in_file_manager};
use crate::theme::{
    ACCENT, ACCENT_SOFT, AMBER, BG_CANVAS, BG_CARD, BG_CARD_HOVER, BG_SIDEBAR, BG_SURFACE, BORDER,
    BORDER_SUBTLE, TEXT_DIM, TEXT_PRIMARY, TEXT_SECONDARY, apply_theme, lerp_color, pill,
    section_header, stat_tile,
};
use crate::thumbs::ThumbCache;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 820.0])
            .with_min_inner_size([920.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Scrutineer",
        options,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx);
            Ok(Box::new(ScrutineerApp::new(cc.egui_ctx.clone())))
        }),
    )
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Tab {
    Cars,
    Tracks,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum ViewMode {
    Grid,
    List,
}

struct ScrutineerApp {
    user_state: UserState,
    paths: Option<AcPaths>,
    path_input: String,
    path_error: Option<String>,
    show_path_bar: bool,
    show_warnings: bool,

    tab: Tab,
    view_mode: ViewMode,
    favorites_only: bool,
    scanning: bool,
    scan_rx: Option<Receiver<ScanReport>>,
    last_elapsed: Option<Duration>,

    cars: Vec<Car>,
    tracks: Vec<Track>,
    total_skins: usize,
    total_layouts: usize,
    warnings: Vec<String>,
    brands: Vec<String>,
    classes: Vec<String>,
    countries: Vec<String>,

    query: String,
    selected_brand: Option<String>,
    selected_class: Option<String>,
    selected_country: Option<String>,
    car_sort: CarSort,
    track_sort: TrackSort,

    search: SearchEngine,
    filtered_cars: Vec<usize>,
    filtered_tracks: Vec<usize>,

    selected_car: Option<usize>,
    selected_skin: usize,
    selected_track: Option<usize>,
    selected_layout: usize,

    copied_until: Option<Instant>,
    thumbs: ThumbCache,
}

impl ScrutineerApp {
    fn new(ctx: egui::Context) -> Self {
        let user_state = UserState::load();
        let detected = user_state
            .custom_ac_path
            .as_deref()
            .and_then(|p| AcPaths::from_install_dir(PathBuf::from(p)))
            .or_else(AcPaths::detect);

        let path_input = detected
            .as_ref()
            .map(|p| p.install_dir.to_string_lossy().into_owned())
            .unwrap_or_default();
        let show_path_bar = detected.is_none();

        let mut app = Self {
            user_state,
            paths: detected,
            path_input,
            path_error: None,
            show_path_bar,
            show_warnings: false,
            tab: Tab::Cars,
            view_mode: ViewMode::Grid,
            favorites_only: false,
            scanning: false,
            scan_rx: None,
            last_elapsed: None,
            cars: Vec::new(),
            tracks: Vec::new(),
            total_skins: 0,
            total_layouts: 0,
            warnings: Vec::new(),
            brands: Vec::new(),
            classes: Vec::new(),
            countries: Vec::new(),
            query: String::new(),
            selected_brand: None,
            selected_class: None,
            selected_country: None,
            car_sort: CarSort::Name,
            track_sort: TrackSort::Name,
            search: SearchEngine::new(),
            filtered_cars: Vec::new(),
            filtered_tracks: Vec::new(),
            selected_car: None,
            selected_skin: 0,
            selected_track: None,
            selected_layout: 0,
            copied_until: None,
            thumbs: ThumbCache::new(ctx.clone()),
        };

        app.start_scan(&ctx);
        app
    }

    fn start_scan(&mut self, ctx: &egui::Context) {
        let Some(paths) = self.paths.clone() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.scanning = true;
        self.scan_rx = Some(rx);
        self.thumbs.clear();

        thread::spawn(move || {
            let report = scan_library(&paths);
            let _ = tx.send(report);
            ctx_clone.request_repaint();
        });
    }

    fn poll_scan(&mut self) {
        let Some(rx) = &self.scan_rx else {
            return;
        };
        if let Ok(report) = rx.try_recv() {
            self.scanning = false;
            self.scan_rx = None;
            self.last_elapsed = Some(report.elapsed);
            self.total_skins = report.cars.iter().map(|c| c.skins.len()).sum();
            self.total_layouts = report.tracks.iter().map(|t| t.layouts.len()).sum();
            self.cars = report.cars;
            self.tracks = report.tracks;
            self.warnings = report.warnings;

            self.brands = unique_sorted(self.cars.iter().map(|c| c.brand.as_str()));
            self.classes = unique_sorted(self.cars.iter().map(|c| c.class.as_str()));
            self.countries = unique_sorted(self.tracks.iter().map(|t| t.country.as_str()));

            self.selected_car = (!self.cars.is_empty()).then_some(0);
            self.selected_skin = 0;
            self.selected_track = (!self.tracks.is_empty()).then_some(0);
            self.selected_layout = 0;

            self.refresh_filters();
        }
    }

    fn refresh_filters(&mut self) {
        self.filtered_cars = self.search.filter_cars(
            &self.cars,
            &CarFilter {
                query: &self.query,
                brand: self.selected_brand.as_deref(),
                class: self.selected_class.as_deref(),
                favorites: self.favorites_only.then_some(&self.user_state.favorite_cars),
                sort: self.car_sort,
            },
        );
        self.filtered_tracks = self.search.filter_tracks(
            &self.tracks,
            &TrackFilter {
                query: &self.query,
                country: self.selected_country.as_deref(),
                favorites: self
                    .favorites_only
                    .then_some(&self.user_state.favorite_tracks),
                sort: self.track_sort,
            },
        );
    }

    fn apply_custom_path(&mut self, ctx: &egui::Context) {
        let trimmed = self.path_input.trim();
        if let Some(valid) = AcPaths::from_install_dir(PathBuf::from(trimmed)) {
            self.user_state.custom_ac_path = Some(trimmed.to_string());
            self.user_state.save();
            self.paths = Some(valid);
            self.path_error = None;
            self.show_path_bar = false;
            self.start_scan(ctx);
        } else {
            self.path_error = Some("Folder does not contain a content/ directory.".into());
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context, search_id: Id) {
        let typing = ctx.wants_keyboard_input();

        if ctx.input_mut(|i| {
            i.consume_key(Modifiers::COMMAND, Key::K)
                || (!typing && i.consume_key(Modifiers::NONE, Key::Slash))
        }) {
            ctx.memory_mut(|m| m.request_focus(search_id));
            return;
        }

        if typing {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                ctx.memory_mut(|m| m.surrender_focus(search_id));
            }
            return;
        }

        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::G)) {
            self.view_mode = match self.view_mode {
                ViewMode::Grid => ViewMode::List,
                ViewMode::List => ViewMode::Grid,
            };
        }

        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F)) {
            match self.tab {
                Tab::Cars => {
                    if let Some(idx) = self.selected_car {
                        let id = self.cars[idx].id.clone();
                        self.user_state.toggle_car_favorite(&id);
                        if self.favorites_only {
                            self.refresh_filters();
                        }
                    }
                }
                Tab::Tracks => {
                    if let Some(idx) = self.selected_track {
                        let id = self.tracks[idx].id.clone();
                        self.user_state.toggle_track_favorite(&id);
                        if self.favorites_only {
                            self.refresh_filters();
                        }
                    }
                }
            }
        }

        let delta: isize = if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            1
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            -1
        } else {
            0
        };

        if delta != 0 {
            self.step_selection(delta);
        }
    }

    fn step_selection(&mut self, delta: isize) {
        match self.tab {
            Tab::Cars if !self.filtered_cars.is_empty() => {
                let pos = self
                    .selected_car
                    .and_then(|id| self.filtered_cars.iter().position(|&x| x == id))
                    .unwrap_or(0);
                let next = (pos as isize + delta)
                    .clamp(0, self.filtered_cars.len() as isize - 1) as usize;
                self.selected_car = Some(self.filtered_cars[next]);
                self.selected_skin = 0;
            }
            Tab::Tracks if !self.filtered_tracks.is_empty() => {
                let pos = self
                    .selected_track
                    .and_then(|id| self.filtered_tracks.iter().position(|&x| x == id))
                    .unwrap_or(0);
                let next = (pos as isize + delta)
                    .clamp(0, self.filtered_tracks.len() as isize - 1) as usize;
                self.selected_track = Some(self.filtered_tracks[next]);
                self.selected_layout = 0;
            }
            _ => {}
        }
    }
}

impl eframe::App for ScrutineerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_scan();
        self.thumbs.poll(ctx);

        let search_id = Id::new("global_search_box");
        self.handle_shortcuts(ctx, search_id);

        self.show_sidebar(ctx);
        self.show_inspector(ctx);
        self.show_main_panel(ctx, search_id);
        self.show_warnings_window(ctx);
    }
}

impl ScrutineerApp {
    fn show_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav_rail")
            .resizable(false)
            .exact_width(204.0)
            .frame(
                egui::Frame::NONE
                    .fill(BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(14, 16))
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                // Brand header with crimson racing stripe
                ui.horizontal(|ui| {
                    let (bar_rect, _) =
                        ui.allocate_exact_size(Vec2::new(4.0, 22.0), Sense::hover());
                    ui.painter()
                        .rect_filled(bar_rect, CornerRadius::same(2), ACCENT);
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("SCRUTINEER")
                            .font(FontId::proportional(15.5))
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(RichText::new("0.1").size(10.5).color(TEXT_DIM));
                });

                section_header(ui, "Library");

                if nav_button(ui, "Cars", self.cars.len(), self.tab == Tab::Cars) {
                    self.tab = Tab::Cars;
                }
                if nav_button(ui, "Tracks", self.tracks.len(), self.tab == Tab::Tracks) {
                    self.tab = Tab::Tracks;
                }

                ui.add_space(4.0);
                let fav_count = match self.tab {
                    Tab::Cars => self.user_state.favorite_cars.len(),
                    Tab::Tracks => self.user_state.favorite_tracks.len(),
                };
                if fav_nav_button(ui, fav_count, self.favorites_only) {
                    self.favorites_only = !self.favorites_only;
                    self.refresh_filters();
                }

                section_header(ui, "Telemetry");
                egui::Frame::NONE
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        telemetry_row(ui, "Skins", &self.total_skins.to_string());
                        telemetry_row(ui, "Layouts", &self.total_layouts.to_string());
                        if let Some(elapsed) = self.last_elapsed {
                            telemetry_row(
                                ui,
                                "Scan",
                                &format!("{:.0} ms", elapsed.as_secs_f64() * 1000.0),
                            );
                        }
                    });

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.label(
                        RichText::new("/ search · G grid · F fav · ↑↓ nav")
                            .size(10.0)
                            .color(TEXT_DIM),
                    );
                    ui.add_space(8.0);

                    if !self.warnings.is_empty() {
                        let btn = egui::Button::new(
                            RichText::new(format!("⚠ {} scan warning(s)", self.warnings.len()))
                                .size(11.5)
                                .color(AMBER),
                        )
                        .fill(Color32::from_rgba_premultiplied(245, 158, 11, 22))
                        .stroke(Stroke::new(1.0, Color32::from_rgb(120, 80, 20)))
                        .min_size(Vec2::new(ui.available_width(), 28.0));
                        if ui.add(btn).clicked() {
                            self.show_warnings = !self.show_warnings;
                        }
                        ui.add_space(6.0);
                    }

                    ui.horizontal(|ui| {
                        let half = (ui.available_width() - 6.0) * 0.5;
                        if ui
                            .add_enabled(
                                !self.scanning && self.paths.is_some(),
                                egui::Button::new(if self.scanning { "Scanning..." } else { "Rescan" })
                                    .min_size(Vec2::new(half, 28.0)),
                            )
                            .clicked()
                        {
                            self.start_scan(ctx);
                        }
                        if ui
                            .add(egui::Button::new("AC Path").min_size(Vec2::new(half, 28.0)))
                            .clicked()
                        {
                            self.show_path_bar = !self.show_path_bar;
                        }
                    });
                });
            });
    }

    fn show_main_panel(&mut self, ctx: &egui::Context, search_id: Id) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG_CANVAS)
                    .inner_margin(Margin::symmetric(16, 14)),
            )
            .show(ctx, |ui| {
                // Optional AC folder path bar
                if self.show_path_bar {
                    egui::Frame::NONE
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("AC Folder:").color(TEXT_SECONDARY));
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.path_input)
                                        .desired_width(360.0)
                                        .hint_text(r"C:\Steam\steamapps\common\assettocorsa"),
                                );
                                let enter = resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter));
                                if ui.button("Load").clicked() || enter {
                                    self.apply_custom_path(ctx);
                                }
                                if let Some(err) = &self.path_error {
                                    ui.colored_label(ACCENT, err);
                                } else if self.paths.is_none() {
                                    ui.colored_label(
                                        AMBER,
                                        "Not auto-detected. Enter folder containing content/.",
                                    );
                                }
                            });
                        });
                    ui.add_space(10.0);
                }

                // Command / filter bar
                let mut filter_changed = false;
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .id(search_id)
                            .desired_width(250.0)
                            .margin(Margin::symmetric(10, 6))
                            .hint_text("Search cars, brands, tags... (/)"),
                    );
                    if resp.changed() {
                        filter_changed = true;
                    }

                    match self.tab {
                        Tab::Cars => {
                            filter_changed |= combo_filter(
                                ui,
                                "brand_filter",
                                "Brand",
                                &mut self.selected_brand,
                                &self.brands,
                            );
                            filter_changed |= combo_filter(
                                ui,
                                "class_filter",
                                "Class",
                                &mut self.selected_class,
                                &self.classes,
                            );
                            let before = self.car_sort;
                            egui::ComboBox::from_id_salt("car_sort")
                                .selected_text(self.car_sort.label())
                                .width(135.0)
                                .show_ui(ui, |ui| {
                                    for opt in CarSort::ALL {
                                        ui.selectable_value(&mut self.car_sort, opt, opt.label());
                                    }
                                });
                            filter_changed |= self.car_sort != before;
                        }
                        Tab::Tracks => {
                            filter_changed |= combo_filter(
                                ui,
                                "country_filter",
                                "Country",
                                &mut self.selected_country,
                                &self.countries,
                            );
                            let before = self.track_sort;
                            egui::ComboBox::from_id_salt("track_sort")
                                .selected_text(self.track_sort.label())
                                .width(135.0)
                                .show_ui(ui, |ui| {
                                    for opt in TrackSort::ALL {
                                        ui.selectable_value(&mut self.track_sort, opt, opt.label());
                                    }
                                });
                            filter_changed |= self.track_sort != before;
                        }
                    }

                    let has_filter = !self.query.is_empty()
                        || self.selected_brand.is_some()
                        || self.selected_class.is_some()
                        || self.selected_country.is_some()
                        || self.favorites_only;
                    if has_filter && ui.button("Reset").clicked() {
                        self.query.clear();
                        self.selected_brand = None;
                        self.selected_class = None;
                        self.selected_country = None;
                        self.favorites_only = false;
                        filter_changed = true;
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .selectable_label(self.view_mode == ViewMode::List, "List")
                            .clicked()
                        {
                            self.view_mode = ViewMode::List;
                        }
                        if ui
                            .selectable_label(self.view_mode == ViewMode::Grid, "Grid")
                            .clicked()
                        {
                            self.view_mode = ViewMode::Grid;
                        }

                        ui.add_space(6.0);
                        let shown = match self.tab {
                            Tab::Cars => self.filtered_cars.len(),
                            Tab::Tracks => self.filtered_tracks.len(),
                        };
                        ui.label(
                            RichText::new(format!("{shown} shown"))
                                .size(11.5)
                                .color(TEXT_DIM),
                        );
                    });
                });

                if filter_changed {
                    self.refresh_filters();
                }

                ui.add_space(10.0);

                match (self.tab, self.view_mode) {
                    (Tab::Cars, ViewMode::Grid) => self.show_car_grid(ui),
                    (Tab::Cars, ViewMode::List) => self.show_car_list(ui),
                    (Tab::Tracks, ViewMode::Grid) => self.show_track_grid(ui),
                    (Tab::Tracks, ViewMode::List) => self.show_track_list(ui),
                }
            });
    }

    fn show_car_grid(&mut self, ui: &mut egui::Ui) {
        if self.filtered_cars.is_empty() {
            self.show_empty_state(ui, "cars");
            return;
        }

        let gap = 12.0;
        let avail_w = (ui.available_width() - 12.0).max(220.0);
        let cols = ((avail_w + gap) / (235.0 + gap)).floor().max(1.0) as usize;
        let card_w = (avail_w - gap * (cols as f32 - 1.0)) / cols as f32;
        let img_h = (card_w * 9.0 / 16.0).round();
        let card_h = img_h + 56.0;
        let total_rows = self.filtered_cars.len().div_ceil(cols);

        let mut toggle_fav: Option<String> = None;

        ScrollArea::vertical().auto_shrink([false; 2]).show_rows(
            ui,
            card_h + gap,
            total_rows,
            |ui, row_range| {
                for row in row_range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for col in 0..cols {
                            let pos = row * cols + col;
                            let Some(&car_idx) = self.filtered_cars.get(pos) else {
                                break;
                            };
                            let car = &self.cars[car_idx];
                            let selected = self.selected_car == Some(car_idx);
                            let is_fav = self.user_state.favorite_cars.contains(&car.id);
                            let badge = if !car.specs.bhp.is_empty() {
                                Some(car.specs.bhp.as_str())
                            } else {
                                None
                            };
                            let subtitle = join_meta(&[
                                &car.brand,
                                car.year.as_deref().unwrap_or(""),
                                &car.class,
                            ]);

                            let (clicked, fav_clicked) = draw_media_card(
                                ui,
                                &mut self.thumbs,
                                car.preview.as_deref(),
                                &car.name,
                                &subtitle,
                                badge,
                                selected,
                                is_fav,
                                Vec2::new(card_w, card_h),
                                img_h,
                            );
                            if fav_clicked {
                                toggle_fav = Some(car.id.clone());
                            } else if clicked && self.selected_car != Some(car_idx) {
                                self.selected_car = Some(car_idx);
                                self.selected_skin = 0;
                            }
                        }
                    });
                    ui.add_space(gap - ui.spacing().item_spacing.y);
                }
            },
        );

        if let Some(id) = toggle_fav {
            self.user_state.toggle_car_favorite(&id);
            if self.favorites_only {
                self.refresh_filters();
            }
        }
    }

    fn show_track_grid(&mut self, ui: &mut egui::Ui) {
        if self.filtered_tracks.is_empty() {
            self.show_empty_state(ui, "tracks");
            return;
        }

        let gap = 12.0;
        let avail_w = (ui.available_width() - 12.0).max(220.0);
        let cols = ((avail_w + gap) / (235.0 + gap)).floor().max(1.0) as usize;
        let card_w = (avail_w - gap * (cols as f32 - 1.0)) / cols as f32;
        let img_h = (card_w * 9.0 / 16.0).round();
        let card_h = img_h + 56.0;
        let total_rows = self.filtered_tracks.len().div_ceil(cols);

        let mut toggle_fav: Option<String> = None;

        ScrollArea::vertical().auto_shrink([false; 2]).show_rows(
            ui,
            card_h + gap,
            total_rows,
            |ui, row_range| {
                for row in row_range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for col in 0..cols {
                            let pos = row * cols + col;
                            let Some(&track_idx) = self.filtered_tracks.get(pos) else {
                                break;
                            };
                            let track = &self.tracks[track_idx];
                            let selected = self.selected_track == Some(track_idx);
                            let is_fav = self.user_state.favorite_tracks.contains(&track.id);
                            let badge = if !track.length.is_empty() {
                                Some(track.length.as_str())
                            } else {
                                None
                            };
                            let layouts_note = if track.layouts.len() > 1 {
                                format!("{} layouts", track.layouts.len())
                            } else {
                                String::new()
                            };
                            let subtitle = join_meta(&[&track.country, &track.city, &layouts_note]);

                            let (clicked, fav_clicked) = draw_media_card(
                                ui,
                                &mut self.thumbs,
                                track.preview.as_deref(),
                                &track.name,
                                &subtitle,
                                badge,
                                selected,
                                is_fav,
                                Vec2::new(card_w, card_h),
                                img_h,
                            );
                            if fav_clicked {
                                toggle_fav = Some(track.id.clone());
                            } else if clicked && self.selected_track != Some(track_idx) {
                                self.selected_track = Some(track_idx);
                                self.selected_layout = 0;
                            }
                        }
                    });
                    ui.add_space(gap - ui.spacing().item_spacing.y);
                }
            },
        );

        if let Some(id) = toggle_fav {
            self.user_state.toggle_track_favorite(&id);
            if self.favorites_only {
                self.refresh_filters();
            }
        }
    }

    fn show_car_list(&mut self, ui: &mut egui::Ui) {
        if self.filtered_cars.is_empty() {
            self.show_empty_state(ui, "cars");
            return;
        }

        let row_height = 64.0;
        let total = self.filtered_cars.len();
        let mut toggle_fav: Option<String> = None;

        ScrollArea::vertical().auto_shrink([false; 2]).show_rows(
            ui,
            row_height,
            total,
            |ui, row_range| {
                for row in row_range {
                    let car_idx = self.filtered_cars[row];
                    let car = &self.cars[car_idx];
                    let selected = self.selected_car == Some(car_idx);
                    let is_fav = self.user_state.favorite_cars.contains(&car.id);

                    let subtitle = join_meta(&[
                        &car.brand,
                        &car.class,
                        car.year.as_deref().unwrap_or(""),
                        &car.specs.bhp,
                    ]);
                    let right_meta = format!("{} skins", car.skins.len());

                    let (clicked, fav_clicked) = draw_list_row(
                        ui,
                        &mut self.thumbs,
                        car.preview.as_deref(),
                        &car.name,
                        &subtitle,
                        &right_meta,
                        selected,
                        is_fav,
                        row_height - 6.0,
                    );
                    if fav_clicked {
                        toggle_fav = Some(car.id.clone());
                    } else if clicked && self.selected_car != Some(car_idx) {
                        self.selected_car = Some(car_idx);
                        self.selected_skin = 0;
                    }
                }
            },
        );

        if let Some(id) = toggle_fav {
            self.user_state.toggle_car_favorite(&id);
            if self.favorites_only {
                self.refresh_filters();
            }
        }
    }

    fn show_track_list(&mut self, ui: &mut egui::Ui) {
        if self.filtered_tracks.is_empty() {
            self.show_empty_state(ui, "tracks");
            return;
        }

        let row_height = 64.0;
        let total = self.filtered_tracks.len();
        let mut toggle_fav: Option<String> = None;

        ScrollArea::vertical().auto_shrink([false; 2]).show_rows(
            ui,
            row_height,
            total,
            |ui, row_range| {
                for row in row_range {
                    let track_idx = self.filtered_tracks[row];
                    let track = &self.tracks[track_idx];
                    let selected = self.selected_track == Some(track_idx);
                    let is_fav = self.user_state.favorite_tracks.contains(&track.id);

                    let subtitle = join_meta(&[&track.country, &track.city, &track.length]);
                    let right_meta = if track.layouts.len() > 1 {
                        format!("{} layouts", track.layouts.len())
                    } else {
                        String::new()
                    };

                    let (clicked, fav_clicked) = draw_list_row(
                        ui,
                        &mut self.thumbs,
                        track.preview.as_deref(),
                        &track.name,
                        &subtitle,
                        &right_meta,
                        selected,
                        is_fav,
                        row_height - 6.0,
                    );
                    if fav_clicked {
                        toggle_fav = Some(track.id.clone());
                    } else if clicked && self.selected_track != Some(track_idx) {
                        self.selected_track = Some(track_idx);
                        self.selected_layout = 0;
                    }
                }
            },
        );

        if let Some(id) = toggle_fav {
            self.user_state.toggle_track_favorite(&id);
            if self.favorites_only {
                self.refresh_filters();
            }
        }
    }

    fn show_inspector(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("detail_inspector")
            .default_width(390.0)
            .min_width(320.0)
            .max_width(480.0)
            .frame(
                egui::Frame::NONE
                    .fill(BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(16, 16))
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| match self.tab {
                        Tab::Cars => self.show_car_inspector(ui, ctx),
                        Tab::Tracks => self.show_track_inspector(ui, ctx),
                    });
            });
    }

    fn show_car_inspector(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(car_idx) = self.selected_car else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("Select a car to inspect").color(TEXT_DIM));
            });
            return;
        };

        let car_id = self.cars[car_idx].id.clone();
        let car_dir = self.cars[car_idx].dir.clone();
        let is_fav = self.user_state.favorite_cars.contains(&car_id);

        let active_preview = self.cars[car_idx]
            .skins
            .get(self.selected_skin)
            .and_then(|s| s.preview.clone())
            .or_else(|| self.cars[car_idx].preview.clone());

        let width = ui.available_width();
        let hero_h = (width * 9.0 / 16.0).round();
        draw_hero_image(
            ui,
            &mut self.thumbs,
            active_preview.as_deref(),
            None,
            Vec2::new(width, hero_h),
        );

        ui.add_space(10.0);
        ui.label(
            RichText::new(&self.cars[car_idx].name)
                .size(19.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.label(
            RichText::new(join_meta(&[
                &self.cars[car_idx].brand,
                &self.cars[car_idx].class,
                &self.cars[car_idx].country,
                self.cars[car_idx].year.as_deref().unwrap_or(""),
            ]))
            .size(12.5)
            .color(TEXT_SECONDARY),
        );

        ui.add_space(8.0);
        let copied = self
            .copied_until
            .is_some_and(|until| Instant::now() < until);
        ui.horizontal(|ui| {
            let fav_btn = egui::Button::new(
                RichText::new(if is_fav { "★ Favorited" } else { "☆ Favorite" })
                    .color(if is_fav { AMBER } else { TEXT_PRIMARY }),
            )
            .fill(if is_fav {
                Color32::from_rgba_premultiplied(245, 158, 11, 26)
            } else {
                BG_SURFACE
            });
            if ui.add(fav_btn).clicked() {
                self.user_state.toggle_car_favorite(&car_id);
                if self.favorites_only {
                    self.refresh_filters();
                }
            }
            if ui.button("Open Folder").clicked() {
                open_in_file_manager(&car_dir);
            }
            if ui
                .button(if copied { "Copied!" } else { "Copy ID" })
                .clicked()
            {
                ctx.copy_text(car_id.clone());
                self.copied_until = Some(Instant::now() + Duration::from_millis(1400));
            }
        });

        // Visual Livery Strip
        if !self.cars[car_idx].skins.is_empty() {
            let skin_count = self.cars[car_idx].skins.len();
            let active_skin_name = self.cars[car_idx]
                .skins
                .get(self.selected_skin)
                .map(|s| s.name.clone())
                .unwrap_or_default();
            section_header(ui, &format!("Liveries ({skin_count}) — {active_skin_name}"));

            ScrollArea::horizontal()
                .id_salt("livery_strip")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let thumb_size = Vec2::new(84.0, 47.0);
                        for i in 0..skin_count {
                            let skin_preview = self.cars[car_idx].skins[i].preview.clone();
                            let skin_name = self.cars[car_idx].skins[i].name.clone();
                            let active = self.selected_skin == i;
                            let (rect, resp) = ui.allocate_exact_size(thumb_size, Sense::click());
                            paint_thumb_rect(
                                ui,
                                &mut self.thumbs,
                                skin_preview.as_deref(),
                                rect,
                                CornerRadius::same(5),
                            );
                            let stroke = if active {
                                Stroke::new(2.0, ACCENT)
                            } else if resp.hovered() {
                                Stroke::new(1.5, TEXT_SECONDARY)
                            } else {
                                Stroke::new(1.0, BORDER_SUBTLE)
                            };
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(5),
                                stroke,
                                egui::StrokeKind::Inside,
                            );
                            if resp.on_hover_text(skin_name).clicked() {
                                self.selected_skin = i;
                            }
                        }
                    });
                });
        }

        // Spec stat tiles
        let car = &self.cars[car_idx];
        let specs: Vec<(&str, &str)> = [
            ("Power", car.specs.bhp.as_str()),
            ("Torque", car.specs.torque.as_str()),
            ("Weight", car.specs.weight.as_str()),
            ("Top Speed", car.specs.topspeed.as_str()),
            ("0–100", car.specs.acceleration.as_str()),
            ("P/W Ratio", car.specs.pwratio.as_str()),
        ]
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .collect();

        if !specs.is_empty() {
            section_header(ui, "Specifications");
            let tile_w = (ui.available_width() - 8.0) * 0.5 - 22.0;
            for chunk in specs.chunks(2) {
                ui.horizontal(|ui| {
                    for &(label, val) in chunk {
                        stat_tile(ui, label, val, tile_w.max(90.0));
                    }
                });
            }
        }

        // Interactive Dyno Chart
        if car.power_curve.len() >= 2 || car.torque_curve.len() >= 2 {
            section_header(ui, "Dyno Curve (hover to inspect)");
            dyno::show_dyno_chart(ui, &car.id, &car.power_curve, &car.torque_curve);
        }

        show_tags_and_description(ui, &car.tags, &car.description, &car.id);
    }

    fn show_track_inspector(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(track_idx) = self.selected_track else {
            ui.centered_and_justified(|ui| {
                ui.label(RichText::new("Select a track to inspect").color(TEXT_DIM));
            });
            return;
        };

        let track_id = self.tracks[track_idx].id.clone();
        let track_dir = self.tracks[track_idx].dir.clone();
        let is_fav = self.user_state.favorite_tracks.contains(&track_id);

        let active_layout = self.tracks[track_idx].layouts.get(self.selected_layout);
        let active_preview = active_layout
            .and_then(|l| l.preview.clone())
            .or_else(|| self.tracks[track_idx].preview.clone());
        let active_outline = active_layout
            .and_then(|l| l.outline.clone())
            .or_else(|| self.tracks[track_idx].outline.clone());

        let width = ui.available_width();
        let hero_h = (width * 9.0 / 16.0).round();
        draw_hero_image(
            ui,
            &mut self.thumbs,
            active_preview.as_deref(),
            active_outline.as_deref(),
            Vec2::new(width, hero_h),
        );

        ui.add_space(10.0);
        ui.label(
            RichText::new(&self.tracks[track_idx].name)
                .size(19.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.label(
            RichText::new(join_meta(&[
                &self.tracks[track_idx].country,
                &self.tracks[track_idx].city,
            ]))
            .size(12.5)
            .color(TEXT_SECONDARY),
        );

        ui.add_space(8.0);
        let copied = self
            .copied_until
            .is_some_and(|until| Instant::now() < until);
        ui.horizontal(|ui| {
            let fav_btn = egui::Button::new(
                RichText::new(if is_fav { "★ Favorited" } else { "☆ Favorite" })
                    .color(if is_fav { AMBER } else { TEXT_PRIMARY }),
            )
            .fill(if is_fav {
                Color32::from_rgba_premultiplied(245, 158, 11, 26)
            } else {
                BG_SURFACE
            });
            if ui.add(fav_btn).clicked() {
                self.user_state.toggle_track_favorite(&track_id);
                if self.favorites_only {
                    self.refresh_filters();
                }
            }
            if ui.button("Open Folder").clicked() {
                open_in_file_manager(&track_dir);
            }
            if ui
                .button(if copied { "Copied!" } else { "Copy ID" })
                .clicked()
            {
                ctx.copy_text(track_id.clone());
                self.copied_until = Some(Instant::now() + Duration::from_millis(1400));
            }
        });

        let layout_count = self.tracks[track_idx].layouts.len();
        if layout_count > 0 {
            section_header(ui, &format!("Layouts ({layout_count})"));
            ui.horizontal_wrapped(|ui| {
                for i in 0..layout_count {
                    let lname = &self.tracks[track_idx].layouts[i].name;
                    let selected = self.selected_layout == i;
                    let btn = egui::Button::new(
                        RichText::new(lname)
                            .size(11.5)
                            .color(if selected { Color32::WHITE } else { TEXT_PRIMARY }),
                    )
                    .fill(if selected { ACCENT } else { BG_SURFACE });
                    if ui.add(btn).clicked() {
                        self.selected_layout = i;
                    }
                }
            });
        }

        let track = &self.tracks[track_idx];
        let active_layout = track.layouts.get(self.selected_layout);
        let length = active_layout
            .map(|l| l.length.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(track.length.as_str());
        let pitboxes = active_layout
            .map(|l| l.pitboxes.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(track.pitboxes.as_str());

        if !length.is_empty() || !pitboxes.is_empty() {
            section_header(ui, "Circuit Info");
            let tile_w = (ui.available_width() - 8.0) * 0.5 - 22.0;
            ui.horizontal(|ui| {
                if !length.is_empty() {
                    stat_tile(ui, "Length", length, tile_w.max(90.0));
                }
                if !pitboxes.is_empty() {
                    stat_tile(ui, "Pitboxes", pitboxes, tile_w.max(90.0));
                }
            });
        }

        show_tags_and_description(ui, &track.tags, &track.description, &track.id);
    }

    fn show_empty_state(&self, ui: &mut egui::Ui, kind: &str) {
        ui.centered_and_justified(|ui| {
            let msg = if self.scanning {
                format!("Scanning {kind}...")
            } else if self.favorites_only {
                format!("No favorite {kind} yet — press F or click ☆ on any card.")
            } else {
                format!("No {kind} match the current filter.")
            };
            ui.label(RichText::new(msg).size(14.0).color(TEXT_DIM));
        });
    }

    fn show_warnings_window(&mut self, ctx: &egui::Context) {
        if !self.show_warnings {
            return;
        }
        egui::Window::new("Library Health & Warnings")
            .open(&mut self.show_warnings)
            .default_size([560.0, 320.0])
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    for w in &self.warnings {
                        ui.label(RichText::new(format!("• {w}")).color(TEXT_SECONDARY));
                    }
                });
            });
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_media_card(
    ui: &mut egui::Ui,
    thumbs: &mut ThumbCache,
    preview: Option<&Path>,
    title: &str,
    subtitle: &str,
    badge: Option<&str>,
    selected: bool,
    is_fav: bool,
    size: Vec2,
    img_h: f32,
) -> (bool, bool) {
    let (slot_rect, card_resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = card_resp.hovered();
    let hover_t = ui
        .ctx()
        .animate_bool_responsive(card_resp.id.with("hover"), hovered);
    let sel_t = ui
        .ctx()
        .animate_bool_responsive(card_resp.id.with("sel"), selected);

    // Subtle elevation lift and soft shadow on hover.
    let lift = hover_t * 2.5;
    let card_rect = slot_rect.translate(Vec2::new(0.0, -lift));
    if hover_t > 0.01 {
        let shadow_alpha = (hover_t * 70.0) as u8;
        ui.painter().rect_filled(
            slot_rect.translate(Vec2::new(0.0, 3.0)),
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(0, 0, 0, shadow_alpha),
        );
    }

    let bg = lerp_color(BG_CARD, BG_CARD_HOVER, hover_t.max(sel_t * 0.7));
    let hover_border = lerp_color(BORDER_SUBTLE, Color32::from_rgb(82, 94, 122), hover_t);
    let border_color = lerp_color(hover_border, ACCENT, sel_t);
    let border = Stroke::new(1.0 + sel_t * 0.8, border_color);

    ui.painter()
        .rect_filled(card_rect, CornerRadius::same(10), bg);

    // Top 16:9 image area
    let img_rect = Rect::from_min_size(card_rect.min, Vec2::new(size.x, img_h));
    let img_rounding = CornerRadius {
        nw: 10,
        ne: 10,
        sw: 0,
        se: 0,
    };
    paint_thumb_rect(ui, thumbs, preview, img_rect, img_rounding);

    // Floating stat badge (bottom-left of image)
    if let Some(badge_text) = badge {
        let galley =
            ui.painter()
                .layout_no_wrap(badge_text.into(), FontId::proportional(10.5), TEXT_PRIMARY);
        let pad = Vec2::new(7.0, 3.0);
        let b_rect = Rect::from_min_size(
            Pos2::new(img_rect.left() + 8.0, img_rect.bottom() - galley.size().y - 12.0),
            galley.size() + pad * 2.0,
        );
        ui.painter().rect_filled(
            b_rect,
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(10, 12, 18, 205),
        );
        ui.painter()
            .galley(b_rect.min + pad, galley, TEXT_PRIMARY);
    }

    // Floating favorite star button (top-right of image) with smooth fade-in.
    let star_rect = Rect::from_min_size(
        Pos2::new(img_rect.right() - 30.0, img_rect.top() + 6.0),
        Vec2::new(24.0, 24.0),
    );
    let star_resp = ui.interact(star_rect, card_resp.id.with("fav"), Sense::click());
    let star_alpha = ui.ctx().animate_bool_responsive(
        card_resp.id.with("star_vis"),
        is_fav || hovered || star_resp.hovered(),
    );
    if star_alpha > 0.01 {
        let bg_a = (star_alpha * 195.0) as u8;
        let fg_base = if is_fav { AMBER } else { TEXT_SECONDARY };
        let fg = Color32::from_rgba_unmultiplied(
            fg_base.r(),
            fg_base.g(),
            fg_base.b(),
            (star_alpha * 255.0) as u8,
        );
        ui.painter().rect_filled(
            star_rect,
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(10, 12, 18, bg_a),
        );
        ui.painter().text(
            star_rect.center(),
            Align2::CENTER_CENTER,
            if is_fav { "★" } else { "☆" },
            FontId::proportional(13.5),
            fg,
        );
    }

    // Card footer text
    let text_x = card_rect.left() + 10.0;
    let max_text_w = (size.x - 20.0).max(20.0);
    let title_galley = ui.painter().layout(
        truncate_chars(title, 30),
        FontId::proportional(13.0),
        if selected { Color32::WHITE } else { TEXT_PRIMARY },
        max_text_w,
    );
    ui.painter().galley(
        Pos2::new(text_x, img_rect.bottom() + 9.0),
        title_galley,
        TEXT_PRIMARY,
    );

    let sub_galley = ui.painter().layout_no_wrap(
        truncate_chars(subtitle, 36),
        FontId::proportional(11.0),
        TEXT_SECONDARY,
    );
    ui.painter().galley(
        Pos2::new(text_x, img_rect.bottom() + 30.0),
        sub_galley,
        TEXT_SECONDARY,
    );

    ui.painter().rect_stroke(
        card_rect,
        CornerRadius::same(10),
        border,
        egui::StrokeKind::Inside,
    );

    (card_resp.clicked(), star_resp.clicked())
}

#[allow(clippy::too_many_arguments)]
fn draw_list_row(
    ui: &mut egui::Ui,
    thumbs: &mut ThumbCache,
    preview: Option<&Path>,
    title: &str,
    subtitle: &str,
    right_meta: &str,
    selected: bool,
    is_fav: bool,
    height: f32,
) -> (bool, bool) {
    let size = Vec2::new(ui.available_width(), height);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("row_hover"), resp.hovered());
    let sel_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("row_sel"), selected);
    let bg = lerp_color(lerp_color(BG_CARD, BG_CARD_HOVER, hover_t), ACCENT_SOFT, sel_t);
    let border = Stroke::new(
        1.0 + sel_t * 0.5,
        lerp_color(BORDER_SUBTLE, ACCENT, sel_t),
    );
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        bg,
        border,
        egui::StrokeKind::Inside,
    );

    let thumb_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, rect.top() + 5.0),
        Vec2::new(86.0, height - 10.0),
    );
    paint_thumb_rect(ui, thumbs, preview, thumb_rect, CornerRadius::same(5));

    let text_x = thumb_rect.right() + 12.0;
    ui.painter().text(
        Pos2::new(text_x, rect.top() + 14.0),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(13.5),
        if selected { Color32::WHITE } else { TEXT_PRIMARY },
    );
    ui.painter().text(
        Pos2::new(text_x, rect.top() + 34.0),
        Align2::LEFT_TOP,
        subtitle,
        FontId::proportional(11.5),
        TEXT_SECONDARY,
    );

    let star_rect = Rect::from_min_size(
        Pos2::new(rect.right() - 34.0, rect.center().y - 12.0),
        Vec2::new(24.0, 24.0),
    );
    let star_resp = ui.interact(star_rect, resp.id.with("fav"), Sense::click());
    if is_fav || resp.hovered() || star_resp.hovered() {
        ui.painter().text(
            star_rect.center(),
            Align2::CENTER_CENTER,
            if is_fav { "★" } else { "☆" },
            FontId::proportional(14.0),
            if is_fav { AMBER } else { TEXT_DIM },
        );
    }

    if !right_meta.is_empty() {
        ui.painter().text(
            Pos2::new(star_rect.left() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            right_meta,
            FontId::proportional(11.0),
            TEXT_DIM,
        );
    }

    (resp.clicked(), star_resp.clicked())
}

fn draw_hero_image(
    ui: &mut egui::Ui,
    thumbs: &mut ThumbCache,
    preview: Option<&Path>,
    outline: Option<&Path>,
    size: Vec2,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    paint_thumb_rect(ui, thumbs, preview, rect, CornerRadius::same(10));

    if let Some(outline_path) = outline
        && let Some(tex) = thumbs.get_or_request(outline_path)
    {
        let badge_size = Vec2::new(88.0, 62.0);
        let badge_rect = Rect::from_min_size(
            Pos2::new(rect.right() - badge_size.x - 8.0, rect.top() + 8.0),
            badge_size,
        );
        ui.painter().rect_filled(
            badge_rect,
            CornerRadius::same(7),
            Color32::from_rgba_unmultiplied(10, 12, 18, 195),
        );
        let inner = badge_rect.shrink(6.0);
        ui.painter().image(
            tex.id(),
            inner,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );
}

fn paint_thumb_rect(
    ui: &mut egui::Ui,
    thumbs: &mut ThumbCache,
    path: Option<&Path>,
    rect: Rect,
    rounding: CornerRadius,
) {
    ui.painter().rect_filled(rect, rounding, BG_SURFACE);
    if let Some(p) = path
        && let Some(tex) = thumbs.get_or_request(p)
    {
        let alpha = ui
            .ctx()
            .animate_bool_with_time(Id::new(("thumb_fade", p)), true, 0.16);
        let tint = Color32::from_rgba_unmultiplied(255, 255, 255, (alpha * 255.0) as u8);
        egui::Image::new(tex)
            .fit_to_exact_size(rect.size())
            .corner_radius(rounding)
            .tint(tint)
            .paint_at(ui, rect);
    }
}

fn nav_button(ui: &mut egui::Ui, label: &str, count: usize, active: bool) -> bool {
    let size = Vec2::new(ui.available_width(), 34.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("nav_h"), resp.hovered());
    let active_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("nav_a"), active);
    let bg = lerp_color(
        lerp_color(Color32::TRANSPARENT, BG_CARD_HOVER, hover_t),
        ACCENT_SOFT,
        active_t,
    );
    ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    if active_t > 0.01 {
        let h = (rect.height() - 12.0) * active_t;
        let bar = Rect::from_center_size(Pos2::new(rect.left() + 1.5, rect.center().y), Vec2::new(3.0, h));
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), ACCENT);
    }
    ui.painter().text(
        Pos2::new(rect.left() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        lerp_color(TEXT_SECONDARY, Color32::WHITE, active_t.max(hover_t * 0.5)),
    );
    ui.painter().text(
        Pos2::new(rect.right() - 10.0, rect.center().y),
        Align2::RIGHT_CENTER,
        count.to_string(),
        FontId::proportional(11.5),
        lerp_color(TEXT_DIM, ACCENT, active_t),
    );
    resp.clicked()
}

fn fav_nav_button(ui: &mut egui::Ui, count: usize, active: bool) -> bool {
    let size = Vec2::new(ui.available_width(), 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if active {
        Color32::from_rgba_premultiplied(245, 158, 11, 28)
    } else if resp.hovered() {
        BG_CARD_HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    ui.painter().text(
        Pos2::new(rect.left() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        "★ Favorites",
        FontId::proportional(13.0),
        if active { AMBER } else { TEXT_SECONDARY },
    );
    ui.painter().text(
        Pos2::new(rect.right() - 10.0, rect.center().y),
        Align2::RIGHT_CENTER,
        count.to_string(),
        FontId::proportional(11.5),
        if active { AMBER } else { TEXT_DIM },
    );
    resp.clicked()
}

fn telemetry_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5).color(TEXT_DIM));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).size(11.5).strong().color(TEXT_PRIMARY));
        });
    });
}

fn combo_filter(
    ui: &mut egui::Ui,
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

fn show_tags_and_description(ui: &mut egui::Ui, tags: &[String], description: &str, id: &str) {
    if !tags.is_empty() {
        section_header(ui, "Tags");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
            for tag in tags {
                pill(ui, tag, BG_SURFACE, TEXT_SECONDARY);
            }
        });
    }
    if !description.trim().is_empty() {
        section_header(ui, "About");
        let cleaned = description
            .replace("<br/>", "\n")
            .replace("<br />", "\n")
            .replace("<br>", "\n");
        ui.label(RichText::new(cleaned.trim()).size(12.5).color(TEXT_SECONDARY));
    }
    ui.add_space(12.0);
    ui.label(RichText::new(format!("folder: {id}")).size(10.5).color(TEXT_DIM));
}

fn unique_sorted<'a>(iter: impl Iterator<Item = &'a str>) -> Vec<String> {
    iter.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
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

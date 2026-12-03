use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Instant;

use eframe::egui::{
    self, Color32, Id, Key, Margin, Modifiers, RichText, ScrollArea, Stroke, UserData, Vec2,
    ViewportCommand,
};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use scrutineer_ui::components::{
    ButtonVariant, StatusKind, button, callout, debug_hud, empty_state, error_state, filter_chip,
    library_card, search_bar, sidebar_nav_item, skeleton_card, status_badge, status_bar,
    toast_card,
};
use scrutineer_ui::{
    GamepadInput, Motion, NavAction, Palette, Spacing, ThemeMode, TypeScale, apply_theme,
    install_fonts, semibold_family,
};

const FIXTURE_CAR_COUNT: usize = 5_000;

fn main() -> eframe::Result {
    let mut args = std::env::args().skip(1);
    let mut screenshot_dir: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            screenshot_dir = args.next().map(PathBuf::from);
        }
    }
    if let Some(dir) = &screenshot_dir {
        let _ = std::fs::create_dir_all(dir);
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Scrutineer UI — Component Gallery (5,000 Fixture Cars)",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            apply_theme(&cc.egui_ctx, ThemeMode::Dark);
            Ok(Box::new(GalleryApp::new(screenshot_dir)))
        }),
    )
}

#[derive(Copy, Clone)]
struct ShotSpec {
    filename: &'static str,
    section: GallerySection,
    mode: ThemeMode,
    size: [f32; 2],
}

const SHOTS: [ShotSpec; 6] = [
    ShotSpec {
        filename: "components_1280x800_dark.png",
        section: GallerySection::Components,
        mode: ThemeMode::Dark,
        size: [1280.0, 800.0],
    },
    ShotSpec {
        filename: "components_1280x800_light.png",
        section: GallerySection::Components,
        mode: ThemeMode::Light,
        size: [1280.0, 800.0],
    },
    ShotSpec {
        filename: "grid5000_1280x800_dark.png",
        section: GallerySection::Grid5000,
        mode: ThemeMode::Dark,
        size: [1280.0, 800.0],
    },
    ShotSpec {
        filename: "grid5000_1280x800_light.png",
        section: GallerySection::Grid5000,
        mode: ThemeMode::Light,
        size: [1280.0, 800.0],
    },
    ShotSpec {
        filename: "grid5000_2560x1440_dark.png",
        section: GallerySection::Grid5000,
        mode: ThemeMode::Dark,
        size: [2560.0, 1440.0],
    },
    ShotSpec {
        filename: "grid5000_2560x1440_light.png",
        section: GallerySection::Grid5000,
        mode: ThemeMode::Light,
        size: [2560.0, 1440.0],
    },
];

#[derive(Copy, Clone, PartialEq, Eq)]
enum GallerySection {
    Components,
    Grid5000,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum LocaleSample {
    English,
    GermanExpanded,
    LatinExtended,
}

struct FakeCar {
    name: String,
    brand: &'static str,
    class: &'static str,
    bhp: u32,
    tint: Color32,
    search_text: String,
}

struct GalleryApp {
    mode: ThemeMode,
    scale: f32,
    reduce_motion: bool,
    locale: LocaleSample,
    section: GallerySection,
    show_debug_hud: bool,

    // Interactive gallery state
    sample_query: String,
    chip_kunos: bool,
    chip_mod: bool,
    toast_visible: bool,
    toast_text: String,

    // 5,000-car fixture state
    cars: Vec<FakeCar>,
    grid_query: String,
    brand_filter: Option<&'static str>,
    filtered: Vec<usize>,
    matcher: Matcher,
    matcher_buf: Vec<char>,
    selected_idx: Option<usize>,
    focused_pos: usize,
    last_cols: usize,
    multi_selected: HashSet<usize>,
    gamepad: GamepadInput,

    // Frame timing for F12 debug HUD
    last_frame: Instant,
    smoothed_frame_ms: f32,
    last_visible_items: usize,

    // Automated --screenshot <dir> state machine
    screenshot_dir: Option<PathBuf>,
    shot_index: usize,
    shot_wait_frames: u8,
    shot_requested: bool,
}

impl GalleryApp {
    fn new(screenshot_dir: Option<PathBuf>) -> Self {
        let cars = generate_fixture_cars(FIXTURE_CAR_COUNT);
        let filtered = (0..cars.len()).collect();
        let reduce_motion = screenshot_dir.is_some();
        Self {
            mode: ThemeMode::Dark,
            scale: 1.0,
            reduce_motion,
            locale: LocaleSample::English,
            section: GallerySection::Components,
            show_debug_hud: true,
            sample_query: String::new(),
            chip_kunos: true,
            chip_mod: false,
            toast_visible: true,
            toast_text: "Moved 'fixture_gt3_042' to disabled mods.".into(),
            cars,
            grid_query: String::new(),
            brand_filter: None,
            filtered,
            matcher: Matcher::new(Config::DEFAULT),
            matcher_buf: Vec::with_capacity(128),
            selected_idx: Some(0),
            focused_pos: 0,
            last_cols: 4,
            multi_selected: HashSet::from([1, 2]),
            gamepad: GamepadInput::new(),
            last_frame: Instant::now(),
            smoothed_frame_ms: 4.0,
            last_visible_items: 0,
            screenshot_dir,
            shot_index: 0,
            shot_wait_frames: 0,
            shot_requested: false,
        }
    }

    fn step_screenshots(&mut self, ctx: &egui::Context) {
        let Some(dir) = self.screenshot_dir.clone() else {
            return;
        };

        // Check if a requested screenshot arrived this frame.
        let captured = ctx.input(|i| {
            i.events.iter().find_map(|ev| match ev {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = captured
            && let Some(spec) = SHOTS.get(self.shot_index)
        {
            let out = dir.join(spec.filename);
            let _ = image::save_buffer(
                &out,
                img.as_raw(),
                img.width() as u32,
                img.height() as u32,
                image::ColorType::Rgba8,
            );
            self.shot_index += 1;
            self.shot_wait_frames = 0;
            self.shot_requested = false;
        }

        let Some(spec) = SHOTS.get(self.shot_index) else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };

        if self.shot_wait_frames == 0 {
            self.section = spec.section;
            self.mode = spec.mode;
            apply_theme(ctx, spec.mode);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::from(spec.size)));
        }
        self.shot_wait_frames = self.shot_wait_frames.saturating_add(1);
        if self.shot_wait_frames >= 4 && !self.shot_requested {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::default()));
            self.shot_requested = true;
        }
        ctx.request_repaint();
    }

    fn refilter(&mut self) {
        let q = self.grid_query.trim();
        let pattern =
            (!q.is_empty()).then(|| Pattern::parse(q, CaseMatching::Ignore, Normalization::Smart));
        let mut scored: Vec<(usize, u32)> = Vec::with_capacity(self.cars.len());

        for (idx, car) in self.cars.iter().enumerate() {
            if let Some(brand) = self.brand_filter
                && car.brand != brand
            {
                continue;
            }
            match &pattern {
                Some(pat) => {
                    self.matcher_buf.clear();
                    let hay = Utf32Str::new(&car.search_text, &mut self.matcher_buf);
                    if let Some(score) = pat.score(hay, &mut self.matcher) {
                        scored.push((idx, score));
                    }
                }
                None => scored.push((idx, 0)),
            }
        }
        if pattern.is_some() {
            scored.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        }
        self.filtered = scored.into_iter().map(|(i, _)| i).collect();
    }
}

impl eframe::App for GalleryApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.step_screenshots(ctx);
        let dt_ms = self.last_frame.elapsed().as_secs_f32() * 1000.0;
        self.last_frame = Instant::now();
        self.smoothed_frame_ms = self.smoothed_frame_ms * 0.85 + dt_ms.min(100.0) * 0.15;

        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F12)) {
            self.show_debug_hud = !self.show_debug_hud;
        }

        // Poll gilrs gamepad (D-pad/stick moves focus, A activates, B goes back, LB/RB switches tabs).
        let actions = self.gamepad.poll();
        if !actions.is_empty() {
            for action in actions {
                match action {
                    NavAction::PrevSection | NavAction::NextSection => {
                        self.section = match self.section {
                            GallerySection::Components => GallerySection::Grid5000,
                            GallerySection::Grid5000 => GallerySection::Components,
                        };
                    }
                    NavAction::Left => {
                        self.focused_pos = self.focused_pos.saturating_sub(1);
                    }
                    NavAction::Right => {
                        if !self.filtered.is_empty() {
                            self.focused_pos = (self.focused_pos + 1).min(self.filtered.len() - 1);
                        }
                    }
                    NavAction::Up => {
                        self.focused_pos = self.focused_pos.saturating_sub(self.last_cols.max(1));
                    }
                    NavAction::Down => {
                        if !self.filtered.is_empty() {
                            self.focused_pos = (self.focused_pos + self.last_cols.max(1))
                                .min(self.filtered.len() - 1);
                        }
                    }
                    NavAction::Activate => {
                        if self.section == GallerySection::Grid5000
                            && let Some(&car_idx) = self.filtered.get(self.focused_pos)
                        {
                            self.selected_idx = Some(car_idx);
                        } else if self.section == GallerySection::Components {
                            self.toast_visible = !self.toast_visible;
                        }
                    }
                    NavAction::Back => {
                        if !self.multi_selected.is_empty() {
                            self.multi_selected.clear();
                        } else if !self.grid_query.is_empty() || self.brand_filter.is_some() {
                            self.grid_query.clear();
                            self.brand_filter = None;
                            self.refilter();
                        } else if self.section == GallerySection::Grid5000 {
                            self.section = GallerySection::Components;
                        }
                    }
                }
            }
            ctx.request_repaint();
        }

        ctx.set_pixels_per_point(self.scale);
        let p = Palette::for_mode(self.mode);
        let motion = Motion::new(self.reduce_motion);

        // Bottom persistent status bar
        egui::TopBottomPanel::bottom("gallery_status_bar")
            .exact_height(28.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .inner_margin(Margin::symmetric(12, 5)),
            )
            .show(ctx, |ui| {
                status_bar(
                    ui,
                    &p,
                    "Fixture mode · 5,000 synthetic cars loaded",
                    Some(1.0),
                    "Gallery v0.1",
                    if self.mode == ThemeMode::Dark {
                        "Dark · Inter"
                    } else {
                        "Light · Inter"
                    },
                );
            });

        // Left sidebar
        egui::SidePanel::left("gallery_sidebar")
            .resizable(false)
            .exact_width(204.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .inner_margin(Margin::same(Spacing::LG as i8)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("SCRUTINEER UI")
                        .font(egui::FontId::new(TypeScale::SUBHEAD, semibold_family()))
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("Component Gallery")
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
                ui.add_space(Spacing::LG);

                if sidebar_nav_item(
                    ui,
                    &p,
                    motion,
                    "Components & States",
                    None,
                    self.section == GallerySection::Components,
                )
                .clicked()
                {
                    self.section = GallerySection::Components;
                }
                if sidebar_nav_item(
                    ui,
                    &p,
                    motion,
                    "5,000-Car Grid",
                    Some(self.filtered.len()),
                    self.section == GallerySection::Grid5000,
                )
                .clicked()
                {
                    self.section = GallerySection::Grid5000;
                }

                ui.add_space(Spacing::LG);
                ui.label(
                    RichText::new("THEME")
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
                ui.horizontal(|ui| {
                    if filter_chip(ui, &p, "Dark", self.mode == ThemeMode::Dark).clicked() {
                        self.mode = ThemeMode::Dark;
                        apply_theme(ctx, self.mode);
                    }
                    if filter_chip(ui, &p, "Light", self.mode == ThemeMode::Light).clicked() {
                        self.mode = ThemeMode::Light;
                        apply_theme(ctx, self.mode);
                    }
                });

                ui.add_space(Spacing::MD);
                ui.label(
                    RichText::new("SCALE")
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
                ui.horizontal_wrapped(|ui| {
                    for &(label, s) in &[("75%", 0.75), ("100%", 1.0), ("150%", 1.5), ("200%", 2.0)]
                    {
                        if filter_chip(ui, &p, label, (self.scale - s).abs() < 0.01).clicked() {
                            self.scale = s;
                        }
                    }
                });

                ui.add_space(Spacing::MD);
                ui.checkbox(&mut self.reduce_motion, "Reduce motion");
                ui.checkbox(&mut self.show_debug_hud, "Debug HUD (F12)");

                ui.add_space(Spacing::MD);
                ui.label(
                    RichText::new("LOCALE TEST")
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
                ui.vertical(|ui| {
                    if filter_chip(ui, &p, "EN", self.locale == LocaleSample::English).clicked() {
                        self.locale = LocaleSample::English;
                    }
                    if filter_chip(
                        ui,
                        &p,
                        "DE (+30% length)",
                        self.locale == LocaleSample::GermanExpanded,
                    )
                    .clicked()
                    {
                        self.locale = LocaleSample::GermanExpanded;
                    }
                    if filter_chip(
                        ui,
                        &p,
                        "HU / SR / DE glyphs",
                        self.locale == LocaleSample::LatinExtended,
                    )
                    .clicked()
                    {
                        self.locale = LocaleSample::LatinExtended;
                    }
                });

                ui.add_space(Spacing::MD);
                ui.label(
                    RichText::new("GAMEPAD (gilrs)")
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
                let gp_label = self
                    .gamepad
                    .connected_name()
                    .unwrap_or_else(|| "No controller detected".into());
                ui.label(
                    RichText::new(gp_label)
                        .font(TypeScale::caption())
                        .color(p.text_secondary),
                );
            });

        // Main panel
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_canvas)
                    .inner_margin(Margin::same(Spacing::LG as i8)),
            )
            .show(ctx, |ui| match self.section {
                GallerySection::Components => self.show_components_view(ui, &p, motion),
                GallerySection::Grid5000 => self.show_5000_grid(ui, &p, motion),
            });

        if self.show_debug_hud {
            debug_hud(
                ctx,
                &p,
                self.smoothed_frame_ms,
                self.last_visible_items,
                self.filtered.len(),
                0,
                0.0,
            );
        }
    }
}

impl GalleryApp {
    fn show_components_view(&mut self, ui: &mut egui::Ui, p: &Palette, motion: Motion) {
        self.last_visible_items = 0;

        let (drive_cta, disable_cta, search_hint) = match self.locale {
            LocaleSample::English => (
                "Drive again",
                "Disable mod",
                "Search cars, tracks, servers…",
            ),
            LocaleSample::GermanExpanded => (
                "Erneut fahren (Schnellstart)",
                "Modifikation deaktivieren",
                "Fahrzeuge, Strecken, Server durchsuchen…",
            ),
            LocaleSample::LatinExtended => (
                "Különleges ő/ű · Vožnja č/ć/đ",
                "Überprüfung ä/ö/ü/ß",
                "Árvíztűrő tükörfúrógép · Čačak · Straße",
            ),
        };

        ScrollArea::vertical().show(ui, |ui| {
            ui.label(
                RichText::new("Typography & Latin Extended (Inter)")
                    .font(egui::FontId::new(TypeScale::TITLE, semibold_family()))
                    .color(p.text_primary),
            );
            ui.label(
                RichText::new("Display 24 · Title 18 · Subhead 15 · Body 13 (min) · Caption 11 (non-essential)")
                    .font(TypeScale::body())
                    .color(p.text_secondary),
            );
            ui.label(
                RichText::new("Hungarian: ő ű Ő Ű  ·  Serbian Latin: č ć đ š ž  ·  German: ä ö ü ß  ·  Tabular: 01:42.839 | 24 ms | 18/24")
                    .font(TypeScale::body())
                    .color(p.text_primary),
            );

            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Buttons & Focus Ring")
                    .font(egui::FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.horizontal_wrapped(|ui| {
                let _ = button(ui, p, ButtonVariant::Primary, drive_cta, true, false);
                let _ = button(ui, p, ButtonVariant::Primary, "Focused", true, true);
                let _ = button(ui, p, ButtonVariant::Secondary, disable_cta, true, false);
                let _ = button(ui, p, ButtonVariant::Subtle, "Open folder", true, false);
                let _ = button(ui, p, ButtonVariant::Destructive, "Delete permanently…", true, false);
                let _ = button(ui, p, ButtonVariant::Primary, "Disabled", false, false);
            });

            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Search, Filter Chips & Status Badges (never colour alone)")
                    .font(egui::FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            search_bar(ui, p, Id::new("sample_search"), &mut self.sample_query, search_hint, 320.0);
            ui.horizontal_wrapped(|ui| {
                if filter_chip(ui, p, "Official", self.chip_kunos).clicked() {
                    self.chip_kunos = !self.chip_kunos;
                }
                if filter_chip(ui, p, "Community Mod", self.chip_mod).clicked() {
                    self.chip_mod = !self.chip_mod;
                }
                status_badge(ui, p, StatusKind::Success, "Ready (all content)");
                status_badge(ui, p, StatusKind::Warning, "Missing 2 cars");
                status_badge(ui, p, StatusKind::Error, "Launch failed");
                status_badge(ui, p, StatusKind::Info, "Scanning 412/1240");
            });

            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Card States (Default, Selected, Multi-Selected, Focused, Skeleton)")
                    .font(egui::FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.horizontal_wrapped(|ui| {
                let card_size = Vec2::new(220.0, 180.0);
                let img_h = 124.0;
                let _ = library_card(
                    ui, p, motion, Id::new("c_def"), "Apex GT3 Prototype", "Scuderia · GT3",
                    Some(Color32::from_rgb(52, 62, 82)), false, false, false, card_size, img_h,
                );
                let _ = library_card(
                    ui, p, motion, Id::new("c_sel"), "Nordic Touring 94", "Nordic · Touring",
                    Some(Color32::from_rgb(58, 72, 68)), true, false, false, card_size, img_h,
                );
                let _ = library_card(
                    ui, p, motion, Id::new("c_mul"), "Formula Junior 08", "Monoposto · Open Wheel",
                    Some(Color32::from_rgb(76, 62, 58)), false, true, false, card_size, img_h,
                );
                let _ = library_card(
                    ui, p, motion, Id::new("c_foc"), "Focused Card (Keyboard)", "Focus ring · 2 px",
                    Some(Color32::from_rgb(58, 56, 78)), false, false, true, card_size, img_h,
                );
                skeleton_card(ui, p, card_size, img_h);
            });

            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Honest States (Partial, Empty, Error, Undo Toast)")
                    .font(egui::FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            callout(
                ui,
                p,
                StatusKind::Warning,
                "Partial metadata warning",
                "Metadata couldn't be parsed: content/cars/example_gt3/ui/ui_car.json — showing folder name only.",
            );
            ui.add_space(Spacing::SM);
            let _ = empty_state(
                ui,
                p,
                "No cars match 'xyz'",
                "Try clearing your search or switching back to All sources.",
                Some("Clear filters"),
            );
            ui.add_space(Spacing::SM);
            let _ = error_state(
                ui,
                p,
                "Couldn't read Assetto Corsa folder",
                "The configured folder no longer contains a content/ directory.",
                "Choose folder…",
            );
            ui.add_space(Spacing::SM);
            if self.toast_visible {
                if toast_card(ui, p, &self.toast_text, "Undo") {
                    self.toast_visible = false;
                }
            } else if button(ui, p, ButtonVariant::Secondary, "Show Undo toast again", true, false).clicked() {
                self.toast_visible = true;
            }
        });
    }

    fn show_5000_grid(&mut self, ui: &mut egui::Ui, p: &Palette, motion: Motion) {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            changed |= search_bar(
                ui,
                p,
                Id::new("grid5000_search"),
                &mut self.grid_query,
                "Filter 5,000 fixture cars (same-frame nucleo)…",
                300.0,
            );
            for brand in ["Apex", "Nordic", "Monoposto", "Veloce", "Stahl"] {
                let active = self.brand_filter == Some(brand);
                if filter_chip(ui, p, brand, active).clicked() {
                    self.brand_filter = if active { None } else { Some(brand) };
                    changed = true;
                }
            }
            if !self.multi_selected.is_empty() {
                ui.label(
                    RichText::new(format!("{} selected", self.multi_selected.len()))
                        .font(TypeScale::body())
                        .color(p.accent_text),
                );
                if button(ui, p, ButtonVariant::Subtle, "Clear selection", true, false).clicked() {
                    self.multi_selected.clear();
                }
            }
        });
        if changed {
            self.refilter();
        }

        ui.add_space(Spacing::MD);

        if self.filtered.is_empty() {
            self.last_visible_items = 0;
            if empty_state(
                ui,
                p,
                "No fixture cars match your filter",
                "Clear the search query or brand chip to view all 5,000 fixture cars.",
                Some("Clear filters"),
            ) {
                self.grid_query.clear();
                self.brand_filter = None;
                self.refilter();
            }
            return;
        }

        let gap = Spacing::MD;
        let avail_w = (ui.available_width() - 12.0).max(230.0);
        let cols = ((avail_w + gap) / (236.0 + gap)).floor().max(1.0) as usize;
        self.last_cols = cols;
        let card_w = (avail_w - gap * (cols as f32 - 1.0)) / cols as f32;
        let img_h = (card_w * 9.0 / 16.0).round();
        let card_h = img_h + 58.0;
        let total_rows = self.filtered.len().div_ceil(cols);

        let mut visible_count = 0usize;
        let ctrl_down = ui.input(|i| i.modifiers.command);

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
                            let Some(&car_idx) = self.filtered.get(pos) else {
                                break;
                            };
                            visible_count += 1;
                            let car = &self.cars[car_idx];
                            let subtitle =
                                format!("{} · {} · {} bhp", car.brand, car.class, car.bhp);
                            let resp = library_card(
                                ui,
                                p,
                                motion,
                                Id::new(("fix_car", car_idx)),
                                &car.name,
                                &subtitle,
                                Some(car.tint),
                                self.selected_idx == Some(car_idx),
                                self.multi_selected.contains(&car_idx),
                                self.focused_pos == pos,
                                Vec2::new(card_w, card_h),
                                img_h,
                            );
                            if resp.clicked() {
                                if ctrl_down {
                                    if !self.multi_selected.remove(&car_idx) {
                                        self.multi_selected.insert(car_idx);
                                    }
                                } else {
                                    self.selected_idx = Some(car_idx);
                                }
                            }
                        }
                    });
                    ui.add_space(gap - ui.spacing().item_spacing.y);
                }
            },
        );
        self.last_visible_items = visible_count;
    }
}

fn generate_fixture_cars(count: usize) -> Vec<FakeCar> {
    let brands = [
        "Apex",
        "Nordic",
        "Monoposto",
        "Veloce",
        "Stahl",
        "Tatra",
        "Lumen",
        "Korsa",
    ];
    let classes = [
        "GT3",
        "GT4",
        "Touring",
        "Open Wheel",
        "Prototype",
        "Street",
        "Rally",
    ];
    let tints = [
        Color32::from_rgb(48, 58, 76),
        Color32::from_rgb(54, 68, 64),
        Color32::from_rgb(70, 58, 56),
        Color32::from_rgb(58, 54, 74),
        Color32::from_rgb(64, 64, 52),
    ];

    (0..count)
        .map(|i| {
            let brand = brands[i % brands.len()];
            let class = classes[(i / brands.len()) % classes.len()];
            let bhp = 180 + ((i * 37) % 720) as u32;
            let id = format!("fixture_{}_{:04}", brand.to_ascii_lowercase(), i + 1);
            let name = format!("{brand} {class} Spec {:04}", i + 1);
            let search_text = format!("{name} {brand} {class} {bhp}bhp {id}");
            FakeCar {
                name,
                brand,
                class,
                bhp,
                tint: tints[i % tints.len()],
                search_text,
            }
        })
        .collect()
}

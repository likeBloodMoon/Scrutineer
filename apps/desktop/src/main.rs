#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod thumbs;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, Layout, RichText, ScrollArea, Vec2};
use scrutineer_content::{Car, CarFilter, ScanReport, SearchEngine, Track, scan_library};
use scrutineer_paths::AcPaths;

use crate::thumbs::ThumbCache;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 740.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Scrutineer",
        options,
        Box::new(|cc| Ok(Box::new(ScrutineerApp::new(cc.egui_ctx.clone())))),
    )
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Tab {
    Cars,
    Tracks,
}

struct ScrutineerApp {
    paths: Option<AcPaths>,
    path_input: String,
    path_error: Option<String>,
    show_path_bar: bool,
    show_warnings: bool,

    tab: Tab,
    scanning: bool,
    scan_rx: Option<Receiver<ScanReport>>,
    last_elapsed: Option<Duration>,

    cars: Vec<Car>,
    tracks: Vec<Track>,
    warnings: Vec<String>,
    brands: Vec<String>,
    classes: Vec<String>,
    countries: Vec<String>,

    query: String,
    selected_brand: Option<String>,
    selected_class: Option<String>,
    selected_country: Option<String>,

    search: SearchEngine,
    filtered_cars: Vec<usize>,
    filtered_tracks: Vec<usize>,

    selected_car: Option<usize>,
    selected_skin: usize,
    selected_track: Option<usize>,
    selected_layout: usize,

    thumbs: ThumbCache,
}

impl ScrutineerApp {
    fn new(ctx: egui::Context) -> Self {
        let detected = AcPaths::detect();
        let path_input = detected
            .as_ref()
            .map(|p| p.install_dir.to_string_lossy().into_owned())
            .unwrap_or_default();
        let show_path_bar = detected.is_none();

        let mut app = Self {
            paths: detected,
            path_input,
            path_error: None,
            show_path_bar,
            show_warnings: false,
            tab: Tab::Cars,
            scanning: false,
            scan_rx: None,
            last_elapsed: None,
            cars: Vec::new(),
            tracks: Vec::new(),
            warnings: Vec::new(),
            brands: Vec::new(),
            classes: Vec::new(),
            countries: Vec::new(),
            query: String::new(),
            selected_brand: None,
            selected_class: None,
            selected_country: None,
            search: SearchEngine::new(),
            filtered_cars: Vec::new(),
            filtered_tracks: Vec::new(),
            selected_car: None,
            selected_skin: 0,
            selected_track: None,
            selected_layout: 0,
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
            },
        );
        self.filtered_tracks =
            self.search
                .filter_tracks(&self.tracks, &self.query, self.selected_country.as_deref());
    }

    fn apply_custom_path(&mut self, ctx: &egui::Context) {
        let trimmed = self.path_input.trim();
        if let Some(valid) = AcPaths::from_install_dir(PathBuf::from(trimmed)) {
            self.paths = Some(valid);
            self.path_error = None;
            self.show_path_bar = false;
            self.start_scan(ctx);
        } else {
            self.path_error = Some("Folder does not contain a content/ directory.".into());
        }
    }
}

impl eframe::App for ScrutineerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_scan();
        self.thumbs.poll(ctx);

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("Scrutineer");
                ui.separator();

                let cars_label = format!("Cars ({})", self.cars.len());
                let tracks_label = format!("Tracks ({})", self.tracks.len());
                if ui
                    .selectable_label(self.tab == Tab::Cars, cars_label)
                    .clicked()
                {
                    self.tab = Tab::Cars;
                }
                if ui
                    .selectable_label(self.tab == Tab::Tracks, tracks_label)
                    .clicked()
                {
                    self.tab = Tab::Tracks;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("AC Folder").clicked() {
                        self.show_path_bar = !self.show_path_bar;
                    }
                    if ui
                        .add_enabled(!self.scanning && self.paths.is_some(), egui::Button::new("Rescan"))
                        .clicked()
                    {
                        self.start_scan(ctx);
                    }
                    if self.scanning {
                        ui.spinner();
                        ui.label("Scanning...");
                    } else if let Some(elapsed) = self.last_elapsed {
                        ui.label(
                            RichText::new(format!("{:.0} ms", elapsed.as_secs_f64() * 1000.0))
                                .weak(),
                        );
                    }
                });
            });

            if self.show_path_bar {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("AC install:");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.path_input)
                            .desired_width(420.0)
                            .hint_text(r"C:\Steam\steamapps\common\assettocorsa"),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button("Load").clicked() || enter {
                        self.apply_custom_path(ctx);
                    }
                    if let Some(err) = &self.path_error {
                        ui.colored_label(Color32::from_rgb(230, 90, 90), err);
                    } else if self.paths.is_none() {
                        ui.colored_label(
                            Color32::from_rgb(230, 160, 60),
                            "Assetto Corsa not auto-detected. Enter the folder containing content/.",
                        );
                    }
                });
            }

            ui.separator();
            let mut filter_changed = false;
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .desired_width(280.0)
                        .hint_text("Search name, brand, tags..."),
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
                    }
                    Tab::Tracks => {
                        filter_changed |= combo_filter(
                            ui,
                            "country_filter",
                            "Country",
                            &mut self.selected_country,
                            &self.countries,
                        );
                    }
                }

                let has_filter = !self.query.is_empty()
                    || self.selected_brand.is_some()
                    || self.selected_class.is_some()
                    || self.selected_country.is_some();
                if has_filter && ui.button("Clear").clicked() {
                    self.query.clear();
                    self.selected_brand = None;
                    self.selected_class = None;
                    self.selected_country = None;
                    filter_changed = true;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let count = match self.tab {
                        Tab::Cars => self.filtered_cars.len(),
                        Tab::Tracks => self.filtered_tracks.len(),
                    };
                    ui.label(RichText::new(format!("{count} shown")).weak());
                });
            });
            if filter_changed {
                self.refresh_filters();
            }
            ui.add_space(2.0);
        });

        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some(paths) = &self.paths {
                    ui.label(
                        RichText::new(paths.install_dir.to_string_lossy())
                            .small()
                            .weak(),
                    );
                }
                if !self.warnings.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let text = format!("{} scan warning(s)", self.warnings.len());
                        if ui
                            .link(RichText::new(text).color(Color32::from_rgb(230, 175, 70)))
                            .clicked()
                        {
                            self.show_warnings = !self.show_warnings;
                        }
                    });
                }
            });
        });

        egui::SidePanel::right("detail_panel")
            .default_width(360.0)
            .min_width(280.0)
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Cars => self.show_car_detail(ui),
                    Tab::Tracks => self.show_track_detail(ui),
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Cars => self.show_car_list(ui),
            Tab::Tracks => self.show_track_list(ui),
        });

        if self.show_warnings {
            egui::Window::new("Scan Warnings")
                .open(&mut self.show_warnings)
                .default_size([560.0, 320.0])
                .show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| {
                        for w in &self.warnings {
                            ui.label(w);
                        }
                    });
                });
        }
    }
}

impl ScrutineerApp {
    fn show_car_list(&mut self, ui: &mut egui::Ui) {
        if self.filtered_cars.is_empty() {
            ui.centered_and_justified(|ui| {
                let msg = if self.scanning {
                    "Scanning cars..."
                } else if self.cars.is_empty() {
                    "No cars found."
                } else {
                    "No cars match the current filter."
                };
                ui.label(RichText::new(msg).weak());
            });
            return;
        }

        let row_height = 60.0;
        let total = self.filtered_cars.len();

        ScrollArea::vertical().auto_shrink([false; 2]).show_rows(
            ui,
            row_height,
            total,
            |ui, row_range| {
                for row in row_range {
                    let car_idx = self.filtered_cars[row];
                    let car = &self.cars[car_idx];
                    let selected = self.selected_car == Some(car_idx);

                    let response = ui
                        .horizontal(|ui| {
                            ui.set_min_width(ui.available_width());
                            ui.set_height(row_height - 4.0);
                            draw_thumb(
                                ui,
                                &mut self.thumbs,
                                car.preview.as_deref(),
                                Vec2::new(96.0, 54.0),
                            );
                            ui.vertical(|ui| {
                                let title = RichText::new(&car.name).strong();
                                let label = if selected {
                                    title.color(ui.visuals().selection.stroke.color)
                                } else {
                                    title
                                };
                                ui.label(label);
                                let subtitle = join_meta(&[
                                    &car.brand,
                                    &car.class,
                                    car.year.as_deref().unwrap_or(""),
                                    &car.specs.bhp,
                                ]);
                                ui.label(RichText::new(subtitle).small().weak());
                            });
                        })
                        .response
                        .interact(egui::Sense::click());

                    if selected {
                        ui.painter().rect_stroke(
                            response.rect,
                            4.0,
                            ui.visuals().selection.stroke,
                            egui::StrokeKind::Inside,
                        );
                    }

                    if response.clicked() && self.selected_car != Some(car_idx) {
                        self.selected_car = Some(car_idx);
                        self.selected_skin = 0;
                    }
                }
            },
        );
    }

    fn show_track_list(&mut self, ui: &mut egui::Ui) {
        if self.filtered_tracks.is_empty() {
            ui.centered_and_justified(|ui| {
                let msg = if self.scanning {
                    "Scanning tracks..."
                } else if self.tracks.is_empty() {
                    "No tracks found."
                } else {
                    "No tracks match the current filter."
                };
                ui.label(RichText::new(msg).weak());
            });
            return;
        }

        let row_height = 60.0;
        let total = self.filtered_tracks.len();

        ScrollArea::vertical().auto_shrink([false; 2]).show_rows(
            ui,
            row_height,
            total,
            |ui, row_range| {
                for row in row_range {
                    let track_idx = self.filtered_tracks[row];
                    let track = &self.tracks[track_idx];
                    let selected = self.selected_track == Some(track_idx);

                    let response = ui
                        .horizontal(|ui| {
                            ui.set_min_width(ui.available_width());
                            ui.set_height(row_height - 4.0);
                            draw_thumb(
                                ui,
                                &mut self.thumbs,
                                track.preview.as_deref(),
                                Vec2::new(96.0, 54.0),
                            );
                            ui.vertical(|ui| {
                                let title = RichText::new(&track.name).strong();
                                let label = if selected {
                                    title.color(ui.visuals().selection.stroke.color)
                                } else {
                                    title
                                };
                                ui.label(label);
                                let layouts_note = if track.layouts.len() > 1 {
                                    format!("{} layouts", track.layouts.len())
                                } else {
                                    String::new()
                                };
                                let subtitle = join_meta(&[
                                    &track.country,
                                    &track.city,
                                    &track.length,
                                    &layouts_note,
                                ]);
                                ui.label(RichText::new(subtitle).small().weak());
                            });
                        })
                        .response
                        .interact(egui::Sense::click());

                    if selected {
                        ui.painter().rect_stroke(
                            response.rect,
                            4.0,
                            ui.visuals().selection.stroke,
                            egui::StrokeKind::Inside,
                        );
                    }

                    if response.clicked() && self.selected_track != Some(track_idx) {
                        self.selected_track = Some(track_idx);
                        self.selected_layout = 0;
                    }
                }
            },
        );
    }

    fn show_car_detail(&mut self, ui: &mut egui::Ui) {
        let Some(car_idx) = self.selected_car else {
            ui.label(RichText::new("Select a car to inspect.").weak());
            return;
        };
        let car = &self.cars[car_idx];
        let active_preview = car
            .skins
            .get(self.selected_skin)
            .and_then(|s| s.preview.as_deref())
            .or(car.preview.as_deref());

        let width = ui.available_width().min(340.0);
        draw_thumb(
            ui,
            &mut self.thumbs,
            active_preview,
            Vec2::new(width, width * 9.0 / 16.0),
        );
        ui.add_space(6.0);
        ui.heading(&car.name);
        ui.label(
            RichText::new(join_meta(&[
                &car.brand,
                &car.class,
                &car.country,
                car.year.as_deref().unwrap_or(""),
            ]))
            .weak(),
        );
        ui.label(RichText::new(format!("id: {}", car.id)).small().weak());

        if !car.skins.is_empty() {
            ui.add_space(8.0);
            let current_name = car
                .skins
                .get(self.selected_skin)
                .map(|s| s.name.as_str())
                .unwrap_or("");
            egui::ComboBox::from_label(format!("Skins ({})", car.skins.len()))
                .selected_text(current_name)
                .show_ui(ui, |ui| {
                    for (i, skin) in car.skins.iter().enumerate() {
                        ui.selectable_value(&mut self.selected_skin, i, &skin.name);
                    }
                });
        }

        let specs = [
            ("Power", car.specs.bhp.as_str()),
            ("Torque", car.specs.torque.as_str()),
            ("Weight", car.specs.weight.as_str()),
            ("Top speed", car.specs.topspeed.as_str()),
            ("0-100", car.specs.acceleration.as_str()),
            ("P/W ratio", car.specs.pwratio.as_str()),
        ];
        if specs.iter().any(|(_, v)| !v.is_empty()) {
            ui.add_space(8.0);
            egui::Grid::new("car_specs")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    for (label, val) in specs {
                        if !val.is_empty() {
                            ui.label(RichText::new(label).weak());
                            ui.label(val);
                            ui.end_row();
                        }
                    }
                });
        }

        show_tags_and_description(ui, &car.tags, &car.description);
    }

    fn show_track_detail(&mut self, ui: &mut egui::Ui) {
        let Some(track_idx) = self.selected_track else {
            ui.label(RichText::new("Select a track to inspect.").weak());
            return;
        };
        let track = &self.tracks[track_idx];
        let active_layout = track.layouts.get(self.selected_layout);
        let active_preview = active_layout
            .and_then(|l| l.preview.as_deref())
            .or(track.preview.as_deref());

        let width = ui.available_width().min(340.0);
        draw_thumb(
            ui,
            &mut self.thumbs,
            active_preview,
            Vec2::new(width, width * 9.0 / 16.0),
        );
        ui.add_space(6.0);
        ui.heading(&track.name);
        ui.label(RichText::new(join_meta(&[&track.country, &track.city])).weak());
        ui.label(RichText::new(format!("id: {}", track.id)).small().weak());

        if !track.layouts.is_empty() {
            ui.add_space(8.0);
            let current_name = active_layout.map(|l| l.name.as_str()).unwrap_or("");
            egui::ComboBox::from_label(format!("Layouts ({})", track.layouts.len()))
                .selected_text(current_name)
                .show_ui(ui, |ui| {
                    for (i, layout) in track.layouts.iter().enumerate() {
                        ui.selectable_value(&mut self.selected_layout, i, &layout.name);
                    }
                });
        }

        let length = active_layout
            .map(|l| l.length.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(track.length.as_str());
        let pitboxes = active_layout
            .map(|l| l.pitboxes.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(track.pitboxes.as_str());

        if !length.is_empty() || !pitboxes.is_empty() {
            ui.add_space(8.0);
            egui::Grid::new("track_specs")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    if !length.is_empty() {
                        ui.label(RichText::new("Length").weak());
                        ui.label(length);
                        ui.end_row();
                    }
                    if !pitboxes.is_empty() {
                        ui.label(RichText::new("Pitboxes").weak());
                        ui.label(pitboxes);
                        ui.end_row();
                    }
                });
        }

        show_tags_and_description(ui, &track.tags, &track.description);
    }
}

fn draw_thumb(
    ui: &mut egui::Ui,
    thumbs: &mut ThumbCache,
    path: Option<&std::path::Path>,
    size: Vec2,
) {
    if let Some(p) = path
        && let Some(tex) = thumbs.get_or_request(p)
    {
        ui.add(
            egui::Image::new(tex)
                .fit_to_exact_size(size)
                .corner_radius(4.0),
        );
        return;
    }
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 4.0, ui.visuals().faint_bg_color);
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

fn show_tags_and_description(ui: &mut egui::Ui, tags: &[String], description: &str) {
    if !tags.is_empty() {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for tag in tags {
                ui.label(RichText::new(format!("[{tag}]")).small().weak());
            }
        });
    }
    if !description.trim().is_empty() {
        ui.add_space(8.0);
        let cleaned = description
            .replace("<br/>", "\n")
            .replace("<br />", "\n")
            .replace("<br>", "\n");
        ui.label(cleaned.trim());
    }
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

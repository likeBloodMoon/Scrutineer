use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::{
    self, ColorImage, TextureHandle, TextureOptions, UserData, Vec2, ViewportCommand,
};
use scrutineer_content::{Car, CarSpecs, Skin, Track};
use scrutineer_ui::{DriveStatus, ScrutineerUi, ThemeMode, UiSnapshot, apply_theme, install_fonts};

#[derive(Copy, Clone)]
enum ShotScenario {
    Detail12Skins,
    BrandPickerOpen,
    ThreeActiveFilters,
}

#[derive(Copy, Clone)]
struct Shot {
    file: &'static str,
    scenario: ShotScenario,
    size: [f32; 2],
}

const SHOTS: [Shot; 6] = [
    Shot {
        file: "detail_12skins_1280x800.png",
        scenario: ShotScenario::Detail12Skins,
        size: [1280.0, 800.0],
    },
    Shot {
        file: "detail_12skins_1920x1080.png",
        scenario: ShotScenario::Detail12Skins,
        size: [1920.0, 1080.0],
    },
    Shot {
        file: "brand_picker_1280x800.png",
        scenario: ShotScenario::BrandPickerOpen,
        size: [1280.0, 800.0],
    },
    Shot {
        file: "brand_picker_1920x1080.png",
        scenario: ShotScenario::BrandPickerOpen,
        size: [1920.0, 1080.0],
    },
    Shot {
        file: "active_filters_1280x800.png",
        scenario: ShotScenario::ThreeActiveFilters,
        size: [1280.0, 800.0],
    },
    Shot {
        file: "active_filters_1920x1080.png",
        scenario: ShotScenario::ThreeActiveFilters,
        size: [1920.0, 1080.0],
    },
];

fn main() -> eframe::Result {
    let mut args = std::env::args().skip(1);
    let mut out_dir = PathBuf::from("docs/design/screenshots");
    while let Some(arg) = args.next() {
        if arg == "--screenshot"
            && let Some(dir) = args.next()
        {
            out_dir = PathBuf::from(dir);
        }
    }
    let _ = std::fs::create_dir_all(&out_dir);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Scrutineer Library Screenshot Harness",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            apply_theme(&cc.egui_ctx, ThemeMode::Dark);
            Ok(Box::new(ShotApp::new(&cc.egui_ctx, out_dir)))
        }),
    )
}

struct ShotApp {
    ui: ScrutineerUi,
    cars: Vec<Car>,
    tracks: Vec<Track>,
    warnings: Vec<String>,
    favs: HashSet<String>,
    aliases: HashMap<String, String>,
    smart_lists: Vec<(String, String)>,
    textures: Vec<(PathBuf, TextureHandle)>,
    out_dir: PathBuf,
    shot_idx: usize,
    wait_frames: u8,
    requested: bool,
}

impl ShotApp {
    fn new(ctx: &egui::Context, out_dir: PathBuf) -> Self {
        let mut ui = ScrutineerUi::new();
        ui.reduce_motion = true;

        let palettes: [[u8; 3]; 12] = [
            [42, 74, 128],
            [140, 46, 52],
            [44, 104, 82],
            [138, 102, 42],
            [88, 62, 126],
            [56, 86, 102],
            [112, 68, 52],
            [62, 72, 92],
            [48, 96, 114],
            [120, 56, 78],
            [74, 98, 54],
            [96, 82, 64],
        ];
        let mut textures = Vec::new();
        for (i, rgb) in palettes.iter().enumerate() {
            let p = PathBuf::from(format!("fixture_skin_{i}.png"));
            let tex = make_gradient_tex(ctx, &format!("fix_{i}"), *rgb);
            textures.push((p, tex));
        }

        // 12 skins for the hero fixture car
        let skins: Vec<Skin> = (0..12)
            .map(|i| Skin {
                id: format!("{:02}_livery", i + 1),
                name: format!("#{:02} Works Livery {}", (i + 1) * 7, i + 1),
                preview: Some(PathBuf::from(format!("fixture_skin_{i}.png"))),
            })
            .collect();

        let brands = [
            ("Apex", "Germany"),
            ("Apex", "Germany"),
            ("Alba", "Italy"),
            ("Aurelia", "Italy"),
            ("Korsa", "Japan"),
            ("Kronos", "Germany"),
            ("Lumen", "UK"),
            ("Monoposto", "Italy"),
            ("Nordic", "Sweden"),
            ("Stahl", "Germany"),
            ("Tatra", "Austria"),
            ("Veloce", "Italy"),
        ];
        let classes = ["GT3", "GT4", "Touring", "Prototype", "Street"];
        let cars: Vec<Car> = (0..27)
            .map(|i| {
                let (brand, country) = brands[i % brands.len()];
                let class = classes[i % classes.len()];
                let bhp = 360 + ((i * 45) % 320) as u32;
                let wt = 1080 + ((i * 55) % 420) as u32;
                let name = if i == 0 {
                    "Apex GT3 Evo 2026".to_string()
                } else {
                    format!("{brand} {class} Spec {:02}", i + 1)
                };
                Car {
                    id: format!("fixture_car_{:02}", i + 1),
                    dir: PathBuf::from(format!("content/cars/fixture_car_{:02}", i + 1)),
                    name: name.clone(),
                    brand: brand.into(),
                    class: class.into(),
                    country: country.into(),
                    author: "Scrutineer Fixtures".into(),
                    year: Some("2026".into()),
                    year_num: Some(2026),
                    tags: vec!["gt3".into(), "race".into(), "endurance".into()],
                    description: "A purpose-built endurance GT3 fixture vehicle designed to test 3-line description clamping, normalized technical specifications, and the wrapping 3-per-row livery grid at both 1280×800 and 1920×1080 without clipping or horizontal overflow. Clicking More reveals the full technical notes and chassis summary.".into(),
                    specs: CarSpecs {
                        bhp: if i == 0 { "570bhp".into() } else { format!("{bhp}bhp") },
                        torque: "640Nm".into(),
                        weight: if i == 0 { "1250kg".into() } else { format!("{wt}kg") },
                        topspeed: "305km/h".into(),
                        acceleration: "3.2s 0-100".into(),
                        pwratio: "2.19kg/hp".into(),
                        bhp_num: Some(if i == 0 { 570.0 } else { bhp as f32 }),
                        weight_num: Some(if i == 0 { 1250.0 } else { wt as f32 }),
                    },
                    power_curve: vec![
                        (1000.0, 90.0),
                        (2500.0, 210.0),
                        (4500.0, 390.0),
                        (6500.0, 540.0),
                        (7500.0, 570.0),
                        (8200.0, 550.0),
                    ],
                    torque_curve: vec![
                        (1000.0, 320.0),
                        (2500.0, 520.0),
                        (4500.0, 640.0),
                        (6500.0, 590.0),
                        (7500.0, 530.0),
                        (8200.0, 470.0),
                    ],
                    skins: if i == 0 {
                        skins.clone()
                    } else {
                        vec![skins[i % skins.len()].clone()]
                    },
                    preview: Some(PathBuf::from(format!("fixture_skin_{}.png", i % palettes.len()))),
                    badge: None,
                    search_text: format!("{name} {brand} {class} {country}"),
                }
            })
            .collect();

        Self {
            ui,
            cars,
            tracks: Vec::new(),
            warnings: vec![
                "car 'broken_01': missing ui/ui_car.json".into(),
                "car 'broken_02': missing ui/ui_car.json".into(),
                "car 'broken_03': invalid ui/ui_car.json".into(),
            ],
            favs: HashSet::from(["fixture_car_01".into()]),
            aliases: HashMap::new(),
            smart_lists: vec![("Fast GT3s".into(), "class:GT3 power>500".into())],
            textures,
            out_dir,
            shot_idx: 0,
            wait_frames: 0,
            requested: false,
        }
    }
}

impl eframe::App for ShotApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let captured = ctx.input(|i| {
            i.events.iter().find_map(|ev| match ev {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = captured
            && let Some(shot) = SHOTS.get(self.shot_idx)
        {
            let _ = image::save_buffer(
                self.out_dir.join(shot.file),
                img.as_raw(),
                img.width() as u32,
                img.height() as u32,
                image::ColorType::Rgba8,
            );
            self.shot_idx += 1;
            self.wait_frames = 0;
            self.requested = false;
        }

        let Some(shot) = SHOTS.get(self.shot_idx) else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };

        if self.wait_frames == 0 {
            self.ui.theme_mode = ThemeMode::Dark;
            apply_theme(ctx, ThemeMode::Dark);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::from(shot.size)));
            match shot.scenario {
                ShotScenario::Detail12Skins => {
                    self.ui.brand_picker.open = false;
                    self.ui.show_more_filters = false;
                    self.ui.set_query_string(String::new());
                }
                ShotScenario::BrandPickerOpen => {
                    self.ui.show_more_filters = false;
                    self.ui.set_query_string(String::new());
                    self.ui.brand_picker.open = true;
                    self.ui.brand_picker.just_opened = true;
                }
                ShotScenario::ThreeActiveFilters => {
                    self.ui.brand_picker.open = false;
                    self.ui.show_more_filters = false;
                    self.ui
                        .set_query_string("brand:Apex class:GT3 power>500".into());
                }
            }
        }

        let snap = UiSnapshot {
            data_generation: 1,
            state_generation: 1,
            first_run_complete: true,
            detected_ac_dir: Some(Path::new("C:/Fixture/assettocorsa")),
            detected_docs_dir: Some(Path::new("C:/Fixture/Documents")),
            path_error: None,
            scanning: false,
            last_elapsed: Some(Duration::from_millis(32)),
            platform_label: "Windows",
            cars: &self.cars,
            tracks: &self.tracks,
            warnings: &self.warnings,
            favorite_cars: &self.favs,
            favorite_tracks: &self.favs,
            thumb_cache_mb: 12.4,
            active_jobs: 0,
            detail_panel_width: Some(540.0),
            brand_aliases: &self.aliases,
            smart_lists: &self.smart_lists,
            drive_status: &DriveStatus::Idle,
            weathers: &[],
            features: Default::default(),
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
            ac_settings: &Default::default(),
            mod_sizes: &HashMap::new(),
            replays: &[],
            setups: &[],
            thumb_accents: &HashMap::new(),
            update_status: &scrutineer_ui::UpdateStatus::Idle,
        };

        let _ = self.ui.update(ctx, &snap, |path| {
            self.textures
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, t)| t.clone())
        });

        self.wait_frames = self.wait_frames.saturating_add(1);
        if self.wait_frames >= 5 && !self.requested {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::default()));
            self.requested = true;
        }
        ctx.request_repaint();
    }
}

fn make_gradient_tex(ctx: &egui::Context, name: &str, base: [u8; 3]) -> TextureHandle {
    let (w, h) = (320usize, 180usize);
    let mut pixels = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let fy = y as f32 / h as f32;
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let shade = 0.72 + 0.35 * (1.0 - fy) + 0.12 * fx;
            pixels.push((base[0] as f32 * shade).clamp(0.0, 255.0) as u8);
            pixels.push((base[1] as f32 * shade).clamp(0.0, 255.0) as u8);
            pixels.push((base[2] as f32 * shade).clamp(0.0, 255.0) as u8);
            pixels.push(255);
        }
    }
    let img = ColorImage::from_rgba_unmultiplied([w, h], &pixels);
    ctx.load_texture(name, img, TextureOptions::LINEAR)
}

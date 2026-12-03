use std::time::Instant;

use egui::{Color32, Context, Id, RawInput, Rect, ScrollArea, Vec2, pos2};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use scrutineer_ui::components::library_card;
use scrutineer_ui::{Motion, Palette, Spacing, ThemeMode, apply_theme, install_fonts};

struct BenchCar {
    name: String,
    subtitle: String,
    search_text: String,
    tint: Color32,
}

fn make_5000_cars() -> Vec<BenchCar> {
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
    (0..5_000)
        .map(|i| {
            let brand = brands[i % brands.len()];
            let class = classes[(i / brands.len()) % classes.len()];
            let bhp = 180 + ((i * 37) % 720) as u32;
            let name = format!("{brand} {class} Spec {:04}", i + 1);
            let subtitle = format!("{brand} · {class} · {bhp} bhp");
            let search_text = format!("{name} {brand} {class} {bhp}bhp");
            BenchCar {
                name,
                subtitle,
                search_text,
                tint: Color32::from_rgb(52, 62, 80),
            }
        })
        .collect()
}

fn bench_layout(viewport: Vec2, cars: &[BenchCar], frames: usize) -> (f64, f64, usize) {
    let ctx = Context::default();
    install_fonts(&ctx);
    apply_theme(&ctx, ThemeMode::Dark);
    let p = Palette::DARK;
    let motion = Motion::new(true);

    let mut frame_ms = Vec::with_capacity(frames);
    let mut visible_last = 0usize;

    // Warmup 3 frames (font atlas + initial layout).
    for step in 0..(frames + 3) {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), viewport)),
            ..Default::default()
        };
        raw.time = Some(step as f64 * 0.016);

        let t0 = Instant::now();
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let gap = Spacing::MD;
                let avail_w = (ui.available_width() - 12.0).max(230.0);
                let cols = ((avail_w + gap) / (236.0 + gap)).floor().max(1.0) as usize;
                let card_w = (avail_w - gap * (cols as f32 - 1.0)) / cols as f32;
                let img_h = (card_w * 9.0 / 16.0).round();
                let card_h = img_h + 58.0;
                let total_rows = cars.len().div_ceil(cols);
                let scroll_y = ((step * 180) % 40_000) as f32;

                let mut visible = 0usize;
                ScrollArea::vertical()
                    .vertical_scroll_offset(scroll_y)
                    .auto_shrink([false; 2])
                    .show_rows(ui, card_h + gap, total_rows, |ui, range| {
                        for row in range {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for col in 0..cols {
                                    let idx = row * cols + col;
                                    let Some(car) = cars.get(idx) else {
                                        break;
                                    };
                                    visible += 1;
                                    let _ = library_card(
                                        ui,
                                        &p,
                                        motion,
                                        Id::new(("bench_car", idx)),
                                        &car.name,
                                        &car.subtitle,
                                        Some(car.tint),
                                        idx == 0,
                                        false,
                                        false,
                                        Vec2::new(card_w, card_h),
                                        img_h,
                                    );
                                }
                            });
                            ui.add_space(gap - ui.spacing().item_spacing.y);
                        }
                    });
                visible_last = visible;
            });
        });
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        if step >= 3 {
            frame_ms.push(elapsed_ms);
        }
    }

    frame_ms.sort_by(|a, b| a.total_cmp(b));
    let mean = frame_ms.iter().sum::<f64>() / frame_ms.len() as f64;
    let p99 = frame_ms[(frame_ms.len() * 99 / 100).min(frame_ms.len() - 1)];
    (mean, p99, visible_last)
}

fn bench_search(cars: &[BenchCar]) -> (f64, f64) {
    let queries = ["g", "gt", "gt3", "apex gt3", "nordic 042", "veloce rally"];
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::with_capacity(128);
    let mut times_ms = Vec::new();

    for _ in 0..10 {
        for q in queries {
            let t0 = Instant::now();
            let pat = Pattern::parse(q, CaseMatching::Ignore, Normalization::Smart);
            let mut scored: Vec<(usize, u32)> = Vec::with_capacity(cars.len());
            for (i, c) in cars.iter().enumerate() {
                buf.clear();
                let hay = Utf32Str::new(&c.search_text, &mut buf);
                if let Some(score) = pat.score(hay, &mut matcher) {
                    scored.push((i, score));
                }
            }
            scored.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
            assert!(!scored.is_empty());
            times_ms.push(elapsed_ms);
        }
    }

    times_ms.sort_by(|a, b| a.total_cmp(b));
    let mean = times_ms.iter().sum::<f64>() / times_ms.len() as f64;
    let p99 = times_ms[(times_ms.len() * 99 / 100).min(times_ms.len() - 1)];
    (mean, p99)
}

#[test]
fn headless_5000_car_layout_and_search_budget() {
    let cars = make_5000_cars();
    let (mean_1280, p99_1280, vis_1280) = bench_layout(Vec2::new(1280.0, 800.0), &cars, 100);
    let (mean_2560, p99_2560, vis_2560) = bench_layout(Vec2::new(2560.0, 1440.0), &cars, 100);
    let (search_mean, search_p99) = bench_search(&cars);

    println!("=== Headless 5,000-car benchmark (layout only, no GPU) ===");
    println!(
        "1280x800  layout: mean {mean_1280:.3} ms | p99 {p99_1280:.3} ms | visible {vis_1280}/5000"
    );
    println!(
        "2560x1440 layout: mean {mean_2560:.3} ms | p99 {p99_2560:.3} ms | visible {vis_2560}/5000"
    );
    println!("nucleo search (5,000 cars): mean {search_mean:.3} ms | p99 {search_p99:.3} ms");

    // Generous debug-mode safety ceiling; release-mode numbers are recorded in docs/design/perf.md.
    assert!(vis_1280 < 100, "grid must stay virtualized at 1280x800");
    assert!(vis_2560 < 150, "grid must stay virtualized at 2560x1440");
}

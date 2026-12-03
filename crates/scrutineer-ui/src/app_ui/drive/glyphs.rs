//! Weather tiles and their vector icons.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Glyph {
    Clear,
    FewClouds,
    Clouds,
    Overcast,
    Wind,
    Hot,
    Cold,
    Mist,
    Fog,
    Haze,
    Dust,
    Smoke,
    Drizzle,
    Rain,
    HeavyRain,
    Storm,
    Squall,
    Tornado,
    Hail,
    Snow,
    Sleet,
}

pub(super) fn glyph_for_kind(k: &WeatherKind) -> Glyph {
    match k.id {
        15 => Glyph::Clear,
        16 => Glyph::FewClouds,
        17 | 18 => Glyph::Clouds,
        19 => Glyph::Overcast,
        31 => Glyph::Wind,
        30 => Glyph::Hot,
        29 => Glyph::Cold,
        21 => Glyph::Mist,
        20 => Glyph::Fog,
        23 => Glyph::Haze,
        24 | 25 => Glyph::Dust,
        22 => Glyph::Smoke,
        3..=5 => Glyph::Drizzle,
        6 | 7 => Glyph::Rain,
        8 => Glyph::HeavyRain,
        0..=2 => Glyph::Storm,
        26 | 28 => Glyph::Squall,
        27 => Glyph::Tornado,
        32 => Glyph::Hail,
        9..=11 => Glyph::Snow,
        _ => Glyph::Sleet,
    }
}

pub(super) fn glyph_for_preset(w: &WeatherPreset) -> Glyph {
    if let Some(k) = w.weather_type.and_then(weather_kind) {
        return glyph_for_kind(k);
    }
    let n = format!("{} {}", w.id, w.name).to_lowercase();
    let has = |s: &str| n.contains(s);
    if has("thunder") || has("storm") {
        Glyph::Storm
    } else if has("heavy_rain") || has("heavy rain") {
        Glyph::HeavyRain
    } else if has("rain") {
        Glyph::Rain
    } else if has("drizzle") {
        Glyph::Drizzle
    } else if has("snow") {
        Glyph::Snow
    } else if has("fog") {
        Glyph::Fog
    } else if has("mist") {
        Glyph::Mist
    } else if has("heavy_clouds") || has("overcast") || has("heavy clouds") {
        Glyph::Overcast
    } else if has("light_clouds") || has("few") || has("mid_clear") {
        Glyph::FewClouds
    } else if has("cloud") || has("broken") {
        Glyph::Clouds
    } else {
        Glyph::Clear
    }
}

pub(super) fn weather_tile(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    glyph: Glyph,
    selected: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(104.0, 80.0), Sense::click());
    let rounding = CornerRadius::same(Radius::LG);
    let fill = if selected {
        p.accent_subtle
    } else if resp.hovered() {
        p.bg_elevated
    } else {
        p.bg_canvas
    };
    ui.painter().rect_filled(rect, rounding, fill);
    ui.painter().rect_stroke(
        rect,
        rounding,
        if selected {
            Stroke::new(1.5, p.focus_ring)
        } else {
            Stroke::new(1.0, p.border_subtle)
        },
        StrokeKind::Inside,
    );
    paint_glyph(
        ui.painter(),
        Pos2::new(rect.center().x, rect.top() + 28.0),
        36.0,
        glyph,
        p,
    );
    let font = if selected {
        FontId::new(TypeScale::CAPTION, semibold_family())
    } else {
        TypeScale::caption()
    };
    let text = one_line(ui, label, font, p.text_primary, rect.width() - 10.0);
    ui.painter().galley(
        Pos2::new(rect.center().x - text.size().x / 2.0, rect.bottom() - 22.0),
        text,
        p.text_primary,
    );
    if resp.has_focus() {
        paint_focus_ring(ui, p, rect, rounding);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.on_hover_text(label)
}

/// Small vector weather icons, painted so they work in both themes without image assets.
pub(super) fn paint_glyph(painter: &Painter, c: Pos2, s: f32, glyph: Glyph, p: &Palette) {
    let sun_c = Color32::from_rgb(0xFF, 0xC1, 0x3B);
    let rain_c = Color32::from_rgb(0x4A, 0x9B, 0xFF);
    let cloud_c = p.text_secondary;
    let dark_cloud = p.text_muted;
    let bolt_c = Color32::from_rgb(0xFF, 0xD2, 0x4D);
    let thin = Stroke::new(2.0, cloud_c);

    let sun = |center: Pos2, r: f32, color: Color32| {
        painter.circle_filled(center, r, color);
        for i in 0..8 {
            let d = Vec2::angled(i as f32 * std::f32::consts::TAU / 8.0);
            painter.line_segment(
                [center + d * (r + 3.0), center + d * (r + 7.0)],
                Stroke::new(2.0, color),
            );
        }
    };
    let cloud = |center: Pos2, w: f32, color: Color32| {
        painter.circle_filled(center + Vec2::new(-0.24 * w, 0.06 * w), 0.2 * w, color);
        painter.circle_filled(center + Vec2::new(0.0, -0.08 * w), 0.28 * w, color);
        painter.circle_filled(center + Vec2::new(0.25 * w, 0.06 * w), 0.2 * w, color);
        painter.rect_filled(
            Rect::from_min_max(
                center + Vec2::new(-0.24 * w, 0.0),
                center + Vec2::new(0.25 * w, 0.26 * w),
            ),
            CornerRadius::ZERO,
            color,
        );
    };
    let drops = |n: usize, color: Color32, len: f32| {
        let top = c.y + 0.32 * s;
        for i in 0..n {
            let x = c.x - 0.25 * s + i as f32 * (0.5 * s / (n.max(2) - 1) as f32);
            painter.line_segment(
                [Pos2::new(x + 2.0, top), Pos2::new(x - 2.0, top + len)],
                Stroke::new(2.0, color),
            );
        }
    };
    let flakes = |n: usize, color: Color32| {
        let y = c.y + 0.42 * s;
        for i in 0..n {
            let x = c.x - 0.22 * s + i as f32 * (0.44 * s / (n.max(2) - 1) as f32);
            let dy = if i % 2 == 0 { 0.0 } else { 4.0 };
            painter.circle_filled(Pos2::new(x, y + dy), 2.2, color);
        }
    };
    let lines = |n: usize, color: Color32, y0: f32| {
        for i in 0..n {
            let y = c.y + y0 + i as f32 * 6.0;
            let inset = if i % 2 == 0 { 0.0 } else { 0.08 * s };
            painter.line_segment(
                [
                    Pos2::new(c.x - 0.38 * s + inset, y),
                    Pos2::new(c.x + 0.38 * s - inset, y),
                ],
                Stroke::new(2.5, color),
            );
        }
    };
    let bolt = |at: Pos2| {
        painter.add(Shape::line(
            vec![
                at + Vec2::new(2.0, 0.0),
                at + Vec2::new(-4.0, 9.0),
                at + Vec2::new(2.0, 9.0),
                at + Vec2::new(-3.0, 18.0),
            ],
            Stroke::new(2.5, bolt_c),
        ));
    };
    let up = Vec2::new(0.0, -0.12 * s);

    match glyph {
        Glyph::Clear => sun(c, 0.22 * s, sun_c),
        Glyph::Hot => sun(c, 0.26 * s, Color32::from_rgb(0xFF, 0x7A, 0x2F)),
        Glyph::FewClouds => {
            sun(c + Vec2::new(-0.14 * s, -0.12 * s), 0.17 * s, sun_c);
            cloud(c + Vec2::new(0.1 * s, 0.08 * s), 0.6 * s, cloud_c);
        }
        Glyph::Clouds => {
            cloud(c + Vec2::new(-0.12 * s, -0.1 * s), 0.5 * s, dark_cloud);
            cloud(c + Vec2::new(0.08 * s, 0.06 * s), 0.7 * s, cloud_c);
        }
        Glyph::Overcast => cloud(c, 0.85 * s, dark_cloud),
        Glyph::Wind => {
            for (i, len) in [0.7f32, 0.9, 0.55].iter().enumerate() {
                let y = c.y - 0.2 * s + i as f32 * 0.2 * s;
                let x0 = c.x - 0.4 * s;
                painter.line_segment([Pos2::new(x0, y), Pos2::new(x0 + len * 0.8 * s, y)], thin);
                painter.circle_stroke(Pos2::new(x0 + len * 0.8 * s, y - 3.0), 3.0, thin);
            }
        }
        Glyph::Cold => {
            let ice = Color32::from_rgb(0x8F, 0xD3, 0xFF);
            for i in 0..3 {
                let d = Vec2::angled(i as f32 * std::f32::consts::PI / 3.0) * 0.32 * s;
                painter.line_segment([c - d, c + d], Stroke::new(2.5, ice));
            }
        }
        Glyph::Mist => {
            cloud(c + up, 0.6 * s, dark_cloud);
            lines(2, cloud_c, 0.2 * s);
        }
        Glyph::Fog => lines(4, cloud_c, -0.25 * s),
        Glyph::Haze => {
            sun(c + up, 0.15 * s, sun_c.gamma_multiply(0.7));
            lines(2, cloud_c, 0.22 * s);
        }
        Glyph::Dust => {
            let sand = Color32::from_rgb(0xC9, 0x9A, 0x5B);
            for i in 0..9 {
                let x = c.x - 0.32 * s + (i % 3) as f32 * 0.32 * s + (i / 3) as f32 * 3.0;
                let y = c.y - 0.25 * s + (i / 3) as f32 * 0.25 * s;
                painter.circle_filled(Pos2::new(x, y), 2.5, sand);
            }
        }
        Glyph::Smoke => {
            cloud(c + Vec2::new(-0.1 * s, -0.12 * s), 0.45 * s, dark_cloud);
            cloud(c + Vec2::new(0.12 * s, 0.1 * s), 0.55 * s, dark_cloud);
        }
        Glyph::Drizzle => {
            cloud(c + up, 0.75 * s, cloud_c);
            drops(3, rain_c, 4.0);
        }
        Glyph::Rain => {
            cloud(c + up, 0.75 * s, cloud_c);
            drops(3, rain_c, 8.0);
        }
        Glyph::HeavyRain => {
            cloud(c + up, 0.8 * s, dark_cloud);
            drops(5, rain_c, 10.0);
        }
        Glyph::Storm => {
            cloud(c + up, 0.8 * s, dark_cloud);
            bolt(c + Vec2::new(0.0, 0.22 * s));
            drops(2, rain_c, 6.0);
        }
        Glyph::Squall => {
            cloud(c + up, 0.8 * s, dark_cloud);
            for i in 0..3 {
                let y = c.y + 0.3 * s + i as f32 * 5.0;
                painter.line_segment(
                    [
                        Pos2::new(c.x - 0.35 * s, y),
                        Pos2::new(c.x + 0.3 * s, y - 3.0),
                    ],
                    thin,
                );
            }
        }
        Glyph::Tornado => {
            for i in 0..5 {
                let y = c.y - 0.32 * s + i as f32 * 0.15 * s;
                let half = 0.4 * s * (1.0 - i as f32 * 0.18);
                let x = c.x + i as f32 * 1.5;
                painter.line_segment(
                    [Pos2::new(x - half, y), Pos2::new(x + half, y)],
                    Stroke::new(2.5, dark_cloud),
                );
            }
        }
        Glyph::Hail => {
            cloud(c + up, 0.8 * s, dark_cloud);
            for i in 0..3 {
                let x = c.x - 0.2 * s + i as f32 * 0.2 * s;
                painter.circle_stroke(
                    Pos2::new(x, c.y + 0.42 * s),
                    3.0,
                    Stroke::new(1.5, p.text_primary),
                );
            }
        }
        Glyph::Snow => {
            cloud(c + up, 0.75 * s, cloud_c);
            flakes(4, p.text_primary);
        }
        Glyph::Sleet => {
            cloud(c + up, 0.75 * s, cloud_c);
            drops(2, rain_c, 6.0);
            painter.circle_filled(Pos2::new(c.x, c.y + 0.45 * s), 2.2, p.text_primary);
        }
    }
}

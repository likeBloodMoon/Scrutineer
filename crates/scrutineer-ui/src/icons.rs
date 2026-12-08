//! Crisp, pixel-snapped monochrome vector icons painted directly via `egui::Painter`.
//! Guarantees zero missing Unicode `□` boxes on any OS, font, or DPI scale.

use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NavIcon {
    Drive,
    Library,
    Online,
    Mods,
    Evo,
    Settings,
}

/// Paint a 15×15 monochrome navigation icon centered at `c`.
pub fn paint_nav_icon(painter: &Painter, icon: NavIcon, c: Pos2, color: Color32) {
    let s = Stroke::new(1.4, color);
    match icon {
        // Minimal steering wheel
        NavIcon::Drive => {
            let r = 6.2;
            painter.circle_stroke(c, r, s);
            painter.circle_filled(c, 1.5, color);
            // Horizontal spokes + bottom spoke
            painter.line_segment(
                [Pos2::new(c.x - r + 0.8, c.y), Pos2::new(c.x - 1.8, c.y)],
                s,
            );
            painter.line_segment(
                [Pos2::new(c.x + 1.8, c.y), Pos2::new(c.x + r - 0.8, c.y)],
                s,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y + 1.8), Pos2::new(c.x, c.y + r - 0.8)],
                s,
            );
        }
        // 2×2 clean rounded grid
        NavIcon::Library => {
            let box_s = Vec2::splat(4.8);
            let off = 3.3;
            for (dx, dy) in [(-off, -off), (off, -off), (-off, off), (off, off)] {
                let r = Rect::from_center_size(Pos2::new(c.x + dx, c.y + dy), box_s);
                painter.rect_stroke(r, CornerRadius::same(1), s, StrokeKind::Inside);
            }
        }
        // Minimal globe (outer ring + equator + meridian)
        NavIcon::Online => {
            let r = 6.2;
            painter.circle_stroke(c, r, s);
            painter.line_segment(
                [Pos2::new(c.x - r + 0.6, c.y), Pos2::new(c.x + r - 0.6, c.y)],
                s,
            );
            // Vertical ellipse approximated cleanly with 2 subtle arcs
            let pts_l: Vec<Pos2> = (0..=8)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32 / 8.0);
                    Pos2::new(c.x - a.cos() * 2.8, c.y + a.sin() * (r - 0.4))
                })
                .collect();
            let pts_r: Vec<Pos2> = (0..=8)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32 / 8.0);
                    Pos2::new(c.x + a.cos() * 2.8, c.y + a.sin() * (r - 0.4))
                })
                .collect();
            painter.add(egui::Shape::line(pts_l, Stroke::new(1.15, color)));
            painter.add(egui::Shape::line(pts_r, Stroke::new(1.15, color)));
        }
        // Stacked layers / packages
        NavIcon::Mods => {
            let top = vec![
                Pos2::new(c.x, c.y - 5.8),
                Pos2::new(c.x + 6.2, c.y - 2.3),
                Pos2::new(c.x, c.y + 1.2),
                Pos2::new(c.x - 6.2, c.y - 2.3),
                Pos2::new(c.x, c.y - 5.8),
            ];
            painter.add(egui::Shape::line(top, s));
            let mid = vec![
                Pos2::new(c.x - 5.8, c.y + 1.2),
                Pos2::new(c.x, c.y + 4.3),
                Pos2::new(c.x + 5.8, c.y + 1.2),
            ];
            painter.add(egui::Shape::line(mid, s));
            let bot = vec![
                Pos2::new(c.x - 5.8, c.y + 3.8),
                Pos2::new(c.x, c.y + 6.9),
                Pos2::new(c.x + 5.8, c.y + 3.8),
            ];
            painter.add(egui::Shape::line(bot, Stroke::new(1.2, color)));
        }
        // Telemetry lightning bolt (AC EVO)
        NavIcon::Evo => {
            let pts = vec![
                Pos2::new(c.x + 1.0, c.y - 6.2),
                Pos2::new(c.x - 4.6, c.y + 0.6),
                Pos2::new(c.x + 0.2, c.y + 0.6),
                Pos2::new(c.x - 1.2, c.y + 6.2),
                Pos2::new(c.x + 4.6, c.y - 0.8),
                Pos2::new(c.x - 0.2, c.y - 0.8),
                Pos2::new(c.x + 1.0, c.y - 6.2),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        // 3 horizontal tuner sliders
        NavIcon::Settings => {
            let rows = [(-4.2, 2.0), (0.0, -2.5), (4.2, 1.5)];
            for (dy, kx) in rows {
                let y = c.y + dy;
                painter.line_segment(
                    [Pos2::new(c.x - 6.0, y), Pos2::new(c.x + 6.0, y)],
                    Stroke::new(1.2, color),
                );
                painter.circle_filled(Pos2::new(c.x + kx, y), 1.9, color);
            }
        }
    }
}

/// Paint a crisp rotating chevron (`t = 0.0` points down, `t = 1.0` points up).
pub fn paint_chevron(painter: &Painter, c: Pos2, size: f32, open_t: f32, color: Color32) {
    let half = size * 0.5;
    let flip = 1.0 - 2.0 * open_t.clamp(0.0, 1.0);
    let y_edge = c.y - half * 0.45 * flip;
    let y_tip = c.y + half * 0.55 * flip;
    let pts = vec![
        Pos2::new(c.x - half, y_edge),
        Pos2::new(c.x, y_tip),
        Pos2::new(c.x + half, y_edge),
    ];
    painter.add(egui::Shape::line(pts, Stroke::new(1.5, color)));
}

/// Paint a crisp 12×12 padlock icon centered at `c` (for password-protected servers).
pub fn paint_lock(painter: &Painter, c: Pos2, color: Color32) {
    let s = Stroke::new(1.3, color);
    // Lock body
    let body = Rect::from_center_size(Pos2::new(c.x, c.y + 2.2), Vec2::new(8.5, 6.2));
    painter.rect_stroke(body, CornerRadius::same(2), s, StrokeKind::Inside);
    // Shackle arch above body
    let shackle: Vec<Pos2> = (0..=8)
        .map(|i| {
            let a = std::f32::consts::PI * (i as f32 / 8.0);
            Pos2::new(c.x - a.cos() * 2.5, c.y - 1.0 - a.sin() * 3.0)
        })
        .collect();
    painter.add(egui::Shape::line(shackle, s));
    // Keyhole dot
    painter.circle_filled(body.center(), 1.0, color);
}

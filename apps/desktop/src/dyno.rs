use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use crate::theme::{ACCENT, BG_SURFACE, BORDER, BORDER_SUBTLE, CYAN, TEXT_DIM, TEXT_PRIMARY};

/// Interactive power & torque dyno chart painted directly with egui::Painter.
pub fn show_dyno_chart(
    ui: &mut egui::Ui,
    car_id: &str,
    power: &[(f32, f32)],
    torque: &[(f32, f32)],
) {
    if power.len() < 2 && torque.len() < 2 {
        return;
    }

    // Smooth left-to-right "dyno pull" sweep whenever a car is selected.
    let anim_id = ui.id().with(("dyno_sweep", car_id));
    let reveal = ui.ctx().animate_bool_with_time(anim_id, true, 0.28);
    let eased = 1.0 - (1.0 - reveal).powi(3);

    let max_rpm = power
        .iter()
        .chain(torque.iter())
        .map(|(x, _)| *x)
        .fold(1000.0_f32, f32::max);
    let max_bhp = power.iter().map(|(_, y)| *y).fold(0.0_f32, f32::max);
    let max_nm = torque.iter().map(|(_, y)| *y).fold(0.0_f32, f32::max);
    let max_y = max_bhp.max(max_nm).max(1.0) * 1.1;

    let desired = Vec2::new(ui.available_width(), 148.0);
    let (outer_rect, response) = ui.allocate_exact_size(desired, Sense::hover());
    let painter = ui.painter();

    painter.rect(
        outer_rect,
        CornerRadius::same(8),
        BG_SURFACE,
        Stroke::new(1.0, BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );

    let pad_l = 12.0;
    let pad_r = 12.0;
    let pad_t = 24.0;
    let pad_b = 20.0;
    let plot = Rect::from_min_max(
        Pos2::new(outer_rect.left() + pad_l, outer_rect.top() + pad_t),
        Pos2::new(outer_rect.right() - pad_r, outer_rect.bottom() - pad_b),
    );
    if plot.width() <= 10.0 || plot.height() <= 10.0 {
        return;
    }

    // Horizontal grid lines
    for i in 0..=3 {
        let t = i as f32 / 3.0;
        let y = plot.bottom() - t * plot.height();
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(1.0, BORDER_SUBTLE),
        );
    }

    // Legend header inside card
    let legend_y = outer_rect.top() + 12.0;
    let mut lx = plot.left();
    if max_bhp > 0.0 {
        painter.circle_filled(Pos2::new(lx + 4.0, legend_y), 3.5, ACCENT);
        let text = format!("Power {:.0} bhp", max_bhp);
        painter.text(
            Pos2::new(lx + 11.0, legend_y),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(10.5),
            TEXT_PRIMARY,
        );
        lx += 105.0;
    }
    if max_nm > 0.0 {
        painter.circle_filled(Pos2::new(lx + 4.0, legend_y), 3.5, CYAN);
        let text = format!("Torque {:.0} Nm", max_nm);
        painter.text(
            Pos2::new(lx + 11.0, legend_y),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(10.5),
            TEXT_PRIMARY,
        );
    }

    let to_screen = |rpm: f32, val: f32| -> Pos2 {
        let nx = (rpm / max_rpm).clamp(0.0, 1.0);
        let ny = (val / max_y).clamp(0.0, 1.0);
        Pos2::new(
            plot.left() + nx * plot.width(),
            plot.bottom() - ny * plot.height(),
        )
    };

    let sweep_x = plot.left() + plot.width() * eased;
    let clipped = painter.with_clip_rect(Rect::from_min_max(
        Pos2::new(plot.left() - 2.0, plot.top() - 4.0),
        Pos2::new(sweep_x + 2.0, plot.bottom() + 4.0),
    ));
    if torque.len() >= 2 {
        let pts: Vec<Pos2> = torque.iter().map(|&(x, y)| to_screen(x, y)).collect();
        clipped.add(egui::Shape::line(pts, Stroke::new(2.0, CYAN)));
    }
    if power.len() >= 2 {
        let pts: Vec<Pos2> = power.iter().map(|&(x, y)| to_screen(x, y)).collect();
        clipped.add(egui::Shape::line(pts, Stroke::new(2.2, ACCENT)));
    }

    // X-axis labels (0 and max RPM)
    let axis_y = outer_rect.bottom() - 9.0;
    painter.text(
        Pos2::new(plot.left(), axis_y),
        Align2::LEFT_CENTER,
        "0 RPM",
        FontId::proportional(9.5),
        TEXT_DIM,
    );
    painter.text(
        Pos2::new(plot.right(), axis_y),
        Align2::RIGHT_CENTER,
        format!("{:.0} RPM", max_rpm),
        FontId::proportional(9.5),
        TEXT_DIM,
    );

    // Interactive hover crosshair + readout
    if let Some(pointer) = response.hover_pos()
        && plot.contains(pointer)
    {
        let t = ((pointer.x - plot.left()) / plot.width()).clamp(0.0, 1.0);
        let rpm = t * max_rpm;
        painter.line_segment(
            [
                Pos2::new(pointer.x, plot.top()),
                Pos2::new(pointer.x, plot.bottom()),
            ],
            Stroke::new(1.0, BORDER),
        );

        let mut parts = vec![format!("{:.0} rpm", rpm)];
        if let Some(p) = sample_curve(power, rpm) {
            painter.circle_filled(to_screen(rpm, p), 3.5, ACCENT);
            parts.push(format!("{:.0} bhp", p));
        }
        if let Some(tq) = sample_curve(torque, rpm) {
            painter.circle_filled(to_screen(rpm, tq), 3.5, CYAN);
            parts.push(format!("{:.0} Nm", tq));
        }

        let badge = parts.join(" · ");
        let anchor_x = pointer.x.clamp(plot.left() + 72.0, plot.right() - 72.0);
        let badge_pos = Pos2::new(anchor_x, plot.top() + 8.0);
        let galley = painter.layout_no_wrap(badge, FontId::proportional(10.0), Color32::WHITE);
        let bg_rect = Rect::from_center_size(badge_pos, galley.size() + Vec2::new(10.0, 5.0));
        painter.rect_filled(
            bg_rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(10, 12, 18, 230),
        );
        painter.galley(
            bg_rect.center() - galley.size() * 0.5,
            galley,
            Color32::WHITE,
        );
    }
}

fn sample_curve(curve: &[(f32, f32)], rpm: f32) -> Option<f32> {
    if curve.len() < 2 {
        return None;
    }
    if rpm <= curve[0].0 {
        return Some(curve[0].1);
    }
    for win in curve.windows(2) {
        let (x0, y0) = win[0];
        let (x1, y1) = win[1];
        if rpm >= x0 && rpm <= x1 && (x1 - x0).abs() > f32::EPSILON {
            let f = (rpm - x0) / (x1 - x0);
            return Some(y0 + f * (y1 - y0));
        }
    }
    curve.last().map(|(_, y)| *y)
}

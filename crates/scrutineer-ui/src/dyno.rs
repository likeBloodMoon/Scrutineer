use egui::{Align2, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::theme::{Motion, Palette, Radius, TypeScale};

/// Interactive power & torque dyno chart painted with `egui::Painter` using WCAG 2.2 AA tokens.
pub fn show_dyno_chart(
    ui: &mut Ui,
    p: &Palette,
    motion: Motion,
    car_id: &str,
    power: &[(f32, f32)],
    torque: &[(f32, f32)],
) {
    if power.len() < 2 && torque.len() < 2 {
        return;
    }

    let anim_id = ui.id().with(("dyno_sweep", car_id));
    let reveal = ui
        .ctx()
        .animate_bool_with_time(anim_id, true, motion.standard());
    let eased = 1.0 - (1.0 - reveal).powi(3);

    let max_rpm = power
        .iter()
        .chain(torque.iter())
        .map(|(x, _)| *x)
        .fold(1000.0_f32, f32::max);
    let max_bhp = power.iter().map(|(_, y)| *y).fold(0.0_f32, f32::max);
    let max_nm = torque.iter().map(|(_, y)| *y).fold(0.0_f32, f32::max);
    let max_y = max_bhp.max(max_nm).max(1.0) * 1.1;

    let desired = Vec2::new(ui.available_width(), 156.0);
    let (outer_rect, response) = ui.allocate_exact_size(desired, Sense::hover());
    let painter = ui.painter();

    painter.rect(
        outer_rect,
        CornerRadius::same(Radius::LG),
        p.bg_elevated,
        Stroke::new(1.0, p.border_subtle),
        StrokeKind::Inside,
    );

    let plot = Rect::from_min_max(
        Pos2::new(outer_rect.left() + 40.0, outer_rect.top() + 26.0),
        Pos2::new(outer_rect.right() - 12.0, outer_rect.bottom() - 20.0),
    );
    if plot.width() <= 10.0 || plot.height() <= 10.0 {
        return;
    }

    for i in 0..=3 {
        let t = i as f32 / 3.0;
        let y = plot.bottom() - t * plot.height();
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(1.0, p.border_subtle),
        );
        let tick_val = (t * max_y).round() as i32;
        painter.text(
            Pos2::new(plot.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            format!("{tick_val}"),
            TypeScale::mono_caption(),
            p.text_muted,
        );
    }

    let legend_y = outer_rect.top() + 13.0;
    let mut lx = outer_rect.left() + 12.0;
    if max_bhp > 0.0 {
        painter.circle_filled(Pos2::new(lx + 4.0, legend_y), 3.5, p.accent_text);
        painter.text(
            Pos2::new(lx + 11.0, legend_y),
            Align2::LEFT_CENTER,
            format!("Curve {max_bhp:.0} bhp"),
            TypeScale::mono_caption(),
            p.text_primary,
        );
        lx += 116.0;
    }
    if max_nm > 0.0 {
        painter.circle_filled(Pos2::new(lx + 4.0, legend_y), 3.5, p.status_success);
        painter.text(
            Pos2::new(lx + 11.0, legend_y),
            Align2::LEFT_CENTER,
            format!("{max_nm:.0} Nm"),
            TypeScale::mono_caption(),
            p.text_primary,
        );
    }
    if outer_rect.width() >= 300.0 {
        painter.text(
            Pos2::new(outer_rect.right() - 12.0, legend_y),
            Align2::RIGHT_CENTER,
            "power.lut",
            TypeScale::caption(),
            p.text_muted,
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
    let paint_area = |pts: &[Pos2], color: egui::Color32, top_alpha: u8| {
        if pts.len() < 2 {
            return;
        }
        let mut mesh = egui::Mesh::default();
        let top_c =
            egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), top_alpha);
        let bot_c = egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0);
        for (i, &pt) in pts.iter().enumerate() {
            let base = Pos2::new(pt.x, plot.bottom());
            let idx = (i * 2) as u32;
            mesh.colored_vertex(pt, top_c);
            mesh.colored_vertex(base, bot_c);
            if i > 0 {
                mesh.add_triangle(idx - 2, idx, idx - 1);
                mesh.add_triangle(idx, idx + 1, idx - 1);
            }
        }
        clipped.add(egui::Shape::mesh(mesh));
    };

    if torque.len() >= 2 {
        let pts: Vec<Pos2> = torque.iter().map(|&(x, y)| to_screen(x, y)).collect();
        paint_area(&pts, p.status_success, 34);
        clipped.add(egui::Shape::line(pts, Stroke::new(2.0, p.status_success)));
    }
    if power.len() >= 2 {
        let pts: Vec<Pos2> = power.iter().map(|&(x, y)| to_screen(x, y)).collect();
        paint_area(&pts, p.accent_text, 48);
        clipped.add(egui::Shape::line(pts, Stroke::new(2.2, p.accent_text)));
    }

    let axis_y = outer_rect.bottom() - 9.0;
    painter.text(
        Pos2::new(plot.left(), axis_y),
        Align2::LEFT_CENTER,
        "0 RPM",
        TypeScale::mono_caption(),
        p.text_muted,
    );
    painter.text(
        Pos2::new(plot.right(), axis_y),
        Align2::RIGHT_CENTER,
        format!("{max_rpm:.0} RPM"),
        TypeScale::mono_caption(),
        p.text_muted,
    );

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
            Stroke::new(1.0, p.border_strong),
        );

        let mut parts = vec![format!("{rpm:.0} rpm")];
        if let Some(bhp) = sample_curve(power, rpm) {
            painter.circle_filled(to_screen(rpm, bhp), 3.5, p.accent_text);
            parts.push(format!("{bhp:.0} bhp"));
        }
        if let Some(tq) = sample_curve(torque, rpm) {
            painter.circle_filled(to_screen(rpm, tq), 3.5, p.status_success);
            parts.push(format!("{tq:.0} Nm"));
        }

        let badge = parts.join(" · ");
        let anchor_x = pointer.x.clamp(plot.left() + 76.0, plot.right() - 76.0);
        let badge_pos = Pos2::new(anchor_x, plot.top() + 8.0);
        let galley =
            painter.layout_no_wrap(badge, FontId::monospace(TypeScale::CAPTION), p.text_primary);
        let bg_rect = Rect::from_center_size(badge_pos, galley.size() + Vec2::new(10.0, 5.0));
        painter.rect(
            bg_rect,
            CornerRadius::same(Radius::SM),
            p.bg_surface,
            Stroke::new(1.0, p.border_strong),
            StrokeKind::Inside,
        );
        painter.galley(
            bg_rect.center() - galley.size() * 0.5,
            galley,
            p.text_primary,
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

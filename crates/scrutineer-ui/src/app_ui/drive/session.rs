//! Session card: mode, race settings and track surface.

use super::*;

impl ScrutineerUi {
    pub(super) fn session_card(&mut self, ui: &mut Ui, p: &Palette, track: Option<&Track>) {
        card(ui, p, txt("drive-session"), |ui| {
            self.mode_segments(ui, p);
            if self.drive_form.mode == SessionMode::Race {
                let max = max_opponents(track, self.drive_form.layout_id.as_deref());
                self.drive_form.opponents = self.drive_form.opponents.min(max);
                ui.add_space(Spacing::LG);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(Spacing::XXL, Spacing::MD);
                    stepper(
                        ui,
                        p,
                        txt("drive-laps"),
                        &mut self.drive_form.laps,
                        1..=99,
                        "",
                        None,
                    );
                    let max_note = txtf("drive-max", &[("n", &max.to_string())]);
                    stepper(
                        ui,
                        p,
                        txt("drive-opponents"),
                        &mut self.drive_form.opponents,
                        0..=max,
                        "",
                        Some(&max_note),
                    );
                    stepper(
                        ui,
                        p,
                        txt("drive-ai-level"),
                        &mut self.drive_form.ai_level,
                        70..=100,
                        "%",
                        None,
                    );
                });
            }
            ui.add_space(Spacing::LG);
            field_label(ui, p, txt("drive-grip"));
            ui.horizontal_wrapped(|ui| {
                for grip in TrackGrip::ALL {
                    let label = format!("{}  {}%", txt(grip_key(grip)), grip.start_grip());
                    let resp = filter_chip(ui, p, &label, self.drive_form.grip == grip);
                    if resp.clicked() {
                        self.drive_form.grip = grip;
                    }
                    resp.on_hover_text(txt(grip_desc_key(grip)));
                }
            });
        });
    }

    pub(super) fn mode_segments(&mut self, ui: &mut Ui, p: &Palette) {
        let w = ui.available_width();
        let seg_w = ((w - 2.0 * Spacing::SM) / 3.0).floor();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = Spacing::SM;
            // One highlight that glides between the cards: fill under them, ring on top.
            let pill_fill = ui.painter().add(Shape::Noop);
            let origin = ui.cursor().min;
            let mut active_rect = None;
            for (mode, key, desc) in [
                (
                    SessionMode::Practice,
                    "drive-mode-practice",
                    "drive-mode-practice-desc",
                ),
                (
                    SessionMode::Hotlap,
                    "drive-mode-hotlap",
                    "drive-mode-hotlap-desc",
                ),
                (SessionMode::Race, "drive-mode-race", "drive-mode-race-desc"),
            ] {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(seg_w, 60.0), Sense::click());
                let active = self.drive_form.mode == mode;
                let rounding = CornerRadius::same(Radius::LG);
                if active {
                    active_rect = Some(rect);
                }
                let hover = motion::glide(
                    ui.ctx(),
                    resp.id.with("hover"),
                    if resp.hovered() && !active { 1.0 } else { 0.0 },
                    0.15,
                );
                if hover > 0.01 {
                    ui.painter()
                        .rect_filled(rect, rounding, p.bg_elevated.gamma_multiply(hover));
                }
                ui.painter().rect_stroke(
                    rect,
                    rounding,
                    Stroke::new(1.0, p.border_subtle),
                    StrokeKind::Inside,
                );
                // Radio dot.
                let dot = Pos2::new(rect.right() - 18.0, rect.top() + 20.0);
                ui.painter().circle_stroke(
                    dot,
                    7.0,
                    Stroke::new(
                        1.5,
                        if active {
                            p.focus_ring
                        } else {
                            p.border_control
                        },
                    ),
                );
                let fill = motion::glide_with(
                    ui.ctx(),
                    resp.id.with("dot"),
                    if active { 1.0 } else { 0.0 },
                    motion::GLIDE,
                    motion::ease_out_back,
                );
                if fill > 0.01 {
                    ui.painter().circle_filled(dot, 4.0 * fill, p.focus_ring);
                }
                let text_w = rect.width() - 48.0;
                let title = one_line(
                    ui,
                    txt(key),
                    FontId::new(TypeScale::SUBHEAD, semibold_family()),
                    p.text_primary,
                    text_w,
                );
                ui.painter()
                    .galley(rect.min + Vec2::new(14.0, 11.0), title, p.text_primary);
                let sub = one_line(
                    ui,
                    txt(desc),
                    TypeScale::caption(),
                    p.text_secondary,
                    text_w,
                );
                ui.painter()
                    .galley(rect.min + Vec2::new(14.0, 34.0), sub, p.text_secondary);
                if resp.has_focus() {
                    paint_focus_ring(ui, p, rect, rounding);
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    self.drive_form.mode = mode;
                }
            }
            if let Some(target) = active_rect {
                let r = motion::glide_rect_in(
                    ui.ctx(),
                    Id::new("drive_mode_pill"),
                    target,
                    origin,
                    motion::GLIDE,
                );
                let rounding = CornerRadius::same(Radius::LG);
                ui.painter()
                    .set(pill_fill, Shape::rect_filled(r, rounding, p.accent_subtle));
                ui.painter().rect_stroke(
                    r,
                    rounding,
                    Stroke::new(1.5, p.focus_ring),
                    StrokeKind::Inside,
                );
            }
        });
    }
}

pub(super) fn grip_key(g: TrackGrip) -> &'static str {
    match g {
        TrackGrip::Dusty => "grip-dusty",
        TrackGrip::Old => "grip-old",
        TrackGrip::Slow => "grip-slow",
        TrackGrip::Green => "grip-green",
        TrackGrip::Fast => "grip-fast",
        TrackGrip::Optimum => "grip-optimum",
    }
}

pub(super) fn grip_desc_key(g: TrackGrip) -> &'static str {
    match g {
        TrackGrip::Dusty => "grip-dusty-desc",
        TrackGrip::Old => "grip-old-desc",
        TrackGrip::Slow => "grip-slow-desc",
        TrackGrip::Green => "grip-green-desc",
        TrackGrip::Fast => "grip-fast-desc",
        TrackGrip::Optimum => "grip-optimum-desc",
    }
}

/// AC needs one pit box per car: opponents ≤ pit boxes − 1.
pub(super) fn max_opponents(track: Option<&Track>, layout_id: Option<&str>) -> u32 {
    let pits = track.and_then(|t| {
        t.layouts
            .iter()
            .find(|l| Some(l.id.as_str()) == layout_id)
            .and_then(|l| l.pitboxes_num)
            .or(t.pitboxes_num)
    });
    pits.map_or(DEFAULT_MAX_OPPONENTS, |n| n.saturating_sub(1))
        .min(63)
}

/// `label` above `[−] value [+]`, with an optional note after it.
pub(super) fn stepper(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    value: &mut u32,
    range: RangeInclusive<u32>,
    suffix: &str,
    note: Option<&str>,
) {
    ui.vertical(|ui| {
        field_label(ui, p, label);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = Spacing::XS;
            if step_button(ui, p, "−", *value > *range.start()).clicked() {
                *value -= 1;
            }
            ui.add_sized(
                Vec2::new(56.0, 30.0),
                egui::DragValue::new(value)
                    .range(range.clone())
                    .suffix(suffix)
                    .speed(0.15),
            );
            if step_button(ui, p, "+", *value < *range.end()).clicked() {
                *value += 1;
            }
            if let Some(n) = note {
                ui.label(
                    RichText::new(n)
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
            }
        });
    });
}

pub(super) fn step_button(ui: &mut Ui, p: &Palette, text: &str, enabled: bool) -> Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(
            RichText::new(text)
                .font(TypeScale::subhead())
                .color(p.text_primary),
        )
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0, p.border_control))
        .corner_radius(CornerRadius::same(Radius::MD))
        .min_size(Vec2::splat(30.0)),
    )
}

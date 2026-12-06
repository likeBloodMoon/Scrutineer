//! Session card: mode, race settings and track surface.

use crate::components::{ButtonVariant, button, status_badge, toggle_switch};

use super::*;

impl ScrutineerUi {
    pub(super) fn session_card(&mut self, ui: &mut Ui, p: &Palette, track: Option<&Track>) {
        egui::Frame::NONE
            .fill(p.bg_surface)
            .stroke(Stroke::new(1.0, p.border_subtle))
            .corner_radius(CornerRadius::same(Radius::LG))
            .inner_margin(Margin::same(Spacing::LG as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                // Header: "Session" + compact "Options · Optimum 100% ▾" progressive disclosure toggle
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(txt("drive-session"))
                            .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                            .color(p.text_primary),
                    );
                    if matches!(
                        self.drive_form.mode,
                        SessionMode::Drift | SessionMode::TimeAttack
                    ) {
                        let extra = match self.drive_form.mode {
                            SessionMode::Drift => "Drift",
                            SessionMode::TimeAttack => "Time Attack",
                            _ => "",
                        };
                        status_badge(ui, p, StatusKind::Info, extra);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let open_t = motion::spring(
                            ui.ctx(),
                            Id::new("drive_sess_chev"),
                            if self.drive_ui.show_session_options {
                                1.0
                            } else {
                                0.0
                            },
                            motion::SpringConfig::SNAPPY,
                        );
                        let (chev_r, chev_resp) =
                            ui.allocate_exact_size(Vec2::new(16.0, 22.0), Sense::click());
                        crate::icons::paint_chevron(
                            ui.painter(),
                            chev_r.center(),
                            7.0,
                            open_t,
                            p.text_secondary,
                        );
                        let toggle_lbl = if self.drive_ui.show_session_options {
                            "Hide options".to_string()
                        } else {
                            let grip_lbl = format!(
                                "{} {}%",
                                txt(grip_key(self.drive_form.grip)),
                                self.drive_form.grip.start_grip()
                            );
                            format!("Options · {grip_lbl}")
                        };
                        if chev_resp.clicked()
                            || button(ui, p, ButtonVariant::Subtle, &toggle_lbl, true, false)
                                .clicked()
                        {
                            self.drive_ui.show_session_options =
                                !self.drive_ui.show_session_options;
                        }
                    });
                });
                ui.add_space(Spacing::MD);

                self.mode_segments(ui, p);

                if self.drive_form.mode.has_opponents() {
                    let max = max_opponents(track, self.drive_form.layout_id.as_deref());
                    self.drive_form.opponents = self.drive_form.opponents.min(max);
                    ui.add_space(Spacing::LG);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(Spacing::XXL, Spacing::MD);
                        if self.drive_form.mode == SessionMode::Race {
                            stepper(
                                ui,
                                p,
                                txt("drive-laps"),
                                &mut self.drive_form.laps,
                                1..=99,
                                "",
                                None,
                            );
                        }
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

                // Advanced session options (spring-animated collapse, hidden by default)
                let show_opts = self.drive_ui.show_session_options;
                motion::animated_collapse(ui, Id::new("drive_session_opts"), show_opts, |ui| {
                    ui.add_space(Spacing::MD);
                    ui.separator();
                    ui.add_space(Spacing::SM);

                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("More modes:")
                                .font(TypeScale::caption())
                                .color(p.text_muted),
                        );
                        for (mode, label) in [
                            (SessionMode::Drift, "Drift"),
                            (SessionMode::TimeAttack, "Time Attack"),
                        ] {
                            if filter_chip(ui, p, label, self.drive_form.mode == mode).clicked() {
                                self.drive_form.mode = mode;
                            }
                        }
                    });

                    if self.drive_form.mode.has_opponents() {
                        ui.add_space(Spacing::SM);
                        ui.horizontal_wrapped(|ui| {
                            field_label(ui, p, "AI Grid");
                            ui.add_space(Spacing::SM);
                            for (kind, label) in [
                                (AiGridKind::SameCar, "Same car"),
                                (AiGridKind::SameClass, "Same class"),
                                (AiGridKind::Mixed, "Mixed field"),
                            ] {
                                if filter_chip(ui, p, label, self.drive_ui.ai_grid == kind)
                                    .clicked()
                                {
                                    self.drive_ui.ai_grid = kind;
                                }
                            }
                        });
                    }

                    if self.drive_form.mode == SessionMode::Hotlap {
                        ui.add_space(Spacing::SM);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = Spacing::MD;
                            ui.horizontal(|ui| {
                                toggle_switch(ui, p, &mut self.drive_form.ghost_car);
                                ui.label(
                                    RichText::new("Ghost car")
                                        .font(TypeScale::body())
                                        .color(p.text_primary),
                                );
                            });
                            if self.drive_form.ghost_car {
                                ui.horizontal(|ui| {
                                    toggle_switch(ui, p, &mut self.drive_form.ghost_record);
                                    ui.label(
                                        RichText::new("Record ghost")
                                            .font(TypeScale::body())
                                            .color(p.text_secondary),
                                    );
                                });
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "Advantage {:+.2} s",
                                            self.drive_form.ghost_advantage_s
                                        ))
                                        .font(TypeScale::caption())
                                        .color(p.text_secondary),
                                    );
                                    ui.add(
                                        egui::Slider::new(
                                            &mut self.drive_form.ghost_advantage_s,
                                            -5.0..=5.0,
                                        )
                                        .step_by(0.05)
                                        .show_value(false),
                                    );
                                });
                            }
                        });
                    }

                    ui.add_space(Spacing::SM);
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
            });
    }

    pub(super) fn realism_card(&mut self, ui: &mut Ui, p: &Palette, actions: &mut Vec<UiAction>) {
        let mut changed = false;
        egui::Frame::NONE
            .fill(p.bg_surface)
            .stroke(Stroke::new(1.0, p.border_subtle))
            .corner_radius(CornerRadius::same(Radius::LG))
            .inner_margin(Margin::same(Spacing::LG as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let a = &mut self.ac_settings.assists;
                let matched = a.matching_preset();

                // Simple 1-row default: Title + 4 Presets + concise summary + "Customize ▾"
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Realism & Assists")
                            .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                            .color(p.text_primary),
                    );
                    ui.add_space(Spacing::SM);
                    for preset in scrutineer_launch::AssistsPreset::ALL {
                        if filter_chip(ui, p, preset.label(), matched == Some(preset)).clicked() {
                            *a = preset.config();
                            changed = true;
                        }
                    }
                    if matched.is_none() {
                        status_badge(ui, p, StatusKind::Info, "Custom");
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let open_t = motion::spring(
                            ui.ctx(),
                            Id::new("drive_real_chev"),
                            if self.drive_ui.show_realism_custom {
                                1.0
                            } else {
                                0.0
                            },
                            motion::SpringConfig::SNAPPY,
                        );
                        let (chev_r, chev_resp) =
                            ui.allocate_exact_size(Vec2::new(16.0, 22.0), Sense::click());
                        crate::icons::paint_chevron(
                            ui.painter(),
                            chev_r.center(),
                            7.0,
                            open_t,
                            p.text_secondary,
                        );
                        let lbl = if self.drive_ui.show_realism_custom {
                            "Done"
                        } else {
                            "Customize"
                        };
                        if chev_resp.clicked()
                            || button(ui, p, ButtonVariant::Subtle, lbl, true, false).clicked()
                        {
                            self.drive_ui.show_realism_custom = !self.drive_ui.show_realism_custom;
                        }
                    });
                });

                if !self.drive_ui.show_realism_custom {
                    ui.add_space(4.0);
                    let tc = match a.traction_control {
                        0 => "TC Off",
                        1 => "TC Factory",
                        _ => "TC On",
                    };
                    let abs = match a.abs {
                        0 => "ABS Off",
                        1 => "ABS Factory",
                        _ => "ABS On",
                    };
                    let mut summary = vec![
                        tc.to_string(),
                        abs.to_string(),
                        format!("{}% damage", a.damage_pct),
                    ];
                    if self.drive_form.extended_physics {
                        summary.push("Extended physics".into());
                    }
                    if self.drive_form.ballast_kg > 0 {
                        summary.push(format!("+{} kg", self.drive_form.ballast_kg));
                    }
                    if self.drive_form.restrictor_pct > 0 {
                        summary.push(format!("{}% restrictor", self.drive_form.restrictor_pct));
                    }
                    ui.label(
                        RichText::new(summary.join("  ·  "))
                            .font(TypeScale::caption())
                            .color(p.text_muted),
                    );
                }

                // Expanded power-user dials (spring-animated height collapse)
                let show_custom = self.drive_ui.show_realism_custom;
                motion::animated_collapse(ui, Id::new("drive_realism_custom"), show_custom, |ui| {
                    ui.add_space(Spacing::MD);
                    ui.separator();
                    ui.add_space(Spacing::SM);

                    ui.horizontal_wrapped(|ui| {
                        field_label(ui, p, "Traction Control");
                        for (v, lbl) in [(0u8, "Off"), (1, "Factory"), (2, "On")] {
                            if filter_chip(ui, p, lbl, a.traction_control == v).clicked() {
                                a.traction_control = v;
                                changed = true;
                            }
                        }
                        ui.add_space(Spacing::LG);
                        field_label(ui, p, "ABS");
                        for (v, lbl) in [(0u8, "Off"), (1, "Factory"), (2, "On")] {
                            if filter_chip(ui, p, lbl, a.abs == v).clicked() {
                                a.abs = v;
                                changed = true;
                            }
                        }
                    });
                    ui.add_space(Spacing::SM);
                    ui.horizontal_wrapped(|ui| {
                        if filter_chip(ui, p, "Tyre blankets", a.tyre_blankets).clicked() {
                            a.tyre_blankets = !a.tyre_blankets;
                            changed = true;
                        }
                        if filter_chip(ui, p, "Auto clutch", a.auto_clutch).clicked() {
                            a.auto_clutch = !a.auto_clutch;
                            changed = true;
                        }
                        if filter_chip(ui, p, "Penalties", a.penalties).clicked() {
                            a.penalties = !a.penalties;
                            changed = true;
                        }
                        ui.add_space(Spacing::MD);
                        ui.horizontal(|ui| {
                            toggle_switch(ui, p, &mut self.drive_form.extended_physics);
                            ui.label(
                                RichText::new("Use extended physics")
                                    .font(TypeScale::body())
                                    .color(p.text_primary),
                            )
                            .on_hover_text(
                                "Enable Custom Shaders Patch extended car & rain physics",
                            );
                        });
                    });
                    ui.add_space(Spacing::MD);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = Spacing::LG;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Damage {}%", a.damage_pct))
                                    .font(TypeScale::caption())
                                    .color(p.text_secondary),
                            );
                            if ui
                                .add(
                                    egui::Slider::new(&mut a.damage_pct, 0..=100).show_value(false),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Fuel {:.1}×", a.fuel_rate))
                                    .font(TypeScale::caption())
                                    .color(p.text_secondary),
                            );
                            if ui
                                .add(
                                    egui::Slider::new(&mut a.fuel_rate, 0.0..=2.0)
                                        .step_by(0.1)
                                        .show_value(false),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Tyre wear {:.1}×", a.tyre_wear_rate))
                                    .font(TypeScale::caption())
                                    .color(p.text_secondary),
                            );
                            if ui
                                .add(
                                    egui::Slider::new(&mut a.tyre_wear_rate, 0.0..=2.0)
                                        .step_by(0.1)
                                        .show_value(false),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });
                    });
                    ui.add_space(Spacing::SM);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = Spacing::LG;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Ballast {} kg", self.drive_form.ballast_kg))
                                    .font(TypeScale::caption())
                                    .color(p.text_secondary),
                            );
                            ui.add(
                                egui::Slider::new(&mut self.drive_form.ballast_kg, 0..=200)
                                    .show_value(false),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Restrictor {}%",
                                    self.drive_form.restrictor_pct
                                ))
                                .font(TypeScale::caption())
                                .color(p.text_secondary),
                            );
                            ui.add(
                                egui::Slider::new(&mut self.drive_form.restrictor_pct, 0..=100)
                                    .show_value(false),
                            );
                        });
                    });
                });
            });
        if changed {
            actions.push(UiAction::SaveAssists(self.ac_settings.assists.clone()));
        }
    }

    pub(super) fn mode_segments(&mut self, ui: &mut Ui, p: &Palette) {
        let w = ui.available_width();
        let seg_w = ((w - 3.0 * Spacing::SM) / 4.0).floor();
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
                (
                    SessionMode::TrackDay,
                    "drive-mode-trackday",
                    "drive-mode-trackday-desc",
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

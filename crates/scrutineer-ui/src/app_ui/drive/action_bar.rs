//! Pinned action bar (summary, Drive, Repeat last) and the session status callout.

use super::*;

impl ScrutineerUi {
    pub(super) fn action_bar(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        car: Option<&Car>,
        track: Option<&Track>,
        actions: &mut Vec<UiAction>,
    ) {
        let rect = ui.max_rect();
        let rounding = CornerRadius::same(Radius::LG);
        ui.painter().rect_filled(rect, rounding, p.bg_surface);
        ui.painter().rect_stroke(
            rect,
            rounding,
            Stroke::new(1.0, p.border_subtle),
            StrokeKind::Inside,
        );
        let inner = rect.shrink2(Vec2::new(Spacing::MD, Spacing::MD));

        let running = *snap.drive_status == DriveStatus::Running;
        let ready = car.is_some() && track.is_some() && !running;

        // Drive button (right).
        let btn = Rect::from_min_max(Pos2::new(inner.right() - 184.0, inner.top()), inner.max);
        let resp = ui.interact(btn, Id::new("drive_start"), Sense::click());
        let ctx = ui.ctx().clone();
        let btn_radius = CornerRadius::same(Radius::MD);
        let hover = motion::glide(
            &ctx,
            Id::new("drive_btn_hover"),
            if ready && resp.hovered() { 1.0 } else { 0.0 },
            0.18,
        );
        // Pressed: sink slightly.
        let press = motion::glide(
            &ctx,
            Id::new("drive_btn_press"),
            if ready && resp.is_pointer_button_down_on() {
                1.0
            } else {
                0.0
            },
            0.08,
        );
        let btn = btn.shrink(2.0 * press);
        let fill = if !ready {
            p.bg_elevated
        } else {
            lerp_color(p.accent_fill, p.accent_fill_hover, hover)
        };
        if ready {
            // Accent glow that grows on hover.
            let glow = egui::epaint::Shadow {
                offset: [0, (3.0 + 3.0 * hover) as i8],
                blur: (10.0 + 16.0 * hover) as u8,
                spread: 0,
                color: p.accent_fill.gamma_multiply(0.22 + 0.33 * hover),
            };
            ui.painter().add(glow.as_shape(btn, btn_radius));
        }
        ui.painter().rect_filled(btn, btn_radius, fill);
        if ready && hover > 0.01 {
            // A soft band of light sweeping across while hovered.
            let period = 1.8;
            let phase = (motion::clock(&ctx) % period) / period;
            let band_w = btn.width() * 0.35;
            let x = btn.left() - band_w + phase * (btn.width() + 2.0 * band_w);
            let clip = ui.painter().with_clip_rect(btn.shrink(1.0));
            let mut mesh = egui::Mesh::default();
            let a = (46.0 * hover) as u8;
            let edge = Color32::TRANSPARENT;
            let mid = Color32::from_white_alpha(a);
            let skew = btn.height() * 0.35;
            for (dx, c) in [(0.0, edge), (band_w * 0.5, mid), (band_w, edge)] {
                mesh.colored_vertex(Pos2::new(x + dx + skew, btn.top()), c);
                mesh.colored_vertex(Pos2::new(x + dx - skew, btn.bottom()), c);
            }
            for i in [0u32, 2] {
                mesh.add_triangle(i, i + 1, i + 2);
                mesh.add_triangle(i + 1, i + 2, i + 3);
            }
            clip.add(Shape::mesh(mesh));
            ctx.request_repaint();
        }
        if running {
            // Live "in game" pulse, refreshed at a gentle rate while the game runs.
            let pulse = 0.5 + 0.5 * (motion::clock(&ctx) * 3.2).sin();
            let dot = Pos2::new(btn.left() + 24.0, btn.center().y);
            ui.painter().circle_filled(
                dot,
                5.0 + 5.0 * pulse,
                p.status_success.gamma_multiply(0.35 * (1.0 - pulse)),
            );
            ui.painter().circle_filled(dot, 5.0, p.status_success);
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        let label = if running {
            txt("drive-in-game")
        } else {
            txt("drive-start")
        };
        let text_color = if ready {
            p.text_on_accent
        } else {
            p.text_muted
        };
        ui.painter().text(
            btn.center() - Vec2::new(if ready { 20.0 } else { 0.0 }, 0.0),
            Align2::CENTER_CENTER,
            label,
            FontId::new(TypeScale::TITLE, semibold_family()),
            text_color,
        );
        if ready {
            let hint = Rect::from_center_size(
                Pos2::new(btn.right() - 36.0, btn.center().y),
                Vec2::new(46.0, 20.0),
            );
            ui.painter().rect_filled(
                hint,
                CornerRadius::same(Radius::SM),
                Color32::from_white_alpha(36),
            );
            ui.painter().text(
                hint.center(),
                Align2::CENTER_CENTER,
                txt("drive-enter-to-drive"),
                TypeScale::caption(),
                text_color,
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
        if resp.has_focus() {
            paint_focus_ring(ui, p, btn, CornerRadius::same(Radius::MD));
        }

        // Keyboard / gamepad start: Enter when nothing else wants it.
        let enter = self.drive_ui.picker.is_none()
            && !ui.ctx().wants_keyboard_input()
            && ui.ctx().memory(|m| m.focused().is_none())
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let pad =
            std::mem::take(&mut self.drive_ui.start_requested) && self.drive_ui.picker.is_none();
        if ready
            && (resp.clicked() || enter || pad)
            && let (Some(car), Some(track)) = (car, track)
        {
            actions.push(UiAction::StartDrive(Box::new(
                self.build_request(car, track, snap),
            )));
        }

        // "Repeat last" in a fixed slot so the action bar never jumps when editing the form.
        let mut text_right = btn.left() - Spacing::MD;
        let repeat_target = snap
            .last_drive
            .filter(|last| !running && !same_session(last, &self.drive_form));
        let repeat_enabled = repeat_target.is_some();
        let galley = one_line(
            ui,
            txt("drive-repeat-last"),
            FontId::new(TypeScale::BODY, semibold_family()),
            if repeat_enabled {
                p.text_primary
            } else {
                p.text_muted
            },
            200.0,
        );
        let w = galley.size().x + 28.0;
        let r = Rect::from_min_max(
            Pos2::new(text_right - w, inner.top() + 4.0),
            Pos2::new(text_right, inner.bottom() - 4.0),
        );
        let sense = if repeat_enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let resp = ui.interact(r, Id::new("drive_repeat"), sense);
        let rr = CornerRadius::same(Radius::MD);
        ui.painter().rect_filled(
            r,
            rr,
            if !repeat_enabled || resp.hovered() {
                p.bg_elevated
            } else {
                p.bg_surface
            },
        );
        ui.painter().rect_stroke(
            r,
            rr,
            Stroke::new(
                1.0,
                if repeat_enabled {
                    p.border_control
                } else {
                    p.border_subtle
                },
            ),
            StrokeKind::Inside,
        );
        ui.painter().galley(
            r.center() - galley.size() / 2.0,
            galley,
            if repeat_enabled {
                p.text_primary
            } else {
                p.text_muted
            },
        );
        if repeat_enabled && resp.has_focus() {
            paint_focus_ring(ui, p, r, rr);
        }
        let tip = if let Some(last) = repeat_target {
            format!(
                "{} · {}",
                name_of_car(snap, &last.car_id),
                name_of_layout(snap, &last.track_id, last.layout_id.as_deref())
            )
        } else if snap.last_drive.is_some() {
            "Current setup matches your last session".to_string()
        } else {
            "No previous session yet".to_string()
        };
        let resp = resp.on_hover_text(tip);
        if let Some(last) = repeat_target
            && resp.clicked()
        {
            let mut req = last.clone();
            req.driver_name = snap.driver_name.to_string();
            req.nationality = snap.nationality.to_string();
            self.drive_form = req.clone();
            actions.push(UiAction::StartDrive(Box::new(req)));
        }
        text_right = r.left() - Spacing::MD;

        // Summary (left): exactly what Drive will start.
        let left = inner.left() + Spacing::XS;
        let text_w = (text_right - left).max(0.0);
        let line1 = match (car, track) {
            (Some(c), Some(t)) => format!(
                "{} · {}",
                c.name,
                selected_layout(t, self.drive_form.layout_id.as_deref())
                    .map_or(t.name.as_str(), |l| l.name.as_str())
            ),
            (Some(c), None) => format!("{} · {}", c.name, txt("drive-choose-track")),
            (None, Some(t)) => format!("{} · {}", txt("drive-choose-car"), t.name),
            (None, None) => txt("drive-choose-car").to_string(),
        };
        let line2 = self.summary_line(snap);
        let g1 = one_line(
            ui,
            &line1,
            FontId::new(TypeScale::SUBHEAD, semibold_family()),
            p.text_primary,
            text_w,
        );
        let g2 = one_line(ui, &line2, TypeScale::caption(), p.text_secondary, text_w);
        let top = inner.center().y - (g1.size().y + 4.0 + g2.size().y) / 2.0;
        let h1 = g1.size().y;
        ui.painter()
            .galley(Pos2::new(left, top), g1, p.text_primary);
        ui.painter()
            .galley(Pos2::new(left, top + h1 + 4.0), g2, p.text_secondary);
    }

    pub(super) fn summary_line(&self, snap: &UiSnapshot<'_>) -> String {
        let f = &self.drive_form;
        let mut parts: Vec<String> = Vec::new();
        if let Some(&pb_ms) = snap.best_laps.get(&(
            f.car_id.clone(),
            f.track_id.clone(),
            f.layout_id.clone().unwrap_or_default(),
        )) {
            parts.push(format!("PB {}", scrutineer_launch::format_lap(pb_ms)));
        }
        parts.push(match f.mode {
            SessionMode::Practice => txt("drive-mode-practice").to_string(),
            SessionMode::Hotlap => txt("drive-mode-hotlap").to_string(),
            SessionMode::TrackDay => txt("drive-mode-trackday").to_string(),
            SessionMode::Race => txt("drive-mode-race").to_string(),
            SessionMode::Drift => "Drift".to_string(),
            SessionMode::TimeAttack => "Time Attack".to_string(),
        });
        if f.mode == SessionMode::Race {
            parts.push(format!("{} {}", f.laps, txt("drive-laps").to_lowercase()));
            parts.push(format!("{} AI", f.opponents));
        }
        parts.push(format_hm(f.time_of_day_min));
        parts.push(weather_name(f, snap.weathers));
        parts.push(format!(
            "{} °C / {} °C",
            f.ambient_c,
            road_estimate(f, snap.weathers)
        ));
        parts.push(format!(
            "{} {}%",
            txt(grip_key(f.grip)),
            f.grip.start_grip()
        ));
        parts.join("  ·  ")
    }

    pub(super) fn build_request(
        &self,
        car: &Car,
        track: &Track,
        snap: &UiSnapshot<'_>,
    ) -> DriveRequest {
        let mut req = self.drive_form.clone();
        req.car_id = car.id.clone();
        if !car.skins.iter().any(|s| s.id == req.skin_id) {
            req.skin_id = car.skins.first().map(|s| s.id.clone()).unwrap_or_default();
        }
        req.track_id = track.id.clone();
        req.layout_id = selected_layout(track, req.layout_id.as_deref()).map(|l| l.id.clone());
        req.opponent_skins = car
            .skins
            .iter()
            .filter(|s| s.id != req.skin_id)
            .map(|s| s.id.clone())
            .collect();
        req.opponent_cars = match self.drive_ui.ai_grid {
            AiGridKind::SameCar => Vec::new(),
            AiGridKind::SameClass => snap
                .cars
                .iter()
                .filter(|c| !car.class.is_empty() && c.class.eq_ignore_ascii_case(&car.class))
                .map(|c| {
                    (
                        c.id.clone(),
                        c.skins.first().map(|s| s.id.clone()).unwrap_or_default(),
                    )
                })
                .collect(),
            AiGridKind::Mixed => snap
                .cars
                .iter()
                .step_by((snap.cars.len() / 24).max(1))
                .map(|c| {
                    (
                        c.id.clone(),
                        c.skins.first().map(|s| s.id.clone()).unwrap_or_default(),
                    )
                })
                .collect(),
        };
        req.penalties = self.ac_settings.assists.penalties;
        req.road_c = Some(road_estimate(&req, snap.weathers));
        req.driver_name = snap.driver_name.to_string();
        req.nationality = snap.nationality.to_string();
        req
    }
}

/// Whether two requests start the same session (ignoring identity and derived fields).
pub(super) fn same_session(a: &DriveRequest, b: &DriveRequest) -> bool {
    a.car_id == b.car_id
        && a.skin_id == b.skin_id
        && a.track_id == b.track_id
        && a.layout_id == b.layout_id
        && a.mode == b.mode
        && a.time_of_day_min == b.time_of_day_min
        && a.weather == b.weather
        && a.weather_type == b.weather_type
        && a.ambient_c == b.ambient_c
        && a.grip == b.grip
        && (a.mode != SessionMode::Race
            || (a.laps == b.laps && a.opponents == b.opponents && a.ai_level == b.ai_level))
}

pub(super) fn show_drive_status(ui: &mut Ui, p: &Palette, status: &DriveStatus) {
    match status {
        DriveStatus::Idle => return,
        DriveStatus::Running => callout(
            ui,
            p,
            StatusKind::Info,
            txt("drive-running"),
            txt("drive-running-body"),
        ),
        DriveStatus::Finished(out) => {
            let laps = out.laps_completed.to_string();
            match (out.best_lap_ms, out.exit_code) {
                (Some(ms), _) => callout(
                    ui,
                    p,
                    StatusKind::Success,
                    txt("drive-finished"),
                    &txtf(
                        "drive-best-lap",
                        &[("lap", &format_lap(ms)), ("laps", &laps)],
                    ),
                ),
                (None, Some(code)) if code != 0 && out.laps_completed == 0 => callout(
                    ui,
                    p,
                    StatusKind::Warning,
                    txt("drive-finished"),
                    &txtf("drive-crashed", &[("code", &code.to_string())]),
                ),
                _ => callout(
                    ui,
                    p,
                    StatusKind::Success,
                    txt("drive-finished"),
                    &txtf("drive-no-valid-lap", &[("laps", &laps)]),
                ),
            }
        }
        DriveStatus::Failed { key, detail } => {
            let body = match detail {
                Some(d) => format!("{} ({d})", txt(key)),
                None => txt(key).to_string(),
            };
            callout(ui, p, StatusKind::Error, txt("drive-failed"), &body);
        }
    }
    ui.add_space(Spacing::MD);
}

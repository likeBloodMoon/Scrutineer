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
        let fill = if !ready {
            p.bg_elevated
        } else if resp.hovered() {
            p.accent_fill_hover
        } else {
            p.accent_fill
        };
        ui.painter()
            .rect_filled(btn, CornerRadius::same(Radius::MD), fill);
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

        // "Repeat last" when the last session differs from the form.
        let mut text_right = btn.left() - Spacing::MD;
        if let Some(last) = snap.last_drive
            && !running
            && !same_session(last, &self.drive_form)
        {
            let galley = one_line(
                ui,
                txt("drive-repeat-last"),
                FontId::new(TypeScale::BODY, semibold_family()),
                p.text_primary,
                200.0,
            );
            let w = galley.size().x + 28.0;
            let r = Rect::from_min_max(
                Pos2::new(text_right - w, inner.top() + 4.0),
                Pos2::new(text_right, inner.bottom() - 4.0),
            );
            let resp = ui.interact(r, Id::new("drive_repeat"), Sense::click());
            let rr = CornerRadius::same(Radius::MD);
            ui.painter().rect_filled(
                r,
                rr,
                if resp.hovered() {
                    p.bg_elevated
                } else {
                    p.bg_surface
                },
            );
            ui.painter().rect_stroke(
                r,
                rr,
                Stroke::new(1.0, p.border_control),
                StrokeKind::Inside,
            );
            ui.painter()
                .galley(r.center() - galley.size() / 2.0, galley, p.text_primary);
            if resp.has_focus() {
                paint_focus_ring(ui, p, r, rr);
            }
            let tip = format!(
                "{} · {}",
                name_of_car(snap, &last.car_id),
                name_of_layout(snap, &last.track_id, last.layout_id.as_deref())
            );
            if resp.on_hover_text(tip).clicked() {
                let mut req = last.clone();
                req.driver_name = snap.driver_name.to_string();
                req.nationality = snap.nationality.to_string();
                self.drive_form = req.clone();
                actions.push(UiAction::StartDrive(Box::new(req)));
            }
            text_right = r.left() - Spacing::MD;
        }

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
        parts.push(
            txt(match f.mode {
                SessionMode::Practice => "drive-mode-practice",
                SessionMode::Hotlap => "drive-mode-hotlap",
                SessionMode::Race => "drive-mode-race",
            })
            .to_string(),
        );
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

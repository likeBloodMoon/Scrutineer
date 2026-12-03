//! Quick Drive page: pick car/skin, track/layout, session and conditions, then start AC.

use egui::{CornerRadius, FontId, Id, RichText, Sense, TextureHandle, Ui, Vec2};
use scrutineer_content::{Car, Track};
use scrutineer_launch::{DriveRequest, SessionMode, TIME_MAX, TIME_MIN, format_lap, weather_label};

use super::{
    DriveStatus, LibraryTab, ScrutineerUi, Section, UiAction, UiSnapshot,
    paint_image_or_placeholder, paint_outline,
};
use crate::components::{ButtonVariant, StatusKind, button, callout, filter_chip};
use crate::fonts::semibold_family;
use crate::i18n::{tr, trf};
use crate::theme::{Motion, Palette, Radius, Spacing, TypeScale};
use std::path::Path;

/// Opponent cap when the layout does not declare its pit count.
const DEFAULT_MAX_OPPONENTS: u32 = 15;

impl ScrutineerUi {
    /// Fill the form once: from the last session if its content still exists,
    /// otherwise from the current Library selection.
    fn seed_drive_form(&mut self, snap: &UiSnapshot<'_>) {
        if self.drive_form_seeded || (snap.cars.is_empty() && snap.tracks.is_empty()) {
            return;
        }
        self.drive_form_seeded = true;
        if let Some(last) = snap.last_drive
            && snap.cars.iter().any(|c| c.id == last.car_id)
            && snap.tracks.iter().any(|t| t.id == last.track_id)
        {
            self.drive_form = last.clone();
        } else {
            if let Some(car) = self.selected_car.and_then(|i| snap.cars.get(i)) {
                self.drive_form.car_id = car.id.clone();
                self.drive_form.skin_id =
                    car.skins.first().map(|s| s.id.clone()).unwrap_or_default();
            }
            if let Some(track) = self.selected_track.and_then(|i| snap.tracks.get(i)) {
                self.drive_form.track_id = track.id.clone();
                self.drive_form.layout_id = track.layouts.first().map(|l| l.id.clone());
            }
        }
        if !snap.weathers.is_empty() && !snap.weathers.contains(&self.drive_form.weather) {
            self.drive_form.weather = if snap.weathers.iter().any(|w| w == "3_clear") {
                "3_clear".into()
            } else {
                snap.weathers[0].clone()
            };
        }
    }

    pub(super) fn show_drive<F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'_>,
        get_thumb: &mut F,
        actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        self.seed_drive_form(snap);
        let loc = self.locale;

        let car = snap.cars.iter().find(|c| c.id == self.drive_form.car_id);
        let track = snap
            .tracks
            .iter()
            .find(|t| t.id == self.drive_form.track_id);

        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.set_max_width(980.0);
                ui.label(
                    RichText::new(tr(loc, "drive-title"))
                        .font(FontId::new(TypeScale::TITLE, semibold_family()))
                        .color(p.text_primary),
                );
                ui.add_space(Spacing::MD);

                // Car and track side by side.
                ui.columns(2, |cols| {
                    self.car_column(&mut cols[0], p, motion, car, get_thumb);
                    self.track_column(&mut cols[1], p, motion, track, get_thumb);
                });

                ui.add_space(Spacing::LG);
                self.session_controls(ui, p, track);
                ui.add_space(Spacing::LG);
                self.condition_controls(ui, p, snap.weathers);
                ui.add_space(Spacing::XL);
                self.drive_buttons(ui, p, snap, car, track, actions);
                ui.add_space(Spacing::MD);
                show_drive_status(ui, p, loc, snap.drive_status);
            });
    }

    fn car_column<F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        car: Option<&Car>,
        get_thumb: &mut F,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let loc = self.locale;
        section_label(ui, p, tr(loc, "drive-car"));
        let w = ui.available_width();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(w, (w * 9.0 / 16.0).round()), Sense::hover());
        let preview = car.and_then(|c| {
            c.skins
                .iter()
                .find(|s| s.id == self.drive_form.skin_id)
                .and_then(|s| s.preview.as_deref())
                .or(c.preview.as_deref())
        });
        let tex = preview.and_then(&mut *get_thumb);
        paint_image_or_placeholder(
            ui,
            p,
            motion,
            Id::new(("drive_car", self.drive_form.skin_id.as_str())),
            rect,
            CornerRadius::same(Radius::LG),
            tex.as_ref(),
        );
        ui.add_space(Spacing::SM);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(car.map_or(tr(loc, "drive-pick-car"), |c| c.name.as_str()))
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            if button(
                ui,
                p,
                ButtonVariant::Subtle,
                tr(loc, "drive-change"),
                true,
                false,
            )
            .clicked()
            {
                self.section = Section::Library;
                self.library_tab = LibraryTab::Cars;
            }
        });
        if let Some(car) = car
            && !car.skins.is_empty()
        {
            let current = car
                .skins
                .iter()
                .find(|s| s.id == self.drive_form.skin_id)
                .map_or(car.skins[0].name.as_str(), |s| s.name.as_str());
            egui::ComboBox::from_id_salt("drive_skin")
                .selected_text(current)
                .width(ui.available_width().min(320.0))
                .show_ui(ui, |ui| {
                    for skin in &car.skins {
                        ui.selectable_value(
                            &mut self.drive_form.skin_id,
                            skin.id.clone(),
                            &skin.name,
                        );
                    }
                });
        }
    }

    fn track_column<F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        track: Option<&Track>,
        get_thumb: &mut F,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let loc = self.locale;
        section_label(ui, p, tr(loc, "drive-track"));
        let layout = track.and_then(|t| {
            t.layouts
                .iter()
                .find(|l| Some(&l.id) == self.drive_form.layout_id.as_ref())
                .or(t.layouts.first())
        });
        let w = ui.available_width();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(w, (w * 9.0 / 16.0).round()), Sense::hover());
        let preview = layout
            .and_then(|l| l.preview.as_deref())
            .or(track.and_then(|t| t.preview.as_deref()));
        let tex = preview.and_then(&mut *get_thumb);
        paint_image_or_placeholder(
            ui,
            p,
            motion,
            Id::new((
                "drive_track",
                self.drive_form.track_id.as_str(),
                layout.map(|l| l.id.as_str()),
            )),
            rect,
            CornerRadius::same(Radius::LG),
            tex.as_ref(),
        );
        // Track map in the corner of the preview.
        let outline = layout
            .and_then(|l| l.outline.as_deref())
            .or(track.and_then(|t| t.outline.as_deref()))
            .and_then(&mut *get_thumb);
        if let Some(o) = outline {
            let size = (rect.height() * 0.42).round();
            let map_rect = egui::Rect::from_min_size(
                rect.right_bottom() - Vec2::new(size + 8.0, size + 8.0),
                Vec2::splat(size),
            );
            paint_outline(
                ui,
                p,
                map_rect,
                CornerRadius::same(Radius::MD),
                &o,
                p.text_primary,
                6.0,
            );
        }

        ui.add_space(Spacing::SM);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(match (track, layout) {
                    (Some(_), Some(l)) => l.name.as_str(),
                    (Some(t), None) => t.name.as_str(),
                    _ => tr(loc, "drive-pick-track"),
                })
                .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                .color(p.text_primary),
            );
            if button(
                ui,
                p,
                ButtonVariant::Subtle,
                tr(loc, "drive-change"),
                true,
                false,
            )
            .clicked()
            {
                self.section = Section::Library;
                self.library_tab = LibraryTab::Tracks;
            }
        });
        if let Some(track) = track
            && track.layouts.len() > 1
        {
            egui::ComboBox::from_id_salt("drive_layout")
                .selected_text(layout.map_or("", |l| l.name.as_str()))
                .width(ui.available_width().min(320.0))
                .show_ui(ui, |ui| {
                    for l in &track.layouts {
                        ui.selectable_value(
                            &mut self.drive_form.layout_id,
                            Some(l.id.clone()),
                            &l.name,
                        );
                    }
                });
        }
    }

    fn session_controls(&mut self, ui: &mut Ui, p: &Palette, track: Option<&Track>) {
        let loc = self.locale;
        section_label(ui, p, tr(loc, "drive-session"));
        ui.horizontal(|ui| {
            for (mode, key) in [
                (SessionMode::Practice, "drive-mode-practice"),
                (SessionMode::Hotlap, "drive-mode-hotlap"),
                (SessionMode::Race, "drive-mode-race"),
            ] {
                if filter_chip(ui, p, tr(loc, key), self.drive_form.mode == mode).clicked() {
                    self.drive_form.mode = mode;
                }
            }
        });
        if self.drive_form.mode == SessionMode::Race {
            let max_opponents = max_opponents(track, self.drive_form.layout_id.as_deref());
            self.drive_form.opponents = self.drive_form.opponents.min(max_opponents);
            ui.add_space(Spacing::SM);
            egui::Grid::new("drive_race_grid")
                .num_columns(2)
                .spacing(Vec2::new(Spacing::LG, Spacing::SM))
                .show(ui, |ui| {
                    grid_label(ui, p, tr(loc, "drive-laps"));
                    ui.add(egui::Slider::new(&mut self.drive_form.laps, 1..=50));
                    ui.end_row();
                    grid_label(ui, p, tr(loc, "drive-opponents"));
                    ui.add(egui::Slider::new(
                        &mut self.drive_form.opponents,
                        0..=max_opponents,
                    ));
                    ui.end_row();
                    grid_label(ui, p, tr(loc, "drive-ai-level"));
                    ui.add(egui::Slider::new(&mut self.drive_form.ai_level, 70..=100).suffix("%"));
                    ui.end_row();
                });
        }
    }

    fn condition_controls(&mut self, ui: &mut Ui, p: &Palette, weathers: &[String]) {
        let loc = self.locale;
        section_label(ui, p, tr(loc, "drive-conditions"));
        egui::Grid::new("drive_conditions_grid")
            .num_columns(2)
            .spacing(Vec2::new(Spacing::LG, Spacing::SM))
            .show(ui, |ui| {
                grid_label(ui, p, tr(loc, "drive-time"));
                ui.add(
                    egui::Slider::new(&mut self.drive_form.time_of_day_min, TIME_MIN..=TIME_MAX)
                        .step_by(15.0)
                        .custom_formatter(|v, _| {
                            format!("{:02}:{:02}", v as u32 / 60, v as u32 % 60)
                        })
                        .custom_parser(|s| {
                            let (h, m) = s.split_once(':')?;
                            Some(f64::from(
                                h.trim().parse::<u32>().ok()? * 60
                                    + m.trim().parse::<u32>().ok()?,
                            ))
                        }),
                );
                ui.end_row();

                grid_label(ui, p, tr(loc, "drive-weather"));
                egui::ComboBox::from_id_salt("drive_weather")
                    .selected_text(weather_label(&self.drive_form.weather))
                    .width(240.0)
                    .height(360.0)
                    .show_ui(ui, |ui| {
                        for w in weathers {
                            ui.selectable_value(
                                &mut self.drive_form.weather,
                                w.clone(),
                                weather_label(w),
                            );
                        }
                    });
                ui.end_row();

                grid_label(ui, p, tr(loc, "drive-temp"));
                ui.add(egui::Slider::new(&mut self.drive_form.ambient_c, 0..=40).suffix(" °C"));
                ui.end_row();
            });
    }

    fn drive_buttons(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        car: Option<&Car>,
        track: Option<&Track>,
        actions: &mut Vec<UiAction>,
    ) {
        let loc = self.locale;
        let running = *snap.drive_status == DriveStatus::Running;
        let ready = car.is_some() && track.is_some() && !running;
        ui.horizontal(|ui| {
            if button(
                ui,
                p,
                ButtonVariant::Primary,
                tr(loc, "drive-start"),
                ready,
                ready,
            )
            .clicked()
                && let (Some(car), Some(track)) = (car, track)
            {
                actions.push(UiAction::StartDrive(self.build_request(car, track, snap)));
            }
            if let Some(last) = snap.last_drive {
                let car_name = snap
                    .cars
                    .iter()
                    .find(|c| c.id == last.car_id)
                    .map_or(last.car_id.as_str(), |c| c.name.as_str());
                let track_name = snap.tracks.iter().find(|t| t.id == last.track_id).map_or(
                    last.track_id.as_str(),
                    |t| {
                        t.layouts
                            .iter()
                            .find(|l| Some(&l.id) == last.layout_id.as_ref())
                            .map_or(t.name.as_str(), |l| l.name.as_str())
                    },
                );
                let label = format!("{} · {car_name} @ {track_name}", tr(loc, "drive-again"));
                if button(ui, p, ButtonVariant::Secondary, &label, !running, false).clicked() {
                    let mut req = last.clone();
                    req.driver_name = snap.driver_name.to_string();
                    req.nationality = snap.nationality.to_string();
                    actions.push(UiAction::StartDrive(req));
                }
            }
        });
    }

    fn build_request(&self, car: &Car, track: &Track, snap: &UiSnapshot<'_>) -> DriveRequest {
        let mut req = self.drive_form.clone();
        req.car_id = car.id.clone();
        if !car.skins.iter().any(|s| s.id == req.skin_id) {
            req.skin_id = car.skins.first().map(|s| s.id.clone()).unwrap_or_default();
        }
        req.track_id = track.id.clone();
        req.layout_id = if track.layouts.is_empty() {
            None
        } else if track
            .layouts
            .iter()
            .any(|l| Some(&l.id) == req.layout_id.as_ref())
        {
            req.layout_id
        } else {
            Some(track.layouts[0].id.clone())
        };
        req.opponent_skins = car
            .skins
            .iter()
            .filter(|s| s.id != req.skin_id)
            .map(|s| s.id.clone())
            .collect();
        req.driver_name = snap.driver_name.to_string();
        req.nationality = snap.nationality.to_string();
        req
    }
}

/// AC needs one pit box per car: opponents ≤ pit boxes − 1.
fn max_opponents(track: Option<&Track>, layout_id: Option<&str>) -> u32 {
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

fn show_drive_status(ui: &mut Ui, p: &Palette, loc: crate::i18n::Locale, status: &DriveStatus) {
    match status {
        DriveStatus::Idle => {}
        DriveStatus::Running => callout(
            ui,
            p,
            StatusKind::Info,
            tr(loc, "drive-running"),
            tr(loc, "drive-running-body"),
        ),
        DriveStatus::Finished(out) => {
            let laps = out.laps_completed.to_string();
            match (out.best_lap_ms, out.exit_code) {
                (Some(ms), _) => callout(
                    ui,
                    p,
                    StatusKind::Success,
                    tr(loc, "drive-finished"),
                    &trf(
                        loc,
                        "drive-best-lap",
                        &[("lap", &format_lap(ms)), ("laps", &laps)],
                    ),
                ),
                (None, Some(code)) if code != 0 && out.laps_completed == 0 => callout(
                    ui,
                    p,
                    StatusKind::Warning,
                    tr(loc, "drive-finished"),
                    &trf(loc, "drive-crashed", &[("code", &code.to_string())]),
                ),
                _ => callout(
                    ui,
                    p,
                    StatusKind::Success,
                    tr(loc, "drive-finished"),
                    &trf(loc, "drive-no-valid-lap", &[("laps", &laps)]),
                ),
            }
        }
        DriveStatus::Failed { key, detail } => {
            let body = match detail {
                Some(d) => format!("{} ({d})", tr(loc, key)),
                None => tr(loc, key).to_string(),
            };
            callout(ui, p, StatusKind::Error, tr(loc, "drive-failed"), &body);
        }
    }
}

fn section_label(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(
        RichText::new(text)
            .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
            .color(p.text_primary),
    );
    ui.add_space(Spacing::XS);
}

fn grid_label(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(
        RichText::new(text)
            .font(TypeScale::body())
            .color(p.text_secondary),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use scrutineer_content::TrackLayout;
    use std::path::PathBuf;

    fn track(pits: Option<u32>, layouts: Vec<(&str, Option<u32>)>) -> Track {
        Track {
            id: "t".into(),
            dir: PathBuf::new(),
            name: "T".into(),
            country: String::new(),
            city: String::new(),
            length: String::new(),
            length_m: None,
            pitboxes: String::new(),
            pitboxes_num: pits,
            tags: Vec::new(),
            description: String::new(),
            layouts: layouts
                .into_iter()
                .map(|(id, pits)| TrackLayout {
                    id: id.into(),
                    name: id.into(),
                    length: String::new(),
                    length_m: None,
                    pitboxes: String::new(),
                    pitboxes_num: pits,
                    preview: None,
                    outline: None,
                })
                .collect(),
            preview: None,
            outline: None,
            search_text: String::new(),
        }
    }

    #[test]
    fn opponents_limited_by_layout_pit_boxes() {
        let t = track(Some(30), vec![("gp", Some(24)), ("club", None)]);
        assert_eq!(max_opponents(Some(&t), Some("gp")), 23);
        assert_eq!(max_opponents(Some(&t), Some("club")), 29);
        assert_eq!(max_opponents(None, None), DEFAULT_MAX_OPPONENTS);
    }
}

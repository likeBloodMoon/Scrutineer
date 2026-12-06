//! Quick Drive page.
//!
//! Built around the three things people do here, in order of frequency:
//! 1. drive the same thing again (the form opens on the last session; Enter starts it),
//! 2. swap the car or the track (click the big picture, search, pick),
//! 3. tune the session and conditions (everything visible on the page, no hidden menus).
//!
//! The action bar stays pinned to the bottom with a one-line summary of what will start.

use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Galley, Id, Key, Margin, Mesh, Modifiers,
    Painter, Pos2, Rect, Response, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind,
    TextFormat, TextureHandle, Ui, UiBuilder, Vec2,
};
use scrutineer_content::{Car, Track, TrackLayout};
use scrutineer_launch::{
    DriveRequest, GameFeatures, PURE_CONTROLLER, SessionMode, TIME_MAX, TIME_MIN, TrackGrip,
    WEATHER_KINDS, WeatherGroup, WeatherKind, WeatherPreset, format_lap, preset_for_type,
    road_temperature, weather_kind,
};

use super::{
    DriveStatus, ScrutineerUi, UiAction, UiSnapshot, format_track_length,
    paint_image_or_placeholder,
};
use crate::components::{StatusKind, callout, filter_chip, paint_focus_ring};
use crate::copy::{txt, txtf};
use crate::fonts::semibold_family;
use crate::motion;
use crate::theme::{Motion, Palette, Radius, Spacing, TypeScale};

mod action_bar;
mod conditions;
mod glyphs;
mod heroes;
mod picker;
mod session;

use action_bar::*;
use conditions::*;
use glyphs::*;
use heroes::*;
use picker::*;
use session::*;

/// Opponent cap when the layout does not declare its pit count.
const DEFAULT_MAX_OPPONENTS: u32 = 15;
/// CSP's own weather controller, used when Pure is not installed or not wanted.
const CSP_BASE_CONTROLLER: &str = "base";
/// CSP "Clear".
const DEFAULT_WEATHER_TYPE: i32 = 15;
const ACTION_BAR_H: f32 = 72.0;
const MAX_CONTENT_W: f32 = 1120.0;
const MINUTES_PER_DAY: u32 = 24 * 60;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum AiGridKind {
    #[default]
    SameCar,
    SameClass,
    Mixed,
}

/// Page-local UI state (picker dialog, expanded sections).
#[derive(Default)]
pub(super) struct DriveUiState {
    pub(super) picker: Option<Picker>,
    /// Set by the gamepad "A" button; consumed by the page.
    pub(super) start_requested: bool,
    show_all_weather: bool,
    pub(super) ai_grid: AiGridKind,
    pub(super) show_session_options: bool,
    pub(super) show_realism_custom: bool,
}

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
            return;
        }
        if let Some(car) = self.selected_car.and_then(|i| snap.cars.get(i)) {
            self.drive_form.car_id = car.id.clone();
            self.drive_form.skin_id = car.skins.first().map(|s| s.id.clone()).unwrap_or_default();
        }
        if let Some(track) = self.selected_track.and_then(|i| snap.tracks.get(i)) {
            self.drive_form.track_id = track.id.clone();
            self.drive_form.layout_id = track.layouts.first().map(|l| l.id.clone());
        }
    }

    /// Keep the conditions valid for what the installed game supports
    /// (e.g. a session saved with Pure, replayed after Pure was removed).
    fn normalize_conditions(&mut self, snap: &UiSnapshot<'_>) {
        let f = snap.features;
        let form = &mut self.drive_form;
        if f.conditions_24h {
            form.time_of_day_min %= MINUTES_PER_DAY;
        } else {
            form.time_of_day_min = form.time_of_day_min.clamp(TIME_MIN, TIME_MAX);
        }
        if f.weather_fx {
            let t = form
                .weather_type
                .filter(|&t| weather_kind(t).is_some())
                .unwrap_or(DEFAULT_WEATHER_TYPE);
            form.weather_type = Some(t);
            let controller = match form.weather_controller.as_deref() {
                Some(PURE_CONTROLLER) | None if f.pure => PURE_CONTROLLER,
                Some(c) if !c.is_empty() && c != PURE_CONTROLLER => c,
                _ => CSP_BASE_CONTROLLER,
            };
            if form.weather_controller.as_deref() != Some(controller) {
                form.weather_controller = Some(controller.to_string());
            }
            if let Some(preset) = preset_for_type(snap.weathers, t)
                && form.weather != preset.id
            {
                form.weather = preset.id.clone();
            }
        } else {
            form.weather_type = None;
            form.weather_controller = None;
        }
        if !snap.weathers.is_empty() && !snap.weathers.iter().any(|w| w.id == form.weather) {
            form.weather = snap
                .weathers
                .iter()
                .find(|w| w.id == "3_clear")
                .unwrap_or(&snap.weathers[0])
                .id
                .clone();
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
        self.normalize_conditions(snap);

        let car = snap.cars.iter().find(|c| c.id == self.drive_form.car_id);
        let track = snap
            .tracks
            .iter()
            .find(|t| t.id == self.drive_form.track_id);

        let full = ui.available_rect_before_wrap();
        // Centre a fixed-width column on wide windows.
        let content_w = full.width().min(MAX_CONTENT_W);
        let pad = ((full.width() - content_w) / 2.0).floor();
        let bar_rect = Rect::from_min_max(
            Pos2::new(full.left() + pad, full.bottom() - ACTION_BAR_H),
            Pos2::new(full.left() + pad + content_w, full.bottom()),
        );
        let body_rect = Rect::from_min_max(
            full.min,
            Pos2::new(full.right(), bar_rect.top() - Spacing::MD),
        );

        // Subtle live ambient livery aurora behind the Drive hero stage (crossfades via spring physics)
        let livery_path = car.and_then(|c| {
            c.skins
                .iter()
                .find(|s| s.id == self.drive_form.skin_id)
                .and_then(|s| s.preview.as_deref())
                .or(c.preview.as_deref())
        });
        let aurora_color = livery_path
            .and_then(|lp| snap.thumb_accents.get(lp).copied())
            .unwrap_or(p.accent_fill);
        let aurora_rect = Rect::from_min_max(
            full.min,
            Pos2::new(full.right(), (full.top() + 420.0).min(bar_rect.top())),
        );
        let peak_alpha = if self.theme_mode == crate::theme::ThemeMode::Dark {
            0.16
        } else {
            0.09
        };
        motion::paint_ambient_aurora(
            ui,
            aurora_rect,
            Id::new("drive_ambient_aurora"),
            aurora_color,
            peak_alpha,
        );

        ui.scope_builder(UiBuilder::new().max_rect(body_rect), |ui| {
            ScrollArea::vertical()
                .id_salt("drive_scroll")
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.add_space(pad);
                        ui.vertical(|ui| {
                            ui.set_width(content_w);
                            show_drive_status(ui, p, snap.drive_status);
                            self.hero_row(ui, p, motion, snap, car, track, get_thumb);
                            ui.add_space(Spacing::LG);
                            self.session_card(ui, p, track);
                            ui.add_space(Spacing::LG);
                            self.realism_card(ui, p, actions);
                            ui.add_space(Spacing::LG);
                            self.conditions_card(ui, p, snap);
                            ui.add_space(Spacing::LG);
                        });
                    });
                });
        });
        ui.scope_builder(UiBuilder::new().max_rect(bar_rect), |ui| {
            self.action_bar(ui, p, snap, car, track, actions);
        });
        ui.allocate_rect(full, Sense::hover());

        self.show_picker(ui.ctx(), p, motion, snap, get_thumb);
    }

    // ---------------------------------------------------------------- car & track

    // ---------------------------------------------------------------- session

    // ---------------------------------------------------------------- conditions

    // ---------------------------------------------------------------- action bar

    // ---------------------------------------------------------------- picker
}

// -------------------------------------------------------------------- helpers

fn selected_layout<'t>(track: &'t Track, layout_id: Option<&str>) -> Option<&'t TrackLayout> {
    track
        .layouts
        .iter()
        .find(|l| Some(l.id.as_str()) == layout_id)
        .or(track.layouts.first())
}

fn name_of_car<'a>(snap: &'a UiSnapshot<'_>, id: &'a str) -> &'a str {
    snap.cars
        .iter()
        .find(|c| c.id == id)
        .map_or(id, |c| c.name.as_str())
}

fn name_of_layout<'a>(
    snap: &'a UiSnapshot<'_>,
    track_id: &'a str,
    layout: Option<&str>,
) -> &'a str {
    snap.tracks
        .iter()
        .find(|t| t.id == track_id)
        .map_or(track_id, |t| {
            selected_layout(t, layout).map_or(t.name.as_str(), |l| l.name.as_str())
        })
}

fn one_line(ui: &Ui, text: &str, font: FontId, color: Color32, max_w: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping::truncate_at_width(max_w.max(1.0));
    ui.fonts(|f| f.layout_job(job))
}

/// Surface card lit from the top by `glow`: a tinted fill plus a gradient that fades out
/// down the card, following its rounded corners.
fn card_with_glow<R>(
    ui: &mut Ui,
    p: &Palette,
    title: &str,
    glow: Color32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let dark = p.bg_surface.r() < 128;
    let mut glow_idx = None;
    let out = egui::Frame::NONE
        .fill(lerp_color(
            p.bg_surface,
            glow,
            if dark { 0.07 } else { 0.05 },
        ))
        .stroke(Stroke::new(1.0, lerp_color(p.border_subtle, glow, 0.35)))
        .corner_radius(CornerRadius::same(Radius::LG))
        .inner_margin(Margin::same(Spacing::LG as i8))
        .show(ui, |ui| {
            glow_idx = Some(ui.painter().add(Shape::Noop));
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .font(FontId::new(TypeScale::TITLE, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::MD);
            add(ui)
        });
    if let Some(idx) = glow_idx {
        let rect = out.response.rect.shrink(1.0);
        let r = f32::from(Radius::LG) - 1.0;
        let height = (rect.height() * 0.6).min(320.0);
        let top = glow.gamma_multiply(if dark { 0.30 } else { 0.22 });
        let mut rows: Vec<(f32, f32)> = (0..=8)
            .map(|i| {
                let dy = r * i as f32 / 8.0;
                let inset = r - (r * r - (r - dy) * (r - dy)).max(0.0).sqrt();
                (dy, inset)
            })
            .collect();
        rows.push((height * 0.45, 0.0));
        rows.push((height, 0.0));
        let mut mesh = egui::Mesh::default();
        for (i, &(dy, inset)) in rows.iter().enumerate() {
            let f = (dy / height).clamp(0.0, 1.0);
            let c = top.gamma_multiply((1.0 - f).powi(2));
            mesh.colored_vertex(Pos2::new(rect.left() + inset, rect.top() + dy), c);
            mesh.colored_vertex(Pos2::new(rect.right() - inset, rect.top() + dy), c);
            if i > 0 {
                let b = (i * 2) as u32;
                mesh.add_triangle(b - 2, b - 1, b);
                mesh.add_triangle(b - 1, b, b + 1);
            }
        }
        ui.painter().set(idx, Shape::mesh(mesh));
    }
    out.inner
}

fn field_label(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(
        RichText::new(text)
            .font(FontId::new(TypeScale::BODY, semibold_family()))
            .color(p.text_secondary),
    );
}

fn strip_header(ui: &mut Ui, p: &Palette, label: &str, current: &str, count: usize) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(FontId::new(TypeScale::BODY, semibold_family()))
                .color(p.text_secondary),
        );
        ui.label(
            RichText::new(format!("{count}"))
                .font(TypeScale::caption())
                .color(p.text_muted),
        );
        ui.label(
            RichText::new(current)
                .font(TypeScale::body())
                .color(p.text_primary),
        );
    });
    ui.add_space(Spacing::XS);
}

/// Selected / hover / focus outline for a thumbnail tile.
fn paint_selection(
    ui: &Ui,
    p: &Palette,
    resp: &Response,
    rect: Rect,
    rounding: CornerRadius,
    selected: bool,
) {
    if selected {
        ui.painter().rect_stroke(
            rect,
            rounding,
            Stroke::new(2.5, p.focus_ring),
            StrokeKind::Outside,
        );
    } else if resp.hovered() {
        ui.painter().rect_stroke(
            rect,
            rounding,
            Stroke::new(1.5, p.border_strong),
            StrokeKind::Outside,
        );
    }
    if resp.has_focus() {
        paint_focus_ring(ui, p, rect, rounding);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
}

/// Paint `tex` aspect-fit inside `rect`.
fn paint_fitted(painter: &Painter, rect: Rect, tex: &TextureHandle, tint: Color32) {
    let size = tex.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let scale = (rect.width() / size.x).min(rect.height() / size.y);
    painter.image(
        tex.id(),
        Rect::from_center_size(rect.center(), size * scale),
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        tint,
    );
}

fn lift(ui: &Ui, id: Id, resp: &Response, rect: Rect, height: f32, rounding: CornerRadius) -> Rect {
    motion::lift(ui, id, resp.hovered(), rect, height, rounding)
}

/// Paint `tex` filling `rect`, crossfading from the previous picture when it changes
/// and zooming in slowly (Ken Burns) while `zoom` is true.
fn paint_living_image(
    ui: &Ui,
    p: &Palette,
    id: Id,
    rect: Rect,
    rounding: CornerRadius,
    tex: Option<&TextureHandle>,
    zoom: bool,
) {
    let ctx = ui.ctx();
    ui.painter().rect_filled(rect, rounding, p.bg_elevated);
    let z = motion::glide_with(
        ctx,
        id.with("zoom"),
        if zoom { 1.0 } else { 0.0 },
        if zoom { 2.4 } else { 0.6 },
        motion::ease_in_out_cubic,
    );
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)).shrink(0.03 * z);
    let (previous, current, t) =
        motion::crossfade(ctx, id.with("xf"), tex.cloned(), motion::CROSSFADE);
    let draw = |tex: &TextureHandle, alpha: f32| {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        egui::Image::new(tex)
            .uv(uv)
            .fit_to_exact_size(rect.size())
            .corner_radius(rounding)
            .tint(Color32::from_rgba_unmultiplied(255, 255, 255, a))
            .paint_at(ui, rect);
    };
    if let Some(Some(prev)) = &previous {
        draw(prev, 1.0);
    }
    if let Some(cur) = &current {
        draw(cur, if previous.is_some() { t } else { 1.0 });
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

// -------------------------------------------------------------------- weather tiles

#[cfg(test)]
mod tests {
    use super::*;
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

    struct Item {
        id: String,
        name: String,
        text: String,
    }

    fn items() -> Vec<Item> {
        ["Ferrari 488 GT3", "Abarth 500", "BMW M3 E30"]
            .iter()
            .enumerate()
            .map(|(i, n)| Item {
                id: format!("id{i}"),
                name: n.to_string(),
                text: format!("{n} id{i}"),
            })
            .collect()
    }

    #[test]
    fn picker_scopes_and_search() {
        let it = items();
        fn f(x: &Item) -> (&String, &String, &String) {
            (&x.id, &x.name, &x.text)
        }
        let recent = vec!["id2".to_string(), "gone".to_string(), "id0".to_string()];
        let favs: HashSet<String> = ["id0".to_string()].into();
        assert_eq!(
            pick_results(&it, f, &recent, &favs, PickScope::Recent, ""),
            vec![2, 0]
        );
        assert_eq!(
            pick_results(&it, f, &recent, &favs, PickScope::Favourites, ""),
            vec![0]
        );
        // All is alphabetical.
        assert_eq!(
            pick_results(&it, f, &recent, &favs, PickScope::All, ""),
            vec![1, 2, 0]
        );
        // A query searches everything, case-insensitively, all terms.
        assert_eq!(
            pick_results(&it, f, &recent, &favs, PickScope::Favourites, "bmw e30"),
            vec![2]
        );
        assert!(pick_results(&it, f, &recent, &favs, PickScope::All, "porsche").is_empty());
    }

    #[test]
    fn time_helpers() {
        assert_eq!(format_hm(13 * 60 + 5), "13:05");
        assert_eq!(snap_minutes(607.0, 0, 1440), 600);
        assert_eq!(snap_minutes(1439.0, 0, 1440), 1425);
        assert_eq!(snap_minutes(100.0, TIME_MIN, TIME_MAX), TIME_MIN);
        assert_eq!(period_key(13 * 60), "time-noon");
        assert_eq!(period_key(23 * 60), "time-night");
        assert_eq!(period_key(2 * 60), "time-night");
    }

    #[test]
    fn every_weather_kind_has_a_glyph_and_label() {
        for k in WEATHER_KINDS {
            let _ = glyph_for_kind(k);
            assert_ne!(txt(k.key), k.key);
        }
    }
}

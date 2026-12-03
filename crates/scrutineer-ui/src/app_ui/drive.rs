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
use crate::fonts::semibold_family;
use crate::i18n::{Locale, tr, trf};
use crate::theme::{Motion, Palette, Radius, Spacing, TypeScale};

/// Opponent cap when the layout does not declare its pit count.
const DEFAULT_MAX_OPPONENTS: u32 = 15;
/// CSP's own weather controller, used when Pure is not installed or not wanted.
const CSP_BASE_CONTROLLER: &str = "base";
/// CSP "Clear".
const DEFAULT_WEATHER_TYPE: i32 = 15;
const ACTION_BAR_H: f32 = 72.0;
const MAX_CONTENT_W: f32 = 1120.0;
const MINUTES_PER_DAY: u32 = 24 * 60;

/// Page-local UI state (picker dialog, expanded sections).
#[derive(Default)]
pub(super) struct DriveUiState {
    pub(super) picker: Option<Picker>,
    /// Set by the gamepad "A" button; consumed by the page.
    pub(super) start_requested: bool,
    show_all_weather: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PickKind {
    Car,
    Track,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PickScope {
    Recent,
    Favourites,
    All,
}

/// Searchable car / track chooser shown as a modal over the page.
pub(super) struct Picker {
    kind: PickKind,
    scope: PickScope,
    query: String,
    results: Vec<usize>,
    cache_key: Option<(String, PickScope, u64, u64)>,
    focus_search: bool,
}

impl Picker {
    fn new(kind: PickKind, has_recent: bool) -> Self {
        Self {
            kind,
            scope: if has_recent {
                PickScope::Recent
            } else {
                PickScope::All
            },
            query: String::new(),
            results: Vec::new(),
            cache_key: None,
            focus_search: true,
        }
    }

    fn refresh(&mut self, snap: &UiSnapshot<'_>) {
        let key = (
            self.query.clone(),
            self.scope,
            snap.data_generation,
            snap.state_generation,
        );
        if self.cache_key.as_ref() == Some(&key) {
            return;
        }
        self.results = match self.kind {
            PickKind::Car => pick_results(
                snap.cars,
                |c| (&c.id, &c.name, &c.search_text),
                snap.recent_cars,
                snap.favorite_cars,
                self.scope,
                &self.query,
            ),
            PickKind::Track => pick_results(
                snap.tracks,
                |t| (&t.id, &t.name, &t.search_text),
                snap.recent_tracks,
                snap.favorite_tracks,
                self.scope,
                &self.query,
            ),
        };
        self.cache_key = Some(key);
    }
}

/// Indices into `items` for a picker scope and search query.
/// A non-empty query searches everything, whatever the scope.
fn pick_results<T>(
    items: &[T],
    fields: impl Fn(&T) -> (&String, &String, &String),
    recent: &[String],
    favourites: &HashSet<String>,
    scope: PickScope,
    query: &str,
) -> Vec<usize> {
    let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let by_name = |mut v: Vec<usize>| {
        v.sort_by_cached_key(|&i| fields(&items[i]).1.to_lowercase());
        v
    };
    if !terms.is_empty() {
        return by_name(
            (0..items.len())
                .filter(|&i| {
                    let text = fields(&items[i]).2.to_lowercase();
                    terms.iter().all(|t| text.contains(t.as_str()))
                })
                .collect(),
        );
    }
    match scope {
        PickScope::Recent => recent
            .iter()
            .filter_map(|id| items.iter().position(|it| fields(it).0 == id))
            .collect(),
        PickScope::Favourites => by_name(
            (0..items.len())
                .filter(|&i| favourites.contains(fields(&items[i]).0))
                .collect(),
        ),
        PickScope::All => by_name((0..items.len()).collect()),
    }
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

        ui.scope_builder(UiBuilder::new().max_rect(body_rect), |ui| {
            ScrollArea::vertical()
                .id_salt("drive_scroll")
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.add_space(pad);
                        ui.vertical(|ui| {
                            ui.set_width(content_w);
                            show_drive_status(ui, p, self.locale, snap.drive_status);
                            self.hero_row(ui, p, motion, snap, car, track, get_thumb);
                            ui.add_space(Spacing::LG);
                            self.session_card(ui, p, track);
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

    #[allow(clippy::too_many_arguments)]
    fn hero_row<F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'_>,
        car: Option<&Car>,
        track: Option<&Track>,
        get_thumb: &mut F,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let w = ui.available_width();
        if w >= 720.0 {
            let col_w = ((w - Spacing::LG) / 2.0).floor();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = Spacing::LG;
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    self.car_block(ui, p, motion, snap, car, get_thumb);
                });
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    self.track_block(ui, p, motion, snap, track, get_thumb);
                });
            });
        } else {
            self.car_block(ui, p, motion, snap, car, get_thumb);
            ui.add_space(Spacing::LG);
            self.track_block(ui, p, motion, snap, track, get_thumb);
        }
    }

    fn car_block<F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'_>,
        car: Option<&Car>,
        get_thumb: &mut F,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let loc = self.locale;
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, hero_height(w)), Sense::click());
        let preview = car.and_then(|c| {
            c.skins
                .iter()
                .find(|s| s.id == self.drive_form.skin_id)
                .and_then(|s| s.preview.as_deref())
                .or(c.preview.as_deref())
        });
        let tex = preview.and_then(&mut *get_thumb);
        let subtitle = car.map(car_subtitle).unwrap_or_default();
        hero_card(
            ui,
            p,
            motion,
            &resp,
            rect,
            Id::new(("drive_car", self.drive_form.skin_id.as_str())),
            tex.as_ref(),
            None,
            car.map(|c| c.name.as_str()),
            &subtitle,
            tr(loc, "drive-change-car"),
            tr(loc, "drive-choose-car"),
        );
        if resp.clicked() {
            self.drive_ui.picker = Some(Picker::new(PickKind::Car, !snap.recent_cars.is_empty()));
        }

        if let Some(car) = car
            && car.skins.len() > 1
        {
            ui.add_space(Spacing::MD);
            let current = car
                .skins
                .iter()
                .find(|s| s.id == self.drive_form.skin_id)
                .map_or("", |s| s.name.as_str());
            strip_header(ui, p, tr(loc, "drive-livery"), current, car.skins.len());
            self.skin_strip(ui, p, motion, car, get_thumb);
        }
    }

    fn skin_strip<F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        car: &Car,
        get_thumb: &mut F,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        const TW: f32 = 104.0;
        const TH: f32 = 58.0;
        let stride = TW + Spacing::SM;
        let n = car.skins.len();
        ScrollArea::horizontal()
            .id_salt(("drive_skins", car.id.as_str()))
            .auto_shrink([false, true])
            .show_viewport(ui, |ui, viewport| {
                let (strip, _) = ui.allocate_exact_size(
                    Vec2::new(n as f32 * stride - Spacing::SM, TH + 4.0),
                    Sense::hover(),
                );
                let first = ((viewport.left() / stride).floor().max(0.0) as usize).min(n);
                let last = ((viewport.right() / stride).ceil() as usize + 1).min(n);
                for (i, skin) in car.skins.iter().enumerate().take(last).skip(first) {
                    let rect = Rect::from_min_size(
                        strip.min + Vec2::new(i as f32 * stride, 2.0),
                        Vec2::new(TW, TH),
                    );
                    let resp =
                        ui.interact(rect, Id::new(("drive_skin", &car.id, i)), Sense::click());
                    let tex = skin.preview.as_deref().and_then(&mut *get_thumb);
                    let rounding = CornerRadius::same(Radius::MD);
                    paint_image_or_placeholder(
                        ui,
                        p,
                        motion,
                        Id::new(("drive_skin_img", &car.id, i)),
                        rect,
                        rounding,
                        tex.as_ref(),
                    );
                    let selected = skin.id == self.drive_form.skin_id;
                    paint_selection(ui, p, &resp, rect, rounding, selected);
                    if resp.clicked() {
                        self.drive_form.skin_id = skin.id.clone();
                    }
                    resp.on_hover_text(&skin.name);
                }
            });
    }

    fn track_block<F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'_>,
        track: Option<&Track>,
        get_thumb: &mut F,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let loc = self.locale;
        let layout = track.and_then(|t| selected_layout(t, self.drive_form.layout_id.as_deref()));
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, hero_height(w)), Sense::click());
        let tex = layout
            .and_then(|l| l.preview.as_deref())
            .or(track.and_then(|t| t.preview.as_deref()))
            .and_then(&mut *get_thumb);
        let map = layout
            .and_then(|l| l.outline.as_deref())
            .or(track.and_then(|t| t.outline.as_deref()))
            .and_then(&mut *get_thumb);
        let title = match (track, layout) {
            (Some(_), Some(l)) => Some(l.name.as_str()),
            (Some(t), None) => Some(t.name.as_str()),
            _ => None,
        };
        let subtitle = track
            .map(|t| track_subtitle(loc, t, layout))
            .unwrap_or_default();
        hero_card(
            ui,
            p,
            motion,
            &resp,
            rect,
            Id::new((
                "drive_track",
                self.drive_form.track_id.as_str(),
                layout.map(|l| l.id.as_str()),
            )),
            tex.as_ref(),
            map.as_ref(),
            title,
            &subtitle,
            tr(loc, "drive-change-track"),
            tr(loc, "drive-choose-track"),
        );
        if resp.clicked() {
            self.drive_ui.picker =
                Some(Picker::new(PickKind::Track, !snap.recent_tracks.is_empty()));
        }

        if let Some(track) = track
            && track.layouts.len() > 1
        {
            ui.add_space(Spacing::MD);
            strip_header(
                ui,
                p,
                tr(loc, "drive-layout"),
                layout.map_or("", |l| l.name.as_str()),
                track.layouts.len(),
            );
            self.layout_strip(ui, p, track, layout, get_thumb);
        }
    }

    fn layout_strip<F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        track: &Track,
        current: Option<&TrackLayout>,
        get_thumb: &mut F,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        const TW: f32 = 104.0;
        const TH: f32 = 58.0;
        ScrollArea::horizontal()
            .id_salt(("drive_layouts", track.id.as_str()))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = Spacing::SM;
                    for layout in &track.layouts {
                        let (slot, resp) =
                            ui.allocate_exact_size(Vec2::new(TW, TH + 4.0), Sense::click());
                        let rect =
                            Rect::from_min_size(slot.min + Vec2::new(0.0, 2.0), Vec2::new(TW, TH));
                        let rounding = CornerRadius::same(Radius::MD);
                        ui.painter().rect_filled(rect, rounding, p.bg_elevated);
                        if let Some(tex) = layout.outline.as_deref().and_then(&mut *get_thumb) {
                            paint_fitted(ui.painter(), rect.shrink(6.0), &tex, p.text_primary);
                        } else {
                            let g = one_line(
                                ui,
                                &layout.name,
                                TypeScale::caption(),
                                p.text_secondary,
                                TW - 8.0,
                            );
                            ui.painter().galley(
                                rect.center() - g.size() / 2.0,
                                g,
                                p.text_secondary,
                            );
                        }
                        let selected = current.is_some_and(|c| c.id == layout.id);
                        paint_selection(ui, p, &resp, rect, rounding, selected);
                        if resp.clicked() {
                            self.drive_form.layout_id = Some(layout.id.clone());
                        }
                        resp.on_hover_text(&layout.name);
                    }
                });
            });
    }

    // ---------------------------------------------------------------- session

    fn session_card(&mut self, ui: &mut Ui, p: &Palette, track: Option<&Track>) {
        let loc = self.locale;
        card(ui, p, tr(loc, "drive-session"), |ui| {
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
                        tr(loc, "drive-laps"),
                        &mut self.drive_form.laps,
                        1..=99,
                        "",
                        None,
                    );
                    let max_note = trf(loc, "drive-max", &[("n", &max.to_string())]);
                    stepper(
                        ui,
                        p,
                        tr(loc, "drive-opponents"),
                        &mut self.drive_form.opponents,
                        0..=max,
                        "",
                        Some(&max_note),
                    );
                    stepper(
                        ui,
                        p,
                        tr(loc, "drive-ai-level"),
                        &mut self.drive_form.ai_level,
                        70..=100,
                        "%",
                        None,
                    );
                });
            }
            ui.add_space(Spacing::LG);
            field_label(ui, p, tr(loc, "drive-grip"));
            ui.horizontal_wrapped(|ui| {
                for grip in TrackGrip::ALL {
                    let label = format!("{}  {}%", tr(loc, grip_key(grip)), grip.start_grip());
                    let resp = filter_chip(ui, p, &label, self.drive_form.grip == grip);
                    if resp.clicked() {
                        self.drive_form.grip = grip;
                    }
                    resp.on_hover_text(tr(loc, grip_desc_key(grip)));
                }
            });
        });
    }

    fn mode_segments(&mut self, ui: &mut Ui, p: &Palette) {
        let loc = self.locale;
        let w = ui.available_width();
        let seg_w = ((w - 2.0 * Spacing::SM) / 3.0).floor();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = Spacing::SM;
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
                let fill = if active {
                    p.accent_subtle
                } else if resp.hovered() {
                    p.bg_elevated
                } else {
                    p.bg_canvas
                };
                let stroke = if active {
                    Stroke::new(1.5, p.focus_ring)
                } else {
                    Stroke::new(1.0, p.border_subtle)
                };
                ui.painter().rect_filled(rect, rounding, fill);
                ui.painter()
                    .rect_stroke(rect, rounding, stroke, StrokeKind::Inside);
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
                if active {
                    ui.painter().circle_filled(dot, 4.0, p.focus_ring);
                }
                let text_w = rect.width() - 48.0;
                let title = one_line(
                    ui,
                    tr(loc, key),
                    FontId::new(TypeScale::SUBHEAD, semibold_family()),
                    p.text_primary,
                    text_w,
                );
                ui.painter()
                    .galley(rect.min + Vec2::new(14.0, 11.0), title, p.text_primary);
                let sub = one_line(
                    ui,
                    tr(loc, desc),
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
        });
    }

    // ---------------------------------------------------------------- conditions

    fn conditions_card(&mut self, ui: &mut Ui, p: &Palette, snap: &UiSnapshot<'_>) {
        let loc = self.locale;
        card(ui, p, tr(loc, "drive-conditions"), |ui| {
            self.time_control(ui, p, snap.features);
            ui.add_space(Spacing::XL);
            self.weather_control(ui, p, snap);
            ui.add_space(Spacing::XL);
            self.temperature_control(ui, p, snap);
        });
    }

    fn time_control(&mut self, ui: &mut Ui, p: &Palette, features: GameFeatures) {
        let loc = self.locale;
        let (lo, hi) = if features.conditions_24h {
            (0, MINUTES_PER_DAY)
        } else {
            (TIME_MIN, TIME_MAX)
        };
        let t = self.drive_form.time_of_day_min;

        field_label(ui, p, tr(loc, "drive-time"));
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format_hm(t))
                    .font(FontId::new(TypeScale::DISPLAY, semibold_family()))
                    .color(p.text_primary),
            );
            ui.label(
                RichText::new(tr(loc, period_key(t)))
                    .font(TypeScale::body())
                    .color(p.text_secondary),
            );
        });
        ui.add_space(Spacing::XS);

        // Sky bar: the colour shows what the light will look like; drag the sun.
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click_and_drag());
        let to_x = |m: u32| rect.left() + (m - lo) as f32 / (hi - lo) as f32 * rect.width();
        let painter = ui.painter();
        let mut mesh = Mesh::default();
        let steps = 72u32;
        for i in 0..=steps {
            let f = i as f32 / steps as f32;
            let minute = lo as f32 + f * (hi - lo) as f32;
            let c = sky_color(minute);
            let x = rect.left() + f * rect.width();
            mesh.colored_vertex(Pos2::new(x, rect.top()), c);
            mesh.colored_vertex(Pos2::new(x, rect.bottom()), c.gamma_multiply(0.75));
            if i > 0 {
                let b = i * 2;
                mesh.add_triangle(b - 2, b - 1, b);
                mesh.add_triangle(b - 1, b, b + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
        // Round the mesh's square corners by masking them with the card colour.
        let r = f32::from(Radius::LG);
        painter.rect_stroke(
            rect.expand(r),
            CornerRadius::same(Radius::LG * 2),
            Stroke::new(r, p.bg_surface),
            StrokeKind::Inside,
        );
        let sx = to_x(t.clamp(lo, hi));
        let night = !(7 * 60 + 15..=18 * 60 + 45).contains(&t);
        painter.line_segment(
            [
                Pos2::new(sx, rect.top() + 3.0),
                Pos2::new(sx, rect.bottom() - 3.0),
            ],
            Stroke::new(2.0, Color32::from_white_alpha(140)),
        );
        let (body, rim) = if night {
            (
                Color32::from_rgb(0xE4, 0xEA, 0xF6),
                Color32::from_rgb(0x1B, 0x22, 0x3C),
            )
        } else {
            (
                Color32::from_rgb(0xFF, 0xD2, 0x4D),
                Color32::from_rgb(0x8A, 0x55, 0x00),
            )
        };
        let sun_at = Pos2::new(sx, rect.center().y);
        painter.circle_filled(sun_at, 10.0, body);
        painter.circle_stroke(sun_at, 10.0, Stroke::new(2.0, rim));
        if resp.has_focus() {
            paint_focus_ring(ui, p, rect, CornerRadius::same(Radius::LG));
        }
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let f = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let m = lo as f32 + f * (hi - lo) as f32;
            self.drive_form.time_of_day_min = snap_minutes(m, lo, hi);
        }
        if resp.has_focus() {
            let step = if ui.input(|i| i.modifiers.shift) {
                60
            } else {
                15
            };
            let left = ui.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::ArrowLeft)
                    || i.consume_key(Modifiers::SHIFT, Key::ArrowLeft)
            });
            let right = ui.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::ArrowRight)
                    || i.consume_key(Modifiers::SHIFT, Key::ArrowRight)
            });
            if left {
                self.drive_form.time_of_day_min = t.saturating_sub(step).max(lo);
            }
            if right {
                self.drive_form.time_of_day_min = (t + step).min(hi.min(MINUTES_PER_DAY - 15));
            }
        }

        // Hour ticks.
        let (ticks, _) = ui.allocate_exact_size(Vec2::new(w, 16.0), Sense::hover());
        let step = if hi - lo > 12 * 60 { 3 * 60 } else { 2 * 60 };
        let mut m = lo;
        while m <= hi {
            let anchor = if m == lo {
                Align2::LEFT_CENTER
            } else if m == hi {
                Align2::RIGHT_CENTER
            } else {
                Align2::CENTER_CENTER
            };
            ui.painter().text(
                Pos2::new(to_x(m), ticks.center().y),
                anchor,
                format!("{:02}:00", (m / 60) % 24),
                TypeScale::caption(),
                p.text_muted,
            );
            m += step;
        }

        ui.add_space(Spacing::SM);
        ui.horizontal_wrapped(|ui| {
            for (key, minute) in [
                ("time-dawn", 7 * 60),
                ("time-morning", 9 * 60),
                ("time-noon", 13 * 60),
                ("time-afternoon", 15 * 60 + 30),
                ("time-golden", 17 * 60 + 45),
                ("time-dusk", 19 * 60),
                ("time-night", 22 * 60),
            ] {
                if !(lo..=hi).contains(&minute) {
                    continue;
                }
                let label = format!("{}  {}", tr(loc, key), format_hm(minute));
                if filter_chip(ui, p, &label, t == minute).clicked() {
                    self.drive_form.time_of_day_min = minute;
                }
            }
            if !features.conditions_24h {
                ui.label(
                    RichText::new(tr(loc, "drive-night-needs-csp"))
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
            }
        });
    }

    fn weather_control(&mut self, ui: &mut Ui, p: &Palette, snap: &UiSnapshot<'_>) {
        let loc = self.locale;
        let f = snap.features;
        field_label(ui, p, tr(loc, "drive-weather"));

        if !f.weather_fx {
            // Vanilla AC: the installed presets are the only choice.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(Spacing::SM);
                for preset in snap.weathers {
                    let selected = preset.id == self.drive_form.weather;
                    let glyph = glyph_for_preset(preset);
                    if weather_tile(ui, p, &preset.name, glyph, selected).clicked() {
                        self.drive_form.weather = preset.id.clone();
                    }
                }
            });
            ui.add_space(Spacing::SM);
            ui.label(
                RichText::new(tr(loc, "drive-vanilla-weather"))
                    .font(TypeScale::caption())
                    .color(p.text_muted),
            );
            return;
        }

        if f.pure {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr(loc, "drive-weather-engine"))
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                let pure = self.drive_form.weather_controller.as_deref() == Some(PURE_CONTROLLER);
                if filter_chip(ui, p, tr(loc, "drive-engine-pure"), pure).clicked() {
                    self.drive_form.weather_controller = Some(PURE_CONTROLLER.into());
                }
                if filter_chip(ui, p, tr(loc, "drive-engine-csp"), !pure).clicked() {
                    self.drive_form.weather_controller = Some(CSP_BASE_CONTROLLER.into());
                }
                ui.label(
                    RichText::new(tr(
                        loc,
                        if pure {
                            "drive-pure-hint"
                        } else {
                            "drive-csp-hint"
                        },
                    ))
                    .font(TypeScale::caption())
                    .color(p.text_muted),
                );
            });
            ui.add_space(Spacing::SM);
        }

        let current = self.drive_form.weather_type.unwrap_or(DEFAULT_WEATHER_TYPE);
        let mut chosen = None;
        if self.drive_ui.show_all_weather {
            for (group, key) in [
                (WeatherGroup::Dry, "wx-group-dry"),
                (WeatherGroup::Visibility, "wx-group-visibility"),
                (WeatherGroup::Rain, "wx-group-rain"),
                (WeatherGroup::Storm, "wx-group-storm"),
                (WeatherGroup::Winter, "wx-group-winter"),
            ] {
                ui.label(
                    RichText::new(tr(loc, key))
                        .font(TypeScale::caption())
                        .color(p.text_secondary),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(Spacing::SM);
                    for kind in WEATHER_KINDS.iter().filter(|k| k.group == group) {
                        let tile = weather_tile(
                            ui,
                            p,
                            tr(loc, kind.key),
                            glyph_for_kind(kind),
                            kind.id == current,
                        );
                        if tile.clicked() {
                            chosen = Some(kind);
                        }
                    }
                });
                ui.add_space(Spacing::SM);
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(Spacing::SM);
                for kind in WEATHER_KINDS.iter().filter(|k| k.common || k.id == current) {
                    let tile = weather_tile(
                        ui,
                        p,
                        tr(loc, kind.key),
                        glyph_for_kind(kind),
                        kind.id == current,
                    );
                    if tile.clicked() {
                        chosen = Some(kind);
                    }
                }
            });
            ui.add_space(Spacing::SM);
        }
        let toggle = if self.drive_ui.show_all_weather {
            tr(loc, "drive-less-weather").to_string()
        } else {
            let hidden = WEATHER_KINDS.iter().filter(|k| !k.common).count();
            format!("{}  (+{hidden})", tr(loc, "drive-more-weather"))
        };
        let toggle_btn = egui::Button::new(
            RichText::new(toggle)
                .font(FontId::new(TypeScale::BODY, semibold_family()))
                .color(p.accent_text),
        )
        .frame(false);
        if ui.add(toggle_btn).clicked() {
            self.drive_ui.show_all_weather = !self.drive_ui.show_all_weather;
        }

        if let Some(kind) = chosen {
            self.select_weather_kind(kind, snap.weathers);
        }
    }

    /// Choose a CSP weather type, the matching preset, and a plausible air temperature.
    fn select_weather_kind(&mut self, kind: &WeatherKind, presets: &[WeatherPreset]) {
        let form = &mut self.drive_form;
        form.weather_type = Some(kind.id);
        if let Some(preset) = preset_for_type(presets, kind.id) {
            form.weather = preset.id.clone();
        }
        // Snow at 25 °C is not a thing: nudge the air temperature into range.
        form.ambient_c = match (kind.group, kind.id) {
            (WeatherGroup::Winter, _) => form.ambient_c.min(1),
            (_, 29) => form.ambient_c.min(5),
            (_, 30) => form.ambient_c.max(32),
            _ => form.ambient_c,
        };
    }

    fn temperature_control(&mut self, ui: &mut Ui, p: &Palette, snap: &UiSnapshot<'_>) {
        let loc = self.locale;
        let (lo, hi) = if snap.features.csp {
            (-15, 45)
        } else {
            (0, 40)
        };
        self.drive_form.ambient_c = self.drive_form.ambient_c.clamp(lo, hi);
        field_label(ui, p, tr(loc, "drive-temp"));
        ui.horizontal(|ui| {
            let air = &mut self.drive_form.ambient_c;
            ui.spacing_mut().item_spacing.x = Spacing::XS;
            ui.label(
                RichText::new(tr(loc, "drive-air"))
                    .font(TypeScale::body())
                    .color(p.text_secondary),
            );
            ui.add_space(Spacing::SM);
            if step_button(ui, p, "−", *air > lo).clicked() {
                *air -= 1;
            }
            ui.add_sized(
                Vec2::new(64.0, 30.0),
                egui::DragValue::new(air)
                    .range(lo..=hi)
                    .suffix(" °C")
                    .speed(0.2),
            );
            if step_button(ui, p, "+", *air < hi).clicked() {
                *air += 1;
            }
            ui.add_space(Spacing::MD);
            let w = (ui.available_width() - 160.0).clamp(120.0, 360.0);
            temperature_bar(ui, p, air, lo, hi, w);
            ui.add_space(Spacing::LG);
            let road = road_estimate(&self.drive_form, snap.weathers);
            egui::Frame::NONE
                .fill(p.bg_elevated)
                .corner_radius(CornerRadius::same(Radius::MD))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("{}  {road} °C", tr(loc, "drive-road")))
                            .font(FontId::new(TypeScale::BODY, semibold_family()))
                            .color(p.text_primary),
                    );
                });
        });
        ui.label(
            RichText::new(tr(loc, "drive-road-hint"))
                .font(TypeScale::caption())
                .color(p.text_muted),
        );
    }

    // ---------------------------------------------------------------- action bar

    fn action_bar(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        car: Option<&Car>,
        track: Option<&Track>,
        actions: &mut Vec<UiAction>,
    ) {
        let loc = self.locale;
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
            tr(loc, "drive-in-game")
        } else {
            tr(loc, "drive-start")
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
                tr(loc, "drive-enter-to-drive"),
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
                tr(loc, "drive-repeat-last"),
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
            (Some(c), None) => format!("{} · {}", c.name, tr(loc, "drive-choose-track")),
            (None, Some(t)) => format!("{} · {}", tr(loc, "drive-choose-car"), t.name),
            (None, None) => tr(loc, "drive-choose-car").to_string(),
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

    fn summary_line(&self, snap: &UiSnapshot<'_>) -> String {
        let loc = self.locale;
        let f = &self.drive_form;
        let mut parts: Vec<String> = Vec::new();
        parts.push(
            tr(
                loc,
                match f.mode {
                    SessionMode::Practice => "drive-mode-practice",
                    SessionMode::Hotlap => "drive-mode-hotlap",
                    SessionMode::Race => "drive-mode-race",
                },
            )
            .to_string(),
        );
        if f.mode == SessionMode::Race {
            parts.push(format!(
                "{} {}",
                f.laps,
                tr(loc, "drive-laps").to_lowercase()
            ));
            parts.push(format!("{} AI", f.opponents));
        }
        parts.push(format_hm(f.time_of_day_min));
        parts.push(weather_name(loc, f, snap.weathers));
        parts.push(format!(
            "{} °C / {} °C",
            f.ambient_c,
            road_estimate(f, snap.weathers)
        ));
        parts.push(format!(
            "{} {}%",
            tr(loc, grip_key(f.grip)),
            f.grip.start_grip()
        ));
        parts.join("  ·  ")
    }

    fn build_request(&self, car: &Car, track: &Track, snap: &UiSnapshot<'_>) -> DriveRequest {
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

    // ---------------------------------------------------------------- picker

    fn show_picker<F>(
        &mut self,
        ctx: &egui::Context,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'_>,
        get_thumb: &mut F,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let loc = self.locale;
        let current_car = self.drive_form.car_id.clone();
        let current_track = self.drive_form.track_id.clone();
        let Some(picker) = self.drive_ui.picker.as_mut() else {
            return;
        };
        picker.refresh(snap);

        let screen = ctx.screen_rect();
        let size = Vec2::new(
            (screen.width() - 120.0).clamp(320.0, 1040.0),
            (screen.height() - 120.0).clamp(280.0, 780.0),
        );
        let mut picked: Option<usize> = None;
        let modal = egui::Modal::new(Id::new("drive_picker"))
            .backdrop_color(Color32::from_black_alpha(150))
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .corner_radius(CornerRadius::same(Radius::LG))
                    .inner_margin(Margin::same(Spacing::LG as i8)),
            )
            .show(ctx, |ui| {
                ui.set_width(size.x);
                ui.set_height(size.y);
                let (title, placeholder, recent_n, fav_n, total) = match picker.kind {
                    PickKind::Car => (
                        tr(loc, "drive-choose-car"),
                        tr(loc, "drive-search-cars"),
                        snap.recent_cars.len(),
                        snap.cars
                            .iter()
                            .filter(|c| snap.favorite_cars.contains(&c.id))
                            .count(),
                        snap.cars.len(),
                    ),
                    PickKind::Track => (
                        tr(loc, "drive-choose-track"),
                        tr(loc, "drive-search-tracks"),
                        snap.recent_tracks.len(),
                        snap.tracks
                            .iter()
                            .filter(|t| snap.favorite_tracks.contains(&t.id))
                            .count(),
                        snap.tracks.len(),
                    ),
                };
                ui.label(
                    RichText::new(title)
                        .font(FontId::new(TypeScale::TITLE, semibold_family()))
                        .color(p.text_primary),
                );
                ui.add_space(Spacing::SM);
                let search = ui.add(
                    egui::TextEdit::singleline(&mut picker.query)
                        .id(Id::new("drive_picker_search"))
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(10, 8))
                        .font(TypeScale::subhead())
                        .hint_text(RichText::new(placeholder).color(p.text_muted)),
                );
                if std::mem::take(&mut picker.focus_search) {
                    search.request_focus();
                }
                if search.has_focus() {
                    paint_focus_ring(ui, p, search.rect, CornerRadius::same(Radius::MD));
                }
                picker.refresh(snap);
                if search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    picked = picker.results.first().copied();
                }
                ui.add_space(Spacing::SM);
                ui.horizontal(|ui| {
                    if picker.query.trim().is_empty() {
                        for (scope, key, n) in [
                            (PickScope::Recent, "drive-scope-recent", recent_n),
                            (PickScope::Favourites, "drive-scope-favourites", fav_n),
                            (PickScope::All, "drive-scope-all", total),
                        ] {
                            let label = format!("{}  {n}", tr(loc, key));
                            if filter_chip(ui, p, &label, picker.scope == scope).clicked() {
                                picker.scope = scope;
                                picker.refresh(snap);
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(tr(loc, "drive-enter-hint"))
                                .font(TypeScale::caption())
                                .color(p.text_muted),
                        );
                    });
                });
                ui.add_space(Spacing::MD);

                if picker.results.is_empty() {
                    ui.add_space(Spacing::XL);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(tr(loc, "drive-no-results"))
                                .font(TypeScale::body())
                                .color(p.text_secondary),
                        );
                    });
                    return;
                }

                let avail = ui.available_width();
                let gap = Spacing::MD;
                let cols = (((avail + gap) / (210.0 + gap)).floor() as usize).max(1);
                let card_w = ((avail - gap * (cols - 1) as f32) / cols as f32).floor();
                let img_h = (card_w * 9.0 / 16.0).round();
                let card_h = img_h + 46.0;
                let rows = picker.results.len().div_ceil(cols);
                let grid_h = ui.available_height().max(120.0);
                ui.spacing_mut().item_spacing.y = gap;
                ScrollArea::vertical()
                    .id_salt(("drive_picker_grid", picker.kind == PickKind::Car))
                    .auto_shrink([false; 2])
                    .max_height(grid_h)
                    .show_rows(ui, card_h, rows, |ui, range| {
                        for row in range {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for &idx in picker.results.iter().skip(row * cols).take(cols) {
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(card_w, card_h),
                                        Sense::click(),
                                    );
                                    let entry = picker_entry(loc, snap, picker.kind, idx);
                                    let current = match picker.kind {
                                        PickKind::Car => snap.cars[idx].id == current_car,
                                        PickKind::Track => snap.tracks[idx].id == current_track,
                                    };
                                    let tex = entry.image.and_then(&mut *get_thumb);
                                    let map_tex = entry.map.and_then(&mut *get_thumb);
                                    picker_card(
                                        ui,
                                        p,
                                        motion,
                                        &resp,
                                        rect,
                                        img_h,
                                        (picker.kind == PickKind::Car, idx),
                                        tex.as_ref(),
                                        map_tex.as_ref(),
                                        entry.name,
                                        &entry.subtitle,
                                        current,
                                    );
                                    if resp.clicked() {
                                        picked = Some(idx);
                                    }
                                }
                            });
                        }
                    });
            });
        let close = modal.should_close();
        let kind = picker.kind;

        if let Some(idx) = picked {
            match kind {
                PickKind::Car => {
                    if let Some(car) = snap.cars.get(idx)
                        && car.id != self.drive_form.car_id
                    {
                        self.drive_form.car_id = car.id.clone();
                        self.drive_form.skin_id =
                            car.skins.first().map(|s| s.id.clone()).unwrap_or_default();
                    }
                }
                PickKind::Track => {
                    if let Some(track) = snap.tracks.get(idx)
                        && track.id != self.drive_form.track_id
                    {
                        self.drive_form.track_id = track.id.clone();
                        self.drive_form.layout_id = track.layouts.first().map(|l| l.id.clone());
                    }
                }
            }
            self.drive_ui.picker = None;
        } else if close {
            self.drive_ui.picker = None;
        }
    }
}

// -------------------------------------------------------------------- helpers

struct PickerEntry<'a> {
    image: Option<&'a Path>,
    map: Option<&'a Path>,
    name: &'a str,
    subtitle: String,
}

fn picker_entry<'a>(
    loc: Locale,
    snap: &'a UiSnapshot<'_>,
    kind: PickKind,
    idx: usize,
) -> PickerEntry<'a> {
    match kind {
        PickKind::Car => {
            let c = &snap.cars[idx];
            PickerEntry {
                image: c
                    .preview
                    .as_deref()
                    .or(c.skins.first().and_then(|s| s.preview.as_deref())),
                map: None,
                name: &c.name,
                subtitle: car_subtitle(c),
            }
        }
        PickKind::Track => {
            let t = &snap.tracks[idx];
            PickerEntry {
                image: t
                    .preview
                    .as_deref()
                    .or(t.layouts.first().and_then(|l| l.preview.as_deref())),
                map: t
                    .outline
                    .as_deref()
                    .or(t.layouts.first().and_then(|l| l.outline.as_deref())),
                name: &t.name,
                subtitle: track_subtitle(loc, t, None),
            }
        }
    }
}

fn hero_height(w: f32) -> f32 {
    (w * 9.0 / 16.0).round().min(320.0)
}

fn car_subtitle(c: &Car) -> String {
    [
        c.brand.as_str(),
        c.class.as_str(),
        c.year.as_deref().unwrap_or(""),
    ]
    .iter()
    .filter(|s| !s.trim().is_empty())
    .copied()
    .collect::<Vec<_>>()
    .join(" · ")
}

fn track_subtitle(loc: Locale, t: &Track, layout: Option<&TrackLayout>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !t.country.trim().is_empty() {
        parts.push(t.country.trim().to_string());
    }
    let (len, len_m, pits) = match layout {
        Some(l) => (
            l.length.as_str(),
            l.length_m,
            l.pitboxes_num.or(t.pitboxes_num),
        ),
        None => (t.length.as_str(), t.length_m, t.pitboxes_num),
    };
    let len = format_track_length(len, len_m);
    if !len.is_empty() {
        parts.push(len);
    }
    if layout.is_none() && t.layouts.len() > 1 {
        parts.push(trf(
            loc,
            "drive-layouts-n",
            &[("n", &t.layouts.len().to_string())],
        ));
    } else if let Some(n) = pits {
        parts.push(trf(loc, "drive-pits-n", &[("n", &n.to_string())]));
    }
    parts.join(" · ")
}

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

/// Whether two requests start the same session (ignoring identity and derived fields).
fn same_session(a: &DriveRequest, b: &DriveRequest) -> bool {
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

/// Road temperature for the form's time, air temperature and weather preset.
fn road_estimate(req: &DriveRequest, presets: &[WeatherPreset]) -> i32 {
    let coeff = presets
        .iter()
        .find(|w| w.id == req.weather)
        .map_or(1.0, |w| w.temperature_coeff);
    road_temperature(req.time_of_day_min, req.ambient_c as f32, coeff).round() as i32
}

fn weather_name(loc: Locale, req: &DriveRequest, presets: &[WeatherPreset]) -> String {
    if let Some(kind) = req.weather_type.and_then(weather_kind) {
        return tr(loc, kind.key).to_string();
    }
    presets
        .iter()
        .find(|w| w.id == req.weather)
        .map_or_else(|| req.weather.clone(), |w| w.name.clone())
}

fn grip_key(g: TrackGrip) -> &'static str {
    match g {
        TrackGrip::Dusty => "grip-dusty",
        TrackGrip::Old => "grip-old",
        TrackGrip::Slow => "grip-slow",
        TrackGrip::Green => "grip-green",
        TrackGrip::Fast => "grip-fast",
        TrackGrip::Optimum => "grip-optimum",
    }
}

fn grip_desc_key(g: TrackGrip) -> &'static str {
    match g {
        TrackGrip::Dusty => "grip-dusty-desc",
        TrackGrip::Old => "grip-old-desc",
        TrackGrip::Slow => "grip-slow-desc",
        TrackGrip::Green => "grip-green-desc",
        TrackGrip::Fast => "grip-fast-desc",
        TrackGrip::Optimum => "grip-optimum-desc",
    }
}

fn format_hm(m: u32) -> String {
    format!("{:02}:{:02}", (m / 60) % 24, m % 60)
}

fn period_key(m: u32) -> &'static str {
    match m % MINUTES_PER_DAY {
        0..360 => "time-night",
        360..450 => "time-dawn",
        450..660 => "time-morning",
        660..840 => "time-noon",
        840..1020 => "time-afternoon",
        1020..1110 => "time-golden",
        1110..1185 => "time-dusk",
        _ => "time-night",
    }
}

/// Snap to 15-minute steps inside `lo..=hi` (never 24:00, which is 00:00).
fn snap_minutes(m: f32, lo: u32, hi: u32) -> u32 {
    let snapped = ((m / 15.0).round() * 15.0) as u32;
    snapped.clamp(lo, hi.min(MINUTES_PER_DAY - 15))
}

/// Approximate sky colour over the day, for the time bar.
fn sky_color(minute: f32) -> Color32 {
    const KEYS: [(f32, [u8; 3]); 10] = [
        (0.0, [0x0B, 0x10, 0x26]),
        (300.0, [0x12, 0x18, 0x38]),
        (390.0, [0x5A, 0x3F, 0x78]),
        (435.0, [0xEE, 0x8A, 0x55]),
        (510.0, [0x7C, 0xB4, 0xE8]),
        (780.0, [0x3E, 0x8E, 0xDE]),
        (1035.0, [0x86, 0xB4, 0xE0]),
        (1110.0, [0xF0, 0x86, 0x4A]),
        (1185.0, [0x4A, 0x33, 0x6E]),
        (1440.0, [0x0B, 0x10, 0x26]),
    ];
    let m = minute.clamp(0.0, 1440.0);
    let i = KEYS
        .iter()
        .rposition(|(k, _)| *k <= m)
        .unwrap_or(0)
        .min(KEYS.len() - 2);
    let (a, ca) = KEYS[i];
    let (b, cb) = KEYS[i + 1];
    let f = if b > a { (m - a) / (b - a) } else { 0.0 };
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * f).round() as u8;
    Color32::from_rgb(mix(ca[0], cb[0]), mix(ca[1], cb[1]), mix(ca[2], cb[2]))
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

fn one_line(ui: &Ui, text: &str, font: FontId, color: Color32, max_w: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping::truncate_at_width(max_w.max(1.0));
    ui.fonts(|f| f.layout_job(job))
}

fn card<R>(ui: &mut Ui, p: &Palette, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::NONE
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(Radius::LG))
        .inner_margin(Margin::same(Spacing::LG as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .font(FontId::new(TypeScale::TITLE, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::MD);
            add(ui)
        })
        .inner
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

/// `label` above `[−] value [+]`, with an optional note after it.
fn stepper(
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

fn step_button(ui: &mut Ui, p: &Palette, text: &str, enabled: bool) -> Response {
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

/// Cold-to-hot gradient bar with a draggable knob for the air temperature.
fn temperature_bar(ui: &mut Ui, p: &Palette, value: &mut i32, lo: i32, hi: i32, width: f32) {
    const STOPS: [(f32, [u8; 3]); 5] = [
        (-15.0, [0x5B, 0x8D, 0xEF]),
        (0.0, [0x8F, 0xD3, 0xFF]),
        (15.0, [0x8E, 0xD8, 0x9A]),
        (27.0, [0xFF, 0xC1, 0x3B]),
        (45.0, [0xFF, 0x5A, 0x36]),
    ];
    let color_at = |t: f32| {
        let i = STOPS
            .iter()
            .rposition(|(k, _)| *k <= t)
            .unwrap_or(0)
            .min(STOPS.len() - 2);
        let ((a, ca), (b, cb)) = (STOPS[i], STOPS[i + 1]);
        let f = ((t - a) / (b - a)).clamp(0.0, 1.0);
        let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * f).round() as u8;
        Color32::from_rgb(mix(ca[0], cb[0]), mix(ca[1], cb[1]), mix(ca[2], cb[2]))
    };
    let (slot, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click_and_drag());
    let bar = Rect::from_center_size(slot.center(), Vec2::new(width - 16.0, 8.0));
    let span = (hi - lo) as f32;
    let mut mesh = Mesh::default();
    let steps = 24u32;
    for i in 0..=steps {
        let f = i as f32 / steps as f32;
        let c = color_at(lo as f32 + f * span);
        let x = bar.left() + f * bar.width();
        mesh.colored_vertex(Pos2::new(x, bar.top()), c);
        mesh.colored_vertex(Pos2::new(x, bar.bottom()), c);
        if i > 0 {
            let b = i * 2;
            mesh.add_triangle(b - 2, b - 1, b);
            mesh.add_triangle(b - 1, b, b + 1);
        }
    }
    let painter = ui.painter();
    painter.add(Shape::mesh(mesh));
    painter.rect_stroke(
        bar.expand(4.0),
        CornerRadius::same(8),
        Stroke::new(4.0, p.bg_surface),
        StrokeKind::Inside,
    );
    let kx = bar.left() + ((*value - lo) as f32 / span).clamp(0.0, 1.0) * bar.width();
    let knob = Pos2::new(kx, bar.center().y);
    painter.circle_filled(knob, 9.0, color_at(*value as f32));
    painter.circle_stroke(knob, 9.0, Stroke::new(2.0, p.text_primary));
    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let f = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
        *value = (lo as f32 + f * span).round() as i32;
    }
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }
    if resp.has_focus() {
        paint_focus_ring(ui, p, slot, CornerRadius::same(Radius::MD));
    }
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

/// Transparent-to-`bottom` vertical gradient with rounded bottom corners.
fn paint_scrim(painter: &Painter, rect: Rect, bottom: Color32, radius: u8) {
    let r = f32::from(radius);
    let grad = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.bottom() - r));
    let mut mesh = Mesh::default();
    mesh.colored_vertex(grad.left_top(), Color32::TRANSPARENT);
    mesh.colored_vertex(grad.right_top(), Color32::TRANSPARENT);
    mesh.colored_vertex(grad.left_bottom(), bottom);
    mesh.colored_vertex(grad.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(Shape::mesh(mesh));
    if r > 0.0 {
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - r), rect.max),
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: radius,
                se: radius,
            },
            bottom,
        );
    }
}

/// Large clickable car / track card: picture, name, and an always-visible "Change" pill.
#[allow(clippy::too_many_arguments)]
fn hero_card(
    ui: &mut Ui,
    p: &Palette,
    motion: Motion,
    resp: &Response,
    rect: Rect,
    id: Id,
    tex: Option<&TextureHandle>,
    map: Option<&TextureHandle>,
    title: Option<&str>,
    subtitle: &str,
    cta: &str,
    empty_label: &str,
) {
    let rounding = CornerRadius::same(Radius::LG);
    let hover = ui.ctx().animate_bool_with_time(
        id.with("hover"),
        resp.hovered() || resp.has_focus(),
        motion.fast(),
    );
    paint_image_or_placeholder(ui, p, motion, id, rect, rounding, tex);
    let painter = ui.painter().clone();
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let Some(title) = title else {
        // Empty slot: a big, obvious call to action.
        painter.rect_stroke(
            rect,
            rounding,
            Stroke::new(
                1.5,
                if hover > 0.5 {
                    p.focus_ring
                } else {
                    p.border_control
                },
            ),
            StrokeKind::Inside,
        );
        let c = rect.center() - Vec2::new(0.0, 14.0);
        let plus = Stroke::new(2.0, p.accent_text);
        painter.circle_stroke(c, 18.0, plus);
        painter.line_segment([c - Vec2::new(8.0, 0.0), c + Vec2::new(8.0, 0.0)], plus);
        painter.line_segment([c - Vec2::new(0.0, 8.0), c + Vec2::new(0.0, 8.0)], plus);
        painter.text(
            rect.center() + Vec2::new(0.0, 22.0),
            Align2::CENTER_CENTER,
            empty_label,
            FontId::new(TypeScale::SUBHEAD, semibold_family()),
            p.text_primary,
        );
        if resp.has_focus() {
            paint_focus_ring(ui, p, rect, rounding);
        }
        return;
    };

    // Bottom scrim so the white title reads on any picture.
    let scrim = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() + rect.height() * 0.42),
        rect.max,
    );
    paint_scrim(&painter, scrim, Color32::from_black_alpha(215), Radius::LG);

    // Track map, bottom right.
    let mut text_right = rect.right() - Spacing::LG;
    if let Some(map) = map {
        let s = (rect.height() * 0.36).round();
        let map_rect = Rect::from_min_size(
            rect.right_bottom() - Vec2::new(s + 10.0, s + 10.0),
            Vec2::splat(s),
        );
        painter.rect_filled(
            map_rect,
            CornerRadius::same(Radius::MD),
            Color32::from_black_alpha(110),
        );
        paint_fitted(&painter, map_rect.shrink(6.0), map, Color32::WHITE);
        text_right = map_rect.left() - Spacing::SM;
    }

    let text_w = (text_right - rect.left() - Spacing::LG).max(10.0);
    let sub = one_line(
        ui,
        subtitle,
        TypeScale::body(),
        Color32::from_rgb(0xD5, 0xDB, 0xE6),
        text_w,
    );
    let name = one_line(
        ui,
        title,
        FontId::new(TypeScale::DISPLAY, semibold_family()),
        Color32::WHITE,
        text_w,
    );
    let sub_h = if subtitle.is_empty() {
        0.0
    } else {
        sub.size().y + 2.0
    };
    let base = rect.bottom() - Spacing::MD - sub_h;
    let name_h = name.size().y;
    painter.galley(
        Pos2::new(rect.left() + Spacing::LG, base - name_h),
        name,
        Color32::WHITE,
    );
    if !subtitle.is_empty() {
        painter.galley(
            Pos2::new(rect.left() + Spacing::LG, base + 2.0),
            sub,
            Color32::WHITE,
        );
    }

    // "Change" pill, top right: always visible so the click target is obvious.
    let pill_text = one_line(
        ui,
        cta,
        FontId::new(TypeScale::BODY, semibold_family()),
        Color32::WHITE,
        rect.width() * 0.6,
    );
    let pill = Rect::from_min_size(
        Pos2::new(
            rect.right() - pill_text.size().x - 24.0 - Spacing::MD,
            rect.top() + Spacing::MD,
        ),
        Vec2::new(pill_text.size().x + 24.0, 28.0),
    );
    let pill_fill = lerp_color(Color32::from_black_alpha(150), p.accent_fill, hover);
    painter.rect_filled(pill, CornerRadius::same(14), pill_fill);
    painter.galley(
        pill.center() - pill_text.size() / 2.0,
        pill_text,
        Color32::WHITE,
    );

    let edge = lerp_color(p.border_subtle, p.focus_ring, hover);
    painter.rect_stroke(
        rect,
        rounding,
        Stroke::new(1.0 + hover, edge),
        StrokeKind::Inside,
    );
    if resp.has_focus() {
        paint_focus_ring(ui, p, rect, rounding);
    }
}

#[allow(clippy::too_many_arguments)]
fn picker_card(
    ui: &mut Ui,
    p: &Palette,
    motion: Motion,
    resp: &Response,
    rect: Rect,
    img_h: f32,
    key: (bool, usize),
    tex: Option<&TextureHandle>,
    map: Option<&TextureHandle>,
    name: &str,
    subtitle: &str,
    current: bool,
) {
    let rounding = CornerRadius::same(Radius::LG);
    let bg = if resp.hovered() {
        p.bg_elevated
    } else {
        p.bg_canvas
    };
    ui.painter().rect_filled(rect, rounding, bg);
    let img = Rect::from_min_size(rect.min, Vec2::new(rect.width(), img_h));
    paint_image_or_placeholder(
        ui,
        p,
        motion,
        Id::new(("drive_pick_img", key)),
        img,
        CornerRadius {
            nw: Radius::LG,
            ne: Radius::LG,
            sw: 0,
            se: 0,
        },
        tex,
    );
    if let Some(map) = map {
        let s = (img_h * 0.42).round();
        let r = Rect::from_min_size(
            img.right_bottom() - Vec2::new(s + 6.0, s + 6.0),
            Vec2::splat(s),
        );
        ui.painter().rect_filled(
            r,
            CornerRadius::same(Radius::SM),
            Color32::from_black_alpha(120),
        );
        paint_fitted(ui.painter(), r.shrink(4.0), map, Color32::WHITE);
    }
    let w = rect.width() - 20.0;
    let g1 = one_line(
        ui,
        name,
        FontId::new(TypeScale::BODY, semibold_family()),
        p.text_primary,
        w,
    );
    let g2 = one_line(ui, subtitle, TypeScale::caption(), p.text_secondary, w);
    ui.painter().galley(
        Pos2::new(rect.left() + 10.0, img.bottom() + 7.0),
        g1,
        p.text_primary,
    );
    ui.painter().galley(
        Pos2::new(rect.left() + 10.0, img.bottom() + 26.0),
        g2,
        p.text_secondary,
    );
    paint_selection(ui, p, resp, rect, rounding, current);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glyph {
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

fn glyph_for_kind(k: &WeatherKind) -> Glyph {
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

fn glyph_for_preset(w: &WeatherPreset) -> Glyph {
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

fn weather_tile(ui: &mut Ui, p: &Palette, label: &str, glyph: Glyph, selected: bool) -> Response {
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
fn paint_glyph(painter: &Painter, c: Pos2, s: f32, glyph: Glyph, p: &Palette) {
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

fn show_drive_status(ui: &mut Ui, p: &Palette, loc: Locale, status: &DriveStatus) {
    match status {
        DriveStatus::Idle => return,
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
    ui.add_space(Spacing::MD);
}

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
            assert_ne!(tr(Locale::En, k.key), k.key);
        }
    }
}

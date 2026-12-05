//! Car / track picker dialog: search, scopes and the virtualised card grid.

use super::*;

impl ScrutineerUi {
    pub(super) fn show_picker<F>(
        &mut self,
        ctx: &egui::Context,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'_>,
        get_thumb: &mut F,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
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
                        txt("drive-choose-car"),
                        txt("drive-search-cars"),
                        snap.recent_cars.len(),
                        snap.cars
                            .iter()
                            .filter(|c| snap.favorite_cars.contains(&c.id))
                            .count(),
                        snap.cars.len(),
                    ),
                    PickKind::Track => (
                        txt("drive-choose-track"),
                        txt("drive-search-tracks"),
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
                            let label = format!("{}  {n}", txt(key));
                            if filter_chip(ui, p, &label, picker.scope == scope).clicked() {
                                picker.scope = scope;
                                picker.refresh(snap);
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(txt("drive-enter-hint"))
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
                            RichText::new(txt("drive-no-results"))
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
                        let first_row = range.start;
                        for row in range {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for (col, &idx) in picker
                                    .results
                                    .iter()
                                    .skip(row * cols)
                                    .take(cols)
                                    .enumerate()
                                {
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(card_w, card_h),
                                        Sense::click(),
                                    );
                                    // Cards rise in row by row, left to right.
                                    let order = (row - first_row) * 2 + col;
                                    let t = motion::appear(
                                        ui.ctx(),
                                        Id::new(("pick_reveal", picker.kind == PickKind::Car, idx)),
                                        motion::STAGGER * order as f32,
                                        motion::APPEAR,
                                    );
                                    let mut card_ui =
                                        ui.new_child(egui::UiBuilder::new().max_rect(rect));
                                    card_ui.multiply_opacity(t);
                                    let ui = &mut card_ui;
                                    let rect = rect.translate(motion::rise(t, 18.0));
                                    let entry = picker_entry(snap, picker.kind, idx);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PickKind {
    Car,
    Track,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PickScope {
    Recent,
    Favourites,
    All,
}

/// Searchable car / track chooser shown as a modal over the page.
pub(in crate::app_ui) struct Picker {
    kind: PickKind,
    scope: PickScope,
    query: String,
    results: Vec<usize>,
    cache_key: Option<(String, PickScope, u64, u64)>,
    focus_search: bool,
}

impl Picker {
    pub(super) fn new(kind: PickKind, has_recent: bool) -> Self {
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

    pub(super) fn refresh(&mut self, snap: &UiSnapshot<'_>) {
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
pub(super) fn pick_results<T>(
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

pub(super) struct PickerEntry<'a> {
    image: Option<&'a Path>,
    map: Option<&'a Path>,
    name: &'a str,
    subtitle: String,
}

pub(super) fn picker_entry<'a>(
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
                subtitle: track_subtitle(t, None),
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn picker_card(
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
    let rect = lift(ui, Id::new(("pick_lift", key)), resp, rect, 3.0, rounding);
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

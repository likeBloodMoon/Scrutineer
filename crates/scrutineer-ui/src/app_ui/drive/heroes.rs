//! Car and track hero cards with livery and layout strips.

use super::*;

impl ScrutineerUi {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn hero_row<F>(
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

    pub(super) fn car_block<F>(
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
            txt("drive-change-car"),
            txt("drive-choose-car"),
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
            strip_header(ui, p, txt("drive-livery"), current, car.skins.len());
            self.skin_strip(ui, p, motion, car, get_thumb);
        }
    }

    pub(super) fn skin_strip<F>(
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

    pub(super) fn track_block<F>(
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
        let subtitle = track.map(|t| track_subtitle(t, layout)).unwrap_or_default();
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
            txt("drive-change-track"),
            txt("drive-choose-track"),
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
                txt("drive-layout"),
                layout.map_or("", |l| l.name.as_str()),
                track.layouts.len(),
            );
            self.layout_strip(ui, p, track, layout, get_thumb);
        }
    }

    pub(super) fn layout_strip<F>(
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
                        let is_light = self.theme_mode == crate::ThemeMode::Light;
                        ui.painter().rect_filled(
                            rect,
                            rounding,
                            if is_light {
                                p.bg_surface
                            } else {
                                p.bg_elevated
                            },
                        );
                        if is_light {
                            ui.painter().rect_stroke(
                                rect,
                                rounding,
                                Stroke::new(1.0, p.border_subtle),
                                StrokeKind::Inside,
                            );
                        }
                        if let Some(tex) = layout.outline.as_deref().and_then(&mut *get_thumb) {
                            let tint = if is_light {
                                Color32::from_rgb(0x0B, 0x10, 0x1B)
                            } else {
                                p.text_primary
                            };
                            paint_fitted(ui.painter(), rect.shrink(6.0), &tex, tint);
                            if is_light {
                                paint_fitted(ui.painter(), rect.shrink(6.0), &tex, tint);
                            }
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
}

pub(super) fn hero_height(w: f32) -> f32 {
    (w * 9.0 / 16.0).round().min(320.0)
}

pub(super) fn car_subtitle(c: &Car) -> String {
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

pub(super) fn track_subtitle(t: &Track, layout: Option<&TrackLayout>) -> String {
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
        parts.push(txtf(
            "drive-layouts-n",
            &[("n", &t.layouts.len().to_string())],
        ));
    } else if let Some(n) = pits {
        parts.push(txtf("drive-pits-n", &[("n", &n.to_string())]));
    }
    parts.join(" · ")
}

/// Transparent-to-`bottom` vertical gradient with rounded bottom corners.
pub(super) fn paint_scrim(painter: &Painter, rect: Rect, bottom: Color32, radius: u8) {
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
pub(super) fn hero_card(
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
    let _ = motion;
    let rect = lift(ui, resp.id, resp, rect, 3.0, rounding);
    paint_living_image(
        ui,
        p,
        resp.id,
        rect,
        rounding,
        tex,
        resp.hovered() || resp.has_focus(),
    );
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

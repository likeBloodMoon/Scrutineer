//! Conditions card: time of day, weather and temperature.

use super::*;

impl ScrutineerUi {
    pub(super) fn conditions_card(&mut self, ui: &mut Ui, p: &Palette, snap: &UiSnapshot<'_>) {
        // The card takes on the colour of the sky at the chosen time.
        let minute = motion::glide(
            ui.ctx(),
            Id::new("drive_sky"),
            self.drive_form.time_of_day_min as f32,
            0.6,
        );
        let sky = sky_color(minute);
        card_with_glow(ui, p, txt("drive-conditions"), sky, |ui| {
            self.time_control(ui, p, snap.features);
            ui.add_space(Spacing::XL);
            self.weather_control(ui, p, snap);
            ui.add_space(Spacing::XL);
            self.temperature_control(ui, p, snap);
        });
    }

    pub(super) fn time_control(&mut self, ui: &mut Ui, p: &Palette, features: GameFeatures) {
        let (lo, hi) = if features.conditions_24h {
            (0, MINUTES_PER_DAY)
        } else {
            (TIME_MIN, TIME_MAX)
        };
        let t = self.drive_form.time_of_day_min;

        field_label(ui, p, txt("drive-time"));
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format_hm(t))
                    .font(FontId::new(TypeScale::DISPLAY, semibold_family()))
                    .color(p.text_primary),
            );
            ui.label(
                RichText::new(txt(period_key(t)))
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
        // The sun glides to presets and keyboard steps, but follows the pointer exactly.
        let shown = motion::glide(
            ui.ctx(),
            Id::new("drive_sun"),
            t.clamp(lo, hi) as f32,
            if resp.dragged() { 0.0 } else { 0.5 },
        );
        let sx = rect.left() + (shown - lo as f32) / (hi - lo) as f32 * rect.width();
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
        let glow = motion::glide(
            ui.ctx(),
            Id::new("drive_sun_glow"),
            if resp.hovered() || resp.dragged() {
                1.0
            } else {
                0.0
            },
            0.2,
        );
        painter.circle_filled(
            sun_at,
            14.0 + 6.0 * glow,
            body.gamma_multiply(0.18 + 0.17 * glow),
        );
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
                ("time-noon", 12 * 60),
                ("time-afternoon", 15 * 60 + 30),
                ("time-golden", 17 * 60 + 45),
                ("time-dusk", 19 * 60),
                ("time-night", 22 * 60),
            ] {
                if !(lo..=hi).contains(&minute) {
                    continue;
                }
                let label = format!("{}  {}", txt(key), format_hm(minute));
                if filter_chip(ui, p, &label, t == minute).clicked() {
                    self.drive_form.time_of_day_min = minute;
                }
            }
            if !features.conditions_24h {
                ui.label(
                    RichText::new(txt("drive-night-needs-csp"))
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
            }
        });
    }

    pub(super) fn weather_control(&mut self, ui: &mut Ui, p: &Palette, snap: &UiSnapshot<'_>) {
        let f = snap.features;
        field_label(ui, p, txt("drive-weather"));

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
                RichText::new(txt("drive-vanilla-weather"))
                    .font(TypeScale::caption())
                    .color(p.text_muted),
            );
            return;
        }

        if f.pure {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(txt("drive-weather-engine"))
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                let pure = self.drive_form.weather_controller.as_deref() == Some(PURE_CONTROLLER);
                if filter_chip(ui, p, txt("drive-engine-pure"), pure).clicked() {
                    self.drive_form.weather_controller = Some(PURE_CONTROLLER.into());
                }
                if filter_chip(ui, p, txt("drive-engine-csp"), !pure).clicked() {
                    self.drive_form.weather_controller = Some(CSP_BASE_CONTROLLER.into());
                }
                ui.label(
                    RichText::new(txt(if pure {
                        "drive-pure-hint"
                    } else {
                        "drive-csp-hint"
                    }))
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
                    RichText::new(txt(key))
                        .font(TypeScale::caption())
                        .color(p.text_secondary),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(Spacing::SM);
                    for kind in WEATHER_KINDS.iter().filter(|k| k.group == group) {
                        let tile = weather_tile(
                            ui,
                            p,
                            txt(kind.key),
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
                        txt(kind.key),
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
            txt("drive-less-weather").to_string()
        } else {
            let hidden = WEATHER_KINDS.iter().filter(|k| !k.common).count();
            format!("{}  (+{hidden})", txt("drive-more-weather"))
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
    pub(super) fn select_weather_kind(&mut self, kind: &WeatherKind, presets: &[WeatherPreset]) {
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

    pub(super) fn temperature_control(&mut self, ui: &mut Ui, p: &Palette, snap: &UiSnapshot<'_>) {
        let (lo, hi) = if snap.features.csp {
            (-15, 45)
        } else {
            (0, 40)
        };
        self.drive_form.ambient_c = self.drive_form.ambient_c.clamp(lo, hi);
        field_label(ui, p, txt("drive-temp"));
        ui.horizontal(|ui| {
            let air = &mut self.drive_form.ambient_c;
            ui.spacing_mut().item_spacing.x = Spacing::XS;
            ui.label(
                RichText::new(txt("drive-air"))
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
                        RichText::new(format!("{}  {road} °C", txt("drive-road")))
                            .font(FontId::new(TypeScale::BODY, semibold_family()))
                            .color(p.text_primary),
                    );
                });
        });
        ui.label(
            RichText::new(txt("drive-road-hint"))
                .font(TypeScale::caption())
                .color(p.text_muted),
        );
    }
}

/// Road temperature for the form's time, air temperature and weather preset.
pub(super) fn road_estimate(req: &DriveRequest, presets: &[WeatherPreset]) -> i32 {
    let coeff = presets
        .iter()
        .find(|w| w.id == req.weather)
        .map_or(1.0, |w| w.temperature_coeff);
    road_temperature(req.time_of_day_min, req.ambient_c as f32, coeff).round() as i32
}

pub(super) fn weather_name(req: &DriveRequest, presets: &[WeatherPreset]) -> String {
    if let Some(kind) = req.weather_type.and_then(weather_kind) {
        return txt(kind.key).to_string();
    }
    presets
        .iter()
        .find(|w| w.id == req.weather)
        .map_or_else(|| req.weather.clone(), |w| w.name.clone())
}

pub(super) fn format_hm(m: u32) -> String {
    format!("{:02}:{:02}", (m / 60) % 24, m % 60)
}

pub(super) fn period_key(m: u32) -> &'static str {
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
pub(super) fn snap_minutes(m: f32, lo: u32, hi: u32) -> u32 {
    let snapped = ((m / 15.0).round() * 15.0) as u32;
    snapped.clamp(lo, hi.min(MINUTES_PER_DAY - 15))
}

/// Approximate sky colour over the day, for the time bar.
pub(super) fn sky_color(minute: f32) -> Color32 {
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

/// Cold-to-hot gradient bar with a draggable knob for the air temperature.
pub(super) fn temperature_bar(
    ui: &mut Ui,
    p: &Palette,
    value: &mut i32,
    lo: i32,
    hi: i32,
    width: f32,
) {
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

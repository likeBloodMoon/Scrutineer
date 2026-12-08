//! Car and track detail panels.

use super::*;

impl ScrutineerUi {
    pub(super) fn show_car_detail<'a, F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'a>,
        get_thumb: &mut F,
        actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let Some(car_idx) = self.selected_car.filter(|&i| i < snap.cars.len()) else {
            let _ = empty_state(
                ui,
                p,
                "No car selected",
                "Pick a car from the library to inspect.",
                None,
            );
            return;
        };
        let car = &snap.cars[car_idx];
        let active_preview = car
            .skins
            .get(self.selected_skin)
            .and_then(|s| s.preview.as_deref())
            .or(car.preview.as_deref());
        let tex = active_preview.and_then(&mut *get_thumb);

        // 1. Hero image (shows selected skin) with subtle ambient livery aurora behind it
        let w = ui.available_width();
        let h = (w * 9.0 / 16.0).round();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        let aurora_color = active_preview
            .and_then(|lp| snap.thumb_accents.get(lp).copied())
            .unwrap_or(p.accent_fill);
        let aura_alpha = if self.theme_mode == ThemeMode::Dark {
            0.18
        } else {
            0.09
        };
        crate::motion::paint_ambient_aurora(
            ui,
            rect.expand2(Vec2::new(16.0, 20.0)),
            Id::new("detail_car_aurora"),
            aurora_color,
            aura_alpha,
        );
        paint_image_or_placeholder(
            ui,
            p,
            motion,
            Id::new(("hero_car", car_idx, self.selected_skin)),
            rect,
            CornerRadius::same(Radius::LG),
            tex.as_ref(),
        );

        // 2. Name, brand · class
        ui.add_space(Spacing::MD);
        ui.label(
            RichText::new(&car.name)
                .font(FontId::new(TypeScale::TITLE, semibold_family()))
                .color(p.text_primary),
        );
        ui.label(
            RichText::new(join_meta(&[&car.brand, &car.class]))
                .font(TypeScale::body())
                .color(p.text_secondary),
        );

        // 3. Primary "Drive" + secondary Favourite / Open folder + overflow "⋯" (Copy ID)
        ui.add_space(Spacing::MD);
        let is_fav = snap.favorite_cars.contains(&car.id);
        let copied = self.copied_until.is_some_and(|t| Instant::now() < t);
        ui.horizontal_wrapped(|ui| {
            if button(ui, p, ButtonVariant::Primary, txt("nav-drive"), true, false).clicked() {
                self.drive_form.car_id = car.id.clone();
                self.drive_form.skin_id = car
                    .skins
                    .get(self.selected_skin)
                    .map(|s| s.id.clone())
                    .unwrap_or_default();
                self.drive_form_seeded = true;
                self.section = Section::Drive;
            }
            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                if is_fav {
                    "★ Favourited"
                } else {
                    "☆ Favourite"
                },
                true,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::ToggleFavoriteCar(car.id.clone()));
            }
            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                txt("btn-open-folder"),
                true,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::OpenFolder(car.dir.clone()));
            }
            ui.menu_button(
                RichText::new(if copied { "✓" } else { "…" })
                    .font(FontId::new(TypeScale::BODY, semibold_family()))
                    .color(p.text_primary),
                |ui| {
                    if ui
                        .button(if copied { "Copied ID" } else { "Copy ID" })
                        .clicked()
                    {
                        actions.push(UiAction::CopyText(car.id.clone()));
                        self.copied_until = Some(Instant::now() + Duration::from_millis(1400));
                        ui.close_menu();
                    }
                    if ui.button("Disable car").clicked() {
                        actions.push(UiAction::SetModEnabled {
                            kind: ModKind::Car,
                            id: car.id.clone(),
                            enabled: false,
                        });
                        ui.close_menu();
                    }
                },
            );
        });

        // 4. Skins: wrapping grid, 3 per row, ~150 px thumbnails, first 6 then "Show all N"
        if !car.skins.is_empty() {
            ui.add_space(Spacing::LG);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Skins ({})", car.skins.len()))
                        .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                        .color(p.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("← / →")
                            .font(TypeScale::caption())
                            .color(p.text_muted),
                    );
                });
            });
            ui.add_space(Spacing::SM);

            let skin_count = car.skins.len();
            let visible_count = if self.show_all_skins {
                skin_count
            } else {
                skin_count.min(6)
            };
            let gap = Spacing::SM;
            let cols = 3usize;
            let avail_w = ui.available_width().max(240.0);
            let tile_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
            let img_h = (tile_w * 9.0 / 16.0).round();
            let max_label_chars = ((tile_w / 7.2) as usize).max(10);

            for row_start in (0..visible_count).step_by(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for offset in 0..cols {
                        let i = row_start + offset;
                        let Some(skin) = car.skins.get(i) else {
                            break;
                        };
                        let stex = skin.preview.as_deref().and_then(&mut *get_thumb);
                        let selected = self.selected_skin == i;
                        let tile_size = Vec2::new(tile_w, img_h + 24.0);
                        let (trect, tresp) = ui.allocate_exact_size(tile_size, Sense::click());

                        let bg = if selected {
                            p.accent_subtle
                        } else if tresp.hovered() {
                            p.bg_elevated
                        } else {
                            p.bg_canvas
                        };
                        ui.painter()
                            .rect_filled(trect, CornerRadius::same(Radius::MD), bg);

                        let img_rect = Rect::from_min_size(trect.min, Vec2::new(tile_w, img_h));
                        paint_image_or_placeholder(
                            ui,
                            p,
                            motion,
                            Id::new(("skin_t", car_idx, i)),
                            img_rect,
                            CornerRadius {
                                nw: Radius::MD,
                                ne: Radius::MD,
                                sw: 0,
                                se: 0,
                            },
                            stex.as_ref(),
                        );

                        ui.painter().text(
                            Pos2::new(trect.left() + 6.0, img_rect.bottom() + 5.0),
                            Align2::LEFT_TOP,
                            truncate_chars(&skin.name, max_label_chars),
                            TypeScale::caption(),
                            if selected {
                                p.text_primary
                            } else {
                                p.text_secondary
                            },
                        );

                        let stroke = if selected {
                            Stroke::new(1.5, p.focus_ring)
                        } else {
                            Stroke::new(1.0, p.border_subtle)
                        };
                        ui.painter().rect_stroke(
                            trect,
                            CornerRadius::same(Radius::MD),
                            stroke,
                            StrokeKind::Inside,
                        );
                        if tresp.on_hover_text(&skin.name).clicked() {
                            self.selected_skin = i;
                        }
                    }
                });
                ui.add_space(gap);
            }

            if skin_count > 6 {
                let toggle_label = if self.show_all_skins {
                    "Show fewer".to_string()
                } else {
                    format!("Show all {skin_count}")
                };
                if button(ui, p, ButtonVariant::Subtle, &toggle_label, true, false).clicked() {
                    self.show_all_skins = !self.show_all_skins;
                }
            }
        }

        // 5. Specs: 2-column grid in Inter with normalized units, hide empty rows, no monospace
        let specs: Vec<(&str, String)> = [
            ("Power", crate::specs::normalize_bhp(&car.specs.bhp)),
            ("Torque", crate::specs::normalize_torque(&car.specs.torque)),
            ("Weight", crate::specs::normalize_weight(&car.specs.weight)),
            (
                "Weight / power",
                crate::specs::normalize_pwratio(&car.specs.pwratio),
            ),
            (
                "Top speed",
                crate::specs::normalize_topspeed(&car.specs.topspeed),
            ),
            (
                "0–100",
                crate::specs::normalize_accel(&car.specs.acceleration),
            ),
        ]
        .into_iter()
        .filter_map(|(k, v)| v.map(|val| (k, val)))
        .collect();

        if !specs.is_empty() {
            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Specifications")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::XS);
            egui::Grid::new("ui_car_specs")
                .num_columns(2)
                .spacing(Vec2::new(Spacing::XL, Spacing::XS))
                .show(ui, |ui| {
                    for (label, val) in specs {
                        ui.label(
                            RichText::new(label)
                                .font(TypeScale::body())
                                .color(p.text_secondary),
                        );
                        ui.label(
                            RichText::new(val)
                                .font(FontId::new(TypeScale::BODY, semibold_family()))
                                .color(p.text_primary),
                        );
                        ui.end_row();
                    }
                });
        }

        // Interactive Dyno Chart (powerCurve / torqueCurve from ui_car.json)
        if car.power_curve.len() >= 2 || car.torque_curve.len() >= 2 {
            ui.add_space(Spacing::MD);
            crate::dyno::show_dyno_chart(
                ui,
                p,
                motion,
                &car.id,
                &car.power_curve,
                &car.torque_curve,
            );
        }

        // 6. Description clamped to 3 lines with "More"
        if !car.description.trim().is_empty() {
            ui.add_space(Spacing::LG);
            let cleaned = car
                .description
                .replace("<br/>", "\n")
                .replace("<br />", "\n")
                .replace("<br>", "\n");
            let text = cleaned.trim();
            let avail_w = ui.available_width();
            let full_galley = ui.painter().layout(
                text.to_string(),
                TypeScale::body(),
                p.text_secondary,
                avail_w,
            );
            let needs_clamp = full_galley.rows.len() > 3;

            if needs_clamp && !self.expand_description {
                let clamped = clamp_to_lines(text, &full_galley, 3);
                ui.label(
                    RichText::new(clamped)
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                if button(ui, p, ButtonVariant::Subtle, "More", true, false).clicked() {
                    self.expand_description = true;
                }
            } else {
                ui.label(
                    RichText::new(text)
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                if needs_clamp
                    && button(ui, p, ButtonVariant::Subtle, "Less", true, false).clicked()
                {
                    self.expand_description = false;
                }
            }
        }

        // 7. Folder path / author
        ui.add_space(Spacing::LG);
        if !car.author.is_empty() {
            ui.label(
                RichText::new(format!("Author: {}", car.author))
                    .font(TypeScale::caption())
                    .color(p.text_muted),
            );
        }
        ui.label(
            RichText::new(car.dir.to_string_lossy())
                .font(TypeScale::caption())
                .color(p.text_muted),
        );
    }

    pub(super) fn show_track_detail<'a, F>(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        motion: Motion,
        snap: &UiSnapshot<'a>,
        get_thumb: &mut F,
        actions: &mut Vec<UiAction>,
    ) where
        F: FnMut(&Path) -> Option<TextureHandle>,
    {
        let Some(track_idx) = self.selected_track.filter(|&i| i < snap.tracks.len()) else {
            let _ = empty_state(
                ui,
                p,
                "No track selected",
                "Pick a track from the library to inspect.",
                None,
            );
            return;
        };
        let track = &snap.tracks[track_idx];
        let active_layout = track.layouts.get(self.selected_layout);
        let active_preview = active_layout
            .and_then(|l| l.preview.as_deref())
            .or(track.preview.as_deref());
        let tex = active_preview.and_then(&mut *get_thumb);

        let w = ui.available_width();
        let h = (w * 9.0 / 16.0).round();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        paint_image_or_placeholder(
            ui,
            p,
            motion,
            Id::new(("hero_track", track_idx, self.selected_layout)),
            rect,
            CornerRadius::same(Radius::LG),
            tex.as_ref(),
        );

        ui.add_space(Spacing::MD);
        ui.label(
            RichText::new(&track.name)
                .font(FontId::new(TypeScale::TITLE, semibold_family()))
                .color(p.text_primary),
        );
        ui.label(
            RichText::new(join_meta(&[&track.country, &track.city]))
                .font(TypeScale::body())
                .color(p.text_secondary),
        );

        ui.add_space(Spacing::MD);
        let is_fav = snap.favorite_tracks.contains(&track.id);
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                p,
                ButtonVariant::Primary,
                txt("drive-here"),
                true,
                false,
            )
            .clicked()
            {
                self.drive_form.track_id = track.id.clone();
                self.drive_form.layout_id = active_layout.map(|l| l.id.clone());
                self.drive_form_seeded = true;
                self.section = Section::Drive;
            }
            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                if is_fav {
                    "★ Favourited"
                } else {
                    "☆ Favourite"
                },
                true,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::ToggleFavoriteTrack(track.id.clone()));
            }
            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                txt("btn-open-folder"),
                true,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::OpenFolder(track.dir.clone()));
            }
            ui.menu_button(
                RichText::new("…")
                    .font(FontId::new(TypeScale::BODY, semibold_family()))
                    .color(p.text_primary),
                |ui| {
                    if ui.button("Copy ID").clicked() {
                        actions.push(UiAction::CopyText(track.id.clone()));
                        self.copied_until = Some(Instant::now() + Duration::from_millis(1400));
                        ui.close_menu();
                    }
                    if ui.button("Disable track").clicked() {
                        actions.push(UiAction::SetModEnabled {
                            kind: ModKind::Track,
                            id: track.id.clone(),
                            enabled: false,
                        });
                        ui.close_menu();
                    }
                },
            );
        });

        // Layout picker: one tile per layout showing its track map (outline), 3 per row.
        if !track.layouts.is_empty() {
            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new(format!("Layouts ({})", track.layouts.len()))
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::SM);

            let gap = Spacing::SM;
            let cols = 3usize;
            let avail_w = ui.available_width().max(240.0);
            let tile_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
            let img_h = (tile_w * 0.62).round();
            let max_label_chars = ((tile_w / 7.2) as usize).max(10);
            let img_radius = CornerRadius {
                nw: Radius::MD,
                ne: Radius::MD,
                sw: 0,
                se: 0,
            };

            for row_start in (0..track.layouts.len()).step_by(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (i, layout) in track.layouts.iter().enumerate().skip(row_start).take(cols) {
                        let selected = self.selected_layout == i;
                        let (trect, tresp) =
                            ui.allocate_exact_size(Vec2::new(tile_w, img_h + 24.0), Sense::click());
                        let bg = if selected {
                            p.accent_subtle
                        } else if tresp.hovered() {
                            p.bg_elevated
                        } else {
                            p.bg_canvas
                        };
                        ui.painter()
                            .rect_filled(trect, CornerRadius::same(Radius::MD), bg);

                        let img_rect = Rect::from_min_size(trect.min, Vec2::new(tile_w, img_h));
                        let outline_tex = layout.outline.as_deref().and_then(&mut *get_thumb);
                        if let Some(t) = outline_tex.as_ref() {
                            let tint = if selected {
                                p.accent_text
                            } else {
                                p.text_primary
                            };
                            paint_outline(ui, p, img_rect, img_radius, t, tint, 8.0);
                        } else {
                            // No outline image: fall back to the layout's preview photo.
                            let ptex = layout.preview.as_deref().and_then(&mut *get_thumb);
                            paint_image_or_placeholder(
                                ui,
                                p,
                                motion,
                                Id::new(("layout_t", track_idx, i)),
                                img_rect,
                                img_radius,
                                ptex.as_ref(),
                            );
                        }

                        ui.painter().text(
                            Pos2::new(trect.left() + 6.0, img_rect.bottom() + 5.0),
                            Align2::LEFT_TOP,
                            truncate_chars(&layout.name, max_label_chars),
                            TypeScale::caption(),
                            if selected {
                                p.text_primary
                            } else {
                                p.text_secondary
                            },
                        );
                        let stroke = if selected {
                            Stroke::new(1.5, p.focus_ring)
                        } else {
                            Stroke::new(1.0, p.border_subtle)
                        };
                        ui.painter().rect_stroke(
                            trect,
                            CornerRadius::same(Radius::MD),
                            stroke,
                            StrokeKind::Inside,
                        );
                        if tresp.on_hover_text(&layout.name).clicked() {
                            self.selected_layout = i;
                        }
                    }
                });
                ui.add_space(gap);
            }
        }

        // Single-layout tracks get no layout tiles, so show their map (or a compact note).
        if track.layouts.is_empty() {
            let map_tex = track.outline.as_deref().and_then(&mut *get_thumb);
            ui.add_space(Spacing::MD);
            ui.label(
                RichText::new("Track map")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::SM);
            if let Some(map_tex) = map_tex {
                let w = ui.available_width();
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(w, (w * 0.45).round()), Sense::hover());
                let tint = if self.theme_mode == ThemeMode::Light {
                    Color32::from_rgb(0x0B, 0x10, 0x1B)
                } else {
                    p.text_primary
                };
                paint_outline(
                    ui,
                    p,
                    rect,
                    CornerRadius::same(Radius::LG),
                    &map_tex,
                    tint,
                    Spacing::LG,
                );
            } else {
                ui.label(
                    RichText::new("No track map available for this track.")
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
            }
        }

        let length_raw = active_layout
            .map(|l| l.length.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(track.length.as_str());
        let length_m = active_layout.and_then(|l| l.length_m).or(track.length_m);
        let length = format_track_length(length_raw, length_m);
        let length = length.as_str();
        let pitboxes = active_layout
            .map(|l| l.pitboxes.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(track.pitboxes.as_str());
        if !length.is_empty() || !pitboxes.is_empty() {
            ui.add_space(Spacing::MD);
            egui::Grid::new("ui_track_specs")
                .num_columns(2)
                .spacing(Vec2::new(Spacing::LG, Spacing::XS))
                .show(ui, |ui| {
                    if !length.is_empty() {
                        ui.label(
                            RichText::new("Length")
                                .font(TypeScale::body())
                                .color(p.text_secondary),
                        );
                        ui.label(
                            RichText::new(length)
                                .font(TypeScale::mono_body())
                                .color(p.text_primary),
                        );
                        ui.end_row();
                    }
                    if !pitboxes.is_empty() {
                        ui.label(
                            RichText::new("Pitboxes")
                                .font(TypeScale::body())
                                .color(p.text_secondary),
                        );
                        ui.label(
                            RichText::new(pitboxes)
                                .font(TypeScale::mono_body())
                                .color(p.text_primary),
                        );
                        ui.end_row();
                    }
                });
        }

        ui.add_space(Spacing::MD);
        ui.label(
            RichText::new(track.dir.to_string_lossy())
                .font(TypeScale::mono_caption())
                .color(p.text_muted),
        );
    }
}

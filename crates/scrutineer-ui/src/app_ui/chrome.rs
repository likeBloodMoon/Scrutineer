//! Overlays drawn above every page: command palette, shortcut help, warnings modal.

use super::*;
use crate::fonts::sanitize_for_display;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CmdHit {
    Rescan,
    ToggleTheme,
    Car(usize),
    Track(usize),
}

pub(super) fn rank_command_palette(query: &str, cars: &[Car], tracks: &[Track]) -> Vec<CmdHit> {
    let q = query.trim();
    if q.is_empty() {
        let mut out = vec![CmdHit::Rescan, CmdHit::ToggleTheme];
        out.extend((0..cars.len().min(8)).map(CmdHit::Car));
        out.extend((0..tracks.len().min(6)).map(CmdHit::Track));
        return out;
    }

    let mut engine = SearchEngine::new();
    // (hit, score, name_len, stable_order)
    let mut scored: Vec<(CmdHit, u32, usize, usize)> = Vec::new();
    let mut order = 0usize;

    let actions = [
        (
            CmdHit::Rescan,
            "Rescan library",
            "rescan",
            "action rescan library refresh reload",
        ),
        (
            CmdHit::ToggleTheme,
            "Toggle Dark / Light theme",
            "theme",
            "action toggle dark light theme appearance",
        ),
    ];
    for (hit, name, id, text) in actions {
        if let Some(s) = engine.score(q, name, id, text) {
            scored.push((hit, s, name.len(), order));
        }
        order += 1;
    }

    for (i, car) in cars.iter().enumerate() {
        if let Some(s) = engine.score(q, &car.name, &car.id, &car.search_text) {
            scored.push((CmdHit::Car(i), s, car.name.len(), order));
        }
        order += 1;
    }

    for (i, track) in tracks.iter().enumerate() {
        if let Some(s) = engine.score(q, &track.name, &track.id, &track.search_text) {
            scored.push((CmdHit::Track(i), s, track.name.len(), order));
        }
        order += 1;
    }

    scored.sort_unstable_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.3.cmp(&b.3))
    });
    scored.truncate(18);
    scored.into_iter().map(|(h, _, _, _)| h).collect()
}

fn parse_warning_folder(warning: &str, ac_dir: &Path) -> Option<PathBuf> {
    let (sub, rest) = if let Some(r) = warning.strip_prefix("car '") {
        ("cars", r)
    } else if let Some(r) = warning.strip_prefix("track '") {
        ("tracks", r)
    } else {
        return None;
    };
    let id = rest.split('\'').next()?;
    if id.is_empty() || id.contains("..") || id.contains('/') || id.contains('\\') {
        return None;
    }
    Some(ac_dir.join("content").join(sub).join(id))
}

fn draw_backdrop(ctx: &egui::Context, id: &str, dark: bool) -> bool {
    let screen = ctx.screen_rect();
    let alpha = if dark { 145 } else { 75 };
    let mut clicked = false;
    egui::Area::new(Id::new((id, "backdrop")))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(alpha));
            clicked = resp.clicked();
        });
    clicked
}

fn modal_frame(p: &Palette, dark: bool) -> egui::Frame {
    egui::Frame::NONE
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_strong))
        .corner_radius(CornerRadius::same(Radius::LG))
        .inner_margin(Margin::same(Spacing::LG as i8))
        .shadow(egui::Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 140 } else { 45 }),
        })
}

#[allow(clippy::too_many_arguments)]
fn show_centered_modal(
    ctx: &egui::Context,
    p: &Palette,
    dark: bool,
    id: &str,
    title: &str,
    width: f32,
    open: &mut bool,
    add_body: impl FnOnce(&mut Ui),
) {
    if draw_backdrop(ctx, id, dark) {
        *open = false;
        return;
    }
    let clamped_w = width.min((ctx.screen_rect().width() - 48.0).max(320.0));
    egui::Area::new(Id::new((id, "card")))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            modal_frame(p, dark).show(ui, |ui| {
                ui.set_width(clamped_w);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(title)
                            .font(FontId::new(TypeScale::TITLE, semibold_family()))
                            .color(p.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, p, ButtonVariant::Subtle, "×", true, false).clicked() {
                            *open = false;
                        }
                    });
                });
                ui.add_space(Spacing::SM);
                ui.separator();
                ui.add_space(Spacing::SM);
                add_body(ui);
            });
        });
}

impl ScrutineerUi {
    fn activate_cmd_hit(&mut self, ctx: &egui::Context, hit: &CmdHit, actions: &mut Vec<UiAction>) {
        match *hit {
            CmdHit::Rescan => actions.push(UiAction::Rescan),
            CmdHit::ToggleTheme => {
                self.theme_mode = match self.theme_mode {
                    ThemeMode::Dark => ThemeMode::Light,
                    ThemeMode::Light => ThemeMode::Dark,
                };
                apply_theme(ctx, self.theme_mode);
            }
            CmdHit::Car(i) => {
                self.section = Section::Library;
                self.library_tab = LibraryTab::Cars;
                self.selected_car = Some(i);
                self.selected_skin = 0;
            }
            CmdHit::Track(i) => {
                self.section = Section::Library;
                self.library_tab = LibraryTab::Tracks;
                self.selected_track = Some(i);
                self.selected_layout = 0;
            }
        }
        self.show_cmd_palette = false;
    }

    pub(super) fn show_overlays(
        &mut self,
        ctx: &egui::Context,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        let dark = self.theme_mode == ThemeMode::Dark;

        if self.show_cmd_palette {
            if draw_backdrop(ctx, "cmd_palette", dark) {
                self.show_cmd_palette = false;
                return;
            }

            // Recompute ranked hits when query changes.
            let q = self.cmd_query.trim().to_string();
            if self.cmd_cache_query.as_deref() != Some(q.as_str()) {
                self.cmd_hits = rank_command_palette(&q, snap.cars, snap.tracks);
                self.cmd_selected = 0;
                self.cmd_cache_query = Some(q);
            }
            if !self.cmd_hits.is_empty() && self.cmd_selected >= self.cmd_hits.len() {
                self.cmd_selected = 0;
            }

            // Keyboard navigation inside the palette (Up / Down / Enter).
            let mut moved_by_keys = false;
            if !self.cmd_hits.is_empty() {
                if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
                    self.cmd_selected = (self.cmd_selected + 1) % self.cmd_hits.len();
                    moved_by_keys = true;
                } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
                    self.cmd_selected =
                        (self.cmd_selected + self.cmd_hits.len() - 1) % self.cmd_hits.len();
                    moved_by_keys = true;
                } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
                    let hit = self.cmd_hits[self.cmd_selected].clone();
                    self.activate_cmd_hit(ctx, &hit, actions);
                    return;
                }
            }

            let palette_w = 540.0_f32.min((ctx.screen_rect().width() - 48.0).max(320.0));
            let mut activated: Option<CmdHit> = None;

            egui::Area::new(Id::new("cmd_palette_card"))
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 72.0))
                .show(ctx, |ui| {
                    modal_frame(p, dark).show(ui, |ui| {
                        ui.set_width(palette_w);
                        let id = Id::new("cmd_palette_input");
                        let changed = search_bar(
                            ui,
                            p,
                            id,
                            &mut self.cmd_query,
                            txt("cmd-palette-placeholder"),
                            palette_w,
                        );
                        if changed {
                            let new_q = self.cmd_query.trim().to_string();
                            self.cmd_hits = rank_command_palette(&new_q, snap.cars, snap.tracks);
                            self.cmd_selected = 0;
                            self.cmd_cache_query = Some(new_q);
                        }
                        ui.memory_mut(|m| m.request_focus(id));
                        ui.add_space(Spacing::SM);

                        if self.cmd_hits.is_empty() {
                            ui.add_space(Spacing::SM);
                            ui.label(
                                RichText::new("No matching cars, tracks, or actions.")
                                    .font(TypeScale::body())
                                    .color(p.text_muted),
                            );
                        } else {
                            ScrollArea::vertical()
                                .id_salt("cmd_palette_scroll")
                                .max_height(340.0)
                                .show(ui, |ui| {
                                    ui.set_width(palette_w);
                                    for (idx, hit) in self.cmd_hits.iter().enumerate() {
                                        let is_sel = idx == self.cmd_selected;
                                        let (kind_tag, title, detail) = match *hit {
                                            CmdHit::Rescan => (
                                                "Action",
                                                "Rescan library".to_string(),
                                                String::new(),
                                            ),
                                            CmdHit::ToggleTheme => (
                                                "Action",
                                                "Toggle Dark / Light theme".to_string(),
                                                String::new(),
                                            ),
                                            CmdHit::Car(i) => {
                                                let Some(car) = snap.cars.get(i) else {
                                                    continue;
                                                };
                                                let name = sanitize_for_display(&car.name);
                                                let brand = sanitize_for_display(&car.brand);
                                                ("Car", name, brand)
                                            }
                                            CmdHit::Track(i) => {
                                                let Some(track) = snap.tracks.get(i) else {
                                                    continue;
                                                };
                                                let name = sanitize_for_display(&track.name);
                                                let country = sanitize_for_display(&track.country);
                                                ("Track", name, country)
                                            }
                                        };

                                        let row_size = Vec2::new(palette_w, 34.0);
                                        let (rect, resp) =
                                            ui.allocate_exact_size(row_size, Sense::click());
                                        if moved_by_keys && is_sel {
                                            resp.scroll_to_me(Some(Align::Center));
                                        }
                                        if resp.hovered() {
                                            self.cmd_selected = idx;
                                        }
                                        let bg = if is_sel {
                                            p.accent_subtle
                                        } else if resp.hovered() {
                                            p.bg_elevated
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(Radius::MD),
                                            bg,
                                        );
                                        if is_sel {
                                            ui.painter().rect_stroke(
                                                rect,
                                                CornerRadius::same(Radius::MD),
                                                Stroke::new(1.0, p.focus_ring),
                                                StrokeKind::Inside,
                                            );
                                        }

                                        let tag_pos =
                                            Pos2::new(rect.left() + 10.0, rect.center().y);
                                        ui.painter().text(
                                            tag_pos,
                                            Align2::LEFT_CENTER,
                                            kind_tag,
                                            TypeScale::mono_caption(),
                                            if is_sel { p.accent_text } else { p.text_muted },
                                        );

                                        let title_pos =
                                            Pos2::new(rect.left() + 64.0, rect.center().y);
                                        let title_galley = ui.painter().layout_no_wrap(
                                            title,
                                            FontId::new(TypeScale::BODY, semibold_family()),
                                            p.text_primary,
                                        );
                                        let title_w = title_galley.size().x;
                                        let clip_rect = Rect::from_min_max(
                                            Pos2::new(rect.left() + 60.0, rect.top()),
                                            Pos2::new(rect.right() - 10.0, rect.bottom()),
                                        );
                                        let clipped = ui.painter().with_clip_rect(clip_rect);
                                        clipped.galley(
                                            Pos2::new(
                                                title_pos.x,
                                                title_pos.y - title_galley.size().y * 0.5,
                                            ),
                                            title_galley,
                                            p.text_primary,
                                        );
                                        if !detail.is_empty() {
                                            let detail_x = title_pos.x + title_w + 8.0;
                                            if detail_x < rect.right() - 32.0 {
                                                clipped.text(
                                                    Pos2::new(detail_x, rect.center().y),
                                                    Align2::LEFT_CENTER,
                                                    format!("· {detail}"),
                                                    TypeScale::caption(),
                                                    p.text_secondary,
                                                );
                                            }
                                        }

                                        if resp.clicked() {
                                            activated = Some(hit.clone());
                                        }
                                    }
                                });
                        }

                        ui.add_space(Spacing::XS);
                        ui.label(
                            RichText::new("↑↓ Navigate   ·   Enter Open   ·   Esc Close")
                                .font(TypeScale::caption())
                                .color(p.text_muted),
                        );
                    });
                });

            if let Some(hit) = activated {
                self.activate_cmd_hit(ctx, &hit, actions);
            }
        }

        if self.show_shortcuts {
            let mut open = self.show_shortcuts;
            show_centered_modal(
                ctx,
                p,
                dark,
                "shortcuts_modal",
                "Keyboard & Gamepad Shortcuts",
                460.0,
                &mut open,
                |ui| {
                    egui::Grid::new("shortcuts_grid")
                        .num_columns(2)
                        .spacing([24.0, 8.0])
                        .striped(true)
                        .show(ui, |ui| {
                            for (k, desc) in [
                                ("Enter", "Drive (launch session on Drive page)"),
                                ("Ctrl+K", "Open Command Palette"),
                                ("?", "Toggle this help overlay"),
                                ("F12", "Toggle Performance Debug HUD"),
                                ("1 – 6", "Switch Sidebar section"),
                                ("/", "Focus Library search"),
                                ("G", "Toggle Grid / List view"),
                                ("← / →", "Cycle skins or track layouts"),
                                ("Esc", "Close overlay / clear search"),
                                ("D-Pad / Stick", "Move gamepad focus"),
                                ("A / B", "Select / Back"),
                                ("LB / RB", "Previous / Next sidebar section"),
                            ] {
                                ui.label(
                                    RichText::new(k)
                                        .font(TypeScale::mono_body())
                                        .color(p.accent_text),
                                );
                                ui.label(
                                    RichText::new(desc)
                                        .font(TypeScale::body())
                                        .color(p.text_primary),
                                );
                                ui.end_row();
                            }
                        });
                },
            );
            self.show_shortcuts = open;
        }

        if self.show_warnings {
            let mut open = self.show_warnings;
            show_centered_modal(
                ctx,
                p,
                dark,
                "warnings_modal",
                "Metadata Warnings",
                600.0,
                &mut open,
                |ui| {
                    if snap.warnings.is_empty() {
                        ui.label(
                            RichText::new("No metadata warnings found.")
                                .font(TypeScale::body())
                                .color(p.text_secondary),
                        );
                    } else {
                        ScrollArea::vertical()
                            .id_salt("warnings_modal_scroll")
                            .max_height(340.0)
                            .show(ui, |ui| {
                                for w in snap.warnings {
                                    ui.horizontal(|ui| {
                                        let folder = snap
                                            .detected_ac_dir
                                            .and_then(|d| parse_warning_folder(w, d));
                                        let btn_w = if folder.is_some() { 104.0 } else { 0.0 };
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(
                                                (ui.available_width() - btn_w).max(160.0),
                                                24.0,
                                            ),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(format!("• {w}"))
                                                            .font(TypeScale::body())
                                                            .color(p.text_secondary),
                                                    )
                                                    .wrap(),
                                                );
                                            },
                                        );
                                        if let Some(path) = folder {
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if button(
                                                        ui,
                                                        p,
                                                        ButtonVariant::Secondary,
                                                        "Open folder",
                                                        true,
                                                        false,
                                                    )
                                                    .clicked()
                                                    {
                                                        actions.push(UiAction::OpenFolder(path));
                                                    }
                                                },
                                            );
                                        }
                                    });
                                    ui.add_space(Spacing::XS);
                                }
                            });
                    }
                },
            );
            self.show_warnings = open;
        }
    }
}

//! Overlays drawn above every page: command palette, shortcut help, toasts.

use super::*;

impl ScrutineerUi {
    pub(super) fn show_overlays(
        &mut self,
        ctx: &egui::Context,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        if self.show_cmd_palette {
            egui::Window::new("Command Palette")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 72.0))
                .default_width(540.0)
                .show(ctx, |ui| {
                    let id = Id::new("cmd_palette_input");
                    search_bar(
                        ui,
                        p,
                        id,
                        &mut self.cmd_query,
                        txt("cmd-palette-placeholder"),
                        500.0,
                    );
                    ui.memory_mut(|m| m.request_focus(id));
                    ui.add_space(Spacing::SM);

                    let q = self.cmd_query.trim().to_ascii_lowercase();
                    // Fuzzy-rank cars and tracks once per query change, not every frame.
                    if self.cmd_cache_query.as_deref() != Some(q.as_str()) {
                        self.cmd_car_hits = self
                            .search
                            .rank(&q, snap.cars.iter().map(|c| c.search_text.as_str()));
                        self.cmd_car_hits.truncate(10);
                        self.cmd_track_hits = self
                            .search
                            .rank(&q, snap.tracks.iter().map(|t| t.search_text.as_str()));
                        self.cmd_track_hits.truncate(6);
                        self.cmd_cache_query = Some(q.clone());
                    }
                    ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        // Quick actions
                        if (q.is_empty() || "rescan library".contains(&q))
                            && button(
                                ui,
                                p,
                                ButtonVariant::Subtle,
                                "Action · Rescan library",
                                true,
                                false,
                            )
                            .clicked()
                        {
                            actions.push(UiAction::Rescan);
                            self.show_cmd_palette = false;
                        }
                        if (q.is_empty() || "toggle theme dark light".contains(&q))
                            && button(
                                ui,
                                p,
                                ButtonVariant::Subtle,
                                "Action · Toggle Dark / Light theme",
                                true,
                                false,
                            )
                            .clicked()
                        {
                            self.theme_mode = match self.theme_mode {
                                ThemeMode::Dark => ThemeMode::Light,
                                ThemeMode::Light => ThemeMode::Dark,
                            };
                            apply_theme(ctx, self.theme_mode);
                            self.show_cmd_palette = false;
                        }
                        for &i in &self.cmd_car_hits {
                            let Some(car) = snap.cars.get(i) else {
                                continue;
                            };
                            let label = format!("Car · {} ({})", car.name, car.brand);
                            if button(ui, p, ButtonVariant::Subtle, &label, true, false).clicked() {
                                self.section = Section::Library;
                                self.library_tab = LibraryTab::Cars;
                                self.selected_car = Some(i);
                                self.selected_skin = 0;
                                self.show_cmd_palette = false;
                            }
                        }
                        for &i in &self.cmd_track_hits {
                            let Some(track) = snap.tracks.get(i) else {
                                continue;
                            };
                            let label = format!("Track · {}", track.name);
                            if button(ui, p, ButtonVariant::Subtle, &label, true, false).clicked() {
                                self.section = Section::Library;
                                self.library_tab = LibraryTab::Tracks;
                                self.selected_track = Some(i);
                                self.selected_layout = 0;
                                self.show_cmd_palette = false;
                            }
                        }
                    });
                });
        }

        if self.show_shortcuts {
            egui::Window::new("Keyboard & Gamepad Shortcuts")
                .open(&mut self.show_shortcuts)
                .resizable(false)
                .default_width(440.0)
                .show(ctx, |ui| {
                    egui::Grid::new("shortcuts_grid")
                        .num_columns(2)
                        .striped(true)
                        .show(ui, |ui| {
                            for (k, desc) in [
                                ("Ctrl+K", "Open Command Palette"),
                                ("?", "Toggle this help overlay"),
                                ("F12", "Toggle Performance Debug HUD"),
                                ("1 – 6", "Switch Sidebar section"),
                                ("/", "Focus Library search"),
                                ("G", "Toggle Grid / List view"),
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
                });
        }

        if self.show_warnings {
            egui::Window::new("Metadata Warnings")
                .open(&mut self.show_warnings)
                .default_size([560.0, 320.0])
                .show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| {
                        for w in snap.warnings {
                            ui.label(
                                RichText::new(format!("• {w}"))
                                    .font(TypeScale::body())
                                    .color(p.text_secondary),
                            );
                        }
                    });
                });
        }
    }
}

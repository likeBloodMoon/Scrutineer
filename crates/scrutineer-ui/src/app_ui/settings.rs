//! Settings cockpit: General · Video & Audio · Controls & FFB · CSP Modules.

use super::*;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    General,
    VideoAudio,
    ControlsFfb,
    CspModules,
}

impl ScrutineerUi {
    pub(super) fn show_settings(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        self.last_visible_items = 0;

        // Top tab bar (Level 2)
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(txt("nav-settings"))
                    .font(FontId::new(TypeScale::TITLE, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::MD);
            for (tab, label) in [
                (SettingsTab::General, "General"),
                (SettingsTab::VideoAudio, "Video & Audio"),
                (SettingsTab::ControlsFfb, "Controls & FFB"),
                (SettingsTab::CspModules, "CSP Modules"),
            ] {
                if filter_chip(ui, p, label, self.settings_tab == tab).clicked() {
                    self.settings_tab = tab;
                }
            }
        });
        ui.add_space(Spacing::MD);

        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.set_max_width(760.0);
                match self.settings_tab {
                    SettingsTab::General => self.show_settings_general(ui, ctx, p, snap, actions),
                    SettingsTab::VideoAudio => self.show_settings_video_audio(ui, p, snap, actions),
                    SettingsTab::ControlsFfb => {
                        self.show_settings_controls_ffb(ui, p, snap, actions)
                    }
                    SettingsTab::CspModules => self.show_settings_csp(ui, p, snap, actions),
                }
            });
    }

    fn show_settings_general(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        settings_card(ui, p, "Assetto Corsa Folder", |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.settings_path_input).desired_width(420.0),
                );
                if button(ui, p, ButtonVariant::Primary, "Save & Rescan", true, false).clicked() {
                    actions.push(UiAction::SetAcPath(self.settings_path_input.clone()));
                }
            });
            if let Some(err) = snap.path_error {
                ui.add_space(Spacing::XS);
                callout(
                    ui,
                    p,
                    StatusKind::Error,
                    txt("err-invalid-folder-title"),
                    txt(err),
                );
            }
        });
        ui.add_space(Spacing::MD);

        settings_card(ui, p, "Appearance", |ui| {
            ui.horizontal(|ui| {
                if filter_chip(ui, p, "Dark", self.theme_mode == ThemeMode::Dark).clicked() {
                    self.theme_mode = ThemeMode::Dark;
                    apply_theme(ctx, self.theme_mode);
                }
                if filter_chip(ui, p, "Light", self.theme_mode == ThemeMode::Light).clicked() {
                    self.theme_mode = ThemeMode::Light;
                    apply_theme(ctx, self.theme_mode);
                }
            });
            ui.add_space(Spacing::SM);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("UI Scale:")
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                for &(label, s) in &[("75%", 0.75), ("100%", 1.0), ("150%", 1.5), ("200%", 2.0)] {
                    if filter_chip(ui, p, label, (self.ui_scale - s).abs() < 0.01).clicked() {
                        self.ui_scale = s;
                    }
                }
            });
            ui.add_space(Spacing::XS);
            ui.checkbox(&mut self.reduce_motion, "Reduce motion");
        });
        ui.add_space(Spacing::MD);

        settings_card(ui, p, "Storage & Caches", |ui| {
            ui.label(
                RichText::new(
                    "Clears the SQLite scan cache, disk thumbnails, and cached online server list, then rescans.",
                )
                .font(TypeScale::caption())
                .color(p.text_secondary),
            );
            ui.add_space(Spacing::SM);
            if button(
                ui,
                p,
                ButtonVariant::Secondary,
                "Clear caches & rescan",
                true,
                false,
            )
            .clicked()
            {
                actions.push(UiAction::ClearCaches);
            }
        });
    }

    fn show_settings_video_audio(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        if snap.detected_docs_dir.is_none() {
            callout(
                ui,
                p,
                StatusKind::Warning,
                "AC Documents folder not detected",
                "Run Assetto Corsa once so Documents/Assetto Corsa/cfg is created.",
            );
            return;
        }

        let mut dirty = false;
        settings_card(ui, p, "Display & Post-Processing (cfg/video.ini)", |ui| {
            let v = &mut self.ac_settings.video_audio;
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Resolution:")
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                for &(w, h) in &[
                    (1280u32, 800u32),
                    (1920, 1080),
                    (2560, 1440),
                    (3440, 1440),
                    (3840, 2160),
                ] {
                    if filter_chip(ui, p, &format!("{w}×{h}"), v.width == w && v.height == h)
                        .clicked()
                    {
                        v.width = w;
                        v.height = h;
                        dirty = true;
                    }
                }
            });
            ui.add_space(Spacing::SM);
            ui.horizontal_wrapped(|ui| {
                if filter_chip(ui, p, "Fullscreen", v.fullscreen).clicked() {
                    v.fullscreen = !v.fullscreen;
                    dirty = true;
                }
                if filter_chip(ui, p, "VSync", v.vsync).clicked() {
                    v.vsync = !v.vsync;
                    dirty = true;
                }
                if filter_chip(ui, p, "Post-Processing", v.pp_enabled).clicked() {
                    v.pp_enabled = !v.pp_enabled;
                    dirty = true;
                }
            });
            ui.add_space(Spacing::SM);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("MSAA:")
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                for aa in [0u32, 2, 4, 8] {
                    let lbl = if aa == 0 {
                        "Off".into()
                    } else {
                        format!("{aa}×")
                    };
                    if filter_chip(ui, p, &lbl, v.aa_samples == aa).clicked() {
                        v.aa_samples = aa;
                        dirty = true;
                    }
                }
                ui.add_space(Spacing::MD);
                ui.label(
                    RichText::new("Anisotropic:")
                        .font(TypeScale::body())
                        .color(p.text_secondary),
                );
                for af in [0u32, 4, 8, 16] {
                    let lbl = if af == 0 {
                        "Off".into()
                    } else {
                        format!("{af}×")
                    };
                    if filter_chip(ui, p, &lbl, v.anisotropic == af).clicked() {
                        v.anisotropic = af;
                        dirty = true;
                    }
                }
            });
            if !self.ac_settings.pp_filters.is_empty() {
                ui.add_space(Spacing::SM);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("PP Filter:")
                            .font(TypeScale::body())
                            .color(p.text_secondary),
                    );
                    egui::ComboBox::from_id_salt("settings_pp_filter")
                        .width(220.0)
                        .selected_text(&v.pp_filter)
                        .show_ui(ui, |ui| {
                            for f in &self.ac_settings.pp_filters {
                                if ui.selectable_label(v.pp_filter == *f, f).clicked() {
                                    v.pp_filter = f.clone();
                                    dirty = true;
                                }
                            }
                        });
                });
            }
        });
        ui.add_space(Spacing::MD);

        settings_card(ui, p, "Audio Mix (cfg/audio.ini)", |ui| {
            let v = &mut self.ac_settings.video_audio;
            for (lbl, val) in [
                ("Master", &mut v.master_vol),
                ("Engine", &mut v.engine_vol),
                ("Tyres", &mut v.tyres_vol),
                ("Opponents", &mut v.opponents_vol),
            ] {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(110.0, 22.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new(lbl)
                                    .font(TypeScale::body())
                                    .color(p.text_secondary),
                            );
                        },
                    );
                    if ui
                        .add(
                            egui::Slider::new(val, 0.0..=1.0)
                                .custom_formatter(|n, _| format!("{:.0}%", n * 100.0)),
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                });
            }
        });

        if dirty {
            actions.push(UiAction::SaveVideoAudio(
                self.ac_settings.video_audio.clone(),
            ));
        }
    }

    fn show_settings_controls_ffb(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        settings_card(ui, p, "Launcher Gamepad Navigation", |ui| {
            ui.checkbox(
                &mut self.gamepad_enabled,
                "Enable native gamepad navigation (disable if using Steam Input)",
            );
            let gp = if !self.gamepad_enabled {
                "Native gamepad polling disabled".into()
            } else {
                self.gamepad
                    .connected_name()
                    .unwrap_or_else(|| "No controller connected".into())
            };
            ui.label(
                RichText::new(gp)
                    .font(TypeScale::body())
                    .color(p.text_secondary),
            );
        });
        ui.add_space(Spacing::MD);

        if snap.detected_docs_dir.is_none() {
            return;
        }
        let mut dirty = false;
        settings_card(ui, p, "Force Feedback (cfg/controls.ini)", |ui| {
            let f = &mut self.ac_settings.ffb;
            for (lbl, val, range) in [
                ("Overall Gain", &mut f.gain, 0.1..=2.0),
                ("Filter", &mut f.filter, 0.0..=1.0),
                ("Kerb Effects", &mut f.kerb_gain, 0.0..=1.0),
                ("Road Effects", &mut f.road_gain, 0.0..=1.0),
                ("Slip Effects", &mut f.slip_gain, 0.0..=1.0),
                ("ABS Effects", &mut f.abs_gain, 0.0..=1.0),
            ] {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(120.0, 22.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new(lbl)
                                    .font(TypeScale::body())
                                    .color(p.text_secondary),
                            );
                        },
                    );
                    if ui
                        .add(
                            egui::Slider::new(val, range)
                                .custom_formatter(|n, _| format!("{:.0}%", n * 100.0)),
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                });
            }
        });
        if dirty {
            actions.push(UiAction::SaveFfb(self.ac_settings.ffb.clone()));
        }
    }

    fn show_settings_csp(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        _snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        if self.ac_settings.csp_modules.is_empty() {
            let _ = empty_state(
                ui,
                p,
                "Custom Shaders Patch not detected",
                "Install CSP into your Assetto Corsa folder to manage Weather FX, Rain FX, Neck FX, and Extra FX here.",
                None,
            );
            return;
        }

        if let Some(ver) = &self.ac_settings.csp_version {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Custom Shaders Patch {ver}"))
                        .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                        .color(p.text_primary),
                );
                status_badge(ui, p, StatusKind::Success, "Installed");
            });
            ui.add_space(Spacing::MD);
        }

        for m in &mut self.ac_settings.csp_modules {
            egui::Frame::NONE
                .fill(p.bg_surface)
                .stroke(Stroke::new(
                    1.0,
                    if m.enabled {
                        p.border_strong
                    } else {
                        p.border_subtle
                    },
                ))
                .corner_radius(CornerRadius::same(Radius::LG))
                .inner_margin(Margin::symmetric(Spacing::MD as i8, Spacing::SM as i8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(m.name)
                                        .font(FontId::new(TypeScale::BODY, semibold_family()))
                                        .color(p.text_primary),
                                );
                                if m.enabled {
                                    status_badge(ui, p, StatusKind::Success, "Active");
                                } else {
                                    status_badge(ui, p, StatusKind::Info, "Off");
                                }
                            });
                            ui.label(
                                RichText::new(m.summary)
                                    .font(TypeScale::caption())
                                    .color(p.text_secondary),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let label = if m.enabled { "Disable" } else { "Enable" };
                            let variant = if m.enabled {
                                ButtonVariant::Secondary
                            } else {
                                ButtonVariant::Primary
                            };
                            if button(ui, p, variant, label, true, false).clicked() {
                                m.enabled = !m.enabled;
                                actions.push(UiAction::SaveCspModule {
                                    file: m.file.to_string(),
                                    enabled: m.enabled,
                                });
                            }
                        });
                    });
                });
            ui.add_space(Spacing::XS);
        }
    }
}

fn settings_card(ui: &mut Ui, p: &Palette, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(CornerRadius::same(Radius::LG))
        .inner_margin(Margin::same(Spacing::LG as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::SM);
            body(ui);
        });
}

//! Settings cockpit: General · Video & Audio · Controls & FFB · CSP Modules.

use scrutineer_launch::{CspControl, CspModuleSchema};

use super::*;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    General,
    VideoAudio,
    ControlsFfb,
    CspModules,
}

#[derive(Default)]
pub(super) struct SettingsUiState {
    pub csp_search: String,
    pub csp_selected_file: Option<String>,
    pub confirm_clear_caches: bool,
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
            segmented_tabs(
                ui,
                p,
                &[
                    (SettingsTab::General, "General"),
                    (SettingsTab::VideoAudio, "Video & Audio"),
                    (SettingsTab::ControlsFfb, "Controls & FFB"),
                    (SettingsTab::CspModules, "Custom Shaders Patch"),
                ],
                &mut self.settings_tab,
            );
            if self.settings_tab == SettingsTab::CspModules
                && let Some(ver) = &self.ac_settings.csp_version
            {
                ui.add_space(Spacing::SM);
                status_badge(ui, p, StatusKind::Success, &format!("CSP {ver}"));
            }
        });
        ui.add_space(Spacing::MD);

        if self.settings_tab == SettingsTab::CspModules {
            self.show_settings_csp(ui, p, snap, actions);
            return;
        }

        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                ui.set_max_width(780.0);
                match self.settings_tab {
                    SettingsTab::General => self.show_settings_general(ui, ctx, p, snap, actions),
                    SettingsTab::VideoAudio => self.show_settings_video_audio(ui, p, snap, actions),
                    SettingsTab::ControlsFfb => {
                        self.show_settings_controls_ffb(ui, p, snap, actions)
                    }
                    SettingsTab::CspModules => unreachable!(),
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
            ui.horizontal_wrapped(|ui| {
                let input_w = (ui.available_width() - 230.0).clamp(220.0, 420.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.settings_path_input)
                        .desired_width(input_w),
                );
                if button(ui, p, ButtonVariant::Secondary, "Browse…", true, false).clicked() {
                    actions.push(UiAction::BrowseAcPath);
                }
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
            ui.add_space(Spacing::SM);
            ui.horizontal(|ui| {
                toggle_switch(ui, p, &mut self.reduce_motion);
                ui.label(
                    RichText::new("Reduce motion")
                        .font(TypeScale::body())
                        .color(p.text_primary),
                );
            });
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
            if self.settings_ui.confirm_clear_caches {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Clear thumbnail & scan caches and rescan now?")
                            .font(TypeScale::body())
                            .color(p.status_warning),
                    );
                    if button(
                        ui,
                        p,
                        ButtonVariant::Destructive,
                        "Yes, clear & rescan",
                        true,
                        false,
                    )
                    .clicked()
                    {
                        self.settings_ui.confirm_clear_caches = false;
                        actions.push(UiAction::ClearCaches);
                    }
                    if button(ui, p, ButtonVariant::Secondary, "Cancel", true, false).clicked() {
                        self.settings_ui.confirm_clear_caches = false;
                    }
                });
            } else if button(
                ui,
                p,
                ButtonVariant::Secondary,
                "Clear caches & rescan",
                true,
                false,
            )
            .clicked()
            {
                self.settings_ui.confirm_clear_caches = true;
            }
        });
        ui.add_space(Spacing::MD);

        settings_card(ui, p, "Updates & About", |ui| {
            let current = env!("CARGO_PKG_VERSION");
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("Scrutineer v{current}"))
                        .font(FontId::new(TypeScale::BODY, semibold_family()))
                        .color(p.text_primary),
                );
                match snap.update_status {
                    UpdateStatus::Idle => {}
                    UpdateStatus::Checking => {
                        status_badge(ui, p, StatusKind::Info, "Checking…");
                    }
                    UpdateStatus::UpToDate => {
                        status_badge(ui, p, StatusKind::Success, "Up to date");
                    }
                    UpdateStatus::Available { version, .. } => {
                        status_badge(ui, p, StatusKind::Warning, &format!("v{version} available"));
                    }
                    UpdateStatus::Error(_) => {
                        status_badge(ui, p, StatusKind::Warning, "Check failed");
                    }
                }
            });
            if let UpdateStatus::Error(msg) = snap.update_status {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(msg)
                        .font(TypeScale::caption())
                        .color(p.text_muted),
                );
            }
            ui.add_space(Spacing::SM);
            ui.horizontal_wrapped(|ui| {
                let checking = matches!(snap.update_status, UpdateStatus::Checking);
                if button(
                    ui,
                    p,
                    ButtonVariant::Secondary,
                    if checking {
                        "Checking…"
                    } else {
                        "Check for updates"
                    },
                    !checking,
                    false,
                )
                .clicked()
                {
                    actions.push(UiAction::CheckForUpdates);
                }
                if let UpdateStatus::Available { version, url } = snap.update_status
                    && button(
                        ui,
                        p,
                        ButtonVariant::Primary,
                        &format!("Download v{version} ↗"),
                        true,
                        false,
                    )
                    .clicked()
                {
                    actions.push(UiAction::OpenUrl(url.clone()));
                }
            });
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
                    aligned_label(ui, p, 120.0, lbl);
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
                ui.add_space(2.0);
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
            ui.horizontal(|ui| {
                toggle_switch(ui, p, &mut self.gamepad_enabled);
                ui.label(
                    RichText::new(
                        "Enable native gamepad navigation (disable if using Steam Input)",
                    )
                    .font(TypeScale::body())
                    .color(p.text_primary),
                );
            });
            ui.add_space(4.0);
            let gp = if !self.gamepad_enabled {
                "Native gamepad polling disabled".into()
            } else {
                self.gamepad
                    .connected_name()
                    .unwrap_or_else(|| "No controller connected".into())
            };
            ui.label(
                RichText::new(gp)
                    .font(TypeScale::caption())
                    .color(p.text_muted),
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
                    aligned_label(ui, p, 128.0, lbl);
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
                ui.add_space(2.0);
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
                "Install CSP into your Assetto Corsa folder to configure Weather FX, Rain FX, Extra FX, Graphics Adjustments, Neck FX, and all CSP extensions here.",
                None,
            );
            return;
        }

        // Ensure a valid module is selected (default to Weather FX or first module).
        if self
            .settings_ui
            .csp_selected_file
            .as_deref()
            .is_none_or(|f| !self.ac_settings.csp_modules.iter().any(|m| m.file == f))
        {
            self.settings_ui.csp_selected_file = self
                .ac_settings
                .csp_modules
                .iter()
                .find(|m| m.file == "weather_fx.ini")
                .or_else(|| self.ac_settings.csp_modules.first())
                .map(|m| m.file.clone());
        }

        let query = self.settings_ui.csp_search.trim().to_ascii_lowercase();
        let avail = ui.available_size();
        let left_w = 272.0f32.min((avail.x * 0.30).max(220.0));
        let gap = Spacing::MD;
        let right_w = (avail.x - left_w - gap).max(320.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            // Left pane: searchable, category-grouped CSP module list.
            // Wrap in `ui.vertical` so `Frame::show` inside `horizontal_top` stacks vertically!
            ui.vertical(|ui| {
                ui.set_width(left_w);
                ui.set_max_width(left_w);
                egui::Frame::NONE
                    .fill(p.bg_surface)
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .corner_radius(CornerRadius::same(Radius::LG))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        let inner_w = (left_w - 20.0).max(160.0);
                        ui.set_width(inner_w);
                        ui.set_max_width(inner_w);
                        ui.set_min_height((avail.y - 20.0).max(200.0));
                        ui.set_max_height((avail.y - 20.0).max(200.0));

                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings_ui.csp_search)
                                .desired_width(inner_w)
                                .hint_text("Search modules & settings…"),
                        );
                        ui.add_space(6.0);

                        let total = self.ac_settings.csp_modules.len();
                        let active_n = self
                            .ac_settings
                            .csp_modules
                            .iter()
                            .filter(|m| m.enabled)
                            .count();
                        ui.label(
                            RichText::new(format!("{total} modules · {active_n} active"))
                                .font(TypeScale::caption())
                                .color(p.text_muted),
                        );
                        ui.add_space(Spacing::SM);

                        ScrollArea::vertical()
                            .id_salt("csp_module_list")
                            .auto_shrink([false; 2])
                            .show(ui, |ui| {
                                let mut last_cat = String::new();
                                let mut any_shown = false;
                                for m in &self.ac_settings.csp_modules {
                                    if !query.is_empty() && !module_matches(m, &query) {
                                        continue;
                                    }
                                    any_shown = true;
                                    if m.category != last_cat {
                                        if !last_cat.is_empty() {
                                            ui.add_space(Spacing::SM);
                                        }
                                        last_cat = m.category.clone();
                                        ui.label(
                                            RichText::new(m.category.to_ascii_uppercase())
                                                .font(FontId::new(10.5, semibold_family()))
                                                .color(p.text_muted),
                                        );
                                        ui.add_space(3.0);
                                    }

                                    let selected = self.settings_ui.csp_selected_file.as_deref()
                                        == Some(m.file.as_str());
                                    let mod_count = m.modified_count();
                                    let row_h = if m.short_description.is_empty() {
                                        32.0
                                    } else {
                                        44.0
                                    };
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), row_h),
                                        Sense::click(),
                                    );
                                    let bg = if selected {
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
                                    if selected {
                                        ui.painter().rect_stroke(
                                            rect,
                                            CornerRadius::same(Radius::MD),
                                            Stroke::new(1.0, p.focus_ring),
                                            StrokeKind::Inside,
                                        );
                                    }

                                    // Status dot
                                    let dot_pos = Pos2::new(rect.left() + 12.0, rect.center().y);
                                    if m.enabled {
                                        ui.painter().circle_filled(dot_pos, 3.5, p.status_success);
                                    } else {
                                        ui.painter().circle_stroke(
                                            dot_pos,
                                            3.5,
                                            Stroke::new(1.2, p.text_muted),
                                        );
                                    }

                                    let badge_w = if mod_count > 0 { 26.0 } else { 0.0 };
                                    let text_rect = Rect::from_min_max(
                                        Pos2::new(rect.left() + 24.0, rect.top() + 5.0),
                                        Pos2::new(
                                            rect.right() - 8.0 - badge_w,
                                            rect.bottom() - 4.0,
                                        ),
                                    );
                                    let mut tui = ui.new_child(
                                        egui::UiBuilder::new()
                                            .max_rect(text_rect)
                                            .layout(Layout::top_down(Align::LEFT)),
                                    );
                                    tui.set_clip_rect(text_rect.intersect(ui.clip_rect()));
                                    tui.spacing_mut().item_spacing.y = 1.0;
                                    tui.add(
                                        egui::Label::new(
                                            RichText::new(&m.name)
                                                .font(FontId::new(
                                                    TypeScale::BODY,
                                                    if selected {
                                                        semibold_family()
                                                    } else {
                                                        egui::FontFamily::Proportional
                                                    },
                                                ))
                                                .color(if m.enabled || selected {
                                                    p.text_primary
                                                } else {
                                                    p.text_secondary
                                                }),
                                        )
                                        .truncate(),
                                    );
                                    if !m.short_description.is_empty() {
                                        tui.add(
                                            egui::Label::new(
                                                RichText::new(&m.short_description)
                                                    .font(TypeScale::caption())
                                                    .color(p.text_muted),
                                            )
                                            .truncate(),
                                        );
                                    }

                                    if mod_count > 0 {
                                        let bpos = Pos2::new(rect.right() - 16.0, rect.center().y);
                                        ui.painter().circle_filled(bpos, 9.0, p.accent_subtle);
                                        ui.painter().text(
                                            bpos,
                                            Align2::CENTER_CENTER,
                                            mod_count.to_string(),
                                            FontId::new(10.0, semibold_family()),
                                            p.accent_text,
                                        );
                                    }

                                    if resp.clicked() {
                                        self.settings_ui.csp_selected_file = Some(m.file.clone());
                                    }
                                    ui.add_space(2.0);
                                }
                                if !any_shown {
                                    ui.label(
                                        RichText::new("No matching CSP modules")
                                            .font(TypeScale::caption())
                                            .color(p.text_muted),
                                    );
                                }
                            });
                    });
            });

            // Right pane: full inspector & editor for the selected CSP module
            ui.vertical(|ui| {
                ui.set_width(right_w);
                ui.set_min_height(avail.y);

                let Some(sel_file) = self.settings_ui.csp_selected_file.clone() else {
                    return;
                };
                let Some(m) = self
                    .ac_settings
                    .csp_modules
                    .iter_mut()
                    .find(|m| m.file == sel_file)
                else {
                    return;
                };

                ScrollArea::vertical()
                    .id_salt(("csp_module_editor", &sel_file))
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        // Module header card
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
                            .inner_margin(Margin::same(Spacing::LG as i8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                RichText::new(&m.name)
                                                    .font(FontId::new(
                                                        TypeScale::TITLE,
                                                        semibold_family(),
                                                    ))
                                                    .color(p.text_primary),
                                            );
                                            if m.has_enabled_toggle {
                                                if m.enabled {
                                                    status_badge(
                                                        ui,
                                                        p,
                                                        StatusKind::Success,
                                                        "Active",
                                                    );
                                                } else {
                                                    status_badge(ui, p, StatusKind::Info, "Off");
                                                }
                                            }
                                        });
                                        ui.label(
                                            RichText::new(format!("{} · {}", m.category, m.file))
                                                .font(TypeScale::mono_caption())
                                                .color(p.text_muted),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if m.has_enabled_toggle {
                                            let label =
                                                if m.enabled { "Disable" } else { "Enable" };
                                            let variant = if m.enabled {
                                                ButtonVariant::Secondary
                                            } else {
                                                ButtonVariant::Primary
                                            };
                                            if button(ui, p, variant, label, true, false).clicked()
                                            {
                                                m.enabled = !m.enabled;
                                                actions.push(UiAction::SaveCspSetting {
                                                    file: m.file.clone(),
                                                    section: "BASIC".into(),
                                                    key: "ENABLED".into(),
                                                    value: if m.enabled { "1" } else { "0" }.into(),
                                                });
                                            }
                                        }
                                        if m.modified_count() > 0
                                            && button(
                                                ui,
                                                p,
                                                ButtonVariant::Subtle,
                                                "Reset defaults",
                                                true,
                                                false,
                                            )
                                            .clicked()
                                        {
                                            if m.has_enabled_toggle
                                                && m.enabled != m.default_enabled
                                            {
                                                m.enabled = m.default_enabled;
                                                actions.push(UiAction::SaveCspSetting {
                                                    file: m.file.clone(),
                                                    section: "BASIC".into(),
                                                    key: "ENABLED".into(),
                                                    value: if m.enabled { "1" } else { "0" }.into(),
                                                });
                                            }
                                            for sec in &mut m.sections {
                                                for item in &mut sec.items {
                                                    if item.is_modified() {
                                                        item.value = item.default_value.clone();
                                                        actions.push(UiAction::SaveCspSetting {
                                                            file: m.file.clone(),
                                                            section: item.section.clone(),
                                                            key: item.key.clone(),
                                                            value: item.value.clone(),
                                                        });
                                                    }
                                                }
                                            }
                                        }
                                    });
                                });

                                if !m.description.is_empty() {
                                    ui.add_space(Spacing::SM);
                                    ui.label(
                                        RichText::new(&m.description)
                                            .font(TypeScale::body())
                                            .color(p.text_secondary),
                                    );
                                }
                            });

                        ui.add_space(Spacing::MD);

                        if m.sections.is_empty() {
                            callout(
                                ui,
                                p,
                                StatusKind::Info,
                                "No configurable parameters",
                                "This CSP extension only has an Active / Off switch.",
                            );
                            return;
                        }

                        let file_name = m.file.clone();
                        for sec in &mut m.sections {
                            // Snapshot sibling values for `visible_when` checks.
                            let sibling_vals: HashMap<String, String> = sec
                                .items
                                .iter()
                                .map(|it| (it.key.clone(), it.value.trim().to_string()))
                                .collect();

                            // If search query is set and doesn't match the module title, filter items.
                            let filter_items = !query.is_empty()
                                && !m.name.to_ascii_lowercase().contains(&query)
                                && !m.category.to_ascii_lowercase().contains(&query)
                                && !sec.title.to_ascii_lowercase().contains(&query);

                            let has_visible = sec.items.iter().any(|it| {
                                item_visible(it, &sibling_vals)
                                    && (!filter_items || item_matches(it, &query))
                            });
                            if !has_visible {
                                continue;
                            }

                            settings_card(ui, p, &sec.title, |ui| {
                                for item in &mut sec.items {
                                    if !item_visible(item, &sibling_vals) {
                                        continue;
                                    }
                                    if filter_items && !item_matches(item, &query) {
                                        continue;
                                    }

                                    let mut changed = false;
                                    ui.horizontal(|ui| {
                                        // Modified indicator dot
                                        let (dot_r, _) = ui.allocate_exact_size(
                                            Vec2::new(8.0, 22.0),
                                            Sense::hover(),
                                        );
                                        if item.is_modified() {
                                            ui.painter().circle_filled(
                                                dot_r.center(),
                                                3.0,
                                                p.accent_text,
                                            );
                                        }

                                        match &item.control {
                                            CspControl::Bool => {
                                                let mut val = item.as_bool();
                                                let sw_resp = toggle_switch(ui, p, &mut val);
                                                let lbl_resp = ui.label(
                                                    RichText::new(&item.label)
                                                        .font(TypeScale::body())
                                                        .color(p.text_primary),
                                                );
                                                if !item.tooltip.is_empty() {
                                                    sw_resp.on_hover_text(&item.tooltip);
                                                    lbl_resp.on_hover_text(&item.tooltip);
                                                }
                                                if val != item.as_bool() {
                                                    item.value = if val { "1" } else { "0" }.into();
                                                    changed = true;
                                                }
                                            }
                                            CspControl::Range {
                                                min,
                                                max,
                                                is_percent,
                                                unit,
                                                step,
                                            } => {
                                                let lbl_resp =
                                                    aligned_label(ui, p, 220.0, &item.label);
                                                if !item.tooltip.is_empty() {
                                                    lbl_resp.on_hover_text(&item.tooltip);
                                                }
                                                let mut v = item.as_f32().clamp(*min, *max);
                                                let pct = *is_percent;
                                                let unit_s = unit.clone();
                                                let mut slider =
                                                    egui::Slider::new(&mut v, *min..=*max)
                                                        .custom_formatter(move |n, _| {
                                                            if pct {
                                                                format!("{:.0}%", n * 100.0)
                                                            } else if !unit_s.is_empty() {
                                                                format!("{n:.2} {unit_s}")
                                                            } else if (n - n.round()).abs() < 0.005
                                                            {
                                                                format!("{:.0}", n)
                                                            } else {
                                                                format!("{n:.2}")
                                                            }
                                                        });
                                                if let Some(st) = step {
                                                    slider = slider.step_by(*st as f64);
                                                }
                                                if ui.add(slider).changed() {
                                                    item.value = format_csp_float(v);
                                                    changed = true;
                                                }
                                            }
                                            CspControl::Enum(opts) => {
                                                let lbl_resp =
                                                    aligned_label(ui, p, 220.0, &item.label);
                                                if !item.tooltip.is_empty() {
                                                    lbl_resp.on_hover_text(&item.tooltip);
                                                }
                                                let cur_lbl = opts
                                                    .iter()
                                                    .find(|(v, _)| v == item.value.trim())
                                                    .map(|(_, l)| l.as_str())
                                                    .unwrap_or(item.value.as_str());
                                                egui::ComboBox::from_id_salt((
                                                    "csp_enum",
                                                    &file_name,
                                                    &item.section,
                                                    &item.key,
                                                ))
                                                .width(260.0)
                                                .selected_text(cur_lbl)
                                                .show_ui(ui, |ui| {
                                                    for (val, lbl) in opts {
                                                        if ui
                                                            .selectable_label(
                                                                item.value.trim() == val,
                                                                lbl,
                                                            )
                                                            .clicked()
                                                        {
                                                            item.value = val.clone();
                                                            changed = true;
                                                        }
                                                    }
                                                });
                                            }
                                            CspControl::Text => {
                                                let lbl_resp =
                                                    aligned_label(ui, p, 220.0, &item.label);
                                                if !item.tooltip.is_empty() {
                                                    lbl_resp.on_hover_text(&item.tooltip);
                                                }
                                                if ui
                                                    .add(
                                                        egui::TextEdit::singleline(&mut item.value)
                                                            .desired_width(220.0),
                                                    )
                                                    .changed()
                                                {
                                                    changed = true;
                                                }
                                            }
                                        }

                                        if item.is_modified() {
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if button(
                                                        ui,
                                                        p,
                                                        ButtonVariant::Subtle,
                                                        "Reset",
                                                        true,
                                                        false,
                                                    )
                                                    .clicked()
                                                    {
                                                        item.value = item.default_value.clone();
                                                        changed = true;
                                                    }
                                                },
                                            );
                                        }
                                    });

                                    if changed {
                                        actions.push(UiAction::SaveCspSetting {
                                            file: file_name.clone(),
                                            section: item.section.clone(),
                                            key: item.key.clone(),
                                            value: item.value.clone(),
                                        });
                                    }
                                    ui.add_space(4.0);
                                }

                                if !sec.hint.is_empty() {
                                    ui.add_space(Spacing::XS);
                                    ui.label(
                                        RichText::new(&sec.hint)
                                            .font(TypeScale::caption())
                                            .color(p.text_muted),
                                    );
                                }
                            });
                            ui.add_space(Spacing::MD);
                        }
                    });
            });
        });
    }
}

fn module_matches(m: &CspModuleSchema, query: &str) -> bool {
    m.name.to_ascii_lowercase().contains(query)
        || m.category.to_ascii_lowercase().contains(query)
        || m.short_description.to_ascii_lowercase().contains(query)
        || m.file.to_ascii_lowercase().contains(query)
        || m.sections.iter().any(|s| {
            s.title.to_ascii_lowercase().contains(query)
                || s.items.iter().any(|it| item_matches(it, query))
        })
}

fn item_matches(item: &scrutineer_launch::CspItem, query: &str) -> bool {
    item.label.to_ascii_lowercase().contains(query)
        || item.key.to_ascii_lowercase().contains(query)
        || item.tooltip.to_ascii_lowercase().contains(query)
}

fn item_visible(item: &scrutineer_launch::CspItem, siblings: &HashMap<String, String>) -> bool {
    let Some((req_key, req_val)) = &item.visible_when else {
        return true;
    };
    siblings
        .get(req_key)
        .map(|actual| actual == req_val)
        .unwrap_or(true)
}

fn format_csp_float(v: f32) -> String {
    let rounded = (v * 1000.0).round() / 1000.0;
    if (rounded - rounded.round()).abs() < 1e-4 {
        format!("{}", rounded.round() as i64)
    } else {
        let s = format!("{rounded:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn aligned_label(ui: &mut Ui, p: &Palette, width: f32, text: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.set_clip_rect(rect);
    child.add(
        egui::Label::new(
            RichText::new(text)
                .font(TypeScale::body())
                .color(p.text_secondary),
        )
        .truncate(),
    );
    resp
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

//! Settings page.

use super::*;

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
        ScrollArea::vertical().show(ui, |ui| {
            ui.set_max_width(680.0);
            ui.label(
                RichText::new(txt("nav-settings"))
                    .font(FontId::new(TypeScale::TITLE, semibold_family()))
                    .color(p.text_primary),
            );
            ui.add_space(Spacing::MD);

            // Folders
            ui.label(
                RichText::new("Assetto Corsa Folder")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.settings_path_input).desired_width(400.0),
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

            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Appearance")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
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

            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Controls (Gamepad)")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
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

            ui.add_space(Spacing::LG);
            ui.label(
                RichText::new("Storage & Cache")
                    .font(FontId::new(TypeScale::SUBHEAD, semibold_family()))
                    .color(p.text_primary),
            );
            ui.label(
                RichText::new(
                    "Clears the SQLite scan cache, disk thumbnails, and cached online server list, then rescans.",
                )
                .font(TypeScale::caption())
                .color(p.text_secondary),
            );
            ui.add_space(Spacing::XS);
            if button(ui, p, ButtonVariant::Secondary, "Clear caches & rescan", true, false)
                .clicked()
            {
                actions.push(UiAction::ClearCaches);
            }

            ui.add_space(Spacing::LG);
            callout(
                ui,
                p,
                StatusKind::Info,
                "In-game settings",
                "In-game graphics, audio, and FFB settings are planned for after v1.0.",
            );
        });
    }
}

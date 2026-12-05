use egui::{Align, CornerRadius, FontId, Layout, Margin, RichText, ScrollArea, Stroke, Ui};
use scrutineer_install::format_bytes;

use crate::components::{ButtonVariant, StatusKind, button, callout, empty_state, status_badge};
use crate::copy::txt;
use crate::fonts::semibold_family;
use crate::theme::{Palette, Radius, Spacing, TypeScale};

use super::{ScrutineerUi, UiAction, UiSnapshot};

#[derive(Default)]
pub struct EvoUiState {
    pub confirm_delete: Option<String>,
}

impl ScrutineerUi {
    pub(super) fn show_evo(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        self.last_visible_items = 0;

        callout(
            ui,
            p,
            StatusKind::Info,
            "EVO Car Mods Only",
            txt("evo-track-scope-notice"),
        );
        ui.add_space(Spacing::MD);

        if let Some(err) = snap.evo_error {
            callout(ui, p, StatusKind::Error, "EVO mod operation failed", err);
            ui.add_space(Spacing::MD);
        }

        let Some(mods_dir) = snap.evo_mods_dir else {
            let _ = empty_state(
                ui,
                p,
                "Assetto Corsa EVO folder wasn't found",
                "Run Assetto Corsa EVO once so Saved Games/ACE is created, then Scrutineer will detect it automatically.",
                None,
            );
            return;
        };

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("EVO .kspkg Car Mods ({})", snap.evo_mods.len()))
                    .font(FontId::new(TypeScale::TITLE, semibold_family()))
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button(ui, p, ButtonVariant::Secondary, "Open folder", true, false).clicked() {
                    actions.push(UiAction::OpenFolder(mods_dir.to_path_buf()));
                }
            });
        });
        ui.label(
            RichText::new("Drop any .kspkg car mod file onto this window to install it.")
                .font(TypeScale::caption())
                .color(p.text_secondary),
        );
        ui.add_space(Spacing::MD);

        if snap.evo_mods.is_empty() {
            let _ = empty_state(
                ui,
                p,
                "No .kspkg car mods installed yet",
                "Drop a .kspkg car mod file anywhere in this window to add it to Saved Games/ACE/mods.",
                None,
            );
            return;
        }

        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                for m in snap.evo_mods {
                    egui::Frame::NONE
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border_subtle))
                        .corner_radius(CornerRadius::same(Radius::LG))
                        .inner_margin(Margin::symmetric(Spacing::MD as i8, Spacing::SM as i8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&m.display_name)
                                                .font(FontId::new(
                                                    TypeScale::BODY,
                                                    semibold_family(),
                                                ))
                                                .color(p.text_primary),
                                        );
                                        if m.enabled {
                                            status_badge(ui, p, StatusKind::Success, "Enabled");
                                        } else {
                                            status_badge(ui, p, StatusKind::Info, "Disabled");
                                        }
                                        if m.build_mismatch {
                                            status_badge(
                                                ui,
                                                p,
                                                StatusKind::Warning,
                                                "May not match current EVO build",
                                            );
                                        }
                                    });
                                    ui.label(
                                        RichText::new(format!(
                                            "{} · {}",
                                            m.file_name,
                                            format_bytes(m.size_bytes)
                                        ))
                                        .font(TypeScale::caption())
                                        .color(p.text_muted),
                                    );
                                });

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if !m.enabled {
                                        let confirming = self.evo_ui.confirm_delete.as_deref()
                                            == Some(m.file_name.as_str());
                                        if confirming {
                                            if button(
                                                ui,
                                                p,
                                                ButtonVariant::Destructive,
                                                "Confirm delete",
                                                true,
                                                false,
                                            )
                                            .clicked()
                                            {
                                                actions.push(UiAction::DeleteDisabledEvoMod(
                                                    m.file_name.clone(),
                                                ));
                                                self.evo_ui.confirm_delete = None;
                                            }
                                            if button(
                                                ui,
                                                p,
                                                ButtonVariant::Subtle,
                                                "Cancel",
                                                true,
                                                false,
                                            )
                                            .clicked()
                                            {
                                                self.evo_ui.confirm_delete = None;
                                            }
                                        } else {
                                            if button(
                                                ui,
                                                p,
                                                ButtonVariant::Destructive,
                                                "Delete…",
                                                true,
                                                false,
                                            )
                                            .clicked()
                                            {
                                                self.evo_ui.confirm_delete =
                                                    Some(m.file_name.clone());
                                            }
                                            if button(
                                                ui,
                                                p,
                                                ButtonVariant::Secondary,
                                                "Enable",
                                                true,
                                                false,
                                            )
                                            .clicked()
                                            {
                                                actions.push(UiAction::SetEvoModEnabled {
                                                    file_name: m.file_name.clone(),
                                                    enabled: true,
                                                });
                                            }
                                        }
                                    } else if button(
                                        ui,
                                        p,
                                        ButtonVariant::Secondary,
                                        "Disable",
                                        true,
                                        false,
                                    )
                                    .clicked()
                                    {
                                        actions.push(UiAction::SetEvoModEnabled {
                                            file_name: m.file_name.clone(),
                                            enabled: false,
                                        });
                                    }
                                });
                            });
                        });
                    ui.add_space(Spacing::XS);
                }
            });
    }
}

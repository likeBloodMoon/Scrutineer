use egui::{CornerRadius, FontId, Margin, RichText, ScrollArea, Stroke, Ui, Vec2};
use scrutineer_install::{ArchivePreview, ModKind, format_bytes};

use crate::components::{
    ButtonVariant, StatusKind, button, callout, empty_state, filter_chip, status_badge,
};
use crate::fonts::semibold_family;
use crate::theme::{Palette, Radius, Spacing, TypeScale};

use super::{ScrutineerUi, UiAction, UiSnapshot};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum ModsTab {
    #[default]
    Installed,
    Disabled,
    Queue,
}

#[derive(Default)]
pub struct ModsUiState {
    pub tab: ModsTab,
    pub show_unknown_tree: bool,
    pub confirm_delete: Option<(ModKind, String)>,
    pub filter: String,
}

impl ScrutineerUi {
    pub(super) fn show_mods(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        self.last_visible_items = 0;

        // Sub-view tabs (Level 2)
        ui.horizontal(|ui| {
            let installed_count = snap.cars.len() + snap.tracks.len();
            let disabled_count = snap.disabled_mods.len();
            let queue_count = usize::from(snap.pending_archive.is_some());

            for (tab, label) in [
                (ModsTab::Installed, format!("Installed ({installed_count})")),
                (ModsTab::Disabled, format!("Disabled ({disabled_count})")),
                (ModsTab::Queue, format!("Queue ({queue_count})")),
            ] {
                if filter_chip(ui, p, &label, self.mods_ui.tab == tab).clicked() {
                    self.mods_ui.tab = tab;
                }
            }
        });

        ui.add_space(Spacing::MD);

        match self.mods_ui.tab {
            ModsTab::Queue => self.show_mods_queue(ui, p, snap, actions),
            ModsTab::Disabled => self.show_mods_disabled(ui, p, snap, actions),
            ModsTab::Installed => self.show_mods_installed(ui, p, snap, actions),
        }
    }

    fn show_mods_queue(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        if let Some(err) = snap.install_error {
            callout(ui, p, StatusKind::Error, "Mod operation failed", err);
            ui.add_space(Spacing::MD);
        }

        if snap.installing {
            callout(
                ui,
                p,
                StatusKind::Info,
                "Working on archive…",
                "Inspecting or extracting files in the background.",
            );
            return;
        }

        let Some(preview) = snap.pending_archive else {
            let _ = empty_state(
                ui,
                p,
                "Drop a .zip or .7z archive anywhere",
                "Scrutineer inspects cars, tracks, and apps before extracting and flags any conflicts.",
                None,
            );
            return;
        };

        self.render_archive_preview(ui, p, preview, actions);
    }

    fn render_archive_preview(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        preview: &ArchivePreview,
        actions: &mut Vec<UiAction>,
    ) {
        egui::Frame::NONE
            .fill(p.bg_surface)
            .stroke(Stroke::new(1.0, p.border_subtle))
            .corner_radius(CornerRadius::same(Radius::LG))
            .inner_margin(Margin::same(Spacing::LG as i8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&preview.file_name)
                            .font(FontId::new(TypeScale::TITLE, semibold_family()))
                            .color(p.text_primary),
                    );
                    if preview.total_bytes > 0 {
                        ui.label(
                            RichText::new(format_bytes(preview.total_bytes))
                                .font(TypeScale::mono_caption())
                                .color(p.text_muted),
                        );
                    }
                });

                ui.add_space(Spacing::MD);

                if preview.items.is_empty() {
                    callout(
                        ui,
                        p,
                        StatusKind::Warning,
                        "Couldn't recognise this archive as an Assetto Corsa mod",
                        "No ui_car.json, ui_track.json, or apps/python/ folders were found inside.",
                    );
                    ui.add_space(Spacing::MD);
                    ui.horizontal(|ui| {
                        let lbl = if self.mods_ui.show_unknown_tree {
                            "Hide contents"
                        } else {
                            "Show contents"
                        };
                        if button(ui, p, ButtonVariant::Secondary, lbl, true, false).clicked() {
                            self.mods_ui.show_unknown_tree = !self.mods_ui.show_unknown_tree;
                        }
                        if button(ui, p, ButtonVariant::Subtle, "Dismiss", true, false).clicked() {
                            self.mods_ui.show_unknown_tree = false;
                            actions.push(UiAction::DismissArchivePreview);
                        }
                    });
                    if self.mods_ui.show_unknown_tree {
                        ui.add_space(Spacing::SM);
                        ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                            for path in &preview.file_tree {
                                ui.label(
                                    RichText::new(path)
                                        .font(TypeScale::mono_caption())
                                        .color(p.text_secondary),
                                );
                            }
                        });
                    }
                    return;
                }

                let conflicts = preview.items.iter().filter(|i| i.already_installed).count();
                if conflicts > 0 {
                    status_badge(
                        ui,
                        p,
                        StatusKind::Warning,
                        &format!("{conflicts} conflict(s) — already installed"),
                    );
                    ui.add_space(Spacing::SM);
                }

                ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for (idx, item) in preview.items.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let mut checked = item.selected;
                            if ui.checkbox(&mut checked, "").changed() {
                                actions.push(UiAction::ToggleArchiveItem(idx));
                            }
                            ui.label(
                                RichText::new(format!("[{}]", item.kind.label()))
                                    .font(TypeScale::mono_caption())
                                    .color(p.accent_text),
                            );
                            ui.label(
                                RichText::new(&item.id)
                                    .font(FontId::new(TypeScale::BODY, semibold_family()))
                                    .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new(format_bytes(item.unpacked_bytes))
                                    .font(TypeScale::mono_caption())
                                    .color(p.text_muted),
                            );
                            if item.already_installed {
                                status_badge(ui, p, StatusKind::Warning, "Will overwrite");
                            }
                        });
                    }
                });

                ui.add_space(Spacing::LG);
                let selected_count = preview.items.iter().filter(|i| i.selected).count();
                ui.horizontal(|ui| {
                    let lbl = format!("Install ({selected_count})");
                    if button(
                        ui,
                        p,
                        ButtonVariant::Primary,
                        &lbl,
                        selected_count > 0,
                        false,
                    )
                    .clicked()
                    {
                        actions.push(UiAction::InstallPendingArchive);
                    }
                    if button(ui, p, ButtonVariant::Secondary, "Cancel", true, false).clicked() {
                        actions.push(UiAction::DismissArchivePreview);
                    }
                });
            });
    }

    fn show_mods_disabled(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        if snap.disabled_mods.is_empty() {
            let _ = empty_state(
                ui,
                p,
                "No disabled mods",
                "Disabling a car or track moves it safely to a disabled folder instead of deleting it.",
                None,
            );
            return;
        }

        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                for m in snap.disabled_mods {
                    egui::Frame::NONE
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border_subtle))
                        .corner_radius(CornerRadius::same(Radius::MD))
                        .inner_margin(Margin::symmetric(Spacing::MD as i8, Spacing::SM as i8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(m.kind.label())
                                        .font(TypeScale::mono_caption())
                                        .color(p.text_muted),
                                );
                                ui.label(
                                    RichText::new(&m.id)
                                        .font(FontId::new(TypeScale::BODY, semibold_family()))
                                        .color(p.text_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let is_confirming = self
                                            .mods_ui
                                            .confirm_delete
                                            .as_ref()
                                            .is_some_and(|(k, id)| *k == m.kind && id == &m.id);
                                        if is_confirming {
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
                                                actions.push(UiAction::DeleteDisabledMod {
                                                    kind: m.kind,
                                                    id: m.id.clone(),
                                                });
                                                self.mods_ui.confirm_delete = None;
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
                                                self.mods_ui.confirm_delete = None;
                                            }
                                        } else {
                                            if button(
                                                ui,
                                                p,
                                                ButtonVariant::Destructive,
                                                "Delete permanently…",
                                                true,
                                                false,
                                            )
                                            .clicked()
                                            {
                                                self.mods_ui.confirm_delete =
                                                    Some((m.kind, m.id.clone()));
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
                                                actions.push(UiAction::SetModEnabled {
                                                    kind: m.kind,
                                                    id: m.id.clone(),
                                                    enabled: true,
                                                });
                                            }
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(Spacing::XS);
                }
            });
    }

    fn show_mods_installed(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.mods_ui.filter)
                    .desired_width(280.0)
                    .hint_text("Filter installed cars & tracks…"),
            );
            ui.label(
                RichText::new("Drop any .zip or .7z onto the window to install")
                    .font(TypeScale::caption())
                    .color(p.text_muted),
            );
        });
        ui.add_space(Spacing::SM);

        let q = self.mods_ui.filter.trim().to_ascii_lowercase();
        let rows: Vec<(ModKind, &str, &str)> = snap
            .cars
            .iter()
            .filter(|c| {
                q.is_empty()
                    || c.name.to_ascii_lowercase().contains(&q)
                    || c.id.to_ascii_lowercase().contains(&q)
            })
            .map(|c| (ModKind::Car, c.id.as_str(), c.name.as_str()))
            .chain(
                snap.tracks
                    .iter()
                    .filter(|t| {
                        q.is_empty()
                            || t.name.to_ascii_lowercase().contains(&q)
                            || t.id.to_ascii_lowercase().contains(&q)
                    })
                    .map(|t| (ModKind::Track, t.id.as_str(), t.name.as_str())),
            )
            .collect();

        let row_h = 38.0;
        ScrollArea::vertical().auto_shrink([false; 2]).show_rows(
            ui,
            row_h,
            rows.len(),
            |ui, range| {
                for i in range {
                    let (kind, id, name) = rows[i];
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), row_h - 4.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new(kind.label())
                                    .font(TypeScale::mono_caption())
                                    .color(p.text_muted),
                            );
                            ui.label(
                                RichText::new(name)
                                    .font(FontId::new(TypeScale::BODY, semibold_family()))
                                    .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new(id)
                                    .font(TypeScale::mono_caption())
                                    .color(p.text_muted),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if button(ui, p, ButtonVariant::Subtle, "Disable", true, false)
                                        .clicked()
                                    {
                                        actions.push(UiAction::SetModEnabled {
                                            kind,
                                            id: id.to_string(),
                                            enabled: false,
                                        });
                                    }
                                },
                            );
                        },
                    );
                }
            },
        );
    }
}

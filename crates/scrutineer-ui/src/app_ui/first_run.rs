//! First-run onboarding: find or pick the Assetto Corsa folder.

use super::*;

impl ScrutineerUi {
    pub(super) fn show_first_run(
        &mut self,
        ctx: &egui::Context,
        p: &Palette,
        snap: &UiSnapshot<'_>,
        actions: &mut Vec<UiAction>,
    ) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.bg_canvas))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.16).max(32.0));
                    egui::Frame::NONE
                        .fill(p.bg_surface)
                        .stroke(Stroke::new(1.0, p.border_subtle))
                        .corner_radius(CornerRadius::same(Radius::LG))
                        .inner_margin(Margin::same(Spacing::XL as i8))
                        .show(ui, |ui| {
                            ui.set_max_width(540.0);
                            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                ui.label(
                                    RichText::new(txt("first-run-title"))
                                        .font(FontId::new(TypeScale::DISPLAY, semibold_family()))
                                        .color(p.text_primary),
                                );
                                ui.add_space(Spacing::XS);
                                ui.label(
                                    RichText::new(
                                        "Scrutineer checked your Steam libraries for Assetto Corsa.",
                                    )
                                    .font(TypeScale::body())
                                    .color(p.text_secondary),
                                );
                                ui.add_space(Spacing::LG);

                                if let Some(ac) = snap.detected_ac_dir {
                                    status_badge(ui, p, StatusKind::Success, "Assetto Corsa found");
                                    ui.add_space(Spacing::XS);
                                    ui.label(
                                        RichText::new(ac.to_string_lossy())
                                            .font(TypeScale::mono_body())
                                            .color(p.text_secondary),
                                    );
                                } else {
                                    callout(
                                        ui,
                                        p,
                                        StatusKind::Warning,
                                        "Couldn't find Assetto Corsa automatically",
                                        "Enter the path to your assettocorsa folder containing content/.",
                                    );
                                    self.show_first_run_picker = true;
                                }

                                ui.add_space(Spacing::MD);
                                if let Some(docs) = snap.detected_docs_dir {
                                    status_badge(ui, p, StatusKind::Success, "Documents / cfg found");
                                    ui.add_space(Spacing::XS);
                                    ui.label(
                                        RichText::new(docs.to_string_lossy())
                                            .font(TypeScale::mono_body())
                                            .color(p.text_secondary),
                                    );
                                } else if snap.detected_ac_dir.is_some() {
                                    callout(
                                        ui,
                                        p,
                                        StatusKind::Warning,
                                        "Documents/cfg not detected",
                                        "You can browse your library now and configure Documents/cfg later in Settings.",
                                    );
                                }

                                if self.show_first_run_picker {
                                    ui.add_space(Spacing::MD);
                                    ui.horizontal(|ui| {
                                        let resp = ui.add(
                                            egui::TextEdit::singleline(&mut self.first_run_path_input)
                                                .desired_width(360.0)
                                                .hint_text(r"C:\Steam\steamapps\common\assettocorsa"),
                                        );
                                        let enter = resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(Key::Enter));
                                        if button(ui, p, ButtonVariant::Secondary, "Apply", true, false)
                                            .clicked()
                                            || enter
                                        {
                                            actions.push(UiAction::SetAcPath(
                                                self.first_run_path_input.clone(),
                                            ));
                                        }
                                    });
                                }

                                if let Some(err) = snap.path_error {
                                    ui.add_space(Spacing::SM);
                                    callout(
                    ui,
                    p,
                    StatusKind::Error,
                    txt("err-invalid-folder-title"),
                    txt(err),
                );
                                }

                                ui.add_space(Spacing::XL);
                                ui.horizontal(|ui| {
                                    let can_confirm = snap.detected_ac_dir.is_some();
                                    let confirm = button(
                                        ui,
                                        p,
                                        ButtonVariant::Primary,
                                        txt("first-run-confirm"),
                                        can_confirm,
                                        can_confirm,
                                    );
                                    let enter = can_confirm
                                        && !ctx.wants_keyboard_input()
                                        && ui.input(|i| i.key_pressed(Key::Enter));
                                    if confirm.clicked() || enter {
                                        actions.push(UiAction::ConfirmFirstRun);
                                    }

                                    if button(
                                        ui,
                                        p,
                                        ButtonVariant::Secondary,
                                        txt("first-run-pick-folder"),
                                        true,
                                        false,
                                    )
                                    .clicked()
                                    {
                                        self.show_first_run_picker = !self.show_first_run_picker;
                                    }
                                });
                            });
                        });
                });
            });
    }
}

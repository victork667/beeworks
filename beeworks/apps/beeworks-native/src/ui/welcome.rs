use crate::theme::{
    BORDER_HAIR, BG_ELEVATED, BG_GRAPHITE, BG_OBSIDIAN, GOLD_PRIMARY, INK_MUTED, INK_PRIMARY,
    INK_SECONDARY, STATE_PREVIEW,
};
use crate::ui::bars::{import_file_dialog, open_bw_dialog};
use crate::ui_state::{ActiveModal, ToastLevel, UiState};
use bw_app::{AppState, CreateTemplateReq, LoadProjectPathReq};
use eframe::egui::{self, RichText, Stroke, Vec2};

pub fn show_welcome(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    ui_state.ensure_logo_texture(ui.ctx());

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG_OBSIDIAN).inner_margin(28))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.set_max_width(820.0);
                    ui.add_space(10.0);

                    if let Some(tex) = &ui_state.logo_texture {
                        let size = tex.resolution_vec2();
                        let h = 68.0;
                        let w = h * (size.x / size.y.max(1.0));
                        ui.image((tex.id(), Vec2::new(w, h)));
                        ui.add_space(8.0);
                    }

                    ui.label(
                        RichText::new("BeeWorks Native Studio")
                            .size(22.0)
                            .strong()
                            .color(INK_PRIMARY),
                    );
                    ui.label(
                        RichText::new("CAD Vetorial + CAM In-to-Out + Controladora DSP LC-980S (GPU Nativa)")
                            .size(12.5)
                            .color(INK_MUTED),
                    );
                    ui.add_space(18.0);

                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);

                        if ui
                            .add_sized(
                                Vec2::new(190.0, 40.0),
                                egui::Button::new(
                                    RichText::new("▶ Ir para Workspace Atual")
                                        .color(BG_OBSIDIAN)
                                        .strong(),
                                )
                                .fill(GOLD_PRIMARY),
                            )
                            .clicked()
                        {
                            ui_state.show_welcome = false;
                        }

                        if ui
                            .add_sized(
                                Vec2::new(170.0, 40.0),
                                egui::Button::new("Novo Projeto em Branco")
                                    .fill(BG_ELEVATED)
                                    .stroke(Stroke::new(1.0, BORDER_HAIR)),
                            )
                            .clicked()
                        {
                            ui_state.modal = Some(ActiveModal::NewDoc {
                                name: format!("Projeto {}", app.tabs.len() + 1),
                                bed_w: 1300.0,
                                bed_h: 900.0,
                            });
                        }

                        if ui
                            .add_sized(
                                Vec2::new(160.0, 40.0),
                                egui::Button::new("Abrir .bw...")
                                    .fill(BG_ELEVATED)
                                    .stroke(Stroke::new(1.0, BORDER_HAIR)),
                            )
                            .clicked()
                        {
                            open_bw_dialog(app, ui_state);
                        }

                        if ui
                            .add_sized(
                                Vec2::new(180.0, 40.0),
                                egui::Button::new("Importar SVG / DXF / Img...")
                                    .fill(BG_ELEVATED)
                                    .stroke(Stroke::new(1.0, BORDER_HAIR)),
                            )
                            .clicked()
                        {
                            import_file_dialog(app, ui_state);
                        }
                    });

                    ui.add_space(20.0);
                    egui::Frame::new()
                        .fill(BG_GRAPHITE)
                        .stroke(Stroke::new(1.0, BORDER_HAIR))
                        .corner_radius(4.0)
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("Templates Rápidos de Produção")
                                    .color(GOLD_PRIMARY)
                                    .strong()
                                    .size(13.0),
                            );
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                for (key, title, bed_w, bed_h) in [
                                    ("demo_01", "Projeto BeeWorks 01 (1300×900)", 1300.0, 900.0),
                                    ("plate_300x200", "Placa Técnica 300×200 mm", 1300.0, 900.0),
                                    ("keychain_grid", "Grade Chaveiros", 800.0, 600.0),
                                    ("blank_980s", "Mesa LC-980S (800×600)", 800.0, 600.0),
                                ] {
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new(title).color(INK_PRIMARY))
                                                .fill(BG_ELEVATED)
                                                .stroke(Stroke::new(1.0, BORDER_HAIR)),
                                        )
                                        .clicked()
                                    {
                                        match app.create_template_document(CreateTemplateReq {
                                            template_id: key.to_string(),
                                            bed_width_mm: Some(bed_w),
                                            bed_height_mm: Some(bed_h),
                                        }) {
                                            Ok(_) => {
                                                ui_state.selected_ids.clear();
                                                ui_state.show_welcome = false;
                                                ui_state.camera.needs_initial_fit = true;
                                            }
                                            Err(e) => {
                                                ui_state.notify(ToastLevel::Warn, e);
                                            }
                                        }
                                    }
                                }
                            });
                        });

                    ui.add_space(16.0);
                    let recents = app.list_recent_files();
                    egui::Frame::new()
                        .fill(BG_GRAPHITE)
                        .stroke(Stroke::new(1.0, BORDER_HAIR))
                        .corner_radius(4.0)
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("Projetos Recentes")
                                    .color(STATE_PREVIEW)
                                    .strong()
                                    .size(13.0),
                            );
                            ui.add_space(6.0);
                            if recents.is_empty() {
                                ui.label(
                                    RichText::new("Nenhum arquivo .bw recente registrado.")
                                        .color(INK_MUTED)
                                        .size(12.0),
                                );
                            } else {
                                for r in recents.iter().take(8) {
                                    ui.horizontal(|ui| {
                                        if ui.button(&r.name).clicked() {
                                            match app.load_project_bw_from_path(LoadProjectPathReq {
                                                path: r.path.clone(),
                                            }) {
                                                Ok(_) => {
                                                    ui_state.selected_ids.clear();
                                                    ui_state.show_welcome = false;
                                                    ui_state.camera.needs_initial_fit = true;
                                                }
                                                Err(e) => ui_state.notify(ToastLevel::Warn, e),
                                            }
                                        }
                                        ui.label(
                                            RichText::new(format!(
                                                "{:.0}×{:.0} mm · {} objetos",
                                                r.bed_width_mm, r.bed_height_mm, r.entity_count
                                            ))
                                            .color(INK_SECONDARY)
                                            .size(11.5),
                                        );
                                    });
                                }
                            }
                        });
                });
            });
        });
}

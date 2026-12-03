use crate::theme::{BG_OBSIDIAN, GOLD_PRIMARY, INK_MUTED, INK_SECONDARY};
use crate::ui_state::{ActiveModal, ToastLevel, UiState};
use bw_app::{AppState, ArrayCircularReq, ArrayRectReq, TransformReq, UpdateLayerReq};
use bw_protocol::WorkMode;
use eframe::egui::{self, RichText};

pub fn show_modals(ctx: &egui::Context, app: &mut AppState, ui_state: &mut UiState) {
    let Some(modal) = ui_state.modal.clone() else {
        return;
    };

    let mut close_modal = false;

    match modal {
        ActiveModal::NewDoc {
            mut name,
            mut bed_w,
            mut bed_h,
        } => {
            egui::Window::new("Novo Projeto")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Nome:");
                        ui.text_edit_singleline(&mut name);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Mesa X (mm):");
                        ui.add(egui::DragValue::new(&mut bed_w).range(50.0..=5000.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Mesa Y (mm):");
                        ui.add(egui::DragValue::new(&mut bed_h).range(50.0..=5000.0));
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Criar").clicked() {
                            app.new_document(name.clone(), bed_w, bed_h);
                            ui_state.selected_ids.clear();
                            ui_state.show_welcome = false;
                            ui_state.camera.needs_initial_fit = true;
                            close_modal = true;
                        }
                        if ui.button("Cancelar").clicked() {
                            close_modal = true;
                        }
                    });
                    if !close_modal {
                        ui_state.modal = Some(ActiveModal::NewDoc { name, bed_w, bed_h });
                    }
                });
        }

        ActiveModal::ArrayRect {
            mut count_x,
            mut count_y,
            mut offset_x,
            mut offset_y,
        } => {
            egui::Window::new("Matriz Retangular")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Colunas X:");
                        ui.add(egui::DragValue::new(&mut count_x).range(1..=40));
                        ui.label("Linhas Y:");
                        ui.add(egui::DragValue::new(&mut count_y).range(1..=40));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Espaço X (mm):");
                        ui.add(egui::DragValue::new(&mut offset_x).speed(0.5));
                        ui.label("Espaço Y (mm):");
                        ui.add(egui::DragValue::new(&mut offset_y).speed(0.5));
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Gerar Cópias").color(BG_OBSIDIAN).strong(),
                                )
                                .fill(GOLD_PRIMARY),
                            )
                            .clicked()
                        {
                            match app.array_rect_selection(ArrayRectReq {
                                ids: ui_state.selected_ids.clone(),
                                count_x,
                                count_y,
                                offset_x_mm: offset_x,
                                offset_y_mm: offset_y,
                                dislocation_x_mm: 0.0,
                                dislocation_y_mm: 0.0,
                            }) {
                                Ok(_) => {
                                    ui_state.notify(ToastLevel::Success, "Matriz retangular criada.");
                                    close_modal = true;
                                }
                                Err(e) => ui_state.notify(ToastLevel::Warn, e),
                            }
                        }
                        if ui.button("Cancelar").clicked() {
                            close_modal = true;
                        }
                    });
                    if !close_modal {
                        ui_state.modal = Some(ActiveModal::ArrayRect {
                            count_x,
                            count_y,
                            offset_x,
                            offset_y,
                        });
                    }
                });
        }

        ActiveModal::ArrayCircular {
            mut count,
            mut radius_mm,
            mut total_angle_deg,
            mut rotate_copies,
        } => {
            egui::Window::new("Matriz Circular")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Cópias:");
                        ui.add(egui::DragValue::new(&mut count).range(2..=72));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Raio (mm):");
                        ui.add(egui::DragValue::new(&mut radius_mm).range(1.0..=1000.0));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Ângulo Total (°):");
                        ui.add(egui::DragValue::new(&mut total_angle_deg).range(10.0..=360.0));
                    });
                    ui.checkbox(&mut rotate_copies, "Rotacionar cópias ao longo do arco");
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Gerar Matriz").color(BG_OBSIDIAN).strong(),
                                )
                                .fill(GOLD_PRIMARY),
                            )
                            .clicked()
                        {
                            match app.array_circular_selection(ArrayCircularReq {
                                ids: ui_state.selected_ids.clone(),
                                count,
                                radius_mm,
                                total_angle_deg,
                                rotate_copies,
                            }) {
                                Ok(_) => {
                                    ui_state.notify(ToastLevel::Success, "Matriz circular criada.");
                                    close_modal = true;
                                }
                                Err(e) => ui_state.notify(ToastLevel::Warn, e),
                            }
                        }
                        if ui.button("Cancelar").clicked() {
                            close_modal = true;
                        }
                    });
                    if !close_modal {
                        ui_state.modal = Some(ActiveModal::ArrayCircular {
                            count,
                            radius_mm,
                            total_angle_deg,
                            rotate_copies,
                        });
                    }
                });
        }

        ActiveModal::QuickNudge => {
            egui::Window::new("Deslocamento Rápido (Nudge)")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Passo (mm):");
                        ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.nudge_mm).range(0.05..=200.0));
                    });
                    let d = ui_state.tool_cfg.nudge_mm;
                    ui.horizontal(|ui| {
                        for (lbl, dx, dy) in [
                            ("← Esquerda", -d, 0.0),
                            ("→ Direita", d, 0.0),
                            ("↑ Cima", 0.0, -d),
                            ("↓ Baixo", 0.0, d),
                        ] {
                            if ui.button(lbl).clicked() {
                                let _ = app.transform_selection(TransformReq {
                                    ids: ui_state.selected_ids.clone(),
                                    dx,
                                    dy,
                                    scale_x: None,
                                    scale_y: None,
                                    rotate_deg: None,
                                    pivot_x: None,
                                    pivot_y: None,
                                    skew_x_deg: None,
                                    skew_y_deg: None,
                                });
                            }
                        }
                    });
                    ui.separator();
                    if ui.button("Fechar").clicked() {
                        close_modal = true;
                    }
                });
        }

        ActiveModal::LayerEdit(layer_id) => {
            if let Some(layer) = app
                .active_tab()
                .doc
                .layers
                .iter()
                .find(|l| l.id == layer_id)
                .cloned()
            {
                let mut params = layer.params.clone();
                let mut sync_corner =
                    (params.laser1_corner_power_pct - params.laser1_work_power_pct).abs() < 0.01;
                egui::Window::new(format!("Editar Camada · {}", layer.name))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Modo:");
                            for (mode, lbl) in [
                                (WorkMode::Cut, "Corte"),
                                (WorkMode::Engrave, "Gravação"),
                                (WorkMode::Hole, "Furação"),
                            ] {
                                ui.selectable_value(&mut params.work_mode, mode, lbl);
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Velocidade (mm/s):");
                            ui.add(egui::DragValue::new(&mut params.speed_mms).range(1.0..=2000.0));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Potência Trabalho (%):");
                            ui.add(
                                egui::DragValue::new(&mut params.laser1_work_power_pct)
                                    .range(0.0..=100.0),
                            );
                        });
                        ui.checkbox(&mut sync_corner, "Potência de canto igual ao trabalho");
                        if sync_corner {
                            params.laser1_corner_power_pct = params.laser1_work_power_pct;
                        } else {
                            ui.horizontal(|ui| {
                                ui.label("Potência Canto (%):");
                                ui.add(
                                    egui::DragValue::new(&mut params.laser1_corner_power_pct)
                                        .range(0.0..=params.laser1_work_power_pct),
                                );
                            });
                        }
                        ui.checkbox(&mut params.air_blow, "Sopro de Ar (Air Blow)");
                        ui.checkbox(&mut params.is_output, "Habilitar saída nesta camada");
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Aplicar").color(BG_OBSIDIAN).strong(),
                                    )
                                    .fill(GOLD_PRIMARY),
                                )
                                .clicked()
                            {
                                if let Err(e) = app.update_layer_params(UpdateLayerReq {
                                    layer_id,
                                    params: params.clone(),
                                }) {
                                    ui_state.notify(ToastLevel::Warn, e);
                                } else {
                                    close_modal = true;
                                }
                            }
                            if ui.button("Fechar").clicked() {
                                close_modal = true;
                            }
                        });
                    });
                if !close_modal {
                    let _ = app.update_layer_params(UpdateLayerReq { layer_id, params });
                }
            } else {
                close_modal = true;
            }
        }

        ActiveModal::Export {
            mut format,
            mut only_selected,
            mut dpi,
        } => {
            egui::Window::new("Exportar Documento")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Formato:");
                        for fmt in ["svg", "dxf", "plt", "pdf", "ai", "eps", "png", "rd"] {
                            ui.selectable_value(&mut format, fmt.to_string(), fmt.to_uppercase());
                        }
                    });
                    ui.checkbox(&mut only_selected, "Exportar apenas objetos selecionados");
                    if format == "png" {
                        ui.horizontal(|ui| {
                            ui.label("DPI Raster:");
                            ui.add(egui::DragValue::new(&mut dpi).range(72..=1200));
                        });
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Escolher Destino e Exportar...").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_file_name(format!("{}.{}", app.active_tab().doc.name, format))
                                .save_file()
                            {
                                match app.export_document_to_path(bw_app::ExportToPathReq {
                                    path: path.to_string_lossy().to_string(),
                                    format: Some(format.clone()),
                                    only_output_layers: true,
                                    only_selected,
                                    selected_ids: ui_state.selected_ids.clone(),
                                    bounds_mode: None,
                                    eps_ps_level: None,
                                    eps_color_space: None,
                                    text_as_curves: Some(true),
                                    dpi: Some(dpi),
                                    transparent_bg: Some(false),
                                }) {
                                    Ok(_) => {
                                        ui_state.notify(ToastLevel::Success, "Exportado com sucesso.");
                                        close_modal = true;
                                    }
                                    Err(e) => ui_state.notify(ToastLevel::Warn, e),
                                }
                            }
                        }
                        if ui.button("Cancelar").clicked() {
                            close_modal = true;
                        }
                    });
                    if !close_modal {
                        ui_state.modal = Some(ActiveModal::Export {
                            format,
                            only_selected,
                            dpi,
                        });
                    }
                });
        }

        ActiveModal::MachineSetup => {
            egui::Window::new("Conexão da Controladora (LC-980S)")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.checkbox(&mut ui_state.machine_ui.simulate_offline, "Modo Simulação Offline");
                    ui.checkbox(&mut ui_state.machine_ui.use_udp, "Usar Rede UDP (40200 / 50200)");
                    if ui_state.machine_ui.use_udp {
                        ui.horizontal(|ui| {
                            ui.label("IP:");
                            ui.text_edit_singleline(&mut ui_state.machine_ui.udp_ip);
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.label("Porta COM:");
                            ui.text_edit_singleline(&mut ui_state.machine_ui.port_name);
                        });
                    }
                    ui.separator();
                    if ui.button("Fechar").clicked() {
                        close_modal = true;
                    }
                });
        }

        ActiveModal::About => {
            egui::Window::new("Sobre o BeeWorks")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(RichText::new("BeeWorks Native GPU").color(GOLD_PRIMARY).strong());
                    ui.label(
                        RichText::new("Interface 100% nativa em Rust (eframe/egui) sobre bw-cad, bw-cam, bw-import, bw-comm e bw-protocol.")
                            .color(INK_SECONDARY)
                            .size(12.0),
                    );
                    ui.label(
                        RichText::new("Protocolo validado: FTDI / UDP PhSoft34 (LC-980S)")
                            .color(INK_MUTED)
                            .size(11.0),
                    );
                    ui.add_space(6.0);
                    if ui.button("Fechar").clicked() {
                        close_modal = true;
                    }
                });
        }
    }

    if close_modal {
        ui_state.modal = None;
    }
}

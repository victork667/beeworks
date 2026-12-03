use crate::machine_worker::{MachineTask, MachineWorkerHandle};
use crate::theme::{
    color_from_hex, BG_ELEVATED, BG_GRAPHITE, BG_OBSIDIAN, BORDER_HAIR, GOLD_PRIMARY, GOLD_TINT,
    INK_MUTED, INK_PRIMARY, INK_SECONDARY, STATE_ALERT, STATE_PREVIEW, STATE_READY,
};
use crate::ui_state::{ActiveModal, DockTab, ToastLevel, UiState};
use bw_app::{
    AppState, DeleteInternalDocReq, GuardedMachineActionReq, MachineConnectReq,
    MachineLifecycleState, MoveLayerReq, SafeWriteRegisterReq, ToggleLayerOutputReq,
};
use eframe::egui::{self, RichText, Stroke, Vec2};

pub fn show_right_dock(
    ui: &mut egui::Ui,
    app: &mut AppState,
    ui_state: &mut UiState,
    worker: &mut MachineWorkerHandle,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (tab, label) in [
            (DockTab::Layers, "Camadas"),
            (DockTab::Cam, "CAM"),
            (DockTab::Machine, "Máquina"),
            (DockTab::SketchVars, "Sketch"),
        ] {
            let active = ui_state.dock_tab == tab;
            let fill = if active { GOLD_TINT } else { BG_ELEVATED };
            let stroke = if active {
                Stroke::new(1.0, GOLD_PRIMARY)
            } else {
                Stroke::new(1.0, BORDER_HAIR)
            };
            let txt = if active { GOLD_PRIMARY } else { INK_SECONDARY };
            if ui
                .add(
                    egui::Button::new(RichText::new(label).color(txt).size(11.5).strong())
                        .fill(fill)
                        .stroke(stroke),
                )
                .clicked()
            {
                ui_state.dock_tab = tab;
            }
        }
    });
    ui.separator();

    egui::ScrollArea::vertical().show(ui, |ui| match ui_state.dock_tab {
        DockTab::Layers => show_layers_panel(ui, app, ui_state),
        DockTab::Cam => show_cam_panel(ui, app, ui_state),
        DockTab::Machine => show_machine_panel(ui, app, ui_state, worker),
        DockTab::SketchVars => show_sketch_panel(ui, app, ui_state),
    });
}

fn show_layers_panel(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    ui.label(
        RichText::new("Camadas do Trabalho")
            .color(GOLD_PRIMARY)
            .strong()
            .size(12.5),
    );
    ui.add_space(4.0);

    let layers = app.active_tab().doc.layers.clone();
    for layer in &layers {
        let color = color_from_hex(&layer.color_hex);
        let p = &layer.params;
        egui::Frame::new()
            .fill(BG_ELEVATED)
            .stroke(Stroke::new(1.0, BORDER_HAIR))
            .corner_radius(3.0)
            .inner_margin(7)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (sw_rect, _) =
                        ui.allocate_exact_size(Vec2::new(12.0, 12.0), egui::Sense::hover());
                    ui.painter().rect_filled(sw_rect, 2.0, color);
                    ui.label(RichText::new(&layer.name).strong().color(INK_PRIMARY).size(12.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut out = p.is_output;
                        if ui.checkbox(&mut out, "Saída").changed() {
                            let _ = app.toggle_layer_output(ToggleLayerOutputReq {
                                layer_id: layer.id,
                                is_output: out,
                            });
                        }
                    });
                });
                ui.label(
                    RichText::new(format!(
                        "{:?} · {:.0} mm/s · {:.0}%/{:.0}%",
                        p.work_mode,
                        p.speed_mms,
                        p.laser1_work_power_pct,
                        p.laser1_corner_power_pct
                    ))
                    .color(INK_SECONDARY)
                    .size(11.0),
                );
                ui.horizontal(|ui| {
                    if ui.small_button("Editar").clicked() {
                        ui_state.modal = Some(ActiveModal::LayerEdit(layer.id));
                    }
                    if ui.small_button("↑").clicked() {
                        let _ = app.move_layer_order(MoveLayerReq {
                            layer_id: layer.id,
                            delta: -1,
                        });
                    }
                    if ui.small_button("↓").clicked() {
                        let _ = app.move_layer_order(MoveLayerReq {
                            layer_id: layer.id,
                            delta: 1,
                        });
                    }
                });
            });
        ui.add_space(4.0);
    }

    ui.separator();
    ui.label(
        RichText::new(format!("Objetos na mesa: {}", app.active_tab().doc.entities.len()))
            .color(INK_MUTED)
            .size(11.0),
    );
}

fn show_cam_panel(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    ui.label(
        RichText::new("Planejador CAM & Simulador")
            .color(GOLD_PRIMARY)
            .strong()
            .size(12.5),
    );
    ui.add_space(4.0);

    ui.checkbox(&mut ui_state.cam_inside_first, "Cortar furos internos primeiro (In-to-Out)");
    ui.checkbox(&mut ui_state.cam_use_two_opt, "Otimizar deslocamentos em vazio (2-Opt)");
    ui.horizontal(|ui| {
        ui.label("Kerf (mm):");
        ui.add(egui::DragValue::new(&mut ui_state.cam_kerf_mm).range(0.0..=2.0).speed(0.02));
        ui.label("Lead (mm):");
        ui.add(egui::DragValue::new(&mut ui_state.cam_lead_mm).range(0.0..=10.0).speed(0.2));
    });
    ui.horizontal(|ui| {
        ui.label("Lead-In:");
        for (lk, lbl) in [
            (bw_cam::LeadType::None, "Nenhum"),
            (bw_cam::LeadType::Line, "Reta"),
            (bw_cam::LeadType::Arc90, "Arco"),
        ] {
            ui.selectable_value(&mut ui_state.cam_lead_kind, lk, lbl);
        }
    });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(RichText::new("Gerar Plano CAM").color(BG_OBSIDIAN).strong())
                    .fill(GOLD_PRIMARY),
            )
            .clicked()
        {
            let _ = app.run_cam_plan(bw_app::CamRunReq {
                inside_first: ui_state.cam_inside_first,
                algorithm: if ui_state.cam_use_two_opt {
                    bw_cam::SortAlgorithm::TwoOpt
                } else {
                    bw_cam::SortAlgorithm::NearestNeighbor
                },
                auto_start_point: true,
                lead_kind: ui_state.cam_lead_kind,
                lead_in_mm: ui_state.cam_lead_mm,
                lead_out_mm: ui_state.cam_lead_mm * 0.5,
                kerf_mm: ui_state.cam_kerf_mm,
                hourly_rate: app.hourly_rate,
                material_cost_m2: app.material_cost_m2,
                origin_mode: bw_cam::JobOriginMode::TopLeftOfJob,
            });
            ui_state.notify(ToastLevel::Success, "Plano CAM recalculado.");
        }
        if ui.button("Compilar PhSoft34").clicked() {
            match app.compile_current_job() {
                Ok(summary) => {
                    ui_state.compiled_summary = Some(summary);
                    ui_state.notify(ToastLevel::Success, "Stream PhSoft34 compilado.");
                }
                Err(e) => ui_state.notify(ToastLevel::Warn, e),
            }
        }
    });

    if let Some(plan) = app.active_tab().cam_plan.clone() {
        let st = &plan.stats;
        ui.add_space(6.0);
        egui::Frame::new()
            .fill(BG_ELEVATED)
            .stroke(Stroke::new(1.0, BORDER_HAIR))
            .inner_margin(8)
            .show(ui, |ui| {
                ui.label(RichText::new(format!("Corte: {:.2} mm", st.total_cut_mm)).size(11.5));
                ui.label(RichText::new(format!("Gravação: {:.2} mm", st.total_engrave_mm)).size(11.5));
                ui.label(
                    RichText::new(format!(
                        "Vazio: {:.2} mm ({} saltos, -{:.1}%)",
                        st.total_rapid_mm, st.rapid_jump_count, st.two_opt_savings_pct
                    ))
                    .size(11.5),
                );
                ui.label(
                    RichText::new(format!(
                        "Tempo Estimado: {:.1} s  |  Custo: R$ {:.2}",
                        st.estimated_total_time_s, plan.cost.total_cost
                    ))
                    .color(STATE_READY)
                    .strong()
                    .size(11.5),
                );
                ui.label(
                    RichText::new(format!("Problemas bloqueantes: {}", plan.blocking_error_count))
                        .color(if plan.blocking_error_count == 0 {
                            STATE_READY
                        } else {
                            STATE_ALERT
                        })
                        .size(11.5),
                );
                if plan.blocking_error_count > 0 && ui.small_button("Auto-Corrigir Defeitos").clicked() {
                    let _ = app.auto_fix_geometry();
                }
            });

        ui.add_space(6.0);
        ui.label(RichText::new("Simulação no Canvas").color(STATE_PREVIEW).strong().size(12.0));
        ui.horizontal(|ui| {
            let play_lbl = if ui_state.sim_playing { "⏸ Pausar" } else { "▶ Simular" };
            if ui.small_button(play_lbl).clicked() {
                ui_state.sim_playing = !ui_state.sim_playing;
            }
            if ui.small_button("⏹ Zerar").clicked() {
                ui_state.sim_playing = false;
                ui_state.sim_progress = 0.0;
            }
        });
        ui.add(egui::Slider::new(&mut ui_state.sim_progress, 0.0..=1.0).text("Progresso"));
    }

    if let Some(sum) = &ui_state.compiled_summary {
        ui.add_space(6.0);
        egui::Frame::new()
            .fill(BG_GRAPHITE)
            .stroke(Stroke::new(1.0, BORDER_HAIR))
            .inner_margin(7)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!(
                        "PhSoft34: {} bytes em {} pacotes (<= 1024 B)",
                        sum.raw_bytes_len, sum.packet_count
                    ))
                    .color(GOLD_PRIMARY)
                    .size(11.0),
                );
            });
    }
}

fn show_machine_panel(
    ui: &mut egui::Ui,
    app: &mut AppState,
    ui_state: &mut UiState,
    worker: &mut MachineWorkerHandle,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Controladora DSP LC-980S")
                .color(GOLD_PRIMARY)
                .strong()
                .size(12.5),
        );
        if worker.busy {
            ui.spinner();
        }
    });
    ui.add_space(4.0);

    ui.checkbox(&mut ui_state.machine_ui.simulate_offline, "Modo Simulação Offline");
    ui.checkbox(&mut ui_state.machine_ui.use_udp, "Usar Rede UDP (40200/50200)");

    if ui_state.machine_ui.use_udp {
        ui.horizontal(|ui| {
            ui.label("IP UDP:");
            ui.add(egui::TextEdit::singleline(&mut ui_state.machine_ui.udp_ip).desired_width(120.0));
        });
    } else {
        ui.horizontal(|ui| {
            if ui.small_button("Buscar Portas").clicked() {
                if let Ok(ports) = AppState::scan_serial_ports() {
                    ui_state.machine_ui.detected_ports =
                        ports.into_iter().map(|p| p.port_name).collect();
                    if let Some(first) = ui_state.machine_ui.detected_ports.first() {
                        ui_state.machine_ui.port_name = first.clone();
                    }
                }
            }
            ui.label("Porta:");
            ui.add(egui::TextEdit::singleline(&mut ui_state.machine_ui.port_name).desired_width(72.0));
        });
    }

    let is_connected = app.machine_status.state != MachineLifecycleState::Disconnected;
    ui.horizontal(|ui| {
        if !is_connected {
            if ui
                .add_enabled(
                    !worker.busy,
                    egui::Button::new(RichText::new("Conectar (Leitura)").color(BG_OBSIDIAN).strong())
                        .fill(STATE_READY),
                )
                .clicked()
            {
                worker.send(
                    MachineTask::Connect(MachineConnectReq {
                        mode: if ui_state.machine_ui.use_udp {
                            "udp".to_string()
                        } else {
                            "usb".to_string()
                        },
                        usb_port: if ui_state.machine_ui.use_udp {
                            None
                        } else {
                            Some(ui_state.machine_ui.port_name.clone())
                        },
                        udp_ip: if ui_state.machine_ui.use_udp {
                            Some(ui_state.machine_ui.udp_ip.clone())
                        } else {
                            None
                        },
                        timeout_ms: Some(800),
                        simulate_offline: Some(ui_state.machine_ui.simulate_offline),
                    }),
                    Some(ui.ctx().clone()),
                );
            }
        } else if ui.add_enabled(!worker.busy, egui::Button::new("Desconectar")).clicked() {
            worker.send(MachineTask::Disconnect, Some(ui.ctx().clone()));
        }
    });

    ui.add_space(4.0);
    egui::Frame::new()
        .fill(BG_ELEVATED)
        .stroke(Stroke::new(1.0, BORDER_HAIR))
        .inner_margin(7)
        .show(ui, |ui| {
            let ms = &app.machine_status;
            ui.label(
                RichText::new(format!(
                    "Estado: {:?}  ·  {}",
                    ms.state,
                    ms.endpoint.as_deref().unwrap_or("Offline")
                ))
                .color(if is_connected { STATE_READY } else { INK_MUTED })
                .size(11.5),
            );
            ui.label(
                RichText::new(format!(
                    "Chave: {}  ·  Cabeça: ({:.2}, {:.2}) mm",
                    ms.machine_key.as_deref().unwrap_or("---"),
                    ms.head_x_mm.unwrap_or(0.0),
                    ms.head_y_mm.unwrap_or(0.0)
                ))
                .monospace()
                .size(11.0),
            );
        });

    ui.add_space(6.0);
    // Emergency STOP never gated
    if ui
        .add_enabled(
            !worker.busy,
            egui::Button::new(RichText::new("■ STOP IMEDIATO").color(BG_OBSIDIAN).strong())
                .fill(STATE_ALERT),
        )
        .clicked()
    {
        worker.send(
            MachineTask::ExecuteGuarded {
                req: GuardedMachineActionReq {
                    action: "stop".to_string(),
                    axis: None,
                    delta_mm: None,
                    doc_name: None,
                    confirmed_by_operator: true,
                },
                doc_snapshot: None,
            },
            Some(ui.ctx().clone()),
        );
    }

    ui.add_space(4.0);
    ui.checkbox(
        &mut ui_state.machine_ui.confirmed_by_operator,
        RichText::new("Confirmar comandos físicos na máquina")
            .color(GOLD_PRIMARY)
            .size(11.5),
    );

    let confirmed = is_connected && ui_state.machine_ui.confirmed_by_operator && !worker.busy;
    ui.add_enabled_ui(confirmed, |ui| {
        ui.horizontal(|ui| {
            ui.label("Nome na Placa:");
            ui.add(
                egui::TextEdit::singleline(&mut ui_state.machine_ui.download_name)
                    .desired_width(90.0),
            );
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("↑ Enviar Arquivo").color(BG_OBSIDIAN).strong())
                        .fill(GOLD_PRIMARY),
                )
                .clicked()
            {
                worker.send(
                    MachineTask::ExecuteGuarded {
                        req: GuardedMachineActionReq {
                            action: "download".to_string(),
                            axis: None,
                            delta_mm: None,
                            doc_name: Some(ui_state.machine_ui.download_name.clone()),
                            confirmed_by_operator: true,
                        },
                        doc_snapshot: Some(Box::new((
                            app.active_tab().doc.clone(),
                            app.active_tab().cam_plan.clone(),
                        ))),
                    },
                    Some(ui.ctx().clone()),
                );
            }
            for (act, lbl) in [
                ("run_box", "Box"),
                ("start", "▶ Iniciar"),
                ("pause", "⏸ Pausar"),
                ("datum", "⌂ Origem"),
                ("pulse", "⚡ Pulso"),
            ] {
                if ui.small_button(lbl).clicked() {
                    worker.send(
                        MachineTask::ExecuteGuarded {
                            req: GuardedMachineActionReq {
                                action: act.to_string(),
                                axis: None,
                                delta_mm: None,
                                doc_name: Some(ui_state.machine_ui.download_name.clone()),
                                confirmed_by_operator: true,
                            },
                            doc_snapshot: if act == "run_box" || act == "start" {
                                Some(Box::new((
                                    app.active_tab().doc.clone(),
                                    app.active_tab().cam_plan.clone(),
                                )))
                            } else {
                                None
                            },
                        },
                        Some(ui.ctx().clone()),
                    );
                }
            }
        });

        ui.horizontal(|ui| {
            ui.label("Jog (mm):");
            ui.add(egui::DragValue::new(&mut ui_state.machine_ui.jog_step_mm).range(0.1..=200.0));
            let step = ui_state.machine_ui.jog_step_mm;
            for (axis, delta, lbl) in [
                ("X", -step, "←X"),
                ("X", step, "X→"),
                ("Y", -step, "↑Y"),
                ("Y", step, "Y↓"),
            ] {
                if ui.small_button(lbl).clicked() {
                    worker.send(
                        MachineTask::ExecuteGuarded {
                            req: GuardedMachineActionReq {
                                action: "jog".to_string(),
                                axis: Some(axis.to_string()),
                                delta_mm: Some(delta),
                                doc_name: None,
                                confirmed_by_operator: true,
                            },
                            doc_snapshot: None,
                        },
                        Some(ui.ctx().clone()),
                    );
                }
            }
        });
    });

    ui.separator();
    ui.collapsing("Arquivos Internos & Registradores", |ui| {
        for doc in &app.machine_docs {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("#{} · {} ({} B)", doc.slot, doc.name, doc.size_bytes))
                        .size(11.0),
                );
                if ui.add_enabled(confirmed, egui::Button::new("Excluir").small()).clicked() {
                    worker.send(
                        MachineTask::DeleteInternalDoc(DeleteInternalDocReq {
                            slot: doc.slot,
                            confirmed_by_operator: true,
                        }),
                        Some(ui.ctx().clone()),
                    );
                }
            });
        }
        if ui.add_enabled(is_connected && !worker.busy, egui::Button::new("Capturar Backup Registradores").small()).clicked() {
            worker.send(
                MachineTask::CaptureBackup(Some("Snapshot Nativo".to_string())),
                Some(ui.ctx().clone()),
            );
        }
        ui.horizontal(|ui| {
            ui.label("Reg:");
            ui.add(egui::TextEdit::singleline(&mut ui_state.machine_ui.reg_addr_hex).desired_width(54.0));
            ui.label("Val:");
            ui.add(egui::TextEdit::singleline(&mut ui_state.machine_ui.reg_val_str).desired_width(60.0));
            if ui.add_enabled(confirmed, egui::Button::new("Gravar").small()).clicked() {
                if let (Ok(reg), Ok(val)) = (
                    u16::from_str_radix(ui_state.machine_ui.reg_addr_hex.trim_start_matches("0x"), 16),
                    ui_state.machine_ui.reg_val_str.trim().parse::<u32>(),
                ) {
                    worker.send(
                        MachineTask::WriteRegisterSafe(SafeWriteRegisterReq {
                            register: reg,
                            value: val,
                            confirmed_by_operator: true,
                        }),
                        Some(ui.ctx().clone()),
                    );
                }
            }
        });
    });

    ui.collapsing("Wire Log RX/TX", |ui| {
        for entry in app.machine_status.wire_log.iter().rev().take(15) {
            ui.label(
                RichText::new(format!("[{}] {} — {}", entry.direction, entry.command, entry.detail))
                    .monospace()
                    .color(INK_SECONDARY)
                    .size(10.5),
            );
        }
    });
}

fn show_sketch_panel(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    ui.label(
        RichText::new("Variáveis Globais & Sketch Paramétrico")
            .color(GOLD_PRIMARY)
            .strong()
            .size(12.5),
    );
    ui.add_space(6.0);

    let vars = app.active_tab().global_vars.clone();
    for v in &vars {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&v.name).color(STATE_PREVIEW).monospace().size(11.5));
            ui.label(RichText::new(format!("= {:.2} mm", v.value_mm)).color(INK_PRIMARY).size(11.5));
            if ui.small_button("×").clicked() {
                app.delete_global_var(&v.name);
            }
        });
    }

    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut ui_state.tool_cfg.new_var_name).desired_width(82.0));
        ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.new_var_val).speed(0.5));
        if ui.small_button("+ Var").clicked() {
            let _ = app.upsert_global_var(bw_app::SketchVariableReq {
                name: ui_state.tool_cfg.new_var_name.clone(),
                value_mm: ui_state.tool_cfg.new_var_val,
                description: None,
            });
        }
    });

    ui.separator();
    ui.label(RichText::new("Modo Sketch 2D").color(GOLD_PRIMARY).size(12.0));
    let has_sketch = app.active_tab().sketch.is_some();
    ui.horizontal(|ui| {
        if !has_sketch {
            if ui.small_button("Abrir Sketch").clicked() {
                app.create_or_open_sketch(false);
            }
            if ui.small_button("Preset Placa").clicked() {
                app.create_or_open_sketch(true);
            }
        } else {
            if ui.small_button("Resolver & Sincronizar").clicked() {
                app.solve_and_sync_sketch();
            }
            if ui.small_button("Fechar Sketch").clicked() {
                app.close_sketch();
            }
        }
    });

    ui.separator();
    ui.label(RichText::new("Restrições Rápidas (Seleção)").color(INK_SECONDARY).size(11.5));
    let has_sel = !ui_state.selected_ids.is_empty();
    ui.add_enabled_ui(has_sel, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (op, lbl) in [
                (bw_app::QuickConstraintOp::Horizontal, "Horizontal"),
                (bw_app::QuickConstraintOp::Vertical, "Vertical"),
                (bw_app::QuickConstraintOp::EqualSize, "Igual"),
                (bw_app::QuickConstraintOp::Concentric, "Concêntrico"),
            ] {
                if ui.small_button(lbl).clicked() {
                    match app.apply_quick_constraint(bw_app::QuickConstraintReq {
                        op,
                        entity_ids: ui_state.selected_ids.clone(),
                    }) {
                        Ok(_) => ui_state.notify(ToastLevel::Success, format!("Restrição {lbl} aplicada.")),
                        Err(e) => ui_state.notify(ToastLevel::Warn, e),
                    }
                }
            }
        });
    });

    ui.separator();
    ui.label(RichText::new("Pipeline Raster (Dithering GPU)").color(GOLD_PRIMARY).size(12.0));
    if let Some(rid) = ui_state.selected_raster_id {
        if let Some(raster) = app.active_tab().doc.rasters.iter().find(|r| r.id == rid).cloned() {
            let mut p = raster.pipeline.clone();
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.label("Brilho:");
                changed |= ui.add(egui::Slider::new(&mut p.brightness, -1.0..=1.0)).changed();
            });
            ui.horizontal(|ui| {
                ui.label("Contraste:");
                changed |= ui.add(egui::Slider::new(&mut p.contrast, 0.2..=2.5)).changed();
            });
            changed |= ui.checkbox(&mut p.invert, "Inverter").changed();
            ui.horizontal(|ui| {
                ui.label("Algoritmo:");
                for (alg, lbl) in [
                    (bw_cad::DitherAlgorithm::FloydSteinberg, "Floyd"),
                    (bw_cad::DitherAlgorithm::Atkinson, "Atkinson"),
                    (bw_cad::DitherAlgorithm::Threshold, "Limiar"),
                ] {
                    if ui.selectable_label(p.dither == alg, lbl).clicked() {
                        p.dither = alg;
                        changed = true;
                    }
                }
            });
            if changed {
                let _ = app.update_raster_pipeline(bw_app::UpdateRasterPipelineReq {
                    id: rid,
                    brightness: p.brightness,
                    contrast: p.contrast,
                    invert: p.invert,
                    dither: p.dither,
                    dot_size_mm: p.dot_size_mm,
                });
            }
        }
    } else {
        ui.label(
            RichText::new("Selecione uma imagem raster no canvas para ajustar dithering e contraste.")
                .color(INK_MUTED)
                .size(11.0),
        );
    }
}

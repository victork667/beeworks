use crate::machine_worker::{MachineTask, MachineWorkerHandle};
use crate::theme::{
    color_from_hex, BG_ELEVATED, BG_OBSIDIAN, BORDER_HAIR, GOLD_HOVER, GOLD_PRIMARY, GOLD_TINT,
    INK_MUTED, INK_PRIMARY, INK_SECONDARY, STATE_ALERT, STATE_READY,
};
use crate::ui::bars::{open_array_modal, open_sketch_modal, run_cam_now};
use crate::ui::icons::{draw_bee_hex, draw_honeycomb_watermark};
use crate::ui_state::{ActiveModal, ArrayTab, DockTab, MachineTab, ToastLevel, UiState};
use bw_app::{
    AlignOpDto, AlignReq, AppState, AssignLayerReq, BooleanOpDto, BooleanReq,
    DistributeOpDto, DistributeReq, EntityFlagsReq, GuardedMachineActionReq, MachineConnectReq,
    MachineLifecycleState, MoveLayerReq, QuickConstraintOp, QuickConstraintReq, RenameEntityReq,
    ToggleLayerOutputReq, UpdateRasterPipelineReq,
};
use bw_cad::DitherAlgorithm;
use bw_cam::JobOriginMode;
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

pub fn show_right_dock(
    ui: &mut egui::Ui,
    app: &mut AppState,
    ui_state: &mut UiState,
    worker: &mut MachineWorkerHandle,
) {
    let ent_count = app.active_tab().doc.entities.len();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (tab, label) in [
            (DockTab::Laser, "Laser".to_string()),
            (DockTab::Objects, format!("Objetos ({ent_count})")),
            (DockTab::Align, "Alinhar".to_string()),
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
                    egui::Button::new(RichText::new(label).color(txt).size(11.0).strong())
                        .fill(fill)
                        .stroke(stroke),
                )
                .clicked()
            {
                ui_state.dock_tab = tab;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button("»")
                .on_hover_text("Recolher painel Laser & Camadas (F9)")
                .clicked()
            {
                ui_state.right_dock_collapsed = true;
            }
        });
    });
    ui.add_space(4.0);

    match ui_state.dock_tab {
        DockTab::Laser => show_laser_dock(ui, app, ui_state, worker),
        DockTab::Objects => show_objects_dock(ui, app, ui_state),
        DockTab::Align => show_align_dock(ui, app, ui_state),
    }
}

fn show_laser_dock(
    ui: &mut egui::Ui,
    app: &mut AppState,
    ui_state: &mut UiState,
    worker: &mut MachineWorkerHandle,
) {
    ui.horizontal(|ui| {
        let (hr, _) = ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
        draw_bee_hex(ui.painter(), hr.center(), 4.8, GOLD_PRIMARY, 1.3);
        ui.label(
            RichText::new("Camadas (Ordem de Corte)")
                .color(INK_PRIMARY)
                .strong()
                .size(11.5),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new("Duplo clique: editar")
                    .color(INK_MUTED)
                    .size(10.0),
            );
        });
    });

    let avail_h = ui.available_height();
    let layers_box_h = (avail_h * 0.34).clamp(135.0, 230.0);

    egui::Frame::new()
        .fill(BG_OBSIDIAN)
        .stroke(Stroke::new(1.0, BORDER_HAIR))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::same(4))
        .show(ui, |ui| {
            ui.set_min_height(layers_box_h);
            ui.set_max_height(layers_box_h);
            draw_honeycomb_watermark(ui.painter(), ui.max_rect());

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_sized(
                    [28.0, 17.0],
                    egui::Label::new(RichText::new("Cor").color(INK_MUTED).size(10.0)),
                );
                ui.add_sized(
                    [72.0, 17.0],
                    egui::Label::new(RichText::new("Modo").color(INK_MUTED).size(10.0)),
                );
                ui.add_sized(
                    [44.0, 17.0],
                    egui::Label::new(RichText::new("Vel.").color(INK_MUTED).size(10.0)),
                );
                ui.add_sized(
                    [38.0, 17.0],
                    egui::Label::new(RichText::new("Pot.").color(INK_MUTED).size(10.0)),
                );
                ui.add_sized(
                    [46.0, 17.0],
                    egui::Label::new(RichText::new("Saída").color(INK_MUTED).size(10.0)),
                );
            });
            ui.separator();

            let layers = app.active_tab().doc.layers.clone();
            egui::ScrollArea::vertical()
                .id_salt("layers_table_scroll")
                .show(ui, |ui| {
                    for layer in &layers {
                        let selected = ui_state.selected_layer_id == layer.id;
                        let col = color_from_hex(&layer.color_hex);
                        let p = &layer.params;
                        let row_fill = if selected {
                            GOLD_TINT
                        } else {
                            Color32::TRANSPARENT
                        };
                        let row_resp = egui::Frame::new()
                            .fill(row_fill)
                            .corner_radius(2.0)
                            .inner_margin(egui::Margin::symmetric(3, 3))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let (sw_r, _) = ui.allocate_exact_size(
                                        Vec2::new(22.0, 13.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(sw_r, 2.0, col);

                                    let mode_lbl = match p.work_mode {
                                        bw_protocol::WorkMode::Cut => "Cut",
                                        bw_protocol::WorkMode::Engrave => "Engrave",
                                        bw_protocol::WorkMode::Hole => "Hole",
                                        bw_protocol::WorkMode::CenterHole => "CenterHole",
                                        bw_protocol::WorkMode::EngraveThenCut => "Engr+Cut",
                                    };
                                    ui.add_sized(
                                        [72.0, 17.0],
                                        egui::Label::new(
                                            RichText::new(mode_lbl)
                                                .color(INK_PRIMARY)
                                                .size(11.0),
                                        ),
                                    );
                                    ui.add_sized(
                                        [44.0, 17.0],
                                        egui::Label::new(
                                            RichText::new(format!("{:.1}", p.speed_mms))
                                                .monospace()
                                                .color(INK_SECONDARY)
                                                .size(11.0),
                                        ),
                                    );
                                    ui.add_sized(
                                        [38.0, 17.0],
                                        egui::Label::new(
                                            RichText::new(format!("{:.0}%", p.laser1_work_power_pct))
                                                .monospace()
                                                .color(GOLD_HOVER)
                                                .size(11.0),
                                        ),
                                    );

                                    // Desktop pill output toggle switch
                                    let pill_sz = Vec2::new(42.0, 17.0);
                                    let (pill_r, pill_resp) =
                                        ui.allocate_exact_size(pill_sz, egui::Sense::click());
                                    let bg = if p.is_output {
                                        Color32::from_rgb(0x13, 0x35, 0x32)
                                    } else {
                                        BG_ELEVATED
                                    };
                                    let brd = if p.is_output { STATE_READY } else { BORDER_HAIR };
                                    ui.painter().rect(
                                        pill_r,
                                        8.5,
                                        bg,
                                        Stroke::new(1.0, brd),
                                        egui::StrokeKind::Inside,
                                    );
                                    let knob_x = if p.is_output {
                                        pill_r.min.x + 8.5
                                    } else {
                                        pill_r.max.x - 8.5
                                    };
                                    ui.painter().circle_filled(
                                        egui::Pos2::new(knob_x, pill_r.center().y),
                                        4.5,
                                        if p.is_output { STATE_READY } else { INK_MUTED },
                                    );
                                    let txt_x = if p.is_output {
                                        pill_r.max.x - 14.0
                                    } else {
                                        pill_r.min.x + 14.0
                                    };
                                    ui.painter().text(
                                        egui::Pos2::new(txt_x, pill_r.center().y),
                                        egui::Align2::CENTER_CENTER,
                                        if p.is_output { "ON" } else { "OFF" },
                                        egui::FontId::proportional(9.0),
                                        if p.is_output { STATE_READY } else { INK_MUTED },
                                    );
                                    if pill_resp.clicked() {
                                        let _ = app.toggle_layer_output(ToggleLayerOutputReq {
                                            layer_id: layer.id,
                                            is_output: !p.is_output,
                                        });
                                    }
                                });
                            })
                            .response
                            .interact(egui::Sense::click());

                        if row_resp.clicked() {
                            ui_state.selected_layer_id = layer.id;
                            ui_state.active_pen_index = layer.params.pen_index;
                        }
                        if row_resp.double_clicked() {
                            ui_state.selected_layer_id = layer.id;
                            ui_state.modal = Some(ActiveModal::LayerEdit(layer.id));
                        }
                    }
                });
        });

    ui.add_space(3.0);
    ui.columns(3, |cols| {
        let sel_id = ui_state.selected_layer_id;
        if cols[0]
            .add_sized([cols[0].available_width(), 23.0], egui::Button::new("Subir"))
            .clicked()
        {
            let _ = app.move_layer_order(MoveLayerReq {
                layer_id: sel_id,
                delta: -1,
            });
        }
        if cols[1]
            .add_sized([cols[1].available_width(), 23.0], egui::Button::new("Descer"))
            .clicked()
        {
            let _ = app.move_layer_order(MoveLayerReq {
                layer_id: sel_id,
                delta: 1,
            });
        }
        if cols[2]
            .add_sized([cols[2].available_width(), 23.0], egui::Button::new("Editar"))
            .clicked()
        {
            ui_state.modal = Some(ActiveModal::LayerEdit(sel_id));
        }
    });

    ui.add_space(5.0);
    ui.separator();

    // Machine Control section matching RightDock.tsx
    egui::ScrollArea::vertical()
        .id_salt("machine_scroll")
        .show(ui, |ui| {
            let is_connected = app.machine_status.state != MachineLifecycleState::Disconnected;
            let is_paused = app
                .machine_status
                .work_state
                .as_deref()
                .map(|w| w.to_lowercase().contains("pausad"))
                .unwrap_or(false);

            ui.horizontal(|ui| {
                let (hr, _) = ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
                draw_bee_hex(ui.painter(), hr.center(), 4.8, GOLD_PRIMARY, 1.3);
                ui.label(
                    RichText::new("Controle da Máquina")
                        .color(INK_PRIMARY)
                        .strong()
                        .size(11.5),
                );
                if worker.busy {
                    ui.spinner();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let st_txt = if is_connected {
                        format!(
                            "{} ({:?})",
                            app.machine_status.machine_key.as_deref().unwrap_or("Online"),
                            app.machine_status.state
                        )
                    } else {
                        "Modo Seguro".to_string()
                    };
                    let st_col = if is_connected { STATE_READY } else { INK_MUTED };
                    ui.label(RichText::new(st_txt).monospace().color(st_col).size(10.0));
                });
            });
            ui.add_space(4.0);

            let ctx = ui.ctx().clone();

            // Row 1: Buscar USB | Combo | On/Off
            ui.horizontal(|ui| {
                if ui.small_button("Buscar USB").clicked() {
                    if let Ok(ports) = AppState::scan_serial_ports() {
                        ui_state.machine_ui.detected_ports =
                            ports.into_iter().map(|p| p.port_name).collect();
                        if let Some(first) = ui_state.machine_ui.detected_ports.first() {
                            ui_state.machine_ui.port_name = first.clone();
                            ui_state.machine_ui.use_udp = false;
                            ui_state.machine_ui.simulate_offline = false;
                        }
                    }
                }
                let target_lbl = if ui_state.machine_ui.simulate_offline {
                    "Simulador Offline (968869)".to_string()
                } else if ui_state.machine_ui.use_udp {
                    format!("UDP: {}", ui_state.machine_ui.udp_ip)
                } else {
                    format!("USB: {} (FTDI)", ui_state.machine_ui.port_name)
                };
                egui::ComboBox::from_id_salt("conn_target_combo")
                    .selected_text(target_lbl)
                    .width(156.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                !ui_state.machine_ui.use_udp
                                    && !ui_state.machine_ui.simulate_offline
                                    && ui_state.machine_ui.port_name == "COM5",
                                "USB: COM5 (FTDI)",
                            )
                            .clicked()
                        {
                            ui_state.machine_ui.use_udp = false;
                            ui_state.machine_ui.simulate_offline = false;
                            ui_state.machine_ui.port_name = "COM5".to_string();
                        }
                        for p in &ui_state.machine_ui.detected_ports {
                            if p != "COM5"
                                && ui
                                    .selectable_label(
                                        !ui_state.machine_ui.use_udp
                                            && !ui_state.machine_ui.simulate_offline
                                            && ui_state.machine_ui.port_name == *p,
                                        format!("USB: {p}"),
                                    )
                                    .clicked()
                            {
                                ui_state.machine_ui.use_udp = false;
                                ui_state.machine_ui.simulate_offline = false;
                                ui_state.machine_ui.port_name = p.clone();
                            }
                        }
                        if ui
                            .selectable_label(
                                ui_state.machine_ui.use_udp && !ui_state.machine_ui.simulate_offline,
                                format!("UDP: {}", ui_state.machine_ui.udp_ip),
                            )
                            .clicked()
                        {
                            ui_state.machine_ui.use_udp = true;
                            ui_state.machine_ui.simulate_offline = false;
                        }
                        if ui
                            .selectable_label(
                                ui_state.machine_ui.simulate_offline,
                                "Simulador Offline (968869)",
                            )
                            .clicked()
                        {
                            ui_state.machine_ui.simulate_offline = true;
                        }
                    });
                let conn_lbl = if is_connected { "Off" } else { "On" };
                if ui
                    .add_enabled(
                        !worker.busy,
                        egui::Button::new(
                            RichText::new(conn_lbl)
                                .color(if is_connected { STATE_READY } else { INK_PRIMARY })
                                .size(11.0),
                        )
                        .small(),
                    )
                    .on_hover_text(if is_connected {
                        "Desconectar sessão segura"
                    } else {
                        "Conectar em modo somente leitura"
                    })
                    .clicked()
                {
                    if is_connected {
                        worker.send(MachineTask::Disconnect, Some(ctx.clone()));
                    } else {
                        connect_now(worker, ui_state, &ctx);
                    }
                }
            });

            // Row 2: Arquivo: [BEEWORK]
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Arquivo:").color(INK_MUTED).size(10.5));
                ui.add(
                    egui::TextEdit::singleline(&mut ui_state.machine_ui.download_name)
                        .desired_width(ui.available_width())
                        .font(egui::FontId::monospace(11.0)),
                );
            });

            // Row 3: Parâmetros | Split Download [⬇ Download | ▾]
            ui.add_space(3.0);
            ui.columns(2, |cols| {
                if cols[0]
                    .add_sized([cols[0].available_width(), 24.0], egui::Button::new("Parâmetros"))
                    .clicked()
                {
                    ui_state.modal = Some(ActiveModal::MachineSetup {
                        tab: MachineTab::Params,
                    });
                }

                cols[1].horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let main_w = (ui.available_width() - 24.0).max(60.0);
                    let dl_btn = egui::Button::new(
                        RichText::new("⬇ Download")
                            .color(BG_OBSIDIAN)
                            .strong()
                            .size(11.0),
                    )
                    .fill(GOLD_PRIMARY)
                    .min_size(Vec2::new(main_w, 24.0));
                    if ui.add_enabled(!worker.busy, dl_btn).clicked() {
                        queue_download_confirm(ui_state, is_connected, false);
                    }
                    ui.menu_button(
                        RichText::new("▾").color(BG_OBSIDIAN).strong(),
                        |ui| {
                            if ui.button("Enviar para Controladora (COM5/UDP)").clicked() {
                                queue_download_confirm(ui_state, is_connected, false);
                                ui.close();
                            }
                            if ui.button("Enviar e Iniciar Corte").clicked() {
                                queue_download_confirm(ui_state, is_connected, true);
                                ui.close();
                            }
                            if ui.button("Salvar Arquivo de Máquina (.RD)").clicked() {
                                crate::ui::bars::open_export_modal(ui_state, "rd");
                                ui.close();
                            }
                            if ui.button("Memória Interna & Telemetria...").clicked() {
                                ui_state.modal = Some(ActiveModal::MachineSetup {
                                    tab: MachineTab::Calib,
                                });
                                ui.close();
                            }
                        },
                    );
                });
            });

            // Row 4: Iniciar | Pausar | Parar
            ui.add_space(3.0);
            ui.columns(3, |cols| {
                if cols[0]
                    .add_enabled(
                        is_connected && !worker.busy,
                        egui::Button::new("Iniciar").min_size(Vec2::new(cols[0].available_width(), 23.0)),
                    )
                    .clicked()
                {
                    ask_physical(ui_state, "Iniciar Execução", "Executar trabalho ativo na laser?", "start", None, None);
                }
                if cols[1]
                    .add_enabled(
                        is_connected && !worker.busy,
                        egui::Button::new(if is_paused { "Continuar" } else { "Pausar" })
                            .min_size(Vec2::new(cols[1].available_width(), 23.0)),
                    )
                    .clicked()
                {
                    let lbl = if is_paused { "Continuar Trabalho" } else { "Pausar Trabalho" };
                    ask_physical(ui_state, lbl, "Alterar estado de execução na controladora?", "pause", None, None);
                }
                let stop_btn = egui::Button::new(
                    RichText::new("Parar").color(STATE_ALERT),
                )
                .stroke(Stroke::new(1.0, STATE_ALERT))
                .min_size(Vec2::new(cols[2].available_width(), 23.0));
                if cols[2].add_enabled(!worker.busy, stop_btn).clicked() {
                    send_stop_now(worker, &ctx);
                }
            });

            // Row 5: Run Box | Clip Box | Luz / Pulso
            ui.add_space(3.0);
            ui.columns(3, |cols| {
                if cols[0]
                    .add_sized([cols[0].available_width(), 23.0], egui::Button::new("Run Box"))
                    .clicked()
                {
                    ui_state.camera.needs_initial_fit = true;
                    if is_connected {
                        ask_physical(ui_state, "Executar Run Box", "Enquadrar área de corte fisicamente na mesa?", "run_box", None, None);
                    } else {
                        ui_state.notify(ToastLevel::Info, "Enquadrado na tela. Conecte a placa para Run Box físico.");
                    }
                }
                if cols[1]
                    .add_enabled(
                        is_connected && !worker.busy,
                        egui::Button::new("Clip Box").min_size(Vec2::new(cols[1].available_width(), 23.0)),
                    )
                    .clicked()
                {
                    ask_physical(ui_state, "Executar Clip Box", "Recortar contorno retangular da área de trabalho?", "clip_box", None, None);
                }
                if cols[2]
                    .add_enabled(
                        is_connected && !worker.busy,
                        egui::Button::new("Luz / Pulso").min_size(Vec2::new(cols[2].available_width(), 23.0)),
                    )
                    .clicked()
                {
                    ask_physical(ui_state, "Disparar Pulso Teste (15% / 80ms)", "Disparar pulso óptico de alinhamento?", "pulse", None, None);
                }
            });

            // Row 6: Simular CAM | Defeitos (N)
            ui.add_space(3.0);
            let issue_count = app
                .active_tab()
                .cam_plan
                .as_ref()
                .map(|p| p.issues.len())
                .unwrap_or(0);
            ui.columns(2, |cols| {
                if cols[0]
                    .add_sized([cols[0].available_width(), 24.0], egui::Button::new("Simular CAM"))
                    .clicked()
                {
                    run_cam_now(app, ui_state);
                    ui_state.camera.show_cam_overlay = true;
                    ui_state.sim_playing = true;
                }
                let def_btn = egui::Button::new(format!("Defeitos ({issue_count})"))
                    .stroke(Stroke::new(
                        1.0,
                        if issue_count > 0 { STATE_ALERT } else { BORDER_HAIR },
                    ))
                    .min_size(Vec2::new(cols[1].available_width(), 24.0));
                if cols[1].add(def_btn).clicked() {
                    let _ = app.auto_fix_geometry();
                    run_cam_now(app, ui_state);
                }
            });

            // Row 7: Origem Corte combo
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Origem Corte:").color(INK_MUTED).size(10.5));
                egui::ComboBox::from_id_salt("cam_origin_combo")
                    .selected_text(origin_label(ui_state.cam_origin_mode))
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for m in [
                            JobOriginMode::TopLeftOfJob,
                            JobOriginMode::TopRightOfJob,
                            JobOriginMode::CenterOfJob,
                            JobOriginMode::BottomLeftOfJob,
                            JobOriginMode::BottomRightOfJob,
                            JobOriginMode::AbsoluteBed,
                        ] {
                            ui.selectable_value(&mut ui_state.cam_origin_mode, m, origin_label(m));
                        }
                    });
            });

            // Row 8: CAM / Compiled Stats
            if app.active_tab().cam_plan.is_some() || ui_state.compiled_summary.is_some() {
                ui.add_space(3.0);
                ui.columns(2, |cols| {
                    cols[0].group(|ui| {
                        ui.label(RichText::new("Tempo / Custo").color(INK_MUTED).size(9.5));
                        let txt = if let Some(plan) = &app.active_tab().cam_plan {
                            if plan.toolpath.segments.is_empty() {
                                "Somente Área".to_string()
                            } else {
                                format!("{:.1}s · R${:.2}", plan.stats.estimated_total_time_s, plan.cost.total_cost)
                            }
                        } else {
                            "--".to_string()
                        };
                        ui.label(RichText::new(txt).monospace().color(INK_PRIMARY).size(10.5));
                    });
                    cols[1].group(|ui| {
                        ui.label(RichText::new("PhSoft34").color(INK_MUTED).size(9.5));
                        let txt = if let Some(sum) = &ui_state.compiled_summary {
                            format!("{}B ({}p)", sum.raw_bytes_len, sum.packet_count)
                        } else {
                            "Não compilado".to_string()
                        };
                        ui.label(RichText::new(txt).monospace().color(STATE_READY).size(10.5));
                    });
                });
            }

            // Row 9: Passo Jog: 1mm 5mm 10mm 50mm
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Passo Jog:").color(INK_MUTED).size(10.5));
                for s in [1.0_f64, 5.0, 10.0, 50.0] {
                    let act = (ui_state.machine_ui.jog_step_mm - s).abs() < 0.01;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(format!("{s:.0}mm"))
                                    .monospace()
                                    .color(if act { GOLD_PRIMARY } else { INK_SECONDARY })
                                    .size(10.0),
                            )
                            .fill(if act { GOLD_TINT } else { BG_ELEVATED })
                            .stroke(Stroke::new(
                                1.0,
                                if act { GOLD_PRIMARY } else { BORDER_HAIR },
                            ))
                            .small(),
                        )
                        .clicked()
                    {
                        ui_state.machine_ui.jog_step_mm = s;
                    }
                }
            });

            // Row 10: Jog Grid matching Screenshot 2
            ui.add_space(3.0);
            let step = ui_state.machine_ui.jog_step_mm;
            ui.add_enabled_ui(is_connected && !worker.busy, |ui| {
                ui.columns(4, |cols| {
                    let _ = cols[0].label("");
                    if cols[1].add_sized([cols[1].available_width(), 22.0], egui::Button::new("Y+")).clicked() {
                        ask_physical(ui_state, &format!("Eixo Y +{step}mm"), "Mover eixo Y com laser seguro?", "jog", Some("Y"), Some(step));
                    }
                    let _ = cols[2].label("");
                    let _ = cols[3].add_enabled(false, egui::Button::new("Z+").min_size(Vec2::new(cols[3].available_width(), 22.0)));
                });
                ui.columns(4, |cols| {
                    if cols[0].add_sized([cols[0].available_width(), 22.0], egui::Button::new("X-")).clicked() {
                        ask_physical(ui_state, &format!("Eixo X -{step}mm"), "Mover eixo X com laser seguro?", "jog", Some("X"), Some(-step));
                    }
                    if cols[1].add_sized([cols[1].available_width(), 22.0], egui::Button::new("Origem")).clicked() {
                        ask_physical(ui_state, "Ir para Origem (Datum)", "Mover cabeçote para a origem?", "datum", None, None);
                    }
                    if cols[2].add_sized([cols[2].available_width(), 22.0], egui::Button::new("X+")).clicked() {
                        ask_physical(ui_state, &format!("Eixo X +{step}mm"), "Mover eixo X com laser seguro?", "jog", Some("X"), Some(step));
                    }
                    if cols[3].add_sized([cols[3].available_width(), 22.0], egui::Button::new("Datum")).clicked() {
                        ask_physical(ui_state, "Executar Datum (X=0, Y=0)", "Fazer homing dos eixos?", "datum", None, None);
                    }
                });
                ui.columns(4, |cols| {
                    let _ = cols[0].label("");
                    if cols[1].add_sized([cols[1].available_width(), 22.0], egui::Button::new("Y-")).clicked() {
                        ask_physical(ui_state, &format!("Eixo Y -{step}mm"), "Mover eixo Y com laser seguro?", "jog", Some("Y"), Some(-step));
                    }
                    let _ = cols[2].label("");
                    let _ = cols[3].add_enabled(false, egui::Button::new("Z-").min_size(Vec2::new(cols[3].available_width(), 22.0)));
                });
            });

            ui.add_space(5.0);
            let stop_btn = egui::Button::new(
                RichText::new("Parada de Segurança (Esc)")
                    .color(GOLD_PRIMARY)
                    .strong()
                    .size(11.5),
            )
            .fill(Color32::from_rgb(0x23, 0x1D, 0x0C))
            .stroke(Stroke::new(1.0, GOLD_PRIMARY))
            .min_size(Vec2::new(ui.available_width(), 26.0));
            if ui.add_enabled(!worker.busy, stop_btn).clicked() {
                send_stop_now(worker, &ctx);
            }
        });
}

fn origin_label(m: JobOriginMode) -> &'static str {
    match m {
        JobOriginMode::TopLeftOfJob => "Sup. Esq. Objeto (Padrão)",
        JobOriginMode::TopCenterOfJob => "Sup. Centro Objeto",
        JobOriginMode::TopRightOfJob => "Sup. Dir. Objeto",
        JobOriginMode::MidLeftOfJob => "Centro Esq. Objeto",
        JobOriginMode::CenterOfJob => "Centro Objeto",
        JobOriginMode::MidRightOfJob => "Centro Dir. Objeto",
        JobOriginMode::BottomLeftOfJob => "Inf. Esq. Objeto",
        JobOriginMode::BottomCenterOfJob => "Inf. Centro Objeto",
        JobOriginMode::BottomRightOfJob => "Inf. Dir. Objeto",
        JobOriginMode::AbsoluteBed => "Absoluto Mesa (0,0)",
    }
}

pub fn connect_now(worker: &mut MachineWorkerHandle, ui_state: &UiState, ctx: &egui::Context) {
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
            timeout_ms: Some(900),
            simulate_offline: Some(ui_state.machine_ui.simulate_offline),
        }),
        Some(ctx.clone()),
    );
}

fn queue_download_confirm(ui_state: &mut UiState, is_connected: bool, and_start: bool) {
    if !is_connected {
        ui_state.notify(
            ToastLevel::Warn,
            "Conecte a controladora (ou Simulador Offline) antes de enviar Download.",
        );
        return;
    }
    let clean: String = ui_state
        .machine_ui
        .download_name
        .trim()
        .to_uppercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(32)
        .collect();
    let doc_name = if clean.is_empty() {
        "BEEWORK".to_string()
    } else {
        clean
    };
    ui_state.modal = Some(ActiveModal::ConfirmPhysical {
        title: if and_start {
            format!("Enviar '{doc_name}' e Iniciar Corte")
        } else {
            format!("Enviar Trabalho '{doc_name}' (PhSoft34)")
        },
        detail: "Deseja compilar e transferir este trabalho para a memória da controladora?"
            .to_string(),
        req: GuardedMachineActionReq {
            action: "download".to_string(),
            axis: None,
            delta_mm: None,
            doc_name: Some(doc_name),
            confirmed_by_operator: true,
        },
        after_download_start: and_start,
    });
}

fn ask_physical(
    ui_state: &mut UiState,
    title: &str,
    detail: &str,
    action: &str,
    axis: Option<&str>,
    delta_mm: Option<f64>,
) {
    ui_state.modal = Some(ActiveModal::ConfirmPhysical {
        title: title.to_string(),
        detail: detail.to_string(),
        req: GuardedMachineActionReq {
            action: action.to_string(),
            axis: axis.map(|s| s.to_string()),
            delta_mm,
            doc_name: Some(ui_state.machine_ui.download_name.clone()),
            confirmed_by_operator: true,
        },
        after_download_start: false,
    });
}

fn send_stop_now(worker: &mut MachineWorkerHandle, ctx: &egui::Context) {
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
        Some(ctx.clone()),
    );
}

fn show_objects_dock(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        let layers = app.active_tab().doc.layers.clone();
        let entities = app.active_tab().doc.entities.clone();
        let rasters = app.active_tab().doc.rasters.clone();

        for layer in &layers {
            let items: Vec<_> = entities.iter().filter(|e| e.layer_id == layer.id).collect();
            if items.is_empty() {
                continue;
            }
            egui::Frame::new()
                .fill(BG_ELEVATED)
                .stroke(Stroke::new(1.0, BORDER_HAIR))
                .corner_radius(3.0)
                .inner_margin(6)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(r, 2.0, color_from_hex(&layer.color_hex));
                        ui.label(RichText::new(&layer.name).strong().size(11.5));
                        ui.label(
                            RichText::new(format!("({} obj)", items.len()))
                                .color(INK_MUTED)
                                .size(10.5),
                        );
                    });
                    for ent in items {
                        let is_sel = ui_state.selected_ids.contains(&ent.id);
                        ui.horizontal(|ui| {
                            if ui_state.renaming_entity_id == Some(ent.id) {
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut ui_state.rename_buf)
                                        .desired_width(110.0),
                                );
                                if (resp.has_focus() || resp.lost_focus())
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                {
                                    let _ = app.rename_entity(RenameEntityReq {
                                        id: ent.id,
                                        name: ui_state.rename_buf.clone(),
                                    });
                                    ui_state.renaming_entity_id = None;
                                }
                            } else {
                                let lbl = ent
                                    .name
                                    .clone()
                                    .unwrap_or_else(|| format!("Objeto #{}", ent.id));
                                let resp = ui.selectable_label(is_sel, RichText::new(lbl).size(11.0));
                                if resp.clicked() {
                                    if ui.input(|i| i.modifiers.shift) {
                                        if is_sel {
                                            ui_state.selected_ids.retain(|x| *x != ent.id);
                                        } else {
                                            ui_state.selected_ids.push(ent.id);
                                        }
                                    } else {
                                        ui_state.selected_ids = vec![ent.id];
                                    }
                                }
                                if resp.double_clicked() {
                                    ui_state.renaming_entity_id = Some(ent.id);
                                    ui_state.rename_buf = ent
                                        .name
                                        .clone()
                                        .unwrap_or_else(|| format!("Objeto #{}", ent.id));
                                }
                            }

                            let mut pen_sel = ent.layer_id;
                            egui::ComboBox::from_id_salt(format!("ent_layer_{}", ent.id))
                                .selected_text(format!("C{:02}", layers.iter().position(|l| l.id == ent.layer_id).unwrap_or(0)))
                                .width(42.0)
                                .show_ui(ui, |ui| {
                                    for lyr in &layers {
                                        if ui
                                            .selectable_value(
                                                &mut pen_sel,
                                                lyr.id,
                                                format!("C{:02}", lyr.params.pen_index),
                                            )
                                            .clicked()
                                        {
                                            app.assign_layer(AssignLayerReq {
                                                ids: vec![ent.id],
                                                pen_index: lyr.params.pen_index,
                                            });
                                        }
                                    }
                                });

                            if ui.small_button(if ent.visible { "👁" } else { "○" }).clicked() {
                                let _ = app.set_entity_flags(EntityFlagsReq {
                                    id: ent.id,
                                    visible: Some(!ent.visible),
                                    locked: None,
                                    name: None,
                                });
                            }
                            if ui.small_button(if ent.locked { "🔒" } else { "🔓" }).clicked() {
                                let _ = app.set_entity_flags(EntityFlagsReq {
                                    id: ent.id,
                                    visible: None,
                                    locked: Some(!ent.locked),
                                    name: None,
                                });
                            }
                        });
                    }
                });
            ui.add_space(4.0);
        }

        // Raster pipeline section for ALL raster images (matching RightDock.tsx)
        if !rasters.is_empty() {
            egui::Frame::new()
                .fill(BG_ELEVATED)
                .stroke(Stroke::new(1.0, BORDER_HAIR))
                .corner_radius(3.0)
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("Imagens Raster ({})", rasters.len()))
                            .color(GOLD_PRIMARY)
                            .strong()
                            .size(11.5),
                    );
                    for r in &rasters {
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Raster #{} ({}×{}px)", r.id, r.pixel_width, r.pixel_height))
                                    .monospace()
                                    .color(GOLD_HOVER)
                                    .size(10.5),
                            );
                            ui.label(
                                RichText::new(format!("{:.1}×{:.1}mm", r.width_mm, r.height_mm))
                                    .monospace()
                                    .color(INK_MUTED)
                                    .size(10.0),
                            );
                        });
                        let mut p = r.pipeline.clone();
                        let mut changed = false;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Dithering:").color(INK_MUTED).size(10.5));
                            egui::ComboBox::from_id_salt(format!("dither_{}", r.id))
                                .selected_text(format!("{:?}", p.dither))
                                .show_ui(ui, |ui| {
                                    for d in [
                                        DitherAlgorithm::FloydSteinberg,
                                        DitherAlgorithm::Atkinson,
                                        DitherAlgorithm::Threshold,
                                    ] {
                                        if ui.selectable_value(&mut p.dither, d, format!("{d:?}")).changed() {
                                            changed = true;
                                        }
                                    }
                                });
                        });
                        changed |= ui
                            .add(egui::Slider::new(&mut p.brightness, -0.5..=0.5).text("Brilho"))
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut p.contrast, 0.5..=2.5).text("Contraste"))
                            .changed();
                        ui.horizontal(|ui| {
                            changed |= ui.checkbox(&mut p.invert, "Inverter queima").changed();
                            ui.label(RichText::new("Ponto:").color(INK_MUTED).size(10.5));
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut p.dot_size_mm)
                                        .range(0.05..=1.0)
                                        .speed(0.02)
                                        .suffix("mm"),
                                )
                                .changed();
                        });
                        if changed {
                            let _ = app.update_raster_pipeline(UpdateRasterPipelineReq {
                                id: r.id,
                                brightness: p.brightness,
                                contrast: p.contrast,
                                invert: p.invert,
                                dither: p.dither,
                                dot_size_mm: p.dot_size_mm,
                            });
                        }
                    }
                });
            ui.add_space(4.0);
        }

        if ui.button("Parâmetros & Variáveis Globais (fx)...").clicked() {
            open_sketch_modal(ui_state);
        }
    });
}

fn show_align_dock(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    let has_sel = !ui_state.selected_ids.is_empty();
    let has_two = ui_state.selected_ids.len() >= 2;
    let exact_two = ui_state.selected_ids.len() == 2;
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.label(
            RichText::new(format!("Alinhar Objetos ({} sel.)", ui_state.selected_ids.len()))
                .color(GOLD_PRIMARY)
                .strong()
                .size(11.5),
        );
        ui.columns(3, |cols| {
            for (i, (op, lbl)) in [
                (AlignOpDto::Left, "Esq (L)"),
                (AlignOpDto::CenterHorizontal, "Centro H"),
                (AlignOpDto::Right, "Dir (R)"),
            ]
            .into_iter()
            .enumerate()
            {
                if cols[i].add_enabled(has_two, egui::Button::new(lbl)).clicked() {
                    let _ = app.align_selection(AlignReq {
                        ids: ui_state.selected_ids.clone(),
                        op,
                    });
                }
            }
        });
        ui.columns(3, |cols| {
            for (i, (op, lbl)) in [
                (AlignOpDto::Top, "Topo (T)"),
                (AlignOpDto::CenterVertical, "Centro V"),
                (AlignOpDto::Bottom, "Base (B)"),
            ]
            .into_iter()
            .enumerate()
            {
                if cols[i].add_enabled(has_two, egui::Button::new(lbl)).clicked() {
                    let _ = app.align_selection(AlignReq {
                        ids: ui_state.selected_ids.clone(),
                        op,
                    });
                }
            }
        });
        if ui
            .add_enabled(has_sel, egui::Button::new("Centralizar na Mesa (P)"))
            .clicked()
        {
            let _ = app.align_selection(AlignReq {
                ids: ui_state.selected_ids.clone(),
                op: AlignOpDto::CenterOnBed,
            });
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Distribuir").color(GOLD_PRIMARY).strong().size(11.5));
            ui.checkbox(&mut ui_state.dist_to_bed, "Na Mesa");
        });
        ui.columns(2, |cols| {
            for (i, (dop, lbl)) in [
                (DistributeOpDto::CentersH, "Centros H"),
                (DistributeOpDto::CentersV, "Centros V"),
            ]
            .into_iter()
            .enumerate()
            {
                if cols[i].add_enabled(has_two, egui::Button::new(lbl)).clicked() {
                    let _ = app.distribute_selection(DistributeReq {
                        ids: ui_state.selected_ids.clone(),
                        op: dop,
                        to_bed: ui_state.dist_to_bed,
                    });
                }
            }
        });
        ui.columns(2, |cols| {
            for (i, (dop, lbl)) in [
                (DistributeOpDto::SpacingH, "Espaço H"),
                (DistributeOpDto::SpacingV, "Espaço V"),
            ]
            .into_iter()
            .enumerate()
            {
                if cols[i].add_enabled(has_two, egui::Button::new(lbl)).clicked() {
                    let _ = app.distribute_selection(DistributeReq {
                        ids: ui_state.selected_ids.clone(),
                        op: dop,
                        to_bed: ui_state.dist_to_bed,
                    });
                }
            }
        });

        ui.separator();
        ui.label(RichText::new("Modelagem Booleana & Limite").color(GOLD_PRIMARY).strong().size(11.5));
        for row in [
            [(BooleanOpDto::Weld, "Soldar"), (BooleanOpDto::Trim, "Aparar")],
            [(BooleanOpDto::Intersect, "Interseção"), (BooleanOpDto::Xor, "XOR")],
            [(BooleanOpDto::FrontMinusBack, "Frente - Verso"), (BooleanOpDto::BackMinusFront, "Verso - Frente")],
        ] {
            ui.columns(2, |cols| {
                for (i, (op, lbl)) in row.into_iter().enumerate() {
                    if cols[i].add_enabled(exact_two, egui::Button::new(lbl)).clicked() {
                        let _ = app.boolean_selection(BooleanReq {
                            target_id: ui_state.selected_ids[0],
                            tool_id: ui_state.selected_ids[1],
                            op,
                        });
                    }
                }
            });
        }
        if ui.add_enabled(has_sel, egui::Button::new("Gerar Limite Automático")).clicked() {
            let _ = app.auto_boundary_selection(&ui_state.selected_ids);
        }

        ui.separator();
        ui.label(RichText::new("Produção em Lote").color(GOLD_PRIMARY).strong().size(11.5));
        if ui
            .add_enabled(has_sel, egui::Button::new("Matriz Retangular / Circular..."))
            .clicked()
        {
            open_array_modal(ui_state, ArrayTab::Rect);
        }
        if ui
            .add_enabled(has_sel, egui::Button::new("Contorno Múltiplo (Kerf)..."))
            .clicked()
        {
            open_array_modal(ui_state, ArrayTab::Offset);
        }

        ui.separator();
        ui.label(RichText::new("Restrições Rápidas").color(INK_SECONDARY).size(11.0));
        ui.horizontal_wrapped(|ui| {
            for (op, lbl) in [
                (QuickConstraintOp::Horizontal, "Horizontal"),
                (QuickConstraintOp::Vertical, "Vertical"),
                (QuickConstraintOp::EqualSize, "Igual"),
                (QuickConstraintOp::Concentric, "Concêntrico"),
            ] {
                if ui.add_enabled(has_two, egui::Button::new(lbl).small()).clicked() {
                    let _ = app.apply_quick_constraint(QuickConstraintReq {
                        op,
                        entity_ids: ui_state.selected_ids.clone(),
                    });
                }
            }
        });
    });
}

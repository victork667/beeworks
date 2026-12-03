use crate::machine_worker::{MachineTask, MachineWorkerHandle};
use crate::theme::{
    color_from_hex, BG_ELEVATED, BG_GRAPHITE, BG_OBSIDIAN, BORDER_HAIR, GOLD_PRIMARY, GOLD_TINT,
    INK_MUTED, INK_PRIMARY, INK_SECONDARY, STATE_ALERT, STATE_PREVIEW, STATE_READY,
};
use crate::ui::bars::run_cam_now;
use crate::ui::icons::{draw_bee_hex, draw_honeycomb_watermark};
use crate::ui_state::{ActiveModal, DockTab, ToastLevel, UiState};
use bw_app::{
    AlignOpDto, AlignReq, AppState, AssignLayerReq, BooleanOpDto, BooleanReq, DeleteInternalDocReq,
    DistributeOpDto, DistributeReq, EntityFlagsReq, GuardedMachineActionReq, MachineConnectReq,
    MachineLifecycleState, MoveLayerReq, QuickConstraintOp, QuickConstraintReq,
    RenameEntityReq, SafeWriteRegisterReq, SketchVariableReq, ToggleLayerOutputReq,
    UpdateRasterPipelineReq,
};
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
    // Upper section: Camadas (Ordem de Corte) table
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
            ui.label(RichText::new("Duplo clique: editar").color(INK_MUTED).size(10.0));
        });
    });

    let avail_h = ui.available_height();
    let layers_box_h = (avail_h * 0.38).clamp(150.0, 260.0);

    egui::Frame::new()
        .fill(BG_OBSIDIAN)
        .stroke(Stroke::new(1.0, BORDER_HAIR))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::same(4))
        .show(ui, |ui| {
            ui.set_min_height(layers_box_h);
            ui.set_max_height(layers_box_h);
            let box_rect = ui.max_rect();
            draw_honeycomb_watermark(ui.painter(), box_rect);

            // Table header
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_sized([28.0, 18.0], egui::Label::new(RichText::new("Cor").color(INK_MUTED).size(10.5)));
                ui.add_sized([74.0, 18.0], egui::Label::new(RichText::new("Modo").color(INK_MUTED).size(10.5)));
                ui.add_sized([44.0, 18.0], egui::Label::new(RichText::new("Vel.").color(INK_MUTED).size(10.5)));
                ui.add_sized([40.0, 18.0], egui::Label::new(RichText::new("Pot.").color(INK_MUTED).size(10.5)));
                ui.add_sized([44.0, 18.0], egui::Label::new(RichText::new("Saída").color(INK_MUTED).size(10.5)));
            });
            ui.separator();

            let layers = app.active_tab().doc.layers.clone();
            egui::ScrollArea::vertical().id_salt("layers_table_scroll").show(ui, |ui| {
                for layer in &layers {
                    let selected = ui_state.selected_layer_id == layer.id;
                    let col = color_from_hex(&layer.color_hex);
                    let p = &layer.params;
                    let row_fill = if selected { GOLD_TINT } else { Color32::TRANSPARENT };
                    let row_resp = egui::Frame::new()
                        .fill(row_fill)
                        .corner_radius(2.0)
                        .inner_margin(egui::Margin::symmetric(3, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let (sw_r, _) =
                                    ui.allocate_exact_size(Vec2::new(22.0, 14.0), egui::Sense::hover());
                                ui.painter().rect_filled(sw_r, 2.0, col);

                                let mode_lbl = match p.work_mode {
                                    bw_protocol::WorkMode::Cut => "Cut",
                                    bw_protocol::WorkMode::Engrave => "Engrave",
                                    bw_protocol::WorkMode::Hole => "Hole",
                                    bw_protocol::WorkMode::CenterHole => "CenterHole",
                                    bw_protocol::WorkMode::EngraveThenCut => "Engr+Cut",
                                };
                                ui.add_sized(
                                    [74.0, 18.0],
                                    egui::Label::new(RichText::new(mode_lbl).color(INK_PRIMARY).size(11.0)),
                                );
                                ui.add_sized(
                                    [44.0, 18.0],
                                    egui::Label::new(
                                        RichText::new(format!("{:.1}", p.speed_mms))
                                            .monospace()
                                            .color(INK_SECONDARY)
                                            .size(11.0),
                                    ),
                                );
                                ui.add_sized(
                                    [40.0, 18.0],
                                    egui::Label::new(
                                        RichText::new(format!("{:.0}%", p.laser1_work_power_pct))
                                            .monospace()
                                            .color(INK_SECONDARY)
                                            .size(11.0),
                                    ),
                                );

                                let pill_bg = if p.is_output {
                                    Color32::from_rgb(0x13, 0x35, 0x32)
                                } else {
                                    BG_ELEVATED
                                };
                                let pill_txt = if p.is_output { STATE_READY } else { INK_MUTED };
                                let pill = egui::Button::new(
                                    RichText::new(if p.is_output { "ON" } else { "OFF" })
                                        .color(pill_txt)
                                        .size(10.0)
                                        .strong(),
                                )
                                .fill(pill_bg)
                                .stroke(Stroke::new(
                                    1.0,
                                    if p.is_output { STATE_READY } else { BORDER_HAIR },
                                ))
                                .min_size(Vec2::new(38.0, 18.0));
                                if ui.add(pill).clicked() {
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
                    }
                    if row_resp.double_clicked() {
                        ui_state.selected_layer_id = layer.id;
                        ui_state.modal = Some(ActiveModal::LayerEdit(layer.id));
                    }
                }
            });
        });

    // 3 action buttons below table: Subir | Descer | Editar
    ui.add_space(3.0);
    ui.columns(3, |cols| {
        let sel_id = ui_state.selected_layer_id;
        if cols[0]
            .add_sized([cols[0].available_width(), 24.0], egui::Button::new("Subir"))
            .clicked()
        {
            let _ = app.move_layer_order(MoveLayerReq {
                layer_id: sel_id,
                delta: -1,
            });
        }
        if cols[1]
            .add_sized([cols[1].available_width(), 24.0], egui::Button::new("Descer"))
            .clicked()
        {
            let _ = app.move_layer_order(MoveLayerReq {
                layer_id: sel_id,
                delta: 1,
            });
        }
        if cols[2]
            .add_sized([cols[2].available_width(), 24.0], egui::Button::new("Editar"))
            .clicked()
        {
            ui_state.modal = Some(ActiveModal::LayerEdit(sel_id));
        }
    });

    ui.add_space(6.0);
    ui.separator();

    // Lower section: Controle da Máquina (always visible!)
    egui::ScrollArea::vertical().id_salt("machine_scroll").show(ui, |ui| {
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
                ui.label(RichText::new("Modo Seguro").color(INK_MUTED).size(10.0));
            });
        });
        ui.add_space(4.0);

        // Connection row: Buscar USB | Port/Target Combo | ... / On-Off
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
                .width(150.0)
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
                        .selectable_label(ui_state.machine_ui.simulate_offline, "Simulador Offline (968869)")
                        .clicked()
                    {
                        ui_state.machine_ui.simulate_offline = true;
                    }
                });
            if ui.small_button("...").on_hover_text("Configurar IP / Porta").clicked() {
                ui_state.modal = Some(ActiveModal::MachineSetup);
            }
        });

        let is_connected = app.machine_status.state != MachineLifecycleState::Disconnected;
        let ctx = ui.ctx().clone();
        ui.add_space(3.0);
        ui.columns(2, |cols| {
            let conn_txt = if is_connected { "Desconectar" } else { "Ler Telemetria" };
            if cols[0]
                .add_enabled(
                    !worker.busy,
                    egui::Button::new(conn_txt).min_size(Vec2::new(cols[0].available_width(), 24.0)),
                )
                .clicked()
            {
                if is_connected {
                    worker.send(MachineTask::Disconnect, Some(ctx.clone()));
                } else {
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
            }
            if cols[1]
                .add_sized([cols[1].available_width(), 24.0], egui::Button::new("Parâmetros / Calib."))
                .clicked()
            {
                ui_state.modal = Some(ActiveModal::MachineSetup);
            }
        });

        ui.add_space(3.0);
        ui.columns(2, |cols| {
            let sim_btn = egui::Button::new(
                RichText::new(if ui_state.sim_playing { "⏸ Pausar Sim." } else { "Simular CAM" })
                    .color(BG_OBSIDIAN)
                    .strong(),
            )
            .fill(GOLD_PRIMARY)
            .min_size(Vec2::new(cols[0].available_width(), 25.0));
            if cols[0].add(sim_btn).clicked() {
                run_cam_now(app, ui_state);
                ui_state.sim_playing = !ui_state.sim_playing;
            }
            if cols[1]
                .add_sized([cols[1].available_width(), 25.0], egui::Button::new("Compilar PhSoft34"))
                .clicked()
            {
                match app.compile_current_job() {
                    Ok(sum) => {
                        ui_state.compiled_summary = Some(sum);
                        ui_state.notify(ToastLevel::Success, "PhSoft34 compilado.");
                    }
                    Err(e) => ui_state.notify(ToastLevel::Warn, e),
                }
            }
        });

        // Arquivo + Download row
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Arquivo:").color(INK_MUTED).size(10.5));
            ui.add(
                egui::TextEdit::singleline(&mut ui_state.machine_ui.download_name)
                    .desired_width(110.0)
                    .font(egui::FontId::monospace(11.0)),
            );
            let dl_btn = egui::Button::new(RichText::new("⬇ Download").color(BG_OBSIDIAN).strong())
                .fill(GOLD_PRIMARY)
                .min_size(Vec2::new(ui.available_width(), 22.0));
            if ui
                .add_enabled(is_connected && ui_state.machine_ui.confirmed_by_operator && !worker.busy, dl_btn)
                .on_hover_text("Conecte e marque 'Confirmar comandos físicos' para enviar")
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
        });

        ui.add_space(3.0);
        ui.checkbox(
            &mut ui_state.machine_ui.confirmed_by_operator,
            RichText::new("Confirmar comandos físicos na máquina")
                .color(GOLD_PRIMARY)
                .size(10.5),
        );

        let issue_count = app
            .active_tab()
            .cam_plan
            .as_ref()
            .map(|p| p.issues.len())
            .unwrap_or(0);
        let can_exec = is_connected && ui_state.machine_ui.confirmed_by_operator && !worker.busy;

        ui.columns(3, |cols| {
            if cols[0]
                .add_enabled(
                    can_exec,
                    egui::Button::new("Iniciar").min_size(Vec2::new(cols[0].available_width(), 23.0)),
                )
                .clicked()
            {
                send_guarded(worker, &ctx, app, ui_state, "start");
            }
            if cols[1]
                .add_enabled(
                    can_exec,
                    egui::Button::new("Enquadrar").min_size(Vec2::new(cols[1].available_width(), 23.0)),
                )
                .clicked()
            {
                ui_state.camera.needs_initial_fit = true;
                send_guarded(worker, &ctx, app, ui_state, "run_box");
            }
            if cols[2]
                .add_sized(
                    [cols[2].available_width(), 23.0],
                    egui::Button::new(format!("Defeitos ({issue_count})")),
                )
                .clicked()
            {
                let _ = app.auto_fix_geometry();
                run_cam_now(app, ui_state);
            }
        });

        // Compact Jog Pad matching Screenshot 2
        ui.add_space(4.0);
        let step = ui_state.machine_ui.jog_step_mm;
        ui.add_enabled_ui(can_exec, |ui| {
            ui.columns(4, |cols| {
                let _ = cols[0].label("");
                if cols[1]
                    .add_sized([cols[1].available_width(), 22.0], egui::Button::new("Y+"))
                    .clicked()
                {
                    send_jog(worker, &ctx, "Y", step);
                }
                let _ = cols[2].label("");
                if cols[3]
                    .add_sized([cols[3].available_width(), 22.0], egui::Button::new("Pulso"))
                    .clicked()
                {
                    send_guarded(worker, &ctx, app, ui_state, "pulse");
                }
            });
            ui.columns(4, |cols| {
                if cols[0]
                    .add_sized([cols[0].available_width(), 22.0], egui::Button::new("X-"))
                    .clicked()
                {
                    send_jog(worker, &ctx, "X", -step);
                }
                if cols[1]
                    .add_sized([cols[1].available_width(), 22.0], egui::Button::new("Origem"))
                    .clicked()
                {
                    send_guarded(worker, &ctx, app, ui_state, "datum");
                }
                if cols[2]
                    .add_sized([cols[2].available_width(), 22.0], egui::Button::new("X+"))
                    .clicked()
                {
                    send_jog(worker, &ctx, "X", step);
                }
                if cols[3]
                    .add_sized([cols[3].available_width(), 22.0], egui::Button::new("Datum"))
                    .clicked()
                {
                    send_guarded(worker, &ctx, app, ui_state, "datum");
                }
            });
            ui.columns(4, |cols| {
                let _ = cols[0].label("");
                if cols[1]
                    .add_sized([cols[1].available_width(), 22.0], egui::Button::new("Y-"))
                    .clicked()
                {
                    send_jog(worker, &ctx, "Y", -step);
                }
                let _ = cols[2].label("");
                if cols[3]
                    .add_sized([cols[3].available_width(), 22.0], egui::Button::new("ClipBox"))
                    .clicked()
                {
                    send_guarded(worker, &ctx, app, ui_state, "clip_box");
                }
            });
        });

        ui.add_space(6.0);
        let stop_btn = egui::Button::new(
            RichText::new("Parada de Segurança (Esc)")
                .color(GOLD_PRIMARY)
                .strong()
                .size(11.5),
        )
        .fill(Color32::from_rgb(0x23, 0x1D, 0x0C))
        .stroke(Stroke::new(1.0, GOLD_PRIMARY))
        .min_size(Vec2::new(ui.available_width(), 28.0));
        if ui.add_enabled(!worker.busy, stop_btn).clicked() {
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
        ui.collapsing("Detalhes CAM, Memória & Wire Log", |ui| {
            if let Some(plan) = &app.active_tab().cam_plan {
                let st = &plan.stats;
                ui.label(
                    RichText::new(format!(
                        "Corte: {:.1} mm | Grav: {:.1} mm | Tempo: {:.1} s | R$ {:.2}",
                        st.total_cut_mm, st.total_engrave_mm, st.estimated_total_time_s, plan.cost.total_cost
                    ))
                    .size(10.5),
                );
                ui.add(egui::Slider::new(&mut ui_state.sim_progress, 0.0..=1.0).text("Sim."));
            }
            if let Some(sum) = &ui_state.compiled_summary {
                ui.label(
                    RichText::new(format!(
                        "PhSoft34: {} B ({} pacotes)",
                        sum.raw_bytes_len, sum.packet_count
                    ))
                    .color(STATE_READY)
                    .size(10.5),
                );
            }
            for doc in &app.machine_docs {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("#{} · {} ({} B)", doc.slot, doc.name, doc.size_bytes))
                            .size(10.5),
                    );
                    if ui.add_enabled(can_exec, egui::Button::new("×").small()).clicked() {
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
            if ui
                .add_enabled(
                    is_connected && !worker.busy,
                    egui::Button::new("Capturar Backup Registradores").small(),
                )
                .clicked()
            {
                worker.send(
                    MachineTask::CaptureBackup(Some("Snapshot Nativo".to_string())),
                    Some(ui.ctx().clone()),
                );
            }
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut ui_state.machine_ui.reg_addr_hex).desired_width(50.0));
                ui.add(egui::TextEdit::singleline(&mut ui_state.machine_ui.reg_val_str).desired_width(54.0));
                if ui.add_enabled(can_exec, egui::Button::new("Gravar Reg").small()).clicked() {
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
            for entry in app.machine_status.wire_log.iter().rev().take(10) {
                ui.label(
                    RichText::new(format!("[{}] {} — {}", entry.direction, entry.command, entry.detail))
                        .monospace()
                        .color(INK_SECONDARY)
                        .size(10.0),
                );
            }
        });
    });
}

fn send_guarded(
    worker: &mut MachineWorkerHandle,
    ctx: &egui::Context,
    app: &AppState,
    ui_state: &UiState,
    action: &str,
) {
    worker.send(
        MachineTask::ExecuteGuarded {
            req: GuardedMachineActionReq {
                action: action.to_string(),
                axis: None,
                delta_mm: None,
                doc_name: Some(ui_state.machine_ui.download_name.clone()),
                confirmed_by_operator: true,
            },
            doc_snapshot: if action == "run_box" || action == "start" {
                Some(Box::new((
                    app.active_tab().doc.clone(),
                    app.active_tab().cam_plan.clone(),
                )))
            } else {
                None
            },
        },
        Some(ctx.clone()),
    );
}

fn send_jog(worker: &mut MachineWorkerHandle, ctx: &egui::Context, axis: &str, delta_mm: f64) {
    worker.send(
        MachineTask::ExecuteGuarded {
            req: GuardedMachineActionReq {
                action: "jog".to_string(),
                axis: Some(axis.to_string()),
                delta_mm: Some(delta_mm),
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
                        ui.painter().rect_filled(r, 2.0, color_from_hex(&layer.color_hex));
                        ui.label(RichText::new(&layer.name).strong().size(11.5));
                        ui.label(RichText::new(format!("({} obj)", items.len())).color(INK_MUTED).size(10.5));
                    });
                    for ent in items {
                        let is_sel = ui_state.selected_ids.contains(&ent.id);
                        ui.horizontal(|ui| {
                            if ui_state.renaming_entity_id == Some(ent.id) {
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut ui_state.rename_buf)
                                        .desired_width(130.0),
                                );
                                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    let _ = app.rename_entity(RenameEntityReq {
                                        id: ent.id,
                                        name: ui_state.rename_buf.clone(),
                                    });
                                    ui_state.renaming_entity_id = None;
                                }
                            } else {
                                let lbl = ent.name.clone().unwrap_or_else(|| format!("Objeto #{}", ent.id));
                                let resp = ui.selectable_label(is_sel, RichText::new(lbl).size(11.0));
                                if resp.clicked() {
                                    ui_state.selected_ids = vec![ent.id];
                                }
                                if resp.double_clicked() {
                                    ui_state.renaming_entity_id = Some(ent.id);
                                    ui_state.rename_buf =
                                        ent.name.clone().unwrap_or_else(|| format!("Objeto #{}", ent.id));
                                }
                            }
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
                            if ui.small_button("Cam+").on_hover_text("Atribuir camada ativa").clicked() {
                                app.assign_layer(AssignLayerReq {
                                    ids: vec![ent.id],
                                    pen_index: ui_state.active_pen_index,
                                });
                            }
                        });
                    }
                });
            ui.add_space(4.0);
        }

        if let Some(rid) = ui_state.selected_raster_id {
            if let Some(raster) = app.active_tab().doc.rasters.iter().find(|r| r.id == rid).cloned() {
                ui.separator();
                ui.label(RichText::new("Pipeline Raster").color(GOLD_PRIMARY).strong());
                let mut p = raster.pipeline.clone();
                let mut changed = false;
                changed |= ui.add(egui::Slider::new(&mut p.brightness, -1.0..=1.0).text("Brilho")).changed();
                changed |= ui.add(egui::Slider::new(&mut p.contrast, 0.2..=2.5).text("Contraste")).changed();
                changed |= ui.checkbox(&mut p.invert, "Inverter").changed();
                if changed {
                    let _ = app.update_raster_pipeline(UpdateRasterPipelineReq {
                        id: rid,
                        brightness: p.brightness,
                        contrast: p.contrast,
                        invert: p.invert,
                        dither: p.dither,
                        dot_size_mm: p.dot_size_mm,
                    });
                }
            }
        }

        ui.separator();
        ui.label(RichText::new("Variáveis Globais & Sketch").color(GOLD_PRIMARY).size(11.5).strong());
        let vars = app.active_tab().global_vars.clone();
        for v in &vars {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&v.name).color(STATE_PREVIEW).monospace().size(11.0));
                ui.label(RichText::new(format!("= {:.2} mm", v.value_mm)).size(11.0));
                if ui.small_button("×").clicked() {
                    app.delete_global_var(&v.name);
                }
            });
        }
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut ui_state.tool_cfg.new_var_name).desired_width(82.0));
            ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.new_var_val).speed(0.5));
            if ui.small_button("+ Var").clicked() {
                let _ = app.upsert_global_var(SketchVariableReq {
                    name: ui_state.tool_cfg.new_var_name.clone(),
                    value_mm: ui_state.tool_cfg.new_var_val,
                    description: None,
                });
            }
        });
    });
}

fn show_align_dock(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    let has_sel = !ui_state.selected_ids.is_empty();
    let has_two = ui_state.selected_ids.len() >= 2;
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.label(RichText::new("Alinhar Objetos").color(GOLD_PRIMARY).strong().size(11.5));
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

        ui.separator();
        ui.label(RichText::new("Modelagem & Matrizes").color(GOLD_PRIMARY).strong().size(11.5));
        ui.columns(2, |cols| {
            if cols[0].add_enabled(has_two, egui::Button::new("Soldar")).clicked() {
                let _ = app.boolean_selection(BooleanReq {
                    target_id: ui_state.selected_ids[0],
                    tool_id: ui_state.selected_ids[1],
                    op: BooleanOpDto::Weld,
                });
            }
            if cols[1].add_enabled(has_two, egui::Button::new("Aparar")).clicked() {
                let _ = app.boolean_selection(BooleanReq {
                    target_id: ui_state.selected_ids[0],
                    tool_id: ui_state.selected_ids[1],
                    op: BooleanOpDto::Trim,
                });
            }
        });
        if ui.add_enabled(has_sel, egui::Button::new("Gerar Limite Automático")).clicked() {
            let _ = app.auto_boundary_selection(&ui_state.selected_ids);
        }
        if ui.add_enabled(has_sel, egui::Button::new("Matriz Retangular...")).clicked() {
            ui_state.modal = Some(ActiveModal::ArrayRect {
                count_x: 3,
                count_y: 2,
                offset_x: 10.0,
                offset_y: 10.0,
            });
        }
        if ui.add_enabled(has_sel, egui::Button::new("Matriz Circular...")).clicked() {
            ui_state.modal = Some(ActiveModal::ArrayCircular {
                count: 6,
                radius_mm: 50.0,
                total_angle_deg: 360.0,
                rotate_copies: true,
            });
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
                if ui.add_enabled(has_sel, egui::Button::new(lbl).small()).clicked() {
                    let _ = app.apply_quick_constraint(QuickConstraintReq {
                        op,
                        entity_ids: ui_state.selected_ids.clone(),
                    });
                }
            }
        });
        let _ = BG_GRAPHITE;
        let _ = STATE_ALERT;
    });
}

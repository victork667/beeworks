use crate::machine_worker::{MachineTask, MachineWorkerHandle};
use crate::theme::{self, color_from_hex, BeePalette};
use crate::ui::bars::{open_array_modal, open_sketch_modal, run_cam_now};
use crate::ui::icons::{draw_bee_hex, draw_honeycomb_watermark, draw_std_icon, StdIcon};
use crate::ui_state::{ActiveModal, ArrayTab, DockTab, MachineTab, ToastLevel, UiState};
use bw_app::{
    AlignOpDto, AlignReq, AppState, AssignLayerReq, BooleanOpDto, BooleanReq,
    DistributeOpDto, DistributeReq, EntityFlagsReq, GuardedMachineActionReq, MachineConnectReq,
    MachineLifecycleState, MoveLayerReq, QuickConstraintOp, QuickConstraintReq, RenameEntityReq,
    ToggleLayerOutputReq, UpdateRasterPipelineReq,
};
use bw_cad::DitherAlgorithm;
use bw_cam::JobOriginMode;
use eframe::egui::{self, Align, Color32, Layout, RichText, Stroke, Vec2};

#[derive(Clone, Copy)]
enum DockBtnTone {
    Neutral,
    PrimaryGold,
    AmberSoft,
}

fn adwaita_group(ui: &mut egui::Ui, pal: &BeePalette, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(pal.bg_surface)
        .stroke(Stroke::new(
            0.8,
            pal.border_hair.gamma_multiply(if pal.dark { 0.75 } else { 0.95 }),
        ))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

fn dock_section_header(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    title: &str,
    right_hint: &str,
    right_color: Color32,
    busy: bool,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (hr, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
        draw_bee_hex(ui.painter(), hr.center(), 4.5, pal.gold_primary, 1.3);
        ui.label(RichText::new(title).color(pal.ink_primary).strong().size(11.5));
        if busy {
            ui.spinner();
        }
        if !right_hint.is_empty() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(right_hint).color(right_color).size(9.5));
            });
        }
    });
}

fn linux_button(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    width: f32,
    height: f32,
    label: &str,
    enabled: bool,
    tone: DockBtnTone,
) -> egui::Response {
    let (fill, stroke, txt_col, bold) = match tone {
        DockBtnTone::Neutral => (
            pal.bg_elevated,
            if pal.dark {
                Stroke::NONE
            } else {
                Stroke::new(0.8, pal.border_hair)
            },
            if enabled {
                pal.ink_primary
            } else {
                pal.ink_muted.gamma_multiply(0.65)
            },
            false,
        ),
        DockBtnTone::PrimaryGold => (pal.gold_primary, Stroke::NONE, pal.gold_on_fill, true),
        DockBtnTone::AmberSoft => (
            if pal.dark {
                Color32::from_rgb(0x27, 0x20, 0x10)
            } else {
                pal.gold_tint
            },
            Stroke::new(
                1.0,
                if pal.dark {
                    Color32::from_rgb(0x52, 0x3D, 0x14)
                } else {
                    pal.gold_primary
                },
            ),
            if enabled {
                pal.gold_hover
            } else {
                pal.ink_muted
            },
            true,
        ),
    };
    let mut rt = RichText::new(label).color(txt_col).size(10.5);
    if bold {
        rt = rt.strong();
    }
    let btn = egui::Button::new(rt)
        .fill(fill)
        .stroke(stroke)
        .corner_radius(6.0);
    ui.add_enabled_ui(enabled, |ui| {
        ui.add_sized(Vec2::new(width.max(24.0), height), btn)
    })
    .inner
}

fn dock_mini_icon(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    icon: StdIcon,
    active: bool,
    tip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
    if active {
        ui.painter().rect_filled(rect, 4.0, pal.gold_tint);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, pal.bg_elevated);
    }
    let col = if active {
        pal.gold_hover
    } else if resp.hovered() {
        pal.ink_primary
    } else {
        pal.ink_secondary
    };
    draw_std_icon(ui.painter(), rect, icon, col, pal);
    resp.on_hover_text(tip).clicked()
}

fn row_widths(total_w: f32, count: usize, gap: f32) -> f32 {
    if count == 0 {
        return total_w;
    }
    ((total_w - gap * (count as f32 - 1.0)) / count as f32)
        .floor()
        .max(24.0)
}

struct LayerCols {
    cor: egui::Rect,
    modo: egui::Rect,
    vel: egui::Rect,
    pot: egui::Rect,
    saida: egui::Rect,
}

fn layer_col_rects(row: egui::Rect) -> LayerCols {
    let x0 = row.min.x + 6.0;
    let x_end = row.max.x - 6.0;
    let gap = 6.0;
    let w_cor = 24.0;
    let w_saida = 36.0;
    let w_pot = 34.0;
    let w_vel = 46.0;

    let x_saida = x_end - w_saida;
    let x_pot = x_saida - gap - w_pot;
    let x_vel = x_pot - gap - w_vel;
    let x_modo = x0 + w_cor + gap;
    let w_modo = (x_vel - gap - x_modo).max(40.0);

    LayerCols {
        cor: egui::Rect::from_min_max(
            egui::pos2(x0, row.min.y),
            egui::pos2(x0 + w_cor, row.max.y),
        ),
        modo: egui::Rect::from_min_max(
            egui::pos2(x_modo, row.min.y),
            egui::pos2(x_modo + w_modo, row.max.y),
        ),
        vel: egui::Rect::from_min_max(
            egui::pos2(x_vel, row.min.y),
            egui::pos2(x_vel + w_vel, row.max.y),
        ),
        pot: egui::Rect::from_min_max(
            egui::pos2(x_pot, row.min.y),
            egui::pos2(x_pot + w_pot, row.max.y),
        ),
        saida: egui::Rect::from_min_max(
            egui::pos2(x_saida, row.min.y),
            egui::pos2(x_end, row.max.y),
        ),
    }
}

pub fn show_right_dock(
    ui: &mut egui::Ui,
    app: &mut AppState,
    ui_state: &mut UiState,
    worker: &mut MachineWorkerHandle,
) {
    let pal = theme::from_ui(ui);
    let ent_count = app.active_tab().doc.entities.len();

    // GNOME/Adwaita ViewSwitcher: pílula única com aba ativa elevada
    ui.horizontal(|ui| {
        let gap_out = 5.0;
        let toggle_w = 26.0;
        ui.spacing_mut().item_spacing.x = gap_out;
        let switcher_outer_w = (ui.available_width() - toggle_w - gap_out).max(160.0);
        let switcher_inner_w = (switcher_outer_w - 6.0).max(150.0);
        egui::Frame::new()
            .fill(pal.bg_obsidian)
            .stroke(if pal.dark {
                Stroke::NONE
            } else {
                Stroke::new(0.8, pal.border_hair)
            })
            .corner_radius(7.0)
            .inner_margin(egui::Margin::same(3))
            .show(ui, |ui| {
                ui.set_width(switcher_inner_w);
                ui.horizontal(|ui| {
                    let gap = 3.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let bw = row_widths(switcher_inner_w, 3, gap);
                    for (tab, label) in [
                        (DockTab::Laser, "Laser".to_string()),
                        (DockTab::Objects, format!("Obj ({ent_count})")),
                        (DockTab::Align, "Alinhar".to_string()),
                    ] {
                        let active = ui_state.dock_tab == tab;
                        let fill = if active {
                            if pal.dark {
                                pal.bg_elevated
                            } else {
                                pal.bg_surface
                            }
                        } else {
                            Color32::TRANSPARENT
                        };
                        let txt = if active { pal.gold_hover } else { pal.ink_muted };
                        if ui
                            .add_sized(
                                Vec2::new(bw, 22.0),
                                egui::Button::new(RichText::new(label).color(txt).size(10.5).strong())
                                    .fill(fill)
                                    .stroke(if active && !pal.dark {
                                        Stroke::new(0.8, pal.border_hair)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .corner_radius(5.0),
                            )
                            .clicked()
                        {
                            ui_state.dock_tab = tab;
                        }
                    }
                });
            });

        let (t_rect, t_resp) = ui.allocate_exact_size(Vec2::new(toggle_w, 28.0), egui::Sense::click());
        let t_fill = if t_resp.hovered() {
            pal.bg_elevated
        } else {
            pal.bg_surface
        };
        ui.painter().rect(
            t_rect,
            6.0,
            t_fill,
            if pal.dark {
                Stroke::NONE
            } else {
                Stroke::new(0.8, pal.border_hair)
            },
            egui::StrokeKind::Inside,
        );
        draw_std_icon(
            ui.painter(),
            t_rect,
            StdIcon::DockCollapse,
            if t_resp.hovered() { pal.gold_hover } else { pal.ink_secondary },
            &pal,
        );
        if t_resp
            .on_hover_text("Recolher painel lateral (F9)")
            .clicked()
        {
            ui_state.right_dock_collapsed = true;
        }
    });
    ui.add_space(6.0);

    match ui_state.dock_tab {
        DockTab::Laser => show_laser_dock(ui, &pal, app, ui_state, worker),
        DockTab::Objects => show_objects_dock(ui, &pal, app, ui_state),
        DockTab::Align => show_align_dock(ui, &pal, app, ui_state),
    }
}

fn show_laser_dock(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
    worker: &mut MachineWorkerHandle,
) {
    let avail_h = ui.available_height();
    let layers_list_h = (avail_h * 0.25).clamp(108.0, 180.0);

    // Grupo 1: Camadas (Adwaita PreferencesGroup)
    adwaita_group(ui, pal, |ui| {
        dock_section_header(ui, pal, "Camadas", "Duplo clique edita", pal.ink_muted, false);
        ui.add_space(5.0);

        let list_bg = if pal.dark {
            pal.bg_obsidian
        } else {
            Color32::from_rgb(0xF7, 0xF8, 0xFB)
        };
        egui::Frame::new()
            .fill(list_bg)
            .stroke(if pal.dark {
                Stroke::NONE
            } else {
                Stroke::new(0.8, pal.border_hair)
            })
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(5))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(layers_list_h);
                ui.set_max_height(layers_list_h);
                draw_honeycomb_watermark(ui.painter(), ui.max_rect(), pal);

                let table_w = ui.available_width();
                let (hdr_rect, _) =
                    ui.allocate_exact_size(Vec2::new(table_w, 16.0), egui::Sense::hover());
                let hdr_cols = layer_col_rects(hdr_rect);
                let hdr_font = egui::FontId::proportional(9.5);
                {
                    let p = ui.painter();
                    p.text(
                        hdr_cols.cor.center(),
                        egui::Align2::CENTER_CENTER,
                        "Cor",
                        hdr_font.clone(),
                        pal.ink_muted,
                    );
                    p.text(
                        egui::pos2(hdr_cols.modo.min.x, hdr_cols.modo.center().y),
                        egui::Align2::LEFT_CENTER,
                        "Modo",
                        hdr_font.clone(),
                        pal.ink_muted,
                    );
                    p.text(
                        egui::pos2(hdr_cols.vel.max.x, hdr_cols.vel.center().y),
                        egui::Align2::RIGHT_CENTER,
                        "Vel.",
                        hdr_font.clone(),
                        pal.ink_muted,
                    );
                    p.text(
                        egui::pos2(hdr_cols.pot.max.x, hdr_cols.pot.center().y),
                        egui::Align2::RIGHT_CENTER,
                        "Pot.",
                        hdr_font.clone(),
                        pal.ink_muted,
                    );
                    p.text(
                        hdr_cols.saida.center(),
                        egui::Align2::CENTER_CENTER,
                        "Saída",
                        hdr_font,
                        pal.ink_muted,
                    );
                }
                ui.add_space(2.0);
                ui.separator();

                let layers = app.active_tab().doc.layers.clone();
                egui::ScrollArea::vertical()
                    .id_salt("layers_table_scroll")
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        let inner_w = ui.available_width();
                        for layer in &layers {
                            let selected = ui_state.selected_layer_id == layer.id;
                            let col = color_from_hex(&layer.color_hex);
                            let p = &layer.params;
                            let (row_rect, _) = ui.allocate_exact_size(
                                Vec2::new(inner_w, 24.0),
                                egui::Sense::hover(),
                            );
                            let cols = layer_col_rects(row_rect);

                            let sw_resp = ui.interact(
                                cols.saida,
                                ui.scope_id().with(("layer_sw", layer.id)),
                                egui::Sense::click(),
                            );
                            let row_body_rect = egui::Rect::from_min_max(
                                row_rect.min,
                                egui::pos2(cols.saida.min.x - 2.0, row_rect.max.y),
                            );
                            let row_resp = ui.interact(
                                row_body_rect,
                                ui.scope_id().with(("layer_row", layer.id)),
                                egui::Sense::click(),
                            );

                            let hovered = row_resp.hovered() || sw_resp.hovered();
                            if selected {
                                ui.painter().rect_filled(row_rect, 5.0, pal.gold_tint);
                                let bar = egui::Rect::from_min_size(
                                    egui::pos2(row_rect.min.x + 1.0, row_rect.min.y + 4.0),
                                    Vec2::new(2.5, row_rect.height() - 8.0),
                                );
                                ui.painter().rect_filled(bar, 1.2, pal.gold_primary);
                            } else if hovered {
                                ui.painter().rect_filled(
                                    row_rect,
                                    5.0,
                                    pal.bg_elevated.gamma_multiply(0.65),
                                );
                            }

                            let swatch = egui::Rect::from_center_size(
                                cols.cor.center(),
                                Vec2::new(16.0, 11.0),
                            );
                            ui.painter().rect_filled(swatch, 3.0, col);
                            if !pal.dark {
                                ui.painter().rect_stroke(
                                    swatch,
                                    3.0,
                                    Stroke::new(0.6, pal.border_hair),
                                    egui::StrokeKind::Inside,
                                );
                            }

                            let mode_lbl = match p.work_mode {
                                bw_protocol::WorkMode::Cut => "Cut",
                                bw_protocol::WorkMode::Engrave => "Engrave",
                                bw_protocol::WorkMode::Hole => "Hole",
                                bw_protocol::WorkMode::CenterHole => "CtrHole",
                                bw_protocol::WorkMode::EngraveThenCut => "Eng+Cut",
                            };
                            let text_y = row_rect.center().y;
                            ui.painter().text(
                                egui::pos2(cols.modo.min.x, text_y),
                                egui::Align2::LEFT_CENTER,
                                mode_lbl,
                                egui::FontId::proportional(10.5),
                                pal.ink_primary,
                            );
                            ui.painter().text(
                                egui::pos2(cols.vel.max.x, text_y),
                                egui::Align2::RIGHT_CENTER,
                                format!("{:.1}", p.speed_mms),
                                egui::FontId::monospace(10.5),
                                pal.ink_secondary,
                            );
                            ui.painter().text(
                                egui::pos2(cols.pot.max.x, text_y),
                                egui::Align2::RIGHT_CENTER,
                                format!("{:.0}%", p.laser1_work_power_pct),
                                egui::FontId::monospace(10.5),
                                pal.gold_hover,
                            );

                            // Switch estilo GTK4 / Libadwaita
                            let sw_r = egui::Rect::from_center_size(
                                cols.saida.center(),
                                Vec2::new(30.0, 16.0),
                            );
                            let track = if p.is_output {
                                pal.state_ready_track
                            } else {
                                pal.bg_elevated
                            };
                            ui.painter().rect_filled(sw_r, 8.0, track);
                            let knob_x = if p.is_output {
                                sw_r.max.x - 8.0
                            } else {
                                sw_r.min.x + 8.0
                            };
                            let knob_col = if p.is_output {
                                Color32::WHITE
                            } else {
                                pal.ink_muted
                            };
                            ui.painter().circle_filled(
                                egui::pos2(knob_x, sw_r.center().y),
                                5.5,
                                knob_col,
                            );

                            if sw_resp.clicked() {
                                let _ = app.toggle_layer_output(ToggleLayerOutputReq {
                                    layer_id: layer.id,
                                    is_output: !p.is_output,
                                });
                            }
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

        ui.add_space(5.0);
        let sel_id = ui_state.selected_layer_id;
        ui.horizontal(|ui| {
            let gap = 4.0;
            ui.spacing_mut().item_spacing.x = gap;
            let bw = row_widths(ui.available_width(), 3, gap);
            if linux_button(ui, pal, bw, 23.0, "↑ Subir", true, DockBtnTone::Neutral).clicked() {
                let _ = app.move_layer_order(MoveLayerReq {
                    layer_id: sel_id,
                    delta: -1,
                });
            }
            if linux_button(ui, pal, bw, 23.0, "↓ Descer", true, DockBtnTone::Neutral).clicked() {
                let _ = app.move_layer_order(MoveLayerReq {
                    layer_id: sel_id,
                    delta: 1,
                });
            }
            if linux_button(ui, pal, bw, 23.0, "Editar", true, DockBtnTone::Neutral).clicked() {
                ui_state.modal = Some(ActiveModal::LayerEdit(sel_id));
            }
        });
    });

    ui.add_space(6.0);

    // Grupo 2: Controle da Máquina (Adwaita PreferencesGroup)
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
            let ctx = ui.ctx().clone();

            adwaita_group(ui, pal, |ui| {
                let st_txt = if is_connected {
                    format!(
                        "● {}",
                        app.machine_status.machine_key.as_deref().unwrap_or("Online")
                    )
                } else {
                    "● Modo Seguro".to_string()
                };
                let st_col = if is_connected {
                    pal.state_ready
                } else {
                    pal.ink_muted
                };
                dock_section_header(ui, pal, "Controladora", &st_txt, st_col, worker.busy);
                ui.add_space(5.0);

                // Conexão: [Buscar] [Combo] [On/Off]
                ui.horizontal(|ui| {
                    let gap = 4.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let total_w = ui.available_width();
                    let w_scan = 52.0;
                    let w_conn = 38.0;
                    let w_combo = (total_w - w_scan - w_conn - gap * 2.0).max(76.0);

                    if linux_button(ui, pal, w_scan, 23.0, "Buscar", true, DockBtnTone::Neutral)
                        .on_hover_text("Buscar portas USB FTDI")
                        .clicked()
                    {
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
                        "Simulador (968869)".to_string()
                    } else if ui_state.machine_ui.use_udp {
                        format!("UDP: {}", ui_state.machine_ui.udp_ip)
                    } else {
                        format!("USB: {}", ui_state.machine_ui.port_name)
                    };
                    egui::ComboBox::from_id_salt("conn_target_combo")
                        .selected_text(RichText::new(target_lbl).size(10.5))
                        .width(w_combo)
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
                                    ui_state.machine_ui.use_udp
                                        && !ui_state.machine_ui.simulate_offline,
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
                    let conn_fill = if is_connected {
                        pal.conn_on_fill
                    } else {
                        pal.bg_elevated
                    };
                    let conn_btn = egui::Button::new(
                        RichText::new(conn_lbl)
                            .color(if is_connected {
                                pal.state_ready
                            } else {
                                pal.ink_primary
                            })
                            .size(10.5)
                            .strong(),
                    )
                    .fill(conn_fill)
                    .stroke(if pal.dark {
                        Stroke::NONE
                    } else {
                        Stroke::new(0.8, pal.border_hair)
                    })
                    .corner_radius(6.0);
                    if ui
                        .add_enabled_ui(!worker.busy, |ui| {
                            ui.add_sized(Vec2::new(w_conn, 23.0), conn_btn)
                        })
                        .inner
                        .clicked()
                    {
                        if is_connected {
                            worker.send(MachineTask::Disconnect, Some(ctx.clone()));
                        } else {
                            connect_now(worker, ui_state, &ctx);
                        }
                    }
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(46.0, 20.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(RichText::new("Arquivo").color(pal.ink_muted).size(10.5));
                        },
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.machine_ui.download_name)
                            .desired_width(ui.available_width())
                            .font(egui::FontId::monospace(10.5)),
                    );
                });

                // Row: Parâmetros | Split Download
                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    let gap = 4.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let total_w = ui.available_width();
                    let half_w = row_widths(total_w, 2, gap);
                    if linux_button(ui, pal, half_w, 25.0, "Parâmetros", true, DockBtnTone::Neutral)
                        .clicked()
                    {
                        ui_state.modal = Some(ActiveModal::MachineSetup {
                            tab: MachineTab::Params,
                        });
                    }

                    let right_w = (total_w - half_w - gap).max(80.0);
                    let menu_w = 24.0;
                    let dl_w = (right_w - menu_w - 2.0).max(54.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let dl_resp = linux_button(
                            ui,
                            pal,
                            dl_w,
                            25.0,
                            "    Download",
                            !worker.busy,
                            DockBtnTone::PrimaryGold,
                        );
                        let icon_r = egui::Rect::from_center_size(
                            egui::pos2(dl_resp.rect.center().x - 30.0, dl_resp.rect.center().y),
                            Vec2::splat(14.0),
                        );
                        draw_std_icon(
                            ui.painter(),
                            icon_r,
                            StdIcon::DownloadArrow,
                            pal.gold_on_fill,
                            pal,
                        );
                        if dl_resp.clicked() {
                            queue_download_confirm(ui_state, is_connected, false);
                        }
                        ui.allocate_ui_with_layout(
                            Vec2::new(menu_w, 25.0),
                            Layout::centered_and_justified(egui::Direction::LeftToRight),
                            |ui| {
                                let s = ui.style_mut();
                                s.visuals.widgets.inactive.bg_fill = pal.gold_tint;
                                s.visuals.widgets.inactive.weak_bg_fill = pal.gold_tint;
                                s.visuals.widgets.inactive.bg_stroke = if pal.dark {
                                    Stroke::NONE
                                } else {
                                    Stroke::new(0.8, pal.gold_primary)
                                };
                                s.visuals.widgets.hovered.bg_fill = pal.gold_hover.gamma_multiply(0.25);
                                s.visuals.widgets.hovered.weak_bg_fill =
                                    pal.gold_hover.gamma_multiply(0.25);
                                s.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
                                s.spacing.button_padding = Vec2::new(4.0, 4.0);
                                ui.menu_button(
                                    RichText::new("▾").color(pal.gold_hover).strong().size(11.0),
                                    |ui| {
                                        if ui
                                            .button("Enviar para Controladora (COM5/UDP)")
                                            .clicked()
                                        {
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
                            },
                        );
                    });
                });

                // Execução: Iniciar | Pausar | Parar
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let gap = 4.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let bw = row_widths(ui.available_width(), 3, gap);
                    if linux_button(
                        ui,
                        pal,
                        bw,
                        23.0,
                        "Iniciar",
                        is_connected && !worker.busy,
                        DockBtnTone::Neutral,
                    )
                    .clicked()
                    {
                        ask_physical(
                            ui_state,
                            "Iniciar Execução",
                            "Executar trabalho ativo na laser?",
                            "start",
                            None,
                            None,
                        );
                    }
                    if linux_button(
                        ui,
                        pal,
                        bw,
                        23.0,
                        if is_paused { "Continuar" } else { "Pausar" },
                        is_connected && !worker.busy,
                        DockBtnTone::Neutral,
                    )
                    .clicked()
                    {
                        let lbl = if is_paused {
                            "Continuar Trabalho"
                        } else {
                            "Pausar Trabalho"
                        };
                        ask_physical(
                            ui_state,
                            lbl,
                            "Alterar estado de execução na controladora?",
                            "pause",
                            None,
                            None,
                        );
                    }
                    if linux_button(
                        ui,
                        pal,
                        bw,
                        23.0,
                        "Parar",
                        !worker.busy,
                        DockBtnTone::AmberSoft,
                    )
                    .clicked()
                    {
                        send_stop_now(worker, &ctx);
                    }
                });

                // Enquadramento: Run Box | Clip Box | Pulso
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let gap = 4.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let bw = row_widths(ui.available_width(), 3, gap);
                    if linux_button(ui, pal, bw, 23.0, "Run Box", true, DockBtnTone::Neutral)
                        .clicked()
                    {
                        ui_state.camera.needs_initial_fit = true;
                        if is_connected {
                            ask_physical(
                                ui_state,
                                "Executar Run Box",
                                "Enquadrar área de corte fisicamente na mesa?",
                                "run_box",
                                None,
                                None,
                            );
                        } else {
                            ui_state.notify(
                                ToastLevel::Info,
                                "Enquadrado na tela. Conecte a placa para Run Box físico.",
                            );
                        }
                    }
                    if linux_button(
                        ui,
                        pal,
                        bw,
                        23.0,
                        "Clip Box",
                        is_connected && !worker.busy,
                        DockBtnTone::Neutral,
                    )
                    .clicked()
                    {
                        ask_physical(
                            ui_state,
                            "Executar Clip Box",
                            "Recortar contorno retangular da área de trabalho?",
                            "clip_box",
                            None,
                            None,
                        );
                    }
                    if linux_button(
                        ui,
                        pal,
                        bw,
                        23.0,
                        "Pulso",
                        is_connected && !worker.busy,
                        DockBtnTone::Neutral,
                    )
                    .clicked()
                    {
                        ask_physical(
                            ui_state,
                            "Disparar Pulso Teste (15% / 80ms)",
                            "Disparar pulso óptico de alinhamento?",
                            "pulse",
                            None,
                            None,
                        );
                    }
                });

                // CAM: Simular CAM | Defeitos
                ui.add_space(4.0);
                let issue_count = app
                    .active_tab()
                    .cam_plan
                    .as_ref()
                    .map(|p| p.issues.len())
                    .unwrap_or(0);
                ui.horizontal(|ui| {
                    let gap = 4.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let bw = row_widths(ui.available_width(), 2, gap);
                    if linux_button(ui, pal, bw, 23.0, "Simular CAM", true, DockBtnTone::Neutral)
                        .clicked()
                    {
                        run_cam_now(app, ui_state);
                        ui_state.camera.show_cam_overlay = true;
                        ui_state.sim_playing = true;
                    }
                    let def_tone = if issue_count > 0 {
                        DockBtnTone::AmberSoft
                    } else {
                        DockBtnTone::Neutral
                    };
                    if linux_button(
                        ui,
                        pal,
                        bw,
                        23.0,
                        &format!("Defeitos ({issue_count})"),
                        true,
                        def_tone,
                    )
                    .clicked()
                    {
                        let _ = app.auto_fix_geometry();
                        run_cam_now(app, ui_state);
                    }
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(46.0, 20.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(RichText::new("Origem").color(pal.ink_muted).size(10.5));
                        },
                    );
                    egui::ComboBox::from_id_salt("cam_origin_combo")
                        .selected_text(
                            RichText::new(origin_label(ui_state.cam_origin_mode)).size(10.5),
                        )
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for m in [
                                JobOriginMode::TopLeftOfJob,
                                JobOriginMode::TopCenterOfJob,
                                JobOriginMode::TopRightOfJob,
                                JobOriginMode::MidLeftOfJob,
                                JobOriginMode::CenterOfJob,
                                JobOriginMode::MidRightOfJob,
                                JobOriginMode::BottomLeftOfJob,
                                JobOriginMode::BottomCenterOfJob,
                                JobOriginMode::BottomRightOfJob,
                                JobOriginMode::AbsoluteBed,
                            ] {
                                ui.selectable_value(
                                    &mut ui_state.cam_origin_mode,
                                    m,
                                    origin_label(m),
                                );
                            }
                        });
                });

                if app.active_tab().cam_plan.is_some() || ui_state.compiled_summary.is_some() {
                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        let gap = 4.0;
                        ui.spacing_mut().item_spacing.x = gap;
                        let cw = row_widths(ui.available_width(), 2, gap);
                        for (title, val, col) in [
                            (
                                "Estimativa",
                                if let Some(plan) = &app.active_tab().cam_plan {
                                    if plan.toolpath.segments.is_empty() {
                                        "Área".to_string()
                                    } else {
                                        format!(
                                            "{:.1}s · R${:.2}",
                                            plan.stats.estimated_total_time_s, plan.cost.total_cost
                                        )
                                    }
                                } else {
                                    "--".to_string()
                                },
                                pal.ink_primary,
                            ),
                            (
                                "PhSoft34",
                                if let Some(sum) = &ui_state.compiled_summary {
                                    format!("{}B · {}p", sum.raw_bytes_len, sum.packet_count)
                                } else {
                                    "Pronto".to_string()
                                },
                                pal.state_ready,
                            ),
                        ] {
                            egui::Frame::new()
                                .fill(pal.bg_obsidian)
                                .corner_radius(6.0)
                                .inner_margin(egui::Margin::symmetric(7, 5))
                                .show(ui, |ui| {
                                    ui.set_width((cw - 14.0).max(60.0));
                                    ui.label(RichText::new(title).color(pal.ink_muted).size(9.0));
                                    ui.label(RichText::new(val).monospace().color(col).size(10.0));
                                });
                        }
                    });
                }

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                // Segmented pill para Passo Jog
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(46.0, 22.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(RichText::new("Jog").color(pal.ink_muted).size(10.5));
                        },
                    );
                    let seg_outer_w = ui.available_width();
                    let seg_inner_w = (seg_outer_w - 4.0).max(100.0);
                    egui::Frame::new()
                        .fill(pal.bg_obsidian)
                        .stroke(if pal.dark {
                            Stroke::NONE
                        } else {
                            Stroke::new(0.8, pal.border_hair)
                        })
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::same(2))
                        .show(ui, |ui| {
                            ui.set_width(seg_inner_w);
                            ui.horizontal(|ui| {
                                let gap = 2.0;
                                ui.spacing_mut().item_spacing.x = gap;
                                let bw = row_widths(seg_inner_w, 4, gap);
                                for s in [1.0_f64, 5.0, 10.0, 50.0] {
                                    let act = (ui_state.machine_ui.jog_step_mm - s).abs() < 0.01;
                                    let btn = egui::Button::new(
                                        RichText::new(format!("{s:.0}mm"))
                                            .monospace()
                                            .color(if act { pal.gold_hover } else { pal.ink_muted })
                                            .size(9.5),
                                    )
                                    .fill(if act {
                                        if pal.dark {
                                            pal.bg_elevated
                                        } else {
                                            pal.bg_surface
                                        }
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(if act && !pal.dark {
                                        Stroke::new(0.8, pal.border_hair)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .corner_radius(4.0);
                                    if ui.add_sized(Vec2::new(bw, 19.0), btn).clicked() {
                                        ui_state.machine_ui.jog_step_mm = s;
                                    }
                                }
                            });
                        });
                });

                // D-Pad + Coluna Z/Datum
                ui.add_space(5.0);
                let step = ui_state.machine_ui.jog_step_mm;
                let total_w = ui.available_width();
                let gap = 4.0;
                let col_w = row_widths(total_w, 4, gap);
                let btn_h = 23.0;

                ui.add_enabled_ui(is_connected && !worker.busy, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(gap, 4.0);

                    ui.horizontal(|ui| {
                        ui.allocate_exact_size(Vec2::new(col_w, btn_h), egui::Sense::hover());
                        if linux_button(ui, pal, col_w, btn_h, "↑ Y+", true, DockBtnTone::Neutral)
                            .clicked()
                        {
                            ask_physical(
                                ui_state,
                                &format!("Eixo Y +{step}mm"),
                                "Mover eixo Y com laser seguro?",
                                "jog",
                                Some("Y"),
                                Some(step),
                            );
                        }
                        ui.allocate_exact_size(Vec2::new(col_w, btn_h), egui::Sense::hover());
                        linux_button(ui, pal, col_w, btn_h, "Z+", false, DockBtnTone::Neutral);
                    });

                    ui.horizontal(|ui| {
                        if linux_button(ui, pal, col_w, btn_h, "← X-", true, DockBtnTone::Neutral)
                            .clicked()
                        {
                            ask_physical(
                                ui_state,
                                &format!("Eixo X -{step}mm"),
                                "Mover eixo X com laser seguro?",
                                "jog",
                                Some("X"),
                                Some(-step),
                            );
                        }
                        if linux_button(
                            ui,
                            pal,
                            col_w,
                            btn_h,
                            "Origem",
                            true,
                            DockBtnTone::Neutral,
                        )
                        .clicked()
                        {
                            ask_physical(
                                ui_state,
                                "Ir para Origem (Datum)",
                                "Mover cabeçote para a origem?",
                                "datum",
                                None,
                                None,
                            );
                        }
                        if linux_button(ui, pal, col_w, btn_h, "X+ →", true, DockBtnTone::Neutral)
                            .clicked()
                        {
                            ask_physical(
                                ui_state,
                                &format!("Eixo X +{step}mm"),
                                "Mover eixo X com laser seguro?",
                                "jog",
                                Some("X"),
                                Some(step),
                            );
                        }
                        if linux_button(
                            ui,
                            pal,
                            col_w,
                            btn_h,
                            "Datum",
                            true,
                            DockBtnTone::Neutral,
                        )
                        .clicked()
                        {
                            ask_physical(
                                ui_state,
                                "Executar Datum (X=0, Y=0)",
                                "Fazer homing dos eixos?",
                                "datum",
                                None,
                                None,
                            );
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.allocate_exact_size(Vec2::new(col_w, btn_h), egui::Sense::hover());
                        if linux_button(ui, pal, col_w, btn_h, "↓ Y-", true, DockBtnTone::Neutral)
                            .clicked()
                        {
                            ask_physical(
                                ui_state,
                                &format!("Eixo Y -{step}mm"),
                                "Mover eixo Y com laser seguro?",
                                "jog",
                                Some("Y"),
                                Some(-step),
                            );
                        }
                        ui.allocate_exact_size(Vec2::new(col_w, btn_h), egui::Sense::hover());
                        linux_button(ui, pal, col_w, btn_h, "Z-", false, DockBtnTone::Neutral);
                    });
                });

                ui.add_space(6.0);
                if linux_button(
                    ui,
                    pal,
                    ui.available_width(),
                    26.0,
                    "Parada de Segurança (Esc)",
                    !worker.busy,
                    DockBtnTone::AmberSoft,
                )
                .clicked()
                {
                    send_stop_now(worker, &ctx);
                }
            });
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
    let name = ui_state.machine_ui.download_name.trim().to_string();
    let doc_name = if name.is_empty() {
        "BEEWORK".to_string()
    } else {
        name
    };
    let mode_txt = if is_connected {
        "controladora conectada"
    } else {
        "simulador offline"
    };
    ui_state.modal = Some(ActiveModal::ConfirmPhysical {
        title: if and_start {
            format!("Enviar e Iniciar \"{doc_name}\"")
        } else {
            format!("Enviar \"{doc_name}\" (Download)")
        },
        detail: format!(
            "Compilar toolpath PhSoft34 com In-to-Out e gravar na {mode_txt}?\n{}",
            if and_start {
                "ATENÇÃO: após gravar, o corte será iniciado automaticamente."
            } else {
                "Apenas envia para a memória da placa sem disparar o laser."
            }
        ),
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

fn show_objects_dock(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        let layers = app.active_tab().doc.layers.clone();
        let entities = app.active_tab().doc.entities.clone();
        let rasters = app.active_tab().doc.rasters.clone();

        for layer in &layers {
            let items: Vec<_> = entities.iter().filter(|e| e.layer_id == layer.id).collect();
            if items.is_empty() {
                continue;
            }
            adwaita_group(ui, pal, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(r, 3.0, color_from_hex(&layer.color_hex));
                    ui.label(RichText::new(&layer.name).strong().size(11.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} obj", items.len()))
                                .color(pal.ink_muted)
                                .size(9.5),
                        );
                    });
                });
                ui.separator();
                for ent in items {
                    let is_sel = ui_state.selected_ids.contains(&ent.id);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if ui_state.renaming_entity_id == Some(ent.id) {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut ui_state.rename_buf)
                                    .desired_width(92.0),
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
                                .unwrap_or_else(|| format!("Obj #{}", ent.id));
                            let resp = ui.selectable_label(is_sel, RichText::new(lbl).size(10.5));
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

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if dock_mini_icon(
                                ui,
                                pal,
                                if ent.locked {
                                    StdIcon::LockClosed
                                } else {
                                    StdIcon::LockOpen
                                },
                                ent.locked,
                                if ent.locked {
                                    "Desbloquear objeto"
                                } else {
                                    "Bloquear objeto"
                                },
                            ) {
                                let _ = app.set_entity_flags(EntityFlagsReq {
                                    id: ent.id,
                                    visible: None,
                                    locked: Some(!ent.locked),
                                    name: None,
                                });
                            }
                            if dock_mini_icon(
                                ui,
                                pal,
                                if ent.visible {
                                    StdIcon::EyeOpen
                                } else {
                                    StdIcon::EyeClosed
                                },
                                !ent.visible,
                                if ent.visible {
                                    "Ocultar objeto"
                                } else {
                                    "Mostrar objeto"
                                },
                            ) {
                                let _ = app.set_entity_flags(EntityFlagsReq {
                                    id: ent.id,
                                    visible: Some(!ent.visible),
                                    locked: None,
                                    name: None,
                                });
                            }
                            let mut pen_sel = ent.layer_id;
                            egui::ComboBox::from_id_salt(format!("ent_layer_{}", ent.id))
                                .selected_text(format!(
                                    "C{:02}",
                                    layers
                                        .iter()
                                        .position(|l| l.id == ent.layer_id)
                                        .unwrap_or(0)
                                ))
                                .width(40.0)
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
                        });
                    });
                }
            });
            ui.add_space(5.0);
        }

        if !rasters.is_empty() {
            adwaita_group(ui, pal, |ui| {
                ui.label(
                    RichText::new(format!("Imagens Raster ({})", rasters.len()))
                        .color(pal.gold_hover)
                        .strong()
                        .size(11.0),
                );
                for r in &rasters {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Raster #{} ({}×{}px)",
                                r.id, r.pixel_width, r.pixel_height
                            ))
                            .monospace()
                            .color(pal.gold_hover)
                            .size(10.0),
                        );
                        ui.label(
                            RichText::new(format!("{:.1}×{:.1}mm", r.width_mm, r.height_mm))
                                .monospace()
                                .color(pal.ink_muted)
                                .size(9.5),
                        );
                    });
                    let mut p = r.pipeline.clone();
                    let mut changed = false;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Dither:").color(pal.ink_muted).size(10.0));
                        egui::ComboBox::from_id_salt(format!("dither_{}", r.id))
                            .selected_text(format!("{:?}", p.dither))
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for d in [
                                    DitherAlgorithm::FloydSteinberg,
                                    DitherAlgorithm::Atkinson,
                                    DitherAlgorithm::Threshold,
                                ] {
                                    if ui
                                        .selectable_value(&mut p.dither, d, format!("{d:?}"))
                                        .changed()
                                    {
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
                        changed |= ui.checkbox(&mut p.invert, "Inverter").changed();
                        ui.label(RichText::new("Ponto:").color(pal.ink_muted).size(10.0));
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
            ui.add_space(5.0);
        }

        if linux_button(
            ui,
            pal,
            ui.available_width(),
            25.0,
            "Parâmetros & Variáveis Globais (fx)...",
            true,
            DockBtnTone::Neutral,
        )
        .clicked()
        {
            open_sketch_modal(ui_state);
        }
    });
}

fn show_align_dock(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
) {
    let has_sel = !ui_state.selected_ids.is_empty();
    let has_two = ui_state.selected_ids.len() >= 2;
    let exact_two = ui_state.selected_ids.len() == 2;

    egui::ScrollArea::vertical().show(ui, |ui| {
        adwaita_group(ui, pal, |ui| {
            dock_section_header(
                ui,
                pal,
                "Alinhamento",
                &format!("{} sel.", ui_state.selected_ids.len()),
                pal.gold_hover,
                false,
            );
            ui.add_space(5.0);

            for row in [
                [
                    (AlignOpDto::Left, "Esq (L)"),
                    (AlignOpDto::CenterHorizontal, "Centro H"),
                    (AlignOpDto::Right, "Dir (R)"),
                ],
                [
                    (AlignOpDto::Top, "Topo (T)"),
                    (AlignOpDto::CenterVertical, "Centro V"),
                    (AlignOpDto::Bottom, "Base (B)"),
                ],
            ] {
                ui.horizontal(|ui| {
                    let gap = 4.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let bw = row_widths(ui.available_width(), 3, gap);
                    for (op, lbl) in row {
                        if linux_button(ui, pal, bw, 23.0, lbl, has_two, DockBtnTone::Neutral)
                            .clicked()
                        {
                            let _ = app.align_selection(AlignReq {
                                ids: ui_state.selected_ids.clone(),
                                op,
                            });
                        }
                    }
                });
                ui.add_space(3.0);
            }

            if linux_button(
                ui,
                pal,
                ui.available_width(),
                24.0,
                "Centralizar na Mesa (P)",
                has_sel,
                DockBtnTone::Neutral,
            )
            .clicked()
            {
                let _ = app.align_selection(AlignReq {
                    ids: ui_state.selected_ids.clone(),
                    op: AlignOpDto::CenterOnBed,
                });
            }

            ui.add_space(5.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Distribuir")
                        .color(pal.gold_hover)
                        .strong()
                        .size(11.0),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.checkbox(&mut ui_state.dist_to_bed, "Na Mesa");
                });
            });
            for row in [
                [
                    (DistributeOpDto::CentersH, "Centros H"),
                    (DistributeOpDto::CentersV, "Centros V"),
                ],
                [
                    (DistributeOpDto::SpacingH, "Espaço H"),
                    (DistributeOpDto::SpacingV, "Espaço V"),
                ],
            ] {
                ui.horizontal(|ui| {
                    let gap = 4.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let bw = row_widths(ui.available_width(), 2, gap);
                    for (dop, lbl) in row {
                        if linux_button(ui, pal, bw, 23.0, lbl, has_two, DockBtnTone::Neutral)
                            .clicked()
                        {
                            let _ = app.distribute_selection(DistributeReq {
                                ids: ui_state.selected_ids.clone(),
                                op: dop,
                                to_bed: ui_state.dist_to_bed,
                            });
                        }
                    }
                });
                ui.add_space(3.0);
            }
        });

        ui.add_space(6.0);

        adwaita_group(ui, pal, |ui| {
            dock_section_header(ui, pal, "Booleanos & Limite", "2 objetos", pal.ink_muted, false);
            ui.add_space(5.0);
            for row in [
                [(BooleanOpDto::Weld, "Soldar"), (BooleanOpDto::Trim, "Aparar")],
                [
                    (BooleanOpDto::Intersect, "Interseção"),
                    (BooleanOpDto::Xor, "XOR"),
                ],
                [
                    (BooleanOpDto::FrontMinusBack, "Frente - Verso"),
                    (BooleanOpDto::BackMinusFront, "Verso - Frente"),
                ],
            ] {
                ui.horizontal(|ui| {
                    let gap = 4.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let bw = row_widths(ui.available_width(), 2, gap);
                    for (op, lbl) in row {
                        if linux_button(ui, pal, bw, 23.0, lbl, exact_two, DockBtnTone::Neutral)
                            .clicked()
                        {
                            let _ = app.boolean_selection(BooleanReq {
                                target_id: ui_state.selected_ids[0],
                                tool_id: ui_state.selected_ids[1],
                                op,
                            });
                        }
                    }
                });
                ui.add_space(3.0);
            }
            if linux_button(
                ui,
                pal,
                ui.available_width(),
                24.0,
                "Gerar Limite Automático",
                has_sel,
                DockBtnTone::Neutral,
            )
            .clicked()
            {
                let _ = app.auto_boundary_selection(&ui_state.selected_ids);
            }
        });

        ui.add_space(6.0);

        adwaita_group(ui, pal, |ui| {
            dock_section_header(ui, pal, "Lote & Restrições", "", pal.ink_muted, false);
            ui.add_space(5.0);
            if linux_button(
                ui,
                pal,
                ui.available_width(),
                24.0,
                "Matriz Retangular / Circular...",
                has_sel,
                DockBtnTone::Neutral,
            )
            .clicked()
            {
                open_array_modal(ui_state, ArrayTab::Rect);
            }
            ui.add_space(3.0);
            if linux_button(
                ui,
                pal,
                ui.available_width(),
                24.0,
                "Contorno Múltiplo (Kerf)...",
                has_sel,
                DockBtnTone::Neutral,
            )
            .clicked()
            {
                open_array_modal(ui_state, ArrayTab::Offset);
            }
            ui.add_space(5.0);
            for row in [
                [
                    (QuickConstraintOp::Horizontal, "Horizontal"),
                    (QuickConstraintOp::Vertical, "Vertical"),
                ],
                [
                    (QuickConstraintOp::EqualSize, "Igual"),
                    (QuickConstraintOp::Concentric, "Concêntrico"),
                ],
            ] {
                ui.horizontal(|ui| {
                    let gap = 4.0;
                    ui.spacing_mut().item_spacing.x = gap;
                    let bw = row_widths(ui.available_width(), 2, gap);
                    for (op, lbl) in row {
                        if linux_button(ui, pal, bw, 23.0, lbl, has_two, DockBtnTone::Neutral)
                            .clicked()
                        {
                            let _ = app.apply_quick_constraint(QuickConstraintReq {
                                op,
                                entity_ids: ui_state.selected_ids.clone(),
                            });
                        }
                    }
                });
                ui.add_space(3.0);
            }
        });
    });
}

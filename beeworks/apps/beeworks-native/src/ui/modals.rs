use crate::machine_worker::{MachineTask, MachineWorkerHandle};
use crate::theme::{
    BG_ELEVATED, BG_OBSIDIAN, BORDER_HAIR, GOLD_HOVER, GOLD_PRIMARY, GOLD_TINT, INK_MUTED,
    INK_PRIMARY, INK_SECONDARY, STATE_ALERT, STATE_PREVIEW, STATE_READY,
};
use crate::ui::right_dock::connect_now;
use crate::ui_state::{
    ActiveModal, ArrayTab, ExportTab, MachineTab, ToastLevel, UiState, UnitMode,
};
use bw_app::{
    AppState, ArrayCircularReq, ArrayRectReq, CalPulseReq, CalRotaryReq, DeleteInternalDocReq,
    DiffBackupReq, GuardedMachineActionReq, MachineLifecycleState, OffsetCopiesReq,
    SafeWriteRegisterReq, SketchVariableReq, TransformReq, UpdateLayerReq,
    UpsertCanvasDimReq,
};
use bw_cam::{LeadType, SortAlgorithm};
use bw_protocol::{EngraveDirection, WorkMode};
use eframe::egui::{self, Key, RichText, Stroke, Vec2};

pub fn show_modals(
    ctx: &egui::Context,
    app: &mut AppState,
    ui_state: &mut UiState,
    worker: &mut MachineWorkerHandle,
) {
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
                    let create_clicked = ui
                        .horizontal(|ui| {
                            let c = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Criar").color(BG_OBSIDIAN).strong(),
                                    )
                                    .fill(GOLD_PRIMARY),
                                )
                                .clicked();
                            if ui.button("Cancelar").clicked() {
                                close_modal = true;
                            }
                            c
                        })
                        .inner;
                    if create_clicked || ctx.input(|i| i.key_pressed(Key::Enter)) {
                        app.new_document(name.clone(), bed_w, bed_h);
                        ui_state.bed_w_buf = format!("{:.1}", bed_w * ui_state.unit_mode.factor());
                        ui_state.bed_h_buf = format!("{:.1}", bed_h * ui_state.unit_mode.factor());
                        ui_state.selected_ids.clear();
                        ui_state.show_welcome = false;
                        ui_state.camera.needs_initial_fit = true;
                        close_modal = true;
                    } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
                        close_modal = true;
                    }
                    if !close_modal {
                        ui_state.modal = Some(ActiveModal::NewDoc { name, bed_w, bed_h });
                    }
                });
        }

        ActiveModal::Array {
            mut tab,
            mut count_x,
            mut count_y,
            mut offset_x,
            mut offset_y,
            mut disloc_x,
            mut disloc_y,
            mut circ_count,
            mut circ_radius,
            mut circ_angle,
            mut circ_rotate,
            mut off_out,
            mut off_step,
            mut off_copies,
            mut off_keep_orig,
        } => {
            let sel_cnt = ui_state.selected_ids.len();
            egui::Window::new(format!("Matriz, Repetição & Contorno ({sel_cnt} sel.)"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(430.0);
                    ui.columns(3, |cols| {
                        for (i, (t, lbl)) in [
                            (ArrayTab::Rect, "Grade Retangular"),
                            (ArrayTab::Circular, "Matriz Circular"),
                            (ArrayTab::Offset, "Contorno Múltiplo"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let act = tab == t;
                            if cols[i]
                                .add(
                                    egui::Button::new(
                                        RichText::new(lbl).color(if act { GOLD_PRIMARY } else { INK_PRIMARY }),
                                    )
                                    .fill(if act { GOLD_TINT } else { BG_ELEVATED })
                                    .stroke(Stroke::new(1.0, if act { GOLD_PRIMARY } else { BORDER_HAIR }))
                                    .min_size(Vec2::new(cols[i].available_width(), 24.0)),
                                )
                                .clicked()
                            {
                                tab = t;
                            }
                        }
                    });
                    ui.add_space(8.0);

                    match tab {
                        ArrayTab::Rect => {
                            egui::Grid::new("arr_rect_grid").num_columns(4).spacing([8.0, 6.0]).show(ui, |ui| {
                                ui.label("Colunas (X):");
                                ui.add(egui::DragValue::new(&mut count_x).range(1..=100));
                                ui.label("Linhas (Y):");
                                ui.add(egui::DragValue::new(&mut count_y).range(1..=100));
                                ui.end_row();

                                ui.label("Folga H (mm):");
                                ui.add(egui::DragValue::new(&mut offset_x).speed(0.5));
                                ui.label("Folga V (mm):");
                                ui.add(egui::DragValue::new(&mut offset_y).speed(0.5));
                                ui.end_row();

                                ui.label("Tijolo X (mm):");
                                ui.add(egui::DragValue::new(&mut disloc_x).speed(0.5));
                                ui.label("Tijolo Y (mm):");
                                ui.add(egui::DragValue::new(&mut disloc_y).speed(0.5));
                                ui.end_row();
                            });
                            ui.add_space(6.0);
                            if ui
                                .add_enabled(
                                    sel_cnt >= 1,
                                    egui::Button::new(
                                        RichText::new(format!("Gerar {} Peça(s) na Grade", count_x * count_y))
                                            .color(BG_OBSIDIAN)
                                            .strong(),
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
                                    dislocation_x_mm: disloc_x,
                                    dislocation_y_mm: disloc_y,
                                }) {
                                    Ok(_) => {
                                        ui_state.notify(ToastLevel::Success, "Matriz retangular criada.");
                                        close_modal = true;
                                    }
                                    Err(e) => ui_state.notify(ToastLevel::Warn, e),
                                }
                            }
                        }
                        ArrayTab::Circular => {
                            egui::Grid::new("arr_circ_grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                ui.label("Total de Cópias:");
                                ui.add(egui::DragValue::new(&mut circ_count).range(2..=120));
                                ui.end_row();
                                ui.label("Raio da Matriz (mm):");
                                ui.add(egui::DragValue::new(&mut circ_radius).range(0.0..=2000.0));
                                ui.end_row();
                                ui.label("Ângulo Total (°):");
                                ui.add(egui::DragValue::new(&mut circ_angle).range(10.0..=360.0).speed(15.0));
                                ui.end_row();
                            });
                            ui.checkbox(&mut circ_rotate, "Rotacionar cópias ao centro");
                            ui.add_space(6.0);
                            if ui
                                .add_enabled(
                                    sel_cnt >= 1,
                                    egui::Button::new(
                                        RichText::new(format!("Gerar Matriz Circular ({circ_count}×)"))
                                            .color(BG_OBSIDIAN)
                                            .strong(),
                                    )
                                    .fill(GOLD_PRIMARY),
                                )
                                .clicked()
                            {
                                match app.array_circular_selection(ArrayCircularReq {
                                    ids: ui_state.selected_ids.clone(),
                                    count: circ_count,
                                    radius_mm: circ_radius,
                                    total_angle_deg: circ_angle,
                                    rotate_copies: circ_rotate,
                                }) {
                                    Ok(_) => {
                                        ui_state.notify(ToastLevel::Success, "Matriz circular criada.");
                                        close_modal = true;
                                    }
                                    Err(e) => ui_state.notify(ToastLevel::Warn, e),
                                }
                            }
                        }
                        ArrayTab::Offset => {
                            ui.columns(2, |cols| {
                                if cols[0]
                                    .selectable_label(off_out, "Para Fora (+)")
                                    .clicked()
                                {
                                    off_out = true;
                                }
                                if cols[1]
                                    .selectable_label(!off_out, "Para Dentro (-)")
                                    .clicked()
                                {
                                    off_out = false;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Passo (mm):");
                                ui.add(egui::DragValue::new(&mut off_step).range(0.05..=200.0).speed(0.5));
                                ui.label("Contornos:");
                                ui.add(egui::DragValue::new(&mut off_copies).range(1..=30));
                            });
                            ui.checkbox(&mut off_keep_orig, "Manter contorno original");
                            ui.add_space(6.0);
                            if ui
                                .add_enabled(
                                    sel_cnt >= 1,
                                    egui::Button::new(
                                        RichText::new(format!("Aplicar {off_copies} Contorno(s)"))
                                            .color(BG_OBSIDIAN)
                                            .strong(),
                                    )
                                    .fill(GOLD_PRIMARY),
                                )
                                .clicked()
                            {
                                let step_mm = if off_out {
                                    off_step.abs()
                                } else {
                                    -off_step.abs()
                                };
                                match app.offset_copies_selection(OffsetCopiesReq {
                                    ids: ui_state.selected_ids.clone(),
                                    step_mm,
                                    copies: off_copies,
                                    keep_original: off_keep_orig,
                                }) {
                                    Ok(_) => {
                                        ui_state.notify(ToastLevel::Success, "Contornos múltiplos gerados.");
                                        close_modal = true;
                                    }
                                    Err(e) => ui_state.notify(ToastLevel::Warn, e),
                                }
                            }
                        }
                    }

                    ui.separator();
                    if ui.button("Fechar").clicked() {
                        close_modal = true;
                    }
                    if !close_modal {
                        ui_state.modal = Some(ActiveModal::Array {
                            tab,
                            count_x,
                            count_y,
                            offset_x,
                            offset_y,
                            disloc_x,
                            disloc_y,
                            circ_count,
                            circ_radius,
                            circ_angle,
                            circ_rotate,
                            off_out,
                            off_step,
                            off_copies,
                            off_keep_orig,
                        });
                    }
                });
        }

        ActiveModal::QuickNudge {
            mut step_buf,
            mut dx_buf,
            mut dy_buf,
            mut focused_once,
        } => {
            egui::Window::new("Deslocamento Rápido (Enter)")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -40.0])
                .show(ctx, |ui| {
                    let u = ui_state.unit_mode.label();
                    let factor = ui_state.unit_mode.factor();
                    let enter_before = ctx.input(|i| i.key_pressed(Key::Enter));
                    let mut enter_commit = false;

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("ΔX:").color(INK_MUTED));
                        let te_dx = ui.add(
                            egui::TextEdit::singleline(&mut dx_buf)
                                .desired_width(64.0)
                                .font(egui::FontId::monospace(12.0)),
                        );
                        if !focused_once {
                            te_dx.request_focus();
                            focused_once = true;
                        }
                        ui.label(RichText::new("ΔY:").color(INK_MUTED));
                        let te_dy = ui.add(
                            egui::TextEdit::singleline(&mut dy_buf)
                                .desired_width(64.0)
                                .font(egui::FontId::monospace(12.0)),
                        );
                        ui.label(RichText::new(u).color(GOLD_HOVER));
                        if enter_before
                            && (te_dx.has_focus()
                                || te_dy.has_focus()
                                || te_dx.lost_focus()
                                || te_dy.lost_focus())
                        {
                            enter_commit = true;
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Passo (setas):").color(INK_MUTED));
                        let te_step = ui.add(
                            egui::TextEdit::singleline(&mut step_buf)
                                .desired_width(64.0)
                                .font(egui::FontId::monospace(11.5)),
                        );
                        ui.label(RichText::new(u).color(INK_MUTED));
                        if enter_before && (te_step.has_focus() || te_step.lost_focus()) {
                            enter_commit = true;
                        }
                    });

                    let parsed_step = parse_distance_to_mm(&step_buf, ui_state.unit_mode);
                    let active_step = parsed_step.unwrap_or(ui_state.tool_cfg.nudge_mm).max(0.01);
                    let dx_mm = dx_buf
                        .replace(',', ".")
                        .trim()
                        .parse::<f64>()
                        .map(|v| v / factor)
                        .unwrap_or(0.0);
                    let dy_mm = dy_buf
                        .replace(',', ".")
                        .trim()
                        .parse::<f64>()
                        .map(|v| v / factor)
                        .unwrap_or(0.0);

                    let mut arrow_dir = ctx.input(|i| {
                        if i.key_pressed(Key::ArrowLeft) {
                            Some((-1.0, 0.0))
                        } else if i.key_pressed(Key::ArrowRight) {
                            Some((1.0, 0.0))
                        } else if i.key_pressed(Key::ArrowUp) {
                            Some((0.0, -1.0))
                        } else if i.key_pressed(Key::ArrowDown) {
                            Some((0.0, 1.0))
                        } else {
                            None
                        }
                    });

                    ui.horizontal(|ui| {
                        if ui.small_button("←").clicked() {
                            arrow_dir = Some((-1.0, 0.0));
                        }
                        if ui.small_button("↑").clicked() {
                            arrow_dir = Some((0.0, -1.0));
                        }
                        if ui.small_button("↓").clicked() {
                            arrow_dir = Some((0.0, 1.0));
                        }
                        if ui.small_button("→").clicked() {
                            arrow_dir = Some((1.0, 0.0));
                        }
                        if ui
                            .add(egui::Button::new(RichText::new("Deslocar (Enter)").color(BG_OBSIDIAN).strong()).fill(GOLD_PRIMARY))
                            .clicked()
                        {
                            enter_commit = true;
                        }
                        if ui.small_button("Esc").clicked() {
                            close_modal = true;
                        }
                    });

                    if let Some((sx, sy)) = arrow_dir {
                        ui_state.tool_cfg.nudge_mm = active_step;
                        if !ui_state.selected_ids.is_empty() {
                            let _ = app.transform_selection(TransformReq {
                                ids: ui_state.selected_ids.clone(),
                                dx: sx * active_step,
                                dy: sy * active_step,
                                scale_x: None,
                                scale_y: None,
                                rotate_deg: None,
                                pivot_x: None,
                                pivot_y: None,
                                skew_x_deg: None,
                                skew_y_deg: None,
                            });
                            ui_state.prop_buf.synced_hash = u64::MAX;
                        }
                        close_modal = true;
                    } else if enter_commit || enter_before {
                        ui_state.tool_cfg.nudge_mm = active_step;
                        if !ui_state.selected_ids.is_empty()
                            && (dx_mm.abs() > 1e-6 || dy_mm.abs() > 1e-6)
                        {
                            let _ = app.transform_selection(TransformReq {
                                ids: ui_state.selected_ids.clone(),
                                dx: dx_mm,
                                dy: dy_mm,
                                scale_x: None,
                                scale_y: None,
                                rotate_deg: None,
                                pivot_x: None,
                                pivot_y: None,
                                skew_x_deg: None,
                                skew_y_deg: None,
                            });
                            ui_state.prop_buf.synced_hash = u64::MAX;
                        }
                        close_modal = true;
                    } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
                        close_modal = true;
                    }

                    if !close_modal {
                        ui_state.modal = Some(ActiveModal::QuickNudge {
                            step_buf,
                            dx_buf,
                            dy_buf,
                            focused_once,
                        });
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
                        ui.set_width(430.0);
                        ui.horizontal(|ui| {
                            if ui.button("Preset MDF 3mm").clicked() {
                                params.work_mode = WorkMode::Cut;
                                params.speed_mms = 18.0;
                                params.laser1_work_power_pct = 75.0;
                                params.laser1_corner_power_pct = 48.0;
                                params.air_blow = true;
                                sync_corner = false;
                            }
                            if ui.button("Preset Acrílico 5mm").clicked() {
                                params.work_mode = WorkMode::Cut;
                                params.speed_mms = 10.0;
                                params.laser1_work_power_pct = 85.0;
                                params.laser1_corner_power_pct = 55.0;
                                params.air_blow = true;
                                sync_corner = false;
                            }
                            if ui.button("Gravação Rápida").clicked() {
                                params.work_mode = WorkMode::Engrave;
                                params.speed_mms = 320.0;
                                params.laser1_work_power_pct = 24.0;
                                params.laser1_corner_power_pct = 14.0;
                                params.scan_gap_mm = 0.08;
                                sync_corner = false;
                            }
                        });
                        ui.separator();

                        egui::Grid::new("layer_edit_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                            ui.label("Modo de Operação:");
                            egui::ComboBox::from_id_salt("le_work_mode")
                                .selected_text(format!("{:?}", params.work_mode))
                                .show_ui(ui, |ui| {
                                    for (m, lbl) in [
                                        (WorkMode::Cut, "Cut (Corte)"),
                                        (WorkMode::Engrave, "Engrave (Gravação)"),
                                        (WorkMode::Hole, "Hole (Furação)"),
                                        (WorkMode::CenterHole, "CenterHole"),
                                        (WorkMode::EngraveThenCut, "EngraveThenCut"),
                                    ] {
                                        ui.selectable_value(&mut params.work_mode, m, lbl);
                                    }
                                });
                            ui.end_row();

                            ui.label("Velocidade (mm/s):");
                            ui.add(egui::DragValue::new(&mut params.speed_mms).range(0.5..=2000.0).speed(0.5));
                            ui.end_row();

                            ui.label("Potência Trabalho (%):");
                            ui.add(egui::DragValue::new(&mut params.laser1_work_power_pct).range(0.0..=100.0));
                            ui.end_row();

                            ui.label("Potência Canto (%):");
                            ui.horizontal(|ui| {
                                ui.add_enabled(
                                    !sync_corner,
                                    egui::DragValue::new(&mut params.laser1_corner_power_pct)
                                        .range(0.0..=params.laser1_work_power_pct),
                                );
                                ui.checkbox(&mut sync_corner, "Igual trabalho");
                            });
                            if sync_corner {
                                params.laser1_corner_power_pct = params.laser1_work_power_pct;
                            }
                            ui.end_row();

                            ui.label("Sobreposição (mm):");
                            ui.add(egui::DragValue::new(&mut params.overlap_mm).range(0.0..=10.0).speed(0.05));
                            ui.end_row();

                            ui.label("Passo Scanline (mm):");
                            ui.add(egui::DragValue::new(&mut params.scan_gap_mm).range(0.02..=2.0).speed(0.01));
                            ui.end_row();

                            ui.label("Direção Gravação:");
                            egui::ComboBox::from_id_salt("le_eng_dir")
                                .selected_text(format!("{:?}", params.engrave_direction))
                                .show_ui(ui, |ui| {
                                    for (d, lbl) in [
                                        (EngraveDirection::XSwing, "X Swing (Bidirecional)"),
                                        (EngraveDirection::XUnilateralism, "X Unilateral"),
                                        (EngraveDirection::YSwing, "Y Swing"),
                                        (EngraveDirection::YUnilateralism, "Y Unilateral"),
                                    ] {
                                        ui.selectable_value(&mut params.engrave_direction, d, lbl);
                                    }
                                });
                            ui.end_row();
                        });

                        ui.checkbox(&mut params.is_output, "Habilitar Saída (Output)");
                        ui.checkbox(&mut params.air_blow, "Sopro de Ar (Air Assist)");

                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Salvar Parâmetros").color(BG_OBSIDIAN).strong(),
                                    )
                                    .fill(GOLD_PRIMARY),
                                )
                                .clicked()
                            {
                                close_modal = true;
                            }
                            if ui.button("Fechar").clicked() {
                                close_modal = true;
                            }
                        });
                    });
                let _ = app.update_layer_params(UpdateLayerReq { layer_id, params });
            } else {
                close_modal = true;
            }
        }

        ActiveModal::Export {
            mut tab,
            mut format,
            mut only_selected,
            mut only_output_layers,
            mut bounds_mode,
            mut ps_level,
            mut color_space,
            mut text_as_curves,
            mut dpi,
            mut transparent_bg,
        } => {
            let ext_upper = format.to_uppercase();
            egui::Window::new(format!("Exportar {ext_upper} — {}", app.active_tab().doc.name))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(480.0);
                    ui.horizontal(|ui| {
                        for (t, lbl) in [(ExportTab::General, "Geral"), (ExportTab::Advanced, "Avançadas")] {
                            let act = tab == t;
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(lbl).color(if act { BG_OBSIDIAN } else { INK_PRIMARY }).strong(),
                                    )
                                    .fill(if act { GOLD_PRIMARY } else { BG_ELEVATED }),
                                )
                                .clicked()
                            {
                                tab = t;
                            }
                        }
                    });
                    ui.separator();

                    match tab {
                        ExportTab::General => {
                            ui.horizontal(|ui| {
                                ui.label("Formato:");
                                egui::ComboBox::from_id_salt("exp_fmt_cb")
                                    .selected_text(&ext_upper)
                                    .width(260.0)
                                    .show_ui(ui, |ui| {
                                        for (id, lbl) in [
                                            ("eps", "EPS — PostScript Encapsulado (.eps)"),
                                            ("ai", "AI — Adobe Illustrator (.ai)"),
                                            ("svg", "SVG — Vetor Escalável (.svg)"),
                                            ("dxf", "DXF — AutoCAD R12/AC1009 (.dxf)"),
                                            ("plt", "PLT — HPGL Plotter (.plt)"),
                                            ("pdf", "PDF — Documento Vetorial (.pdf)"),
                                            ("png", "PNG — Imagem Raster (.png)"),
                                            ("jpg", "JPG — Imagem JPEG (.jpg)"),
                                            ("bmp", "BMP — Bitmap (.bmp)"),
                                            ("webp", "WEBP — Imagem Moderna (.webp)"),
                                            ("rd", "RD — Controladora Ruida/PhSoft (.rd)"),
                                        ] {
                                            ui.selectable_value(&mut format, id.to_string(), lbl);
                                        }
                                    });
                            });

                            if format == "eps" {
                                ui.group(|ui| {
                                    ui.label(RichText::new("Compatibilidade PostScript").color(GOLD_HOVER).size(11.0));
                                    ui.horizontal(|ui| {
                                        ui.label("Nível:");
                                        ui.selectable_value(&mut ps_level, "level2".to_string(), "Nível 2");
                                        ui.selectable_value(&mut ps_level, "level3".to_string(), "Nível 3");
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label("Cor:");
                                        ui.selectable_value(&mut color_space, "rgb".to_string(), "RGB");
                                        ui.selectable_value(&mut color_space, "cmyk".to_string(), "CMYK");
                                        ui.selectable_value(&mut color_space, "grayscale".to_string(), "Cinza");
                                    });
                                    ui.checkbox(&mut text_as_curves, "Exportar texto como Curvas");
                                });
                            } else if matches!(format.as_str(), "png" | "jpg" | "bmp" | "webp") {
                                ui.group(|ui| {
                                    ui.label(RichText::new("Resolução da Imagem").color(GOLD_HOVER).size(11.0));
                                    ui.horizontal(|ui| {
                                        ui.label("DPI:");
                                        for d in [96_u32, 150, 300, 600] {
                                            ui.selectable_value(&mut dpi, d, format!("{d} DPI"));
                                        }
                                    });
                                    if format == "png" || format == "webp" {
                                        ui.checkbox(&mut transparent_bg, "Fundo transparente");
                                    }
                                });
                            }

                            ui.group(|ui| {
                                ui.label(RichText::new("Limites & Seleção").color(GOLD_HOVER).size(11.0));
                                ui.horizontal(|ui| {
                                    ui.selectable_value(&mut bounds_mode, "objects".to_string(), "Limites pelos Objetos");
                                    ui.selectable_value(&mut bounds_mode, "page".to_string(), "Limites da Mesa (1:1)");
                                });
                                if !ui_state.selected_ids.is_empty() {
                                    ui.checkbox(
                                        &mut only_selected,
                                        format!("Exportar somente selecionados ({})", ui_state.selected_ids.len()),
                                    );
                                }
                                ui.checkbox(&mut only_output_layers, "Exportar somente camadas com Saída = ON");
                            });
                        }
                        ExportTab::Advanced => {
                            ui.label(RichText::new("• Curvas cúbicas preservadas nativamente em SVG, EPS, AI e PDF.").size(11.5));
                            ui.label(RichText::new("• Geometrias de construção e objetos ocultos são ignorados.").size(11.5));
                            ui.label(RichText::new("• DXF e PLT usam tolerância sub-milimétrica em escala 1:1 mm.").size(11.5));
                        }
                    }

                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("OK — Exportar {ext_upper}"))
                                        .color(BG_OBSIDIAN)
                                        .strong(),
                                )
                                .fill(GOLD_PRIMARY),
                            )
                            .clicked()
                        {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_file_name(format!("{}.{}", app.active_tab().doc.name, format))
                                .save_file()
                            {
                                match app.export_document_to_path(bw_app::ExportToPathReq {
                                    path: path.to_string_lossy().to_string(),
                                    format: Some(format.clone()),
                                    only_output_layers,
                                    only_selected,
                                    selected_ids: ui_state.selected_ids.clone(),
                                    bounds_mode: Some(bounds_mode.clone()),
                                    eps_ps_level: Some(ps_level.clone()),
                                    eps_color_space: Some(color_space.clone()),
                                    text_as_curves: Some(text_as_curves),
                                    dpi: Some(dpi),
                                    transparent_bg: Some(transparent_bg),
                                }) {
                                    Ok(_) => {
                                        ui_state.notify(ToastLevel::Success, format!("Exportado .{format} com sucesso."));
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
                            tab,
                            format,
                            only_selected,
                            only_output_layers,
                            bounds_mode,
                            ps_level,
                            color_space,
                            text_as_curves,
                            dpi,
                            transparent_bg,
                        });
                    }
                });
        }

        ActiveModal::MachineSetup { mut tab } => {
            let is_connected = app.machine_status.state != MachineLifecycleState::Disconnected;
            egui::Window::new("Controladora, Segurança, Backup & Calibração")
                .collapsible(false)
                .resizable(true)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(580.0);
                    ui.columns(4, |cols| {
                        for (i, (t, lbl)) in [
                            (MachineTab::Status, "Identidade & Status"),
                            (MachineTab::Params, "Parâmetros & Fábrica"),
                            (MachineTab::Backup, "Backup & Diff"),
                            (MachineTab::Calib, "Calibração & Memória"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let act = tab == t;
                            if cols[i]
                                .add(
                                    egui::Button::new(
                                        RichText::new(lbl)
                                            .color(if act { GOLD_PRIMARY } else { INK_PRIMARY })
                                            .size(11.0),
                                    )
                                    .fill(if act { GOLD_TINT } else { BG_ELEVATED })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if act { GOLD_PRIMARY } else { BORDER_HAIR },
                                    ))
                                    .min_size(Vec2::new(cols[i].available_width(), 24.0)),
                                )
                                .clicked()
                            {
                                tab = t;
                            }
                        }
                    });
                    ui.separator();

                    match tab {
                        MachineTab::Status => {
                            ui.columns(2, |cols| {
                                cols[0].group(|ui| {
                                    ui.label(RichText::new("Estado / Chave da Placa").color(INK_MUTED).size(10.0));
                                    ui.label(
                                        RichText::new(format!(
                                            "{:?} {}",
                                            app.machine_status.state,
                                            app.machine_status
                                                .machine_key
                                                .as_deref()
                                                .map(|k| format!("· Key {k}"))
                                                .unwrap_or_default()
                                        ))
                                        .monospace()
                                        .color(if is_connected { STATE_READY } else { INK_MUTED }),
                                    );
                                });
                                cols[1].group(|ui| {
                                    ui.label(RichText::new("Cabeçote / Endpoint").color(INK_MUTED).size(10.0));
                                    ui.label(
                                        RichText::new(
                                            app.machine_status
                                                .endpoint
                                                .as_deref()
                                                .unwrap_or("Desconectada (Modo Seguro)"),
                                        )
                                        .monospace(),
                                    );
                                });
                            });
                            ui.horizontal(|ui| {
                                ui.selectable_value(&mut ui_state.machine_ui.use_udp, false, "USB FTDI (RawStream 921600)");
                                ui.selectable_value(&mut ui_state.machine_ui.use_udp, true, "UDP (Checksum16 40200/50200)");
                            });
                            ui.horizontal(|ui| {
                                if ui_state.machine_ui.use_udp {
                                    ui.label("IP:");
                                    ui.text_edit_singleline(&mut ui_state.machine_ui.udp_ip);
                                } else {
                                    ui.label("Porta COM:");
                                    ui.text_edit_singleline(&mut ui_state.machine_ui.port_name);
                                }
                                ui.checkbox(&mut ui_state.machine_ui.simulate_offline, "Simulador Offline");
                            });
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(
                                        !worker.busy,
                                        egui::Button::new(
                                            RichText::new("Conectar (Somente Leitura)")
                                                .color(BG_OBSIDIAN)
                                                .strong(),
                                        )
                                        .fill(GOLD_PRIMARY),
                                    )
                                    .clicked()
                                {
                                    connect_now(worker, ui_state, ctx);
                                }
                                if is_connected && ui.button("Desconectar").clicked() {
                                    worker.send(MachineTask::Disconnect, Some(ctx.clone()));
                                }
                            });
                            ui.separator();
                            ui.label(RichText::new("Console WireTap (Últimos eventos TX/RX)").color(INK_MUTED).size(10.5));
                            egui::Frame::new().fill(BG_OBSIDIAN).stroke(Stroke::new(1.0, BORDER_HAIR)).inner_margin(6).show(ui, |ui| {
                                ui.set_min_height(110.0);
                                egui::ScrollArea::vertical().max_height(130.0).show(ui, |ui| {
                                    if app.machine_status.wire_log.is_empty() {
                                        ui.label(RichText::new("Nenhum tráfego registrado nesta sessão.").color(INK_MUTED).size(10.5));
                                    } else {
                                        for e in app.machine_status.wire_log.iter().rev().take(30) {
                                            ui.label(
                                                RichText::new(format!("[{}] {}: {}", e.direction, e.command, e.detail))
                                                    .monospace()
                                                    .color(STATE_READY)
                                                    .size(10.0),
                                            );
                                        }
                                    }
                                });
                            });
                        }

                        MachineTab::Params => {
                            egui::Grid::new("cam_cfg_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                                ui.label("Algoritmo de Ordenação CAM:");
                                egui::ComboBox::from_id_salt("mc_sort")
                                    .selected_text(format!("{:?}", ui_state.cam_sort_algo))
                                    .show_ui(ui, |ui| {
                                        for a in [
                                            SortAlgorithm::TwoOpt,
                                            SortAlgorithm::NearestNeighbor,
                                            SortAlgorithm::ByLayer,
                                            SortAlgorithm::None,
                                        ] {
                                            ui.selectable_value(&mut ui_state.cam_sort_algo, a, format!("{a:?}"));
                                        }
                                    });
                                ui.end_row();
                                ui.label("Lead-in / Out:");
                                egui::ComboBox::from_id_salt("mc_lead")
                                    .selected_text(format!("{:?}", ui_state.cam_lead_kind))
                                    .show_ui(ui, |ui| {
                                        for l in [
                                            LeadType::None,
                                            LeadType::Line,
                                            LeadType::Arc90,
                                            LeadType::ArcPlusLine,
                                        ] {
                                            ui.selectable_value(&mut ui_state.cam_lead_kind, l, format!("{l:?}"));
                                        }
                                    });
                                ui.end_row();
                                ui.label("Compensação Kerf Global (mm):");
                                ui.add(egui::DragValue::new(&mut ui_state.cam_kerf_mm).range(0.0..=5.0).speed(0.05));
                                ui.end_row();
                            });
                            ui.checkbox(&mut ui_state.cam_inside_first, "Furos internos antes (In-to-Out)");

                            ui.separator();
                            ui.label(RichText::new("Escrita Verificada de Registrador (Fábrica / Eixos)").strong());
                            ui.horizontal(|ui| {
                                ui.label("Reg (hex):");
                                ui.add(egui::TextEdit::singleline(&mut ui_state.machine_ui.reg_addr_hex).desired_width(80.0));
                                ui.label("Valor u32:");
                                ui.add(egui::TextEdit::singleline(&mut ui_state.machine_ui.reg_val_str).desired_width(110.0));
                            });
                            ui.horizontal(|ui| {
                                ui.checkbox(
                                    &mut ui_state.machine_ui.write_confirmed,
                                    RichText::new("Confirmo gravação e leitura de verificação (ReadOnly será bloqueado)")
                                        .color(STATE_ALERT)
                                        .size(10.5),
                                );
                                if ui
                                    .add_enabled(
                                        is_connected && ui_state.machine_ui.write_confirmed && !worker.busy,
                                        egui::Button::new("Gravar e Verificar"),
                                    )
                                    .clicked()
                                {
                                    let reg_s = ui_state.machine_ui.reg_addr_hex.trim();
                                    let reg = u16::from_str_radix(reg_s.trim_start_matches("0x"), 16);
                                    let val_s = ui_state.machine_ui.reg_val_str.trim();
                                    let val = if let Some(h) = val_s.strip_prefix("0x") {
                                        u32::from_str_radix(h, 16)
                                    } else {
                                        val_s.parse::<u32>()
                                    };
                                    if let (Ok(register), Ok(value)) = (reg, val) {
                                        worker.send(
                                            MachineTask::WriteRegisterSafe(SafeWriteRegisterReq {
                                                register,
                                                value,
                                                confirmed_by_operator: true,
                                            }),
                                            Some(ctx.clone()),
                                        );
                                    }
                                }
                            });
                        }

                        MachineTab::Backup => {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut ui_state.machine_ui.backup_label)
                                        .desired_width(240.0)
                                        .hint_text("Rótulo (ex: Fabrica_Original)"),
                                );
                                if ui
                                    .add_enabled(
                                        is_connected && !worker.busy,
                                        egui::Button::new("Capturar Snapshot (6 Grupos)"),
                                    )
                                    .clicked()
                                {
                                    let lbl = ui_state.machine_ui.backup_label.trim().to_string();
                                    worker.send(
                                        MachineTask::CaptureBackup(if lbl.is_empty() { None } else { Some(lbl) }),
                                        Some(ctx.clone()),
                                    );
                                    ui_state.machine_ui.backup_label.clear();
                                }
                            });
                            if app.machine_backups.is_empty() {
                                ui.label(RichText::new("Nenhum backup capturado. Conecte a placa e capture um snapshot.").color(INK_MUTED).size(11.0));
                            } else {
                                for b in &app.machine_backups {
                                    ui.label(
                                        RichText::new(format!("#{} · {} ({} regs)", b.index + 1, b.label, b.snapshot.entries.len()))
                                            .monospace()
                                            .size(11.0),
                                    );
                                }
                                if app.machine_backups.len() >= 2 {
                                    ui.separator();
                                    ui.horizontal(|ui| {
                                        egui::ComboBox::from_id_salt("bk_before")
                                            .selected_text(format!("#{}", ui_state.machine_ui.diff_before_idx + 1))
                                            .show_ui(ui, |ui| {
                                                for b in &app.machine_backups {
                                                    ui.selectable_value(&mut ui_state.machine_ui.diff_before_idx, b.index, &b.label);
                                                }
                                            });
                                        egui::ComboBox::from_id_salt("bk_after")
                                            .selected_text(format!("#{}", ui_state.machine_ui.diff_after_idx + 1))
                                            .show_ui(ui, |ui| {
                                                for b in &app.machine_backups {
                                                    ui.selectable_value(&mut ui_state.machine_ui.diff_after_idx, b.index, &b.label);
                                                }
                                            });
                                        if ui.button("Comparar Diff").clicked() {
                                            ui_state.machine_ui.diff_rows = app
                                                .machine_diff_backup(DiffBackupReq {
                                                    before_index: ui_state.machine_ui.diff_before_idx,
                                                    after_index: ui_state.machine_ui.diff_after_idx,
                                                })
                                                .ok();
                                        }
                                    });
                                    if let Some(rows) = &ui_state.machine_ui.diff_rows {
                                        egui::ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
                                            if rows.is_empty() {
                                                ui.label(RichText::new("Nenhuma divergência entre snapshots.").color(STATE_READY).size(10.5));
                                            } else {
                                                for d in rows {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{} ({}): {:?} → {:?}",
                                                            d.register_hex, d.name, d.before, d.after
                                                        ))
                                                        .monospace()
                                                        .size(10.0),
                                                    );
                                                }
                                            }
                                        });
                                    }
                                }
                            }
                        }

                        MachineTab::Calib => {
                            ui.label(RichText::new("Calibração de Passo Linear (µm/pulso)").strong());
                            ui.horizontal(|ui| {
                                ui.label("Atual µm:");
                                ui.add(egui::DragValue::new(&mut ui_state.machine_ui.cal_current_um).speed(0.01));
                                ui.label("Esp. mm:");
                                ui.add(egui::DragValue::new(&mut ui_state.machine_ui.cal_expected_mm).speed(0.5));
                                ui.label("Med. mm:");
                                ui.add(egui::DragValue::new(&mut ui_state.machine_ui.cal_measured_mm).speed(0.1));
                                if ui.button("Calcular").clicked() {
                                    ui_state.machine_ui.pulse_res = AppState::calc_pulse(&CalPulseReq {
                                        current_um: ui_state.machine_ui.cal_current_um,
                                        expected_mm: ui_state.machine_ui.cal_expected_mm,
                                        measured_mm: ui_state.machine_ui.cal_measured_mm,
                                    })
                                    .ok();
                                }
                            });
                            if let Some(pr) = &ui_state.machine_ui.pulse_res {
                                ui.label(
                                    RichText::new(format!("Novo pulso: {:.6} µm (erro {:+.2}%)", pr.new_um, pr.error_pct))
                                        .monospace()
                                        .color(GOLD_HOVER)
                                        .size(11.0),
                                );
                            }

                            ui.separator();
                            ui.label(RichText::new("Calibração Eixo Rotativo").strong());
                            ui.horizontal(|ui| {
                                ui.label("Micropassos:");
                                ui.add(egui::DragValue::new(&mut ui_state.machine_ui.rot_microsteps));
                                ui.label("Polia:");
                                ui.add(egui::DragValue::new(&mut ui_state.machine_ui.rot_driven_teeth));
                                ui.label("Motor:");
                                ui.add(egui::DragValue::new(&mut ui_state.machine_ui.rot_motor_teeth));
                                ui.label("Ø mm:");
                                ui.add(egui::DragValue::new(&mut ui_state.machine_ui.rot_diameter_mm));
                                if ui.button("Calcular").clicked() {
                                    ui_state.machine_ui.rotary_res = AppState::calc_rotary(&CalRotaryReq {
                                        microsteps: ui_state.machine_ui.rot_microsteps,
                                        driven_teeth: ui_state.machine_ui.rot_driven_teeth,
                                        motor_teeth: ui_state.machine_ui.rot_motor_teeth,
                                        diameter_mm: Some(ui_state.machine_ui.rot_diameter_mm),
                                    })
                                    .ok();
                                }
                            });
                            if let Some(rr) = &ui_state.machine_ui.rotary_res {
                                ui.label(
                                    RichText::new(format!(
                                        "Pulsos/volta: {:.0}{}",
                                        rr.pulses_per_round,
                                        rr.rotary_pulse_unit_um
                                            .map(|u| format!(" · {u:.4} µm"))
                                            .unwrap_or_default()
                                    ))
                                    .monospace()
                                    .color(GOLD_HOVER)
                                    .size(11.0),
                                );
                            }

                            ui.separator();
                            ui.label(
                                RichText::new(format!("Memória Interna da Controladora ({} arq.)", app.machine_docs.len()))
                                    .strong(),
                            );
                            for doc in app.machine_docs.clone() {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("Slot #{} · {} ({} B)", doc.slot, doc.name, doc.size_bytes))
                                            .monospace()
                                            .size(10.5),
                                    );
                                    if ui
                                        .add_enabled(is_connected && !worker.busy, egui::Button::new("Excluir").small())
                                        .clicked()
                                    {
                                        worker.send(
                                            MachineTask::DeleteInternalDoc(DeleteInternalDocReq {
                                                slot: doc.slot,
                                                confirmed_by_operator: true,
                                            }),
                                            Some(ctx.clone()),
                                        );
                                    }
                                });
                            }
                        }
                    }

                    ui.separator();
                    if ui.button("Fechar").clicked() {
                        close_modal = true;
                    }
                    if !close_modal {
                        ui_state.modal = Some(ActiveModal::MachineSetup { tab });
                    }
                });
        }

        ActiveModal::SketchVariables {
            mut var_name,
            mut var_val,
            mut var_desc,
            mut dim_edits,
        } => {
            egui::Window::new("Parâmetros & Variáveis Globais (fx)")
                .collapsible(false)
                .resizable(true)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(560.0);
                    ui.label(
                        RichText::new("Defina variáveis (ex.: espessura, kerf) e use nas cotas diretas da ferramenta D.")
                            .color(INK_SECONDARY)
                            .size(11.0),
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new("Variáveis Globais").color(GOLD_HOVER).strong().size(12.0));
                    ui.horizontal(|ui| {
                        let enter_var = ui.input(|i| i.key_pressed(Key::Enter));
                        let rn = ui.add(egui::TextEdit::singleline(&mut var_name).desired_width(110.0).hint_text("nome"));
                        let rv = ui.add(egui::TextEdit::singleline(&mut var_val).desired_width(70.0));
                        let rd = ui.add(egui::TextEdit::singleline(&mut var_desc).desired_width(160.0).hint_text("descrição opcional"));
                        let var_enter = enter_var
                            && [rn, rv, rd]
                                .iter()
                                .any(|r| r.has_focus() || r.lost_focus());
                        if var_enter
                            || ui
                                .add(
                                    egui::Button::new(RichText::new("+ Salvar").color(BG_OBSIDIAN).strong())
                                        .fill(GOLD_PRIMARY),
                                )
                                .clicked()
                        {
                            if let Ok(val) = var_val.replace(',', ".").parse::<f64>() {
                                if !var_name.trim().is_empty() && val.is_finite() {
                                    let _ = app.upsert_global_var(SketchVariableReq {
                                        name: var_name.trim().to_string(),
                                        value_mm: val,
                                        description: if var_desc.trim().is_empty() {
                                            None
                                        } else {
                                            Some(var_desc.trim().to_string())
                                        },
                                    });
                                    var_name.clear();
                                    var_desc.clear();
                                }
                            }
                        }
                    });
                    let vars = app.active_tab().global_vars.clone();
                    for v in &vars {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&v.name).monospace().color(GOLD_HOVER).size(11.0));
                            ui.label(RichText::new(format!("= {:.2} mm", v.value_mm)).monospace().size(11.0));
                            if let Some(d) = &v.description {
                                ui.label(RichText::new(d).color(INK_MUTED).size(10.5));
                            }
                            if ui.small_button("Remover").clicked() {
                                app.delete_global_var(&v.name);
                            }
                        });
                    }

                    ui.separator();
                    let dims = app.active_tab().dimensions.clone();
                    ui.label(
                        RichText::new(format!("Cotas Ativas no Desenho ({})", dims.len()))
                            .color(STATE_PREVIEW)
                            .strong()
                            .size(12.0),
                    );
                    if dims.is_empty() {
                        ui.label(
                            RichText::new("Selecione a ferramenta Cota Inteligente (D) para criar medidas.")
                                .color(INK_MUTED)
                                .size(11.0),
                        );
                    } else {
                        egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                            for d in &dims {
                                let expr_buf = dim_edits.entry(d.id).or_insert_with(|| d.target_expr.clone());
                                ui.horizontal(|ui| {
                                    let enter_dim = ui.input(|i| i.key_pressed(Key::Enter));
                                    ui.label(RichText::new(format!("#{}", d.id)).monospace().size(11.0));
                                    let r_expr = ui.add(egui::TextEdit::singleline(expr_buf).desired_width(140.0));
                                    ui.label(
                                        RichText::new(format!("= {:.2} mm", d.value_mm))
                                            .monospace()
                                            .color(if d.reference_only { INK_MUTED } else { STATE_READY })
                                            .size(11.0),
                                    );
                                    if (enter_dim && (r_expr.has_focus() || r_expr.lost_focus()))
                                        || ui.small_button("Aplicar").clicked()
                                    {
                                        let _ = app.upsert_canvas_dimension(UpsertCanvasDimReq {
                                            id: Some(d.id),
                                            kind: d.kind,
                                            a: d.a.clone(),
                                            b: d.b.clone(),
                                            target_expr: expr_buf.clone(),
                                            offset_pt: d.offset_pt,
                                            reference_only: Some(d.reference_only),
                                        });
                                    }
                                    if ui.small_button(if d.reference_only { "Ref" } else { "Dir" }).clicked() {
                                        let _ = app.upsert_canvas_dimension(UpsertCanvasDimReq {
                                            id: Some(d.id),
                                            kind: d.kind,
                                            a: d.a.clone(),
                                            b: d.b.clone(),
                                            target_expr: expr_buf.clone(),
                                            offset_pt: d.offset_pt,
                                            reference_only: Some(!d.reference_only),
                                        });
                                    }
                                    if ui.small_button("×").clicked() {
                                        app.delete_canvas_dimension(d.id);
                                    }
                                });
                            }
                        });
                    }

                    ui.separator();
                    if ui.button("Fechar").clicked() {
                        close_modal = true;
                    }
                    if !close_modal {
                        ui_state.modal = Some(ActiveModal::SketchVariables {
                            var_name,
                            var_val,
                            var_desc,
                            dim_edits,
                        });
                    }
                });
        }

        ActiveModal::ConfirmPhysical {
            title,
            detail,
            req,
            after_download_start,
        } => {
            egui::Window::new(format!("Confirmação de Segurança · {title}"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.label(RichText::new(&detail).color(INK_PRIMARY));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Ação física confirmada explicitamente pelo operador.")
                            .color(STATE_ALERT)
                            .size(10.5),
                    );
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Confirmar e Executar").color(BG_OBSIDIAN).strong(),
                                )
                                .fill(GOLD_PRIMARY),
                            )
                            .clicked()
                        {
                            let doc_snap = if matches!(
                                req.action.as_str(),
                                "download" | "run_box" | "start" | "clip_box"
                            ) {
                                Some(Box::new((
                                    app.active_tab().doc.clone(),
                                    app.active_tab().cam_plan.clone(),
                                )))
                            } else {
                                None
                            };
                            worker.send(
                                MachineTask::ExecuteGuarded {
                                    req: req.clone(),
                                    doc_snapshot: doc_snap,
                                },
                                Some(ctx.clone()),
                            );
                            if after_download_start {
                                worker.send(
                                    MachineTask::ExecuteGuarded {
                                        req: GuardedMachineActionReq {
                                            action: "start".to_string(),
                                            axis: None,
                                            delta_mm: None,
                                            doc_name: req.doc_name.clone(),
                                            confirmed_by_operator: true,
                                        },
                                        doc_snapshot: None,
                                    },
                                    Some(ctx.clone()),
                                );
                            }
                            close_modal = true;
                        }
                        if ui.button("Cancelar").clicked() {
                            close_modal = true;
                        }
                    });
                });
        }

        ActiveModal::Shortcuts => {
            egui::Window::new("Atalhos Estilo CorelDRAW + LaserSoft (F1)")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_width(480.0);
                    for (k, d) in [
                        ("V / F10 / Z / H / Space", "Seleção / Nós / Zoom / Pan / Alterna Pick↔Ferramenta"),
                        ("F2 / F3 / F4 / Shift+F4", "Zoom 1x / Zoom Out / Objetos / Mesa Completa"),
                        ("Shift+F2 / Ctrl+1", "Zoom na Seleção / 100% Real"),
                        ("B / F5 / L / F6 / F7", "Bézier / Mão Livre / Linha / Retângulo / Elipse"),
                        ("Y / A / G / F8 / D / M / S", "Polígono / Espiral / Grade / Texto / Cota / Medição / Simular"),
                        ("Tab / Alt+Clique / Ctrl+Clique", "Ciclar Objetos / Pegar Atrás / Filho do Grupo"),
                        ("RMB / Space / + (Arrasto)", "Mover Marquee (RMB) ou Duplicar em voo"),
                        ("Ctrl+Shift+0..9 / Alt+0..9", "Salvar / Recuperar Grupos de Seleção"),
                        ("U / F9 / X", "Menu Snap / Painel Dir. / Construção"),
                        ("P / L / R / T / B / C / E", "Centralizar Mesa / Alinhar Esq/Dir/Topo/Base/H/V"),
                        ("Ctrl+G / U / L / K / Q", "Agrupar / Desagrupar / Combinar / Separar / Curvas"),
                        ("Ctrl+N / O / S / I / E", "Novo / Abrir / Salvar / Importar / Exportar"),
                        ("Enter no canvas", "Abrir Deslocamento Rápido (Nudge)"),
                    ] {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [185.0, 18.0],
                                egui::Label::new(RichText::new(k).monospace().color(GOLD_HOVER).size(11.0)),
                            );
                            ui.label(RichText::new(d).color(INK_SECONDARY).size(11.0));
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

fn parse_distance_to_mm(raw: &str, default_unit: UnitMode) -> Option<f64> {
    let cleaned = raw.trim().to_lowercase().replace(',', ".");
    if cleaned.is_empty() {
        return None;
    }
    let (mult, num_str) = if let Some(s) = cleaned.strip_suffix("cm") {
        (10.0, s.trim())
    } else if let Some(s) = cleaned.strip_suffix("mm") {
        (1.0, s.trim())
    } else {
        let m = match default_unit {
            UnitMode::Cm => 10.0,
            UnitMode::Mm => 1.0,
        };
        (m, cleaned.as_str())
    };
    let val = num_str.parse::<f64>().ok()?;
    if val.is_finite() && val > 0.0 {
        Some(val * mult)
    } else {
        None
    }
}

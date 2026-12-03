use crate::theme::{
    BG_ELEVATED, BG_GRAPHITE, BG_OBSIDIAN, BORDER_HAIR, GOLD_HOVER, GOLD_PRIMARY, GOLD_TINT,
    INK_MUTED, INK_PRIMARY, INK_SECONDARY, STATE_ALERT, STATE_PREVIEW, STATE_READY,
};
use crate::ui::icons::{draw_bee_hex, draw_std_icon, StdIcon};
use crate::ui_state::{
    ActiveModal, ArrayTab, ExportTab, MachineTab, ToastLevel, ToolKind, UiState, UnitMode,
    ViewBookmark,
};
use bw_app::{
    AlignOpDto, AlignReq, Anchor9Dto, AppState, BooleanOpDto, BooleanReq, CommitNodeEditReq,
    CreateTabReq, FilletCornersReq, LoadProjectPathReq, NodeEditOp, NodeTopologyOp,
    NodeTopologyReq, OffsetReq, PasteReq, QuickConstraintOp, QuickConstraintReq,
    SaveProjectPathReq, SetBedSizeReq, SetBoundsReq,
};
use bw_cad::EllipseMode;
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use std::collections::HashMap;

pub fn open_bw_dialog(app: &mut AppState, ui_state: &mut UiState) {
    if let Some(path) = rfd::FileDialog::new()
        .add_filter("Projeto BeeWorks", &["bw"])
        .pick_file()
    {
        let p_str = path.to_string_lossy().to_string();
        match app.load_project_bw_from_path(LoadProjectPathReq { path: p_str }) {
            Ok(loaded) => {
                ui_state.camera.guides = loaded.guides;
                ui_state.camera.grid_step_mm = loaded.grid_step_mm;
                ui_state.tool_cfg.nudge_mm = loaded.nudge_mm;
                ui_state.unit_mode = if loaded.unit_mode == "cm" {
                    UnitMode::Cm
                } else {
                    UnitMode::Mm
                };
                let d = &app.active_tab().doc;
                ui_state.bed_w_buf = format!("{:.1}", d.bed_width_mm * ui_state.unit_mode.factor());
                ui_state.bed_h_buf = format!("{:.1}", d.bed_height_mm * ui_state.unit_mode.factor());
                ui_state.selected_ids.clear();
                ui_state.show_welcome = false;
                ui_state.camera.needs_initial_fit = true;
                ui_state.notify(ToastLevel::Success, "Projeto BeeWorks carregado.");
            }
            Err(e) => ui_state.notify(ToastLevel::Warn, format!("Erro ao abrir .bw: {e}")),
        }
    }
}

pub fn save_bw_dialog(app: &mut AppState, ui_state: &mut UiState, save_as: bool) {
    let existing = app.active_tab().file_path.clone();
    let target = if !save_as { existing } else { None }.or_else(|| {
        rfd::FileDialog::new()
            .set_file_name(format!("{}.bw", app.active_tab().doc.name))
            .add_filter("Projeto BeeWorks", &["bw"])
            .save_file()
            .map(|p| p.to_string_lossy().to_string())
    });

    if let Some(path) = target {
        let req = SaveProjectPathReq {
            path,
            guides: ui_state.camera.guides.clone(),
            unit_mode: ui_state.unit_mode.label().to_string(),
            grid_step_mm: ui_state.camera.grid_step_mm,
            nudge_mm: ui_state.tool_cfg.nudge_mm,
            cam_config: None,
        };
        match app.save_project_bw_to_path(req) {
            Ok(_) => ui_state.notify(ToastLevel::Success, "Projeto salvo com sucesso."),
            Err(e) => ui_state.notify(ToastLevel::Warn, format!("Falha ao salvar: {e}")),
        }
    }
}

pub fn import_file_dialog(app: &mut AppState, ui_state: &mut UiState) {
    if let Some(path) = rfd::FileDialog::new()
        .add_filter(
            "Vetores e Imagens",
            &["svg", "dxf", "plt", "pdf", "ai", "png", "jpg", "jpeg", "bmp", "webp"],
        )
        .pick_file()
    {
        let req = bw_app::ImportPathReq {
            path: path.to_string_lossy().to_string(),
            center_on_bed: true,
            merge_tol_mm: 0.05,
            dedup_tol_mm: 0.02,
        };
        match app.import_file_doc(req) {
            Ok(_) => {
                ui_state.show_welcome = false;
                ui_state.notify(ToastLevel::Success, "Arquivo importado e centralizado na mesa.");
            }
            Err(e) => ui_state.notify(ToastLevel::Warn, format!("Erro na importação: {e}")),
        }
    }
}

pub fn open_export_modal(ui_state: &mut UiState, initial_fmt: &str) {
    ui_state.modal = Some(ActiveModal::Export {
        tab: ExportTab::General,
        format: initial_fmt.to_string(),
        only_selected: false,
        only_output_layers: initial_fmt == "rd",
        bounds_mode: "objects".to_string(),
        ps_level: "level2".to_string(),
        color_space: "rgb".to_string(),
        text_as_curves: true,
        dpi: 300,
        transparent_bg: true,
    });
}

pub fn open_sketch_modal(ui_state: &mut UiState) {
    ui_state.modal = Some(ActiveModal::SketchVariables {
        var_name: String::new(),
        var_val: "3.0".to_string(),
        var_desc: String::new(),
        dim_edits: HashMap::new(),
    });
}

pub fn open_array_modal(ui_state: &mut UiState, tab: ArrayTab) {
    ui_state.modal = Some(ActiveModal::Array {
        tab,
        count_x: 3,
        count_y: 2,
        offset_x: 5.0,
        offset_y: 5.0,
        disloc_x: 0.0,
        disloc_y: 0.0,
        circ_count: 6,
        circ_radius: 50.0,
        circ_angle: 360.0,
        circ_rotate: true,
        off_out: true,
        off_step: 2.0,
        off_copies: 3,
        off_keep_orig: true,
    });
}

pub fn open_quick_nudge_modal(ui_state: &mut UiState) {
    let f = ui_state.unit_mode.factor();
    let step = ui_state.tool_cfg.nudge_mm * f;
    ui_state.modal = Some(ActiveModal::QuickNudge {
        step_buf: format!("{step:.2}"),
        dx_buf: format!("{step:.2}"),
        dy_buf: "0.00".to_string(),
        focused_once: false,
    });
}

fn parse_numeric_expr_mm(raw: &str, current_factor: f64) -> Option<f64> {
    let s = raw.trim().to_lowercase().replace(',', ".");
    if let Some(rest) = s.strip_suffix("cm") {
        rest.trim().parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v * 10.0)
    } else if let Some(rest) = s.strip_suffix("mm") {
        rest.trim().parse::<f64>().ok().filter(|v| v.is_finite())
    } else {
        s.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| v / current_factor)
    }
}

fn text_field_committed(
    enter_before: bool,
    resps: &[&egui::Response],
    dirty_flag: &mut bool,
) -> bool {
    if resps.iter().any(|r| r.changed()) {
        *dirty_flag = true;
    }
    let enter_hit = enter_before && resps.iter().any(|r| r.has_focus() || r.lost_focus());
    let blur_dirty = *dirty_flag && resps.iter().any(|r| r.lost_focus());
    if enter_hit {
        for r in resps {
            if r.has_focus() {
                r.surrender_focus();
            }
        }
    }
    if enter_hit || blur_dirty {
        *dirty_flag = false;
        true
    } else {
        false
    }
}

pub fn show_menu_bar(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    app: &mut AppState,
    ui_state: &mut UiState,
) {
    egui::MenuBar::new().ui(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (hex_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
        draw_bee_hex(ui.painter(), hex_r.center(), 6.0, GOLD_PRIMARY, 1.4);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(RichText::new("Bee").strong().color(GOLD_PRIMARY).size(12.5));
            ui.label(RichText::new("Works").strong().color(INK_PRIMARY).size(12.5));
        });
        ui.add_space(6.0);

        ui.menu_button("Arquivo", |ui| {
            if ui.button("Nova Aba / Documento  (Ctrl+N)").clicked() {
                ui_state.modal = Some(ActiveModal::NewDoc {
                    name: format!("Projeto {}", app.tabs.len() + 1),
                    bed_w: 1300.0,
                    bed_h: 900.0,
                });
                ui.close();
            }
            if ui.button("Tela Inicial (Recentes e Modelos)  (Início)").clicked() {
                ui_state.show_welcome = true;
                ui.close();
            }
            if ui.button("Abrir Projeto (.bw)...  (Ctrl+O)").clicked() {
                open_bw_dialog(app, ui_state);
                ui.close();
            }
            if ui.button("Salvar Projeto (.bw)  (Ctrl+S)").clicked() {
                save_bw_dialog(app, ui_state, false);
                ui.close();
            }
            if ui.button("Salvar Como (.bw)...  (Ctrl+Shift+S)").clicked() {
                save_bw_dialog(app, ui_state, true);
                ui.close();
            }
            ui.separator();
            if ui.button("Importar Vetor / Imagem...  (Ctrl+I)").clicked() {
                import_file_dialog(app, ui_state);
                ui.close();
            }
            if ui
                .button("Exportar Multi-Formato (SVG/DXF/PLT/PDF/RD)...  (Ctrl+E)")
                .clicked()
            {
                open_export_modal(ui_state, "dxf");
                ui.close();
            }
            ui.separator();
            if ui.button("Sair").clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });

        ui.menu_button("Editar", |ui| {
            let can_undo = app.active_tab().history.can_undo();
            let can_redo = app.active_tab().history.can_redo();
            if ui
                .add_enabled(can_undo, egui::Button::new("Desfazer  (Ctrl+Z)"))
                .clicked()
            {
                let _ = app.undo();
                ui.close();
            }
            if ui
                .add_enabled(can_redo, egui::Button::new("Refazer  (Ctrl+Y)"))
                .clicked()
            {
                let _ = app.redo();
                ui.close();
            }
            ui.separator();
            let has_sel = !ui_state.selected_ids.is_empty();
            if ui
                .add_enabled(has_sel, egui::Button::new("Copiar  (Ctrl+C)"))
                .clicked()
            {
                let _ = app.copy_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui
                .add_enabled(
                    !app.clipboard.is_empty(),
                    egui::Button::new("Colar  (Ctrl+V)"),
                )
                .clicked()
            {
                let _ = app.paste_clipboard(PasteReq {
                    dx: ui_state.tool_cfg.dup_dx_mm,
                    dy: ui_state.tool_cfg.dup_dy_mm,
                });
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Duplicar  (Ctrl+D)"))
                .clicked()
            {
                let _ = app.duplicate_selection(bw_app::DuplicateReq {
                    ids: ui_state.selected_ids.clone(),
                    dx: ui_state.tool_cfg.dup_dx_mm,
                    dy: ui_state.tool_cfg.dup_dy_mm,
                });
                ui.close();
            }
            ui.separator();
            if ui.button("Selecionar Tudo  (Ctrl+A)").clicked() {
                ui_state.selected_ids = app
                    .active_tab()
                    .doc
                    .entities
                    .iter()
                    .filter(|e| e.visible && !e.locked)
                    .map(|e| e.id)
                    .collect();
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Excluir  (Del)"))
                .clicked()
            {
                app.delete_entities(&ui_state.selected_ids);
                ui_state.selected_ids.clear();
                ui.close();
            }
        });

        ui.menu_button("Exibir", |ui| {
            if ui.button("Enquadrar Toda a Mesa  (F4)").clicked() {
                ui_state.camera.needs_initial_fit = true;
                ui.close();
            }
            if ui
                .add_enabled(
                    !ui_state.selected_ids.is_empty(),
                    egui::Button::new("Zoom na Seleção  (Shift+F2)"),
                )
                .clicked()
            {
                ui_state.zoom_selection_pending = true;
                ui.close();
            }
            ui.separator();
            ui.checkbox(&mut ui_state.camera.show_rulers, "Alternar Réguas");
            ui.checkbox(&mut ui_state.camera.show_grid, "Alternar Grade");
            ui.checkbox(&mut ui_state.camera.show_guides, "Alternar Linhas-Guia");
            ui.checkbox(
                &mut ui_state.camera.show_dimensions,
                "Mostrar Cotas Técnicas",
            );
            ui.checkbox(&mut ui_state.snap.enabled, "Snap Magnético  (U)");
            if ui
                .button(if ui_state.right_dock_collapsed {
                    "Expandir Painel Laser / Camadas  (F9)"
                } else {
                    "✓ Recolher Painel Laser / Camadas  (F9)"
                })
                .clicked()
            {
                ui_state.right_dock_collapsed = !ui_state.right_dock_collapsed;
                ui.close();
            }
            ui.separator();
            if ui.button("Adicionar Guia Horizontal (Centro)").clicked() {
                let y = app.active_tab().doc.bed_height_mm * 0.5;
                ui_state.camera.guides.push(bw_app::GuideLineDto {
                    id: format!("g_{}", ui_state.camera.guides.len() + 1),
                    axis: "h".to_string(),
                    position_mm: y,
                });
                ui_state.camera.show_guides = true;
                ui.close();
            }
            if ui.button("Adicionar Guia Vertical (Centro)").clicked() {
                let x = app.active_tab().doc.bed_width_mm * 0.5;
                ui_state.camera.guides.push(bw_app::GuideLineDto {
                    id: format!("g_{}", ui_state.camera.guides.len() + 1),
                    axis: "v".to_string(),
                    position_mm: x,
                });
                ui_state.camera.show_guides = true;
                ui.close();
            }
            if ui
                .add_enabled(
                    !ui_state.camera.guides.is_empty(),
                    egui::Button::new("Limpar Linhas-Guia"),
                )
                .clicked()
            {
                ui_state.camera.guides.clear();
                ui.close();
            }
        });

        ui.menu_button("Objeto", |ui| {
            let has_sel = !ui_state.selected_ids.is_empty();
            let has_two = ui_state.selected_ids.len() >= 2;
            let exact_two = ui_state.selected_ids.len() == 2;
            for (req_two, op, lbl) in [
                (false, AlignOpDto::CenterOnBed, "Centralizar na Página  (P)"),
                (true, AlignOpDto::Left, "Alinhar à Esquerda  (L)"),
                (true, AlignOpDto::Right, "Alinhar à Direita  (R)"),
                (true, AlignOpDto::Top, "Alinhar ao Topo  (T)"),
                (true, AlignOpDto::Bottom, "Alinhar à Base  (B)"),
            ] {
                let ok = if req_two { has_two } else { has_sel };
                if ui.add_enabled(ok, egui::Button::new(lbl)).clicked() {
                    let _ = app.align_selection(AlignReq {
                        ids: ui_state.selected_ids.clone(),
                        op,
                    });
                    ui.close();
                }
            }
            ui.separator();
            if ui
                .add_enabled(has_two, egui::Button::new("Agrupar  (Ctrl+G)"))
                .clicked()
            {
                let _ = app.group_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Desagrupar  (Ctrl+U)"))
                .clicked()
            {
                app.ungroup_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui
                .add_enabled(has_two, egui::Button::new("Combinar Curvas  (Ctrl+L)"))
                .clicked()
            {
                let _ = app.combine_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui
                .add_enabled(
                    ui_state.selected_ids.len() == 1,
                    egui::Button::new("Separar Curva  (Ctrl+K)"),
                )
                .clicked()
            {
                let _ = app.break_apart_selection(ui_state.selected_ids[0]);
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Converter em Curvas  (Ctrl+Q)"))
                .clicked()
            {
                app.convert_to_curves(&ui_state.selected_ids);
                ui.close();
            }
            if ui
                .add_enabled(
                    has_sel,
                    egui::Button::new("Alternar Geometria de Construção  (X)"),
                )
                .clicked()
            {
                app.toggle_construction(&ui_state.selected_ids);
                ui.close();
            }
            ui.separator();
            for (op, lbl) in [
                (BooleanOpDto::Weld, "Modelagem: Soldar"),
                (BooleanOpDto::Trim, "Modelagem: Aparar"),
                (
                    BooleanOpDto::FrontMinusBack,
                    "Modelagem: Frente menos Verso",
                ),
                (
                    BooleanOpDto::BackMinusFront,
                    "Modelagem: Verso menos Frente",
                ),
            ] {
                if ui.add_enabled(exact_two, egui::Button::new(lbl)).clicked() {
                    run_boolean_pair(app, ui_state, op);
                    ui.close();
                }
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Limite Automático (AutoBoundary)"))
                .clicked()
            {
                let _ = app.auto_boundary_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Matriz / Repetição / Contorno..."))
                .clicked()
            {
                open_array_modal(ui_state, ArrayTab::Rect);
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Espelhar Horizontal"))
                .clicked()
            {
                let _ = app.mirror_selection(bw_app::MirrorReq {
                    ids: ui_state.selected_ids.clone(),
                    horizontal: true,
                });
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Offset / Contorno +0.15 mm"))
                .clicked()
            {
                let _ = app.offset_selection(OffsetReq {
                    ids: ui_state.selected_ids.clone(),
                    delta_mm: 0.15,
                });
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Deslocamento Rápido (Nudge)...  (Enter)"))
                .clicked()
            {
                open_quick_nudge_modal(ui_state);
                ui.close();
            }
        });

        ui.menu_button("Processo/CAM", |ui| {
            if ui.button("Otimizar & Simular Trajetória  (S)").clicked() {
                run_cam_now(app, ui_state);
                ui_state.active_tool = ToolKind::Simulate;
                ui_state.camera.show_cam_overlay = true;
                ui_state.show_welcome = false;
                ui.close();
            }
            if ui
                .button("Parâmetros & Variáveis Globais (fx)...")
                .clicked()
            {
                open_sketch_modal(ui_state);
                ui.close();
            }
            if ui.button("Ferramenta Cota Inteligente  (D)").clicked() {
                ui_state.active_tool = ToolKind::SmartDim;
                ui_state.show_welcome = false;
                ui.close();
            }
            ui.separator();
            if ui.button("Verificar & Corrigir Defeitos").clicked() {
                let _ = app.auto_fix_geometry();
                run_cam_now(app, ui_state);
                ui.close();
            }
            if ui.button("Compilar Job PhSoft34").clicked() {
                match app.compile_current_job() {
                    Ok(sum) => {
                        ui_state.compiled_summary = Some(sum);
                        ui_state.notify(ToastLevel::Success, "PhSoft34 compilado.");
                    }
                    Err(e) => ui_state.notify(ToastLevel::Warn, e),
                }
                ui.close();
            }
        });

        ui.menu_button("Máquina", |ui| {
            if ui.button("Telemetria, Fábrica, Backup & Calibração...").clicked() {
                ui_state.modal = Some(ActiveModal::MachineSetup {
                    tab: MachineTab::Status,
                });
                ui.close();
            }
        });

        ui.menu_button("Ajuda", |ui| {
            if ui.button("Atalhos Estilo CorelDRAW  (F1)").clicked() {
                ui_state.modal = Some(ActiveModal::Shortcuts);
                ui.close();
            }
            if ui.button("Sobre o BeeWorks").clicked() {
                ui_state.modal = Some(ActiveModal::About);
                ui.close();
            }
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let doc_name = &app.active_tab().doc.name;
            ui.label(RichText::new("BeeWorks Native").color(GOLD_HOVER).size(11.0));
            ui.label(RichText::new("·").color(INK_MUTED).size(11.0));
            ui.label(RichText::new(doc_name).color(INK_SECONDARY).size(11.0));
        });
    });
}

pub fn show_standard_bar(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;

        capsule(ui, |ui| {
            if icon_btn(ui, StdIcon::NewDoc, true, "Novo Documento (Ctrl+N)") {
                ui_state.modal = Some(ActiveModal::NewDoc {
                    name: format!("Projeto {}", app.tabs.len() + 1),
                    bed_w: 1300.0,
                    bed_h: 900.0,
                });
            }
            if icon_btn(ui, StdIcon::OpenProject, true, "Abrir Projeto (.bw) (Ctrl+O)") {
                open_bw_dialog(app, ui_state);
            }
            if icon_btn(ui, StdIcon::SaveProject, true, "Salvar Projeto (.bw) (Ctrl+S)") {
                save_bw_dialog(app, ui_state, false);
            }
            if icon_btn(ui, StdIcon::Import, true, "Importar Vetor / Imagem (Ctrl+I)") {
                import_file_dialog(app, ui_state);
            }
            if icon_btn(
                ui,
                StdIcon::Export,
                true,
                "Exportar Multi-Formato SVG/DXF/PLT/PDF/RD (Ctrl+E)",
            ) {
                open_export_modal(ui_state, "dxf");
            }
        });

        capsule(ui, |ui| {
            if icon_btn(
                ui,
                StdIcon::Undo,
                app.active_tab().history.can_undo(),
                "Desfazer (Ctrl+Z)",
            ) {
                let _ = app.undo();
            }
            if icon_btn(
                ui,
                StdIcon::Redo,
                app.active_tab().history.can_redo(),
                "Refazer (Ctrl+Y)",
            ) {
                let _ = app.redo();
            }
        });

        let has_sel = !ui_state.selected_ids.is_empty();
        capsule(ui, |ui| {
            if icon_btn(ui, StdIcon::Copy, has_sel, "Copiar (Ctrl+C)") {
                let _ = app.copy_selection(&ui_state.selected_ids);
            }
            if icon_btn(
                ui,
                StdIcon::Paste,
                !app.clipboard.is_empty(),
                "Colar (Ctrl+V)",
            ) {
                let _ = app.paste_clipboard(PasteReq {
                    dx: ui_state.tool_cfg.dup_dx_mm,
                    dy: ui_state.tool_cfg.dup_dy_mm,
                });
            }
            if icon_btn(ui, StdIcon::Duplicate, has_sel, "Duplicar (Ctrl+D)") {
                let _ = app.duplicate_selection(bw_app::DuplicateReq {
                    ids: ui_state.selected_ids.clone(),
                    dx: ui_state.tool_cfg.dup_dx_mm,
                    dy: ui_state.tool_cfg.dup_dy_mm,
                });
            }
        });

        capsule(ui, |ui| {
            let zoom_pct = (ui_state.camera.px_per_mm * 100.0).round();
            egui::ComboBox::from_id_salt("std_zoom_combo")
                .selected_text(RichText::new(format!("{zoom_pct:.0}%")).monospace().size(11.0))
                .width(56.0)
                .show_ui(ui, |ui| {
                    for pct in [25.0_f32, 50.0, 100.0, 200.0, 400.0] {
                        if ui
                            .selectable_label((zoom_pct - pct).abs() < 2.0, format!("{pct:.0}%"))
                            .clicked()
                        {
                            ui_state.camera.px_per_mm = pct / 100.0;
                            ui_state.camera.needs_initial_fit = false;
                        }
                    }
                    ui.separator();
                    if ui.selectable_label(false, "Zoom Rápido 1×  (F2)").clicked() {
                        ui_state.push_tool_return(
                            crate::ui_state::ToolReturnTrigger::OneShotZoom,
                            ToolKind::Zoom,
                        );
                    }
                    if ui.selectable_label(false, "Zoom −  (F3)").clicked() {
                        ui_state.camera.px_per_mm = (ui_state.camera.px_per_mm / 1.5).max(0.05);
                        ui_state.camera.needs_initial_fit = false;
                    }
                    if ui.selectable_label(false, "Todos os Objetos  (F4)").clicked() {
                        ui_state.zoom_objects_pending = true;
                    }
                    if ui.selectable_label(false, "Mesa (Shift+F4 / Ctrl+0)").clicked() {
                        ui_state.camera.needs_initial_fit = true;
                    }
                    if ui
                        .add_enabled(
                            !ui_state.selected_ids.is_empty(),
                            egui::Button::new("Seleção (Shift+F2)"),
                        )
                        .clicked()
                    {
                        ui_state.zoom_selection_pending = true;
                    }
                    ui.separator();
                    ui.label(RichText::new("Vistas Salvas").color(INK_MUTED).size(10.0));
                    ui.horizontal(|ui| {
                        let enter_bm = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let r_bm = ui.add(
                            egui::TextEdit::singleline(&mut ui_state.new_bookmark_name)
                                .desired_width(92.0),
                        );
                        if ui.small_button("+ Salvar").clicked()
                            || (enter_bm && (r_bm.has_focus() || r_bm.lost_focus()))
                        {
                            let label = if ui_state.new_bookmark_name.trim().is_empty() {
                                format!("Vista {}", ui_state.view_bookmarks.len() + 1)
                            } else {
                                ui_state.new_bookmark_name.trim().to_string()
                            };
                            ui_state.view_bookmarks.push(ViewBookmark {
                                name: label,
                                center_mm: ui_state.camera.center_mm,
                                px_per_mm: ui_state.camera.px_per_mm,
                            });
                            ui_state.new_bookmark_name =
                                format!("Vista {}", ui_state.view_bookmarks.len() + 1);
                        }
                    });
                    let mut remove_bm: Option<usize> = None;
                    for (idx, bm) in ui_state.view_bookmarks.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(
                                    false,
                                    format!("{} ({:.0}%)", bm.name, bm.px_per_mm * 100.0),
                                )
                                .clicked()
                            {
                                ui_state.camera.center_mm = bm.center_mm;
                                ui_state.camera.px_per_mm = bm.px_per_mm;
                                ui_state.camera.needs_initial_fit = false;
                            }
                            if ui.small_button("×").clicked() {
                                remove_bm = Some(idx);
                            }
                        });
                    }
                    if let Some(idx) = remove_bm {
                        ui_state.view_bookmarks.remove(idx);
                    }
                });
            if icon_btn(ui, StdIcon::FitBed, true, "Enquadrar Mesa (F4)") {
                ui_state.camera.needs_initial_fit = true;
            }
        });

        capsule(ui, |ui| {
            dot_chip(ui, "Réguas", &mut ui_state.camera.show_rulers, STATE_READY);
            dot_chip(ui, "Grade", &mut ui_state.camera.show_grid, STATE_READY);
            dot_chip(ui, "Guias", &mut ui_state.camera.show_guides, STATE_PREVIEW);
            dot_chip(
                ui,
                "Cotas",
                &mut ui_state.camera.show_dimensions,
                STATE_PREVIEW,
            );

            // Snap dropdown button ("a janelinha do Snap")
            let active = ui_state.snap.enabled;
            let fill = if active || ui_state.snap.popup_open {
                BG_ELEVATED
            } else {
                BG_GRAPHITE
            };
            let stroke = if active || ui_state.snap.popup_open {
                Stroke::new(1.0, GOLD_PRIMARY)
            } else {
                Stroke::new(1.0, BORDER_HAIR)
            };
            let txt_col = if active { GOLD_PRIMARY } else { INK_MUTED };
            let resp = ui
                .add(
                    egui::Button::new(
                        RichText::new("● Snap ▾").color(txt_col).size(11.0),
                    )
                    .fill(fill)
                    .stroke(stroke)
                    .small(),
                )
                .on_hover_text("Alinhar a (Snap Magnético ponto-a-ponto e linha-a-linha · Tecla U)");
            ui_state.snap.btn_rect = Some(resp.rect);
            if resp.clicked() {
                ui_state.snap.popup_open = !ui_state.snap.popup_open;
            }
        });
    });
}

/// Renders the floating Snap Settings popover ("janelinha do Snap") anchored under `Snap ▾`.
pub fn show_snap_popover(ctx: &egui::Context, ui_state: &mut UiState) {
    if !ui_state.snap.popup_open {
        return;
    }
    let anchor = ui_state
        .snap
        .btn_rect
        .unwrap_or_else(|| egui::Rect::from_min_size(egui::Pos2::new(420.0, 68.0), Vec2::splat(60.0)));
    let pos = egui::Pos2::new(anchor.min.x.min(ctx.content_rect().max.x - 245.0), anchor.max.y + 4.0);

    let area_resp = egui::Area::new(egui::Id::unique("snap_popover_window"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(BG_GRAPHITE)
                .stroke(Stroke::new(1.0, GOLD_PRIMARY))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(232.0);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let s = &mut ui_state.snap;
                    for (flag, label) in [
                        (&mut s.enabled, "Snap Magnético Ativo"),
                        (&mut s.nodes, "Ponto ↔ Ponto (Nós)"),
                        (&mut s.edges, "Linha ↔ Linha (Bordas Alinhadas)"),
                        (&mut s.centers, "Centros de Objetos"),
                        (&mut s.midpoints, "Pontos Médios"),
                        (&mut s.guides, "Linhas-Guia"),
                        (&mut s.grid, "Grade da Mesa"),
                        (&mut s.origin, "Origem (0,0) e Centro Mesa"),
                    ] {
                        let on = *flag;
                        let row_resp = egui::Frame::new()
                            .fill(if on { BG_ELEVATED } else { BG_OBSIDIAN })
                            .stroke(Stroke::new(1.0, BORDER_HAIR))
                            .corner_radius(3.0)
                            .inner_margin(egui::Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(label).color(INK_PRIMARY).size(11.0));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(if on { "ON" } else { "OFF" })
                                                    .monospace()
                                                    .strong()
                                                    .color(if on { STATE_READY } else { INK_MUTED })
                                                    .size(10.5),
                                            );
                                        },
                                    );
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if row_resp.clicked() {
                            *flag = !*flag;
                        }
                    }

                    ui.separator();
                    let close_resp = egui::Frame::new()
                        .corner_radius(3.0)
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Fechar").color(INK_MUTED).size(10.5));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new("U / Esc")
                                                .monospace()
                                                .color(INK_MUTED)
                                                .size(10.0),
                                        );
                                    },
                                );
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if close_resp.clicked() {
                        ui_state.snap.popup_open = false;
                    }
                });
        });

    // Close when clicking outside the popover and outside the Snap button
    if ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(p) = ctx.input(|i| i.pointer.press_origin()) {
            let inside_pop = area_resp.response.rect.contains(p);
            let inside_btn = ui_state.snap.btn_rect.map(|r| r.contains(p)).unwrap_or(false);
            if !inside_pop && !inside_btn {
                ui_state.snap.popup_open = false;
            }
        }
    }
}

pub fn show_doc_tabs(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let home_active = ui_state.show_welcome;
        let home_btn = egui::Button::new(
            RichText::new("⌂ Início")
                .color(if home_active { GOLD_PRIMARY } else { INK_SECONDARY })
                .size(11.0),
        )
        .fill(if home_active { GOLD_TINT } else { BG_ELEVATED })
        .stroke(Stroke::new(
            1.0,
            if home_active { GOLD_PRIMARY } else { BORDER_HAIR },
        ))
        .small();
        if ui
            .add(home_btn)
            .on_hover_text("Tela Inicial BeeWorks (Arquivos Recentes e Modelos)")
            .clicked()
        {
            ui_state.show_welcome = true;
        }

        let tabs_snapshot: Vec<(u64, String, bool)> = app
            .tabs
            .iter()
            .map(|t| (t.id, t.doc.name.clone(), t.dirty))
            .collect();
        let active_id = app.active_tab_id;
        let can_close = tabs_snapshot.len() > 1;

        for (id, name, dirty) in tabs_snapshot {
            let is_active = id == active_id && !ui_state.show_welcome;
            let title = if dirty { format!("• {name}") } else { name };
            let fill = if is_active { BG_GRAPHITE } else { BG_OBSIDIAN };
            let stroke = if is_active {
                Stroke::new(1.0, GOLD_PRIMARY)
            } else {
                Stroke::new(1.0, BORDER_HAIR)
            };
            egui::Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(3.0)
                .inner_margin(egui::Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let txt_col = if is_active { INK_PRIMARY } else { INK_MUTED };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(title).color(txt_col).size(11.0))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            let _ = app.switch_tab(id);
                            let d = &app.active_tab().doc;
                            let f = ui_state.unit_mode.factor();
                            ui_state.bed_w_buf = format!("{:.1}", d.bed_width_mm * f);
                            ui_state.bed_h_buf = format!("{:.1}", d.bed_height_mm * f);
                            ui_state.selected_ids.clear();
                            ui_state.show_welcome = false;
                            ui_state.camera.needs_initial_fit = true;
                        }
                        if can_close
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×").color(INK_MUTED).size(11.0),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                        {
                            let _ = app.close_tab(id);
                            ui_state.selected_ids.clear();
                        }
                    });
                });
        }

        if ui.small_button("+").on_hover_text("Nova Aba (Ctrl+N)").clicked() {
            app.create_tab(CreateTabReq {
                name: None,
                bed_width_mm: Some(1300.0),
                bed_height_mm: Some(900.0),
            });
            ui_state.bed_w_buf = format!("{:.1}", 1300.0 * ui_state.unit_mode.factor());
            ui_state.bed_h_buf = format!("{:.1}", 900.0 * ui_state.unit_mode.factor());
            ui_state.selected_ids.clear();
            ui_state.show_welcome = false;
            ui_state.camera.needs_initial_fit = true;
        }
    });
}

pub fn show_property_bar(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    ui_state.sync_prop_buffers(&app.active_tab().doc);
    let factor = ui_state.unit_mode.factor();
    let unit_lbl = ui_state.unit_mode.label();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;

        // 1. NodeEdit tool mode
        if ui_state.active_tool == ToolKind::NodeEdit {
            show_node_edit_props(ui, app, ui_state);
            return;
        }

        // 2. Specific tool creation modes (matching PropertyBar.tsx)
        match ui_state.active_tool {
            ToolKind::Polygon | ToolKind::Star => {
                let is_star = ui_state.active_tool == ToolKind::Star || ui_state.tool_cfg.poly_is_star;
                ui.label(
                    RichText::new(if ui_state.active_tool == ToolKind::Star {
                        "Estrela:"
                    } else {
                        "Polígono / Estrela (Y):"
                    })
                    .color(GOLD_HOVER)
                    .strong()
                    .size(11.0),
                );
                if ui.selectable_label(!is_star, "Polígono").clicked() {
                    ui_state.tool_cfg.poly_is_star = false;
                    ui_state.active_tool = ToolKind::Polygon;
                }
                if ui.selectable_label(is_star, "Estrela").clicked() {
                    ui_state.tool_cfg.poly_is_star = true;
                    ui_state.active_tool = ToolKind::Star;
                }
                ui.separator();
                ui.label(RichText::new("Pontas/Lados:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.polygon_sides).range(3..=24));
                if is_star {
                    ui.label(RichText::new("Nitidez:").color(INK_MUTED).size(11.0));
                    let mut pct = (ui_state.tool_cfg.star_inner_ratio * 100.0).round() as u32;
                    if ui.add(egui::DragValue::new(&mut pct).range(15..=90).suffix("%")).changed() {
                        ui_state.tool_cfg.star_inner_ratio = (pct as f64) / 100.0;
                    }
                }
                ui.label(RichText::new("Arraste na mesa para criar").color(INK_MUTED).size(10.5));
                return;
            }
            ToolKind::Spiral => {
                ui.label(RichText::new("Espiral (A):").color(GOLD_HOVER).strong().size(11.0));
                ui.label(RichText::new("Voltas:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.spiral_turns).range(1..=30));
                if ui.selectable_label(!ui_state.tool_cfg.spiral_log, "Simétrica").clicked() {
                    ui_state.tool_cfg.spiral_log = false;
                }
                if ui.selectable_label(ui_state.tool_cfg.spiral_log, "Logarítmica").clicked() {
                    ui_state.tool_cfg.spiral_log = true;
                }
                return;
            }
            ToolKind::CommonShape => {
                ui.label(RichText::new("Formas Comuns:").color(GOLD_HOVER).strong().size(11.0));
                egui::ComboBox::from_id_salt("common_shape_sel")
                    .selected_text(common_shape_label(ui_state.tool_cfg.common_shape))
                    .show_ui(ui, |ui| {
                        for k in [
                            bw_cad::CommonShapeKind::Arrow,
                            bw_cad::CommonShapeKind::Heart,
                            bw_cad::CommonShapeKind::Badge,
                            bw_cad::CommonShapeKind::Cross,
                            bw_cad::CommonShapeKind::HexBolt,
                            bw_cad::CommonShapeKind::Banner,
                        ] {
                            ui.selectable_value(&mut ui_state.tool_cfg.common_shape, k, common_shape_label(k));
                        }
                    });
                return;
            }
            ToolKind::GraphPaper | ToolKind::TableGrid => {
                let lbl = if ui_state.active_tool == ToolKind::TableGrid {
                    "Tabela:"
                } else {
                    "Papel Gráfico (G):"
                };
                ui.label(RichText::new(lbl).color(GOLD_HOVER).strong().size(11.0));
                ui.label(RichText::new("Colunas:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.grid_cols).range(1..=40));
                ui.label(RichText::new("Linhas:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.grid_rows).range(1..=40));
                ui.label(RichText::new("Sem linhas sobrepostas (ideal para laser)").color(STATE_READY).size(10.5));
                return;
            }
            ToolKind::Impact => {
                ui.label(RichText::new("Ferramenta de Impacto:").color(GOLD_HOVER).strong().size(11.0));
                ui.label(RichText::new("Raios:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.impact_rays).range(4..=120));
                ui.label(RichText::new("Miolo:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.impact_inner_pct).range(10.0..=80.0).suffix("%"));
                return;
            }
            ToolKind::Rect3Pt | ToolKind::Ellipse3Pt => {
                ui.label(
                    RichText::new(if ui_state.active_tool == ToolKind::Rect3Pt {
                        "Retângulo de 3 Pontos:"
                    } else {
                        "Elipse de 3 Pontos:"
                    })
                    .color(GOLD_HOVER)
                    .strong()
                    .size(11.0),
                );
                ui.label(
                    RichText::new("1º Clique/Arraste a linha base inclinada · 2º Clique define altura perpendicular")
                        .color(STATE_PREVIEW)
                        .size(11.0),
                );
                return;
            }
            ToolKind::Ellipse => {
                ui.label(RichText::new("Elipse / Arco (F7):").color(GOLD_HOVER).strong().size(11.0));
                for (m, lbl) in [
                    (EllipseMode::Full, "Elipse"),
                    (EllipseMode::Pie, "Setor"),
                    (EllipseMode::Arc, "Arco"),
                ] {
                    if ui.selectable_label(ui_state.tool_cfg.ellipse_mode == m, lbl).clicked() {
                        ui_state.tool_cfg.ellipse_mode = m;
                    }
                }
                if ui_state.tool_cfg.ellipse_mode != EllipseMode::Full {
                    ui.separator();
                    ui.label(RichText::new("De:").color(INK_MUTED).size(11.0));
                    ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.ellipse_start_deg).suffix("°"));
                    ui.label(RichText::new("Até:").color(INK_MUTED).size(11.0));
                    ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.ellipse_end_deg).suffix("°"));
                }
                return;
            }
            ToolKind::Text => {
                ui.label(RichText::new("Texto Vetorial (F8):").color(GOLD_HOVER).strong().size(11.0));
                ui.add(egui::TextEdit::singleline(&mut ui_state.tool_cfg.text_value).desired_width(120.0));
                egui::ComboBox::from_id_salt("sys_font_sel")
                    .selected_text(&ui_state.tool_cfg.text_font)
                    .width(135.0)
                    .show_ui(ui, |ui| {
                        for font in ui_state.system_fonts.iter().take(40) {
                            ui.selectable_value(&mut ui_state.tool_cfg.text_font, font.clone(), font);
                        }
                    });
                ui.add(
                    egui::DragValue::new(&mut ui_state.tool_cfg.text_height_mm)
                        .range(2.0..=300.0)
                        .speed(0.5)
                        .suffix(" mm"),
                );
                if ui
                    .add(
                        egui::Button::new(RichText::new("Inserir Texto").color(BG_OBSIDIAN).strong())
                            .fill(GOLD_PRIMARY),
                    )
                    .clicked()
                {
                    let (cx, cy) = {
                        let d = &app.active_tab().doc;
                        (d.bed_width_mm * 0.5, d.bed_height_mm * 0.5)
                    };
                    if let Err(e) = app.add_vector_text(bw_app::AddVectorTextReq {
                        text: ui_state.tool_cfg.text_value.clone(),
                        font_family: ui_state.tool_cfg.text_font.clone(),
                        height_mm: ui_state.tool_cfg.text_height_mm,
                        tracking_pct: ui_state.tool_cfg.text_tracking_pct,
                        x: cx,
                        y: cy,
                        pen_index: ui_state.active_pen_index,
                    }) {
                        ui_state.notify(ToastLevel::Warn, e);
                    } else {
                        ui_state.active_tool = ToolKind::Select;
                    }
                }
                ui.label(RichText::new("ou clique no canvas").color(INK_MUTED).size(10.5));
                return;
            }
            ToolKind::SmartDim => {
                let (hr, _) = ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
                draw_bee_hex(ui.painter(), hr.center(), 4.5, STATE_PREVIEW, 1.3);
                ui.label(RichText::new("Cota Inteligente (D)").color(STATE_PREVIEW).strong().size(11.0));
                ui.label(RichText::new("Arraste dois pontos p/ criar cota · Duplo clique edita").color(INK_SECONDARY).size(10.5));
                ui.separator();
                if ui.small_button("Variáveis (fx)").clicked() {
                    open_sketch_modal(ui_state);
                }
                return;
            }
            ToolKind::Measure => {
                ui.label(RichText::new("Medição / Trena (M):").color(STATE_READY).strong().size(11.0));
                if let (Some(p1), Some(p2)) = (ui_state.measure.p1, ui_state.measure.p2) {
                    let dx = (p2.x - p1.x).abs() * factor;
                    let dy = (p2.y - p1.y).abs() * factor;
                    let dist = p1.distance_to(p2) * factor;
                    let ang = (p2.y - p1.y).atan2(p2.x - p1.x).to_degrees();
                    ui.label(
                        RichText::new(format!("Dist: {dist:.2} {unit_lbl} · ΔX: {dx:.2} · ΔY: {dy:.2} · {ang:.1}°"))
                            .monospace()
                            .color(GOLD_HOVER)
                            .size(11.0),
                    );
                    if ui.small_button("Limpar").clicked() {
                        ui_state.measure = Default::default();
                    }
                } else {
                    ui.label(RichText::new("Clique em 2 pontos na mesa para medir").color(INK_MUTED).size(10.5));
                }
                return;
            }
            ToolKind::Simulate => {
                ui.label(RichText::new("Simulador CAM (S):").color(GOLD_HOVER).strong().size(11.0));
                if ui.small_button(if ui_state.sim_playing { "⏸ Pausar" } else { "▶ Reproduzir" }).clicked() {
                    if app.active_tab().cam_plan.is_none() {
                        run_cam_now(app, ui_state);
                    }
                    ui_state.sim_playing = !ui_state.sim_playing;
                    ui_state.camera.show_cam_overlay = true;
                }
                ui.add(egui::Slider::new(&mut ui_state.sim_progress, 0.0..=1.0).text("Progresso"));
                ui.checkbox(&mut ui_state.camera.show_cam_overlay, "Mostrar Trajetória");
                return;
            }
            _ => {}
        }

        // 3. No selection: Mesa & Precisão (matching Screenshot 2 & PropertyBar.tsx)
        if ui_state.selected_ids.is_empty() {
            let (hr, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
            draw_bee_hex(ui.painter(), hr.center(), 5.0, GOLD_PRIMARY, 1.3);
            ui.label(RichText::new("Mesa & Precisão").color(GOLD_PRIMARY).strong().size(11.5));
            ui.separator();

            ui.label(RichText::new("Área:").color(INK_MUTED).size(11.0));
            let enter_bed = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let rw = ui.add(
                egui::TextEdit::singleline(&mut ui_state.bed_w_buf)
                    .desired_width(52.0)
                    .font(egui::FontId::monospace(11.0)),
            );
            ui.label(RichText::new(format!("{unit_lbl}  ×")).color(INK_MUTED).size(11.0));
            let rh = ui.add(
                egui::TextEdit::singleline(&mut ui_state.bed_h_buf)
                    .desired_width(52.0)
                    .font(egui::FontId::monospace(11.0)),
            );
            ui.label(RichText::new(unit_lbl).color(INK_MUTED).size(11.0));
            if text_field_committed(enter_bed, &[&rw, &rh], &mut ui_state.prop_buf.dirty_bed) {
                if let (Some(bw), Some(bh)) = (
                    parse_numeric_expr_mm(&ui_state.bed_w_buf, factor),
                    parse_numeric_expr_mm(&ui_state.bed_h_buf, factor),
                ) {
                    let _ = app.set_bed_size(SetBedSizeReq {
                        width_mm: bw,
                        height_mm: bh,
                        name: None,
                    });
                    ui_state.camera.needs_initial_fit = true;
                }
            }

            ui.separator();
            ui.label(RichText::new("Unidade:").color(INK_MUTED).size(11.0));
            egui::ComboBox::from_id_salt("prop_unit_cb")
                .selected_text(unit_lbl)
                .width(42.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_value(&mut ui_state.unit_mode, UnitMode::Mm, "mm").clicked()
                        || ui.selectable_value(&mut ui_state.unit_mode, UnitMode::Cm, "cm").clicked()
                    {
                        let d = &app.active_tab().doc;
                        let nf = ui_state.unit_mode.factor();
                        ui_state.bed_w_buf = format!("{:.1}", d.bed_width_mm * nf);
                        ui_state.bed_h_buf = format!("{:.1}", d.bed_height_mm * nf);
                    }
                });

            ui.separator();
            ui.label(RichText::new("Desloc. (Enter):").color(INK_MUTED).size(11.0));
            let mut disp_nudge = ui_state.tool_cfg.nudge_mm * factor;
            if ui
                .add(
                    egui::DragValue::new(&mut disp_nudge)
                        .range(0.05..=200.0)
                        .speed(0.1)
                        .suffix(format!(" {unit_lbl}")),
                )
                .changed()
            {
                ui_state.tool_cfg.nudge_mm = (disp_nudge / factor).max(0.05);
            }

            ui.separator();
            ui.label(RichText::new("Duplicar:").color(INK_MUTED).size(11.0));
            let mut dx = ui_state.tool_cfg.dup_dx_mm * factor;
            let mut dy = ui_state.tool_cfg.dup_dy_mm * factor;
            if ui.add(egui::DragValue::new(&mut dx).speed(0.5).suffix(" X")).changed() {
                ui_state.tool_cfg.dup_dx_mm = dx / factor;
            }
            if ui.add(egui::DragValue::new(&mut dy).speed(0.5).suffix(" Y")).changed() {
                ui_state.tool_cfg.dup_dy_mm = dy / factor;
            }

            ui.separator();
            ui.label(RichText::new("Grade:").color(INK_MUTED).size(11.0));
            ui.add(
                egui::DragValue::new(&mut ui_state.camera.grid_step_mm)
                    .range(5.0..=500.0)
                    .speed(5.0)
                    .suffix(" mm"),
            );

            ui.separator();
            if ui.small_button("Variáveis (fx)").clicked() {
                open_sketch_modal(ui_state);
            }
            return;
        }

        // 4. Active selection properties (Anchor9 + Bounds + Aspect + Rot/Mirror + Corners + Group/Boolean/Align/Constraints/Kerf/Construction/fx)
        show_anchor9_widget(ui, &mut ui_state.anchor9);

        let enter_prop = ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.label(RichText::new("X").color(INK_MUTED).size(11.0));
        let rx = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.x_str).desired_width(48.0).font(egui::FontId::monospace(11.0)));
        ui.label(RichText::new("Y").color(INK_MUTED).size(11.0));
        let ry = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.y_str).desired_width(48.0).font(egui::FontId::monospace(11.0)));
        ui.label(RichText::new("L").color(INK_MUTED).size(11.0));
        let rw = ui.add(
            egui::TextEdit::singleline(&mut ui_state.prop_buf.w_str)
                .id(egui::Id::unique("prop_bar_w"))
                .desired_width(48.0)
                .font(egui::FontId::monospace(11.0)),
        );
        ui.label(RichText::new("A").color(INK_MUTED).size(11.0));
        let rh = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.h_str).desired_width(48.0).font(egui::FontId::monospace(11.0)));

        if rx.changed() {
            ui_state.prop_buf.dirty_bounds_mask |= 1;
        }
        if ry.changed() {
            ui_state.prop_buf.dirty_bounds_mask |= 2;
        }
        if rw.changed() {
            ui_state.prop_buf.dirty_bounds_mask |= 4;
        }
        if rh.changed() {
            ui_state.prop_buf.dirty_bounds_mask |= 8;
        }

        let committed = text_field_committed(
            enter_prop,
            &[&rx, &ry, &rw, &rh],
            &mut ui_state.prop_buf.dirty_bounds,
        );
        if committed {
            let mask = ui_state.prop_buf.dirty_bounds_mask;
            ui_state.prop_buf.dirty_bounds_mask = 0;
            let x = parse_numeric_expr_mm(&ui_state.prop_buf.x_str, factor);
            let y = parse_numeric_expr_mm(&ui_state.prop_buf.y_str, factor);
            let mut w = parse_numeric_expr_mm(&ui_state.prop_buf.w_str, factor);
            let mut h = parse_numeric_expr_mm(&ui_state.prop_buf.h_str, factor);
            if ui_state.prop_buf.lock_aspect {
                if (mask & 4) != 0 && (mask & 8) == 0 {
                    h = None;
                } else if (mask & 8) != 0 && (mask & 4) == 0 {
                    w = None;
                }
            }
            let _ = app.set_selection_bounds(SetBoundsReq {
                ids: ui_state.selected_ids.clone(),
                anchor: ui_state.anchor9,
                x_mm: x,
                y_mm: y,
                width_mm: w,
                height_mm: h,
                keep_aspect: ui_state.prop_buf.lock_aspect,
            });
            ui_state.prop_buf.synced_hash = u64::MAX;
        }
        if ui.selectable_label(ui_state.prop_buf.lock_aspect, "🔒").on_hover_text("Travar Proporção L×A").clicked() {
            ui_state.prop_buf.lock_aspect = !ui_state.prop_buf.lock_aspect;
        }

        ui.separator();
        ui.label(RichText::new("Âng").color(INK_MUTED).size(11.0));
        let ra = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.angle_str).desired_width(36.0).font(egui::FontId::monospace(11.0)));
        if text_field_committed(enter_prop, &[&ra], &mut ui_state.prop_buf.dirty_angle) || ui.small_button("°").on_hover_text("Girar").clicked() {
            if let Ok(deg) = ui_state.prop_buf.angle_str.replace(',', ".").parse::<f64>() {
                if deg.abs() > 1e-4 {
                    let _ = app.transform_selection(bw_app::TransformReq {
                        ids: ui_state.selected_ids.clone(),
                        dx: 0.0,
                        dy: 0.0,
                        scale_x: None,
                        scale_y: None,
                        rotate_deg: Some(deg),
                        pivot_x: None,
                        pivot_y: None,
                        skew_x_deg: None,
                        skew_y_deg: None,
                    });
                    ui_state.prop_buf.angle_str = "0.0".to_string();
                    ui_state.prop_buf.synced_hash = u64::MAX;
                }
            }
        }
        if ui.small_button("↔").on_hover_text("Espelhar Horizontal").clicked() {
            let _ = app.mirror_selection(bw_app::MirrorReq { ids: ui_state.selected_ids.clone(), horizontal: true });
        }
        if ui.small_button("↕").on_hover_text("Espelhar Vertical").clicked() {
            let _ = app.mirror_selection(bw_app::MirrorReq { ids: ui_state.selected_ids.clone(), horizontal: false });
        }

        // Corners (synchronized or 4 independent; displays "—" for mixed multi-selection)
        ui.separator();
        ui.label(RichText::new("Cantos").color(INK_MUTED).size(11.0));
        if ui_state.prop_buf.corners_ambiguous {
            ui.label(
                RichText::new("—")
                    .monospace()
                    .strong()
                    .color(GOLD_HOVER)
                    .size(11.5),
            )
            .on_hover_text("Valores de canto divergentes na seleção");
        }
        let single_has_cr = ui_state.selected_ids.len() == 1
            && app.active_tab().doc.entities.iter().any(|e| e.id == ui_state.selected_ids[0] && e.corner_radii.is_some());
        if single_has_cr && ui.small_button(if ui_state.prop_buf.lock_corners { "≡" } else { "4" }).clicked() {
            ui_state.prop_buf.lock_corners = !ui_state.prop_buf.lock_corners;
        }
        if ui_state.prop_buf.lock_corners || !single_has_cr {
            let mut r0 = ui_state.prop_buf.radii4[0];
            if ui.add(egui::DragValue::new(&mut r0).range(0.0..=500.0).speed(0.5).suffix(" mm")).changed() {
                ui_state.prop_buf.radii4 = [r0; 4];
                if single_has_cr {
                    let _ = app.apply_corner_radii_4(bw_app::CornerRadii4Req {
                        ids: ui_state.selected_ids.clone(),
                        radii: [r0; 4],
                    });
                } else {
                    for &ent_id in &ui_state.selected_ids {
                        let _ = app.fillet_entity_corners(FilletCornersReq {
                            entity_id: ent_id,
                            radius_mm: r0,
                            nodes: None,
                        });
                    }
                }
            }
        } else {
            for idx in 0..4 {
                if ui.add(egui::DragValue::new(&mut ui_state.prop_buf.radii4[idx]).range(0.0..=500.0).speed(0.5)).changed() {
                    let _ = app.apply_corner_radii_4(bw_app::CornerRadii4Req {
                        ids: ui_state.selected_ids.clone(),
                        radii: ui_state.prop_buf.radii4,
                    });
                }
            }
        }

        // Group / Ungroup / Combine / Break / ToCurves
        ui.separator();
        let n_sel = ui_state.selected_ids.len();
        if ui.add_enabled(n_sel >= 2, egui::Button::new("Grp").small()).on_hover_text("Agrupar (Ctrl+G)").clicked() {
            let _ = app.group_selection(&ui_state.selected_ids);
        }
        if ui.small_button("Desg").on_hover_text("Desagrupar (Ctrl+U)").clicked() {
            app.ungroup_selection(&ui_state.selected_ids);
        }
        if ui.add_enabled(n_sel >= 2, egui::Button::new("Comb").small()).on_hover_text("Combinar Curvas (Ctrl+L)").clicked() {
            let _ = app.combine_selection(&ui_state.selected_ids);
        }
        if ui.add_enabled(n_sel == 1, egui::Button::new("Sep").small()).on_hover_text("Separar Curva (Ctrl+K)").clicked() {
            let _ = app.break_apart_selection(ui_state.selected_ids[0]);
        }
        if ui.small_button("Curv").on_hover_text("Converter em Curvas (Ctrl+Q)").clicked() {
            app.convert_to_curves(&ui_state.selected_ids);
        }

        // Quick align + Constraints + Construction + fx
        ui.separator();
        if ui.small_button("P").on_hover_text("Centralizar na Mesa (P)").clicked() {
            let _ = app.align_selection(AlignReq { ids: ui_state.selected_ids.clone(), op: AlignOpDto::CenterOnBed });
        }
        if n_sel >= 2 {
            ui.menu_button("◎ Restrições", |ui| {
                for (op, lbl) in [
                    (QuickConstraintOp::Concentric, "◎ Concêntrico"),
                    (QuickConstraintOp::EqualSize, "= Igualar"),
                    (QuickConstraintOp::Horizontal, "H · Alinhar H"),
                    (QuickConstraintOp::Vertical, "V · Alinhar V"),
                ] {
                    if ui.button(lbl).clicked() {
                        let _ = app.apply_quick_constraint(QuickConstraintReq {
                            op,
                            entity_ids: ui_state.selected_ids.clone(),
                        });
                        ui.close();
                    }
                }
            });
        }
        if n_sel == 2 {
            if ui.small_button("Sold").on_hover_text("Soldar").clicked() {
                run_boolean_pair(app, ui_state, BooleanOpDto::Weld);
            }
            if ui.small_button("Apar").on_hover_text("Aparar").clicked() {
                run_boolean_pair(app, ui_state, BooleanOpDto::Trim);
            }
        }
        if ui.small_button("+K").on_hover_text("Expandir Kerf").clicked() {
            let _ = app.offset_selection(OffsetReq { ids: ui_state.selected_ids.clone(), delta_mm: ui_state.tool_cfg.kerf_offset_mm });
        }
        if ui.small_button("-K").on_hover_text("Contrair Kerf").clicked() {
            let _ = app.offset_selection(OffsetReq { ids: ui_state.selected_ids.clone(), delta_mm: -ui_state.tool_cfg.kerf_offset_mm });
        }
        let (constr_active, constr_lbl) = match ui_state.prop_buf.construction_state {
            crate::ui_state::PropValue::Uniform(true) => (true, "Constr (X)"),
            crate::ui_state::PropValue::Uniform(false) => (false, "Constr (X)"),
            crate::ui_state::PropValue::Ambiguous => (false, "Constr — (X)"),
        };
        if ui.selectable_label(constr_active, constr_lbl).clicked() {
            app.toggle_construction(&ui_state.selected_ids);
        }
        let layer_badge = match ui_state.prop_buf.layer_state {
            crate::ui_state::PropValue::Uniform(lid) => app
                .active_tab()
                .doc
                .layers
                .iter()
                .find(|l| l.id == lid)
                .map(|l| format!("C{:02}", l.params.pen_index))
                .unwrap_or_else(|| format!("L{lid}")),
            crate::ui_state::PropValue::Ambiguous => "—".to_string(),
        };
        ui.label(
            RichText::new(format!("Cam: {layer_badge}"))
                .monospace()
                .color(INK_MUTED)
                .size(10.5),
        )
        .on_hover_text("Camada da seleção atual ('—' indica seleção mista)");
        if ui.small_button("fx").on_hover_text("Variáveis Globais (fx)").clicked() {
            open_sketch_modal(ui_state);
        }
    });
}

fn show_node_edit_props(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    let (hr, _) = ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
    draw_bee_hex(ui.painter(), hr.center(), 4.5, GOLD_PRIMARY, 1.3);
    ui.label(RichText::new("Nós (F10)").color(GOLD_PRIMARY).strong().size(11.0));
    ui.separator();

    let node_sel = ui_state.selected_node;
    let seg_sel = ui_state.selected_seg.or(node_sel);
    let has_ent = !ui_state.selected_ids.is_empty();

    ui.label(RichText::new("Tipo:").color(INK_MUTED).size(10.5));
    for (nt, lbl) in [
        (bw_cad::NodeType::Cusp, "Cúspide"),
        (bw_cad::NodeType::Smooth, "Suave"),
        (bw_cad::NodeType::Symmetrical, "Simétrico"),
    ] {
        if ui.add_enabled(node_sel.is_some(), egui::Button::new(lbl).small()).clicked() {
            if let Some((ent_id, sp_idx, n_idx)) = node_sel {
                let _ = app.commit_node_edit(CommitNodeEditReq {
                    entity_id: ent_id,
                    edit: NodeEditOp::SetNodeType {
                        subpath_idx: sp_idx,
                        node_idx: n_idx,
                        node_type: nt,
                    },
                });
            }
        }
    }

    ui.separator();
    ui.label(RichText::new("Segmento:").color(INK_MUTED).size(10.5));
    if ui.add_enabled(seg_sel.is_some(), egui::Button::new("Linha").small()).clicked() {
        if let Some((entity_id, subpath_idx, seg_idx)) = seg_sel {
            let _ = app.commit_node_edit(CommitNodeEditReq {
                entity_id,
                edit: NodeEditOp::SegmentToLine { subpath_idx, seg_idx },
            });
        }
    }
    if ui.add_enabled(seg_sel.is_some(), egui::Button::new("Curva").small()).clicked() {
        if let Some((entity_id, subpath_idx, seg_idx)) = seg_sel {
            let _ = app.commit_node_edit(CommitNodeEditReq {
                entity_id,
                edit: NodeEditOp::SegmentToCurve { subpath_idx, seg_idx },
            });
        }
    }
    if ui.add_enabled(seg_sel.is_some(), egui::Button::new("+ Nó").small()).clicked() {
        if let Some((entity_id, subpath_idx, seg_idx)) = seg_sel {
            let _ = app.commit_node_edit(CommitNodeEditReq {
                entity_id,
                edit: NodeEditOp::InsertNode {
                    subpath_idx,
                    seg_idx,
                    t: 0.5,
                },
            });
        }
    }
    if ui.add_enabled(node_sel.is_some(), egui::Button::new("- Nó").small()).clicked() {
        if let Some((entity_id, subpath_idx, node_idx)) = node_sel {
            let _ = app.commit_node_edit(CommitNodeEditReq {
                entity_id,
                edit: NodeEditOp::DeleteNode { subpath_idx, node_idx },
            });
            ui_state.selected_node = None;
        }
    }

    ui.separator();
    ui.label(RichText::new("Contorno:").color(INK_MUTED).size(10.5));
    if ui.add_enabled(has_ent, egui::Button::new("Fechar").small()).clicked() {
        let ent_id = node_sel.map(|n| n.0).unwrap_or(ui_state.selected_ids[0]);
        let _ = app.node_topology_op(NodeTopologyReq {
            entity_id: ent_id,
            subpath_idx: node_sel.map(|n| n.1).unwrap_or(0),
            node_idx: node_sel.map(|n| n.2).unwrap_or(0),
            op: NodeTopologyOp::Close,
        });
    }
    if ui.add_enabled(node_sel.is_some(), egui::Button::new("Quebrar").small()).clicked() {
        if let Some((entity_id, subpath_idx, node_idx)) = node_sel {
            let _ = app.node_topology_op(NodeTopologyReq {
                entity_id,
                subpath_idx,
                node_idx,
                op: NodeTopologyOp::BreakAtNode,
            });
        }
    }
    if ui.add_enabled(has_ent, egui::Button::new("Inverter").small()).clicked() {
        let ent_id = node_sel.map(|n| n.0).unwrap_or(ui_state.selected_ids[0]);
        let _ = app.node_topology_op(NodeTopologyReq {
            entity_id: ent_id,
            subpath_idx: node_sel.map(|n| n.1).unwrap_or(0),
            node_idx: 0,
            op: NodeTopologyOp::Reverse,
        });
    }
    if ui.add_enabled(node_sel.is_some(), egui::Button::new(RichText::new("★ Início").color(GOLD_HOVER)).small()).clicked() {
        if let Some((entity_id, subpath_idx, node_idx)) = node_sel {
            let _ = app.node_topology_op(NodeTopologyReq {
                entity_id,
                subpath_idx,
                node_idx,
                op: NodeTopologyOp::SetStartNode,
            });
        }
    }
}

fn show_anchor9_widget(ui: &mut egui::Ui, anchor9: &mut Anchor9Dto) {
    let order = [
        Anchor9Dto::TopLeft,
        Anchor9Dto::TopCenter,
        Anchor9Dto::TopRight,
        Anchor9Dto::MidLeft,
        Anchor9Dto::Center,
        Anchor9Dto::MidRight,
        Anchor9Dto::BottomLeft,
        Anchor9Dto::BottomCenter,
        Anchor9Dto::BottomRight,
    ];
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
    ui.painter()
        .rect(rect, 2.0, BG_OBSIDIAN, Stroke::new(1.0, BORDER_HAIR), egui::StrokeKind::Inside);
    for (idx, &a) in order.iter().enumerate() {
        let col = (idx % 3) as f32;
        let row = (idx / 3) as f32;
        let dot_pos = egui::Pos2::new(rect.min.x + 4.5 + col * 5.5, rect.min.y + 4.5 + row * 5.5);
        let dot_r = egui::Rect::from_center_size(dot_pos, Vec2::splat(3.5));
        let c = if *anchor9 == a { GOLD_PRIMARY } else { INK_MUTED };
        ui.painter().rect_filled(dot_r, 0.5, c);
    }
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let cx = ((pos.x - rect.min.x) / (rect.width() / 3.0)).clamp(0.0, 2.0) as usize;
            let cy = ((pos.y - rect.min.y) / (rect.height() / 3.0)).clamp(0.0, 2.0) as usize;
            *anchor9 = order[cy * 3 + cx];
        }
    }
    let _ = resp.on_hover_text("Ponto de referência 9-pontos");
}

fn common_shape_label(k: bw_cad::CommonShapeKind) -> &'static str {
    match k {
        bw_cad::CommonShapeKind::Arrow => "Seta Direcional",
        bw_cad::CommonShapeKind::Heart => "Coração",
        bw_cad::CommonShapeKind::Badge => "Crachá / Escudo",
        bw_cad::CommonShapeKind::Cross => "Cruz Técnica",
        bw_cad::CommonShapeKind::HexBolt => "Porca Sextavada (com furo)",
        bw_cad::CommonShapeKind::Banner => "Faixa / Etiqueta",
    }
}

pub fn show_status_bar(ui: &mut egui::Ui, app: &AppState, ui_state: &mut UiState) {
    let f = ui_state.unit_mode.factor();
    let u = ui_state.unit_mode.label();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;

        let sel_txt = if ui_state.selected_ids.is_empty() {
            "Nenhum objeto selecionado".to_string()
        } else if let Some(bb) = ui_state.selection_bbox(&app.active_tab().doc.entities) {
            let lbl = if ui_state.selected_ids.len() == 1 {
                app.active_tab()
                    .doc
                    .entities
                    .iter()
                    .find(|e| e.id == ui_state.selected_ids[0])
                    .and_then(|e| e.name.clone())
                    .unwrap_or_else(|| format!("Objeto #{}", ui_state.selected_ids[0]))
            } else {
                format!("{} objetos", ui_state.selected_ids.len())
            };
            format!("{lbl} · {:.2} × {:.2} {u}", bb.width() * f, bb.height() * f)
        } else {
            format!("{} objeto(s)", ui_state.selected_ids.len())
        };
        ui.label(RichText::new(sel_txt).color(INK_SECONDARY).size(11.0));

        let ptr_txt = match ui_state.pointer_world_mm {
            Some(p) => format!("X: {:.2} · Y: {:.2} {u}", p.x * f, p.y * f),
            None => format!("X: 0.00 · Y: 0.00 {u}"),
        };
        ui.label(RichText::new(ptr_txt).monospace().color(INK_PRIMARY).size(11.0));

        if let Some(toast) = ui_state.active_toast() {
            ui.separator();
            let c = match toast.level {
                ToastLevel::Info => STATE_PREVIEW,
                ToastLevel::Success => STATE_READY,
                ToastLevel::Warn => STATE_ALERT,
            };
            ui.label(RichText::new(&toast.message).color(c).size(11.0));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let status_color = match app.machine_status.state {
                bw_app::MachineLifecycleState::Disconnected => GOLD_PRIMARY,
                bw_app::MachineLifecycleState::ConnectedReadOnly => STATE_READY,
                bw_app::MachineLifecycleState::ArmedConfirmed
                | bw_app::MachineLifecycleState::Executing => STATE_PREVIEW,
                bw_app::MachineLifecycleState::Error => STATE_ALERT,
            };
            let ep = app
                .machine_status
                .endpoint
                .as_deref()
                .unwrap_or("Controladora Offline");
            ui.label(RichText::new(format!("● {ep}")).color(status_color).size(11.0));

            ui.label(
                RichText::new(format!("Zoom: {:.0}%", ui_state.camera.px_per_mm * 100.0))
                    .monospace()
                    .color(INK_SECONDARY)
                    .size(11.0),
            );
            ui.label(
                RichText::new(if ui_state.snap.enabled {
                    "Snap: Ativo"
                } else {
                    "Snap: Desligado"
                })
                .color(if ui_state.snap.enabled { STATE_READY } else { INK_MUTED })
                .size(11.0),
            );
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(format!("Desloc.: {:.2} {u} (Enter)", ui_state.tool_cfg.nudge_mm * f))
                            .monospace()
                            .color(INK_SECONDARY)
                            .size(11.0),
                    )
                    .fill(BG_ELEVATED)
                    .stroke(Stroke::new(1.0, BORDER_HAIR))
                    .small(),
                )
                .on_hover_text("Clique ou pressione Enter no canvas para editar o deslocamento pelas setas")
                .clicked()
            {
                open_quick_nudge_modal(ui_state);
            }
        });
    });
}

fn capsule(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(BG_OBSIDIAN)
        .stroke(Stroke::new(1.0, BORDER_HAIR))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::symmetric(4, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                add_contents(ui);
            });
        });
}

fn icon_btn(ui: &mut egui::Ui, icon: StdIcon, enabled: bool, tip: &str) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::click());
        let bg = if resp.hovered() && enabled {
            BG_ELEVATED
        } else {
            Color32::TRANSPARENT
        };
        if bg != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 2.0, bg);
        }
        let col = if !enabled {
            INK_MUTED.gamma_multiply(0.45)
        } else if resp.hovered() {
            GOLD_PRIMARY
        } else {
            INK_PRIMARY
        };
        draw_std_icon(ui.painter(), rect, icon, col);
        resp.on_hover_text(tip).clicked()
    })
    .inner
}

fn dot_chip(ui: &mut egui::Ui, label: &str, value: &mut bool, dot_col: Color32) {
    let txt_col = if *value { INK_PRIMARY } else { INK_MUTED };
    let fill = if *value { BG_ELEVATED } else { BG_GRAPHITE };
    let stroke = if *value {
        Stroke::new(1.0, BORDER_HAIR)
    } else {
        Stroke::NONE
    };
    let resp = ui.add(
        egui::Button::new(
            egui::widget_text::WidgetText::from(
                RichText::new(format!("● {label}"))
                    .color(if *value { dot_col } else { txt_col })
                    .size(11.0),
            ),
        )
        .fill(fill)
        .stroke(stroke)
        .small(),
    );
    if resp.clicked() {
        *value = !*value;
    }
}

pub fn run_cam_now(app: &mut AppState, ui_state: &mut UiState) {
    let _ = app.run_cam_plan(bw_app::CamRunReq {
        inside_first: ui_state.cam_inside_first,
        algorithm: ui_state.cam_sort_algo,
        auto_start_point: true,
        lead_kind: ui_state.cam_lead_kind,
        lead_in_mm: ui_state.cam_lead_mm,
        lead_out_mm: ui_state.cam_lead_mm * 0.5,
        kerf_mm: ui_state.cam_kerf_mm,
        hourly_rate: app.hourly_rate,
        material_cost_m2: app.material_cost_m2,
        origin_mode: ui_state.cam_origin_mode,
    });
    ui_state.notify(ToastLevel::Success, "Plano CAM recalculado.");
}

fn run_boolean_pair(app: &mut AppState, ui_state: &mut UiState, op: BooleanOpDto) {
    if ui_state.selected_ids.len() < 2 {
        return;
    }
    let res = app.boolean_selection(BooleanReq {
        target_id: ui_state.selected_ids[0],
        tool_id: ui_state.selected_ids[1],
        op,
    });
    match res {
        Ok(_) => {
            ui_state.selected_ids.clear();
            ui_state.notify(ToastLevel::Success, "Operação booleana aplicada.");
        }
        Err(e) => ui_state.notify(ToastLevel::Warn, format!("Booleano: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_numeric_expr_mm;

    #[test]
    fn numeric_expr_parser_handles_comma_and_units() {
        assert!((parse_numeric_expr_mm("120", 1.0).expect("mm") - 120.0).abs() < 1e-6);
        assert!((parse_numeric_expr_mm("12,5 mm", 0.1).expect("explicit mm") - 12.5).abs() < 1e-6);
        assert!((parse_numeric_expr_mm("15 cm", 1.0).expect("cm") - 150.0).abs() < 1e-6);
        assert!((parse_numeric_expr_mm("15", 0.1).expect("implicit cm") - 150.0).abs() < 1e-6);
        assert!(parse_numeric_expr_mm("abc", 1.0).is_none());
    }
}

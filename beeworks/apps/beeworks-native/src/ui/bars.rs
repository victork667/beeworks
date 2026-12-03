use crate::theme::{
    BG_ELEVATED, BG_GRAPHITE, BG_OBSIDIAN, BORDER_HAIR, GOLD_PRIMARY, GOLD_TINT, INK_MUTED,
    INK_PRIMARY, INK_SECONDARY, STATE_ALERT, STATE_PREVIEW, STATE_READY,
};
use crate::ui::icons::{draw_bee_hex, draw_std_icon, StdIcon};
use crate::ui_state::{ActiveModal, DockTab, ToastLevel, ToolKind, UiState};
use bw_app::{
    AlignOpDto, AlignReq, Anchor9Dto, AppState, BooleanOpDto, BooleanReq, CreateTabReq,
    LoadProjectPathReq, OffsetReq, PasteReq, SaveProjectPathReq, SetBedSizeReq, SetBoundsReq,
};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

pub fn open_bw_dialog(app: &mut AppState, ui_state: &mut UiState) {
    if let Some(path) = rfd::FileDialog::new()
        .add_filter("Projeto BeeWorks", &["bw"])
        .pick_file()
    {
        let p_str = path.to_string_lossy().to_string();
        match app.load_project_bw_from_path(LoadProjectPathReq { path: p_str }) {
            Ok(_) => {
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
            guides: Vec::new(),
            unit_mode: "mm".to_string(),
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
            if ui.button("Novo Projeto...  (Ctrl+N)").clicked() {
                ui_state.modal = Some(ActiveModal::NewDoc {
                    name: "Novo Projeto".to_string(),
                    bed_w: 1300.0,
                    bed_h: 900.0,
                });
                ui.close();
            }
            if ui.button("Abrir (.bw)...  (Ctrl+O)").clicked() {
                open_bw_dialog(app, ui_state);
                ui.close();
            }
            if ui.button("Salvar  (Ctrl+S)").clicked() {
                save_bw_dialog(app, ui_state, false);
                ui.close();
            }
            if ui.button("Salvar Como...").clicked() {
                save_bw_dialog(app, ui_state, true);
                ui.close();
            }
            ui.separator();
            if ui.button("Importar Vetor / Imagem...  (Ctrl+I)").clicked() {
                import_file_dialog(app, ui_state);
                ui.close();
            }
            if ui.button("Exportar Documento...").clicked() {
                ui_state.modal = Some(ActiveModal::Export {
                    format: "svg".to_string(),
                    only_selected: false,
                    dpi: 300,
                });
                ui.close();
            }
            ui.separator();
            if ui.button("Tela Inicial / Templates").clicked() {
                ui_state.show_welcome = !ui_state.show_welcome;
                ui.close();
            }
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
                .add_enabled(!app.clipboard.is_empty(), egui::Button::new("Colar  (Ctrl+V)"))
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
            if ui
                .add_enabled(has_sel, egui::Button::new("Excluir  (Del)"))
                .clicked()
            {
                app.delete_entities(&ui_state.selected_ids);
                ui_state.selected_ids.clear();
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
        });

        ui.menu_button("Exibir", |ui| {
            if ui.button("Ajustar Mesa à Tela  (F9)").clicked() {
                ui_state.camera.needs_initial_fit = true;
                ui.close();
            }
            ui.checkbox(&mut ui_state.camera.show_rulers, "Mostrar Réguas");
            ui.checkbox(&mut ui_state.camera.show_grid, "Mostrar Grade");
            ui.checkbox(&mut ui_state.camera.show_dimensions, "Mostrar Cotas");
            ui.checkbox(&mut ui_state.camera.snap_enabled, "Snap Magnético");
        });

        ui.menu_button("Objeto", |ui| {
            let has_sel = !ui_state.selected_ids.is_empty();
            let has_two = ui_state.selected_ids.len() >= 2;
            if ui
                .add_enabled(has_sel, egui::Button::new("Centralizar na Mesa  (P)"))
                .clicked()
            {
                let _ = app.align_selection(AlignReq {
                    ids: ui_state.selected_ids.clone(),
                    op: AlignOpDto::CenterOnBed,
                });
                ui.close();
            }
            if ui
                .add_enabled(has_two, egui::Button::new("Agrupar  (Ctrl+G)"))
                .clicked()
            {
                let _ = app.group_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Desagrupar"))
                .clicked()
            {
                app.ungroup_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui
                .add_enabled(has_two, egui::Button::new("Combinar"))
                .clicked()
            {
                let _ = app.combine_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui
                .add_enabled(ui_state.selected_ids.len() == 1, egui::Button::new("Separar (Break Apart)"))
                .clicked()
            {
                let _ = app.break_apart_selection(ui_state.selected_ids[0]);
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Converter em Curvas"))
                .clicked()
            {
                app.convert_to_curves(&ui_state.selected_ids);
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(has_two, egui::Button::new("Soldar (Weld)"))
                .clicked()
            {
                run_boolean_pair(app, ui_state, BooleanOpDto::Weld);
                ui.close();
            }
            if ui
                .add_enabled(has_two, egui::Button::new("Aparar (Trim)"))
                .clicked()
            {
                run_boolean_pair(app, ui_state, BooleanOpDto::Trim);
                ui.close();
            }
            ui.menu_button("Mais Booleanos & Alinhar", |ui| {
                if ui.add_enabled(has_two, egui::Button::new("Interseção")).clicked() {
                    run_boolean_pair(app, ui_state, BooleanOpDto::Intersect);
                    ui.close();
                }
                if ui.add_enabled(has_two, egui::Button::new("XOR")).clicked() {
                    run_boolean_pair(app, ui_state, BooleanOpDto::Xor);
                    ui.close();
                }
                if ui.add_enabled(has_two, egui::Button::new("Frente Menos Trás")).clicked() {
                    run_boolean_pair(app, ui_state, BooleanOpDto::FrontMinusBack);
                    ui.close();
                }
                ui.separator();
                for (op, lbl) in [
                    (AlignOpDto::Left, "Alinhar à Esquerda"),
                    (AlignOpDto::Right, "Alinhar à Direita"),
                    (AlignOpDto::Top, "Alinhar ao Topo"),
                    (AlignOpDto::Bottom, "Alinhar à Base"),
                    (AlignOpDto::CenterHorizontal, "Centralizar Horizontal"),
                    (AlignOpDto::CenterVertical, "Centralizar Vertical"),
                ] {
                    if ui.add_enabled(has_sel, egui::Button::new(lbl)).clicked() {
                        let _ = app.align_selection(AlignReq {
                            ids: ui_state.selected_ids.clone(),
                            op,
                        });
                        ui.close();
                    }
                }
            });
            if ui
                .add_enabled(has_sel, egui::Button::new("Kerf Offset (+0.15 mm)"))
                .clicked()
            {
                let _ = app.offset_selection(OffsetReq {
                    ids: ui_state.selected_ids.clone(),
                    delta_mm: ui_state.tool_cfg.kerf_offset_mm,
                });
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Auto-Contorno (Boundary)"))
                .clicked()
            {
                let _ = app.auto_boundary_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Matriz Retangular..."))
                .clicked()
            {
                ui_state.modal = Some(ActiveModal::ArrayRect {
                    count_x: 3,
                    count_y: 2,
                    offset_x: 10.0,
                    offset_y: 10.0,
                });
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Matriz Circular..."))
                .clicked()
            {
                ui_state.modal = Some(ActiveModal::ArrayCircular {
                    count: 6,
                    radius_mm: 50.0,
                    total_angle_deg: 360.0,
                    rotate_copies: true,
                });
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Deslocamento Rápido (Nudge)..."))
                .clicked()
            {
                ui_state.modal = Some(ActiveModal::QuickNudge);
                ui.close();
            }
        });

        ui.menu_button("Processo/CAM", |ui| {
            if ui.button("Recalcular Plano CAM (In-to-Out + 2-Opt)").clicked() {
                run_cam_now(app, ui_state);
                ui.close();
            }
            if ui.button("Auto-Corrigir Geometria").clicked() {
                let _ = app.auto_fix_geometry();
                ui_state.notify(ToastLevel::Info, "Geometria verificada.");
                ui.close();
            }
            if ui.button("Compilar PhSoft34 (LC-980S)").clicked() {
                if let Ok(sum) = app.compile_current_job() {
                    ui_state.compiled_summary = Some(sum);
                    ui_state.notify(ToastLevel::Success, "PhSoft34 compilado.");
                }
                ui.close();
            }
        });

        ui.menu_button("Máquina", |ui| {
            if ui.button("Painel Laser / Controladora").clicked() {
                ui_state.dock_tab = DockTab::Laser;
                ui.close();
            }
            if ui.button("Configurar Conexão COM / UDP...").clicked() {
                ui_state.modal = Some(ActiveModal::MachineSetup);
                ui.close();
            }
        });

        ui.menu_button("Ajuda", |ui| {
            if ui.button("Sobre o BeeWorks Native").clicked() {
                ui_state.modal = Some(ActiveModal::About);
                ui.close();
            }
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let doc_name = &app.active_tab().doc.name;
            ui.label(RichText::new("BeeWorks Native").color(GOLD_PRIMARY).size(11.0));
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
            if icon_btn(ui, StdIcon::Export, true, "Exportar SVG / DXF / PLT / RD") {
                ui_state.modal = Some(ActiveModal::Export {
                    format: "svg".to_string(),
                    only_selected: false,
                    dpi: 300,
                });
            }
        });

        capsule(ui, |ui| {
            if icon_btn(ui, StdIcon::Undo, app.active_tab().history.can_undo(), "Desfazer (Ctrl+Z)") {
                let _ = app.undo();
            }
            if icon_btn(ui, StdIcon::Redo, app.active_tab().history.can_redo(), "Refazer (Ctrl+Y)") {
                let _ = app.redo();
            }
        });

        let has_sel = !ui_state.selected_ids.is_empty();
        capsule(ui, |ui| {
            if icon_btn(ui, StdIcon::Copy, has_sel, "Copiar (Ctrl+C)") {
                let _ = app.copy_selection(&ui_state.selected_ids);
            }
            if icon_btn(ui, StdIcon::Paste, !app.clipboard.is_empty(), "Colar (Ctrl+V)") {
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
            if ui
                .add(
                    egui::Button::new(RichText::new(format!("{zoom_pct:.0}%")).monospace().size(11.0))
                        .frame(false),
                )
                .on_hover_text("Ajustar Mesa à Tela (F9)")
                .clicked()
            {
                ui_state.camera.needs_initial_fit = true;
            }
            if icon_btn(ui, StdIcon::FitBed, true, "Ajustar Mesa à Tela (F9)") {
                ui_state.camera.needs_initial_fit = true;
            }
        });

        capsule(ui, |ui| {
            dot_chip(ui, "Réguas", &mut ui_state.camera.show_rulers, STATE_READY);
            dot_chip(ui, "Grade", &mut ui_state.camera.show_grid, STATE_READY);
            dot_chip(ui, "Cotas", &mut ui_state.camera.show_dimensions, STATE_PREVIEW);
            dot_chip(ui, "Snap", &mut ui_state.camera.snap_enabled, GOLD_PRIMARY);
        });
    });
}

pub fn show_doc_tabs(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let home_btn = egui::Button::new(
            RichText::new("⌂")
                .color(if ui_state.show_welcome { GOLD_PRIMARY } else { INK_SECONDARY })
                .size(12.0),
        )
        .fill(if ui_state.show_welcome { GOLD_TINT } else { BG_ELEVATED })
        .stroke(Stroke::new(1.0, BORDER_HAIR))
        .small();
        if ui.add(home_btn).on_hover_text("Tela Inicial & Templates").clicked() {
            ui_state.show_welcome = !ui_state.show_welcome;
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
                            ui_state.selected_ids.clear();
                            ui_state.show_welcome = false;
                            ui_state.camera.needs_initial_fit = true;
                        }
                        if can_close
                            && ui
                                .add(
                                    egui::Button::new(RichText::new("×").color(INK_MUTED).size(11.0))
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

        if ui.small_button("+").on_hover_text("Nova Aba").clicked() {
            app.create_tab(CreateTabReq {
                name: None,
                bed_width_mm: Some(1300.0),
                bed_height_mm: Some(900.0),
            });
            ui_state.selected_ids.clear();
            ui_state.show_welcome = false;
            ui_state.camera.needs_initial_fit = true;
        }
    });
}

pub fn show_property_bar(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    let bbox = ui_state.selection_bbox(&app.active_tab().doc.entities);
    ui_state.sync_prop_buffers(bbox);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        if ui_state.selected_ids.is_empty() && ui_state.active_tool == ToolKind::Select {
            // Exact match to BeeWorks Desktop when nothing is selected: Mesa & Precisão
            let (hr, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
            draw_bee_hex(ui.painter(), hr.center(), 5.0, GOLD_PRIMARY, 1.3);
            ui.label(RichText::new("Mesa & Precisão").color(GOLD_PRIMARY).strong().size(11.5));
            ui.separator();

            let (cur_bw, cur_bh) = {
                let d = &app.active_tab().doc;
                (d.bed_width_mm, d.bed_height_mm)
            };
            if !ui_state.bed_w_buf.contains('.') {
                ui_state.bed_w_buf = format!("{cur_bw:.1}");
            }
            if !ui_state.bed_h_buf.contains('.') {
                ui_state.bed_h_buf = format!("{cur_bh:.1}");
            }
            ui.label(RichText::new("Área:").color(INK_MUTED).size(11.0));
            let rw = ui.add(
                egui::TextEdit::singleline(&mut ui_state.bed_w_buf)
                    .desired_width(54.0)
                    .font(egui::FontId::monospace(11.0)),
            );
            ui.label(RichText::new("mm  ×").color(INK_MUTED).size(11.0));
            let rh = ui.add(
                egui::TextEdit::singleline(&mut ui_state.bed_h_buf)
                    .desired_width(54.0)
                    .font(egui::FontId::monospace(11.0)),
            );
            ui.label(RichText::new("mm").color(INK_MUTED).size(11.0));
            if (rw.lost_focus() || rh.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                if let (Ok(bw), Ok(bh)) = (
                    ui_state.bed_w_buf.replace(',', ".").parse::<f64>(),
                    ui_state.bed_h_buf.replace(',', ".").parse::<f64>(),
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
            ui.label(RichText::new("Desloc.:").color(INK_MUTED).size(11.0));
            ui.add(
                egui::DragValue::new(&mut ui_state.tool_cfg.nudge_mm)
                    .range(0.05..=200.0)
                    .speed(0.1)
                    .suffix(" mm"),
            );

            ui.separator();
            ui.label(RichText::new("Duplicar:").color(INK_MUTED).size(11.0));
            ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.dup_dx_mm).speed(0.5));
            ui.label(RichText::new("×").color(INK_MUTED).size(11.0));
            ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.dup_dy_mm).speed(0.5));

            ui.separator();
            ui.label(RichText::new("Grade:").color(INK_MUTED).size(11.0));
            ui.add(
                egui::DragValue::new(&mut ui_state.camera.grid_step_mm)
                    .range(5.0..=500.0)
                    .speed(5.0)
                    .suffix(" mm"),
            );

            ui.separator();
            if ui.small_button("Esboço / fx").clicked() {
                ui_state.dock_tab = DockTab::Objects;
            }
            return;
        }

        if !ui_state.selected_ids.is_empty() {
            ui.label(RichText::new("X:").color(INK_MUTED).size(11.0));
            let rx = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.x_str).desired_width(52.0));
            ui.label(RichText::new("Y:").color(INK_MUTED).size(11.0));
            let ry = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.y_str).desired_width(52.0));
            ui.label(RichText::new("L:").color(INK_MUTED).size(11.0));
            let rw = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.w_str).desired_width(52.0));
            ui.label(RichText::new("A:").color(INK_MUTED).size(11.0));
            let rh = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.h_str).desired_width(52.0));

            let committed = [rx, ry, rw, rh]
                .iter()
                .any(|r| r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            if committed {
                let x = ui_state.prop_buf.x_str.replace(',', ".").parse::<f64>().ok();
                let y = ui_state.prop_buf.y_str.replace(',', ".").parse::<f64>().ok();
                let w = ui_state.prop_buf.w_str.replace(',', ".").parse::<f64>().ok();
                let h = ui_state.prop_buf.h_str.replace(',', ".").parse::<f64>().ok();
                let _ = app.set_selection_bounds(SetBoundsReq {
                    ids: ui_state.selected_ids.clone(),
                    anchor: Anchor9Dto::TopLeft,
                    x_mm: x,
                    y_mm: y,
                    width_mm: w,
                    height_mm: h,
                    keep_aspect: ui_state.prop_buf.lock_aspect,
                });
                ui_state.prop_buf.synced_hash = u64::MAX;
            }

            dot_chip(ui, "Proporção", &mut ui_state.prop_buf.lock_aspect, GOLD_PRIMARY);

            ui.separator();
            ui.label(RichText::new("Rot:").color(INK_MUTED).size(11.0));
            let ra = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.angle_str).desired_width(38.0));
            if (ra.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                || ui.small_button("Girar").clicked()
            {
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
                        ui_state.prop_buf.synced_hash = u64::MAX;
                    }
                }
            }
            if ui.small_button("↔").on_hover_text("Espelhar Horizontal").clicked() {
                let _ = app.mirror_selection(bw_app::MirrorReq {
                    ids: ui_state.selected_ids.clone(),
                    horizontal: true,
                });
            }
            if ui.small_button("↕").on_hover_text("Espelhar Vertical").clicked() {
                let _ = app.mirror_selection(bw_app::MirrorReq {
                    ids: ui_state.selected_ids.clone(),
                    horizontal: false,
                });
            }
            ui.separator();
            ui.label(RichText::new("Raio:").color(INK_MUTED).size(11.0));
            ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.radius_str).desired_width(34.0));
            if ui.small_button("Aplicar").clicked() {
                if let Ok(rad) = ui_state.prop_buf.radius_str.replace(',', ".").parse::<f64>() {
                    let _ = app.apply_corner_radius(bw_app::CornerRadiusReq {
                        ids: ui_state.selected_ids.clone(),
                        radius_mm: rad.max(0.0),
                    });
                }
            }
        }

        if ui_state.active_tool != ToolKind::Select {
            ui.separator();
            ui.label(RichText::new(ui_state.active_tool.label()).color(GOLD_PRIMARY).size(11.0).strong());
        }

        match ui_state.active_tool {
            ToolKind::Polygon => {
                ui.label(RichText::new("Lados:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.polygon_sides).range(3..=24));
            }
            ToolKind::Star => {
                ui.label(RichText::new("Pontas:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.star_points).range(3..=24));
                ui.label(RichText::new("Interno:").color(INK_MUTED).size(11.0));
                ui.add(
                    egui::DragValue::new(&mut ui_state.tool_cfg.star_inner_ratio)
                        .range(0.15..=0.85)
                        .speed(0.02),
                );
            }
            ToolKind::Spiral => {
                ui.label(RichText::new("Voltas:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.spiral_turns).range(1..=20));
                ui.checkbox(&mut ui_state.tool_cfg.spiral_log, "Log");
            }
            ToolKind::CommonShape => {
                egui::ComboBox::from_id_salt("common_shape_sel")
                    .selected_text(format!("{:?}", ui_state.tool_cfg.common_shape))
                    .show_ui(ui, |ui| {
                        for k in [
                            bw_cad::CommonShapeKind::Arrow,
                            bw_cad::CommonShapeKind::Heart,
                            bw_cad::CommonShapeKind::Badge,
                            bw_cad::CommonShapeKind::Cross,
                            bw_cad::CommonShapeKind::HexBolt,
                            bw_cad::CommonShapeKind::Banner,
                        ] {
                            ui.selectable_value(&mut ui_state.tool_cfg.common_shape, k, format!("{k:?}"));
                        }
                    });
            }
            ToolKind::GraphPaper | ToolKind::TableGrid => {
                ui.label(RichText::new("Col:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.grid_cols).range(1..=30));
                ui.label(RichText::new("Lin:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.grid_rows).range(1..=30));
            }
            ToolKind::Impact => {
                ui.label(RichText::new("Raios:").color(INK_MUTED).size(11.0));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.impact_rays).range(6..=72));
            }
            ToolKind::Text => {
                ui.label(RichText::new("Texto:").color(INK_MUTED).size(11.0));
                ui.add(egui::TextEdit::singleline(&mut ui_state.tool_cfg.text_value).desired_width(105.0));
                egui::ComboBox::from_id_salt("sys_font_sel")
                    .selected_text(&ui_state.tool_cfg.text_font)
                    .width(120.0)
                    .show_ui(ui, |ui| {
                        for font in ui_state.system_fonts.iter().take(40) {
                            ui.selectable_value(
                                &mut ui_state.tool_cfg.text_font,
                                font.clone(),
                                font,
                            );
                        }
                    });
                ui.label(RichText::new("Alt:").color(INK_MUTED).size(11.0));
                ui.add(
                    egui::DragValue::new(&mut ui_state.tool_cfg.text_height_mm)
                        .range(4.0..=300.0)
                        .speed(0.5),
                );
            }
            ToolKind::NodeEdit => {
                if let Some((ent_id, sp_idx, n_idx)) = ui_state.selected_node {
                    if ui.small_button("Cúspide").clicked() {
                        let _ = app.commit_node_edit(bw_app::CommitNodeEditReq {
                            entity_id: ent_id,
                            edit: bw_app::NodeEditOp::SetNodeType {
                                subpath_idx: sp_idx,
                                node_idx: n_idx,
                                node_type: bw_cad::NodeType::Cusp,
                            },
                        });
                    }
                    if ui.small_button("Suave").clicked() {
                        let _ = app.commit_node_edit(bw_app::CommitNodeEditReq {
                            entity_id: ent_id,
                            edit: bw_app::NodeEditOp::SetNodeType {
                                subpath_idx: sp_idx,
                                node_idx: n_idx,
                                node_type: bw_cad::NodeType::Smooth,
                            },
                        });
                    }
                    if ui.small_button("Simétrico").clicked() {
                        let _ = app.commit_node_edit(bw_app::CommitNodeEditReq {
                            entity_id: ent_id,
                            edit: bw_app::NodeEditOp::SetNodeType {
                                subpath_idx: sp_idx,
                                node_idx: n_idx,
                                node_type: bw_cad::NodeType::Symmetrical,
                            },
                        });
                    }
                    if ui.small_button("Início").clicked() {
                        let _ = app.node_topology_op(bw_app::NodeTopologyReq {
                            entity_id: ent_id,
                            subpath_idx: sp_idx,
                            node_idx: n_idx,
                            op: bw_app::NodeTopologyOp::SetStartNode,
                        });
                    }
                }
            }
            _ => {}
        }
    });
}

pub fn show_status_bar(ui: &mut egui::Ui, app: &AppState, ui_state: &mut UiState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;

        let sel_txt = if ui_state.selected_ids.is_empty() {
            "Nenhum objeto selecionado".to_string()
        } else {
            format!("{} selecionado(s)", ui_state.selected_ids.len())
        };
        ui.label(RichText::new(sel_txt).color(INK_SECONDARY).size(11.0));

        let ptr_txt = match ui_state.pointer_world_mm {
            Some(p) => format!("X: {:.2} · Y: {:.2} mm", p.x, p.y),
            None => "X: 0.00 · Y: 0.00 mm".to_string(),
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
                RichText::new(if ui_state.camera.snap_enabled {
                    "Snap: Ativo"
                } else {
                    "Snap: Off"
                })
                .color(INK_SECONDARY)
                .size(11.0),
            );
            ui.label(
                RichText::new(format!("Desloc.: {:.2} mm (Enter)", ui_state.tool_cfg.nudge_mm))
                    .monospace()
                    .color(INK_MUTED)
                    .size(11.0),
            );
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
            egui::widget_text::WidgetText::from(RichText::new(format!("● {label}")).color(if *value { dot_col } else { txt_col }).size(11.0)),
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

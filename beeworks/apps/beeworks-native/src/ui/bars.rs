use crate::theme::{self, BeePalette};
use crate::ui::icons::{draw_bee_hex, draw_std_icon, StdIcon};
use crate::ui_state::{
    ActiveModal, ArrayTab, ExportTab, MachineTab, ToastLevel, ToolKind, UiState, UnitMode,
    ViewBookmark,
};
use bw_app::{
    AlignOpDto, AlignReq, Anchor9Dto, AppState, ApplyNodeBatchReq, BooleanOpDto, BooleanReq,
    CommitNodeEditReq, CreateTabReq, FilletCornersReq, LoadProjectPathReq, NodeBatchOp, NodeEditOp,
    NodeTopologyOp, NodeTopologyReq, OffsetReq, PasteReq, QuickConstraintOp, QuickConstraintReq,
    SaveProjectPathReq, SetBedSizeReq, SetBoundsReq,
};
use bw_cad::{CornerStyle, NodeMirrorAxis};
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
            "Projetos, Vetores e Imagens",
            &[
                "pwj", "pwjx", "svg", "dxf", "plt", "pdf", "ai", "png", "jpg", "jpeg", "bmp", "webp",
            ],
        )
        .add_filter("Projetos LaserSoft (.pwj / .pwjx)", &["pwj", "pwjx"])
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
    ui_state.modal = Some(ActiveModal::QuickNudge {
        text_buf: format!("{:.2}", ui_state.tool_cfg.nudge_mm * f),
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
    let pal = theme::from_ui(ui);
    egui::MenuBar::new().ui(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (hex_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
        draw_bee_hex(ui.painter(), hex_r.center(), 6.0, pal.gold_primary, 1.5);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(RichText::new("Bee").strong().color(pal.gold_hover).size(12.5));
            ui.label(RichText::new("Works").strong().color(pal.ink_primary).size(12.5));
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
                .button(if ui_state.dark_theme {
                    "Mudar para Tema Claro"
                } else {
                    "Mudar para Tema Escuro"
                })
                .clicked()
            {
                ui_state.dark_theme = !ui_state.dark_theme;
                ui.close();
            }
            if ui
                .button(if ui_state.right_dock_collapsed {
                    "Expandir Painel Laser / Camadas  (F9)"
                } else {
                    "Recolher Painel Laser / Camadas  (F9)"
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
            ui.spacing_mut().item_spacing.x = 6.0;

            // Segmented Theme Switcher (Adwaita pill Claro / Escuro)
            egui::Frame::new()
                .fill(pal.bg_obsidian)
                .stroke(Stroke::new(0.8, pal.border_hair))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(2))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (is_dark_opt, icon, lbl, tip) in [
                            (true, StdIcon::Moon, "Escuro", "Ativar Tema Escuro"),
                            (false, StdIcon::Sun, "Claro", "Ativar Tema Claro"),
                        ] {
                            let active = ui_state.dark_theme == is_dark_opt;
                            let fill = if active {
                                pal.bg_surface
                            } else {
                                Color32::TRANSPARENT
                            };
                            let col = if active {
                                pal.ink_primary
                            } else {
                                pal.ink_muted
                            };
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::new(56.0, 18.0), egui::Sense::click());
                            if fill != Color32::TRANSPARENT {
                                ui.painter().rect_filled(r, 4.0, fill);
                                if active {
                                    ui.painter().rect_stroke(
                                        r,
                                        4.0,
                                        Stroke::new(0.8, pal.border_hair),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                            }
                            let icon_r = egui::Rect::from_min_size(
                                egui::Pos2::new(r.min.x + 4.0, r.min.y + 2.0),
                                Vec2::splat(14.0),
                            );
                            draw_std_icon(ui.painter(), icon_r, icon, col, &pal);
                            ui.painter().text(
                                egui::Pos2::new(r.min.x + 20.0, r.center().y),
                                egui::Align2::LEFT_CENTER,
                                lbl,
                                egui::FontId::proportional(10.0),
                                col,
                            );
                            if resp.on_hover_text(tip).clicked() {
                                ui_state.dark_theme = is_dark_opt;
                            }
                        }
                    });
                });

            let doc_name = &app.active_tab().doc.name;
            ui.label(RichText::new("·").color(pal.ink_muted).size(11.0));
            ui.add(
                egui::Label::new(RichText::new(doc_name).color(pal.ink_secondary).size(11.0))
                    .truncate(),
            );
        });
    });
}

pub fn show_standard_bar(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    let pal = theme::from_ui(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;

        // Grupo Arquivo
        if icon_btn(ui, &pal, StdIcon::NewDoc, true, "Novo Documento (Ctrl+N)") {
            ui_state.modal = Some(ActiveModal::NewDoc {
                name: format!("Projeto {}", app.tabs.len() + 1),
                bed_w: 1300.0,
                bed_h: 900.0,
            });
        }
        if icon_btn(
            ui,
            &pal,
            StdIcon::OpenProject,
            true,
            "Abrir Projeto (.bw) (Ctrl+O)",
        ) {
            open_bw_dialog(app, ui_state);
        }
        if icon_btn(
            ui,
            &pal,
            StdIcon::SaveProject,
            true,
            "Salvar Projeto (.bw) (Ctrl+S)",
        ) {
            save_bw_dialog(app, ui_state, false);
        }
        if icon_btn(
            ui,
            &pal,
            StdIcon::Import,
            true,
            "Importar Vetor / Imagem (Ctrl+I)",
        ) {
            import_file_dialog(app, ui_state);
        }
        if icon_btn(
            ui,
            &pal,
            StdIcon::Export,
            true,
            "Exportar Multi-Formato SVG/DXF/PLT/PDF/RD (Ctrl+E)",
        ) {
            open_export_modal(ui_state, "dxf");
        }

        v_divider(ui, &pal);

        // Grupo Histórico
        if icon_btn(
            ui,
            &pal,
            StdIcon::Undo,
            app.active_tab().history.can_undo(),
            "Desfazer (Ctrl+Z)",
        ) {
            let _ = app.undo();
        }
        if icon_btn(
            ui,
            &pal,
            StdIcon::Redo,
            app.active_tab().history.can_redo(),
            "Refazer (Ctrl+Y)",
        ) {
            let _ = app.redo();
        }

        v_divider(ui, &pal);

        // Grupo Edição
        let has_sel = !ui_state.selected_ids.is_empty();
        if icon_btn(ui, &pal, StdIcon::Copy, has_sel, "Copiar (Ctrl+C)") {
            let _ = app.copy_selection(&ui_state.selected_ids);
        }
        if icon_btn(
            ui,
            &pal,
            StdIcon::Paste,
            !app.clipboard.is_empty(),
            "Colar (Ctrl+V)",
        ) {
            let _ = app.paste_clipboard(PasteReq {
                dx: ui_state.tool_cfg.dup_dx_mm,
                dy: ui_state.tool_cfg.dup_dy_mm,
            });
        }
        if icon_btn(ui, &pal, StdIcon::Duplicate, has_sel, "Duplicar (Ctrl+D)") {
            let _ = app.duplicate_selection(bw_app::DuplicateReq {
                ids: ui_state.selected_ids.clone(),
                dx: ui_state.tool_cfg.dup_dx_mm,
                dy: ui_state.tool_cfg.dup_dy_mm,
            });
        }

        v_divider(ui, &pal);

        // Grupo Zoom / Vista (estilo Corel limpo)
        prop_input_scope(ui, &pal, |ui| {
            let zoom_pct = (ui_state.camera.px_per_mm * 100.0).round();
            egui::ComboBox::from_id_salt("std_zoom_combo")
                .selected_text(RichText::new(format!("{zoom_pct:.0}%")).monospace().size(11.0))
                .width(58.0)
                .height(22.0)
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
                    ui.label(RichText::new("Vistas Salvas").color(pal.ink_muted).size(10.0));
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
        });
        if icon_btn(ui, &pal, StdIcon::FitBed, true, "Enquadrar Mesa (F4)") {
            ui_state.camera.needs_initial_fit = true;
        }
        if icon_btn(
            ui,
            &pal,
            StdIcon::ZoomSelection,
            has_sel,
            "Zoom na Seleção (Shift+F2)",
        ) {
            ui_state.zoom_selection_pending = true;
        }

        v_divider(ui, &pal);

        // Grupo Auxílios de Desenho (ícones + texto limpo sem badges pesadas)
        bar_toggle_chip(
            ui,
            &pal,
            StdIcon::RulerToggle,
            "Réguas",
            &mut ui_state.camera.show_rulers,
            "Alternar Réguas nas bordas",
        );
        bar_toggle_chip(
            ui,
            &pal,
            StdIcon::GridToggle,
            "Grade",
            &mut ui_state.camera.show_grid,
            "Alternar Grade Métrica",
        );
        bar_toggle_chip(
            ui,
            &pal,
            StdIcon::GuideToggle,
            "Guias",
            &mut ui_state.camera.show_guides,
            "Mostrar/Ocultar Linhas-Guia",
        );
        bar_toggle_chip(
            ui,
            &pal,
            StdIcon::DimToggle,
            "Cotas",
            &mut ui_state.camera.show_dimensions,
            "Mostrar Cotas Técnicas",
        );

        v_divider(ui, &pal);

        // Snap dropdown button ("Alinhar a / Snap ▾")
        let snap_on = ui_state.snap.enabled || ui_state.snap.popup_open;
        let fill = if snap_on {
            pal.gold_tint
        } else {
            Color32::TRANSPARENT
        };
        let stroke = if snap_on {
            Stroke::new(1.0, pal.gold_primary)
        } else {
            Stroke::new(0.8, pal.border_hair)
        };
        let txt_col = if ui_state.snap.enabled {
            pal.gold_hover
        } else {
            pal.ink_muted
        };
        let resp = ui
            .add_sized(
                Vec2::new(66.0, 22.0),
                egui::Button::new(RichText::new("Alinhar ▾").color(txt_col).strong().size(11.0))
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(5.0),
            )
            .on_hover_text("Alinhar a (Snap Magnético ponto-a-ponto e linha-a-linha · Tecla U)");
        ui_state.snap.btn_rect = Some(resp.rect);
        if resp.clicked() {
            ui_state.snap.popup_open = !ui_state.snap.popup_open;
        }
    });
}

/// Renders the floating Snap Settings popover ("janelinha do Snap") anchored under `Snap ▾`.
pub fn show_snap_popover(ctx: &egui::Context, ui_state: &mut UiState) {
    if !ui_state.snap.popup_open {
        return;
    }
    let pal = theme::from_ctx(ctx);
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
                .fill(pal.bg_surface)
                .stroke(Stroke::new(1.0, pal.border_hair))
                .corner_radius(8.0)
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
                            .fill(if on { pal.bg_elevated } else { pal.bg_obsidian })
                            .stroke(Stroke::new(0.8, pal.border_hair))
                            .corner_radius(5.0)
                            .inner_margin(egui::Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(label).color(pal.ink_primary).size(11.0));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(if on { "ON" } else { "OFF" })
                                                    .monospace()
                                                    .strong()
                                                    .color(if on {
                                                        pal.state_ready
                                                    } else {
                                                        pal.ink_muted
                                                    })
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
                        .corner_radius(5.0)
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Fechar").color(pal.ink_muted).size(10.5));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new("U / Esc")
                                                .monospace()
                                                .color(pal.ink_muted)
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
    let pal = theme::from_ui(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let home_active = ui_state.show_welcome;
        if icon_text_btn(
            ui,
            &pal,
            StdIcon::HomeIcon,
            "Início",
            home_active,
            true,
            "Tela Inicial BeeWorks (Arquivos Recentes e Modelos)",
        ) {
            ui_state.show_welcome = true;
        }

        v_divider(ui, &pal);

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
            let fill = if is_active {
                pal.bg_surface
            } else {
                pal.bg_obsidian.gamma_multiply(0.6)
            };
            let stroke = if is_active {
                Stroke::new(1.0, pal.border_hair)
            } else {
                Stroke::NONE
            };
            let frame_resp = egui::Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(5.0)
                .inner_margin(egui::Margin::symmetric(9, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let txt_col = if is_active {
                            pal.ink_primary
                        } else {
                            pal.ink_muted
                        };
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
                                        RichText::new("×").color(pal.ink_muted).size(11.0),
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
            if is_active {
                let r = frame_resp.response.rect;
                ui.painter().line_segment(
                    [
                        egui::Pos2::new(r.min.x + 6.0, r.max.y - 1.0),
                        egui::Pos2::new(r.max.x - 6.0, r.max.y - 1.0),
                    ],
                    Stroke::new(2.0, pal.gold_primary),
                );
            }
        }

        if ui
            .add_sized(
                Vec2::splat(22.0),
                egui::Button::new(RichText::new("+").color(pal.ink_secondary).strong().size(12.0))
                    .fill(pal.bg_elevated)
                    .stroke(Stroke::NONE)
                    .corner_radius(5.0),
            )
            .on_hover_text("Nova Aba (Ctrl+N)")
            .clicked()
        {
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
    let pal = theme::from_ui(ui);
    ui_state.sync_prop_buffers(&app.active_tab().doc);
    let factor = ui_state.unit_mode.factor();
    let unit_lbl = ui_state.unit_mode.label();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;

        // 1. NodeEdit tool mode
        if ui_state.active_tool == ToolKind::NodeEdit {
            show_node_edit_props(ui, &pal, app, ui_state);
            return;
        }

        // 2. Specific tool creation modes
        match ui_state.active_tool {
            t if crate::tools::shapes_core::is_shape_core_tool(t) => {
                // Com seleção: segue para as propriedades do objeto (inclui parâmetros
                // ao vivo de elipse/polígono). Sem seleção: padrões da ferramenta.
                if ui_state.selected_ids.is_empty()
                    && super::primitive_bar::show_tool_defaults_bar(ui, &pal, ui_state, factor, unit_lbl)
                {
                    return;
                }
            }
            ToolKind::Spiral => {
                ui.label(RichText::new("Espiral (A)").color(pal.gold_hover).strong().size(11.0));
                v_divider(ui, &pal);
                ui.label(RichText::new("Voltas:").color(pal.ink_muted).size(11.0));
                prop_input_scope(ui, &pal, |ui| {
                    ui.add(
                        egui::DragValue::new(&mut ui_state.tool_cfg.spiral_turns)
                            .range(bw_cad::SPIRAL_TURNS_MIN..=bw_cad::SPIRAL_TURNS_MAX),
                    );
                });
                if ui.selectable_label(!ui_state.tool_cfg.spiral_log, "Simétrica").clicked() {
                    ui_state.tool_cfg.spiral_log = false;
                }
                if ui.selectable_label(ui_state.tool_cfg.spiral_log, "Logarítmica").clicked() {
                    ui_state.tool_cfg.spiral_log = true;
                }
                v_divider(ui, &pal);
                let log = ui_state.tool_cfg.spiral_log;
                ui.label(
                    RichText::new("Fator de Expansão:")
                        .color(if log { pal.ink_muted } else { pal.ink_secondary })
                        .size(11.0),
                );
                ui.add_enabled(
                    log,
                    egui::Slider::new(
                        &mut ui_state.tool_cfg.spiral_expansion,
                        bw_cad::SPIRAL_EXPANSION_MIN..=bw_cad::SPIRAL_EXPANSION_MAX,
                    )
                    .step_by(1.0)
                    .fixed_decimals(0),
                )
                .on_hover_text("Crescimento por volta da Espiral Logarítmica (1 = quase simétrica)")
                .on_disabled_hover_text("Ative a Espiral Logarítmica para ajustar a expansão");
                ui.label(
                    RichText::new("Ctrl: quadrada · Shift: a partir do centro")
                        .color(pal.ink_secondary)
                        .size(10.5),
                );
                return;
            }
            ToolKind::CommonShape => {
                ui.label(RichText::new("Formas Comuns").color(pal.gold_hover).strong().size(11.0));
                v_divider(ui, &pal);
                if !super::primitive_bar::selected_common_shapes(app, ui_state).is_empty() {
                    // Seleção paramétrica: edita tipo/glifo ao vivo (alça amarela/ciano no canvas).
                    super::primitive_bar::show_selection_primitive_section(ui, &pal, app, ui_state);
                    return;
                }
                if let Some(k) = super::primitive_bar::common_shape_combo(
                    ui,
                    &pal,
                    "common_shape_sel",
                    Some(ui_state.tool_cfg.common_shape),
                ) {
                    ui_state.tool_cfg.common_shape = k;
                }
                ui.label(
                    RichText::new("Arraste a alça ◆ para ajustar as proporções")
                        .color(pal.ink_secondary)
                        .size(10.5),
                );
                return;
            }
            ToolKind::GraphPaper | ToolKind::TableGrid => {
                let lbl = if ui_state.active_tool == ToolKind::TableGrid {
                    "Tabela"
                } else {
                    "Papel Gráfico (G)"
                };
                ui.label(RichText::new(lbl).color(pal.gold_hover).strong().size(11.0));
                v_divider(ui, &pal);
                prop_input_scope(ui, &pal, |ui| {
                    ui.label(RichText::new("Colunas:").color(pal.ink_muted).size(11.0));
                    ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.grid_cols).range(1..=40));
                    ui.label(RichText::new("Linhas:").color(pal.ink_muted).size(11.0));
                    ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.grid_rows).range(1..=40));
                });
                ui.label(
                    RichText::new("Sem linhas sobrepostas (ideal para laser)")
                        .color(pal.state_ready)
                        .size(10.5),
                );
                return;
            }
            ToolKind::Impact => {
                ui.label(
                    RichText::new("Ferramenta de Impacto")
                        .color(pal.gold_hover)
                        .strong()
                        .size(11.0),
                );
                v_divider(ui, &pal);
                if !super::primitive_bar::selected_impacts(app, ui_state).is_empty() {
                    super::primitive_bar::show_selection_primitive_section(ui, &pal, app, ui_state);
                    return;
                }
                prop_input_scope(ui, &pal, |ui| {
                    ui.label(RichText::new("Raios:").color(pal.ink_muted).size(11.0));
                    ui.add(
                        egui::DragValue::new(&mut ui_state.tool_cfg.impact_rays)
                            .range(bw_cad::IMPACT_RAYS_MIN as usize..=bw_cad::IMPACT_RAYS_MAX as usize),
                    );
                    ui.label(RichText::new("Miolo:").color(pal.ink_muted).size(11.0));
                    ui.add(
                        egui::DragValue::new(&mut ui_state.tool_cfg.impact_inner_pct)
                            .range(bw_cad::IMPACT_INNER_MIN_PCT..=bw_cad::IMPACT_INNER_MAX_PCT)
                            .suffix("%"),
                    );
                });
                return;
            }
            ToolKind::BSpline => {
                ui.label(RichText::new("B-Spline").color(pal.gold_hover).strong().size(11.0));
                v_divider(ui, &pal);
                ui.label(
                    RichText::new(
                        "Clique: CV · V: ancorar/flutuar · ⌫: remover · Espaço: fechar no 1º CV / adicionar ·                          Enter ou duplo clique: concluir · Botão direito + mover: transladar · Esc: cancelar",
                    )
                    .color(pal.ink_secondary)
                    .size(10.5),
                );
                if !super::primitive_bar::selected_bsplines(app, ui_state).is_empty() {
                    v_divider(ui, &pal);
                    ui.label(
                        RichText::new("Clique no 1º/último CV da curva selecionada para continuá-la")
                            .color(pal.state_preview)
                            .size(10.5),
                    );
                }
                return;
            }
            ToolKind::Bezier | ToolKind::Pen => {
                let is_pen = ui_state.active_tool == ToolKind::Pen;
                ui.label(
                    RichText::new(if is_pen {
                        "Caneta Contínua (Pen)"
                    } else {
                        "Caneta Bézier (B)"
                    })
                    .color(pal.gold_hover)
                    .strong()
                    .size(11.0),
                );
                if is_pen {
                    v_divider(ui, &pal);
                    if icon_text_btn(
                        ui,
                        &pal,
                        StdIcon::NodeAdd,
                        "Auto +/- Nó",
                        ui_state.tool_cfg.pen_auto_add_del,
                        true,
                        "Clicar no segmento insere nó; clicar em nó existente remove",
                    ) {
                        ui_state.tool_cfg.pen_auto_add_del = !ui_state.tool_cfg.pen_auto_add_del;
                    }
                }
                let mut undo_last = false;
                let mut finish_open = false;
                if let crate::ui_state::CanvasInteraction::DrawingBezier {
                    nodes,
                    force_next_cusp,
                    next_symmetric,
                    ..
                } = &mut ui_state.interaction
                {
                    v_divider(ui, &pal);
                    ui.label(
                        RichText::new(format!("Nós: {}", nodes.len()))
                            .monospace()
                            .color(pal.ink_secondary)
                            .size(10.5),
                    );
                    if icon_toggle_btn(
                        ui,
                        &pal,
                        StdIcon::NodeCusp,
                        *force_next_cusp,
                        !nodes.is_empty(),
                        "Nó Cúspide (C) — quebra independência das alças",
                    ) {
                        *force_next_cusp = !*force_next_cusp;
                        if *force_next_cusp {
                            *next_symmetric = false;
                        }
                        if let Some(last) = nodes.last_mut() {
                            last.node_type = if *force_next_cusp {
                                bw_cad::NodeType::Cusp
                            } else {
                                bw_cad::NodeType::Smooth
                            };
                        }
                    }
                    if icon_toggle_btn(
                        ui,
                        &pal,
                        StdIcon::NodeSymmetrical,
                        *next_symmetric && !*force_next_cusp,
                        !nodes.is_empty(),
                        "Nó Simétrico/Suave (S) — alças alinhadas continuamente",
                    ) {
                        *next_symmetric = true;
                        *force_next_cusp = false;
                        if let Some(last) = nodes.last_mut() {
                            last.node_type = bw_cad::NodeType::Symmetrical;
                        }
                    }
                    if !nodes.is_empty()
                        && prop_flat_btn(
                            ui,
                            &pal,
                            "Desfazer Nó",
                            "Remover último nó inserido (Backspace)",
                        )
                    {
                        undo_last = true;
                    }
                    if nodes.len() >= 2
                        && prop_flat_btn(
                            ui,
                            &pal,
                            "Finalizar",
                            "Concluir curva aberta agora (Duplo clique ou Esc)",
                        )
                    {
                        finish_open = true;
                    }
                }
                if undo_last {
                    if let crate::ui_state::CanvasInteraction::DrawingBezier { nodes, .. } =
                        &mut ui_state.interaction
                    {
                        if nodes.len() > 1 {
                            nodes.pop();
                        } else {
                            ui_state.interaction = crate::ui_state::CanvasInteraction::Idle;
                        }
                    }
                } else if finish_open {
                    ui_state.preserve_active_bezier_draft();
                    crate::tools::curves::flush_pending_bezier(app, ui_state);
                    ui_state.paused_bezier_anchor = None;
                } else {
                    v_divider(ui, &pal);
                    ui.label(
                        RichText::new(if is_pen {
                            "Prévia curva ciano · Ctrl: Trava 15° · Clique no nó: Recolher alça"
                        } else {
                            "Clique: Canto · Arraste: Curva (sem prévia elástica) · C/S: Tipo"
                        })
                        .color(pal.ink_secondary)
                        .size(10.5),
                    );
                }
                return;
            }
            ToolKind::Freehand => {
                ui.label(
                    RichText::new("Mão Livre (F5)")
                        .color(pal.gold_hover)
                        .strong()
                        .size(11.0),
                );
                v_divider(ui, &pal);
                prop_input_scope(ui, &pal, |ui| {
                    ui.label(RichText::new("Suavidade:").color(pal.ink_muted).size(11.0));
                    ui.add(
                        egui::DragValue::new(&mut ui_state.tool_cfg.freehand_smooth_mm)
                            .range(0.15..=2.50)
                            .speed(0.05)
                            .fixed_decimals(2)
                            .suffix(" mm"),
                    )
                    .on_hover_text("Tolerância de simplificação e ajuste cúbico (0.15 a 2.50 mm)");
                });
                if icon_text_btn(
                    ui,
                    &pal,
                    StdIcon::PathClose,
                    "Auto-Fechar",
                    ui_state.tool_cfg.freehand_auto_close,
                    true,
                    "Fecha o traçado automaticamente ao terminar próximo ao ponto inicial",
                ) {
                    ui_state.tool_cfg.freehand_auto_close = !ui_state.tool_cfg.freehand_auto_close;
                }
                v_divider(ui, &pal);
                ui.label(
                    RichText::new("Shift+Voltar: Apagar trecho · Tab: Alternar reta")
                        .color(pal.ink_secondary)
                        .size(10.5),
                );
                return;
            }
            ToolKind::Line => {
                ui.label(
                    RichText::new("Linha 2 Pontos (L)")
                        .color(pal.gold_hover)
                        .strong()
                        .size(11.0),
                );
                v_divider(ui, &pal);
                ui.label(
                    RichText::new("Clique ou arraste 2 pontos · Ctrl: Trava ângulo em 15°")
                        .color(pal.ink_secondary)
                        .size(10.5),
                );
                return;
            }
            ToolKind::Text => {
                ui.label(
                    RichText::new("Texto Vetorial (F8)")
                        .color(pal.gold_hover)
                        .strong()
                        .size(11.0),
                );
                v_divider(ui, &pal);
                prop_input_scope(ui, &pal, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.tool_cfg.text_value)
                            .desired_width(120.0),
                    );
                    egui::ComboBox::from_id_salt("sys_font_sel")
                        .selected_text(&ui_state.tool_cfg.text_font)
                        .width(135.0)
                        .height(22.0)
                        .show_ui(ui, |ui| {
                            for font in ui_state.system_fonts.iter().take(40) {
                                ui.selectable_value(
                                    &mut ui_state.tool_cfg.text_font,
                                    font.clone(),
                                    font,
                                );
                            }
                        });
                    ui.add(
                        egui::DragValue::new(&mut ui_state.tool_cfg.text_height_mm)
                            .range(2.0..=300.0)
                            .speed(0.5)
                            .suffix(" mm"),
                    );
                });
                if ui
                    .add_sized(
                        Vec2::new(92.0, 22.0),
                        egui::Button::new(
                            RichText::new("Inserir Texto")
                                .color(pal.gold_on_fill)
                                .strong()
                                .size(11.0),
                        )
                        .fill(pal.gold_primary)
                        .stroke(Stroke::NONE)
                        .corner_radius(5.0),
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
                ui.label(RichText::new("ou clique no canvas").color(pal.ink_muted).size(10.5));
                return;
            }
            ToolKind::SmartDim => {
                let (hr, _) = ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
                draw_bee_hex(ui.painter(), hr.center(), 4.5, pal.state_preview, 1.3);
                ui.label(
                    RichText::new("Cota Inteligente (D)")
                        .color(pal.state_preview)
                        .strong()
                        .size(11.0),
                );
                v_divider(ui, &pal);
                ui.label(
                    RichText::new("Arraste dois pontos p/ criar cota · Duplo clique edita")
                        .color(pal.ink_secondary)
                        .size(10.5),
                );
                v_divider(ui, &pal);
                if prop_flat_btn(ui, &pal, "Variáveis (fx)", "Editar variáveis globais") {
                    open_sketch_modal(ui_state);
                }
                return;
            }
            ToolKind::Measure => {
                ui.label(
                    RichText::new("Medição / Trena (M)")
                        .color(pal.state_ready)
                        .strong()
                        .size(11.0),
                );
                v_divider(ui, &pal);
                if let (Some(p1), Some(p2)) = (ui_state.measure.p1, ui_state.measure.p2) {
                    let dx = (p2.x - p1.x).abs() * factor;
                    let dy = (p2.y - p1.y).abs() * factor;
                    let dist = p1.distance_to(p2) * factor;
                    let ang = (p2.y - p1.y).atan2(p2.x - p1.x).to_degrees();
                    ui.label(
                        RichText::new(format!(
                            "Dist: {dist:.2} {unit_lbl} · ΔX: {dx:.2} · ΔY: {dy:.2} · {ang:.1}°"
                        ))
                        .monospace()
                        .color(pal.gold_hover)
                        .size(11.0),
                    );
                    if prop_flat_btn(ui, &pal, "Limpar", "Limpar medição atual") {
                        ui_state.measure = Default::default();
                    }
                } else {
                    ui.label(
                        RichText::new("Clique em 2 pontos na mesa para medir")
                            .color(pal.ink_muted)
                            .size(10.5),
                    );
                }
                return;
            }
            ToolKind::Simulate => {
                ui.label(
                    RichText::new("Simulador CAM (S)")
                        .color(pal.gold_hover)
                        .strong()
                        .size(11.0),
                );
                v_divider(ui, &pal);
                if icon_text_btn(
                    ui,
                    &pal,
                    if ui_state.sim_playing {
                        StdIcon::PauseBars
                    } else {
                        StdIcon::PlayArrow
                    },
                    if ui_state.sim_playing {
                        "Pausar"
                    } else {
                        "Reproduzir"
                    },
                    ui_state.sim_playing,
                    true,
                    "Reproduzir ou pausar simulação",
                ) {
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

        // 3. No selection: Mesa & Precisão (estilo Corel organizado + inputs uniformes Adwaita)
        if ui_state.selected_ids.is_empty() {
            mini_icon(ui, &pal, StdIcon::BedSize, pal.ink_secondary);
            ui.label(RichText::new("Mesa:").color(pal.ink_secondary).strong().size(11.0));
            let enter_bed = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let mut rw_opt = None;
            let mut rh_opt = None;
            prop_input_scope(ui, &pal, |ui| {
                let rw = ui.add_sized(
                    Vec2::new(64.0, 22.0),
                    egui::TextEdit::singleline(&mut ui_state.bed_w_buf)
                        .font(egui::FontId::monospace(11.0))
                        .align(egui::Align2::LEFT_CENTER),
                );
                ui.label(RichText::new("×").color(pal.ink_muted).size(11.0));
                let rh = ui.add_sized(
                    Vec2::new(64.0, 22.0),
                    egui::TextEdit::singleline(&mut ui_state.bed_h_buf)
                        .font(egui::FontId::monospace(11.0))
                        .align(egui::Align2::LEFT_CENTER),
                );
                ui.label(RichText::new(unit_lbl).color(pal.ink_muted).size(11.0));
                rw_opt = Some(rw);
                rh_opt = Some(rh);
            });
            if let (Some(rw), Some(rh)) = (rw_opt, rh_opt) {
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
            }

            v_divider(ui, &pal);
            ui.label(RichText::new("Unidade:").color(pal.ink_muted).size(11.0));
            prop_input_scope(ui, &pal, |ui| {
                egui::ComboBox::from_id_salt("prop_unit_cb")
                    .selected_text(RichText::new(unit_lbl).size(11.0))
                    .width(50.0)
                    .height(22.0)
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
            });

            v_divider(ui, &pal);
            mini_icon(ui, &pal, StdIcon::NudgeArrows, pal.ink_secondary);
            ui.label(RichText::new("Desloc.:").color(pal.ink_muted).size(11.0));
            let mut disp_nudge = ui_state.tool_cfg.nudge_mm * factor;
            prop_input_scope(ui, &pal, |ui| {
                if ui
                    .add_sized(
                        Vec2::new(66.0, 22.0),
                        egui::DragValue::new(&mut disp_nudge)
                            .range(0.05..=200.0)
                            .speed(0.1)
                            .suffix(format!(" {unit_lbl}")),
                    )
                    .changed()
                {
                    ui_state.tool_cfg.nudge_mm = (disp_nudge / factor).max(0.05);
                }
            });

            v_divider(ui, &pal);
            mini_icon(ui, &pal, StdIcon::Duplicate, pal.ink_secondary);
            ui.label(RichText::new("Duplicar:").color(pal.ink_muted).size(11.0));
            let mut dx = ui_state.tool_cfg.dup_dx_mm * factor;
            let mut dy = ui_state.tool_cfg.dup_dy_mm * factor;
            prop_input_scope(ui, &pal, |ui| {
                if ui
                    .add_sized(
                        Vec2::new(56.0, 22.0),
                        egui::DragValue::new(&mut dx).speed(0.5).suffix(" X"),
                    )
                    .changed()
                {
                    ui_state.tool_cfg.dup_dx_mm = dx / factor;
                }
                if ui
                    .add_sized(
                        Vec2::new(56.0, 22.0),
                        egui::DragValue::new(&mut dy).speed(0.5).suffix(" Y"),
                    )
                    .changed()
                {
                    ui_state.tool_cfg.dup_dy_mm = dy / factor;
                }
            });

            v_divider(ui, &pal);
            mini_icon(ui, &pal, StdIcon::GridToggle, pal.ink_secondary);
            ui.label(RichText::new("Grade:").color(pal.ink_muted).size(11.0));
            prop_input_scope(ui, &pal, |ui| {
                ui.add_sized(
                    Vec2::new(62.0, 22.0),
                    egui::DragValue::new(&mut ui_state.camera.grid_step_mm)
                        .range(5.0..=500.0)
                        .speed(5.0)
                        .suffix(" mm"),
                );
            });

            v_divider(ui, &pal);
            if prop_flat_btn(ui, &pal, "Variáveis (fx)", "Abrir parâmetros e variáveis globais") {
                open_sketch_modal(ui_state);
            }
            return;
        }

        // 4. Active selection properties (uniform height 22px + Corel dividers)
        show_anchor9_widget(ui, &pal, &mut ui_state.anchor9);

        let enter_prop = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let (mut rx_o, mut ry_o, mut rw_o, mut rh_o) = (None, None, None, None);
        prop_input_scope(ui, &pal, |ui| {
            ui.label(RichText::new("X").color(pal.ink_muted).size(11.0));
            rx_o = Some(
                ui.add_sized(
                    Vec2::new(54.0, 22.0),
                    egui::TextEdit::singleline(&mut ui_state.prop_buf.x_str)
                        .font(egui::FontId::monospace(11.0))
                        .align(egui::Align2::LEFT_CENTER),
                ),
            );
            ui.label(RichText::new("Y").color(pal.ink_muted).size(11.0));
            ry_o = Some(
                ui.add_sized(
                    Vec2::new(54.0, 22.0),
                    egui::TextEdit::singleline(&mut ui_state.prop_buf.y_str)
                        .font(egui::FontId::monospace(11.0))
                        .align(egui::Align2::LEFT_CENTER),
                ),
            );
            ui.label(RichText::new("L").color(pal.ink_muted).size(11.0));
            rw_o = Some(
                ui.add_sized(
                    Vec2::new(54.0, 22.0),
                    egui::TextEdit::singleline(&mut ui_state.prop_buf.w_str)
                        .id(egui::Id::unique("prop_bar_w"))
                        .font(egui::FontId::monospace(11.0))
                        .align(egui::Align2::LEFT_CENTER),
                ),
            );
            ui.label(RichText::new("A").color(pal.ink_muted).size(11.0));
            rh_o = Some(
                ui.add_sized(
                    Vec2::new(54.0, 22.0),
                    egui::TextEdit::singleline(&mut ui_state.prop_buf.h_str)
                        .font(egui::FontId::monospace(11.0))
                        .align(egui::Align2::LEFT_CENTER),
                ),
            );
        });
        let (rx, ry, rw, rh) = (
            rx_o.expect("rx"),
            ry_o.expect("ry"),
            rw_o.expect("rw"),
            rh_o.expect("rh"),
        );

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
        if icon_toggle_btn(
            ui,
            &pal,
            if ui_state.prop_buf.lock_aspect {
                StdIcon::LockClosed
            } else {
                StdIcon::LockOpen
            },
            ui_state.prop_buf.lock_aspect,
            true,
            if ui_state.prop_buf.lock_aspect {
                "Proporção L×A travada (clique para destravar)"
            } else {
                "Proporção L×A livre (clique para travar)"
            },
        ) {
            ui_state.prop_buf.lock_aspect = !ui_state.prop_buf.lock_aspect;
        }

        v_divider(ui, &pal);
        ui.label(RichText::new("Âng:").color(pal.ink_muted).size(11.0));
        let mut ra_o = None;
        prop_input_scope(ui, &pal, |ui| {
            ra_o = Some(
                ui.add_sized(
                    Vec2::new(42.0, 22.0),
                    egui::TextEdit::singleline(&mut ui_state.prop_buf.angle_str)
                        .font(egui::FontId::monospace(11.0))
                        .align(egui::Align2::LEFT_CENTER),
                ),
            );
        });
        let ra = ra_o.expect("ra");
        if text_field_committed(enter_prop, &[&ra], &mut ui_state.prop_buf.dirty_angle)
            || icon_btn(ui, &pal, StdIcon::RotateApply, true, "Aplicar Rotação (°)")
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
                    ui_state.prop_buf.angle_str = "0.0".to_string();
                    ui_state.prop_buf.synced_hash = u64::MAX;
                }
            }
        }
        if icon_btn(ui, &pal, StdIcon::MirrorH, true, "Espelhar Horizontal") {
            let _ = app.mirror_selection(bw_app::MirrorReq {
                ids: ui_state.selected_ids.clone(),
                horizontal: true,
            });
        }
        if icon_btn(ui, &pal, StdIcon::MirrorV, true, "Espelhar Vertical") {
            let _ = app.mirror_selection(bw_app::MirrorReq {
                ids: ui_state.selected_ids.clone(),
                horizontal: false,
            });
        }

        // Parâmetros vivos de Elipse/Arco/Setor e Polígono/Estrela (Fase 04).
        super::primitive_bar::show_selection_primitive_section(ui, &pal, app, ui_state);

        // Cantos: arredondamento vivo de TODO canto vivo (retângulo = 4 raios; demais objetos =
        // raio único). "—" para valores/estilos mistos; arrasto contínuo = 1 passo de Undo.
        if ui_state.prop_buf.corner_candidates {
            show_corner_rounding_section(ui, &pal, app, ui_state);
        }

        // Group / Ungroup / Combine / Break / ToCurves (ícones CorelDRAW)
        v_divider(ui, &pal);
        let n_sel = ui_state.selected_ids.len();
        if icon_btn(ui, &pal, StdIcon::Group, n_sel >= 2, "Agrupar Objetos (Ctrl+G)") {
            let _ = app.group_selection(&ui_state.selected_ids);
        }
        if icon_btn(ui, &pal, StdIcon::Ungroup, true, "Desagrupar Objetos (Ctrl+U)") {
            app.ungroup_selection(&ui_state.selected_ids);
        }
        if icon_btn(ui, &pal, StdIcon::Combine, n_sel >= 2, "Combinar Curvas (Ctrl+L)") {
            let _ = app.combine_selection(&ui_state.selected_ids);
        }
        if icon_btn(ui, &pal, StdIcon::BreakApart, n_sel == 1, "Separar Curva (Ctrl+K)") {
            let _ = app.break_apart_selection(ui_state.selected_ids[0]);
        }
        if icon_btn(ui, &pal, StdIcon::ToCurves, true, "Converter em Curvas (Ctrl+Q)") {
            app.convert_to_curves(&ui_state.selected_ids);
        }

        // Quick align + Constraints + Booleans + Kerf + Construction + Layer + fx
        v_divider(ui, &pal);
        if icon_btn(ui, &pal, StdIcon::CenterOnBed, true, "Centralizar na Mesa (P)") {
            let _ = app.align_selection(AlignReq {
                ids: ui_state.selected_ids.clone(),
                op: AlignOpDto::CenterOnBed,
            });
        }
        if n_sel >= 2 {
            mini_icon(ui, &pal, StdIcon::Constraint, pal.state_preview);
            ui.menu_button("Restrições ▾", |ui| {
                for (op, lbl) in [
                    (QuickConstraintOp::Concentric, "Concêntrico"),
                    (QuickConstraintOp::EqualSize, "Igualar Tamanho"),
                    (QuickConstraintOp::Horizontal, "Alinhar Horizontal"),
                    (QuickConstraintOp::Vertical, "Alinhar Vertical"),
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
            if icon_btn(ui, &pal, StdIcon::BoolWeld, true, "Soldar Formas (Weld)") {
                run_boolean_pair(app, ui_state, BooleanOpDto::Weld);
            }
            if icon_btn(ui, &pal, StdIcon::BoolTrim, true, "Aparar Forma (Trim)") {
                run_boolean_pair(app, ui_state, BooleanOpDto::Trim);
            }
        }
        if icon_btn(
            ui,
            &pal,
            StdIcon::KerfExpand,
            true,
            "Expandir Contorno / Kerf (+)",
        ) {
            let _ = app.offset_selection(OffsetReq {
                ids: ui_state.selected_ids.clone(),
                delta_mm: ui_state.tool_cfg.kerf_offset_mm,
            });
        }
        if icon_btn(
            ui,
            &pal,
            StdIcon::KerfContract,
            true,
            "Contrair Contorno / Kerf (−)",
        ) {
            let _ = app.offset_selection(OffsetReq {
                ids: ui_state.selected_ids.clone(),
                delta_mm: -ui_state.tool_cfg.kerf_offset_mm,
            });
        }
        let constr_active = matches!(
            ui_state.prop_buf.construction_state,
            crate::ui_state::PropValue::Uniform(true)
        );
        let constr_tip = match ui_state.prop_buf.construction_state {
            crate::ui_state::PropValue::Uniform(true) => {
                "Geometria de Construção Ativa — não vai ao laser (X)"
            }
            crate::ui_state::PropValue::Uniform(false) => {
                "Marcar como Geometria de Construção (X)"
            }
            crate::ui_state::PropValue::Ambiguous => {
                "Construção mista na seleção — clique para alternar (X)"
            }
        };
        if icon_toggle_btn(
            ui,
            &pal,
            StdIcon::ConstructionToggle,
            constr_active,
            true,
            constr_tip,
        ) {
            app.toggle_construction(&ui_state.selected_ids);
        }

        v_divider(ui, &pal);
        let (layer_swatch, layer_code, layer_tip) = match ui_state.prop_buf.layer_state {
            crate::ui_state::PropValue::Uniform(lid) => app
                .active_tab()
                .doc
                .layers
                .iter()
                .find(|l| l.id == lid)
                .map(|l| {
                    (
                        Some(theme::color_from_hex(&l.color_hex)),
                        format!("C{:02}", l.params.pen_index),
                        format!("Camada ativa da seleção: C{:02} ({})", l.params.pen_index, l.name),
                    )
                })
                .unwrap_or_else(|| (None, format!("L{lid}"), "Camada da seleção".to_string())),
            crate::ui_state::PropValue::Ambiguous => (
                None,
                "Mista".to_string(),
                "Seleção com múltiplas camadas diferentes".to_string(),
            ),
        };
        let layer_pill = egui::Frame::new()
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(0.8, pal.border_hair))
            .corner_radius(5.0)
            .inner_margin(egui::Margin::symmetric(6, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if let Some(c) = layer_swatch {
                        let (sr, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                        ui.painter().rect_filled(sr, 2.5, c);
                    }
                    ui.label(
                        RichText::new(layer_code)
                            .monospace()
                            .color(pal.ink_secondary)
                            .size(10.5),
                    );
                });
            });
        let _ = layer_pill.response.on_hover_text(layer_tip);

        if icon_btn(
            ui,
            &pal,
            StdIcon::VarsFx,
            true,
            "Parâmetros e Variáveis Globais (fx)",
        ) {
            open_sketch_modal(ui_state);
        }
    });
}

fn show_node_edit_props(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
) {
    let (hr, _) = ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
    draw_bee_hex(ui.painter(), hr.center(), 4.5, pal.gold_primary, 1.3);
    ui.label(RichText::new("Nós (F10)").color(pal.gold_hover).strong().size(11.0));
    v_divider(ui, pal);

    let node_sel = ui_state.selected_node;
    let seg_sel = ui_state.selected_seg.or(node_sel);
    let target_ent = node_sel
        .map(|n| n.0)
        .or_else(|| ui_state.selected_ids.first().copied());
    let has_ent = target_ent.is_some();

    let selected_pairs: Vec<(usize, usize)> = if let Some(eid) = target_ent {
        if ui_state.selected_nodes.is_empty() {
            node_sel
                .filter(|&(id, _, _)| id == eid)
                .map(|(_, sp, ni)| vec![(sp, ni)])
                .unwrap_or_default()
        } else {
            ui_state
                .selected_nodes
                .iter()
                .filter(|&&(id, _, _)| id == eid)
                .map(|&(_, sp, ni)| (sp, ni))
                .collect()
        }
    } else {
        Vec::new()
    };

    let active_node_type = node_sel.and_then(|(eid, sp, ni)| {
        app.active_tab()
            .doc
            .entity(eid)
            .and_then(|e| e.path.subpaths.get(sp))
            .and_then(|s| s.nodes.get(ni))
            .map(|n| n.node_type)
    });

    // Adicionar / Excluir Nós
    if icon_btn(
        ui,
        pal,
        StdIcon::NodeAdd,
        seg_sel.is_some(),
        "Adicionar Nó no Ponto Médio do Segmento",
    ) {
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
    if icon_btn(
        ui,
        pal,
        StdIcon::NodeDel,
        !selected_pairs.is_empty(),
        "Excluir Nós Selecionados (Del)",
    ) {
        if let Some(entity_id) = target_ent {
            let _ = app.apply_node_batch(ApplyNodeBatchReq {
                entity_id,
                nodes: selected_pairs.clone(),
                op: NodeBatchOp::DeleteBatch,
            });
            ui_state.selected_nodes.clear();
            ui_state.selected_node = None;
        }
    }

    v_divider(ui, pal);
    // Segmento: Linha / Curva
    if icon_btn(
        ui,
        pal,
        StdIcon::SegLine,
        seg_sel.is_some(),
        "Converter Segmento em Linha Reta",
    ) {
        if let Some((entity_id, subpath_idx, seg_idx)) = seg_sel {
            let _ = app.commit_node_edit(CommitNodeEditReq {
                entity_id,
                edit: NodeEditOp::SegmentToLine { subpath_idx, seg_idx },
            });
        }
    }
    if icon_btn(
        ui,
        pal,
        StdIcon::SegCurve,
        seg_sel.is_some(),
        "Converter Segmento em Curva Bézier",
    ) {
        if let Some((entity_id, subpath_idx, seg_idx)) = seg_sel {
            let _ = app.commit_node_edit(CommitNodeEditReq {
                entity_id,
                edit: NodeEditOp::SegmentToCurve { subpath_idx, seg_idx },
            });
        }
    }

    v_divider(ui, pal);
    // Tipo do Nó: Cúspide / Suave / Simétrico
    for (nt, icon, tip) in [
        (bw_cad::NodeType::Cusp, StdIcon::NodeCusp, "Nó Cúspide (quinas independentes)"),
        (bw_cad::NodeType::Smooth, StdIcon::NodeSmooth, "Nó Suave (tangência alinhada)"),
        (bw_cad::NodeType::Symmetrical, StdIcon::NodeSymmetrical, "Nó Simétrico (alças iguais)"),
    ] {
        if icon_toggle_btn(
            ui,
            pal,
            icon,
            active_node_type == Some(nt),
            node_sel.is_some(),
            tip,
        ) {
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

    v_divider(ui, pal);
    // Contorno / Topologia Laser
    if icon_btn(
        ui,
        pal,
        StdIcon::PathClose,
        has_ent,
        "Fechar Curva / Contorno Aberto",
    ) {
        if let Some(ent_id) = target_ent {
            let _ = app.node_topology_op(NodeTopologyReq {
                entity_id: ent_id,
                subpath_idx: node_sel.map(|n| n.1).unwrap_or(0),
                node_idx: node_sel.map(|n| n.2).unwrap_or(0),
                op: NodeTopologyOp::Close,
            });
        }
    }
    if icon_btn(
        ui,
        pal,
        StdIcon::PathBreak,
        node_sel.is_some(),
        "Quebrar Curva no Nó Selecionado",
    ) {
        if let Some((entity_id, subpath_idx, node_idx)) = node_sel {
            let _ = app.node_topology_op(NodeTopologyReq {
                entity_id,
                subpath_idx,
                node_idx,
                op: NodeTopologyOp::BreakAtNode,
            });
        }
    }
    if icon_btn(
        ui,
        pal,
        StdIcon::PathReverse,
        has_ent,
        "Inverter Direção do Percurso Laser",
    ) {
        if let Some(ent_id) = target_ent {
            let _ = app.node_topology_op(NodeTopologyReq {
                entity_id: ent_id,
                subpath_idx: node_sel.map(|n| n.1).unwrap_or(0),
                node_idx: 0,
                op: NodeTopologyOp::Reverse,
            });
        }
    }
    if icon_btn(
        ui,
        pal,
        StdIcon::PathStartNode,
        node_sel.is_some(),
        "Definir Nó Inicial de Entrada do Laser",
    ) {
        if let Some((entity_id, subpath_idx, node_idx)) = node_sel {
            let _ = app.node_topology_op(NodeTopologyReq {
                entity_id,
                subpath_idx,
                node_idx,
                op: NodeTopologyOp::SetStartNode,
            });
        }
    }

    v_divider(ui, pal);
    // Alinhar e Distribuir Nós em Lote
    let can_align = selected_pairs.len() >= 2;
    let can_dist = selected_pairs.len() >= 3;
    if icon_btn(ui, pal, StdIcon::AlignNodesH, can_align, "Alinhar Nós na Horizontal (Y)") {
        if let Some(entity_id) = target_ent {
            let _ = app.apply_node_batch(ApplyNodeBatchReq {
                entity_id,
                nodes: selected_pairs.clone(),
                op: NodeBatchOp::AlignHorizontal,
            });
        }
    }
    if icon_btn(ui, pal, StdIcon::AlignNodesV, can_align, "Alinhar Nós na Vertical (X)") {
        if let Some(entity_id) = target_ent {
            let _ = app.apply_node_batch(ApplyNodeBatchReq {
                entity_id,
                nodes: selected_pairs.clone(),
                op: NodeBatchOp::AlignVertical,
            });
        }
    }
    if icon_btn(ui, pal, StdIcon::DistributeH, can_dist, "Distribuir Nós Horizontalmente") {
        if let Some(entity_id) = target_ent {
            let _ = app.apply_node_batch(ApplyNodeBatchReq {
                entity_id,
                nodes: selected_pairs.clone(),
                op: NodeBatchOp::DistributeHorizontal,
            });
        }
    }
    if icon_btn(ui, pal, StdIcon::DistributeV, can_dist, "Distribuir Nós Verticalmente") {
        if let Some(entity_id) = target_ent {
            let _ = app.apply_node_batch(ApplyNodeBatchReq {
                entity_id,
                nodes: selected_pairs.clone(),
                op: NodeBatchOp::DistributeVertical,
            });
        }
    }

    v_divider(ui, pal);
    // Espelho Simétrico e Modo Elástico
    let mh_on = matches!(
        ui_state.node_mirror_axis,
        NodeMirrorAxis::Horizontal | NodeMirrorAxis::Both
    );
    let mv_on = matches!(
        ui_state.node_mirror_axis,
        NodeMirrorAxis::Vertical | NodeMirrorAxis::Both
    );
    if icon_toggle_btn(
        ui,
        pal,
        StdIcon::MirrorH,
        mh_on,
        true,
        "Espelhar Nós Horizontalmente (eixo vertical central)",
    ) {
        ui_state.node_mirror_axis = match (mh_on, mv_on) {
            (false, false) => NodeMirrorAxis::Horizontal,
            (false, true) => NodeMirrorAxis::Both,
            (true, false) => NodeMirrorAxis::None,
            (true, true) => NodeMirrorAxis::Vertical,
        };
    }
    if icon_toggle_btn(
        ui,
        pal,
        StdIcon::MirrorV,
        mv_on,
        true,
        "Espelhar Nós Verticalmente (eixo horizontal central)",
    ) {
        ui_state.node_mirror_axis = match (mh_on, mv_on) {
            (false, false) => NodeMirrorAxis::Vertical,
            (true, false) => NodeMirrorAxis::Both,
            (false, true) => NodeMirrorAxis::None,
            (true, true) => NodeMirrorAxis::Horizontal,
        };
    }
    if icon_toggle_btn(
        ui,
        pal,
        StdIcon::ElasticMode,
        ui_state.node_elastic_mode,
        true,
        "Modo Elástico (arrasto suave proporcional nos nós vizinhos)",
    ) {
        ui_state.node_elastic_mode = !ui_state.node_elastic_mode;
    }

    v_divider(ui, pal);
    // Auto-Redução de Nós
    ui.label(RichText::new("Toler.:").color(pal.ink_muted).size(10.5));
    prop_input_scope(ui, pal, |ui| {
        ui.add_sized(
            Vec2::new(56.0, 22.0),
            egui::DragValue::new(&mut ui_state.node_reduce_tol_mm)
                .range(0.02..=5.0)
                .speed(0.05)
                .suffix(" mm"),
        )
        .on_hover_text("Tolerância máxima de suavização ao reduzir nós");
    });
    if icon_text_btn(
        ui,
        pal,
        StdIcon::AutoReduce,
        "Reduzir",
        false,
        has_ent,
        "Reduz nós redundantes preservando arcos e quinas",
    ) {
        if let Some(entity_id) = target_ent {
            let scope = if selected_pairs.len() >= 2 {
                selected_pairs.clone()
            } else {
                Vec::new()
            };
            if let Ok((_, removed)) = app.apply_node_batch(ApplyNodeBatchReq {
                entity_id,
                nodes: scope,
                op: NodeBatchOp::AutoReduce {
                    tol_mm: ui_state.node_reduce_tol_mm,
                },
            }) {
                ui_state.selected_nodes.clear();
                ui_state.selected_node = None;
                ui_state.notify(
                    ToastLevel::Info,
                    format!("Redução automática: {removed} nó(s) removido(s)."),
                );
            }
        }
    }

    // Arredondar cantos no F10: retângulo = estilo dos 4 raios; demais objetos = cantos vivos
    // dos nós selecionados (ou todos) com Fillet/Scallop/Chamfer (1 passo de Undo).
    if let Some(eid) = target_ent {
        show_node_corner_rounding(ui, pal, app, ui_state, eid, &selected_pairs);
    }
}

fn show_node_corner_rounding(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
    eid: u64,
    selected_pairs: &[(usize, usize)],
) {
    let Some(ent) = app.active_tab().doc.entity(eid) else {
        return;
    };
    let is_rect = ent.corner_radii.is_some() || ent.rectangle_meta().is_some();
    let ent_style = ent.corner_style;
    let sharp_total = bw_cad::count_sharp_corners(&ent.path);
    if !is_rect && sharp_total == 0 {
        return;
    }
    v_divider(ui, pal);
    if is_rect {
        for (style, icon, tip) in [
            (CornerStyle::Fillet, StdIcon::CornerFillet, "Cantos Arredondados"),
            (CornerStyle::Scallop, StdIcon::CornerScallop, "Cantos Côncavos (Scallop)"),
            (CornerStyle::Chamfer, StdIcon::CornerChamfer, "Cantos Chanfrados"),
        ] {
            if icon_toggle_btn(ui, pal, icon, ent_style == style, true, tip) {
                let res = app.set_corner_rounding(bw_app::SetCornerRoundingReq {
                    ids: vec![eid],
                    radius_mm: None,
                    style: Some(style),
                    merge_with_previous: false,
                });
                match res {
                    Ok(_) => ui_state.node_corner_style = style,
                    Err(e) => ui_state.notify(ToastLevel::Warn, e),
                }
            }
        }
        return;
    }
    ui.label(RichText::new("Cantos:").color(pal.ink_muted).size(10.5));
    for (style, icon, tip) in [
        (CornerStyle::Fillet, StdIcon::CornerFillet, "Arredondar (Fillet)"),
        (CornerStyle::Scallop, StdIcon::CornerScallop, "Côncavo (Scallop)"),
        (CornerStyle::Chamfer, StdIcon::CornerChamfer, "Chanfrar (Chamfer)"),
    ] {
        if icon_toggle_btn(ui, pal, icon, ui_state.node_corner_style == style, true, tip) {
            ui_state.node_corner_style = style;
        }
    }
    prop_input_scope(ui, pal, |ui| {
        ui.add_sized(
            Vec2::new(60.0, 22.0),
            egui::DragValue::new(&mut ui_state.node_fillet_radius_mm)
                .range(0.01..=500.0)
                .speed(0.1)
                .suffix(" mm"),
        )
        .on_hover_text("Raio do arredondamento dos cantos vivos");
    });
    let scope_label = if selected_pairs.is_empty() {
        format!("Arredondar ({sharp_total})")
    } else {
        format!("Arredondar nós ({})", selected_pairs.len())
    };
    if icon_text_btn(
        ui,
        pal,
        match ui_state.node_corner_style {
            CornerStyle::Fillet => StdIcon::CornerFillet,
            CornerStyle::Scallop => StdIcon::CornerScallop,
            CornerStyle::Chamfer => StdIcon::CornerChamfer,
        },
        &scope_label,
        false,
        true,
        "Arredonda os cantos vivos dos nós selecionados (sem seleção: todos os cantos vivos)",
    ) {
        let res = app.fillet_entity_corners(FilletCornersReq {
            entity_id: eid,
            radius_mm: ui_state.node_fillet_radius_mm,
            nodes: (!selected_pairs.is_empty()).then(|| selected_pairs.to_vec()),
            style: Some(ui_state.node_corner_style),
        });
        match res {
            Ok(_) => {
                ui_state.selected_nodes.clear();
                ui_state.selected_node = None;
                ui_state.selected_seg = None;
            }
            Err(e) => ui_state.notify(ToastLevel::Warn, e),
        }
    }
}

fn show_anchor9_widget(ui: &mut egui::Ui, pal: &BeePalette, anchor9: &mut Anchor9Dto) {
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
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::click());
    ui.painter().rect(
        rect,
        4.0,
        pal.bg_input,
        Stroke::new(1.0, pal.border_hair),
        egui::StrokeKind::Inside,
    );
    for (idx, &a) in order.iter().enumerate() {
        let col = (idx % 3) as f32;
        let row = (idx / 3) as f32;
        let dot_pos = egui::Pos2::new(rect.min.x + 5.0 + col * 6.0, rect.min.y + 5.0 + row * 6.0);
        let dot_r = egui::Rect::from_center_size(dot_pos, Vec2::splat(3.6));
        let c = if *anchor9 == a {
            pal.gold_primary
        } else {
            pal.ink_muted
        };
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

pub fn show_status_bar(ui: &mut egui::Ui, app: &AppState, ui_state: &mut UiState) {
    let pal = theme::from_ui(ui);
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
        ui.label(RichText::new(sel_txt).color(pal.ink_secondary).size(11.0));

        let ptr_txt = match ui_state.pointer_world_mm {
            Some(p) => format!("X: {:.2} · Y: {:.2} {u}", p.x * f, p.y * f),
            None => format!("X: 0.00 · Y: 0.00 {u}"),
        };
        ui.label(RichText::new(ptr_txt).monospace().color(pal.ink_primary).size(11.0));

        if let Some(toast) = ui_state.active_toast() {
            v_divider(ui, &pal);
            let c = match toast.level {
                ToastLevel::Info => pal.state_preview,
                ToastLevel::Success => pal.state_ready,
                ToastLevel::Warn => pal.state_alert,
            };
            ui.label(RichText::new(&toast.message).color(c).size(11.0));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let status_color = match app.machine_status.state {
                bw_app::MachineLifecycleState::Disconnected => pal.gold_hover,
                bw_app::MachineLifecycleState::ConnectedReadOnly => pal.state_ready,
                bw_app::MachineLifecycleState::ArmedConfirmed
                | bw_app::MachineLifecycleState::Executing => pal.state_preview,
                bw_app::MachineLifecycleState::Error => pal.state_alert,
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
                    .color(pal.ink_secondary)
                    .size(11.0),
            );
            ui.label(
                RichText::new(if ui_state.snap.enabled {
                    "Snap: Ativo"
                } else {
                    "Snap: Desligado"
                })
                .color(if ui_state.snap.enabled {
                    pal.state_ready
                } else {
                    pal.ink_muted
                })
                .size(11.0),
            );
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(format!(
                            "Desloc.: {:.2} {u} (Enter)",
                            ui_state.tool_cfg.nudge_mm * f
                        ))
                        .monospace()
                        .color(pal.ink_secondary)
                        .size(10.5),
                    )
                    .fill(pal.bg_elevated)
                    .stroke(if pal.dark {
                        Stroke::NONE
                    } else {
                        Stroke::new(0.8, pal.border_hair)
                    })
                    .corner_radius(5.0)
                    .small(),
                )
                .on_hover_text(
                    "Clique ou pressione Enter no canvas para editar o deslocamento pelas setas",
                )
                .clicked()
            {
                open_quick_nudge_modal(ui_state);
            }
        });
    });
}

pub(crate) fn v_divider(ui: &mut egui::Ui, pal: &BeePalette) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(7.0, 18.0), egui::Sense::hover());
    ui.painter().line_segment(
        [
            egui::Pos2::new(r.center().x, r.min.y + 2.0),
            egui::Pos2::new(r.center().x, r.max.y - 2.0),
        ],
        Stroke::new(1.0, pal.border_hair),
    );
}

fn mini_icon(ui: &mut egui::Ui, pal: &BeePalette, icon: StdIcon, col: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
    draw_std_icon(ui.painter(), r, icon, col, pal);
}

pub(crate) fn prop_input_scope(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.scope(|ui| {
        let s = ui.style_mut();
        s.spacing.interact_size.y = 22.0;
        s.visuals.extreme_bg_color = pal.bg_input;
        s.visuals.widgets.inactive.bg_fill = pal.bg_input;
        s.visuals.widgets.inactive.weak_bg_fill = pal.bg_input;
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border_hair);
        s.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(5);
        s.visuals.widgets.hovered.bg_fill = pal.bg_input;
        s.visuals.widgets.hovered.weak_bg_fill = pal.bg_input;
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.gold_primary);
        s.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(5);
        s.visuals.widgets.active.bg_fill = pal.bg_input;
        s.visuals.widgets.active.bg_stroke = Stroke::new(1.0, pal.gold_primary);
        s.visuals.widgets.active.corner_radius = egui::CornerRadius::same(5);
        add_contents(ui);
    });
}

pub(crate) fn prop_flat_btn(ui: &mut egui::Ui, pal: &BeePalette, label: &str, tip: &str) -> bool {
    let stroke = if pal.dark {
        Stroke::NONE
    } else {
        Stroke::new(0.8, pal.border_hair)
    };
    ui.add(
        egui::Button::new(RichText::new(label).color(pal.ink_primary).size(11.0))
            .fill(pal.bg_elevated)
            .stroke(stroke)
            .corner_radius(5.0)
            .min_size(Vec2::new(24.0, 22.0)),
    )
    .on_hover_text(tip)
    .clicked()
}

fn icon_btn(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    icon: StdIcon,
    enabled: bool,
    tip: &str,
) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::click());
        if resp.hovered() && enabled {
            ui.painter().rect_filled(rect, 5.0, pal.bg_elevated);
        }
        let col = if !enabled {
            pal.ink_muted.gamma_multiply(0.45)
        } else if resp.hovered() {
            pal.gold_hover
        } else {
            pal.ink_primary
        };
        draw_std_icon(ui.painter(), rect, icon, col, pal);
        resp.on_hover_text(tip).clicked()
    })
    .inner
}

pub(crate) fn icon_toggle_btn(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    icon: StdIcon,
    active: bool,
    enabled: bool,
    tip: &str,
) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(24.0, 22.0), egui::Sense::click());
        if active {
            ui.painter().rect_filled(rect, 5.0, pal.gold_tint);
            ui.painter().rect_stroke(
                rect,
                5.0,
                Stroke::new(1.0, pal.gold_primary),
                egui::StrokeKind::Inside,
            );
        } else if resp.hovered() && enabled {
            ui.painter().rect_filled(rect, 5.0, pal.bg_elevated);
        }
        let col = if !enabled {
            pal.ink_muted.gamma_multiply(0.45)
        } else if active || resp.hovered() {
            pal.gold_hover
        } else {
            pal.ink_primary
        };
        draw_std_icon(ui.painter(), rect, icon, col, pal);
        resp.on_hover_text(tip).clicked()
    })
    .inner
}

fn icon_text_btn(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    icon: StdIcon,
    label: &str,
    active: bool,
    enabled: bool,
    tip: &str,
) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        let w = (24.0 + label.chars().count() as f32 * 6.5).ceil();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), egui::Sense::click());
        let fill = if active {
            pal.gold_tint
        } else if resp.hovered() && enabled {
            pal.bg_hover
        } else {
            pal.bg_elevated
        };
        let stroke = if active {
            Stroke::new(1.0, pal.gold_primary)
        } else if !pal.dark {
            Stroke::new(0.8, pal.border_hair)
        } else {
            Stroke::NONE
        };
        ui.painter().rect_filled(rect, 5.0, fill);
        if stroke != Stroke::NONE {
            ui.painter()
                .rect_stroke(rect, 5.0, stroke, egui::StrokeKind::Inside);
        }
        let col = if !enabled {
            pal.ink_muted.gamma_multiply(0.45)
        } else if active {
            pal.gold_hover
        } else {
            pal.ink_primary
        };
        let icon_r = egui::Rect::from_min_size(
            egui::Pos2::new(rect.min.x + 4.0, rect.min.y + 3.0),
            Vec2::splat(16.0),
        );
        draw_std_icon(ui.painter(), icon_r, icon, col, pal);
        ui.painter().text(
            egui::Pos2::new(rect.min.x + 21.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(11.0),
            col,
        );
        resp.on_hover_text(tip).clicked()
    })
    .inner
}

fn bar_toggle_chip(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    icon: StdIcon,
    label: &str,
    value: &mut bool,
    tip: &str,
) {
    let on = *value;
    let fill = if on {
        pal.bg_elevated
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if on && !pal.dark {
        Stroke::new(0.8, pal.border_hair)
    } else {
        Stroke::NONE
    };
    let txt_col = if on { pal.ink_primary } else { pal.ink_muted };
    let icon_col = if on { pal.state_ready } else { pal.ink_muted };
    let w = (24.0 + label.chars().count() as f32 * 6.4).ceil();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), egui::Sense::click());
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 5.0, fill);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 5.0, pal.bg_hover);
    }
    if stroke != Stroke::NONE {
        ui.painter()
            .rect_stroke(rect, 5.0, stroke, egui::StrokeKind::Inside);
    }
    let icon_r = egui::Rect::from_min_size(
        egui::Pos2::new(rect.min.x + 4.0, rect.min.y + 3.0),
        Vec2::splat(16.0),
    );
    draw_std_icon(ui.painter(), icon_r, icon, icon_col, pal);
    ui.painter().text(
        egui::Pos2::new(rect.min.x + 22.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(11.0),
        txt_col,
    );
    if resp.on_hover_text(tip).clicked() {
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

/// Seção "Cantos" da barra de propriedades (Seleção) para qualquer objeto com cantos vivos.
fn show_corner_rounding_section(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
) {
    use super::primitive_bar::{merge_flag, mixed_formatter};
    v_divider(ui, pal);
    ui.label(RichText::new("Cantos:").color(pal.ink_muted).size(11.0));
    let style_state = ui_state.prop_buf.corner_style_state;
    for (style, icon, tip) in [
        (CornerStyle::Fillet, StdIcon::CornerFillet, "Canto Arredondado (Fillet)"),
        (CornerStyle::Scallop, StdIcon::CornerScallop, "Canto Côncavo (Scallop)"),
        (CornerStyle::Chamfer, StdIcon::CornerChamfer, "Canto Chanfrado (Chamfer)"),
    ] {
        let active = style_state == crate::ui_state::PropValue::Uniform(style);
        if icon_toggle_btn(ui, pal, icon, active, true, tip) {
            let res = app.set_corner_rounding(bw_app::SetCornerRoundingReq {
                ids: ui_state.selected_ids.clone(),
                radius_mm: None,
                style: Some(style),
                merge_with_previous: false,
            });
            match res {
                Ok(_) => {
                    ui_state.node_corner_style = style;
                    ui_state.prop_buf.synced_hash = u64::MAX;
                }
                Err(e) => ui_state.notify(ToastLevel::Warn, e),
            }
        }
    }
    let single_rect = ui_state.prop_buf.corner_single_rect;
    if single_rect
        && icon_toggle_btn(
            ui,
            pal,
            if ui_state.prop_buf.lock_corners {
                StdIcon::CornerLock
            } else {
                StdIcon::CornerSplit
            },
            ui_state.prop_buf.lock_corners,
            true,
            if ui_state.prop_buf.lock_corners {
                "Cantos sincronizados (clique para editar 4 cantos independentes)"
            } else {
                "4 cantos independentes (clique para sincronizar)"
            },
        )
    {
        ui_state.prop_buf.lock_corners = !ui_state.prop_buf.lock_corners;
    }
    let mixed = ui_state.prop_buf.corners_ambiguous;
    prop_input_scope(ui, pal, |ui| {
        if ui_state.prop_buf.lock_corners || !single_rect {
            let mut r0 = ui_state.prop_buf.radii4[0];
            let resp = ui
                .add_sized(
                    Vec2::new(60.0, 22.0),
                    egui::DragValue::new(&mut r0)
                        .range(0.0..=500.0)
                        .speed(0.25)
                        .suffix(" mm")
                        .custom_formatter(mixed_formatter(mixed, 2)),
                )
                .on_hover_text(
                    "Raio de todos os cantos vivos (Ctrl+Q / edição de nós fixa o arredondamento)",
                );
            if resp.changed() {
                ui_state.prop_buf.radii4 = [r0; 4];
                ui_state.prop_buf.corners_ambiguous = false;
                let res = app.set_corner_rounding(bw_app::SetCornerRoundingReq {
                    ids: ui_state.selected_ids.clone(),
                    radius_mm: Some(r0),
                    style: None,
                    merge_with_previous: merge_flag(&resp),
                });
                if let Err(e) = res {
                    ui_state.notify(ToastLevel::Warn, e);
                }
            }
        } else {
            for idx in 0..4 {
                let resp = ui.add_sized(
                    Vec2::new(40.0, 22.0),
                    egui::DragValue::new(&mut ui_state.prop_buf.radii4[idx])
                        .range(0.0..=500.0)
                        .speed(0.25),
                );
                if resp.changed() {
                    let res = app.apply_corner_radii_4_live(
                        bw_app::CornerRadii4Req {
                            ids: ui_state.selected_ids.clone(),
                            radii: ui_state.prop_buf.radii4,
                        },
                        merge_flag(&resp),
                    );
                    if let Err(e) = res {
                        ui_state.notify(ToastLevel::Warn, e);
                    }
                }
            }
        }
    });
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

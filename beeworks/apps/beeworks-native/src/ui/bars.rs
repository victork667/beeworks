use crate::theme::{
    BORDER_HAIR, BG_ELEVATED, BG_GRAPHITE, BG_OBSIDIAN, GOLD_PRIMARY, GOLD_TINT, INK_MUTED,
    INK_PRIMARY, INK_SECONDARY, STATE_ALERT, STATE_PREVIEW, STATE_READY,
};
use crate::ui_state::{ActiveModal, DockTab, ToastLevel, ToolKind, UiState};
use bw_app::{
    AlignOpDto, AlignReq, Anchor9Dto, AppState, BooleanOpDto, BooleanReq, CreateTabReq,
    LoadProjectPathReq, OffsetReq, PasteReq, SaveProjectPathReq, SetBoundsReq,
};
use eframe::egui::{self, Color32, RichText, Stroke};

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
            grid_step_mm: 10.0,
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
        ui.label(
            RichText::new("BEEWORKS")
                .strong()
                .color(GOLD_PRIMARY)
                .size(13.0),
        );
        ui.separator();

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
            let can_undo = !app.active_tab().history.can_undo();
            let can_redo = !app.active_tab().history.can_redo();
            if ui
                .add_enabled(!can_undo, egui::Button::new("Desfazer  (Ctrl+Z)"))
                .clicked()
            {
                let _ = app.undo();
                ui.close();
            }
            if ui
                .add_enabled(!can_redo, egui::Button::new("Refazer  (Ctrl+Y)"))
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
                let _ = app.paste_clipboard(PasteReq { dx: 10.0, dy: 10.0 });
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new("Duplicar  (Ctrl+D)"))
                .clicked()
            {
                let _ = app.duplicate_selection(bw_app::DuplicateReq {
                    ids: ui_state.selected_ids.clone(),
                    dx: 10.0,
                    dy: 10.0,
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
                ui.separator();
                for (dop, lbl) in [
                    (bw_app::DistributeOpDto::CentersH, "Distribuir Centros H"),
                    (bw_app::DistributeOpDto::CentersV, "Distribuir Centros V"),
                    (bw_app::DistributeOpDto::SpacingH, "Espaçamento Horizontal"),
                    (bw_app::DistributeOpDto::SpacingV, "Espaçamento Vertical"),
                ] {
                    if ui.add_enabled(has_two, egui::Button::new(lbl)).clicked() {
                        let _ = app.distribute_selection(bw_app::DistributeReq {
                            ids: ui_state.selected_ids.clone(),
                            op: dop,
                            to_bed: false,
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
                if let Err(e) = app.auto_boundary_selection(&ui_state.selected_ids) {
                    ui_state.notify(ToastLevel::Warn, e);
                }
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
            if ui.button("Auto-Corrigir Geometria").clicked() {
                let _ = app.auto_fix_geometry();
                ui_state.notify(ToastLevel::Info, "Geometria verificada e corrigida.");
                ui.close();
            }
        });

        ui.menu_button("Exibir", |ui| {
            if ui.button("Ajustar Mesa à Tela  (F9)").clicked() {
                ui_state.camera.needs_initial_fit = true;
                ui.close();
            }
            ui.checkbox(&mut ui_state.camera.show_grid, "Mostrar Grade");
            ui.checkbox(&mut ui_state.camera.show_rulers, "Mostrar Réguas Métricas");
            ui.checkbox(&mut ui_state.camera.snap_enabled, "Snap Magnético");
        });

        ui.menu_button("Máquina", |ui| {
            if ui.button("Painel Controladora LC-980S").clicked() {
                ui_state.dock_tab = DockTab::Machine;
                ui.close();
            }
            if ui.button("Configurar Conexão COM / UDP...").clicked() {
                ui_state.modal = Some(ActiveModal::MachineSetup);
                ui.close();
            }
        });

        ui.menu_button("Ajuda", |ui| {
            if ui.button("Sobre o BeeWorks Nativo").clicked() {
                ui_state.modal = Some(ActiveModal::About);
                ui.close();
            }
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let status_color = match app.machine_status.state {
                bw_app::MachineLifecycleState::Disconnected => INK_MUTED,
                bw_app::MachineLifecycleState::ConnectedReadOnly => STATE_READY,
                bw_app::MachineLifecycleState::ArmedConfirmed
                | bw_app::MachineLifecycleState::Executing => STATE_PREVIEW,
                bw_app::MachineLifecycleState::Error => STATE_ALERT,
            };
            let ep = app
                .machine_status
                .endpoint
                .as_deref()
                .unwrap_or("Offline");
            let label = format!("● {ep}");
            if ui
                .button(RichText::new(label).color(status_color).size(11.5))
                .clicked()
            {
                ui_state.dock_tab = DockTab::Machine;
            }
        });
    });
}

pub fn show_standard_bar(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if ui.small_button("Novo").clicked() {
            ui_state.modal = Some(ActiveModal::NewDoc {
                name: format!("Projeto {}", app.tabs.len() + 1),
                bed_w: 1300.0,
                bed_h: 900.0,
            });
        }
        if ui.small_button("Abrir").clicked() {
            open_bw_dialog(app, ui_state);
        }
        if ui.small_button("Salvar").clicked() {
            save_bw_dialog(app, ui_state, false);
        }
        if ui.small_button("Importar").clicked() {
            import_file_dialog(app, ui_state);
        }
        if ui.small_button("Exportar").clicked() {
            ui_state.modal = Some(ActiveModal::Export {
                format: "svg".to_string(),
                only_selected: false,
                dpi: 300,
            });
        }
        ui.separator();

        if ui
            .add_enabled(app.active_tab().history.can_undo(), egui::Button::new("↶ Desfazer").small())
            .clicked()
        {
            let _ = app.undo();
        }
        if ui
            .add_enabled(app.active_tab().history.can_redo(), egui::Button::new("↷ Refazer").small())
            .clicked()
        {
            let _ = app.redo();
        }
        ui.separator();

        let has_sel = !ui_state.selected_ids.is_empty();
        if ui.add_enabled(has_sel, egui::Button::new("Duplicar").small()).clicked() {
            let _ = app.duplicate_selection(bw_app::DuplicateReq {
                ids: ui_state.selected_ids.clone(),
                dx: 10.0,
                dy: 10.0,
            });
        }
        if ui.add_enabled(has_sel, egui::Button::new("Centro (P)").small()).clicked() {
            let _ = app.align_selection(AlignReq {
                ids: ui_state.selected_ids.clone(),
                op: AlignOpDto::CenterOnBed,
            });
        }
        if ui.small_button("Fit (F9)").clicked() {
            ui_state.camera.needs_initial_fit = true;
        }

        ui.separator();
        toggle_chip(ui, "Grade", &mut ui_state.camera.show_grid);
        toggle_chip(ui, "Réguas", &mut ui_state.camera.show_rulers);
        toggle_chip(ui, "Snap", &mut ui_state.camera.snap_enabled);

        ui.separator();
        if ui.small_button("Plano CAM").clicked() {
            ui_state.dock_tab = DockTab::Cam;
            let _ = app.run_cam_plan(bw_app::CamRunReq {
                inside_first: true,
                algorithm: bw_cam::SortAlgorithm::TwoOpt,
                auto_start_point: true,
                lead_kind: bw_cam::LeadType::None,
                lead_in_mm: 0.0,
                lead_out_mm: 0.0,
                kerf_mm: ui_state.cam_kerf_mm,
                hourly_rate: app.hourly_rate,
                material_cost_m2: app.material_cost_m2,
                origin_mode: bw_cam::JobOriginMode::TopLeftOfJob,
            });
            ui_state.notify(ToastLevel::Success, "Plano CAM atualizado.");
        }
        let send_btn = egui::Button::new(RichText::new("▶ Controladora").color(BG_OBSIDIAN).strong())
            .fill(GOLD_PRIMARY)
            .small();
        if ui.add(send_btn).clicked() {
            ui_state.dock_tab = DockTab::Machine;
        }
    });
}

pub fn show_doc_tabs(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let tabs_snapshot: Vec<(u64, String, bool)> = app
            .tabs
            .iter()
            .map(|t| (t.id, t.doc.name.clone(), t.dirty))
            .collect();
        let active_id = app.active_tab_id;
        let can_close = tabs_snapshot.len() > 1;

        for (id, name, dirty) in tabs_snapshot {
            let is_active = id == active_id;
            let title = if dirty {
                format!("• {name}")
            } else {
                name
            };
            let fill = if is_active { GOLD_TINT } else { BG_ELEVATED };
            let stroke = if is_active {
                Stroke::new(1.0, GOLD_PRIMARY)
            } else {
                Stroke::new(1.0, BORDER_HAIR)
            };
            egui::Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(3.0)
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let txt_col = if is_active { GOLD_PRIMARY } else { INK_SECONDARY };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(title).color(txt_col).size(11.5))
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
                                    egui::Button::new(RichText::new("×").color(INK_MUTED).size(11.5))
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

        if ui.small_button("+ Aba").clicked() {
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
        ui.label(
            RichText::new(format!("Ferramenta: {}", ui_state.active_tool.label()))
                .color(GOLD_PRIMARY)
                .size(11.5)
                .strong(),
        );
        ui.separator();

        let has_sel = !ui_state.selected_ids.is_empty();
        ui.add_enabled_ui(has_sel, |ui| {
            ui.label(RichText::new("X:").color(INK_MUTED).size(11.5));
            let rx = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.x_str).desired_width(56.0));
            ui.label(RichText::new("Y:").color(INK_MUTED).size(11.5));
            let ry = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.y_str).desired_width(56.0));
            ui.label(RichText::new("L:").color(INK_MUTED).size(11.5));
            let rw = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.w_str).desired_width(56.0));
            ui.label(RichText::new("A:").color(INK_MUTED).size(11.5));
            let rh = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.h_str).desired_width(56.0));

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

            toggle_chip(ui, "Proporção", &mut ui_state.prop_buf.lock_aspect);

            ui.separator();
            ui.label(RichText::new("Rot:").color(INK_MUTED).size(11.5));
            let ra = ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.angle_str).desired_width(42.0));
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
            if ui.small_button("↔ Esp.H").clicked() {
                let _ = app.mirror_selection(bw_app::MirrorReq {
                    ids: ui_state.selected_ids.clone(),
                    horizontal: true,
                });
            }
            if ui.small_button("↕ Esp.V").clicked() {
                let _ = app.mirror_selection(bw_app::MirrorReq {
                    ids: ui_state.selected_ids.clone(),
                    horizontal: false,
                });
            }
            ui.separator();
            ui.label(RichText::new("Raio:").color(INK_MUTED).size(11.5));
            ui.add(egui::TextEdit::singleline(&mut ui_state.prop_buf.radius_str).desired_width(38.0));
            if ui.small_button("Cantos").clicked() {
                if let Ok(rad) = ui_state.prop_buf.radius_str.replace(',', ".").parse::<f64>() {
                    let _ = app.apply_corner_radius(bw_app::CornerRadiusReq {
                        ids: ui_state.selected_ids.clone(),
                        radius_mm: rad.max(0.0),
                    });
                }
            }
        });

        ui.separator();
        match ui_state.active_tool {
            ToolKind::Polygon => {
                ui.label(RichText::new("Lados:").color(INK_MUTED).size(11.5));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.polygon_sides).range(3..=24));
            }
            ToolKind::Star => {
                ui.label(RichText::new("Pontas:").color(INK_MUTED).size(11.5));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.star_points).range(3..=24));
                ui.label(RichText::new("Interno:").color(INK_MUTED).size(11.5));
                ui.add(
                    egui::DragValue::new(&mut ui_state.tool_cfg.star_inner_ratio)
                        .range(0.15..=0.85)
                        .speed(0.02),
                );
            }
            ToolKind::Spiral => {
                ui.label(RichText::new("Voltas:").color(INK_MUTED).size(11.5));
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
                ui.label(RichText::new("Col:").color(INK_MUTED).size(11.5));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.grid_cols).range(1..=30));
                ui.label(RichText::new("Lin:").color(INK_MUTED).size(11.5));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.grid_rows).range(1..=30));
            }
            ToolKind::Impact => {
                ui.label(RichText::new("Raios:").color(INK_MUTED).size(11.5));
                ui.add(egui::DragValue::new(&mut ui_state.tool_cfg.impact_rays).range(6..=72));
            }
            ToolKind::Text => {
                ui.label(RichText::new("Texto:").color(INK_MUTED).size(11.5));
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
                ui.label(RichText::new("Alt:").color(INK_MUTED).size(11.5));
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
                } else {
                    ui.label(
                        RichText::new("Duplo-clique ou clique num nó para editar curvas")
                            .color(INK_SECONDARY)
                            .size(11.5),
                    );
                }
            }
            _ => {
                let doc = &app.active_tab().doc;
                ui.label(
                    RichText::new(format!("Mesa: {:.0}×{:.0} mm", doc.bed_width_mm, doc.bed_height_mm))
                        .color(INK_SECONDARY)
                        .size(11.5),
                );
            }
        }
    });
}

pub fn show_status_bar(ui: &mut egui::Ui, app: &AppState, ui_state: &mut UiState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let ptr_txt = match ui_state.pointer_world_mm {
            Some(p) => format!("X: {:7.2} mm   Y: {:7.2} mm", p.x, p.y),
            None => "X:    --- mm   Y:    --- mm".to_string(),
        };
        ui.label(RichText::new(ptr_txt).monospace().color(INK_PRIMARY).size(11.5));
        ui.separator();

        let sel_count = ui_state.selected_ids.len();
        let total_count = app.active_tab().doc.entities.len();
        ui.label(
            RichText::new(format!("Sel: {sel_count} / {total_count} objetos"))
                .color(INK_SECONDARY)
                .size(11.5),
        );
        ui.separator();
        ui.label(
            RichText::new(format!("Zoom: {:.0}%", ui_state.camera.px_per_mm * 100.0))
                .color(INK_MUTED)
                .size(11.5),
        );

        if let Some(toast) = ui_state.active_toast() {
            ui.separator();
            let c = match toast.level {
                ToastLevel::Info => STATE_PREVIEW,
                ToastLevel::Success => STATE_READY,
                ToastLevel::Warn => STATE_ALERT,
            };
            ui.label(RichText::new(&toast.message).color(c).size(11.5));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("Camada ativa: C{:02}", ui_state.active_pen_index))
                    .color(INK_MUTED)
                    .size(11.0),
            );
            let _ = Color32::TRANSPARENT;
            let _ = BG_GRAPHITE;
        });
    });
}

fn toggle_chip(ui: &mut egui::Ui, label: &str, value: &mut bool) {
    let txt_col = if *value { GOLD_PRIMARY } else { INK_SECONDARY };
    let fill = if *value { GOLD_TINT } else { BG_ELEVATED };
    let stroke = if *value {
        Stroke::new(1.0, GOLD_PRIMARY)
    } else {
        Stroke::new(1.0, BORDER_HAIR)
    };
    if ui
        .add(
            egui::Button::new(RichText::new(label).color(txt_col).size(11.0))
                .fill(fill)
                .stroke(stroke)
                .small(),
        )
        .clicked()
    {
        *value = !*value;
    }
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

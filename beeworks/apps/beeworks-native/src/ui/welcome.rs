use crate::theme::{self, BeePalette};
use crate::ui::bars::open_bw_dialog;
use crate::ui::icons::{draw_std_icon, StdIcon};
use crate::ui_state::{ToastLevel, UiState, WelcomeSection};
use bw_app::{AppState, CreateTabReq, CreateTemplateReq, LoadProjectPathReq};
use eframe::egui::{self, Align, Color32, Layout, RichText, Stroke, Vec2};

const BED_PRESETS: &[(&str, f64, f64)] = &[
    ("Laser 1300 × 900 mm (Padrão)", 1300.0, 900.0),
    ("Laser 900 × 600 mm (Média)", 900.0, 600.0),
    ("Laser 600 × 400 mm (Bancada)", 600.0, 400.0),
    ("Prancha A4 (297 × 210 mm)", 297.0, 210.0),
];

const LASER_TEMPLATES: &[(&str, &str, &str, &str, f64, f64)] = &[
    (
        "box_finger",
        "Caixa Encaixe Dedo (MDF 3 mm)",
        "Base 100×70 mm e laterais pré-alinhadas para montagem por encaixe.",
        "Corte + Marcação",
        600.0,
        400.0,
    ),
    (
        "keychain",
        "Chaveiro Tag 55 × 35 mm",
        "Contorno arredondado R8, furo de argola Ø5.2 mm e texto gravado.",
        "Brinde / Acrílico",
        600.0,
        400.0,
    ),
    (
        "power_matrix",
        "Matriz de Teste (Vel × Potência)",
        "Grade 5×4 com variação automática de velocidade e potência por camada.",
        "Calibração Material",
        600.0,
        400.0,
    ),
    (
        "tech_plate",
        "Placa Técnica 200 × 120 mm",
        "Chapa externa com 4 furos de fixação Ø5 mm e gravação de série.",
        "Peça Técnica",
        900.0,
        600.0,
    ),
];

fn sidebar_action_button(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    icon: StdIcon,
    label: &str,
    primary_gold: bool,
    accent_blue: bool,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), egui::Sense::click());
    let (fill, stroke, txt_col, icon_col) = if primary_gold {
        (
            if resp.hovered() {
                pal.gold_hover
            } else {
                pal.gold_primary
            },
            Stroke::NONE,
            pal.gold_on_fill,
            pal.gold_on_fill,
        )
    } else if accent_blue {
        (
            if resp.hovered() {
                pal.bg_elevated
            } else {
                pal.bg_surface
            },
            Stroke::new(1.0, pal.state_preview),
            pal.state_preview,
            pal.state_preview,
        )
    } else {
        (
            if resp.hovered() {
                pal.bg_elevated
            } else {
                pal.bg_surface
            },
            Stroke::new(0.8, pal.border_hair),
            pal.ink_primary,
            pal.ink_secondary,
        )
    };
    ui.painter().rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
    let icon_r = Rect::from_center_size(
        egui::pos2(rect.min.x + 15.0, rect.center().y),
        Vec2::splat(16.0),
    );
    draw_std_icon(ui.painter(), icon_r, icon, icon_col, pal);
    ui.painter().text(
        egui::pos2(rect.min.x + 30.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(11.5),
        txt_col,
    );
    resp.clicked()
}

use egui::Rect;

pub fn show_welcome(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    let pal = theme::from_ui(ui);
    ui_state.ensure_logo_texture(ui.ctx());
    let recents = app.list_recent_files();
    let tab_count = app.tabs.len();
    let (_, preset_w, preset_h) = BED_PRESETS[ui_state.welcome_bed_preset.min(BED_PRESETS.len() - 1)];

    let avail = ui.available_rect_before_wrap();
    ui.painter().rect_filled(avail, 0.0, pal.bg_obsidian);

    let sidebar_w = 232.0_f32.min((avail.width() * 0.34).max(190.0));
    let main_w = (avail.width() - sidebar_w).max(240.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        // Left navigation sidebar explicitly allocated as top-down vertical column
        ui.allocate_ui_with_layout(
            Vec2::new(sidebar_w, avail.height()),
            Layout::top_down(Align::Min),
            |ui| {
                let side_rect = Rect::from_min_size(avail.min, Vec2::new(sidebar_w, avail.height()));
                ui.painter().rect_filled(side_rect, 0.0, pal.bg_graphite);
                ui.painter().line_segment(
                    [side_rect.right_top(), side_rect.right_bottom()],
                    Stroke::new(1.0, pal.border_hair),
                );

                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(14, 16))
                    .show(ui, |ui| {
                        ui.set_width(sidebar_w - 28.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;

                            // Brand header
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                if let Some(tex) = &ui_state.logo_texture {
                                    ui.image((tex.id(), Vec2::splat(32.0)));
                                }
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(
                                        RichText::new("BeeWorks")
                                            .color(pal.ink_primary)
                                            .strong()
                                            .size(14.5),
                                    );
                                    ui.label(
                                        RichText::new("CAD / CAM LASER SUITE")
                                            .color(pal.ink_muted)
                                            .size(9.0),
                                    );
                                });
                            });

                            ui.add_space(16.0);

                            for (sec, icon, label, count) in [
                                (WelcomeSection::Start, StdIcon::HomeIcon, "Começar", Some(recents.len())),
                                (WelcomeSection::Workspace, StdIcon::TabObjects, "Área de Trabalho", Some(tab_count)),
                                (WelcomeSection::Templates, StdIcon::NewDoc, "Modelos Laser", Some(LASER_TEMPLATES.len())),
                                (WelcomeSection::Shortcuts, StdIcon::TabLaser, "Atalhos & Fluxo", None),
                            ] {
                                let active = ui_state.welcome_section == sec;
                                let row_w = ui.available_width();
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(row_w, 30.0), egui::Sense::click());
                                let fill = if active {
                                    pal.gold_tint
                                } else if resp.hovered() {
                                    pal.bg_elevated
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let stroke = if active {
                                    Stroke::new(1.0, pal.gold_primary)
                                } else {
                                    Stroke::NONE
                                };
                                ui.painter().rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);

                                let icon_r = Rect::from_center_size(
                                    egui::pos2(rect.min.x + 15.0, rect.center().y),
                                    Vec2::splat(16.0),
                                );
                                draw_std_icon(
                                    ui.painter(),
                                    icon_r,
                                    icon,
                                    if active { pal.gold_primary } else { pal.ink_secondary },
                                    &pal,
                                );
                                ui.painter().text(
                                    egui::pos2(rect.min.x + 30.0, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    label,
                                    egui::FontId::proportional(12.0),
                                    if active { pal.ink_primary } else { pal.ink_secondary },
                                );
                                if let Some(n) = count {
                                    let badge_r = Rect::from_center_size(
                                        egui::pos2(rect.max.x - 16.0, rect.center().y),
                                        Vec2::new(22.0, 18.0),
                                    );
                                    ui.painter().rect_filled(badge_r, 9.0, pal.bg_elevated);
                                    ui.painter().text(
                                        badge_r.center(),
                                        egui::Align2::CENTER_CENTER,
                                        n.to_string(),
                                        egui::FontId::monospace(10.0),
                                        if active { pal.gold_hover } else { pal.ink_muted },
                                    );
                                }
                                if resp.clicked() {
                                    ui_state.welcome_section = sec;
                                }
                            }

                            // Spacer pushing actions cleanly to the bottom without overlapping
                            let actions_h = if tab_count > 0 { 156.0 } else { 118.0 };
                            let used_y = ui.cursor().min.y - avail.min.y;
                            let gap = (avail.height() - used_y - actions_h).max(20.0);
                            ui.add_space(gap);

                            ui.spacing_mut().item_spacing.y = 6.0;
                            if sidebar_action_button(
                                ui,
                                &pal,
                                StdIcon::NewDoc,
                                "Novo Documento",
                                true,
                                false,
                            ) {
                                create_blank_doc(app, ui_state, preset_w, preset_h);
                            }
                            if sidebar_action_button(
                                ui,
                                &pal,
                                StdIcon::OpenProject,
                                "Abrir Projeto (.bw)...",
                                false,
                                false,
                            ) {
                                open_bw_dialog(app, ui_state);
                            }
                            if sidebar_action_button(
                                ui,
                                &pal,
                                StdIcon::TabAlign,
                                "Novo com Modelo",
                                false,
                                false,
                            ) {
                                ui_state.welcome_section = WelcomeSection::Templates;
                            }
                            if tab_count > 0 {
                                ui.add_space(4.0);
                                if sidebar_action_button(
                                    ui,
                                    &pal,
                                    StdIcon::FitBed,
                                    "Voltar ao Canvas Ativo",
                                    false,
                                    true,
                                ) {
                                    ui_state.show_welcome = false;
                                }
                            }
                        });
                    });
            },
        );

        // Main right content pane isolated in its own top-down layout
        ui.allocate_ui_with_layout(
            Vec2::new(main_w, avail.height()),
            Layout::top_down(Align::Min),
            |ui| {
                egui::Frame::new()
                    .fill(pal.bg_obsidian)
                    .inner_margin(egui::Margin::symmetric(24, 20))
                    .show(ui, |ui| {
                        ui.set_width((main_w - 48.0).max(200.0));
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 6.0;
                                    match ui_state.welcome_section {
                                        WelcomeSection::Start => {
                                            show_start_section(
                                                ui,
                                                &pal,
                                                app,
                                                ui_state,
                                                &recents,
                                                preset_w,
                                                preset_h,
                                            );
                                        }
                                        WelcomeSection::Workspace => {
                                            show_workspace_section(
                                                ui, &pal, app, ui_state, preset_w, preset_h,
                                            );
                                        }
                                        WelcomeSection::Templates => {
                                            show_templates_section(ui, &pal, app, ui_state);
                                        }
                                        WelcomeSection::Shortcuts => {
                                            show_shortcuts_section(ui, &pal);
                                        }
                                    }
                                });
                            });
                    });
            },
        );
    });
}

fn create_blank_doc(app: &mut AppState, ui_state: &mut UiState, w: f64, h: f64) {
    app.create_tab(CreateTabReq {
        name: None,
        bed_width_mm: Some(w),
        bed_height_mm: Some(h),
    });
    ui_state.bed_w_buf = format!("{w:.1}");
    ui_state.bed_h_buf = format!("{h:.1}");
    ui_state.selected_ids.clear();
    ui_state.show_welcome = false;
    ui_state.camera.needs_initial_fit = true;
}

fn show_start_section(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
    recents: &[bw_app::RecentFileEntry],
    preset_w: f64,
    preset_h: f64,
) {
    ui.label(
        RichText::new("Começar no BeeWorks")
            .color(pal.ink_primary)
            .strong()
            .size(18.0),
    );
    ui.label(
        RichText::new("Crie um projeto do zero, escolha a área útil da máquina laser ou retome seus projetos .bw recentes.")
            .color(pal.ink_muted)
            .size(11.5),
    );
    ui.add_space(10.0);

    egui::Frame::new()
        .fill(pal.bg_surface)
        .stroke(Stroke::new(0.8, pal.border_hair))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new("Mesa padrão:").color(pal.ink_secondary).size(11.5));
                let cur_lbl = BED_PRESETS[ui_state.welcome_bed_preset.min(BED_PRESETS.len() - 1)].0;
                egui::ComboBox::from_id_salt("welcome_bed_preset_cb")
                    .selected_text(cur_lbl)
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for (idx, (lbl, _, _)) in BED_PRESETS.iter().enumerate() {
                            ui.selectable_value(&mut ui_state.welcome_bed_preset, idx, *lbl);
                        }
                    });

                ui.add_space(8.0);
                ui.label(RichText::new("Buscar:").color(pal.ink_secondary).size(11.5));
                ui.add(
                    egui::TextEdit::singleline(&mut ui_state.welcome_search)
                        .desired_width(210.0)
                        .hint_text("Filtrar projetos recentes..."),
                );
            });
        });

    ui.add_space(12.0);

    let q = ui_state.welcome_search.trim().to_lowercase();
    let filtered: Vec<_> = recents
        .iter()
        .filter(|r| q.is_empty() || r.name.to_lowercase().contains(&q) || r.path.to_lowercase().contains(&q))
        .collect();

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(14.0, 14.0);

        // "+ Novo documento" card
        let (card_rect, card_resp) = ui.allocate_exact_size(Vec2::new(186.0, 142.0), egui::Sense::click());
        let bg = if card_resp.hovered() {
            pal.bg_elevated
        } else {
            pal.gold_tint
        };
        ui.painter().rect_filled(card_rect, 8.0, bg);
        let pts = [
            card_rect.left_top(),
            card_rect.right_top(),
            card_rect.right_bottom(),
            card_rect.left_bottom(),
            card_rect.left_top(),
        ];
        for w in pts.windows(2) {
            ui.painter()
                .add(egui::Shape::dashed_line(&[w[0], w[1]], Stroke::new(1.2, pal.gold_primary), 6.0, 4.0));
        }

        let circle_center = egui::Pos2::new(card_rect.center().x, card_rect.center().y - 20.0);
        ui.painter().circle_filled(circle_center, 15.0, pal.gold_primary);
        ui.painter().line_segment(
            [
                egui::pos2(circle_center.x - 6.0, circle_center.y),
                egui::pos2(circle_center.x + 6.0, circle_center.y),
            ],
            Stroke::new(2.0, pal.gold_on_fill),
        );
        ui.painter().line_segment(
            [
                egui::pos2(circle_center.x, circle_center.y - 6.0),
                egui::pos2(circle_center.x, circle_center.y + 6.0),
            ],
            Stroke::new(2.0, pal.gold_on_fill),
        );
        ui.painter().text(
            egui::Pos2::new(card_rect.center().x, card_rect.center().y + 12.0),
            egui::Align2::CENTER_CENTER,
            "Novo Documento",
            egui::FontId::proportional(12.5),
            pal.ink_primary,
        );
        ui.painter().text(
            egui::Pos2::new(card_rect.center().x, card_rect.center().y + 32.0),
            egui::Align2::CENTER_CENTER,
            format!("{preset_w:.0} × {preset_h:.0} mm"),
            egui::FontId::monospace(10.5),
            pal.state_ready,
        );
        if card_resp.clicked() {
            create_blank_doc(app, ui_state, preset_w, preset_h);
        }

        // Recent files cards
        for item in &filtered {
            let mut open_this = false;
            let mut pin_this = false;
            let mut remove_this = false;
            egui::Frame::new()
                .fill(pal.bg_surface)
                .stroke(Stroke::new(
                    1.0,
                    if item.pinned { pal.gold_primary } else { pal.border_hair },
                ))
                .corner_radius(8.0)
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(172.0);
                    ui.set_min_height(118.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&item.name)
                                    .color(pal.ink_primary)
                                    .strong()
                                    .size(12.0),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").on_hover_text("Remover dos recentes").clicked() {
                                    remove_this = true;
                                }
                                let (p_rect, p_resp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
                                if p_resp.hovered() {
                                    ui.painter().rect_filled(p_rect, 4.0, pal.bg_elevated);
                                }
                                draw_std_icon(
                                    ui.painter(),
                                    p_rect,
                                    if item.pinned { StdIcon::PinFilled } else { StdIcon::PinOutline },
                                    if item.pinned { pal.gold_primary } else { pal.ink_muted },
                                    pal,
                                );
                                if p_resp
                                    .on_hover_text(if item.pinned { "Desafixar" } else { "Fixar no topo" })
                                    .clicked()
                                {
                                    pin_this = true;
                                }
                            });
                        });
                        ui.label(
                            RichText::new(format!(
                                "{:.0}×{:.0} mm · {} obj.",
                                item.bed_width_mm, item.bed_height_mm, item.entity_count
                            ))
                            .monospace()
                            .color(pal.state_preview)
                            .size(10.5),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(&item.path)
                                    .color(pal.ink_muted)
                                    .size(9.5),
                            )
                            .truncate(),
                        );
                        ui.add_space(6.0);
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Abrir Projeto").color(pal.ink_primary).size(11.0))
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(0.8, pal.border_hair))
                                    .corner_radius(5.0),
                            )
                            .clicked()
                        {
                            open_this = true;
                        }
                    });
                });
            if pin_this {
                let _ = app.toggle_pin_recent_file(&item.path);
            } else if remove_this {
                let _ = app.remove_recent_file(&item.path);
            } else if open_this {
                match app.load_project_bw_from_path(LoadProjectPathReq {
                    path: item.path.clone(),
                }) {
                    Ok(_) => {
                        ui_state.selected_ids.clear();
                        ui_state.show_welcome = false;
                        ui_state.camera.needs_initial_fit = true;
                    }
                    Err(e) => ui_state.notify(ToastLevel::Warn, e),
                }
            }
        }
    });

    if filtered.is_empty() {
        ui.add_space(16.0);
        let msg = if recents.is_empty() {
            "Nenhum arquivo .bw salvo ainda. Use Salvar (Ctrl+S) ou 'Abrir Projeto (.bw)...' para montar seu histórico."
        } else {
            "Nenhum projeto recente corresponde ao filtro digitado."
        };
        ui.label(RichText::new(msg).color(pal.ink_muted).size(11.5));
    }
}

fn show_workspace_section(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
    preset_w: f64,
    preset_h: f64,
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Área de Trabalho e Abas Abertas")
                    .color(pal.ink_primary)
                    .strong()
                    .size(16.5),
            );
            ui.label(
                RichText::new("Alterne rapidamente entre os documentos abertos nesta sessão ou inicie uma nova aba.")
                    .color(pal.ink_muted)
                    .size(11.5),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Nova Aba em Branco")
                            .color(pal.gold_on_fill)
                            .strong(),
                    )
                    .fill(pal.gold_primary)
                    .corner_radius(6.0),
                )
                .clicked()
            {
                create_blank_doc(app, ui_state, preset_w, preset_h);
            }
        });
    });
    ui.add_space(12.0);

    let tabs: Vec<_> = app
        .tabs
        .iter()
        .map(|t| (t.id, t.doc.name.clone(), t.dirty, t.doc.bed_width_mm, t.doc.bed_height_mm))
        .collect();
    for (id, name, dirty, bw, bh) in tabs {
        let is_act = id == app.active_tab_id;
        egui::Frame::new()
            .fill(pal.bg_surface)
            .stroke(Stroke::new(
                1.0,
                if is_act { pal.gold_primary } else { pal.border_hair },
            ))
            .corner_radius(8.0)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(if dirty { format!("{name} • Alterado") } else { name })
                                .color(pal.ink_primary)
                                .strong()
                                .size(12.5),
                        );
                        ui.label(
                            RichText::new(format!("Aba #{id} · {bw:.0}×{bh:.0} mm"))
                                .monospace()
                                .color(pal.ink_muted)
                                .size(10.5),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Abrir Canvas").color(pal.ink_primary))
                                    .fill(pal.bg_elevated)
                                    .stroke(Stroke::new(0.8, pal.border_hair))
                                    .corner_radius(5.0),
                            )
                            .clicked()
                        {
                            let _ = app.switch_tab(id);
                            ui_state.selected_ids.clear();
                            ui_state.show_welcome = false;
                            ui_state.camera.needs_initial_fit = true;
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }
}

fn show_templates_section(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
) {
    ui.label(
        RichText::new("Modelos Prontos para Corte & Gravação")
            .color(pal.ink_primary)
            .strong()
            .size(16.5),
    );
    ui.label(
        RichText::new("Gere projetos parametrizados com camadas pré-configuradas para corte, gravação e calibração.")
            .color(pal.ink_muted)
            .size(11.5),
    );
    ui.add_space(12.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(14.0, 14.0);
        for &(id, title, desc, badge, w, h) in LASER_TEMPLATES {
            egui::Frame::new()
                .fill(pal.bg_surface)
                .stroke(Stroke::new(1.0, pal.border_hair))
                .corner_radius(8.0)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.set_width(256.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(RichText::new(badge).color(pal.state_ready).size(10.0).strong());
                        ui.label(RichText::new(title).color(pal.ink_primary).strong().size(13.0));
                        ui.label(RichText::new(desc).color(pal.ink_secondary).size(11.0));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{w:.0} × {h:.0} mm"))
                                    .monospace()
                                    .color(pal.ink_muted)
                                    .size(10.5),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Usar Modelo")
                                                .color(pal.gold_on_fill)
                                                .strong(),
                                        )
                                        .fill(pal.gold_primary)
                                        .corner_radius(5.0),
                                    )
                                    .clicked()
                                {
                                    match app.create_template_document(CreateTemplateReq {
                                        template_id: id.to_string(),
                                        bed_width_mm: Some(w),
                                        bed_height_mm: Some(h),
                                    }) {
                                        Ok(_) => {
                                            ui_state.bed_w_buf = format!("{w:.1}");
                                            ui_state.bed_h_buf = format!("{h:.1}");
                                            ui_state.selected_ids.clear();
                                            ui_state.show_welcome = false;
                                            ui_state.camera.needs_initial_fit = true;
                                        }
                                        Err(e) => ui_state.notify(ToastLevel::Warn, e),
                                    }
                                }
                            });
                        });
                    });
                });
        }
    });
}

fn show_shortcuts_section(ui: &mut egui::Ui, pal: &BeePalette) {
    ui.label(
        RichText::new("Fluxo BeeWorks — Atalhos CorelDRAW + LaserSoft")
            .color(pal.ink_primary)
            .strong()
            .size(16.5),
    );
    ui.label(
        RichText::new("Principais atalhos de criação, edição, alinhamento e operação da controladora.")
            .color(pal.ink_muted)
            .size(11.5),
    );
    ui.add_space(12.0);

    for (keys, desc) in [
        ("Ctrl+N / Ctrl+O / Ctrl+S", "Novo Documento / Abrir (.bw) / Salvar (.bw)"),
        ("Ctrl+I / Ctrl+E", "Importar (PWJ/SVG/DXF/PLT/PDF/AI/Img) / Exportar Multi-Formato"),
        ("V / F10 (N) / Z / H", "Seleção / Forma-Nós / Zoom / Mão-Pan"),
        ("B / F5 / L / F6 / F7", "Caneta Bézier / Mão Livre / Linha / Retângulo / Elipse"),
        ("Y / A / G / F8 / D / M", "Polígono / Espiral / Papel Gráf. / Texto / Cota / Medição"),
        ("S / U / F4 / F9 / F1", "Simular CAM / Menu Snap / Enquadrar Mesa / Painel Dir. / Atalhos"),
        ("P / L / R / T / B / C / E", "Centralizar Mesa / Alinhar Esq/Dir/Topo/Base/CentroH/CentroV"),
        ("Ctrl+G / U / L / K / Q / X", "Agrupar / Desagrupar / Combinar / Separar / Curvas / Construção"),
        ("Enter no canvas", "Abrir Deslocamento Rápido (Nudge) para mover seleção ou guia"),
    ] {
        egui::Frame::new()
            .fill(pal.bg_surface)
            .stroke(Stroke::new(0.8, pal.border_hair))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::symmetric(12, 7))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(keys)
                            .monospace()
                            .strong()
                            .color(pal.gold_hover)
                            .size(11.0),
                    );
                    ui.label(RichText::new("—").color(pal.ink_muted).size(11.0));
                    ui.label(
                        RichText::new(desc)
                            .color(pal.ink_secondary)
                            .size(11.0),
                    );
                });
            });
        ui.add_space(4.0);
    }
}

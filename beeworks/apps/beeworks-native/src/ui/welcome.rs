use crate::theme::{self, BeePalette};
use crate::ui::bars::open_bw_dialog;
use crate::ui_state::{ToastLevel, UiState, WelcomeSection};
use bw_app::{AppState, CreateTabReq, CreateTemplateReq, LoadProjectPathReq};
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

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

pub fn show_welcome(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    let pal = theme::from_ui(ui);
    ui_state.ensure_logo_texture(ui.ctx());
    let recents = app.list_recent_files();
    let tab_count = app.tabs.len();
    let (_, preset_w, preset_h) = BED_PRESETS[ui_state.welcome_bed_preset.min(BED_PRESETS.len() - 1)];

    let avail = ui.available_rect_before_wrap();
    ui.painter().rect_filled(avail, 0.0, pal.bg_obsidian);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        // Left navigation sidebar (210 px) matching WelcomeView.tsx
        egui::Frame::new()
            .fill(pal.bg_graphite)
            .stroke(Stroke::new(1.0, pal.border_hair))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(196.0);
                ui.set_min_height((avail.height() - 24.0).max(200.0));

                // Brand header
                ui.horizontal(|ui| {
                    if let Some(tex) = &ui_state.logo_texture {
                        ui.image((tex.id(), Vec2::splat(30.0)));
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new("BeeWorks")
                                .color(pal.ink_primary)
                                .strong()
                                .size(13.5),
                        );
                        ui.label(
                            RichText::new("LASER CAD / CAM SUITE")
                                .color(pal.ink_muted)
                                .size(9.0),
                        );
                    });
                });

                ui.add_space(14.0);
                ui.spacing_mut().item_spacing.y = 4.0;

                for (sec, label, count) in [
                    (WelcomeSection::Start, "Começar", Some(recents.len())),
                    (WelcomeSection::Workspace, "Área de Trabalho", Some(tab_count)),
                    (
                        WelcomeSection::Templates,
                        "Modelos Laser",
                        Some(LASER_TEMPLATES.len()),
                    ),
                    (WelcomeSection::Shortcuts, "Atalhos & Novidades", None),
                ] {
                    let active = ui_state.welcome_section == sec;
                    let fill = if active {
                        pal.gold_tint
                    } else {
                        Color32::TRANSPARENT
                    };
                    let stroke = if active {
                        Stroke::new(1.0, pal.gold_primary)
                    } else {
                        Stroke::NONE
                    };
                    let txt_col = if active {
                        pal.gold_hover
                    } else {
                        pal.ink_secondary
                    };
                    let resp = egui::Frame::new()
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(5.0)
                        .inner_margin(egui::Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(label).color(txt_col).size(11.5));
                                if let Some(n) = count {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(n.to_string())
                                                    .monospace()
                                                    .color(if active {
                                                        pal.gold_hover
                                                    } else {
                                                        pal.ink_muted
                                                    })
                                                    .size(10.5),
                                            );
                                        },
                                    );
                                }
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        ui_state.welcome_section = sec;
                    }
                }

                // Bottom actions anchored cleanly
                ui.add_space((avail.height() - 320.0).max(16.0));

                if ui
                    .add_sized(
                        [ui.available_width(), 28.0],
                        egui::Button::new(
                            RichText::new("+ Novo documento")
                                .color(pal.gold_on_fill)
                                .strong()
                                .size(11.5),
                        )
                        .fill(pal.gold_primary),
                    )
                    .clicked()
                {
                    create_blank_doc(app, ui_state, preset_w, preset_h);
                }

                if ui
                    .add_sized(
                        [ui.available_width(), 26.0],
                        egui::Button::new(
                            RichText::new("Abrir documento...")
                                .color(pal.ink_primary)
                                .size(11.0),
                        )
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0, pal.border_hair)),
                    )
                    .clicked()
                {
                    open_bw_dialog(app, ui_state);
                }

                if ui
                    .add_sized(
                        [ui.available_width(), 26.0],
                        egui::Button::new(
                            RichText::new("Novo baseado em modelo...")
                                .color(pal.ink_primary)
                                .size(11.0),
                        )
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0, pal.border_hair)),
                    )
                    .clicked()
                {
                    ui_state.welcome_section = WelcomeSection::Templates;
                }

                if tab_count > 0 {
                    ui.add_space(4.0);
                    if ui
                        .add_sized(
                            [ui.available_width(), 26.0],
                            egui::Button::new(
                                RichText::new("Voltar ao Canvas Ativo →")
                                    .color(pal.state_preview)
                                    .size(11.0),
                            )
                            .fill(pal.bg_surface)
                            .stroke(Stroke::new(1.0, pal.state_preview)),
                        )
                        .clicked()
                    {
                        ui_state.show_welcome = false;
                    }
                }
            });

        // Right main pane
        egui::Frame::new()
            .fill(pal.bg_obsidian)
            .inner_margin(egui::Margin::same(18))
            .show(ui, |ui| {
                ui.set_min_height((avail.height() - 36.0).max(200.0));
                egui::ScrollArea::vertical().show(ui, |ui| match ui_state.welcome_section {
                    WelcomeSection::Start => {
                        show_start_section(ui, &pal, app, ui_state, &recents, preset_w, preset_h);
                    }
                    WelcomeSection::Workspace => {
                        show_workspace_section(ui, &pal, app, ui_state, preset_w, preset_h);
                    }
                    WelcomeSection::Templates => {
                        show_templates_section(ui, &pal, app, ui_state);
                    }
                    WelcomeSection::Shortcuts => {
                        show_shortcuts_section(ui, &pal);
                    }
                });
            });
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
            .size(17.0),
    );
    ui.label(
        RichText::new("Crie um projeto do zero, escolha a mesa da laser ou retome seus arquivos recentes .bw.")
            .color(pal.ink_muted)
            .size(11.5),
    );
    ui.add_space(10.0);

    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Mesa padrão:").color(pal.ink_secondary).size(11.5));
        let cur_lbl = BED_PRESETS[ui_state.welcome_bed_preset.min(BED_PRESETS.len() - 1)].0;
        egui::ComboBox::from_id_salt("welcome_bed_preset_cb")
            .selected_text(cur_lbl)
            .width(210.0)
            .show_ui(ui, |ui| {
                for (idx, (lbl, _, _)) in BED_PRESETS.iter().enumerate() {
                    ui.selectable_value(&mut ui_state.welcome_bed_preset, idx, *lbl);
                }
            });

        ui.add_space(12.0);
        ui.add(
            egui::TextEdit::singleline(&mut ui_state.welcome_search)
                .desired_width(200.0)
                .hint_text("Filtrar projetos recentes..."),
        );
    });

    ui.add_space(14.0);

    let q = ui_state.welcome_search.trim().to_lowercase();
    let filtered: Vec<_> = recents
        .iter()
        .filter(|r| q.is_empty() || r.name.to_lowercase().contains(&q) || r.path.to_lowercase().contains(&q))
        .collect();

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(12.0, 12.0);

        // "+ Novo documento..." card with dashed-look gold border
        let (card_rect, card_resp) = ui.allocate_exact_size(Vec2::new(172.0, 146.0), egui::Sense::click());
        let bg = if card_resp.hovered() {
            pal.gold_tint.gamma_multiply(if pal.dark { 1.25 } else { 0.9 })
        } else {
            pal.gold_tint
        };
        ui.painter().rect_filled(card_rect, 8.0, bg);
        let dash_col = pal.gold_primary;
        let pts = [
            card_rect.left_top(),
            card_rect.right_top(),
            card_rect.right_bottom(),
            card_rect.left_bottom(),
            card_rect.left_top(),
        ];
        for w in pts.windows(2) {
            ui.painter()
                .add(egui::Shape::dashed_line(&[w[0], w[1]], Stroke::new(1.2, dash_col), 6.0, 4.0));
        }

        let circle_center = egui::Pos2::new(card_rect.center().x, card_rect.center().y - 18.0);
        ui.painter().circle_filled(circle_center, 15.0, pal.gold_primary);
        ui.painter().text(
            circle_center,
            egui::Align2::CENTER_CENTER,
            "+",
            egui::FontId::proportional(19.0),
            pal.gold_on_fill,
        );
        ui.painter().text(
            egui::Pos2::new(card_rect.center().x, card_rect.center().y + 14.0),
            egui::Align2::CENTER_CENTER,
            "Novo documento...",
            egui::FontId::proportional(12.0),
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
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(172.0);
                    ui.set_min_height(126.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&item.name)
                                .color(pal.ink_primary)
                                .strong()
                                .size(12.0),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").on_hover_text("Remover").clicked() {
                                remove_this = true;
                            }
                            if ui
                                .small_button(if item.pinned { "★" } else { "☆" })
                                .on_hover_text(if item.pinned { "Desafixar" } else { "Fixar" })
                                .clicked()
                            {
                                pin_this = true;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!(
                            "{:.0}×{:.0} mm · {} obj.",
                            item.bed_width_mm, item.bed_height_mm, item.entity_count
                        ))
                        .monospace()
                        .color(pal.state_preview)
                        .size(10.5),
                    );
                    ui.label(
                        RichText::new(&item.path)
                            .color(pal.ink_muted)
                            .size(9.5),
                    );
                    ui.add_space(6.0);
                    if ui.small_button("Abrir Projeto →").clicked() {
                        open_this = true;
                    }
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
            "Nenhum arquivo .bw salvo ainda. Use Salvar (Ctrl+S) ou clique em 'Abrir documento...' para começar seu histórico."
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
                    .size(16.0),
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
                        RichText::new("+ Nova Aba em Branco")
                            .color(pal.gold_on_fill)
                            .strong(),
                    )
                    .fill(pal.gold_primary),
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
            .corner_radius(6.0)
            .inner_margin(10)
            .show(ui, |ui| {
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
                        if ui.button("Abrir Canvas →").clicked() {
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
            .size(16.0),
    );
    ui.label(
        RichText::new("Gere projetos parametrizados com camadas pré-configuradas para corte, gravação e calibração.")
            .color(pal.ink_muted)
            .size(11.5),
    );
    ui.add_space(12.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(12.0, 12.0);
        for &(id, title, desc, badge, w, h) in LASER_TEMPLATES {
            egui::Frame::new()
                .fill(pal.bg_surface)
                .stroke(Stroke::new(1.0, pal.border_hair))
                .corner_radius(8.0)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.set_width(250.0);
                    ui.label(RichText::new(badge).color(pal.state_ready).size(10.0).strong());
                    ui.label(RichText::new(title).color(pal.ink_primary).strong().size(13.0));
                    ui.add_space(4.0);
                    ui.label(RichText::new(desc).color(pal.ink_secondary).size(11.0));
                    ui.add_space(8.0);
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
                                    .fill(pal.gold_primary),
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
        }
    });
}

fn show_shortcuts_section(ui: &mut egui::Ui, pal: &BeePalette) {
    ui.label(
        RichText::new("Fluxo BeeWorks — Atalhos CorelDRAW + LaserSoft")
            .color(pal.ink_primary)
            .strong()
            .size(16.0),
    );
    ui.label(
        RichText::new("Principais atalhos de criação, edição, alinhamento e operação da controladora.")
            .color(pal.ink_muted)
            .size(11.5),
    );
    ui.add_space(12.0);

    for line in [
        "Ctrl+N / Ctrl+O / Ctrl+S : Novo Documento / Abrir (.bw) / Salvar (.bw)",
        "Ctrl+I / Ctrl+E : Importar (SVG/DXF/PLT/PDF/AI/Img) / Exportar Multi-Formato",
        "V / F10 (N) / Z / H : Seleção / Forma-Nós / Zoom / Mão-Pan",
        "B / F5 / L / F6 / F7 : Caneta Bézier / Mão Livre / Linha / Retângulo / Elipse",
        "Y / A / G / F8 / D / M : Polígono / Espiral / Papel Gráf. / Texto / Cota / Medição",
        "S / U / F4 / F9 / F1 : Simular CAM / Menu Snap / Enquadrar Mesa / Painel Dir. / Atalhos",
        "P / L / R / T / B / C / E : Centralizar Mesa / Alinhar Esq/Dir/Topo/Base/CentroH/CentroV",
        "Ctrl+G / U / L / K / Q / X : Agrupar / Desagrupar / Combinar / Separar / Curvas / Construção",
        "Enter no canvas : Abrir Deslocamento Rápido (Nudge) para mover com as setas",
    ] {
        egui::Frame::new()
            .fill(pal.bg_surface)
            .stroke(Stroke::new(1.0, pal.border_hair))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(line)
                        .monospace()
                        .color(pal.ink_secondary)
                        .size(11.0),
                );
            });
        ui.add_space(4.0);
    }
}

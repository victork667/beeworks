use crate::theme::{
    BG_ELEVATED, BG_GRAPHITE, BORDER_HAIR, GOLD_PRIMARY, GOLD_TINT, INK_MUTED, INK_PRIMARY,
};
use crate::ui::icons::draw_tool_icon;
use crate::ui_state::{ToolKind, UiState};
use eframe::egui::{self, RichText, Stroke, Vec2};

struct ToolGroup {
    main: ToolKind,
    sub: &'static [ToolKind],
}

const TOOL_GROUPS: &[ToolGroup] = &[
    ToolGroup {
        main: ToolKind::Select,
        sub: &[ToolKind::Select],
    },
    ToolGroup {
        main: ToolKind::NodeEdit,
        sub: &[ToolKind::NodeEdit],
    },
    ToolGroup {
        main: ToolKind::Zoom,
        sub: &[ToolKind::Zoom],
    },
    ToolGroup {
        main: ToolKind::Pan,
        sub: &[ToolKind::Pan],
    },
    // sep 1 after index 3
    ToolGroup {
        main: ToolKind::Bezier,
        sub: &[ToolKind::Bezier],
    },
    ToolGroup {
        main: ToolKind::Freehand,
        sub: &[ToolKind::Freehand],
    },
    ToolGroup {
        main: ToolKind::Line,
        sub: &[ToolKind::Line],
    },
    ToolGroup {
        main: ToolKind::Rect,
        sub: &[ToolKind::Rect, ToolKind::Rect3Pt],
    },
    ToolGroup {
        main: ToolKind::Ellipse,
        sub: &[ToolKind::Ellipse, ToolKind::Ellipse3Pt],
    },
    ToolGroup {
        main: ToolKind::Polygon,
        sub: &[
            ToolKind::Polygon,
            ToolKind::Star,
            ToolKind::Spiral,
            ToolKind::CommonShape,
            ToolKind::Impact,
            ToolKind::GraphPaper,
        ],
    },
    ToolGroup {
        main: ToolKind::Text,
        sub: &[ToolKind::Text, ToolKind::TableGrid],
    },
    ToolGroup {
        main: ToolKind::SmartDim,
        sub: &[ToolKind::SmartDim],
    },
    ToolGroup {
        main: ToolKind::Measure,
        sub: &[ToolKind::Measure],
    },
    // sep 2 after index 12
    ToolGroup {
        main: ToolKind::Simulate,
        sub: &[ToolKind::Simulate],
    },
];

pub fn show_toolbar(ui: &mut egui::Ui, ui_state: &mut UiState) {
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        for (idx, group) in TOOL_GROUPS.iter().enumerate() {
            if idx == 4 || idx == 13 {
                ui.add_space(2.0);
                let line_rect = ui.available_rect_before_wrap();
                ui.painter().line_segment(
                    [
                        egui::Pos2::new(line_rect.min.x + 4.0, line_rect.min.y),
                        egui::Pos2::new(line_rect.max.x - 4.0, line_rect.min.y),
                    ],
                    Stroke::new(1.0, BORDER_HAIR),
                );
                ui.add_space(3.0);
            }

            let active_in_group = group
                .sub
                .iter()
                .copied()
                .find(|t| *t == ui_state.active_tool)
                .unwrap_or(group.main);

            let is_selected = group.sub.contains(&ui_state.active_tool);
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::click());
            let fill = if is_selected {
                GOLD_TINT
            } else if resp.hovered() {
                BG_ELEVATED
            } else {
                BG_GRAPHITE
            };
            let stroke = if is_selected {
                Stroke::new(1.0, GOLD_PRIMARY)
            } else if resp.hovered() {
                Stroke::new(1.0, BORDER_HAIR)
            } else {
                Stroke::NONE
            };
            let icon_col = if is_selected { GOLD_PRIMARY } else { INK_PRIMARY };

            ui.painter()
                .rect(rect, 3.0, fill, stroke, egui::StrokeKind::Inside);
            draw_tool_icon(
                ui.painter(),
                rect,
                active_in_group,
                icon_col,
                group.sub.len() > 1,
            );

            let tip = if group.sub.len() > 1 {
                format!(
                    "{} · Clique no canto ▾ ou botão direito p/ mais",
                    active_in_group.label()
                )
            } else {
                active_in_group.label().to_string()
            };
            let resp = resp.on_hover_text(tip);

            if group.sub.len() > 1 {
                let menu_id = ui.make_persistent_id(format!("tool_flyout_{idx}"));
                let corner_hit = resp
                    .interact_pointer_pos()
                    .map(|p| p.x >= rect.max.x - 9.0 && p.y >= rect.max.y - 9.0)
                    .unwrap_or(false);
                if resp.clicked() && corner_hit {
                    egui::Popup::toggle_id(ui.ctx(), menu_id);
                } else if resp.clicked() {
                    ui_state.active_tool = active_in_group;
                    if active_in_group == ToolKind::Simulate {
                        ui_state.camera.show_cam_overlay = true;
                    }
                    ui_state.show_welcome = false;
                } else if resp.secondary_clicked() {
                    egui::Popup::toggle_id(ui.ctx(), menu_id);
                }

                egui::Popup::from_response(&resp)
                    .id(menu_id)
                    .open_memory(None)
                    .show(|ui| {
                        ui.set_min_width(175.0);
                        ui.label(
                            RichText::new("Sub-ferramentas")
                                .color(INK_MUTED)
                                .size(10.5),
                        );
                        ui.separator();
                        for sub in group.sub {
                            let sub_active = ui_state.active_tool == *sub;
                            if ui
                                .selectable_label(
                                    sub_active,
                                    RichText::new(sub.label()).color(if sub_active {
                                        GOLD_PRIMARY
                                    } else {
                                        INK_PRIMARY
                                    }),
                                )
                                .clicked()
                            {
                                ui_state.active_tool = *sub;
                                ui_state.show_welcome = false;
                                ui.close();
                            }
                        }
                    });
            } else if resp.clicked() {
                ui_state.active_tool = active_in_group;
                if active_in_group == ToolKind::Simulate {
                    ui_state.camera.show_cam_overlay = true;
                }
                ui_state.show_welcome = false;
            }
        }
    });
}

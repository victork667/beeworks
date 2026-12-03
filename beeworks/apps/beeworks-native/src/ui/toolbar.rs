use crate::theme::{BG_ELEVATED, BG_HOVER, BORDER_HAIR, GOLD_PRIMARY, GOLD_TINT, INK_MUTED, INK_PRIMARY};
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
        main: ToolKind::ZoomPan,
        sub: &[ToolKind::ZoomPan],
    },
    ToolGroup {
        main: ToolKind::Line,
        sub: &[ToolKind::Line, ToolKind::Bezier, ToolKind::Freehand],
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
            ToolKind::GraphPaper,
            ToolKind::TableGrid,
            ToolKind::Impact,
        ],
    },
    ToolGroup {
        main: ToolKind::Text,
        sub: &[ToolKind::Text],
    },
    ToolGroup {
        main: ToolKind::SmartDim,
        sub: &[ToolKind::SmartDim, ToolKind::Sketch],
    },
];

pub fn show_toolbar(ui: &mut egui::Ui, ui_state: &mut UiState) {
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for group in TOOL_GROUPS {
            let active_in_group = group
                .sub
                .iter()
                .copied()
                .find(|t| *t == ui_state.active_tool)
                .unwrap_or(group.main);

            let is_selected = group.sub.contains(&ui_state.active_tool);
            let fill = if is_selected { GOLD_TINT } else { BG_ELEVATED };
            let stroke = if is_selected {
                Stroke::new(1.0, GOLD_PRIMARY)
            } else {
                Stroke::new(1.0, BORDER_HAIR)
            };
            let txt_col = if is_selected { GOLD_PRIMARY } else { INK_PRIMARY };

            let btn = egui::Button::new(RichText::new(active_in_group.short_badge()).color(txt_col).size(10.5).strong())
                .min_size(Vec2::new(34.0, 30.0))
                .fill(fill)
                .stroke(stroke);

            let resp = ui.add(btn).on_hover_text(active_in_group.label());
            if resp.clicked() {
                ui_state.active_tool = active_in_group;
            }

            if group.sub.len() > 1 {
                resp.context_menu(|ui| {
                    ui.label(RichText::new("Sub-ferramentas").color(INK_MUTED).size(11.0));
                    ui.separator();
                    for sub in group.sub {
                        let sub_active = ui_state.active_tool == *sub;
                        let bg = if sub_active { GOLD_TINT } else { BG_HOVER };
                        if ui
                            .selectable_label(
                                sub_active,
                                RichText::new(format!("[{}] {}", sub.short_badge(), sub.label()))
                                    .color(if sub_active { GOLD_PRIMARY } else { INK_PRIMARY }),
                            )
                            .clicked()
                        {
                            ui_state.active_tool = *sub;
                            ui.close();
                        }
                        let _ = bg;
                    }
                });
            }
        }
    });
}

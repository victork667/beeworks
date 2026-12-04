use crate::theme;
use crate::ui_state::{ToastLevel, UiState};
use bw_app::{AppState, AssignLayerReq};
use bw_cad::BEEWORKS_DEFAULT_PALETTE;
use eframe::egui::{self, Color32, Stroke, Vec2};

pub fn show_vertical_palette(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    let pal = theme::from_ui(ui);
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.add_space(4.0);
        for sw in BEEWORKS_DEFAULT_PALETTE {
            let color = Color32::from_rgb(sw.rgb.0, sw.rgb.1, sw.rgb.2);
            let is_active = ui_state.active_pen_index == sw.pen_index;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(16.0, 14.0), egui::Sense::click());
            let painter = ui.painter();
            painter.rect_filled(rect, 4.0, color);
            if is_active {
                painter.rect_stroke(
                    rect.expand(1.5),
                    5.0,
                    Stroke::new(1.5, pal.gold_primary),
                    egui::StrokeKind::Outside,
                );
            } else if resp.hovered() {
                painter.rect_stroke(
                    rect.expand(1.0),
                    4.5,
                    Stroke::new(1.0, pal.ink_primary),
                    egui::StrokeKind::Outside,
                );
            } else {
                painter.rect_stroke(
                    rect,
                    4.0,
                    Stroke::new(0.8, pal.border_hair),
                    egui::StrokeKind::Inside,
                );
            }

            let tip = format!("C{:02} · {} ({:?})", sw.pen_index, sw.name, sw.default_mode);
            if resp.on_hover_text(tip).clicked() {
                ui_state.active_pen_index = sw.pen_index;
                if !ui_state.selected_ids.is_empty() {
                    app.assign_layer(AssignLayerReq {
                        ids: ui_state.selected_ids.clone(),
                        pen_index: sw.pen_index,
                    });
                    ui_state.notify(
                        ToastLevel::Info,
                        format!("Seleção atribuída à camada C{:02} ({}).", sw.pen_index, sw.name),
                    );
                }
            }
        }
    });
}

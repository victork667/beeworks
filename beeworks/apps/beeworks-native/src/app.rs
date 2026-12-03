use crate::machine_worker::MachineWorkerHandle;
use crate::theme::{apply_beeworks_theme, BG_GRAPHITE, BG_OBSIDIAN, BORDER_HAIR};
use crate::ui::{bars, canvas, modals, palette, right_dock, toolbar, welcome};
use crate::ui_state::{ActiveModal, ToastLevel, ToolKind, UiState};
use bw_app::{AlignOpDto, AlignReq, AppState, DuplicateReq, PasteReq};
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, Stroke};

pub struct BeeWorksNativeApp {
    pub app: AppState,
    pub ui_state: UiState,
    pub worker: MachineWorkerHandle,
    theme_applied: bool,
}

impl BeeWorksNativeApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            app: AppState::new_demo(),
            ui_state: UiState::default(),
            worker: MachineWorkerHandle::spawn(),
            theme_applied: false,
        }
    }

    fn drain_worker_events(&mut self) {
        for ev in self.worker.poll() {
            match ev.result {
                Ok(payload) => {
                    self.app.machine_status = payload.machine_status;
                    self.app.machine_conn = payload.machine_conn;
                    self.app.machine_backups = payload.machine_backups;
                    self.app.machine_docs = payload.machine_docs;
                    self.app.simulated_regs = payload.simulated_regs;
                    self.app.simulate_mode = payload.simulate_mode;
                    self.ui_state
                        .notify(ToastLevel::Success, format!("{} concluído.", ev.action_label));
                }
                Err(err) => {
                    self.ui_state
                        .notify(ToastLevel::Warn, format!("{}: {err}", ev.action_label));
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        ctx.input_mut(|i| {
            if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Z)) {
                let _ = self.app.undo();
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Y))
                || i.consume_shortcut(&KeyboardShortcut::new(
                    Modifiers::COMMAND | Modifiers::SHIFT,
                    Key::Z,
                ))
            {
                let _ = self.app.redo();
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::C)) {
                let _ = self.app.copy_selection(&self.ui_state.selected_ids);
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::V)) {
                let _ = self.app.paste_clipboard(PasteReq {
                    dx: self.ui_state.tool_cfg.dup_dx_mm,
                    dy: self.ui_state.tool_cfg.dup_dy_mm,
                });
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::D)) {
                let _ = self.app.duplicate_selection(DuplicateReq {
                    ids: self.ui_state.selected_ids.clone(),
                    dx: self.ui_state.tool_cfg.dup_dx_mm,
                    dy: self.ui_state.tool_cfg.dup_dy_mm,
                });
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::A)) {
                self.ui_state.selected_ids = self
                    .app
                    .active_tab()
                    .doc
                    .entities
                    .iter()
                    .filter(|e| e.visible && !e.locked)
                    .map(|e| e.id)
                    .collect();
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::N)) {
                self.ui_state.modal = Some(ActiveModal::NewDoc {
                    name: format!("Projeto {}", self.app.tabs.len() + 1),
                    bed_w: 1300.0,
                    bed_h: 900.0,
                });
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::O)) {
                bars::open_bw_dialog(&mut self.app, &mut self.ui_state);
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::S)) {
                bars::save_bw_dialog(&mut self.app, &mut self.ui_state, false);
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::I)) {
                bars::import_file_dialog(&mut self.app, &mut self.ui_state);
            } else if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                if !self.ui_state.selected_ids.is_empty() {
                    self.app.delete_entities(&self.ui_state.selected_ids);
                    self.ui_state.selected_ids.clear();
                }
            } else if i.key_pressed(Key::P) {
                if !self.ui_state.selected_ids.is_empty() {
                    let _ = self.app.align_selection(AlignReq {
                        ids: self.ui_state.selected_ids.clone(),
                        op: AlignOpDto::CenterOnBed,
                    });
                }
            } else if i.key_pressed(Key::F9) {
                self.ui_state.camera.needs_initial_fit = true;
            } else if i.key_pressed(Key::Escape) {
                self.ui_state.active_tool = ToolKind::Select;
                self.ui_state.modal = None;
            }
        });
    }
}

impl eframe::App for BeeWorksNativeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.theme_applied {
            apply_beeworks_theme(&ctx);
            self.theme_applied = true;
        }

        self.drain_worker_events();
        self.handle_shortcuts(&ctx);

        let bar_frame = egui::Frame::new()
            .fill(BG_GRAPHITE)
            .stroke(Stroke::new(1.0, BORDER_HAIR))
            .inner_margin(egui::Margin::symmetric(8, 3));

        egui::Panel::top("menu_bar")
            .frame(bar_frame)
            .show(ui, |ui| {
                bars::show_menu_bar(&ctx, ui, &mut self.app, &mut self.ui_state);
            });

        egui::Panel::top("standard_bar")
            .frame(bar_frame)
            .show(ui, |ui| {
                bars::show_standard_bar(ui, &mut self.app, &mut self.ui_state);
            });

        egui::Panel::top("property_bar")
            .frame(bar_frame)
            .show(ui, |ui| {
                bars::show_property_bar(ui, &mut self.app, &mut self.ui_state);
            });

        egui::Panel::bottom("status_bar")
            .frame(bar_frame)
            .show(ui, |ui| {
                bars::show_status_bar(ui, &self.app, &mut self.ui_state);
            });

        if self.ui_state.show_welcome {
            welcome::show_welcome(ui, &mut self.app, &mut self.ui_state);
        } else {
            egui::Panel::left("toolbar")
                .exact_size(38.0)
                .frame(
                    egui::Frame::new()
                        .fill(BG_GRAPHITE)
                        .stroke(Stroke::new(1.0, BORDER_HAIR))
                        .inner_margin(egui::Margin::symmetric(4, 6)),
                )
                .show(ui, |ui| {
                    toolbar::show_toolbar(ui, &mut self.ui_state);
                });

            // Vertical palette on the far right edge, matching BeeWorks Desktop
            egui::Panel::right("vertical_palette")
                .exact_size(26.0)
                .frame(
                    egui::Frame::new()
                        .fill(BG_GRAPHITE)
                        .stroke(Stroke::new(1.0, BORDER_HAIR))
                        .inner_margin(egui::Margin::symmetric(3, 4)),
                )
                .show(ui, |ui| {
                    palette::show_vertical_palette(ui, &mut self.app, &mut self.ui_state);
                });

            egui::Panel::right("right_dock")
                .default_size(self.ui_state.dock_width)
                .min_size(296.0)
                .max_size(440.0)
                .resizable(true)
                .frame(
                    egui::Frame::new()
                        .fill(BG_GRAPHITE)
                        .stroke(Stroke::new(1.0, BORDER_HAIR))
                        .inner_margin(egui::Margin::same(6)),
                )
                .show(ui, |ui| {
                    right_dock::show_right_dock(
                        ui,
                        &mut self.app,
                        &mut self.ui_state,
                        &mut self.worker,
                    );
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(BG_OBSIDIAN).inner_margin(0))
                .show(ui, |ui| {
                    egui::Panel::top("doc_tabs")
                        .frame(
                            egui::Frame::new()
                                .fill(BG_GRAPHITE)
                                .stroke(Stroke::new(1.0, BORDER_HAIR))
                                .inner_margin(egui::Margin::symmetric(6, 3)),
                        )
                        .show(ui, |ui| {
                            bars::show_doc_tabs(ui, &mut self.app, &mut self.ui_state);
                        });
                    canvas::show_canvas(ui, &mut self.app, &mut self.ui_state);
                });
        }

        modals::show_modals(&ctx, &mut self.app, &mut self.ui_state);
    }
}

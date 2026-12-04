use crate::machine_worker::MachineWorkerHandle;
use crate::theme::{self, apply_beeworks_theme};
use crate::ui::icons::{draw_std_icon, StdIcon};
use crate::ui::{bars, canvas, modals, palette, right_dock, toolbar, welcome};
use crate::ui_state::{
    ActiveModal, CanvasInteraction, DockTab, SelectionTransformMode, ToastLevel, ToolKind,
    ToolReturnTrigger, UiState,
};
use bw_app::{
    AlignOpDto, AlignReq, AppState, ApplyNodeBatchReq, CreateTabReq, DuplicateReq,
    MoveNodesEditedReq, NodeBatchOp, PasteReq, TransformReq,
};
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};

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
        // Esc always handles closing modals/popovers or cancelling tool
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.ui_state.modal.is_some() {
                self.ui_state.modal = None;
                return;
            }
            if self.ui_state.inline_dim_edit.is_some() {
                self.ui_state.inline_dim_edit = None;
                return;
            }
            if self.ui_state.snap.popup_open {
                self.ui_state.snap.popup_open = false;
                return;
            }
            if !matches!(self.ui_state.interaction, CanvasInteraction::Idle) {
                if matches!(self.ui_state.interaction, CanvasInteraction::DrawingBezier { .. }) {
                    self.ui_state.preserve_active_bezier_draft();
                    crate::tools::curves::flush_pending_bezier(&mut self.app, &mut self.ui_state);
                    self.ui_state.paused_bezier_anchor = None;
                } else {
                    self.ui_state.interaction = CanvasInteraction::Idle;
                }
                return;
            }
            if self.ui_state.pop_tool_return(ToolReturnTrigger::OneShotZoom) {
                return;
            }
            self.ui_state.active_tool = ToolKind::Select;
            self.ui_state.selected_ids.clear();
            self.ui_state.clear_dim_selection();
            self.ui_state.selected_guide_idx = None;
            self.ui_state.selected_nodes.clear();
            self.ui_state.selected_node = None;
            self.ui_state.transform_mode = SelectionTransformMode::Scale;
            self.ui_state.rotate_pivot_mm = None;
            return;
        }

        if ctx.text_edit_focused() || self.ui_state.modal.is_some() {
            return;
        }

        // Corel Spacebar toggle: Pick <-> last drawing/node tool when idle
        if matches!(self.ui_state.interaction, CanvasInteraction::Idle)
            && ctx.input(|i| {
                i.key_pressed(Key::Space) && !i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.shift
            })
        {
            self.ui_state.toggle_space_pick();
            return;
        }

        // Corel Tab / Shift+Tab object cycling in Pick Tool
        if self.ui_state.active_tool == ToolKind::Select
            && matches!(self.ui_state.interaction, CanvasInteraction::Idle)
        {
            let rev = ctx.input_mut(|i| {
                i.consume_shortcut(&KeyboardShortcut::new(Modifiers::SHIFT, Key::Tab))
            });
            let fwd = !rev
                && ctx.input_mut(|i| {
                    i.consume_shortcut(&KeyboardShortcut::new(Modifiers::NONE, Key::Tab))
                });
            if fwd || rev {
                self.cycle_selection(rev);
                return;
            }
        }

        let mut clear_non_text_focus = false;

        ctx.input_mut(|i| {
            let cmd = Modifiers::COMMAND;
            let cmd_shift = Modifiers::COMMAND | Modifiers::SHIFT;

            if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::Z)) {
                let _ = self.app.undo();
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::Y))
                || i.consume_shortcut(&KeyboardShortcut::new(cmd_shift, Key::Z))
            {
                let _ = self.app.redo();
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::C)) {
                let _ = self.app.copy_selection(&self.ui_state.selected_ids);
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::V)) {
                let _ = self.app.paste_clipboard(PasteReq {
                    dx: self.ui_state.tool_cfg.dup_dx_mm,
                    dy: self.ui_state.tool_cfg.dup_dy_mm,
                });
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::D)) {
                let _ = self.app.duplicate_selection(DuplicateReq {
                    ids: self.ui_state.selected_ids.clone(),
                    dx: self.ui_state.tool_cfg.dup_dx_mm,
                    dy: self.ui_state.tool_cfg.dup_dy_mm,
                });
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::A)) {
                if self.ui_state.active_tool == ToolKind::NodeEdit {
                    let target_ent = self
                        .ui_state
                        .selected_node
                        .map(|n| n.0)
                        .or_else(|| self.ui_state.selected_ids.first().copied());
                    if let Some(ent_id) = target_ent {
                        if let Some(ent) = self.app.active_tab().doc.entity(ent_id) {
                            let mut all = Vec::new();
                            for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
                                for n_idx in 0..sp.nodes.len() {
                                    all.push((ent_id, sp_idx, n_idx));
                                }
                            }
                            self.ui_state.selected_node = all.last().copied();
                            self.ui_state.selected_nodes = all;
                        }
                    }
                } else if self.ui_state.active_tool == ToolKind::SmartDim
                    || (!self.ui_state.collect_selected_dim_ids().is_empty()
                        && self.ui_state.selected_ids.is_empty())
                    || (self.app.active_tab().doc.entities.is_empty()
                        && !self.app.active_tab().dimensions.is_empty())
                {
                    let dims = self.app.active_tab().dimensions.clone();
                    self.ui_state.select_all_dims(&dims);
                } else {
                    self.ui_state.selected_ids = self
                        .app
                        .active_tab()
                        .doc
                        .entities
                        .iter()
                        .filter(|e| e.visible && !e.locked)
                        .map(|e| e.id)
                        .collect();
                }
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::N)) {
                self.app.create_tab(CreateTabReq {
                    name: None,
                    bed_width_mm: Some(1300.0),
                    bed_height_mm: Some(900.0),
                });
                self.ui_state.selected_ids.clear();
                self.ui_state.show_welcome = false;
                self.ui_state.camera.needs_initial_fit = true;
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::O)) {
                bars::open_bw_dialog(&mut self.app, &mut self.ui_state);
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd_shift, Key::S)) {
                bars::save_bw_dialog(&mut self.app, &mut self.ui_state, true);
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::S)) {
                bars::save_bw_dialog(&mut self.app, &mut self.ui_state, false);
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::I)) {
                bars::import_file_dialog(&mut self.app, &mut self.ui_state);
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::E)) {
                bars::open_export_modal(&mut self.ui_state, "dxf");
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::G))
                && self.ui_state.selected_ids.len() >= 2
            {
                let _ = self.app.group_selection(&self.ui_state.selected_ids);
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::U))
                && !self.ui_state.selected_ids.is_empty()
            {
                self.app.ungroup_selection(&self.ui_state.selected_ids);
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::L))
                && self.ui_state.selected_ids.len() >= 2
            {
                let _ = self.app.combine_selection(&self.ui_state.selected_ids);
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::K))
                && self.ui_state.selected_ids.len() == 1
            {
                let _ = self.app.break_apart_selection(self.ui_state.selected_ids[0]);
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::Q))
                && !self.ui_state.selected_ids.is_empty()
            {
                self.app.convert_to_curves(&self.ui_state.selected_ids);
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::SHIFT, Key::F2))
                && !self.ui_state.selected_ids.is_empty()
            {
                self.ui_state.zoom_selection_pending = true;
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::SHIFT, Key::F4)) {
                self.ui_state.camera.needs_initial_fit = true;
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::Num1)) {
                self.ui_state.camera.px_per_mm = 1.0;
                self.ui_state.camera.needs_initial_fit = false;
            } else if i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::Num0)) {
                self.ui_state.camera.needs_initial_fit = true;
            } else if let Some((slot, save)) = detect_selection_group_shortcut(i) {
                if save {
                    self.ui_state.save_selection_group(slot);
                } else {
                    let ents = self.app.active_tab().doc.entities.clone();
                    self.ui_state.recall_selection_group(slot, &ents);
                }
            } else if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::NONE, Key::Enter)) {
                if !matches!(self.ui_state.interaction, CanvasInteraction::DrawingBezier { .. })
                    && self.ui_state.inline_dim_edit.is_none()
                    && !self.ui_state.show_welcome
                {
                    clear_non_text_focus = true;
                    bars::open_quick_nudge_modal(&mut self.ui_state);
                }
            } else if (i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace))
                && !matches!(
                    self.ui_state.interaction,
                    CanvasInteraction::DrawingBezier { .. }
                        | CanvasInteraction::DrawingFreehand { .. }
                )
            {
                let mut dim_ids = self.ui_state.collect_selected_dim_ids();
                if dim_ids.is_empty() && self.ui_state.selected_ids.is_empty() {
                    if let Some(hid) = self.ui_state.hovered_dim_id {
                        if self.app.active_tab().dimensions.iter().any(|d| d.id == hid) {
                            dim_ids.push(hid);
                        }
                    }
                }
                if !dim_ids.is_empty() {
                    self.app.delete_canvas_dimensions(&dim_ids);
                    self.ui_state.clear_dim_selection();
                    self.ui_state.hovered_dim_id = None;
                    self.ui_state.inline_dim_edit = None;
                    if self.ui_state.selected_ids.is_empty() {
                        return;
                    }
                }
                if let Some(g_idx) = self
                    .ui_state
                    .selected_guide_idx
                    .or(self.ui_state.hovered_guide_idx)
                {
                    if self.ui_state.selected_ids.is_empty()
                        && g_idx < self.ui_state.camera.guides.len()
                    {
                        self.ui_state.camera.guides.remove(g_idx);
                        self.ui_state.hovered_guide_idx = None;
                        self.ui_state.selected_guide_idx = None;
                        return;
                    }
                }
                if self.ui_state.active_tool == ToolKind::NodeEdit {
                    let mut nodes_to_del = self.ui_state.selected_nodes.clone();
                    if nodes_to_del.is_empty() {
                        if let Some(n) = self.ui_state.selected_node {
                            nodes_to_del.push(n);
                        }
                    }
                    if let Some(&(entity_id, _, _)) = nodes_to_del.first() {
                        let pairs: Vec<(usize, usize)> = nodes_to_del
                            .iter()
                            .filter(|&&(id, _, _)| id == entity_id)
                            .map(|&(_, sp, ni)| (sp, ni))
                            .collect();
                        let _ = self.app.apply_node_batch(ApplyNodeBatchReq {
                            entity_id,
                            nodes: pairs,
                            op: NodeBatchOp::DeleteBatch,
                        });
                        self.ui_state.selected_nodes.clear();
                        self.ui_state.selected_node = None;
                        return;
                    }
                }
                if !self.ui_state.selected_ids.is_empty() {
                    self.app.delete_entities(&self.ui_state.selected_ids);
                    self.ui_state.selected_ids.clear();
                    self.ui_state.transform_mode = SelectionTransformMode::Scale;
                    self.ui_state.rotate_pivot_mm = None;
                }
            } else if i.key_pressed(Key::F1) {
                self.ui_state.modal = Some(ActiveModal::Shortcuts);
            } else if i.key_pressed(Key::F2) {
                self.ui_state
                    .push_tool_return(ToolReturnTrigger::OneShotZoom, ToolKind::Zoom);
            } else if i.key_pressed(Key::F3) {
                self.ui_state.camera.px_per_mm =
                    (self.ui_state.camera.px_per_mm / 1.5).max(0.05);
                self.ui_state.camera.needs_initial_fit = false;
            } else if i.key_pressed(Key::F4) {
                self.ui_state.zoom_objects_pending = true;
            } else if i.key_pressed(Key::F5) {
                self.ui_state.set_active_tool(ToolKind::Freehand);
            } else if i.key_pressed(Key::F6) {
                self.ui_state.set_active_tool(ToolKind::Rect);
            } else if i.key_pressed(Key::F7) {
                self.ui_state.set_active_tool(ToolKind::Ellipse);
            } else if i.key_pressed(Key::F8) {
                self.ui_state.set_active_tool(ToolKind::Text);
            } else if i.key_pressed(Key::F9) {
                self.ui_state.right_dock_collapsed = !self.ui_state.right_dock_collapsed;
            } else if i.key_pressed(Key::F10) {
                self.ui_state.set_active_tool(ToolKind::NodeEdit);
            } else if !i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.command {
                // Arrow keys nudge node(s) or selection
                let mult = if i.modifiers.shift {
                    5.0
                } else if i.modifiers.ctrl {
                    0.1
                } else {
                    1.0
                };
                let step = self.ui_state.tool_cfg.nudge_mm * mult;
                let delta = if i.key_pressed(Key::ArrowLeft) {
                    Some((-step, 0.0))
                } else if i.key_pressed(Key::ArrowRight) {
                    Some((step, 0.0))
                } else if i.key_pressed(Key::ArrowUp) {
                    Some((0.0, -step))
                } else if i.key_pressed(Key::ArrowDown) {
                    Some((0.0, step))
                } else {
                    None
                };
                if let Some((dx, dy)) = delta {
                    if self.ui_state.active_tool == ToolKind::NodeEdit {
                        let nodes_ref: Vec<_> = if !self.ui_state.selected_nodes.is_empty() {
                            self.ui_state.selected_nodes.clone()
                        } else if let Some(n) = self.ui_state.selected_node {
                            vec![n]
                        } else {
                            Vec::new()
                        };
                        if let Some(&(ent_id, _, _)) = nodes_ref.first() {
                            let pairs: Vec<(usize, usize)> = nodes_ref
                                .iter()
                                .filter(|&&(id, _, _)| id == ent_id)
                                .map(|&(_, sp, ni)| (sp, ni))
                                .collect();
                            let _ = self.app.move_nodes_edited(MoveNodesEditedReq {
                                entity_id: ent_id,
                                nodes: pairs,
                                dx,
                                dy,
                                mirror: self.ui_state.node_mirror_axis,
                                elastic: self.ui_state.node_elastic_mode,
                            });
                            return;
                        }
                    }
                    if !self.ui_state.selected_ids.is_empty() {
                        let _ = self.app.transform_selection(TransformReq {
                            ids: self.ui_state.selected_ids.clone(),
                            dx,
                            dy,
                            scale_x: None,
                            scale_y: None,
                            rotate_deg: None,
                            pivot_x: None,
                            pivot_y: None,
                            skew_x_deg: None,
                            skew_y_deg: None,
                        });
                    } else if let Some(g_idx) = self.ui_state.selected_guide_idx {
                        if let Some(g) = self.ui_state.camera.guides.get_mut(g_idx) {
                            g.position_mm += if g.axis == "h" { dy } else { dx };
                        }
                    }
                    return;
                }

                if matches!(self.ui_state.interaction, CanvasInteraction::Idle) {
                    // Alignment keys (CorelDRAW-style)
                    if !self.ui_state.selected_ids.is_empty() && i.key_pressed(Key::P) {
                        let _ = self.app.align_selection(AlignReq {
                            ids: self.ui_state.selected_ids.clone(),
                            op: AlignOpDto::CenterOnBed,
                        });
                        return;
                    }
                    if self.ui_state.selected_ids.len() >= 2 {
                        for (k, op) in [
                            (Key::L, AlignOpDto::Left),
                            (Key::R, AlignOpDto::Right),
                            (Key::T, AlignOpDto::Top),
                            (Key::B, AlignOpDto::Bottom),
                            (Key::C, AlignOpDto::CenterHorizontal),
                            (Key::E, AlignOpDto::CenterVertical),
                        ] {
                            if i.key_pressed(k) {
                                let _ = self.app.align_selection(AlignReq {
                                    ids: self.ui_state.selected_ids.clone(),
                                    op,
                                });
                                return;
                            }
                        }
                    }

                    // Single-letter tool shortcuts
                    if i.key_pressed(Key::U) {
                        self.ui_state.snap.popup_open = !self.ui_state.snap.popup_open;
                    } else if i.key_pressed(Key::X) && !self.ui_state.selected_ids.is_empty() {
                        self.app.toggle_construction(&self.ui_state.selected_ids);
                    } else if i.key_pressed(Key::S) {
                        bars::run_cam_now(&mut self.app, &mut self.ui_state);
                        self.ui_state.active_tool = ToolKind::Simulate;
                        self.ui_state.camera.show_cam_overlay = true;
                        self.ui_state.sim_playing = true;
                    } else {
                        for (k, t) in [
                            (Key::V, ToolKind::Select),
                            (Key::N, ToolKind::NodeEdit),
                            (Key::Z, ToolKind::Zoom),
                            (Key::H, ToolKind::Pan),
                            (Key::B, ToolKind::Bezier),
                            (Key::F, ToolKind::Freehand),
                            (Key::L, ToolKind::Line),
                            (Key::R, ToolKind::Rect),
                            (Key::O, ToolKind::Ellipse),
                            (Key::E, ToolKind::Ellipse),
                            (Key::Y, ToolKind::Polygon),
                            (Key::A, ToolKind::Spiral),
                            (Key::G, ToolKind::GraphPaper),
                            (Key::T, ToolKind::Text),
                            (Key::D, ToolKind::SmartDim),
                            (Key::M, ToolKind::Measure),
                        ] {
                            if i.key_pressed(k) {
                                self.ui_state.set_active_tool(t);
                                break;
                            }
                        }
                    }
                }
            }
        });

        if clear_non_text_focus {
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
    }

    fn cycle_selection(&mut self, reverse: bool) {
        let doc = &self.app.active_tab().doc;
        let candidates: Vec<u64> = doc
            .entities
            .iter()
            .filter(|e| e.visible && !e.locked)
            .map(|e| e.id)
            .collect();
        if candidates.is_empty() {
            return;
        }
        let next_anchor = match self.ui_state.selected_ids.first() {
            None => {
                if reverse {
                    *candidates.last().unwrap_or(&candidates[0])
                } else {
                    candidates[0]
                }
            }
            Some(cur_id) => {
                let mut pos = candidates.iter().position(|id| id == cur_id).unwrap_or(0);
                let step = if reverse {
                    candidates.len() - 1
                } else {
                    1
                };
                // Skip remaining siblings of current group so Tab jumps to next logical object/group
                let cur_gid = doc
                    .entities
                    .iter()
                    .find(|e| e.id == *cur_id)
                    .and_then(|e| e.group_id);
                for _ in 0..candidates.len() {
                    pos = (pos + step) % candidates.len();
                    let cand_id = candidates[pos];
                    let cand_gid = doc
                        .entities
                        .iter()
                        .find(|e| e.id == cand_id)
                        .and_then(|e| e.group_id);
                    if cur_gid.is_none() || cur_gid != cand_gid {
                        break;
                    }
                }
                candidates[pos]
            }
        };
        self.ui_state.selected_ids = crate::tools::expand_group_selection(doc, next_anchor, false);
        self.ui_state.transform_mode = SelectionTransformMode::Scale;
        self.ui_state.rotate_pivot_mm = None;
    }
}

fn detect_selection_group_shortcut(i: &mut egui::InputState) -> Option<(usize, bool)> {
    const KEYS: [(Key, usize); 10] = [
        (Key::Num0, 0),
        (Key::Num1, 1),
        (Key::Num2, 2),
        (Key::Num3, 3),
        (Key::Num4, 4),
        (Key::Num5, 5),
        (Key::Num6, 6),
        (Key::Num7, 7),
        (Key::Num8, 8),
        (Key::Num9, 9),
    ];
    for (k, slot) in KEYS {
        if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, k)) {
            return Some((slot, true));
        }
        if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::ALT, k)) {
            return Some((slot, false));
        }
    }
    None
}

impl eframe::App for BeeWorksNativeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.theme_applied || ctx.global_style().visuals.dark_mode != self.ui_state.dark_theme
        {
            apply_beeworks_theme(&ctx, self.ui_state.dark_theme);
            self.theme_applied = true;
        }
        let pal = theme::palette(self.ui_state.dark_theme);

        self.drain_worker_events();
        if !matches!(self.ui_state.active_tool, ToolKind::Bezier | ToolKind::Pen)
            && matches!(self.ui_state.interaction, CanvasInteraction::DrawingBezier { .. })
        {
            self.ui_state.preserve_active_bezier_draft();
        }
        crate::tools::curves::flush_pending_bezier(&mut self.app, &mut self.ui_state);
        self.handle_shortcuts(&ctx);

        let bar_frame = egui::Frame::new()
            .fill(pal.bg_graphite)
            .inner_margin(egui::Margin::symmetric(10, 4));

        egui::Panel::top("menu_bar")
            .frame(bar_frame)
            .show_separator_line(false)
            .show(ui, |ui| {
                bars::show_menu_bar(&ctx, ui, &mut self.app, &mut self.ui_state);
            });

        egui::Panel::top("standard_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_graphite)
                    .inner_margin(egui::Margin::symmetric(10, 3)),
            )
            .show_separator_line(!pal.dark)
            .show(ui, |ui| {
                bars::show_standard_bar(ui, &mut self.app, &mut self.ui_state);
            });

        egui::Panel::top("property_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_surface)
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(ui, |ui| {
                bars::show_property_bar(ui, &mut self.app, &mut self.ui_state);
            });

        egui::Panel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_graphite)
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(ui, |ui| {
                bars::show_status_bar(ui, &self.app, &mut self.ui_state);
            });

        // Keep Toolbar, Palette, and RightDock always visible
        egui::Panel::left("toolbar")
            .exact_size(42.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_graphite)
                    .inner_margin(egui::Margin::symmetric(5, 8)),
            )
            .show(ui, |ui| {
                toolbar::show_toolbar(ui, &mut self.ui_state);
            });

        egui::Panel::right("vertical_palette")
            .exact_size(26.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_graphite)
                    .inner_margin(egui::Margin::symmetric(4, 5)),
            )
            .show_separator_line(false)
            .show(ui, |ui| {
                palette::show_vertical_palette(ui, &mut self.app, &mut self.ui_state);
            });

        if self.ui_state.right_dock_collapsed {
            egui::Panel::right("right_dock_collapsed")
                .exact_size(34.0)
                .frame(
                    egui::Frame::new()
                        .fill(pal.bg_graphite)
                        .stroke(egui::Stroke::new(0.8, pal.border_hair))
                        .inner_margin(egui::Margin::symmetric(3, 6)),
                )
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        let (exp_r, exp_resp) =
                            ui.allocate_exact_size(egui::Vec2::new(26.0, 24.0), egui::Sense::click());
                        ui.painter().rect(
                            exp_r,
                            5.0,
                            if exp_resp.hovered() {
                                pal.bg_elevated
                            } else {
                                pal.bg_surface
                            },
                            if pal.dark {
                                egui::Stroke::NONE
                            } else {
                                egui::Stroke::new(0.8, pal.border_hair)
                            },
                            egui::StrokeKind::Inside,
                        );
                        draw_std_icon(
                            ui.painter(),
                            exp_r,
                            StdIcon::DockExpand,
                            if exp_resp.hovered() {
                                pal.gold_hover
                            } else {
                                pal.ink_primary
                            },
                            &pal,
                        );
                        if exp_resp
                            .on_hover_text("Expandir painel lateral (F9)")
                            .clicked()
                        {
                            self.ui_state.right_dock_collapsed = false;
                        }

                        ui.add_space(4.0);
                        for (tab, icon, label) in [
                            (DockTab::Laser, StdIcon::TabLaser, "Laser"),
                            (DockTab::Objects, StdIcon::TabObjects, "Objetos"),
                            (DockTab::Align, StdIcon::TabAlign, "Alinhar"),
                        ] {
                            let is_active = self.ui_state.dock_tab == tab;
                            let galley = ui.painter().layout_no_wrap(
                                label.to_string(),
                                egui::FontId::proportional(11.0),
                                if is_active { pal.gold_hover } else { pal.ink_secondary },
                            );
                            let tab_h = (28.0 + galley.size().x + 10.0).max(76.0);
                            let (tab_r, tab_resp) = ui.allocate_exact_size(
                                egui::Vec2::new(26.0, tab_h),
                                egui::Sense::click(),
                            );
                            let bg = if is_active {
                                pal.bg_surface
                            } else if tab_resp.hovered() {
                                pal.bg_elevated
                            } else {
                                egui::Color32::TRANSPARENT
                            };
                            ui.painter().rect(
                                tab_r,
                                5.0,
                                bg,
                                if is_active && !pal.dark {
                                    egui::Stroke::new(0.8, pal.border_hair)
                                } else {
                                    egui::Stroke::NONE
                                },
                                egui::StrokeKind::Inside,
                            );
                            if is_active {
                                let bar = egui::Rect::from_min_max(
                                    egui::pos2(tab_r.max.x - 2.5, tab_r.min.y + 4.0),
                                    egui::pos2(tab_r.max.x, tab_r.max.y - 4.0),
                                );
                                ui.painter().rect_filled(bar, 1.0, pal.gold_primary);
                            }
                            let icon_r = egui::Rect::from_center_size(
                                egui::pos2(tab_r.center().x, tab_r.min.y + 13.0),
                                egui::Vec2::splat(18.0),
                            );
                            draw_std_icon(
                                ui.painter(),
                                icon_r,
                                icon,
                                if is_active || tab_resp.hovered() {
                                    pal.gold_primary
                                } else {
                                    pal.ink_secondary
                                },
                                &pal,
                            );
                            // CorelDRAW-style rotated vertical tab label (reads top-to-bottom)
                            let text_pos = egui::pos2(
                                tab_r.center().x + galley.size().y * 0.5,
                                tab_r.min.y + 26.0,
                            );
                            let txt_col = if is_active {
                                pal.gold_hover
                            } else if tab_resp.hovered() {
                                pal.ink_primary
                            } else {
                                pal.ink_secondary
                            };
                            ui.painter().add(egui::epaint::TextShape {
                                pos: text_pos,
                                galley,
                                underline: egui::Stroke::NONE,
                                fallback_color: txt_col,
                                override_text_color: Some(txt_col),
                                opacity_factor: 1.0,
                                angle: std::f32::consts::FRAC_PI_2,
                            });
                            if tab_resp
                                .on_hover_text(format!("Abrir aba {label}"))
                                .clicked()
                            {
                                self.ui_state.dock_tab = tab;
                                self.ui_state.right_dock_collapsed = false;
                            }
                        }
                    });
                });
        } else {
            egui::Panel::right("right_dock")
                .default_size(self.ui_state.dock_width)
                .min_size(252.0)
                .max_size(340.0)
                .resizable(true)
                .frame(
                    egui::Frame::new()
                        .fill(pal.bg_graphite)
                        .inner_margin(egui::Margin::symmetric(7, 6)),
                )
                .show(ui, |ui| {
                    right_dock::show_right_dock(
                        ui,
                        &mut self.app,
                        &mut self.ui_state,
                        &mut self.worker,
                    );
                });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.bg_obsidian).inner_margin(0))
            .show(ui, |ui| {
                egui::Panel::top("doc_tabs")
                    .frame(
                        egui::Frame::new()
                            .fill(pal.bg_graphite)
                            .inner_margin(egui::Margin::symmetric(8, 4)),
                    )
                    .show(ui, |ui| {
                        bars::show_doc_tabs(ui, &mut self.app, &mut self.ui_state);
                    });
                if self.ui_state.show_welcome {
                    welcome::show_welcome(ui, &mut self.app, &mut self.ui_state);
                } else {
                    canvas::show_canvas(ui, &mut self.app, &mut self.ui_state);
                }
            });

        bars::show_snap_popover(&ctx, &mut self.ui_state);
        modals::show_modals(&ctx, &mut self.app, &mut self.ui_state, &mut self.worker);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_frame(ctx: &egui::Context, raw: egui::RawInput, f: impl FnMut(&mut egui::Ui)) {
        let mut out = ctx.run_ui(raw, f);
        out.textures_delta.clear();
    }

    fn press_enter_input() -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn enter_on_canvas_opens_quick_nudge_without_deadlock_and_sets_single_xy_step() {
        let ctx = egui::Context::default();
        let mut native = BeeWorksNativeApp {
            app: AppState::new_demo(),
            ui_state: UiState::default(),
            worker: MachineWorkerHandle::spawn(),
            theme_applied: true,
        };
        let ent_id = native.app.active_tab().doc.entities[0].id;
        let orig_bb = native
            .app
            .active_tab()
            .doc
            .entity(ent_id)
            .expect("ent")
            .path
            .bbox(0.05)
            .expect("bb");
        native.ui_state.selected_ids = vec![ent_id];
        native.ui_state.tool_cfg.nudge_mm = 1.0;

        // Frame 0: simular um botão focado antes de o usuário pressionar Enter
        let btn_id = egui::Id::unique("dummy_toolbar_btn");
        ctx.memory_mut(|m| m.request_focus(btn_id));
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            let _ = ui.interact(
                egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(20.0, 20.0)),
                btn_id,
                egui::Sense::click(),
            );
        });

        // Frame 1: pressiona Enter no canvas -> NÃO trava (deadlock), abre QuickNudge e NÃO fecha no mesmo frame
        run_frame(&ctx, press_enter_input(), |ui| {
            native.handle_shortcuts(ui.ctx());
            modals::show_modals(
                ui.ctx(),
                &mut native.app,
                &mut native.ui_state,
                &mut native.worker,
            );
        });
        assert!(
            matches!(native.ui_state.modal, Some(ActiveModal::QuickNudge { .. })),
            "Enter deve abrir QuickNudge e mantê-lo aberto após o 1º frame"
        );

        // Frame 2: janela QuickNudge foca na caixa única; simula digitar "12.5"
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            modals::show_modals(
                ui.ctx(),
                &mut native.app,
                &mut native.ui_state,
                &mut native.worker,
            );
        });
        if let Some(ActiveModal::QuickNudge { text_buf, .. }) = &mut native.ui_state.modal {
            *text_buf = "12.5".to_string();
        }

        // Frame 3: pressiona Enter para confirmar o valor único 12.5 mm e fechar
        run_frame(&ctx, press_enter_input(), |ui| {
            native.handle_shortcuts(ui.ctx());
            modals::show_modals(
                ui.ctx(),
                &mut native.app,
                &mut native.ui_state,
                &mut native.worker,
            );
        });
        assert!(native.ui_state.modal.is_none());
        assert!((native.ui_state.tool_cfg.nudge_mm - 12.5).abs() < 1e-6);

        // Frame 4: seta para direita e seta para baixo deslocam 12.5 mm tanto em X quanto em Y
        let move_right_down = egui::RawInput {
            events: vec![
                egui::Event::Key {
                    key: Key::ArrowRight,
                    physical_key: Some(Key::ArrowRight),
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                },
                egui::Event::Key {
                    key: Key::ArrowDown,
                    physical_key: Some(Key::ArrowDown),
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        run_frame(&ctx, move_right_down, |ui| {
            native.handle_shortcuts(ui.ctx());
        });
        let moved_bb = native
            .app
            .active_tab()
            .doc
            .entity(ent_id)
            .expect("ent")
            .path
            .bbox(0.05)
            .expect("bb");
        assert!(((moved_bb.min_x - orig_bb.min_x) - 12.5).abs() < 1e-3);
    }

    #[test]
    fn property_bar_width_commits_when_pressing_enter() {
        let ctx = egui::Context::default();
        let mut native = BeeWorksNativeApp {
            app: AppState::new_demo(),
            ui_state: UiState::default(),
            worker: MachineWorkerHandle::spawn(),
            theme_applied: true,
        };
        let ent_id = native.app.active_tab().doc.entities[0].id;
        native.ui_state.selected_ids = vec![ent_id];
        native.ui_state.prop_buf.lock_aspect = false;

        // Frame 1: renderiza barra e registra o widget `prop_bar_w`
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            bars::show_property_bar(ui, &mut native.app, &mut native.ui_state);
        });

        // Frame 2: foca `prop_bar_w`, edita `w_str` e estabiliza estado de foco
        let w_id = egui::Id::unique("prop_bar_w");
        ctx.memory_mut(|m| m.request_focus(w_id));
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            bars::show_property_bar(ui, &mut native.app, &mut native.ui_state);
        });
        native.ui_state.prop_buf.w_str = "222.00".to_string();
        native.ui_state.prop_buf.dirty_bounds = true;
        native.ui_state.prop_buf.dirty_bounds_mask = 4;

        // Frame 3: usuário pressiona Enter com foco no campo `L`
        run_frame(&ctx, press_enter_input(), |ui| {
            native.handle_shortcuts(ui.ctx());
            bars::show_property_bar(ui, &mut native.app, &mut native.ui_state);
        });

        let bb = native
            .app
            .active_tab()
            .doc
            .entity(ent_id)
            .expect("ent")
            .path
            .bbox(0.05)
            .expect("bb");
        assert!(
            (bb.width() - 222.0).abs() < 0.2,
            "Enter no campo L da Barra de Propriedades deve aplicar largura 222.0 mm (obtido {})",
            bb.width()
        );
    }

    #[test]
    fn bezier_switch_tool_preserves_and_resumes_open_curve() {
        let ctx = egui::Context::default();
        let mut native = BeeWorksNativeApp {
            app: AppState::new_demo(),
            ui_state: UiState::default(),
            worker: MachineWorkerHandle::spawn(),
            theme_applied: true,
        };
        let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        native.ui_state.last_viewport = Some(vp);

        // Test: click/drag in Bezier tool, switch away mid-draw -> draft is auto-saved (never lost!),
        // then switch back to Bezier, click open endpoint and extend the same curve seamlessly.
        let before = native.app.active_tab().doc.entities.len();
        native.ui_state.set_active_tool(ToolKind::Bezier);
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: false,
                alt_down: false,
                secondary_down: false,
            };
            let p0 = tctx.ui_state.camera.world_to_screen(bw_cad::Point2::new(10.0, 10.0), vp);
            let p1 = tctx.ui_state.camera.world_to_screen(bw_cad::Point2::new(50.0, 10.0), vp);
            crate::tools::curves::clicked(&mut tctx, p0, bw_cad::Point2::new(10.0, 10.0));
            crate::tools::curves::clicked(&mut tctx, p1, bw_cad::Point2::new(50.0, 10.0));
        });
        assert_eq!(native.app.active_tab().doc.entities.len(), before);

        // Switching to Pick tool preserves the 2-node open curve automatically!
        native.ui_state.set_active_tool(ToolKind::Select);
        crate::tools::curves::flush_pending_bezier(&mut native.app, &mut native.ui_state);
        assert_eq!(native.app.active_tab().doc.entities.len(), before + 1);
        let saved_id = native.app.active_tab().doc.entities.last().unwrap().id;
        assert_eq!(
            native.app.active_tab().doc.entity(saved_id).unwrap().path.subpaths[0]
                .nodes
                .len(),
            2
        );

        // Switch back to Bezier, click the open endpoint (50, 10) and extend to (80, 40)
        native.ui_state.set_active_tool(ToolKind::Bezier);
        let end_screen = native
            .ui_state
            .camera
            .world_to_screen(bw_cad::Point2::new(50.0, 10.0), vp);
        let end_world = native.ui_state.camera.screen_to_world(end_screen, vp);
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: false,
                alt_down: false,
                secondary_down: false,
            };
            let next_screen = tctx.ui_state.camera.world_to_screen(bw_cad::Point2::new(80.0, 40.0), vp);
            crate::tools::curves::clicked(&mut tctx, end_screen, end_world);
            crate::tools::curves::clicked(&mut tctx, next_screen, bw_cad::Point2::new(80.0, 40.0));
            assert!(crate::tools::curves::double_clicked(&mut tctx));
        });
        assert_eq!(native.app.active_tab().doc.entities.len(), before + 1);
        assert_eq!(
            native.app.active_tab().doc.entity(saved_id).unwrap().path.subpaths[0]
                .nodes
                .len(),
            3
        );
    }

    #[test]
    fn bezier_drag_adds_curved_handles_and_keeps_bezier_tool_active() {
        let ctx = egui::Context::default();
        let mut native = BeeWorksNativeApp {
            app: AppState::new_demo(),
            ui_state: UiState::default(),
            worker: MachineWorkerHandle::spawn(),
            theme_applied: true,
        };
        let before_count = native.app.active_tab().doc.entities.len();
        native.ui_state.set_active_tool(ToolKind::Bezier);
        let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        native.ui_state.last_viewport = Some(vp);

        run_frame(&ctx, egui::RawInput::default(), |ui| {
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: false,
                alt_down: false,
                secondary_down: false,
            };
            // Node 0: click + drag pulls smooth tangent handles
            crate::tools::curves::start_drag(
                &mut tctx,
                egui::pos2(100.0, 100.0),
                bw_cad::Point2::new(20.0, 20.0),
            );
            crate::tools::curves::dragged(&mut tctx, bw_cad::Point2::new(35.0, 10.0));
            crate::tools::dispatch_drag_stopped(&mut tctx, Some(egui::pos2(140.0, 80.0)));
        });

        assert!(matches!(
            native.ui_state.interaction,
            CanvasInteraction::DrawingBezier {
                dragging_handle: false,
                ..
            }
        ));
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: false,
                alt_down: false,
                secondary_down: false,
            };
            // Add second node + double-click to finish open curve
            let p_next = tctx.ui_state.camera.world_to_screen(bw_cad::Point2::new(80.0, 40.0), vp);
            crate::tools::curves::clicked(&mut tctx, p_next, bw_cad::Point2::new(80.0, 40.0));
            assert!(crate::tools::curves::double_clicked(&mut tctx));
        });

        assert_eq!(native.ui_state.active_tool, ToolKind::Bezier);
        assert_eq!(native.app.active_tab().doc.entities.len(), before_count + 1);
        let created = native.app.active_tab().doc.entities.last().expect("bezier entity");
        assert!(created.path.subpaths[0].nodes[0].handle_out.is_some());
    }

    #[test]
    fn bezier_cusp_and_smooth_shortcuts_produce_valid_handles() {
        let ctx = egui::Context::default();
        let mut native = BeeWorksNativeApp {
            app: AppState::new_demo(),
            ui_state: UiState::default(),
            worker: MachineWorkerHandle::spawn(),
            theme_applied: true,
        };
        let before_count = native.app.active_tab().doc.entities.len();
        native.ui_state.set_active_tool(ToolKind::Bezier);
        let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        native.ui_state.last_viewport = Some(vp);

        // Node 0 with drag -> Symmetric/Smooth handle
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: false,
                alt_down: false,
                secondary_down: false,
            };
            crate::tools::curves::start_drag(
                &mut tctx,
                egui::pos2(120.0, 120.0),
                bw_cad::Point2::new(10.0, 10.0),
            );
            crate::tools::curves::dragged(&mut tctx, bw_cad::Point2::new(22.0, 10.0));
            crate::tools::dispatch_drag_stopped(&mut tctx, Some(egui::pos2(150.0, 120.0)));
        });

        // Press C -> marks node as Cusp while drawing, then click Node 1 + Alt-drag Node 2 -> asymmetric handles
        let press_c = egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::C,
                physical_key: Some(Key::C),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        run_frame(&ctx, press_c, |ui| {
            crate::tools::curves::poll_in_flight_keys(ui, &mut native.ui_state);
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: false,
                alt_down: true,
                secondary_down: false,
            };
            let p1 = tctx.ui_state.camera.world_to_screen(bw_cad::Point2::new(50.0, 10.0), vp);
            crate::tools::curves::start_drag(&mut tctx, p1, bw_cad::Point2::new(50.0, 10.0));
            crate::tools::curves::dragged(&mut tctx, bw_cad::Point2::new(62.0, 26.0));
            crate::tools::dispatch_drag_stopped(&mut tctx, Some(p1 + egui::vec2(18.0, 24.0)));
        });

        // First S switches tail from Cusp -> Smooth (first toggle from next_symmetric=true -> false)
        let press_s = egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::S,
                physical_key: Some(Key::S),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        run_frame(&ctx, press_s.clone(), |ui| {
            crate::tools::curves::poll_in_flight_keys(ui, &mut native.ui_state);
        });
        if let CanvasInteraction::DrawingBezier { nodes, .. } = &native.ui_state.interaction {
            assert_eq!(nodes[1].node_type, bw_cad::NodeType::Smooth);
        } else {
            panic!("expected active DrawingBezier");
        }

        // Second S toggles Smooth -> Symmetrical and mirrors handle_in, then click temporary node & Backspace it
        run_frame(&ctx, press_s, |ui| {
            crate::tools::curves::poll_in_flight_keys(ui, &mut native.ui_state);
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: false,
                alt_down: false,
                secondary_down: false,
            };
            let p_tmp = tctx.ui_state.camera.world_to_screen(bw_cad::Point2::new(90.0, 50.0), vp);
            crate::tools::curves::clicked(&mut tctx, p_tmp, bw_cad::Point2::new(90.0, 50.0));
        });

        let press_bs = egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::Backspace,
                physical_key: Some(Key::Backspace),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        run_frame(&ctx, press_bs, |ui| {
            crate::tools::curves::poll_in_flight_keys(ui, &mut native.ui_state);
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: false,
                alt_down: false,
                secondary_down: false,
            };
            assert!(crate::tools::curves::double_clicked(&mut tctx));
        });

        assert_eq!(native.app.active_tab().doc.entities.len(), before_count + 1);
        let ent = native.app.active_tab().doc.entities.last().expect("bezier");
        assert_eq!(ent.path.subpaths[0].nodes.len(), 2);
        assert_eq!(ent.path.subpaths[0].nodes[0].node_type, bw_cad::NodeType::Cusp);
        assert_eq!(ent.path.subpaths[0].nodes[1].node_type, bw_cad::NodeType::Symmetrical);
        assert!(ent.path.subpaths[0].nodes[1].handle_in.is_some());
        assert!(ent.path.subpaths[0].nodes[1].handle_out.is_some());
    }

    #[test]
    fn pen_preview_and_esc_preserves_open_curve() {
        let ctx = egui::Context::default();
        let mut native = BeeWorksNativeApp {
            app: AppState::new_demo(),
            ui_state: UiState::default(),
            worker: MachineWorkerHandle::spawn(),
            theme_applied: true,
        };
        let before_count = native.app.active_tab().doc.entities.len();
        native.ui_state.set_active_tool(ToolKind::Pen);
        let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        native.ui_state.last_viewport = Some(vp);

        // Two clicks in Pen build an open curve in progress
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: false,
                alt_down: false,
                secondary_down: false,
            };
            let p0 = tctx.ui_state.camera.world_to_screen(bw_cad::Point2::new(20.0, 20.0), vp);
            let p1 = tctx.ui_state.camera.world_to_screen(bw_cad::Point2::new(70.0, 35.0), vp);
            crate::tools::curves::clicked(&mut tctx, p0, bw_cad::Point2::new(20.0, 20.0));
            crate::tools::curves::clicked(&mut tctx, p1, bw_cad::Point2::new(70.0, 35.0));
        });
        assert!(matches!(native.ui_state.interaction, CanvasInteraction::DrawingBezier { .. }));

        // Esc preserves & commits open curve instead of discarding it, keeping Pen tool ready
        let esc = egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: Some(Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        run_frame(&ctx, esc, |ui| {
            native.handle_shortcuts(ui.ctx());
        });

        assert_eq!(native.ui_state.active_tool, ToolKind::Pen);
        assert!(matches!(native.ui_state.interaction, CanvasInteraction::Idle));
        assert_eq!(native.app.active_tab().doc.entities.len(), before_count + 1);
        let created_id = {
            let created = native.app.active_tab().doc.entities.last().expect("pen curve");
            assert!(!created.path.subpaths[0].closed);
            assert_eq!(created.path.subpaths[0].nodes.len(), 2);
            created.id
        };

        // AutoAddDel: clicking near midpoint on created segment inserts a 3rd node
        let mid_world = bw_cad::Point2::new(45.0, 27.5);
        let mid_screen = native.ui_state.camera.world_to_screen(mid_world, vp);
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: false,
                alt_down: false,
                secondary_down: false,
            };
            crate::tools::curves::clicked(&mut tctx, mid_screen, mid_world);
        });
        let updated = native.app.active_tab().doc.entity(created_id).expect("updated pen curve");
        assert_eq!(updated.path.subpaths[0].nodes.len(), 3);

        // Pen: dragging node 0 pulls handle_out, clicking back on it retracts handle_out -> Cusp,
        // and Ctrl+click locks next segment angle to 15 degrees.
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: false,
                alt_down: false,
                secondary_down: false,
            };
            let a0 = bw_cad::Point2::new(200.0, 200.0);
            let s0 = tctx.ui_state.camera.world_to_screen(a0, vp);
            crate::tools::curves::start_drag(&mut tctx, s0, a0);
            crate::tools::curves::dragged(&mut tctx, bw_cad::Point2::new(220.0, 185.0));
            crate::tools::dispatch_drag_stopped(&mut tctx, Some(s0 + egui::vec2(25.0, -18.0)));
            // Click back on anchor 0 retracts handle_out
            crate::tools::curves::clicked(&mut tctx, s0, a0);
        });
        if let CanvasInteraction::DrawingBezier { nodes, .. } = &native.ui_state.interaction {
            assert_eq!(nodes[0].node_type, bw_cad::NodeType::Cusp);
            assert!(nodes[0].handle_out.is_none());
        } else {
            panic!("expected active DrawingBezier in Pen");
        }
        run_frame(&ctx, egui::RawInput::default(), |ui| {
            let mut tctx = crate::tools::ToolInputCtx {
                ui,
                viewport: vp,
                app: &mut native.app,
                ui_state: &mut native.ui_state,
                shift_down: false,
                ctrl_down: true,
                alt_down: false,
                secondary_down: false,
            };
            // Almost 15 deg target -> constrained strictly to 15 deg from (200, 200)
            let p_raw = bw_cad::Point2::new(240.0, 209.5);
            let s_raw = tctx.ui_state.camera.world_to_screen(p_raw, vp);
            crate::tools::curves::clicked(&mut tctx, s_raw, p_raw);
        });
        if let CanvasInteraction::DrawingBezier { nodes, .. } = &native.ui_state.interaction {
            let ang = (nodes[1].pos.y - nodes[0].pos.y)
                .atan2(nodes[1].pos.x - nodes[0].pos.x)
                .to_degrees();
            assert!((ang - 15.0).abs() < 0.01, "expected 15 deg lock, got {ang}");
        } else {
            panic!("expected second node with 15 deg lock");
        }
        native.ui_state.interaction = CanvasInteraction::Idle;
    }

    #[test]
    fn guide_quick_nudge_moves_selected_guide_and_ctrl_a_deletes_all_dims() {
        let ctx = egui::Context::default();
        let mut native = BeeWorksNativeApp {
            app: AppState::new_demo(),
            ui_state: UiState::default(),
            worker: MachineWorkerHandle::spawn(),
            theme_applied: true,
        };
        native.ui_state.camera.guides.push(bw_app::GuideLineDto {
            id: "g_1".to_string(),
            axis: "v".to_string(),
            position_mm: 100.0,
        });
        native.ui_state.selected_guide_idx = Some(0);
        native.ui_state.tool_cfg.nudge_mm = 15.0;

        let move_right = egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::ArrowRight,
                physical_key: Some(Key::ArrowRight),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        run_frame(&ctx, move_right, |ui| {
            native.handle_shortcuts(ui.ctx());
        });
        assert!((native.ui_state.camera.guides[0].position_mm - 115.0).abs() < 1e-6);

        // Add two dimensions, select all via Ctrl+A in SmartDim tool, and delete all with Delete
        let id1 = native.app.active_tab().doc.entities[0].id;
        let id2 = native.app.active_tab().doc.entities[1].id;
        let _ = native.app.upsert_canvas_dimension(bw_app::UpsertCanvasDimReq {
            id: None,
            kind: bw_app::CanvasDimKind::ObjectWidth,
            a: bw_app::DimAnchor {
                entity_id: Some(id1),
                kind: bw_app::DimAnchorKind::EntityCenter,
                subpath_idx: None,
                node_idx: None,
                fallback_pt: bw_cad::Point2::new(0.0, 0.0),
            },
            b: None,
            target_expr: "50".to_string(),
            offset_pt: bw_cad::Point2::new(10.0, -5.0),
            reference_only: Some(true),
        });
        let _ = native.app.upsert_canvas_dimension(bw_app::UpsertCanvasDimReq {
            id: None,
            kind: bw_app::CanvasDimKind::ObjectWidth,
            a: bw_app::DimAnchor {
                entity_id: Some(id2),
                kind: bw_app::DimAnchorKind::EntityCenter,
                subpath_idx: None,
                node_idx: None,
                fallback_pt: bw_cad::Point2::new(100.0, 0.0),
            },
            b: None,
            target_expr: "40".to_string(),
            offset_pt: bw_cad::Point2::new(100.0, -5.0),
            reference_only: Some(true),
        });
        assert_eq!(native.app.active_tab().dimensions.len(), 2);

        native.ui_state.set_active_tool(ToolKind::SmartDim);
        let ctrl_a = egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::A,
                physical_key: Some(Key::A),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            }],
            ..Default::default()
        };
        run_frame(&ctx, ctrl_a, |ui| {
            native.handle_shortcuts(ui.ctx());
        });
        assert_eq!(native.ui_state.selected_dim_ids.len(), 2);

        let del_key = egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::Delete,
                physical_key: Some(Key::Delete),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        run_frame(&ctx, del_key, |ui| {
            native.handle_shortcuts(ui.ctx());
        });
        assert!(native.app.active_tab().dimensions.is_empty());
    }
}

//! Ferramenta **B-Spline** (Fase 05) — fluxo CorelDRAW.
//!
//! * Cliques lançam pontos de controle (CVs) ligados por um polígono de controle tracejado
//!   `#38BDF8`; a curva é tangente ao polígono. Primeiro e último CV ficam **ancorados**
//!   (a curva passa por eles); os internos **flutuam** (puxam sem tocar).
//! * `V` alterna ancorado/flutuante do último CV, `Backspace` remove o último, `Espaço`
//!   fecha a curva se o cursor estiver no 1º CV (≥ 3 CVs) ou adiciona um CV, `Enter`/duplo
//!   clique concluem aberta (≥ 2 CVs) e `Esc` cancela.
//! * Botão direito pressionado + mover translada todos os CVs em voo.
//! * Clicar no 1º ou no último CV de uma B-Spline aberta selecionada continua a curva.
//! * `F10`: arrastar CVs (recalculo ao vivo, 1 passo de Undo), `Tab`/`Shift+Tab` percorrem
//!   os CVs, `Num +`/`Num −` adicionam/removem e `V` ancora/solta o CV ativo até `Ctrl+Q`.

use super::{apply_magnetic_snap, draw_live_hud, ToolInputCtx};
use crate::theme;
use crate::ui_state::{CanvasInteraction, ToastLevel, ToolKind, UiState};
use bw_app::{AddBSplineReq, AppState, ExtendBSplineReq, UpdateBSplineReq};
use bw_cad::{
    BSplineCv, BSplineEnd, BSplineMeta, Point2, BSPLINE_MIN_CLOSED_CVS, BSPLINE_MIN_OPEN_CVS,
};
use eframe::egui::{self, CursorIcon, Key, KeyboardShortcut, Modifiers, Pos2, Rect, Stroke, Vec2};

/// Raio (px) de captura de um CV.
pub const CV_HIT_PX: f32 = 10.0;
/// Raio (px) para fechar a curva no 1º CV.
pub const CLOSE_HIT_PX: f32 = 12.0;

/// B-Spline aberta selecionada cuja ponta (1º/último CV) está sob `pos`.
pub fn extension_target(
    app: &AppState,
    ui_state: &UiState,
    viewport: Rect,
    pos: Pos2,
) -> Option<(u64, BSplineEnd)> {
    let doc = &app.active_tab().doc;
    ui_state.selected_ids.iter().find_map(|&id| {
        let ent = doc.entity(id).filter(|e| e.visible && !e.locked)?;
        let meta = ent.bspline_meta().filter(|m| !m.closed)?;
        let first = meta.control_points.first()?.pos;
        let last = meta.control_points.last()?.pos;
        let hit =
            |p: Point2| ui_state.camera.world_to_screen(p, viewport).distance(pos) <= CV_HIT_PX;
        if hit(last) {
            Some((id, BSplineEnd::End))
        } else if hit(first) {
            Some((id, BSplineEnd::Start))
        } else {
            None
        }
    })
}

/// Lista final de CVs (B-Spline existente + CVs em voo), na ordem do caminho.
fn combined_cvs(
    app: &AppState,
    cvs: &[BSplineCv],
    extend: Option<(u64, BSplineEnd)>,
) -> Vec<BSplineCv> {
    match extend {
        None => cvs.to_vec(),
        Some((id, end)) => app
            .active_tab()
            .doc
            .entity(id)
            .and_then(|e| e.bspline_meta())
            .and_then(|m| m.extended(end, cvs).ok())
            .map(|m| m.control_points)
            .unwrap_or_else(|| cvs.to_vec()),
    }
}

/// CV que fecha a curva: o 1º da nova curva ou a ponta oposta da curva continuada.
fn closing_cv(
    app: &AppState,
    cvs: &[BSplineCv],
    extend: Option<(u64, BSplineEnd)>,
) -> Option<Point2> {
    match extend {
        None => cvs.first().map(|c| c.pos),
        Some((id, end)) => {
            let meta = app.active_tab().doc.entity(id)?.bspline_meta()?.clone();
            match end {
                BSplineEnd::End => meta.control_points.first().map(|c| c.pos),
                BSplineEnd::Start => meta.control_points.last().map(|c| c.pos),
            }
        }
    }
}

fn total_cvs(app: &AppState, cvs: &[BSplineCv], extend: Option<(u64, BSplineEnd)>) -> usize {
    let existing = extend
        .and_then(|(id, _)| app.active_tab().doc.entity(id))
        .and_then(|e| e.bspline_meta())
        .map_or(0, |m| m.control_points.len());
    existing + cvs.len()
}

/// `true` quando `world` está a menos de [`CLOSE_HIT_PX`] do CV de fechamento e há CVs
/// suficientes para uma curva fechada.
fn can_close_at(
    app: &AppState,
    ui_state: &UiState,
    cvs: &[BSplineCv],
    extend: Option<(u64, BSplineEnd)>,
    world: Point2,
) -> bool {
    if total_cvs(app, cvs, extend) < BSPLINE_MIN_CLOSED_CVS {
        return false;
    }
    let Some(first) = closing_cv(app, cvs, extend) else {
        return false;
    };
    // O próprio último CV não fecha sobre si mesmo.
    if extend.is_none() && cvs.len() < 2 {
        return false;
    }
    (first.distance_to(world) * ui_state.camera.px_per_mm as f64) <= CLOSE_HIT_PX as f64
}

/// Acrescenta um CV ancorado; o anterior volta a flutuar (exceto 1º CV ou se `V` o definiu).
pub fn push_cv(cvs: &mut Vec<BSplineCv>, explicit: &mut Vec<bool>, p: Point2, new_curve: bool) {
    if cvs.last().is_some_and(|l| l.pos.distance_to(p) < 1e-6) {
        return;
    }
    let n = cvs.len();
    if n > 0 {
        let keep_first = new_curve && n == 1;
        if !explicit.get(n - 1).copied().unwrap_or(false) && !keep_first {
            cvs[n - 1].clamped = false;
        }
    }
    cvs.push(BSplineCv::clamped(p));
    explicit.push(false);
}

/// Remove o último CV; o novo último volta a ser ponta ancorada (se não foi definido com `V`).
pub fn pop_cv(cvs: &mut Vec<BSplineCv>, explicit: &mut Vec<bool>) {
    cvs.pop();
    explicit.truncate(cvs.len());
    let n = cvs.len();
    if n > 0 && !explicit[n - 1] {
        cvs[n - 1].clamped = true;
    }
}

/// Grava a curva em curso (1 passo de Undo), seleciona-a e mantém a ferramenta ativa.
/// Retorna `false` (mantendo o desenho) quando faltam CVs.
pub fn commit(
    app: &mut AppState,
    ui_state: &mut UiState,
    mut cvs: Vec<BSplineCv>,
    explicit: &[bool],
    extend: Option<(u64, BSplineEnd)>,
    close: bool,
) -> bool {
    if close {
        // Fechada é periódica: pontas implícitas voltam a flutuar (salvo `V` explícito).
        for (i, cv) in cvs.iter_mut().enumerate() {
            if !explicit.get(i).copied().unwrap_or(false) {
                cv.clamped = false;
            }
        }
    }
    let res = match extend {
        None => {
            let min = if close {
                BSPLINE_MIN_CLOSED_CVS
            } else {
                BSPLINE_MIN_OPEN_CVS
            };
            if cvs.len() < min {
                ui_state.notify(
                    ToastLevel::Warn,
                    format!("A B-Spline precisa de ao menos {min} pontos de controle"),
                );
                return false;
            }
            app.add_bspline(AddBSplineReq {
                control_points: cvs,
                closed: close,
                pen_index: ui_state.active_pen_index,
                name: None,
            })
            .map(|ws| ws.entities.last().map(|e| e.id))
        }
        Some((id, end)) => {
            if cvs.is_empty() {
                ui_state.interaction = CanvasInteraction::Idle;
                return true;
            }
            app.extend_bspline(ExtendBSplineReq {
                entity_id: id,
                end,
                added: cvs,
                close,
            })
            .map(|_| Some(id))
        }
    };
    match res {
        Ok(Some(id)) => {
            ui_state.selected_ids = vec![id];
            ui_state.clear_dim_selection();
            ui_state.prop_buf.synced_hash = u64::MAX;
        }
        Ok(None) => {}
        Err(e) => ui_state.notify(ToastLevel::Warn, e),
    }
    ui_state.interaction = CanvasInteraction::Idle;
    true
}

/// Conclui a B-Spline interrompida por troca de ferramenta (chamado a cada quadro).
pub fn flush_pending(app: &mut AppState, ui_state: &mut UiState) {
    let Some((cvs, extend)) = ui_state.pending_bspline.take() else {
        return;
    };
    let enough = match extend {
        None => cvs.len() >= BSPLINE_MIN_OPEN_CVS,
        Some(_) => !cvs.is_empty(),
    };
    if enough {
        let res = match extend {
            None => app
                .add_bspline(AddBSplineReq {
                    control_points: cvs,
                    closed: false,
                    pen_index: ui_state.active_pen_index,
                    name: None,
                })
                .map(|_| ()),
            Some((id, end)) => app
                .extend_bspline(ExtendBSplineReq {
                    entity_id: id,
                    end,
                    added: cvs,
                    close: false,
                })
                .map(|_| ()),
        };
        if let Err(e) = res {
            ui_state.notify(ToastLevel::Warn, e);
        }
    }
}

/// Inicia uma curva (ou a continuação de uma B-Spline selecionada) no ponto `snapped`.
fn begin(ctx: &mut ToolInputCtx<'_>, pos: Pos2, snapped: Point2) {
    let extend = extension_target(ctx.app, ctx.ui_state, ctx.viewport, pos);
    let (cvs, explicit) = if extend.is_some() {
        (Vec::new(), Vec::new())
    } else {
        (vec![BSplineCv::clamped(snapped)], vec![false])
    };
    ctx.ui_state.interaction = CanvasInteraction::DrawingBSpline {
        cvs,
        explicit,
        cur_world: snapped,
        extend,
        rmb_anchor: None,
    };
}

/// Adiciona um CV em `world` ou fecha a curva se `world` está no CV de fechamento.
fn place_or_close(app: &mut AppState, ui_state: &mut UiState, world: Point2) {
    let CanvasInteraction::DrawingBSpline {
        cvs,
        explicit,
        extend,
        ..
    } = &ui_state.interaction
    else {
        return;
    };
    let (cvs0, explicit0, extend0) = (cvs.clone(), explicit.clone(), *extend);
    if can_close_at(app, ui_state, &cvs0, extend0, world) {
        commit(app, ui_state, cvs0, &explicit0, extend0, true);
        return;
    }
    if let CanvasInteraction::DrawingBSpline {
        cvs,
        explicit,
        extend,
        cur_world,
        ..
    } = &mut ui_state.interaction
    {
        let new_curve = extend.is_none();
        push_cv(cvs, explicit, world, new_curve);
        *cur_world = world;
    }
}

/// Clique esquerdo da ferramenta B-Spline.
pub fn clicked(ctx: &mut ToolInputCtx<'_>, pos: Pos2, snapped: Point2) {
    match ctx.ui_state.interaction {
        CanvasInteraction::DrawingBSpline { .. } => place_or_close(ctx.app, ctx.ui_state, snapped),
        CanvasInteraction::Idle => begin(ctx, pos, snapped),
        _ => {}
    }
}

/// Duplo clique conclui a curva aberta.
pub fn double_clicked(ctx: &mut ToolInputCtx<'_>) -> bool {
    if let CanvasInteraction::DrawingBSpline {
        cvs,
        explicit,
        extend,
        ..
    } = ctx.ui_state.interaction.clone()
    {
        commit(ctx.app, ctx.ui_state, cvs, &explicit, extend, false);
        return true;
    }
    false
}

/// Início de arrasto: botão direito translada os CVs; esquerdo inicia/continua a curva.
pub fn start_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2, raw_world: Point2, snapped: Point2) {
    let secondary = ctx.secondary_down;
    match &mut ctx.ui_state.interaction {
        CanvasInteraction::DrawingBSpline { rmb_anchor, .. } if secondary => {
            *rmb_anchor = Some(raw_world);
        }
        CanvasInteraction::DrawingBSpline { .. } => {}
        CanvasInteraction::Idle if !secondary => begin(ctx, pos, snapped),
        _ => {}
    }
}

/// Arrasto em curso.
pub fn dragged(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) {
    let rmb = matches!(
        ctx.ui_state.interaction,
        CanvasInteraction::DrawingBSpline {
            rmb_anchor: Some(_),
            ..
        }
    );
    let snapped = if rmb {
        raw_world
    } else {
        apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None)
    };
    if let CanvasInteraction::DrawingBSpline {
        cvs,
        cur_world,
        rmb_anchor,
        ..
    } = &mut ctx.ui_state.interaction
    {
        match rmb_anchor {
            Some(anchor) => {
                let (dx, dy) = (raw_world.x - anchor.x, raw_world.y - anchor.y);
                for cv in cvs.iter_mut() {
                    cv.pos = Point2::new(cv.pos.x + dx, cv.pos.y + dy);
                }
                cur_world.x += dx;
                cur_world.y += dy;
                *anchor = raw_world;
            }
            None => *cur_world = snapped,
        }
    }
}

/// Fim do arrasto: botão direito apenas solta; esquerdo lança o CV no ponto de soltura.
pub fn finish_drag(ctx: &mut ToolInputCtx<'_>, finished: CanvasInteraction) {
    let CanvasInteraction::DrawingBSpline {
        cvs,
        explicit,
        cur_world,
        extend,
        rmb_anchor,
    } = finished
    else {
        return;
    };
    ctx.ui_state.interaction = CanvasInteraction::DrawingBSpline {
        cvs,
        explicit,
        cur_world,
        extend,
        rmb_anchor: None,
    };
    if rmb_anchor.is_none() {
        place_or_close(ctx.app, ctx.ui_state, cur_world);
    }
}

/// Teclas da ferramenta em curso (`V`, `Backspace`, `Espaço`, `Enter`). Consome as teclas
/// tratadas para que os atalhos globais não as reutilizem. Retorna `true` se tratou algo.
pub fn handle_drawing_keys(
    ctx: &egui::Context,
    app: &mut AppState,
    ui_state: &mut UiState,
) -> bool {
    if !matches!(
        ui_state.interaction,
        CanvasInteraction::DrawingBSpline { .. }
    ) {
        return false;
    }
    let none = |k: Key| KeyboardShortcut::new(Modifiers::NONE, k);
    let (v, back, del, space, enter) = ctx.input_mut(|i| {
        (
            i.consume_shortcut(&none(Key::V)),
            i.consume_shortcut(&none(Key::Backspace)),
            i.consume_shortcut(&none(Key::Delete)),
            i.consume_shortcut(&none(Key::Space)),
            i.consume_shortcut(&none(Key::Enter)),
        )
    });
    if v {
        if let CanvasInteraction::DrawingBSpline { cvs, explicit, .. } = &mut ui_state.interaction {
            if let (Some(last), Some(flag)) = (cvs.last_mut(), explicit.last_mut()) {
                last.clamped = !last.clamped;
                *flag = true;
            }
        }
    }
    if back || del {
        let mut emptied = false;
        if let CanvasInteraction::DrawingBSpline {
            cvs,
            explicit,
            extend,
            ..
        } = &mut ui_state.interaction
        {
            pop_cv(cvs, explicit);
            emptied = cvs.is_empty() && extend.is_none();
        }
        if emptied {
            ui_state.interaction = CanvasInteraction::Idle;
        }
    }
    if space {
        if let CanvasInteraction::DrawingBSpline { cur_world, .. } = &ui_state.interaction {
            let at = *cur_world;
            place_or_close(app, ui_state, at);
        }
    }
    if enter {
        if let CanvasInteraction::DrawingBSpline {
            cvs,
            explicit,
            extend,
            ..
        } = ui_state.interaction.clone()
        {
            commit(app, ui_state, cvs, &explicit, extend, false);
        }
    }
    v || back || del || space || enter
}

// ---------------------------------------------------------------------------
// F10: edição dos CVs
// ---------------------------------------------------------------------------

/// B-Spline paramétrica alvo da `F10` (primeira selecionada).
fn f10_target(app: &AppState, ui_state: &UiState) -> Option<(u64, BSplineMeta)> {
    if ui_state.active_tool != ToolKind::NodeEdit {
        return None;
    }
    let id = *ui_state.selected_ids.first()?;
    let ent = app.active_tab().doc.entity(id).filter(|e| !e.locked)?;
    Some((id, ent.bspline_meta()?.clone()))
}

fn hit_cv(meta: &BSplineMeta, ui_state: &UiState, viewport: Rect, pos: Pos2) -> Option<usize> {
    meta.control_points
        .iter()
        .enumerate()
        .map(|(i, cv)| {
            (
                i,
                ui_state
                    .camera
                    .world_to_screen(cv.pos, viewport)
                    .distance(pos),
            )
        })
        .filter(|(_, d)| *d <= CV_HIT_PX)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// `F10`: inicia o arrasto de um CV. Retorna `true` quando capturou o evento.
pub fn start_cv_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2) -> bool {
    let Some((id, meta)) = f10_target(ctx.app, ctx.ui_state) else {
        return false;
    };
    let Some(idx) = hit_cv(&meta, ctx.ui_state, ctx.viewport, pos) else {
        return false;
    };
    ctx.ui_state.bspline_selected_cv = Some((id, idx));
    ctx.ui_state.interaction = CanvasInteraction::DraggingBSplineCv {
        entity_id: id,
        idx,
        started: false,
    };
    true
}

/// `F10`: arrasto do CV com recalculo ao vivo (todos os quadros agrupados num só Undo).
pub fn drag_cv(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) {
    let CanvasInteraction::DraggingBSplineCv {
        entity_id,
        idx,
        started,
    } = ctx.ui_state.interaction
    else {
        return;
    };
    let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
    let Some(meta) = ctx
        .app
        .active_tab()
        .doc
        .entity(entity_id)
        .and_then(|e| e.bspline_meta())
        .cloned()
    else {
        return;
    };
    let mut cvs = meta.control_points;
    let Some(cv) = cvs.get_mut(idx) else {
        return;
    };
    cv.pos = snapped;
    let res = ctx.app.update_bspline(UpdateBSplineReq {
        entity_id,
        control_points: cvs,
        closed: meta.closed,
        merge_with_previous: started,
    });
    match res {
        Ok(_) => {
            ctx.ui_state.interaction = CanvasInteraction::DraggingBSplineCv {
                entity_id,
                idx,
                started: true,
            };
        }
        Err(e) => ctx.ui_state.notify(ToastLevel::Warn, e),
    }
}

/// `F10`: clique seleciona um CV. Retorna `true` quando a B-Spline consumiu o clique.
pub fn f10_clicked(ctx: &mut ToolInputCtx<'_>, pos: Pos2) -> bool {
    let Some((id, meta)) = f10_target(ctx.app, ctx.ui_state) else {
        return false;
    };
    match hit_cv(&meta, ctx.ui_state, ctx.viewport, pos) {
        Some(idx) => {
            ctx.ui_state.bspline_selected_cv = Some((id, idx));
            ctx.ui_state.selected_nodes.clear();
            ctx.ui_state.selected_node = None;
            ctx.ui_state.selected_seg = None;
            true
        }
        None => {
            ctx.ui_state.bspline_selected_cv = None;
            false
        }
    }
}

/// Aplica uma edição de CVs da `F10` (1 passo de Undo) e mantém o CV ativo.
fn apply_f10_edit(
    app: &mut AppState,
    ui_state: &mut UiState,
    id: u64,
    meta: BSplineMeta,
    active: usize,
) {
    let res = app.update_bspline(UpdateBSplineReq {
        entity_id: id,
        control_points: meta.control_points,
        closed: meta.closed,
        merge_with_previous: false,
    });
    match res {
        Ok(_) => ui_state.bspline_selected_cv = Some((id, active)),
        Err(e) => ui_state.notify(ToastLevel::Warn, e),
    }
}

/// Teclas da `F10` em B-Splines: `Tab`/`Shift+Tab`, `Num +`/`Num −` e `V`.
pub fn handle_f10_keys(ctx: &egui::Context, app: &mut AppState, ui_state: &mut UiState) -> bool {
    if !matches!(ui_state.interaction, CanvasInteraction::Idle) {
        return false;
    }
    let Some((id, mut meta)) = f10_target(app, ui_state) else {
        return false;
    };
    let n = meta.control_points.len();
    let cur = ui_state
        .bspline_selected_cv
        .filter(|(eid, i)| *eid == id && *i < n)
        .map(|(_, i)| i);
    let (tab_rev, tab, plus, minus, v) = ctx.input_mut(|i| {
        let rev = i.consume_shortcut(&KeyboardShortcut::new(Modifiers::SHIFT, Key::Tab));
        let fwd = !rev && i.consume_shortcut(&KeyboardShortcut::new(Modifiers::NONE, Key::Tab));
        let plus = i.consume_shortcut(&KeyboardShortcut::new(Modifiers::NONE, Key::Plus))
            || i.consume_shortcut(&KeyboardShortcut::new(Modifiers::SHIFT, Key::Plus))
            || i.consume_shortcut(&KeyboardShortcut::new(Modifiers::SHIFT, Key::Equals));
        let minus = i.consume_shortcut(&KeyboardShortcut::new(Modifiers::NONE, Key::Minus));
        let v =
            cur.is_some() && i.consume_shortcut(&KeyboardShortcut::new(Modifiers::NONE, Key::V));
        (rev, fwd, plus, minus, v)
    });
    if tab || tab_rev {
        let next = match cur {
            None if tab_rev => n - 1,
            None => 0,
            Some(i) if tab_rev => (i + n - 1) % n,
            Some(i) => (i + 1) % n,
        };
        ui_state.bspline_selected_cv = Some((id, next));
        return true;
    }
    if plus {
        let after = cur.unwrap_or(n - 1);
        match meta.insert_after(after) {
            Ok(at) => apply_f10_edit(app, ui_state, id, meta, at),
            Err(e) => ui_state.notify(ToastLevel::Warn, e.to_string()),
        }
        return true;
    }
    if minus {
        let Some(i) = cur else {
            ui_state.notify(ToastLevel::Info, "Selecione um CV (Tab) para remover");
            return true;
        };
        match meta.remove(i) {
            Ok(()) => {
                let next = i.min(meta.control_points.len().saturating_sub(1));
                apply_f10_edit(app, ui_state, id, meta, next);
            }
            Err(e) => ui_state.notify(ToastLevel::Warn, e.to_string()),
        }
        return true;
    }
    if v {
        if let Some(i) = cur {
            if meta.toggle_clamped(i).is_ok() {
                apply_f10_edit(app, ui_state, id, meta, i);
            }
        }
        return true;
    }
    false
}

/// Cursor ao pairar sobre CVs (`F10`) ou pontas extensíveis (ferramenta B-Spline).
pub fn hover_cursor(
    app: &AppState,
    ui_state: &UiState,
    viewport: Rect,
    pos: Pos2,
) -> Option<CursorIcon> {
    if let Some((_, meta)) = f10_target(app, ui_state) {
        return hit_cv(&meta, ui_state, viewport, pos).map(|_| CursorIcon::Grab);
    }
    if ui_state.active_tool == ToolKind::BSpline
        && extension_target(app, ui_state, viewport, pos).is_some()
    {
        return Some(CursorIcon::Copy);
    }
    None
}

// ---------------------------------------------------------------------------
// Desenho
// ---------------------------------------------------------------------------

fn dashed_polyline(painter: &egui::Painter, pts: &[Pos2], closed: bool, stroke: Stroke) {
    const DASH: f32 = 6.0;
    const GAP: f32 = 4.0;
    let mut segs: Vec<(Pos2, Pos2)> = pts.windows(2).map(|w| (w[0], w[1])).collect();
    if closed && pts.len() > 2 {
        segs.push((pts[pts.len() - 1], pts[0]));
    }
    for (a, b) in segs {
        let len = a.distance(b);
        if len < 0.5 {
            continue;
        }
        let dir = (b - a) / len;
        let mut t = 0.0;
        while t < len {
            let e = (t + DASH).min(len);
            painter.line_segment([a + dir * t, a + dir * e], stroke);
            t += DASH + GAP;
        }
    }
}

fn draw_cv_markers(
    painter: &egui::Painter,
    ui_state: &UiState,
    viewport: Rect,
    cvs: &[BSplineCv],
    active: Option<usize>,
) {
    let pal = theme::palette(ui_state.dark_theme);
    for (i, cv) in cvs.iter().enumerate() {
        let p = ui_state.camera.world_to_screen(cv.pos, viewport);
        let is_active = active == Some(i);
        if cv.clamped {
            let r = Rect::from_center_size(p, Vec2::splat(if is_active { 9.0 } else { 7.0 }));
            painter.rect_filled(r, 1.0, pal.gold_primary);
            painter.rect_stroke(
                r,
                1.0,
                Stroke::new(1.0, pal.bg_obsidian),
                egui::StrokeKind::Outside,
            );
        } else {
            painter.circle_filled(p, if is_active { 5.0 } else { 3.8 }, pal.bg_obsidian);
            painter.circle_stroke(
                p,
                if is_active { 5.0 } else { 3.8 },
                Stroke::new(1.6, pal.state_preview),
            );
        }
        if is_active {
            painter.circle_stroke(p, 9.0, Stroke::new(1.4, pal.state_preview));
        }
    }
}

/// Prévia do desenho em curso: polígono de controle tracejado `#38BDF8`, curva e CVs.
pub fn draw_overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) {
    let CanvasInteraction::DrawingBSpline {
        cvs,
        explicit,
        cur_world,
        extend,
        rmb_anchor,
    } = &ui_state.interaction
    else {
        return;
    };
    let pal = theme::palette(ui_state.dark_theme);
    let closing = can_close_at(app, ui_state, cvs, *extend, *cur_world);
    let placed = combined_cvs(app, cvs, *extend);
    // Cursor como próximo CV (prévia viva, mesmas regras do clique), exceto ao fechar/transladar.
    let (mut pv_cvs, mut pv_ex) = (cvs.clone(), explicit.clone());
    if !closing && rmb_anchor.is_none() {
        push_cv(&mut pv_cvs, &mut pv_ex, *cur_world, extend.is_none());
    }
    let preview = combined_cvs(app, &pv_cvs, *extend);
    let poly: Vec<Pos2> = preview
        .iter()
        .map(|c| ui_state.camera.world_to_screen(c.pos, viewport))
        .collect();
    dashed_polyline(painter, &poly, closing, Stroke::new(1.2, pal.state_preview));
    let curve = if closing {
        let mut closed_cvs = placed.clone();
        for cv in &mut closed_cvs {
            cv.clamped = false;
        }
        BSplineMeta::new(closed_cvs, true).and_then(|m| m.build_path())
    } else {
        BSplineMeta::new(preview.clone(), false).and_then(|m| m.build_path())
    };
    if let Ok(path) = curve {
        let flat = path.flatten(0.2);
        super::draw_flat_polylines(
            painter,
            viewport,
            &ui_state.camera,
            &flat,
            None,
            Stroke::new(1.8, pal.gold_primary),
        );
    }
    draw_cv_markers(painter, ui_state, viewport, &placed, None);
    if let Some(first) = closing_cv(app, cvs, *extend) {
        let p = ui_state.camera.world_to_screen(first, viewport);
        let col = if closing {
            pal.state_ready
        } else {
            pal.state_preview.gamma_multiply(0.6)
        };
        painter.circle_stroke(p, CLOSE_HIT_PX, Stroke::new(1.3, col));
    }
    let total = placed.len();
    let mode = if rmb_anchor.is_some() {
        "movendo CVs".to_string()
    } else if closing {
        "clique/Espaço fecha".to_string()
    } else {
        format!(
            "último: {}",
            match placed.last() {
                Some(c) if c.clamped => "ancorado",
                Some(_) => "flutuante",
                None => "—",
            }
        )
    };
    draw_live_hud(
        ui,
        painter,
        &format!(
            "B-Spline · {total} CV · {mode} · V ancora/flutua · ⌫ remove · Espaço fecha/adiciona · Enter conclui · Esc cancela"
        ),
    );
}

/// Overlays persistentes: CVs da B-Spline na `F10` e pontas extensíveis na ferramenta.
pub fn draw_persistent_overlay(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) {
    let pal = theme::palette(ui_state.dark_theme);
    if let Some((id, meta)) = f10_target(app, ui_state) {
        let poly: Vec<Pos2> = meta
            .control_points
            .iter()
            .map(|c| ui_state.camera.world_to_screen(c.pos, viewport))
            .collect();
        dashed_polyline(
            painter,
            &poly,
            meta.closed,
            Stroke::new(1.2, pal.state_preview),
        );
        let active = ui_state
            .bspline_selected_cv
            .filter(|(eid, _)| *eid == id)
            .map(|(_, i)| i);
        draw_cv_markers(painter, ui_state, viewport, &meta.control_points, active);
        return;
    }
    if ui_state.active_tool != ToolKind::BSpline
        || !matches!(ui_state.interaction, CanvasInteraction::Idle)
    {
        return;
    }
    let doc = &app.active_tab().doc;
    for &id in &ui_state.selected_ids {
        let Some(meta) = doc.entity(id).and_then(|e| e.bspline_meta()) else {
            continue;
        };
        let poly: Vec<Pos2> = meta
            .control_points
            .iter()
            .map(|c| ui_state.camera.world_to_screen(c.pos, viewport))
            .collect();
        dashed_polyline(
            painter,
            &poly,
            meta.closed,
            Stroke::new(1.0, pal.state_preview.gamma_multiply(0.7)),
        );
        if !meta.closed {
            for p in [poly.first(), poly.last()].into_iter().flatten() {
                painter.circle_stroke(*p, CV_HIT_PX, Stroke::new(1.3, pal.state_preview));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_and_pop_keep_first_and_last_clamped_and_respect_explicit_v() {
        let mut cvs = Vec::new();
        let mut ex = Vec::new();
        push_cv(&mut cvs, &mut ex, Point2::new(0.0, 0.0), true);
        push_cv(&mut cvs, &mut ex, Point2::new(10.0, 0.0), true);
        push_cv(&mut cvs, &mut ex, Point2::new(20.0, 5.0), true);
        let flags: Vec<bool> = cvs.iter().map(|c| c.clamped).collect();
        assert_eq!(flags, vec![true, false, true]);
        // Duplicate point (double click) is ignored.
        push_cv(&mut cvs, &mut ex, Point2::new(20.0, 5.0), true);
        assert_eq!(cvs.len(), 3);
        // V on the last CV makes it explicit: it stays clamped when the next CV arrives.
        ex[2] = true;
        push_cv(&mut cvs, &mut ex, Point2::new(30.0, 0.0), true);
        let flags: Vec<bool> = cvs.iter().map(|c| c.clamped).collect();
        assert_eq!(flags, vec![true, false, true, true]);
        // Backspace: the new last CV becomes the clamped end again.
        pop_cv(&mut cvs, &mut ex);
        pop_cv(&mut cvs, &mut ex);
        assert_eq!(cvs.len(), 2);
        assert!(cvs[1].clamped);
        assert_eq!(ex.len(), 2);
    }
}

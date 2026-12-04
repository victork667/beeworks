//! Barra de Propriedades das primitivas paramétricas: Retângulo, Elipse/Arco/Setor e
//! Polígono/Estrela/Estrela Complexa (Fase 04) + Formas Comuns, Impacto e B-Spline (Fase 05).
//!
//! Regras (fidelidade Corel):
//! - Sem seleção compatível, os controles editam os **padrões da ferramenta** ativa.
//! - Com elipses/polígonos paramétricos selecionados, os controles editam a seleção **ao vivo**
//!   (arrasto contínuo de um campo = 1 passo de Undo) e exibem `—` quando os valores divergem.
//! - Com uma ferramenta de forma ativa, a edição da seleção também atualiza o padrão da
//!   ferramenta (a próxima forma nasce igual à última ajustada).

use super::bars::{icon_toggle_btn, prop_flat_btn, prop_input_scope, v_divider};
use super::icons::StdIcon;
use crate::theme::BeePalette;
use crate::tools::shapes_core;
use crate::ui_state::{ToastLevel, ToolKind, UiState};
use bw_app::{
    AppState, UpdateCommonShapeReq, UpdateEllipseArcReq, UpdateImpactReq, UpdatePolygonStarReq,
};
use bw_cad::{
    max_sharpness, BSplineMeta, CommonShapeKind, CommonShapeMeta, CornerStyle, EllipseMeta,
    EllipseMode, ImpactMeta, PolygonKind, PolygonStarMeta, PrimitiveKind, IMPACT_INNER_MAX_PCT,
    IMPACT_INNER_MIN_PCT, IMPACT_RAYS_MAX, IMPACT_RAYS_MIN, POLYGON_MAX_POINTS,
    STAR_MAX_SHARPNESS, STAR_MIN_SHARPNESS,
};
use eframe::egui::{self, RichText, Vec2};

/// Valor comum de uma seleção: `None` quando vazio ou divergente (exibido como `—`).
fn uniform<T: PartialEq + Copy>(mut it: impl Iterator<Item = T>) -> Option<T> {
    let first = it.next()?;
    it.all(|v| v == first).then_some(first)
}

fn uniform_f64(values: &[f64]) -> Option<f64> {
    let first = *values.first()?;
    values
        .iter()
        .all(|v| (v - first).abs() < 1e-6)
        .then_some(first)
}

/// Elipses paramétricas da seleção.
pub fn selected_ellipses(app: &AppState, ui_state: &UiState) -> Vec<(u64, EllipseMeta)> {
    let doc = &app.active_tab().doc;
    ui_state
        .selected_ids
        .iter()
        .filter_map(|&id| doc.entity(id))
        .filter(|e| !e.locked)
        .filter_map(|e| e.ellipse_meta().map(|m| (e.id, *m)))
        .collect()
}

/// Polígonos/estrelas paramétricos da seleção.
pub fn selected_polygons(app: &AppState, ui_state: &UiState) -> Vec<(u64, PolygonStarMeta)> {
    let doc = &app.active_tab().doc;
    ui_state
        .selected_ids
        .iter()
        .filter_map(|&id| doc.entity(id))
        .filter(|e| !e.locked)
        .filter_map(|e| e.polygon_meta().map(|m| (e.id, *m)))
        .collect()
}

/// Formas Comuns paramétricas selecionadas (desbloqueadas).
pub fn selected_common_shapes(app: &AppState, ui_state: &UiState) -> Vec<(u64, CommonShapeMeta)> {
    let doc = &app.active_tab().doc;
    ui_state
        .selected_ids
        .iter()
        .filter_map(|&id| doc.entity(id))
        .filter(|e| !e.locked)
        .filter_map(|e| e.common_shape_meta().map(|m| (e.id, *m)))
        .collect()
}

/// Impactos paramétricos selecionados (desbloqueados).
pub fn selected_impacts(app: &AppState, ui_state: &UiState) -> Vec<(u64, ImpactMeta)> {
    let doc = &app.active_tab().doc;
    ui_state
        .selected_ids
        .iter()
        .filter_map(|&id| doc.entity(id))
        .filter(|e| !e.locked)
        .filter_map(|e| e.impact_meta().map(|m| (e.id, *m)))
        .collect()
}

/// B-Splines paramétricas selecionadas.
pub fn selected_bsplines(app: &AppState, ui_state: &UiState) -> Vec<(u64, BSplineMeta)> {
    let doc = &app.active_tab().doc;
    ui_state
        .selected_ids
        .iter()
        .filter_map(|&id| doc.entity(id))
        .filter_map(|e| e.bspline_meta().map(|m| (e.id, m.clone())))
        .collect()
}

/// Tipo de primitiva associado à ferramenta (para o duplo clique no ícone).
pub fn primitive_kind_for_tool(tool: ToolKind) -> Option<PrimitiveKind> {
    match tool {
        ToolKind::Rect | ToolKind::Rect3Pt => Some(PrimitiveKind::Rectangle),
        ToolKind::Ellipse | ToolKind::Ellipse3Pt => Some(PrimitiveKind::Ellipse),
        ToolKind::Polygon | ToolKind::Star => Some(PrimitiveKind::Polygon),
        ToolKind::BSpline => Some(PrimitiveKind::BSpline),
        ToolKind::CommonShape => Some(PrimitiveKind::CommonShape),
        ToolKind::Impact => Some(PrimitiveKind::Impact),
        _ => None,
    }
}

/// Duplo clique no ícone da ferramenta: seleciona todas as formas equivalentes (Corel).
/// Retorna a quantidade selecionada.
pub fn select_all_of_tool_kind(app: &AppState, ui_state: &mut UiState, tool: ToolKind) -> usize {
    let Some(kind) = primitive_kind_for_tool(tool) else {
        return 0;
    };
    let ids = app.entity_ids_with_primitive(kind);
    let n = ids.len();
    let label = match kind {
        PrimitiveKind::Rectangle => "retângulo(s)",
        PrimitiveKind::Ellipse => "elipse(s)",
        PrimitiveKind::Polygon => "polígono(s)/estrela(s)",
        PrimitiveKind::BSpline => "B-Spline(s)",
        PrimitiveKind::CommonShape => "forma(s) comum(ns)",
        PrimitiveKind::Impact => "impacto(s)",
    };
    ui_state.selected_ids = ids;
    ui_state.clear_dim_selection();
    ui_state.set_active_tool(ToolKind::Select);
    ui_state.prop_buf.synced_hash = u64::MAX;
    if n == 0 {
        ui_state.notify(
            ToastLevel::Info,
            format!("Nenhum {label} paramétrico no documento"),
        );
    } else {
        ui_state.notify(ToastLevel::Info, format!("{n} {label} selecionado(s)"));
    }
    n
}

/// `merge_with_previous` de um widget de arrasto contínuo (1 passo de Undo por gesto).
pub(crate) fn merge_flag(resp: &egui::Response) -> bool {
    resp.dragged() && !resp.drag_started()
}

pub(crate) fn mixed_formatter(
    mixed: bool,
    decimals: usize,
) -> impl Fn(f64, std::ops::RangeInclusive<usize>) -> String {
    move |v, _| {
        if mixed {
            "—".to_string()
        } else {
            format!("{v:.decimals$}")
        }
    }
}

fn header(ui: &mut egui::Ui, pal: &BeePalette, text: &str) {
    ui.label(
        RichText::new(text)
            .color(pal.gold_hover)
            .strong()
            .size(11.0),
    );
}

fn muted(ui: &mut egui::Ui, pal: &BeePalette, text: &str) {
    ui.label(RichText::new(text).color(pal.ink_muted).size(11.0));
}

// ---------------------------------------------------------------------------
// Barras das ferramentas (sem seleção)
// ---------------------------------------------------------------------------

/// Barra da ferramenta ativa quando não há seleção. Retorna `true` se tratou a ferramenta.
pub fn show_tool_defaults_bar(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    ui_state: &mut UiState,
    factor: f64,
    unit_lbl: &str,
) -> bool {
    let tool = ui_state.active_tool;
    match tool {
        ToolKind::Rect | ToolKind::Rect3Pt => {
            header(ui, pal, tool.label());
            v_divider(ui, pal);
            muted(ui, pal, "Cantos:");
            let mut r = ui_state.tool_cfg.rect_corner_radius_mm * factor;
            prop_input_scope(ui, pal, |ui| {
                if ui
                    .add_sized(
                        Vec2::new(64.0, 22.0),
                        egui::DragValue::new(&mut r)
                            .range(0.0..=500.0 * factor)
                            .speed(0.25)
                            .fixed_decimals(2)
                            .suffix(format!(" {unit_lbl}")),
                    )
                    .on_hover_text("Raio de canto aplicado aos próximos retângulos (limitado a metade do menor lado)")
                    .changed()
                {
                    ui_state.tool_cfg.rect_corner_radius_mm = (r / factor).clamp(0.0, 500.0);
                }
            });
            corner_style_toggles(ui, pal, &mut ui_state.tool_cfg.rect_corner_style, |_| {});
            v_divider(ui, pal);
            hint(
                ui,
                pal,
                if tool == ToolKind::Rect3Pt {
                    "Arraste a base (Ctrl: 15°) · mova p/ altura · clique confirma · Esc cancela"
                } else {
                    "Ctrl: Quadrado · Shift: Do centro · Ctrl+Shift: Quadrado do centro"
                },
            );
            true
        }
        ToolKind::Ellipse | ToolKind::Ellipse3Pt => {
            header(ui, pal, tool.label());
            v_divider(ui, pal);
            let mut mode = ui_state.tool_cfg.ellipse_mode;
            if ellipse_mode_toggles(ui, pal, Some(mode), &mut mode) {
                ui_state.tool_cfg.ellipse_mode = mode;
            }
            v_divider(ui, pal);
            let enabled = ui_state.tool_cfg.ellipse_mode != EllipseMode::Full;
            let mut start = ui_state.tool_cfg.ellipse_start_deg;
            let mut end = ui_state.tool_cfg.ellipse_end_deg;
            let (rs, re) = angle_inputs(ui, pal, enabled, &mut start, &mut end, false, false);
            if rs.changed() {
                ui_state.tool_cfg.ellipse_start_deg = bw_cad::normalize_deg(start);
            }
            if re.changed() {
                ui_state.tool_cfg.ellipse_end_deg = bw_cad::normalize_deg(end);
            }
            if ui
                .add_enabled_ui(enabled, |ui| {
                    prop_flat_btn(
                        ui,
                        pal,
                        "Alterar Direção",
                        "Troca início e fim do arco/setor",
                    )
                })
                .inner
            {
                std::mem::swap(
                    &mut ui_state.tool_cfg.ellipse_start_deg,
                    &mut ui_state.tool_cfg.ellipse_end_deg,
                );
            }
            v_divider(ui, pal);
            hint(
                ui,
                pal,
                if tool == ToolKind::Ellipse3Pt {
                    "Arraste o eixo (Ctrl: 15°) · mova p/ semi-eixo · clique confirma"
                } else {
                    "Ctrl: Círculo · Shift: Do centro · Alça azul: Arco (fora) / Setor (dentro)"
                },
            );
            true
        }
        ToolKind::Polygon | ToolKind::Star => {
            header(ui, pal, "Polígono / Estrela (Y)");
            v_divider(ui, pal);
            let cur_kind = shapes_core::effective_polygon_kind(tool, &ui_state.tool_cfg);
            if let Some(kind) = polygon_kind_toggles(ui, pal, Some(cur_kind)) {
                apply_kind_to_tool_defaults(ui_state, kind);
            }
            v_divider(ui, pal);
            let kind =
                shapes_core::effective_polygon_kind(ui_state.active_tool, &ui_state.tool_cfg);
            let mut points = ui_state.tool_cfg.polygon_sides;
            let mut sharp = shapes_core::polygon_sharpness_for(kind, &ui_state.tool_cfg);
            let (rp, rs) = polygon_inputs(ui, pal, kind, &mut points, &mut sharp, false, false);
            if rp.changed() {
                set_tool_points(ui_state, kind, points);
            }
            if rs.as_ref().is_some_and(|r| r.changed()) {
                set_tool_sharpness(ui_state, kind, sharp);
            }
            v_divider(ui, pal);
            hint(
                ui,
                pal,
                "Ctrl: Regular · Shift: Do centro · Ctrl+Q: Converter em curvas",
            );
            true
        }
        _ => false,
    }
}

fn hint(ui: &mut egui::Ui, pal: &BeePalette, text: &str) {
    ui.label(RichText::new(text).color(pal.ink_secondary).size(10.5));
}

fn apply_kind_to_tool_defaults(ui_state: &mut UiState, kind: PolygonKind) {
    ui_state.tool_cfg.polygon_kind = kind;
    if kind == PolygonKind::Polygon && ui_state.active_tool == ToolKind::Star {
        ui_state.active_tool = ToolKind::Polygon;
    }
    let min = kind.min_points();
    if ui_state.tool_cfg.polygon_sides < min {
        ui_state.tool_cfg.polygon_sides = min;
    }
    clamp_tool_sharpness(ui_state);
}

fn set_tool_points(ui_state: &mut UiState, kind: PolygonKind, points: u32) {
    ui_state.tool_cfg.polygon_sides = points.clamp(kind.min_points(), POLYGON_MAX_POINTS);
    clamp_tool_sharpness(ui_state);
}

fn set_tool_sharpness(ui_state: &mut UiState, kind: PolygonKind, sharp: u32) {
    match kind {
        PolygonKind::Polygon => {}
        PolygonKind::Star => {
            ui_state.tool_cfg.star_sharpness = sharp.clamp(STAR_MIN_SHARPNESS, STAR_MAX_SHARPNESS)
        }
        PolygonKind::ComplexStar => {
            ui_state.tool_cfg.complex_star_sharpness =
                sharp.clamp(1, max_sharpness(kind, ui_state.tool_cfg.polygon_sides))
        }
    }
}

fn clamp_tool_sharpness(ui_state: &mut UiState) {
    let cfg = &mut ui_state.tool_cfg;
    cfg.star_sharpness = cfg
        .star_sharpness
        .clamp(STAR_MIN_SHARPNESS, STAR_MAX_SHARPNESS);
    let max_c = max_sharpness(
        PolygonKind::ComplexStar,
        cfg.polygon_sides.max(PolygonKind::ComplexStar.min_points()),
    );
    cfg.complex_star_sharpness = cfg.complex_star_sharpness.clamp(1, max_c);
}

// ---------------------------------------------------------------------------
// Widgets compartilhados
// ---------------------------------------------------------------------------

fn corner_style_toggles(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    style: &mut CornerStyle,
    mut on_change: impl FnMut(CornerStyle),
) {
    for (s, icon, tip) in [
        (
            CornerStyle::Fillet,
            StdIcon::CornerFillet,
            "Canto Arredondado (Fillet)",
        ),
        (
            CornerStyle::Scallop,
            StdIcon::CornerScallop,
            "Canto Côncavo (Scallop)",
        ),
        (
            CornerStyle::Chamfer,
            StdIcon::CornerChamfer,
            "Canto Chanfrado (Chamfer)",
        ),
    ] {
        if icon_toggle_btn(ui, pal, icon, *style == s, true, tip) {
            *style = s;
            on_change(s);
        }
    }
}

/// Alternadores Elipse/Setor/Arco. `current = None` indica seleção mista (nenhum realçado).
fn ellipse_mode_toggles(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    current: Option<EllipseMode>,
    out: &mut EllipseMode,
) -> bool {
    let mut changed = false;
    for (m, lbl, tip) in [
        (
            EllipseMode::Full,
            "Elipse",
            "Elipse Completa — reverte arco/setor sem recriar o objeto",
        ),
        (
            EllipseMode::Pie,
            "Setor",
            "Setor (pizza) fechado pelo centro",
        ),
        (EllipseMode::Arc, "Arco", "Arco aberto"),
    ] {
        let on = current == Some(m);
        if ui
            .selectable_label(
                on,
                RichText::new(lbl).size(11.0).color(if on {
                    pal.gold_hover
                } else {
                    pal.ink_primary
                }),
            )
            .on_hover_text(tip)
            .clicked()
            && !on
        {
            *out = m;
            changed = true;
        }
    }
    changed
}

fn angle_inputs(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    enabled: bool,
    start: &mut f64,
    end: &mut f64,
    start_mixed: bool,
    end_mixed: bool,
) -> (egui::Response, egui::Response) {
    let mut out = None;
    ui.add_enabled_ui(enabled, |ui| {
        prop_input_scope(ui, pal, |ui| {
            muted(ui, pal, "De:");
            let rs = ui
                .add_sized(
                    Vec2::new(58.0, 22.0),
                    egui::DragValue::new(start)
                        .range(0.0..=360.0)
                        .speed(0.5)
                        .custom_formatter(mixed_formatter(start_mixed, 1))
                        .suffix("°"),
                )
                .on_hover_text("Ângulo inicial (0° = 3h, anti-horário)");
            muted(ui, pal, "Até:");
            let re = ui
                .add_sized(
                    Vec2::new(58.0, 22.0),
                    egui::DragValue::new(end)
                        .range(0.0..=360.0)
                        .speed(0.5)
                        .custom_formatter(mixed_formatter(end_mixed, 1))
                        .suffix("°"),
                )
                .on_hover_text("Ângulo final (0° = 3h, anti-horário)");
            out = Some((rs, re));
        });
    });
    match out {
        Some(pair) => pair,
        None => {
            // `add_enabled_ui` sempre executa o fechamento; ramo apenas defensivo.
            let r = ui.label("");
            (r.clone(), r)
        }
    }
}

/// Alternadores Polígono/Estrela/Estrela Complexa. Retorna o tipo clicado (diferente do atual).
fn polygon_kind_toggles(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    current: Option<PolygonKind>,
) -> Option<PolygonKind> {
    let mut clicked = None;
    for (k, tip) in [
        (PolygonKind::Polygon, "Polígono regular (3 a 200 lados)"),
        (PolygonKind::Star, "Estrela (nitidez 1 a 99)"),
        (
            PolygonKind::ComplexStar,
            "Estrela Complexa (mín. 5 pontas; nitidez limitada pelas pontas)",
        ),
    ] {
        let on = current == Some(k);
        if ui
            .selectable_label(
                on,
                RichText::new(k.label()).size(11.0).color(if on {
                    pal.gold_hover
                } else {
                    pal.ink_primary
                }),
            )
            .on_hover_text(tip)
            .clicked()
            && !on
        {
            clicked = Some(k);
        }
    }
    clicked
}

/// Campos Pontas/Lados e Nitidez com limites dependentes do tipo.
fn polygon_inputs(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    kind: PolygonKind,
    points: &mut u32,
    sharp: &mut u32,
    points_mixed: bool,
    sharp_mixed: bool,
) -> (egui::Response, Option<egui::Response>) {
    let mut rp_out = None;
    let mut rs_out = None;
    prop_input_scope(ui, pal, |ui| {
        muted(ui, pal, "Pontas/Lados:");
        let rp = ui.add_sized(
            Vec2::new(52.0, 22.0),
            egui::DragValue::new(points)
                .range(kind.min_points()..=POLYGON_MAX_POINTS)
                .speed(0.15)
                .custom_formatter(mixed_formatter(points_mixed, 0)),
        );
        let rp = rp.on_hover_text(format!(
            "{} a {} ({})",
            kind.min_points(),
            POLYGON_MAX_POINTS,
            kind.label()
        ));
        rp_out = Some(rp);
        muted(ui, pal, "Nitidez:");
        let (min_s, max_s) = match kind {
            PolygonKind::Polygon => (0, 0),
            PolygonKind::Star => (STAR_MIN_SHARPNESS, STAR_MAX_SHARPNESS),
            PolygonKind::ComplexStar => (1, max_sharpness(kind, (*points).max(kind.min_points()))),
        };
        let enabled = kind.uses_sharpness() && max_s > min_s;
        let rs = ui
            .add_enabled_ui(kind.uses_sharpness(), |ui| {
                let mut shown = if kind.uses_sharpness() { *sharp } else { 0 };
                let r = ui.add_sized(
                    Vec2::new(46.0, 22.0),
                    egui::DragValue::new(&mut shown)
                        .range(min_s..=max_s)
                        .speed(if kind == PolygonKind::Star { 0.4 } else { 0.08 })
                        .custom_formatter(mixed_formatter(sharp_mixed, 0)),
                );
                let r = r.on_hover_text(match kind {
                    PolygonKind::Polygon => "Nitidez indisponível para polígono".to_string(),
                    _ if !enabled => format!("Nitidez fixa em {min_s} com {} pontas", *points),
                    _ => format!("{min_s} a {max_s}"),
                });
                if kind.uses_sharpness() {
                    *sharp = shown;
                }
                r
            })
            .inner;
        rs_out = Some(rs);
    });
    let rp = rp_out.unwrap_or_else(|| ui.label(""));
    (rp, rs_out)
}

// ---------------------------------------------------------------------------
// Seção da seleção (Pick ou ferramenta de forma com objeto selecionado)
// ---------------------------------------------------------------------------

/// Controles paramétricos da seleção (elipses e/ou polígonos). Não faz nada sem primitivas.
pub fn show_selection_primitive_section(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
) {
    let ellipses = selected_ellipses(app, ui_state);
    if !ellipses.is_empty() {
        v_divider(ui, pal);
        show_ellipse_selection(ui, pal, app, ui_state, &ellipses);
    }
    let polygons = selected_polygons(app, ui_state);
    if !polygons.is_empty() {
        v_divider(ui, pal);
        show_polygon_selection(ui, pal, app, ui_state, &polygons);
    }
    let shapes = selected_common_shapes(app, ui_state);
    if !shapes.is_empty() {
        v_divider(ui, pal);
        show_common_shape_selection(ui, pal, app, ui_state, &shapes);
    }
    let impacts = selected_impacts(app, ui_state);
    if !impacts.is_empty() {
        v_divider(ui, pal);
        show_impact_selection(ui, pal, app, ui_state, &impacts);
    }
    let splines = selected_bsplines(app, ui_state);
    if !splines.is_empty() {
        v_divider(ui, pal);
        let total: usize = splines.iter().map(|(_, m)| m.control_points.len()).sum();
        let closed = uniform(splines.iter().map(|(_, m)| m.closed));
        let kind = match closed {
            Some(true) => "fechada",
            Some(false) => "aberta",
            None => "—",
        };
        muted(ui, pal, &format!("B-Spline {kind} · {total} CVs"));
        hint(ui, pal, "F10 edita os CVs · Ctrl+Q converte em curvas");
    }
}

/// Rótulo do tipo de Forma Comum.
pub fn common_shape_label(k: CommonShapeKind) -> &'static str {
    match k {
        CommonShapeKind::Arrow => "Seta Direcional",
        CommonShapeKind::Heart => "Coração",
        CommonShapeKind::Badge => "Crachá / Escudo",
        CommonShapeKind::Cross => "Cruz Técnica",
        CommonShapeKind::HexBolt => "Porca Sextavada (com furo)",
        CommonShapeKind::Banner => "Faixa / Etiqueta",
    }
}

/// Combo de tipo de Forma Comum (`mixed` exibe "—"). Retorna o tipo escolhido.
pub fn common_shape_combo(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    id_salt: &str,
    current: Option<CommonShapeKind>,
) -> Option<CommonShapeKind> {
    let mut picked = None;
    prop_input_scope(ui, pal, |ui| {
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(current.map_or("—", common_shape_label))
            .height(22.0)
            .show_ui(ui, |ui| {
                for k in CommonShapeKind::ALL {
                    if ui
                        .selectable_label(current == Some(k), common_shape_label(k))
                        .clicked()
                    {
                        picked = Some(k);
                    }
                }
            });
    });
    picked
}

/// Glifo editável por tipo: rótulos dos eixos (vazio = eixo fixo) e limites em %.
fn glyph_axes(kind: CommonShapeKind) -> [(&'static str, f64, f64); 2] {
    let [x0, x1, y0, y1] = kind.glyph_bounds();
    let label = |lbl: &'static str, a: f64, b: f64| if (b - a).abs() < 1e-9 { ("", a, b) } else { (lbl, a, b) };
    match kind {
        CommonShapeKind::Arrow => [label("Cabeça:", x0, x1), label("Haste:", y0, y1)],
        CommonShapeKind::Heart => [label("", x0, x1), label("Fenda:", y0, y1)],
        CommonShapeKind::Badge => [label("Chanfro:", x0, x1), label("Ombro:", y0, y1)],
        CommonShapeKind::Cross => [label("Braço X:", x0, x1), label("Braço Y:", y0, y1)],
        CommonShapeKind::HexBolt => [label("Furo:", x0, x1), label("", y0, y1)],
        CommonShapeKind::Banner => [label("Recorte:", x0, x1), label("", y0, y1)],
    }
}

fn show_common_shape_selection(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
    shapes: &[(u64, CommonShapeMeta)],
) {
    let ids: Vec<u64> = shapes.iter().map(|(id, _)| *id).collect();
    let kind_u = uniform(shapes.iter().map(|(_, m)| m.kind));
    if let Some(k) = common_shape_combo(ui, pal, "common_shape_selection", kind_u) {
        ui_state.tool_cfg.common_shape = k;
        if let Err(e) = app.update_common_shape_params(UpdateCommonShapeReq {
            ids: ids.clone(),
            kind: Some(k),
            glyph: None,
            glyph_axis: None,
            merge_with_previous: false,
        }) {
            ui_state.notify(ToastLevel::Warn, e);
        }
        return;
    }
    // Ajuste paramétrico do glifo (mesmo efeito da alça amarela/ciano no canvas).
    let Some(kind) = kind_u else {
        hint(ui, pal, "Tipos mistos: escolha um tipo para ajustar o glifo");
        return;
    };
    let gx: Vec<f64> = shapes.iter().map(|(_, m)| m.glyph[0]).collect();
    let gy: Vec<f64> = shapes.iter().map(|(_, m)| m.glyph[1]).collect();
    let cur = [uniform_f64(&gx), uniform_f64(&gy)];
    for (axis, (label, lo, hi)) in glyph_axes(kind).into_iter().enumerate() {
        if label.is_empty() {
            continue;
        }
        muted(ui, pal, label);
        let mixed = cur[axis].is_none();
        let mut pct = cur[axis].unwrap_or(shapes[0].1.glyph[axis]) * 100.0;
        let mut changed = None;
        prop_input_scope(ui, pal, |ui| {
            let resp = ui.add_sized(
                Vec2::new(56.0, 22.0),
                egui::DragValue::new(&mut pct)
                    .range(lo * 100.0..=hi * 100.0)
                    .speed(0.5)
                    .suffix("%")
                    .custom_formatter(mixed_formatter(mixed, 0)),
            );
            if resp.changed() {
                changed = Some(merge_flag(&resp));
            }
        });
        if let Some(merge) = changed {
            // Toda a seleção e todo o arrasto = 1 passo de Undo.
            if let Err(e) = app.update_common_shape_params(UpdateCommonShapeReq {
                ids: ids.clone(),
                kind: None,
                glyph: None,
                glyph_axis: Some((axis, pct / 100.0)),
                merge_with_previous: merge,
            }) {
                ui_state.notify(ToastLevel::Warn, e);
            }
        }
    }
}

fn show_impact_selection(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
    impacts: &[(u64, ImpactMeta)],
) {
    let ids: Vec<u64> = impacts.iter().map(|(id, _)| *id).collect();
    let rays_u = uniform(impacts.iter().map(|(_, m)| m.rays));
    let inner: Vec<f64> = impacts.iter().map(|(_, m)| m.inner_pct).collect();
    let inner_u = uniform_f64(&inner);
    let mut rays = rays_u.unwrap_or(impacts[0].1.rays);
    let mut pct = inner_u.unwrap_or(impacts[0].1.inner_pct);
    let mut req = UpdateImpactReq {
        ids,
        rays: None,
        inner_pct: None,
        merge_with_previous: false,
    };
    muted(ui, pal, "Raios:");
    prop_input_scope(ui, pal, |ui| {
        let resp = ui.add_sized(
            Vec2::new(52.0, 22.0),
            egui::DragValue::new(&mut rays)
                .range(IMPACT_RAYS_MIN..=IMPACT_RAYS_MAX)
                .speed(0.25)
                .custom_formatter(mixed_formatter(rays_u.is_none(), 0)),
        );
        if resp.changed() {
            req.rays = Some(rays);
            req.merge_with_previous = merge_flag(&resp);
        }
    });
    muted(ui, pal, "Miolo:");
    prop_input_scope(ui, pal, |ui| {
        let resp = ui.add_sized(
            Vec2::new(56.0, 22.0),
            egui::DragValue::new(&mut pct)
                .range(IMPACT_INNER_MIN_PCT..=IMPACT_INNER_MAX_PCT)
                .speed(0.5)
                .suffix("%")
                .custom_formatter(mixed_formatter(inner_u.is_none(), 0)),
        );
        if resp.changed() {
            req.inner_pct = Some(pct);
            req.merge_with_previous = merge_flag(&resp);
        }
    });
    if req.rays.is_some() || req.inner_pct.is_some() {
        if let Some(r) = req.rays {
            ui_state.tool_cfg.impact_rays = r as usize;
        }
        if let Some(p) = req.inner_pct {
            ui_state.tool_cfg.impact_inner_pct = p;
        }
        if let Err(e) = app.update_impact_params(req) {
            ui_state.notify(ToastLevel::Warn, e);
        }
    }
}

fn shape_tool_active(ui_state: &UiState) -> bool {
    shapes_core::is_shape_core_tool(ui_state.active_tool)
}

fn show_ellipse_selection(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
    ellipses: &[(u64, EllipseMeta)],
) {
    let ids: Vec<u64> = ellipses.iter().map(|(id, _)| *id).collect();
    let mode_u = uniform(ellipses.iter().map(|(_, m)| m.mode));
    let starts: Vec<f64> = ellipses.iter().map(|(_, m)| m.start_deg).collect();
    let ends: Vec<f64> = ellipses.iter().map(|(_, m)| m.end_deg).collect();
    let start_u = uniform_f64(&starts);
    let end_u = uniform_f64(&ends);

    let mut req = UpdateEllipseArcReq {
        ids: ids.clone(),
        mode: None,
        start_deg: None,
        end_deg: None,
        swap_direction: false,
        merge_with_previous: false,
    };
    let mut fire = false;

    let mut new_mode = mode_u.unwrap_or(EllipseMode::Full);
    if ellipse_mode_toggles(ui, pal, mode_u, &mut new_mode) {
        req.mode = Some(new_mode);
        fire = true;
    }
    if mode_u.is_none() {
        ui.label(
            RichText::new("—")
                .monospace()
                .strong()
                .color(pal.gold_hover)
                .size(11.5),
        )
        .on_hover_text("Tipos de elipse divergentes na seleção");
    }
    let any_arc = ellipses.iter().any(|(_, m)| m.mode != EllipseMode::Full);
    let mut start = start_u.unwrap_or(starts[0]);
    let mut end = end_u.unwrap_or(ends[0]);
    let (rs, re) = angle_inputs(
        ui,
        pal,
        any_arc,
        &mut start,
        &mut end,
        start_u.is_none(),
        end_u.is_none(),
    );
    if rs.changed() {
        req.start_deg = Some(start);
        req.merge_with_previous = merge_flag(&rs);
        fire = true;
    }
    if re.changed() {
        req.end_deg = Some(end);
        req.merge_with_previous = merge_flag(&re);
        fire = true;
    }
    if ui
        .add_enabled_ui(any_arc, |ui| {
            prop_flat_btn(
                ui,
                pal,
                "Alterar Direção",
                "Troca início e fim: o arco/setor passa a cobrir o trecho complementar",
            )
        })
        .inner
    {
        req.swap_direction = true;
        fire = true;
    }
    if fire {
        match app.update_ellipse_arc_params(req) {
            Ok(_) => {
                if shape_tool_active(ui_state) {
                    if let Some((_, m)) = selected_ellipses(app, ui_state).first() {
                        ui_state.tool_cfg.ellipse_mode = m.mode;
                        ui_state.tool_cfg.ellipse_start_deg = m.start_deg;
                        ui_state.tool_cfg.ellipse_end_deg = m.end_deg;
                    }
                }
                ui_state.prop_buf.synced_hash = u64::MAX;
            }
            Err(e) => ui_state.notify(ToastLevel::Warn, e),
        }
    }
}

fn show_polygon_selection(
    ui: &mut egui::Ui,
    pal: &BeePalette,
    app: &mut AppState,
    ui_state: &mut UiState,
    polygons: &[(u64, PolygonStarMeta)],
) {
    let ids: Vec<u64> = polygons.iter().map(|(id, _)| *id).collect();
    let kind_u = uniform(polygons.iter().map(|(_, m)| m.kind));
    let points_u = uniform(polygons.iter().map(|(_, m)| m.points));
    let sharp_u = uniform(polygons.iter().map(|(_, m)| m.sharpness));

    let mut req = UpdatePolygonStarReq {
        ids,
        kind: None,
        points: None,
        sharpness: None,
        merge_with_previous: false,
    };
    let mut fire = false;

    if let Some(k) = polygon_kind_toggles(ui, pal, kind_u) {
        req.kind = Some(k);
        // Ao entrar em Estrela/Estrela Complexa, parte do padrão da ferramenta (limitado).
        req.sharpness = match k {
            PolygonKind::Polygon => None,
            PolygonKind::Star => Some(ui_state.tool_cfg.star_sharpness),
            PolygonKind::ComplexStar => Some(ui_state.tool_cfg.complex_star_sharpness),
        };
        fire = true;
    }
    if kind_u.is_none() {
        ui.label(
            RichText::new("—")
                .monospace()
                .strong()
                .color(pal.gold_hover)
                .size(11.5),
        )
        .on_hover_text("Tipos de polígono divergentes na seleção");
    }
    // Limites do tipo mais restritivo da seleção quando ela é mista.
    let kind_for_limits = kind_u.unwrap_or_else(|| {
        if polygons
            .iter()
            .any(|(_, m)| m.kind == PolygonKind::ComplexStar)
        {
            PolygonKind::ComplexStar
        } else {
            PolygonKind::Star
        }
    });
    let mut points = points_u.unwrap_or(polygons[0].1.points);
    let mut sharp = sharp_u.unwrap_or(polygons[0].1.sharpness);
    let (rp, rs) = polygon_inputs(
        ui,
        pal,
        kind_for_limits,
        &mut points,
        &mut sharp,
        points_u.is_none(),
        sharp_u.is_none(),
    );
    if rp.changed() {
        req.points = Some(points);
        req.merge_with_previous = merge_flag(&rp);
        fire = true;
    }
    if let Some(rs) = rs.filter(|r| r.changed()) {
        req.sharpness = Some(sharp);
        req.merge_with_previous = merge_flag(&rs);
        fire = true;
    }
    if fire {
        match app.update_polygon_star_params(req) {
            Ok(_) => {
                if shape_tool_active(ui_state) {
                    if let Some((_, m)) = selected_polygons(app, ui_state).first() {
                        ui_state.tool_cfg.polygon_kind = m.kind;
                        ui_state.tool_cfg.polygon_sides = m.points;
                        match m.kind {
                            PolygonKind::Polygon => {}
                            PolygonKind::Star => ui_state.tool_cfg.star_sharpness = m.sharpness,
                            PolygonKind::ComplexStar => {
                                ui_state.tool_cfg.complex_star_sharpness = m.sharpness
                            }
                        }
                        if m.kind == PolygonKind::Polygon && ui_state.active_tool == ToolKind::Star
                        {
                            ui_state.active_tool = ToolKind::Polygon;
                        }
                    }
                }
                ui_state.prop_buf.synced_hash = u64::MAX;
            }
            Err(e) => ui_state.notify(ToastLevel::Warn, e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_detects_mixed_values() {
        assert_eq!(uniform([3u32, 3, 3].into_iter()), Some(3));
        assert_eq!(uniform([3u32, 4].into_iter()), None);
        assert_eq!(uniform(std::iter::empty::<u32>()), None);
        assert_eq!(uniform_f64(&[10.0, 10.0 + 1e-9]), Some(10.0));
        assert_eq!(uniform_f64(&[10.0, 11.0]), None);
    }

    #[test]
    fn tool_kind_maps_to_primitive_kind() {
        assert_eq!(
            primitive_kind_for_tool(ToolKind::Rect3Pt),
            Some(PrimitiveKind::Rectangle)
        );
        assert_eq!(
            primitive_kind_for_tool(ToolKind::Ellipse),
            Some(PrimitiveKind::Ellipse)
        );
        assert_eq!(
            primitive_kind_for_tool(ToolKind::Star),
            Some(PrimitiveKind::Polygon)
        );
        assert_eq!(primitive_kind_for_tool(ToolKind::Spiral), None);
    }

    #[test]
    fn tool_defaults_keep_complex_star_points_and_sharpness_in_bounds() {
        let mut ui_state = UiState {
            active_tool: ToolKind::Polygon,
            ..Default::default()
        };
        ui_state.tool_cfg.polygon_sides = 3;
        apply_kind_to_tool_defaults(&mut ui_state, PolygonKind::ComplexStar);
        assert_eq!(ui_state.tool_cfg.polygon_sides, 5);
        set_tool_sharpness(&mut ui_state, PolygonKind::ComplexStar, 50);
        assert_eq!(
            ui_state.tool_cfg.complex_star_sharpness,
            max_sharpness(PolygonKind::ComplexStar, 5)
        );
        set_tool_points(&mut ui_state, PolygonKind::ComplexStar, 2);
        assert_eq!(ui_state.tool_cfg.polygon_sides, 5);
        ui_state.active_tool = ToolKind::Star;
        apply_kind_to_tool_defaults(&mut ui_state, PolygonKind::Polygon);
        assert_eq!(ui_state.active_tool, ToolKind::Polygon);
    }
}

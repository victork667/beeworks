use crate::bspline::BSplineMeta;
use crate::corners::{linear_min_scale, round_sharp_corners_with, CornerOverride, CornerRounding};
use crate::geometry::{BBox2, Path2D, Point2, Result, Transform2D};
use crate::palette::swatch_for_pen;
use crate::primitives::{EllipseMeta, EntitySourceMeta, PolygonStarMeta, RectangleMeta};
use crate::special::{CommonShapeMeta, ImpactMeta};
use bw_protocol::{EngraveDirection, LaserError, LayerParams, WorkMode};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BedOrigin {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: u32,
    pub name: String,
    pub color_hex: String,
    pub params: LayerParams,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DitherAlgorithm {
    Threshold,
    #[default]
    FloydSteinberg,
    Atkinson,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RasterPipeline {
    pub brightness: f32,
    pub contrast: f32,
    pub invert: bool,
    pub dither: DitherAlgorithm,
    pub dot_size_mm: f64,
}

impl Default for RasterPipeline {
    fn default() -> Self {
        Self {
            brightness: 0.0,
            contrast: 1.0,
            invert: false,
            dither: DitherAlgorithm::FloydSteinberg,
            dot_size_mm: 0.1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RasterEntity {
    pub id: u64,
    pub layer_id: u32,
    pub pos_mm: Point2,
    pub width_mm: f64,
    pub height_mm: f64,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub dpi_x: f64,
    pub dpi_y: f64,
    pub grayscale: Vec<u8>,
    pub pipeline: RasterPipeline,
}

impl RasterEntity {
    pub fn bbox(&self) -> BBox2 {
        BBox2 {
            min_x: self.pos_mm.x,
            min_y: self.pos_mm.y,
            max_x: self.pos_mm.x + self.width_mm,
            max_y: self.pos_mm.y + self.height_mm,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub id: u64,
    pub layer_id: u32,
    pub group_id: Option<u64>,
    pub name: Option<String>,
    pub visible: bool,
    pub locked: bool,
    pub path: Path2D,
    #[serde(default)]
    pub corner_radii: Option<[f64; 4]>,
    #[serde(default)]
    pub corner_style: crate::nodes::CornerStyle,
    #[serde(default)]
    pub is_construction: bool,
    /// Origem paramétrica viva (Retângulo / Elipse-Arco-Setor / Polígono-Estrela).
    /// `None` = curva livre. Removida em `Ctrl+Q` e em qualquer edição livre de nós.
    #[serde(default)]
    pub source_meta: Option<EntitySourceMeta>,
    /// Arredondamento vivo dos cantos vivos (qualquer objeto exceto retângulo, que usa
    /// `corner_radii`). "Assado" na curva em `Ctrl+Q` / edição livre de nós.
    #[serde(default)]
    pub corner_round: Option<CornerRounding>,
}

impl Entity {
    /// Converte a entidade em curva pura: descarta raios de canto paramétricos e a meta viva.
    pub fn clear_parametric(&mut self) {
        self.corner_radii = None;
        self.source_meta = None;
        self.corner_round = None;
    }

    /// Aplica uma transformação afim mantendo a primitiva paramétrica coerente.
    ///
    /// A meta absorve a transformação (escalas ortogonais viram largura/altura/raios),
    /// os raios de canto acompanham a menor escala e a geometria é regenerada a partir
    /// da meta. Se a forma degenerar, a entidade passa a ser curva pura.
    pub fn apply_transform(&mut self, t: &Transform2D) {
        self.path.transform(t);
        if let Some(round) = self.corner_round.as_mut() {
            round.scale_radii(linear_min_scale(t));
            if let Some(base) = round.base.as_mut() {
                base.transform(t);
            }
        }
        let Some(meta) = self.source_meta.as_mut() else {
            if self.corner_round.is_some() && self.rebuild_from_meta().is_err() {
                self.clear_parametric();
            }
            return;
        };
        let Some(radius_scale) = meta.apply_transform(t) else {
            self.clear_parametric();
            return;
        };
        if let (Some(radii), Some(rect)) = (self.corner_radii.as_mut(), meta.as_rectangle()) {
            let max_r = rect.max_corner_radius();
            for r in radii.iter_mut() {
                *r = (*r * radius_scale).clamp(0.0, max_r);
            }
        }
        if self.rebuild_from_meta().is_err() {
            self.clear_parametric();
        }
    }

    /// Regenera `path` a partir de `source_meta` (sem efeito em curvas livres).
    pub fn rebuild_from_meta(&mut self) -> Result<()> {
        let source = match (&self.source_meta, &self.corner_round) {
            (Some(meta), _) => meta.build_path(self.corner_radii, self.corner_style)?,
            (
                None,
                Some(CornerRounding {
                    base: Some(base), ..
                }),
            ) => base.clone(),
            _ => return Ok(()),
        };
        self.path = match &self.corner_round {
            Some(round) if round.is_active() => {
                round_sharp_corners_with(&source, self.corner_style, |sp, n| round.radius_at(sp, n))
            }
            _ => source,
        };
        Ok(())
    }

    /// Geometria de origem antes do arredondamento vivo (meta ou curva base).
    pub fn unrounded_path(&self) -> Path2D {
        if let Some(meta) = &self.source_meta {
            if let Ok(p) = meta.build_path(self.corner_radii, self.corner_style) {
                return p;
            }
        }
        match &self.corner_round {
            Some(CornerRounding {
                base: Some(base), ..
            }) => base.clone(),
            _ => self.path.clone(),
        }
    }

    /// Raio padrão do arredondamento vivo (0 = cantos vivos).
    pub fn corner_round_radius(&self) -> f64 {
        self.corner_round.as_ref().map_or(0.0, |r| r.radius)
    }

    /// Raio vivo efetivo do canto `(subpath, nó)` da geometria de origem.
    pub fn corner_round_at(&self, subpath: usize, node: usize) -> f64 {
        self.corner_round
            .as_ref()
            .map_or(0.0, |r| r.radius_at(subpath, node))
    }

    /// Raios individuais do arredondamento vivo (vazio = todos iguais ao padrão).
    pub fn corner_round_overrides(&self) -> &[CornerOverride] {
        self.corner_round
            .as_ref()
            .map_or(&[][..], |r| r.overrides.as_slice())
    }

    /// Define o raio padrão **e** os raios individuais por canto (`Ctrl` + bolinha na `F10`).
    ///
    /// Retângulos seguem o sistema de 4 raios (`corner_radii`): recebem só o padrão.
    /// Sem nenhum raio positivo o arredondamento é removido.
    pub fn set_corner_rounding_detail(
        &mut self,
        radius: f64,
        overrides: Vec<CornerOverride>,
    ) -> Result<()> {
        if self.rectangle_meta().is_some() {
            return self.set_corner_rounding(radius);
        }
        let base = if self.source_meta.is_some() {
            None
        } else {
            Some(self.unrounded_path())
        };
        let next = CornerRounding {
            radius,
            base,
            overrides,
        }
        .normalized();
        if !next.is_active() {
            return self.set_corner_rounding(0.0);
        }
        self.corner_round = Some(next);
        self.rebuild_from_meta()
    }

    /// Define o arredondamento vivo de todos os cantos vivos (`radius <= 0` remove).
    ///
    /// Retângulos paramétricos usam os 4 raios de `corner_radii`; os demais objetos guardam
    /// a origem (meta ou curva base) e regeneram o caminho arredondado.
    pub fn set_corner_rounding(&mut self, radius: f64) -> Result<()> {
        let radius = if radius.is_finite() {
            radius.max(0.0)
        } else {
            0.0
        };
        if let Some(rect) = self.rectangle_meta() {
            let r = radius.min(rect.max_corner_radius());
            self.corner_radii = (r > 0.0).then_some([r; 4]);
            return self.rebuild_from_meta();
        }
        if radius <= 0.0 {
            let source = self.unrounded_path();
            self.corner_round = None;
            self.path = source;
            return Ok(());
        }
        let base = if self.source_meta.is_some() {
            None
        } else {
            Some(self.unrounded_path())
        };
        self.corner_round = Some(CornerRounding {
            radius,
            base,
            overrides: Vec::new(),
        });
        self.rebuild_from_meta()
    }

    /// Meta de B-Spline, se houver.
    pub fn bspline_meta(&self) -> Option<&BSplineMeta> {
        self.source_meta
            .as_ref()
            .and_then(EntitySourceMeta::as_bspline)
    }

    /// Meta de Forma Comum, se houver.
    pub fn common_shape_meta(&self) -> Option<&CommonShapeMeta> {
        self.source_meta
            .as_ref()
            .and_then(EntitySourceMeta::as_common_shape)
    }

    /// Meta de Impacto, se houver.
    pub fn impact_meta(&self) -> Option<&ImpactMeta> {
        self.source_meta
            .as_ref()
            .and_then(EntitySourceMeta::as_impact)
    }

    /// Meta de retângulo paramétrico, se houver.
    pub fn rectangle_meta(&self) -> Option<&RectangleMeta> {
        self.source_meta
            .as_ref()
            .and_then(EntitySourceMeta::as_rectangle)
    }

    /// Meta de elipse/arco/setor, se houver.
    pub fn ellipse_meta(&self) -> Option<&EllipseMeta> {
        self.source_meta
            .as_ref()
            .and_then(EntitySourceMeta::as_ellipse)
    }

    /// Meta de polígono/estrela, se houver.
    pub fn polygon_meta(&self) -> Option<&PolygonStarMeta> {
        self.source_meta
            .as_ref()
            .and_then(EntitySourceMeta::as_polygon)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub name: String,
    pub bed_width_mm: f64,
    pub bed_height_mm: f64,
    pub origin: BedOrigin,
    pub layers: Vec<Layer>,
    pub entities: Vec<Entity>,
    pub rasters: Vec<RasterEntity>,
    #[serde(default)]
    pub layer_presets: BTreeMap<u8, LayerParams>,
    next_entity_id: u64,
    next_group_id: u64,
}

fn default_layer_params(pen_index: u8, mode: WorkMode) -> LayerParams {
    let is_engrave = matches!(mode, WorkMode::Engrave | WorkMode::EngraveThenCut);
    LayerParams {
        pen_index,
        work_mode: mode,
        is_output: true,
        air_blow: true,
        use_laser1: true,
        use_laser2: false,
        speed_mms: if is_engrave { 300.0 } else { 25.0 },
        laser1_work_power_pct: if is_engrave { 25.0 } else { 70.0 },
        laser1_corner_power_pct: if is_engrave { 25.0 } else { 70.0 },
        laser2_work_power_pct: 0.0,
        laser2_corner_power_pct: 0.0,
        overlap_mm: 0.0,
        laser_on_delay_ms: 0.0,
        laser_off_delay_ms: 0.0,
        scan_gap_mm: 0.08,
        engrave_direction: EngraveDirection::XSwing,
    }
}

impl Document {
    pub fn new(name: impl Into<String>, bed_width_mm: f64, bed_height_mm: f64) -> Self {
        let mut doc = Self {
            name: name.into(),
            bed_width_mm: bed_width_mm.max(1.0),
            bed_height_mm: bed_height_mm.max(1.0),
            origin: BedOrigin::TopLeft,
            layers: Vec::new(),
            entities: Vec::new(),
            rasters: Vec::new(),
            layer_presets: BTreeMap::new(),
            next_entity_id: 1,
            next_group_id: 1,
        };
        doc.ensure_layer_for_pen(0);
        doc.ensure_layer_for_pen(1);
        doc
    }

    pub fn save_layer_preset(&mut self, params: &LayerParams) {
        self.layer_presets.insert(params.pen_index, params.clone());
    }

    /// Removes layers that have zero entities and zero rasters, saving their parameters in `layer_presets`.
    pub fn prune_empty_layers(&mut self) {
        let mut used: HashSet<u32> = self.entities.iter().map(|e| e.layer_id).collect();
        for r in &self.rasters {
            used.insert(r.layer_id);
        }
        let presets = &mut self.layer_presets;
        self.layers.retain(|layer| {
            if used.contains(&layer.id) {
                true
            } else {
                presets.insert(layer.params.pen_index, layer.params.clone());
                false
            }
        });
    }

    pub fn ensure_layer_for_pen(&mut self, pen_index: u8) -> u32 {
        let id = pen_index as u32;
        if self.layers.iter().any(|l| l.id == id) {
            return id;
        }
        let sw = swatch_for_pen(pen_index);
        let params = self
            .layer_presets
            .get(&sw.pen_index)
            .cloned()
            .unwrap_or_else(|| default_layer_params(sw.pen_index, sw.default_mode));
        self.layers.push(Layer {
            id,
            name: format!("C{:02} · {}", sw.pen_index, sw.name),
            color_hex: sw.hex.to_string(),
            params,
        });
        id
    }

    pub fn alloc_entity_id(&mut self) -> u64 {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        id
    }

    pub fn alloc_group_id(&mut self) -> u64 {
        let id = self.next_group_id;
        self.next_group_id += 1;
        id
    }

    pub fn add_entity(&mut self, layer_id: u32, path: Path2D, name: Option<String>) -> u64 {
        if !self.layers.iter().any(|l| l.id == layer_id) {
            self.ensure_layer_for_pen((layer_id % 16) as u8);
        }
        let id = self.alloc_entity_id();
        self.entities.push(Entity {
            id,
            layer_id,
            group_id: None,
            name,
            visible: true,
            locked: false,
            path,
            corner_radii: None,
            corner_style: crate::nodes::CornerStyle::default(),
            is_construction: false,
            source_meta: None,
            corner_round: None,
        });
        id
    }

    /// Cria uma entidade paramétrica cuja geometria é gerada pela própria `meta`.
    pub fn add_parametric_entity(
        &mut self,
        layer_id: u32,
        meta: EntitySourceMeta,
        corner_radii: Option<[f64; 4]>,
        corner_style: crate::nodes::CornerStyle,
        name: Option<String>,
    ) -> Result<u64> {
        let path = meta.build_path(corner_radii, corner_style)?;
        let id = self.add_entity(layer_id, path, name);
        if let Some(ent) = self.entity_mut(id) {
            ent.corner_radii = corner_radii;
            ent.corner_style = corner_style;
            ent.source_meta = Some(meta);
        }
        Ok(id)
    }

    /// Duplica `template` (camada, nome, construção, cantos e meta paramétrica) aplicando `t`.
    /// Usado por Duplicar/Colar/Matrizes para que cópias de primitivas continuem editáveis.
    pub fn add_entity_like(&mut self, template: &Entity, t: &Transform2D, layer_id: u32) -> u64 {
        let id = self.add_entity(layer_id, template.path.clone(), template.name.clone());
        if let Some(ent) = self.entity_mut(id) {
            ent.corner_radii = template.corner_radii;
            ent.corner_style = template.corner_style;
            ent.is_construction = template.is_construction;
            ent.source_meta = template.source_meta.clone();
            ent.corner_round = template.corner_round.clone();
            ent.apply_transform(t);
        }
        id
    }

    pub fn set_entity_corner_radii(&mut self, id: u64, radii: Option<[f64; 4]>) {
        if let Some(ent) = self.entity_mut(id) {
            ent.corner_radii = radii;
        }
    }

    pub fn set_entity_corner_style(&mut self, id: u64, style: crate::nodes::CornerStyle) {
        if let Some(ent) = self.entity_mut(id) {
            ent.corner_style = style;
        }
    }

    pub fn add_raster(&mut self, mut raster: RasterEntity) -> u64 {
        let id = self.alloc_entity_id();
        raster.id = id;
        self.rasters.push(raster);
        id
    }

    pub fn remove_entity(&mut self, id: u64) -> bool {
        let before = self.entities.len();
        self.entities.retain(|e| e.id != id);
        self.entities.len() < before
    }

    pub fn entity_mut(&mut self, id: u64) -> Option<&mut Entity> {
        self.entities.iter_mut().find(|e| e.id == id)
    }

    pub fn entity(&self, id: u64) -> Option<&Entity> {
        self.entities.iter().find(|e| e.id == id)
    }

    pub fn selection_bbox(&self, ids: &[u64]) -> Option<BBox2> {
        let mut combined: Option<BBox2> = None;
        for &id in ids {
            if let Some(ent) = self.entity(id) {
                if let Some(bb) = ent.path.bbox(0.05) {
                    combined = Some(match combined {
                        Some(cur) => cur.union(bb),
                        None => bb,
                    });
                }
            } else if let Some(r) = self.rasters.iter().find(|r| r.id == id) {
                let bb = r.bbox();
                combined = Some(match combined {
                    Some(cur) => cur.union(bb),
                    None => bb,
                });
            }
        }
        combined
    }

    pub fn all_bbox(&self) -> Option<BBox2> {
        let ids: Vec<u64> = self
            .entities
            .iter()
            .map(|e| e.id)
            .chain(self.rasters.iter().map(|r| r.id))
            .collect();
        self.selection_bbox(&ids)
    }

    /// Validates all active output layers against LaserSoft CAM rules (e.g. open curve in Engrave).
    pub fn validate_layers(&self) -> Vec<(u32, LaserError)> {
        let mut errs = Vec::new();
        for layer in &self.layers {
            if !layer.params.is_output {
                continue;
            }
            let has_open_shapes = self
                .entities
                .iter()
                .filter(|e| e.layer_id == layer.id && e.visible && !e.is_construction)
                .any(|e| !e.path.is_all_closed());
            if let Err(err) = layer.params.validate(has_open_shapes) {
                errs.push((layer.id, err));
            }
        }
        errs
    }
}

/// Undo/Redo history stack for non-destructive CAD editing.
#[derive(Debug, Clone)]
pub struct CommandHistory {
    undo_stack: Vec<Document>,
    redo_stack: Vec<Document>,
    max_depth: usize,
    /// Chave da última edição contínua agrupada (`MergeChangedData`), se houver.
    merge_key: Option<u64>,
}

impl Default for CommandHistory {
    fn default() -> Self {
        Self::new(64)
    }
}

impl CommandHistory {
    pub fn new(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth: max_depth.max(1),
            merge_key: None,
        }
    }

    pub fn checkpoint(&mut self, current: &Document) {
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(current.clone());
        self.redo_stack.clear();
        self.merge_key = None;
    }

    /// Checkpoint que agrupa uma edição contínua (arrasto de campo ou de alça) num único
    /// passo de Undo: com `merge_with_previous` e a mesma `merge_key` do último checkpoint
    /// agrupado, nenhum novo estado é empilhado. Retorna `true` quando empilhou.
    pub fn checkpoint_merged(
        &mut self,
        current: &Document,
        merge_key: u64,
        merge_with_previous: bool,
    ) -> bool {
        if merge_with_previous && self.merge_key == Some(merge_key) && !self.undo_stack.is_empty() {
            return false;
        }
        self.checkpoint(current);
        self.merge_key = Some(merge_key);
        true
    }

    /// Quantidade de passos disponíveis para desfazer.
    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo(&mut self, current: &mut Document) -> bool {
        self.merge_key = None;
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(current.clone());
        *current = prev;
        true
    }

    pub fn redo(&mut self, current: &mut Document) -> bool {
        self.merge_key = None;
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(current.clone());
        *current = next;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::{CornerStyle, EllipseMode};
    use crate::primitives::{EllipseMeta, PolygonKind, PolygonStarMeta, RectangleMeta};

    #[test]
    fn merged_checkpoints_collapse_continuous_edits_into_one_undo_step() {
        let mut doc = Document::new("Merge", 500.0, 300.0);
        let mut hist = CommandHistory::new(16);
        assert!(hist.checkpoint_merged(&doc, 7, false));
        doc.name = "a".into();
        assert!(!hist.checkpoint_merged(&doc, 7, true));
        doc.name = "b".into();
        assert!(!hist.checkpoint_merged(&doc, 7, true));
        assert_eq!(hist.undo_depth(), 1);
        // A different key or a regular checkpoint always starts a new step.
        assert!(hist.checkpoint_merged(&doc, 8, true));
        hist.checkpoint(&doc);
        assert!(hist.checkpoint_merged(&doc, 8, true));
        assert_eq!(hist.undo_depth(), 4);
        assert!(hist.undo(&mut doc));
        assert!(hist.checkpoint_merged(&doc, 8, true));
    }

    #[test]
    fn transforming_parametric_entities_keeps_meta_and_path_in_sync() {
        let mut doc = Document::new("Meta", 500.0, 300.0);
        let rect = RectangleMeta::axis_aligned(10.0, 10.0, 40.0, 20.0).expect("rect");
        let id = doc
            .add_parametric_entity(
                0,
                EntitySourceMeta::Rectangle(rect),
                Some([4.0; 4]),
                CornerStyle::Fillet,
                None,
            )
            .expect("added");
        let rot = Transform2D::rotate_deg_around(45.0, Point2::new(30.0, 20.0));
        doc.entity_mut(id).expect("ent").apply_transform(&rot);
        let ent = doc.entity(id).expect("ent");
        let meta = ent.rectangle_meta().expect("still a rectangle");
        assert!((meta.width - 40.0).abs() < 1e-9 && (meta.height - 20.0).abs() < 1e-9);
        let rebuilt = ent
            .source_meta
            .as_ref()
            .expect("meta")
            .build_path(ent.corner_radii, ent.corner_style)
            .expect("rebuilt");
        assert_eq!(rebuilt, ent.path);

        // Uniform scale doubles size and corner radii.
        doc.entity_mut(id)
            .expect("ent")
            .apply_transform(&Transform2D::scale_around(2.0, 2.0, Point2::new(0.0, 0.0)));
        assert_eq!(doc.entity(id).expect("ent").corner_radii, Some([8.0; 4]));

        // Collapsing scale converts to plain curves.
        doc.entity_mut(id)
            .expect("ent")
            .apply_transform(&Transform2D::scale_around(0.0, 1.0, Point2::new(0.0, 0.0)));
        let flat = doc.entity(id).expect("ent");
        assert!(flat.source_meta.is_none() && flat.corner_radii.is_none());
    }

    #[test]
    fn add_entity_like_duplicates_keep_parametric_meta() {
        let mut doc = Document::new("Dup", 500.0, 300.0);
        let ell = EllipseMeta::axis_aligned(50.0, 50.0, 20.0, 10.0)
            .expect("ellipse")
            .with_arc(EllipseMode::Pie, 0.0, 90.0)
            .expect("pie");
        let id = doc
            .add_parametric_entity(
                0,
                EntitySourceMeta::EllipseArc(ell),
                None,
                CornerStyle::Fillet,
                Some("Setor".into()),
            )
            .expect("added");
        let template = doc.entity(id).expect("ent").clone();
        let dup = doc.add_entity_like(&template, &Transform2D::translate(100.0, 0.0), 0);
        let copy = doc.entity(dup).expect("dup");
        let m = copy.ellipse_meta().expect("ellipse meta kept");
        assert_eq!(m.mode, EllipseMode::Pie);
        assert!((m.center_world().x - 150.0).abs() < 1e-9);
        assert_eq!(copy.name.as_deref(), Some("Setor"));

        let poly = PolygonStarMeta::new(0.0, 0.0, 5.0, PolygonKind::Star, 5, 40).expect("star");
        let pid = doc
            .add_parametric_entity(
                1,
                EntitySourceMeta::PolygonStar(poly),
                None,
                CornerStyle::Fillet,
                None,
            )
            .expect("star");
        doc.entity_mut(pid).expect("star").clear_parametric();
        assert!(doc.entity(pid).expect("star").polygon_meta().is_none());
    }

    #[test]
    fn per_corner_rounding_overrides_one_corner_and_survives_transform() {
        use crate::corners::{count_sharp_corners, CornerOverride};
        let mut doc = Document::new("round1", 400.0, 300.0);
        let tri = Path2D::polyline(
            &[
                Point2::new(0.0, 0.0),
                Point2::new(60.0, 0.0),
                Point2::new(30.0, 40.0),
            ],
            true,
        )
        .expect("tri");
        let id = doc.add_entity(0, tri.clone(), None);
        let ent = doc.entity_mut(id).expect("ent");
        // Só o canto 1 (Ctrl): padrão 0, os outros dois continuam vivos.
        let only = |r: f64| {
            vec![CornerOverride {
                subpath: 0,
                node: 1,
                radius: r,
            }]
        };
        ent.set_corner_rounding_detail(0.0, only(5.0)).expect("one");
        assert_eq!(count_sharp_corners(&ent.path), 2);
        assert!((ent.corner_round_at(0, 1) - 5.0).abs() < 1e-9);
        assert_eq!(ent.corner_round_at(0, 0), 0.0);
        assert_eq!(ent.unrounded_path(), tri);
        // Padrão 2 nos demais + individual 5: nenhum canto vivo; individual igual ao padrão some.
        ent.set_corner_rounding_detail(2.0, only(5.0)).expect("mixed");
        assert_eq!(count_sharp_corners(&ent.path), 0);
        assert_eq!(ent.corner_round_overrides().len(), 1);
        ent.set_corner_rounding_detail(2.0, only(2.0)).expect("dedup");
        assert!(ent.corner_round_overrides().is_empty());
        // Escala x2 dobra padrão e individuais.
        ent.set_corner_rounding_detail(2.0, only(5.0)).expect("mixed again");
        ent.apply_transform(&Transform2D::scale_around(2.0, 2.0, Point2::new(0.0, 0.0)));
        assert!((ent.corner_round_radius() - 4.0).abs() < 1e-9);
        assert!((ent.corner_round_at(0, 1) - 10.0).abs() < 1e-9);
        // O valor uniforme (barra de propriedades) descarta os individuais.
        ent.set_corner_rounding(3.0).expect("uniform");
        assert!(ent.corner_round_overrides().is_empty());
        // Todos em zero remove o arredondamento e devolve a base.
        ent.set_corner_rounding_detail(0.0, only(0.0)).expect("none");
        assert!(ent.corner_round.is_none());
        assert_eq!(count_sharp_corners(&ent.path), 3);
    }

    #[test]
    fn live_corner_rounding_survives_transform_restyle_and_bakes_on_ctrl_q() {
        use crate::corners::count_sharp_corners;
        let mut doc = Document::new("round", 400.0, 300.0);
        // Free polyline (no meta): rounding keeps the sharp base for later edits.
        let tri = Path2D::polyline(
            &[
                Point2::new(0.0, 0.0),
                Point2::new(60.0, 0.0),
                Point2::new(30.0, 40.0),
            ],
            true,
        )
        .expect("tri");
        let id = doc.add_entity(0, tri.clone(), None);
        let ent = doc.entity_mut(id).expect("ent");
        ent.set_corner_rounding(4.0).expect("round");
        assert_eq!(count_sharp_corners(&ent.path), 0);
        assert_eq!(ent.unrounded_path(), tri);
        // Re-applying a different radius starts from the base, never re-fillets the fillet.
        ent.set_corner_rounding(2.0).expect("round 2");
        let once = ent.path.clone();
        ent.set_corner_rounding(4.0).expect("round 4");
        ent.set_corner_rounding(2.0).expect("round 2 again");
        assert_eq!(ent.path, once);
        // Uniform scale x2 doubles the radius and keeps the base in sync.
        ent.apply_transform(&Transform2D::scale_around(2.0, 2.0, Point2::new(0.0, 0.0)));
        assert!((ent.corner_round_radius() - 4.0).abs() < 1e-9);
        let base = ent.unrounded_path();
        assert_eq!(base.subpaths[0].nodes[1].pos, Point2::new(120.0, 0.0));
        // Style change regenerates (chamfer leaves straight cuts).
        ent.corner_style = CornerStyle::Chamfer;
        ent.rebuild_from_meta().expect("restyle");
        assert!(ent.path.subpaths[0]
            .nodes
            .iter()
            .all(|n| n.handle_out.is_none()));
        // Radius 0 restores the sharp geometry.
        ent.set_corner_rounding(0.0).expect("remove");
        assert_eq!(ent.path, base);
        assert!(ent.corner_round.is_none());
        // Ctrl+Q bakes the rounding into the curve.
        ent.set_corner_rounding(3.0).expect("again");
        let rounded = ent.path.clone();
        ent.clear_parametric();
        assert!(ent.corner_round.is_none());
        assert_eq!(ent.path, rounded);

        // Parametric polygon: rounding stays live on top of the meta (base = None).
        let meta = PolygonStarMeta {
            kind: PolygonKind::Polygon,
            points: 6,
            sharpness: 0,
            radius: 30.0,
            frame: Transform2D::translate(200.0, 150.0),
        };
        let pid = doc
            .add_parametric_entity(
                0,
                EntitySourceMeta::PolygonStar(meta),
                None,
                CornerStyle::Fillet,
                None,
            )
            .expect("hex");
        let hex = doc.entity_mut(pid).expect("hex");
        hex.set_corner_rounding(5.0).expect("round hex");
        assert!(hex.corner_round.as_ref().expect("live").base.is_none());
        assert_eq!(hex.path.subpaths[0].nodes.len(), 12);
        hex.apply_transform(&Transform2D::rotate_deg_around(
            30.0,
            Point2::new(200.0, 150.0),
        ));
        assert!(
            hex.polygon_meta().is_some(),
            "still parametric after rotation"
        );
        assert_eq!(hex.path.subpaths[0].nodes.len(), 12);
        assert_eq!(count_sharp_corners(&hex.path), 0);
        // Rectangles route to their 4-radius system.
        let rid = doc
            .add_parametric_entity(
                0,
                EntitySourceMeta::Rectangle(
                    RectangleMeta::axis_aligned(0.0, 0.0, 40.0, 20.0).expect("r"),
                ),
                None,
                CornerStyle::Fillet,
                None,
            )
            .expect("rect");
        let rect = doc.entity_mut(rid).expect("rect");
        rect.set_corner_rounding(50.0).expect("rect round");
        assert_eq!(rect.corner_radii, Some([10.0; 4]));
        assert!(rect.corner_round.is_none());
    }
}

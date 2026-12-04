use crate::geometry::{BBox2, Path2D, Point2};
use crate::palette::swatch_for_pen;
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
        });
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
        }
    }

    pub fn checkpoint(&mut self, current: &Document) {
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(current.clone());
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo(&mut self, current: &mut Document) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(current.clone());
        *current = prev;
        true
    }

    pub fn redo(&mut self, current: &mut Document) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(current.clone());
        *current = next;
        true
    }
}

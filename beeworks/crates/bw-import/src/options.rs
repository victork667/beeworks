use crate::error::{ImportError, Result};
use bw_cad::Document;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileFormat {
    Svg,
    Dxf,
    Plt,
    Pwj,
    Pdf,
    Ai,
    Eps,
    Cdr,
    Raster,
}

impl FileFormat {
    pub fn from_path(path: &Path) -> Result<Self> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .ok_or_else(|| ImportError::UnsupportedFormat("missing file extension".to_string()))?;

        match ext.as_str() {
            "svg" | "svgz" => Ok(FileFormat::Svg),
            "dxf" => Ok(FileFormat::Dxf),
            "plt" | "hpgl" | "hpg" => Ok(FileFormat::Plt),
            "pwj" | "pwjx" => Ok(FileFormat::Pwj),
            "pdf" => Ok(FileFormat::Pdf),
            "ai" => Ok(FileFormat::Ai),
            "eps" | "ps" => Ok(FileFormat::Eps),
            "cdr" => Ok(FileFormat::Cdr),
            "png" | "jpg" | "jpeg" | "bmp" | "tif" | "tiff" | "webp" => Ok(FileFormat::Raster),
            other => Err(ImportError::UnsupportedFormat(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DxfUnitMode {
    #[default]
    Auto,
    Millimeters,
    Inches,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportOptions {
    pub bed_width_mm: f64,
    pub bed_height_mm: f64,
    pub dxf_unit: DxfUnitMode,
    pub plt_units_per_mm: f64,
    pub auto_close_tolerance_mm: f64,
    pub merge_connected_tolerance_mm: f64,
    pub dedup_tolerance_mm: f64,
    pub center_on_bed: bool,
    pub map_colors_to_layers: bool,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            bed_width_mm: 1300.0,
            bed_height_mm: 900.0,
            dxf_unit: DxfUnitMode::Auto,
            plt_units_per_mm: 40.0,
            auto_close_tolerance_mm: 0.05,
            merge_connected_tolerance_mm: 0.05,
            dedup_tolerance_mm: 0.01,
            center_on_bed: false,
            map_colors_to_layers: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportReport {
    pub format: FileFormat,
    pub entity_count: usize,
    pub raster_count: usize,
    pub layer_count: usize,
    pub merged_segments: usize,
    pub closed_shapes: usize,
    pub removed_duplicates: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ImportResult {
    pub document: Document,
    pub report: ImportReport,
}

use crate::error::{ImportError, Result};
use crate::options::{FileFormat, ImportOptions, ImportReport, ImportResult};
use bw_cad::{DitherAlgorithm, Document, Point2, RasterEntity, RasterPipeline};

const DEFAULT_RASTER_DPI: f64 = 96.0;

pub fn import_raster_bytes(bytes: &[u8], name: &str, opts: &ImportOptions) -> Result<ImportResult> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| ImportError::ParseError(format!("image decode error: {e}")))?;
    let luma = img.to_luma8();
    let (w, h) = luma.dimensions();
    if w == 0 || h == 0 {
        return Err(ImportError::ParseError("empty raster image".to_string()));
    }

    let width_mm = (w as f64 / DEFAULT_RASTER_DPI) * 25.4;
    let height_mm = (h as f64 / DEFAULT_RASTER_DPI) * 25.4;

    let mut doc = Document::new(name, opts.bed_width_mm, opts.bed_height_mm);
    let layer_id = doc.ensure_layer_for_pen(1);
    doc.add_raster(RasterEntity {
        id: 0,
        layer_id,
        pos_mm: Point2::new(0.0, 0.0),
        width_mm,
        height_mm,
        pixel_width: w,
        pixel_height: h,
        dpi_x: DEFAULT_RASTER_DPI,
        dpi_y: DEFAULT_RASTER_DPI,
        grayscale: luma.into_raw(),
        pipeline: RasterPipeline::default(),
    });

    let report = ImportReport {
        format: FileFormat::Raster,
        entity_count: 0,
        raster_count: doc.rasters.len(),
        layer_count: doc.layers.len(),
        merged_segments: 0,
        closed_shapes: 0,
        removed_duplicates: 0,
        warnings: Vec::new(),
    };
    Ok(ImportResult { document: doc, report })
}

/// Applies Floyd-Steinberg error-diffusion dithering, returning 1-bit (`0` = black/fire, `255` = white).
pub fn dither_floyd_steinberg(gray: &[u8], width: u32, height: u32) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || gray.len() < w * h {
        return Vec::new();
    }
    let mut buf: Vec<f32> = gray.iter().take(w * h).map(|&v| v as f32).collect();
    let mut out = vec![255u8; w * h];

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let old = buf[idx];
            let new_val = if old < 128.0 { 0.0 } else { 255.0 };
            out[idx] = new_val as u8;
            let err = old - new_val;

            if x + 1 < w {
                buf[idx + 1] += err * (7.0 / 16.0);
            }
            if y + 1 < h {
                if x > 0 {
                    buf[(y + 1) * w + (x - 1)] += err * (3.0 / 16.0);
                }
                buf[(y + 1) * w + x] += err * (5.0 / 16.0);
                if x + 1 < w {
                    buf[(y + 1) * w + (x + 1)] += err * (1.0 / 16.0);
                }
            }
        }
    }
    out
}

/// Applies Atkinson dithering (high-contrast laser engraving), returning 1-bit (`0` or `255`).
pub fn dither_atkinson(gray: &[u8], width: u32, height: u32) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || gray.len() < w * h {
        return Vec::new();
    }
    let mut buf: Vec<f32> = gray.iter().take(w * h).map(|&v| v as f32).collect();
    let mut out = vec![255u8; w * h];

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let old = buf[idx];
            let new_val = if old < 128.0 { 0.0 } else { 255.0 };
            out[idx] = new_val as u8;
            let q = (old - new_val) / 8.0;

            let offsets = [(1isize, 0isize), (2, 0), (-1, 1), (0, 1), (1, 1), (0, 2)];
            for (dx, dy) in offsets {
                let nx = x as isize + dx;
                let ny = y as isize + dy;
                if nx >= 0 && (nx as usize) < w && ny >= 0 && (ny as usize) < h {
                    buf[(ny as usize) * w + (nx as usize)] += q;
                }
            }
        }
    }
    out
}

/// Applies the configured `RasterPipeline` to produce a 1-bit laser engraving mask.
pub fn apply_raster_pipeline(raster: &RasterEntity) -> Vec<u8> {
    let adjusted: Vec<u8> = raster
        .grayscale
        .iter()
        .map(|&px| {
            let mut v = px as f32;
            if raster.pipeline.invert {
                v = 255.0 - v;
            }
            v = ((v - 128.0) * raster.pipeline.contrast + 128.0 + raster.pipeline.brightness)
                .clamp(0.0, 255.0);
            v as u8
        })
        .collect();

    match raster.pipeline.dither {
        DitherAlgorithm::Threshold => adjusted
            .into_iter()
            .map(|v| if v < 128 { 0 } else { 255 })
            .collect(),
        DitherAlgorithm::FloydSteinberg => {
            dither_floyd_steinberg(&adjusted, raster.pixel_width, raster.pixel_height)
        }
        DitherAlgorithm::Atkinson => {
            dither_atkinson(&adjusted, raster.pixel_width, raster.pixel_height)
        }
    }
}

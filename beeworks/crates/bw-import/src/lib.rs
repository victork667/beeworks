pub mod dxf;
pub mod eps;
pub mod error;
pub mod export;
pub mod external;
pub mod options;
pub mod pdf_ai;
pub mod plt;
pub mod preprocess;
pub mod pwj;
pub mod raster;
pub mod svg;

pub use eps::{export_eps, import_eps_bytes, EpsBoundsMode, EpsColorSpace, EpsExportOptions, EpsPsLevel};
pub use error::{ImportError, Result};
pub use export::{
    export_ai, export_dxf, export_pdf, export_plt, export_raster, export_svg,
    filter_document_for_export, ExportFormat, ExportOptions, RasterExportFormat,
};
pub use options::{DxfUnitMode, FileFormat, ImportOptions, ImportReport, ImportResult};
pub use raster::{apply_raster_pipeline, dither_atkinson, dither_floyd_steinberg};

use std::path::Path;

/// Imports raw bytes of a known `FileFormat` and applies BeeWorks hygiene preprocessing.
pub fn import_bytes(
    format: FileFormat,
    bytes: &[u8],
    name: &str,
    opts: &ImportOptions,
) -> Result<ImportResult> {
    let mut res = match format {
        FileFormat::Svg => svg::import_svg_bytes(bytes, name, opts)?,
        FileFormat::Dxf => dxf::import_dxf_bytes(bytes, name, opts)?,
        FileFormat::Plt => plt::import_plt_bytes(bytes, name, opts)?,
        FileFormat::Pwj => pwj::import_pwj_bytes(bytes, name, opts)?,
        FileFormat::Pdf | FileFormat::Ai => pdf_ai::import_pdf_or_ai_bytes(bytes, format, name, opts)?,
        FileFormat::Raster => raster::import_raster_bytes(bytes, name, opts)?,
        FileFormat::Eps => eps::import_eps_bytes(bytes, name, opts)?,
        FileFormat::Cdr => {
            return Err(ImportError::ExternalToolMissing {
                tool: "Inkscape",
                formats: ".CDR",
                install_hint: "use import_file(path) with Inkscape installed",
            });
        }
    };
    preprocess::apply_preprocess(&mut res.document, opts, &mut res.report);
    Ok(res)
}

/// Imports any supported file from disk (`SVG`, `DXF`, `PLT`, `PWJ`, `PDF`, `AI`, `EPS`, `CDR`, Raster).
pub fn import_file(path: &Path, opts: &ImportOptions) -> Result<ImportResult> {
    let format = FileFormat::from_path(path)?;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported");

    match format {
        FileFormat::Eps => {
            if let Ok(pdf_bytes) = external::convert_eps_via_ghostscript(path) {
                let mut res =
                    pdf_ai::import_pdf_or_ai_bytes(&pdf_bytes, FileFormat::Eps, name, opts)?;
                preprocess::apply_preprocess(&mut res.document, opts, &mut res.report);
                Ok(res)
            } else {
                let bytes = std::fs::read(path)?;
                import_bytes(FileFormat::Eps, &bytes, name, opts)
            }
        }
        FileFormat::Ai => {
            let bytes = std::fs::read(path)?;
            if bytes.starts_with(b"%PDF-") {
                import_bytes(FileFormat::Ai, &bytes, name, opts)
            } else if let Ok(pdf_bytes) = external::convert_eps_via_ghostscript(path) {
                let mut res =
                    pdf_ai::import_pdf_or_ai_bytes(&pdf_bytes, FileFormat::Ai, name, opts)?;
                preprocess::apply_preprocess(&mut res.document, opts, &mut res.report);
                Ok(res)
            } else {
                import_bytes(FileFormat::Eps, &bytes, name, opts)
            }
        }
        FileFormat::Cdr => {
            let svg_bytes = external::convert_cdr_via_external(path)?;
            let mut res = svg::import_svg_bytes(&svg_bytes, name, opts)?;
            res.report.format = FileFormat::Cdr;
            preprocess::apply_preprocess(&mut res.document, opts, &mut res.report);
            Ok(res)
        }
        _ => {
            let bytes = std::fs::read(path)?;
            import_bytes(format, &bytes, name, opts)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bw_cad::{Path2D, Point2};
    use image::{ImageBuffer, Luma};
    use lopdf::{dictionary, content::Operation, Object, Stream};
    use std::io::Cursor;

    #[test]
    fn imports_svg_with_colors_and_bezier_curves() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 377.95 377.95">
            <rect x="0" y="0" width="100" height="50" fill="none" stroke="#F5B800"/>
            <path d="M 10 10 C 20 30, 40 30, 50 10 Z" fill="none" stroke="#38BDF8"/>
        </svg>"##;

        let res = import_bytes(FileFormat::Svg, svg, "TestSVG", &ImportOptions::default()).unwrap();
        assert_eq!(res.report.format, FileFormat::Svg);
        assert_eq!(res.report.entity_count, 2);
        assert!(res.document.entities.iter().all(|e| e.path.is_all_closed()));
        assert_eq!(res.document.entities[0].layer_id, 0);
        assert_eq!(res.document.entities[1].layer_id, 1);
    }

    #[test]
    fn imports_dxf_in_inches_and_converts_to_mm() {
        let dxf_ascii = b"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n1\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0.0\n20\n0.0\n11\n2.0\n21\n0.0\n0\nCIRCLE\n8\n0\n10\n1.0\n20\n1.0\n40\n0.5\n0\nENDSEC\n0\nEOF\n";
        let opts = ImportOptions {
            dxf_unit: DxfUnitMode::Inches,
            ..Default::default()
        };
        let res = import_bytes(FileFormat::Dxf, dxf_ascii, "TestDXF", &opts).unwrap();
        assert_eq!(res.report.entity_count, 2);
        let line_ent = res.document.entities.iter().find(|e| !e.path.is_all_closed()).unwrap();
        let circ_ent = res.document.entities.iter().find(|e| e.path.is_all_closed()).unwrap();
        let line_bb = line_ent.path.bbox(0.01).unwrap();
        assert!((line_bb.width() - 50.8).abs() < 0.05);
        let circ_bb = circ_ent.path.bbox(0.01).unwrap();
        assert!((circ_bb.width() - 25.4).abs() < 0.05);
    }

    #[test]
    fn imports_plt_hpgl_multi_pen() {
        let plt = b"IN;SP1;PU0,0;PD4000,0,4000,2000,0,2000,0,0;SP2;PU1000,1000;CI400;";
        let res = import_bytes(FileFormat::Plt, plt, "TestPLT", &ImportOptions::default()).unwrap();
        assert_eq!(res.report.entity_count, 2);
        let rbb = res.document.entities[0].path.bbox(0.01).unwrap();
        assert!((rbb.width() - 100.0).abs() < 0.05);
        assert!((rbb.height() - 50.0).abs() < 0.05);
    }

    #[test]
    fn imports_pdf_and_ai_compatible_vector_streams() {
        let mut pdf = lopdf::Document::with_version("1.5");
        let pages_id = pdf.new_object_id();
        let content = lopdf::content::Content {
            operations: vec![
                Operation::new("RG", vec![Object::Real(0.96), Object::Real(0.72), Object::Real(0.0)]),
                Operation::new(
                    "re",
                    vec![
                        Object::Real(0.0),
                        Object::Real(0.0),
                        Object::Real(72.0),
                        Object::Real(72.0),
                    ],
                ),
                Operation::new("S", vec![]),
            ],
        };
        let content_id = pdf.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
        let page_id = pdf.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Contents" => content_id,
        });
        pdf.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = pdf.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        pdf.trailer.set("Root", catalog_id);

        let mut buf = Vec::new();
        pdf.save_to(&mut buf).unwrap();

        let res = import_bytes(FileFormat::Ai, &buf, "TestAI", &ImportOptions::default()).unwrap();
        assert_eq!(res.report.format, FileFormat::Ai);
        assert_eq!(res.report.entity_count, 1);
        let bb = res.document.entities[0].path.bbox(0.01).unwrap();
        assert!((bb.width() - 25.4).abs() < 0.05);
        assert!((bb.height() - 25.4).abs() < 0.05);
    }

    #[test]
    fn imports_raster_png_and_applies_dithering() {
        let img: ImageBuffer<Luma<u8>, Vec<u8>> =
            ImageBuffer::from_fn(16, 16, |x, _| Luma([(x * 16) as u8]));
        let mut png_bytes = Cursor::new(Vec::new());
        img.write_to(&mut png_bytes, image::ImageFormat::Png).unwrap();

        let res = import_bytes(
            FileFormat::Raster,
            png_bytes.get_ref(),
            "Grad",
            &ImportOptions::default(),
        )
        .unwrap();
        assert_eq!(res.report.raster_count, 1);
        let raster = &res.document.rasters[0];
        let fs = apply_raster_pipeline(raster);
        assert_eq!(fs.len(), 256);
        assert!(fs.iter().all(|&b| b == 0 || b == 255));
        let atk = dither_atkinson(&raster.grayscale, raster.pixel_width, raster.pixel_height);
        assert_eq!(atk.len(), 256);
    }

    #[test]
    fn preprocess_merges_closes_and_deduplicates_lines() {
        let mut doc = bw_cad::Document::new("Hygiene", 500.0, 500.0);
        // 4 separate open lines forming a closed 100x50 rectangle + 1 duplicate overlapping edge
        doc.add_entity(0, Path2D::line(Point2::new(0.0, 0.0), Point2::new(100.0, 0.0)), None);
        doc.add_entity(0, Path2D::line(Point2::new(100.0, 0.0), Point2::new(0.0, 0.0)), None); // reversed duplicate!
        doc.add_entity(0, Path2D::line(Point2::new(100.0, 0.0), Point2::new(100.0, 50.0)), None);
        doc.add_entity(0, Path2D::line(Point2::new(100.0, 50.0), Point2::new(0.0, 50.0)), None);
        doc.add_entity(0, Path2D::line(Point2::new(0.0, 50.0), Point2::new(0.02, 0.0)), None);

        let mut report = ImportReport {
            format: FileFormat::Dxf,
            entity_count: 5,
            raster_count: 0,
            layer_count: 2,
            merged_segments: 0,
            closed_shapes: 0,
            removed_duplicates: 0,
            warnings: Vec::new(),
        };
        let opts = ImportOptions::default();
        preprocess::apply_preprocess(&mut doc, &opts, &mut report);
        assert_eq!(report.removed_duplicates, 1);
        assert!(report.merged_segments >= 2);
        assert_eq!(doc.entities.len(), 1);
        assert!(doc.entities[0].path.is_all_closed());
    }

    #[test]
    fn external_formats_report_missing_tool_cleanly_when_absent() {
        let opts = ImportOptions::default();
        let err_eps = import_bytes(FileFormat::Eps, b"%!PS-Adobe-3.0 EPSF-3.0", "x", &opts).unwrap_err();
        assert!(matches!(err_eps, ImportError::ExternalToolMissing { .. }));
        let err_cdr = import_bytes(FileFormat::Cdr, b"RIFF", "x", &opts).unwrap_err();
        assert!(matches!(err_cdr, ImportError::ExternalToolMissing { .. }));
    }

    #[test]
    fn exports_and_roundtrips_svg_dxf_plt_and_pdf() {
        let mut doc = bw_cad::Document::new("Roundtrip", 300.0, 200.0);
        let l0 = doc.ensure_layer_for_pen(0);
        doc.add_entity(l0, Path2D::rectangle(20.0, 20.0, 80.0, 50.0, 0.0).unwrap(), None);
        doc.add_entity(l0, Path2D::ellipse(160.0, 100.0, 25.0, 25.0).unwrap(), None);
        let cid = doc.add_entity(
            l0,
            Path2D::line(Point2::new(0.0, 100.0), Point2::new(300.0, 100.0)),
            Some("Constr".into()),
        );
        doc.entity_mut(cid).unwrap().is_construction = true;

        let eopts = ExportOptions::default();
        let iopts = ImportOptions::default();

        let svg = export_svg(&doc, &eopts);
        let r_svg = import_bytes(FileFormat::Svg, svg.as_bytes(), "rt", &iopts).unwrap();
        assert_eq!(r_svg.document.entities.len(), 2);

        let dxf = export_dxf(&doc, &eopts);
        let r_dxf = import_bytes(FileFormat::Dxf, dxf.as_bytes(), "rt", &iopts).unwrap();
        assert_eq!(r_dxf.document.entities.len(), 2);

        let plt = export_plt(&doc, &eopts);
        let r_plt = import_bytes(FileFormat::Plt, plt.as_bytes(), "rt", &iopts).unwrap();
        assert_eq!(r_plt.document.entities.len(), 2);

        let pdf = export_pdf(&doc, &eopts).unwrap();
        let r_pdf = import_bytes(FileFormat::Pdf, &pdf, "rt", &iopts).unwrap();
        assert_eq!(r_pdf.document.entities.len(), 2);

        let eps = export_eps(&doc, &EpsExportOptions::default());
        assert!(eps.starts_with("%!PS-Adobe-3.0 EPSF-3.0"));
        assert!(eps.contains("curveto"));
        let r_eps = import_bytes(FileFormat::Eps, eps.as_bytes(), "rt_eps", &iopts).unwrap();
        assert_eq!(r_eps.document.entities.len(), 2);

        let ai = export_ai(&doc, &eopts).unwrap();
        let r_ai = import_bytes(FileFormat::Ai, &ai, "rt_ai", &iopts).unwrap();
        assert_eq!(r_ai.document.entities.len(), 2);

        let png = export_raster(&doc, &eopts, RasterExportFormat::Png, 150, true, false).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
    }
}

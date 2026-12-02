use crate::error::{ImportError, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn find_executable(candidates: &[&str], windows_globs: &[&str]) -> Option<PathBuf> {
    for name in candidates {
        if let Ok(output) = Command::new("where").arg(name).output() {
            if output.status.success() {
                if let Some(first) = String::from_utf8_lossy(&output.stdout).lines().next() {
                    let p = PathBuf::from(first.trim());
                    if p.exists() {
                        return Some(p);
                    }
                }
            }
        }
    }
    for fixed in windows_globs {
        let p = PathBuf::from(fixed);
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(entries) = std::fs::read_dir(r"C:\Program Files\gs") {
        for entry in entries.flatten() {
            let candidate = entry.path().join("bin").join("gswin64c.exe");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn temp_file(ext: &str) -> PathBuf {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("beeworks_conv_{ts}.{ext}"))
}

/// Converts legacy PostScript `.EPS` / `.PS` / `.AI` into clean vector PDF bytes via Ghostscript.
pub fn convert_eps_via_ghostscript(path: &Path) -> Result<Vec<u8>> {
    let Some(gs) = find_executable(&["gswin64c", "gswin32c", "gs"], &[]) else {
        return Err(ImportError::ExternalToolMissing {
            tool: "Ghostscript",
            formats: ".EPS / .PS / legacy .AI",
            install_hint: "winget install ArtifexSoftware.GhostScript",
        });
    };

    let out_pdf = temp_file("pdf");
    let output = Command::new(&gs)
        .arg("-dBATCH")
        .arg("-dNOPAUSE")
        .arg("-dSAFER")
        .arg("-sDEVICE=pdfwrite")
        .arg("-dNoOutputFonts")
        .arg(format!("-sOutputFile={}", out_pdf.display()))
        .arg(path)
        .output()?;

    if !output.status.success() {
        let _ = std::fs::remove_file(&out_pdf);
        return Err(ImportError::ExternalToolFailed {
            tool: "Ghostscript",
            message: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }

    let bytes = std::fs::read(&out_pdf)?;
    let _ = std::fs::remove_file(&out_pdf);
    Ok(bytes)
}

/// Converts CorelDRAW `.CDR` into plain SVG bytes via Inkscape CLI when installed.
pub fn convert_cdr_via_external(path: &Path) -> Result<Vec<u8>> {
    let Some(inkscape) = find_executable(
        &["inkscape"],
        &[r"C:\Program Files\Inkscape\bin\inkscape.exe"],
    ) else {
        return Err(ImportError::ExternalToolMissing {
            tool: "Inkscape",
            formats: ".CDR (CorelDRAW)",
            install_hint: "winget install Inkscape.Inkscape",
        });
    };

    let out_svg = temp_file("svg");
    let output = Command::new(&inkscape)
        .arg(path)
        .arg("--export-type=svg")
        .arg("--export-plain-svg")
        .arg(format!("--export-filename={}", out_svg.display()))
        .output()?;

    if !output.status.success() {
        let _ = std::fs::remove_file(&out_svg);
        return Err(ImportError::ExternalToolFailed {
            tool: "Inkscape",
            message: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }

    let bytes = std::fs::read(&out_svg)?;
    let _ = std::fs::remove_file(&out_svg);
    Ok(bytes)
}

---
name: beeworks-cad-cam-native
description: >-
  Use when modifying BeeWorks CAD geometry, SVG/DXF/raster import, CAM toolpath
  planning/optimization, or designing/building the native Rust GPU desktop UI
  (eframe/egui) while enforcing the ZERO-RED palette and quality gates.
---

# BeeWorks CAD, CAM & Native UI Guidelines

Project workflow and non-negotiable invariants for `bw-cad`, `bw-import`, `bw-cam`, and `beeworks-desktop` (including migration to native Rust GUI).

## Visual Identity: Strict ZERO-RED Rule

- Red hues are strictly forbidden across layer palettes, UI tokens, alerts, canvas gizmos, and themes.
- Official dark palette:
  - Backgrounds: `#0D0E10`, `#15171B`, `#1E2127`, `#2A2E37`
  - Text: `#F4F5F7`, `#C6CBD4`, `#A3A8B3`
  - Amber/Gold accents: `#F5B800`, `#FFD038`, `#C99500`, `#2E260C`
  - Auxiliary: `#38BDF8`, `#2DD4BF`, `#F59E0B`

## CAD & Import Invariants (`bw-cad`, `bw-import`)

- **Kerf offset (`cavalier_contours`)**: On closed CCW polylines (`area() >= 0.0`), positive `delta_mm > 0` expands outward via `parallel_offset(-delta_mm)`, and `delta_mm < 0` contracts inward.
- **History & editing**: Geometry mutations must record reversible commands in `CommandHistory` (Undo/Redo), preserving magnetic snap and Corel-style alignment behavior.
- **External importers**: Missing optional CLI tools (`gs`/`gswin64c`, `inkscape`, `soffice`) must return typed `ExternalToolMissing` without panicking; keep SVG handling clean via `svg-skill` standards when exporting/generating SVGs.

## CAM Planning & Curve Quality (`bw-cam`)

- **Cut hierarchy**: `2-Opt` travel optimization must stay strictly partitioned by `(layer_order, Reverse(nesting_depth))` so internal holes always cut before outer contours.
- **Constant curve velocity**: Avoid unnecessary micro-chords (`optimize.rs` flattening tolerance & smooth chord coalescing) and keep `laser1_corner_power_pct` synchronized with `laser1_work_power_pct` by default unless the user explicitly configures corner throttling.

## Native Rust UI Architecture (`eframe` / `egui`)

- Keep core CAD/CAM/Protocol logic inside `bw-cad`, `bw-import`, `bw-cam`, `bw-comm`, and `bw-protocol` (`clean-architecture` inward dependencies).
- Avoid duplicating document state in UI widgets; operate directly on shared Rust models with immediate-mode GPU rendering, throttled canvas redraws, and responsive non-blocking device I/O threads.

## Verification Checklist

1. Add regression/edge-case tests for every CAD/CAM/import change (100% offline, deterministic).
2. Confirm `check-zero-red` and run full verification before handoff:
   `powershell -ExecutionPolicy Bypass -File "D:\PROJETOS\22 - Laser Soft\beeworks\scripts\verify.ps1"`

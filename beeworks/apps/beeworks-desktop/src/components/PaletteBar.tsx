import type { PaletteItemDto, Point2 } from "../types/beeworks";

interface Props {
  palette: PaletteItemDto[];
  activePen: number;
  cursorMm: Point2;
  zoomPct: number;
  selectedCount: number;
  isTauri: boolean;
  onPickPen: (penIndex: number) => void;
}

export function PaletteBar({
  palette,
  activePen,
  cursorMm,
  zoomPct,
  selectedCount,
  isTauri,
  onPickPen,
}: Props) {
  return (
    <footer className="footer-bar">
      <div className="palette-strip" aria-label="Paleta de camadas zero vermelho">
        {palette.map((sw) => (
          <button
            key={sw.pen_index}
            type="button"
            className={`palette-chip ${activePen === sw.pen_index ? "active" : ""}`}
            style={{ backgroundColor: sw.hex }}
            title={`C${String(sw.pen_index).padStart(2, "0")} · ${sw.name} (${sw.default_mode})`}
            onClick={() => onPickPen(sw.pen_index)}
          />
        ))}
      </div>

      <div className="footer-metrics mono">
        <span>
          X:{cursorMm.x.toFixed(1)} Y:{cursorMm.y.toFixed(1)} mm
        </span>
        <span>Sel: {selectedCount}</span>
        <span>Zoom: {zoomPct.toFixed(0)}%</span>
        <span style={{ color: isTauri ? "var(--state-ready)" : "var(--state-preview)" }}>
          {isTauri ? "Tauri Nativo" : "Web Preview"}
        </span>
      </div>
    </footer>
  );
}

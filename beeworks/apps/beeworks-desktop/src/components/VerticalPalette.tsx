import type { PaletteItemDto } from "../types/beeworks";

interface Props {
  palette: PaletteItemDto[];
  activePen: number;
  onPickPen: (penIndex: number) => void;
}

export function VerticalPalette({ palette, activePen, onPickPen }: Props) {
  return (
    <aside className="vertical-palette" aria-label="Paleta vertical de camadas zero vermelho">
      {palette.map((sw) => (
        <button
          key={sw.pen_index}
          type="button"
          className={`vpalette-chip ${activePen === sw.pen_index ? "active" : ""}`}
          style={{ backgroundColor: sw.hex }}
          title={`C${String(sw.pen_index).padStart(2, "0")} · ${sw.name} (${sw.default_mode})`}
          onClick={() => onPickPen(sw.pen_index)}
        />
      ))}
    </aside>
  );
}

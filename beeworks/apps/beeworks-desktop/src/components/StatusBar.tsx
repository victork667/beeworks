import type { BBox2, Point2, RenderEntityDto, SnapSettings, UnitMode } from "../types/beeworks";

interface Props {
  entities: RenderEntityDto[];
  selectedIds: number[];
  cursorMm: Point2;
  zoomPct: number;
  unitMode: UnitMode;
  nudgeMm: number;
  snap: SnapSettings;
  hardwareLabel: string;
  hardwareConnected: boolean;
  onOpenQuickNudge: () => void;
}

function selSummary(entities: RenderEntityDto[], selectedIds: number[], unitMode: UnitMode): string {
  if (selectedIds.length === 0) return "Nenhum objeto selecionado";
  const selected = entities.filter((e) => selectedIds.includes(e.id));
  const bbs = selected.map((e) => e.bbox).filter((b): b is BBox2 => b !== null);
  if (bbs.length === 0) return `${selectedIds.length} objeto(s)`;
  const minX = Math.min(...bbs.map((b) => b.min_x));
  const minY = Math.min(...bbs.map((b) => b.min_y));
  const maxX = Math.max(...bbs.map((b) => b.max_x));
  const maxY = Math.max(...bbs.map((b) => b.max_y));
  const f = unitMode === "cm" ? 0.1 : 1;
  const u = unitMode;
  const label = selected.length === 1 ? selected[0].name ?? `Objeto #${selected[0].id}` : `${selected.length} objetos`;
  return `${label} · ${((maxX - minX) * f).toFixed(2)} × ${((maxY - minY) * f).toFixed(2)} ${u}`;
}

export function StatusBar({
  entities,
  selectedIds,
  cursorMm,
  zoomPct,
  unitMode,
  nudgeMm,
  snap,
  hardwareLabel,
  hardwareConnected,
  onOpenQuickNudge,
}: Props) {
  const f = unitMode === "cm" ? 0.1 : 1;
  return (
    <footer className="status-bar">
      <div className="status-left">
        <span>{selSummary(entities, selectedIds, unitMode)}</span>
        <span className="mono" style={{ color: "var(--ink-muted)" }}>
          X: {(cursorMm.x * f).toFixed(2)} · Y: {(cursorMm.y * f).toFixed(2)} {unitMode}
        </span>
      </div>

      <div className="status-right mono">
        <button
          type="button"
          className="status-pill-btn"
          onClick={onOpenQuickNudge}
          title="Pressione Enter no canvas para editar rapidamente a distância das setas"
        >
          Desloc.: {(nudgeMm * f).toFixed(2)} {unitMode} (Enter)
        </button>
        <span style={{ color: snap.enabled ? "var(--state-ready)" : "var(--ink-muted)" }}>
          Snap: {snap.enabled ? "Ativo" : "Desligado"}
        </span>
        <span>Zoom: {Math.round(zoomPct)}%</span>
        <span>
          <span className={`status-dot ${hardwareConnected ? "" : "offline"}`} />
          {hardwareLabel}
        </span>
      </div>
    </footer>
  );
}

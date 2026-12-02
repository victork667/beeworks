import { useEffect, useRef, useState } from "react";
import {
  IconCopy,
  IconDuplicate,
  IconExport,
  IconImport,
  IconNewDoc,
  IconPaste,
  IconRedo,
  IconUndo,
} from "./Icons";
import type { SnapSettings } from "../types/beeworks";

interface Props {
  canUndo: boolean;
  canRedo: boolean;
  selectedCount: number;
  hasClipboard: boolean;
  zoomPct: number;
  showRulers: boolean;
  showGrid: boolean;
  showGuides: boolean;
  snap: SnapSettings;
  onNewTab: () => void;
  onImportClick: () => void;
  onExportSvg: () => void;
  onUndo: () => void;
  onRedo: () => void;
  onCopy: () => void;
  onPaste: () => void;
  onDuplicate: () => void;
  onZoomPreset: (pct: number) => void;
  onFitBed: () => void;
  onZoomSelection: () => void;
  onToggleRulers: () => void;
  onToggleGrid: () => void;
  onToggleGuides: () => void;
  onChangeSnap: (next: SnapSettings) => void;
}

export function StandardBar(props: Props) {
  const [snapOpen, setSnapOpen] = useState(false);
  const snapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (snapRef.current && !snapRef.current.contains(e.target as Node)) {
        setSnapOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, []);

  const toggleSnapField = (k: keyof SnapSettings) => {
    props.onChangeSnap({ ...props.snap, [k]: !props.snap[k] });
  };

  return (
    <div className="standard-bar">
      <button type="button" className="icon-btn" onClick={props.onNewTab} title="Novo Documento (Ctrl+N)">
        <IconNewDoc />
      </button>
      <button type="button" className="icon-btn" onClick={props.onImportClick} title="Importar Vetor/Imagem (Ctrl+I)">
        <IconImport />
      </button>
      <button type="button" className="icon-btn" onClick={props.onExportSvg} title="Exportar SVG (Ctrl+E)">
        <IconExport />
      </button>

      <div className="bar-sep" />

      <button type="button" className="icon-btn" disabled={!props.canUndo} onClick={props.onUndo} title="Desfazer (Ctrl+Z)">
        <IconUndo />
      </button>
      <button type="button" className="icon-btn" disabled={!props.canRedo} onClick={props.onRedo} title="Refazer (Ctrl+Y)">
        <IconRedo />
      </button>

      <div className="bar-sep" />

      <button type="button" className="icon-btn" disabled={props.selectedCount < 1} onClick={props.onCopy} title="Copiar (Ctrl+C)">
        <IconCopy />
      </button>
      <button type="button" className="icon-btn" disabled={!props.hasClipboard} onClick={props.onPaste} title="Colar (Ctrl+V)">
        <IconPaste />
      </button>
      <button type="button" className="icon-btn" disabled={props.selectedCount < 1} onClick={props.onDuplicate} title="Duplicar (Ctrl+D / +)">
        <IconDuplicate />
      </button>

      <div className="bar-sep" />

      <select
        className="compact-select mono"
        value={String(Math.round(props.zoomPct))}
        onChange={(e) => {
          const val = e.target.value;
          if (val === "fit") props.onFitBed();
          else if (val === "sel") props.onZoomSelection();
          else props.onZoomPreset(Number(val));
          e.currentTarget.blur();
        }}
        title="Nível de Zoom"
      >
        <option value={String(Math.round(props.zoomPct))}>{Math.round(props.zoomPct)}%</option>
        <option value="25">25%</option>
        <option value="50">50%</option>
        <option value="100">100%</option>
        <option value="200">200%</option>
        <option value="400">400%</option>
        <option value="fit">Mesa (F4)</option>
        <option value="sel">Seleção</option>
      </select>

      <button type="button" className="icon-btn" onClick={props.onFitBed} title="Enquadrar Mesa (F4)">
        <svg width="16" height="16" viewBox="0 0 20 20" fill="none">
          <rect x="3" y="3" width="14" height="14" stroke="currentColor" strokeWidth="1.4" strokeDasharray="2 2" />
          <rect x="6.5" y="6.5" width="7" height="7" stroke="#F5B800" strokeWidth="1.5" />
        </svg>
      </button>

      <div className="bar-sep" />

      <button
        type="button"
        className={`icon-btn ${props.showRulers ? "active" : ""}`}
        onClick={props.onToggleRulers}
        title="Mostrar / Ocultar Réguas"
      >
        <svg width="16" height="16" viewBox="0 0 20 20" fill="none">
          <path d="M3.5 4.5H16.5V8.5H7.5V16.5H3.5V4.5Z" stroke="currentColor" strokeWidth="1.5" />
        </svg>
      </button>

      <button
        type="button"
        className={`icon-btn ${props.showGrid ? "active" : ""}`}
        onClick={props.onToggleGrid}
        title="Mostrar / Ocultar Grade"
      >
        <svg width="16" height="16" viewBox="0 0 20 20" fill="none">
          <path d="M3.5 7.5H16.5M3.5 12.5H16.5M7.5 3.5V16.5M12.5 3.5V16.5" stroke="currentColor" strokeWidth="1.3" />
        </svg>
      </button>

      <button
        type="button"
        className={`icon-btn ${props.showGuides ? "active" : ""}`}
        onClick={props.onToggleGuides}
        title="Mostrar / Ocultar Linhas-Guia"
      >
        <svg width="16" height="16" viewBox="0 0 20 20" fill="none">
          <line x1="3.5" y1="10" x2="16.5" y2="10" stroke="#38BDF8" strokeWidth="1.5" strokeDasharray="2 2" />
          <line x1="10" y1="3.5" x2="10" y2="16.5" stroke="#38BDF8" strokeWidth="1.5" strokeDasharray="2 2" />
        </svg>
      </button>

      <div className="menu-trigger-wrap" ref={snapRef}>
        <button
          type="button"
          className={`icon-btn ${props.snap.enabled ? "active" : ""}`}
          onClick={() => setSnapOpen((o) => !o)}
          title="Alinhar a (Snap Magnético ponto-a-ponto e linha-a-linha)"
          style={{ padding: "0 8px" }}
        >
          <svg width="15" height="15" viewBox="0 0 20 20" fill="none">
            <path d="M6 4V11C6 13.8 7.8 15.5 10 15.5C12.2 15.5 14 13.8 14 11V4" stroke="currentColor" strokeWidth="1.6" />
            <line x1="4.5" y1="6.5" x2="7.5" y2="6.5" stroke="currentColor" strokeWidth="1.5" />
            <line x1="12.5" y1="6.5" x2="15.5" y2="6.5" stroke="currentColor" strokeWidth="1.5" />
          </svg>
          <span>Alinhar a ▾</span>
        </button>

        {snapOpen && (
          <div className="menu-dropdown" style={{ top: 28, left: 0 }}>
            {(
              [
                ["enabled", "Snap Magnético Ativo"],
                ["nodes", "Ponto ↔ Ponto (Nós)"],
                ["edges", "Linha ↔ Linha (Bordas Alinhadas)"],
                ["centers", "Centros de Objetos"],
                ["midpoints", "Pontos Médios"],
                ["guides", "Linhas-Guia"],
                ["grid", "Grade da Mesa"],
                ["origin", "Origem (0,0) e Centro Mesa"],
              ] as Array<[keyof SnapSettings, string]>
            ).map(([k, label]) => (
              <button key={k} type="button" className="menu-item" onClick={() => toggleSnapField(k)}>
                <span>{label}</span>
                <span className="mono" style={{ color: props.snap[k] ? "var(--state-ready)" : "var(--ink-muted)" }}>
                  {props.snap[k] ? "ON" : "OFF"}
                </span>
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

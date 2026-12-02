import { useEffect, useRef, useState } from "react";
import {
  IconCopy,
  IconDuplicate,
  IconExport,
  IconFitBed,
  IconGrid,
  IconGuides,
  IconImport,
  IconMagnet,
  IconNewDoc,
  IconPaste,
  IconRedo,
  IconRulers,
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
      <div className="bar-capsule" title="Documento & Arquivos">
        <button type="button" className="icon-btn" onClick={props.onNewTab} title="Novo Documento (Ctrl+N)">
          <IconNewDoc />
        </button>
        <button type="button" className="icon-btn" onClick={props.onImportClick} title="Importar Vetor/Imagem (Ctrl+I)">
          <IconImport />
        </button>
        <button type="button" className="icon-btn" onClick={props.onExportSvg} title="Exportar SVG (Ctrl+E)">
          <IconExport />
        </button>
      </div>

      <div className="bar-capsule" title="Histórico">
        <button type="button" className="icon-btn" disabled={!props.canUndo} onClick={props.onUndo} title="Desfazer (Ctrl+Z)">
          <IconUndo />
        </button>
        <button type="button" className="icon-btn" disabled={!props.canRedo} onClick={props.onRedo} title="Refazer (Ctrl+Y)">
          <IconRedo />
        </button>
      </div>

      <div className="bar-capsule" title="Edição Rápida">
        <button type="button" className="icon-btn" disabled={props.selectedCount < 1} onClick={props.onCopy} title="Copiar (Ctrl+C)">
          <IconCopy />
        </button>
        <button type="button" className="icon-btn" disabled={!props.hasClipboard} onClick={props.onPaste} title="Colar (Ctrl+V)">
          <IconPaste />
        </button>
        <button type="button" className="icon-btn" disabled={props.selectedCount < 1} onClick={props.onDuplicate} title="Duplicar (Ctrl+D / +)">
          <IconDuplicate />
        </button>
      </div>

      <div className="bar-capsule" title="Zoom e Enquadramento">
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
          <IconFitBed />
        </button>
      </div>

      <div className="bar-capsule" title="Guias Auxiliares e Snap Magnético">
        <button
          type="button"
          className={`bar-toggle-btn ${props.showRulers ? "active" : ""}`}
          onClick={props.onToggleRulers}
          title="Mostrar / Ocultar Réguas"
        >
          <span className="toggle-dot" />
          <IconRulers />
          <span>Réguas</span>
        </button>

        <button
          type="button"
          className={`bar-toggle-btn ${props.showGrid ? "active" : ""}`}
          onClick={props.onToggleGrid}
          title="Mostrar / Ocultar Grade"
        >
          <span className="toggle-dot" />
          <IconGrid />
          <span>Grade</span>
        </button>

        <button
          type="button"
          className={`bar-toggle-btn ${props.showGuides ? "active" : ""}`}
          onClick={props.onToggleGuides}
          title="Mostrar / Ocultar Linhas-Guia"
        >
          <span className="toggle-dot" />
          <IconGuides />
          <span>Guias</span>
        </button>

        <div className="menu-trigger-wrap" ref={snapRef}>
          <button
            type="button"
            className={`bar-toggle-btn snap-main ${props.snap.enabled ? "active" : ""}`}
            onClick={() => setSnapOpen((o) => !o)}
            title="Alinhar a (Snap Magnético ponto-a-ponto e linha-a-linha)"
          >
            <span className="toggle-dot" />
            <IconMagnet />
            <span>Snap ▾</span>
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
    </div>
  );
}

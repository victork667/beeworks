import { useEffect, useRef, useState } from "react";
import {
  IconCopy,
  IconDimToggle,
  IconDuplicate,
  IconExport,
  IconFitBed,
  IconGrid,
  IconGuides,
  IconImport,
  IconMagnet,
  IconNewDoc,
  IconOpenProject,
  IconPaste,
  IconRedo,
  IconRulers,
  IconSaveProject,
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
  showDimensions: boolean;
  snap: SnapSettings;
  snapOpen?: boolean;
  onToggleSnapMenu?: () => void;
  onCloseSnapMenu?: () => void;
  onNewTab: () => void;
  onOpenBw: () => void;
  onSaveBw: () => void;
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
  onToggleDimensions: () => void;
  onChangeSnap: (next: SnapSettings) => void;
}

export function StandardBar(props: Props) {
  const [localSnapOpen, setLocalSnapOpen] = useState(false);
  const [snapPos, setSnapPos] = useState<{ top: number; left: number }>({ top: 68, left: 420 });
  const snapRef = useRef<HTMLDivElement | null>(null);
  const snapBtnRef = useRef<HTMLButtonElement | null>(null);
  const isSnapOpen = props.snapOpen ?? localSnapOpen;

  const setSnapClosed = () => {
    setLocalSnapOpen(false);
    props.onCloseSnapMenu?.();
  };

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (snapRef.current && !snapRef.current.contains(e.target as Node)) {
        setLocalSnapOpen(false);
        props.onCloseSnapMenu?.();
      }
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [props.onCloseSnapMenu]);

  useEffect(() => {
    if (isSnapOpen && snapBtnRef.current) {
      const r = snapBtnRef.current.getBoundingClientRect();
      setSnapPos({
        top: Math.round(r.bottom + 4),
        left: Math.max(8, Math.min(window.innerWidth - 260, Math.round(r.left))),
      });
    }
  }, [isSnapOpen]);

  const toggleSnapField = (k: keyof SnapSettings) => {
    props.onChangeSnap({ ...props.snap, [k]: !props.snap[k] });
  };

  return (
    <div className="standard-bar">
      <div className="bar-capsule" title="Documento & Projetos .bw">
        <button type="button" className="icon-btn" onClick={props.onNewTab} title="Novo Documento (Ctrl+N)">
          <IconNewDoc />
        </button>
        <button type="button" className="icon-btn" onClick={props.onOpenBw} title="Abrir Projeto BeeWorks (.bw) (Ctrl+O)">
          <IconOpenProject />
        </button>
        <button type="button" className="icon-btn" onClick={props.onSaveBw} title="Salvar Projeto BeeWorks (.bw) (Ctrl+S)">
          <IconSaveProject />
        </button>
        <button type="button" className="icon-btn" onClick={props.onImportClick} title="Importar Vetor/Imagem (Ctrl+I)">
          <IconImport />
        </button>
        <button type="button" className="icon-btn" onClick={props.onExportSvg} title="Exportar Multi-Formato SVG/DXF/PLT/PDF/RD (Ctrl+E)">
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

        <button
          type="button"
          className={`bar-toggle-btn ${props.showDimensions ? "active" : ""}`}
          onClick={props.onToggleDimensions}
          title="Mostrar / Ocultar Cotas Técnicas"
        >
          <span className="toggle-dot" />
          <IconDimToggle />
          <span>Cotas</span>
        </button>

        <div className="menu-trigger-wrap" ref={snapRef}>
          <button
            ref={snapBtnRef}
            type="button"
            className={`bar-toggle-btn snap-main ${props.snap.enabled ? "active" : ""}`}
            onClick={() => {
              if (snapBtnRef.current) {
                const r = snapBtnRef.current.getBoundingClientRect();
                setSnapPos({
                  top: Math.round(r.bottom + 4),
                  left: Math.max(8, Math.min(window.innerWidth - 260, Math.round(r.left))),
                });
              }
              if (props.onToggleSnapMenu) props.onToggleSnapMenu();
              else setLocalSnapOpen((o) => !o);
            }}
            title="Alinhar a (Snap Magnético ponto-a-ponto e linha-a-linha · Tecla U)"
          >
            <span className="toggle-dot" />
            <IconMagnet />
            <span>Snap ▾</span>
          </button>

          {isSnapOpen && (
            <div
              className="menu-dropdown"
              style={{
                position: "fixed",
                top: snapPos.top,
                left: snapPos.left,
                zIndex: 1200,
              }}
            >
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
              <div className="menu-divider" />
              <button type="button" className="menu-item" onClick={setSnapClosed}>
                <span style={{ color: "var(--ink-muted)" }}>Fechar</span>
                <span className="menu-kbd">U / Esc</span>
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

import type { ReactNode } from "react";
import type { ToolKind } from "../types/beeworks";

interface Props {
  activeTool: ToolKind;
  onSelectTool: (tool: ToolKind) => void;
}

export function Toolbar({ activeTool, onSelectTool }: Props) {
  const tools: Array<{ id: ToolKind | "sep"; label: string; icon?: ReactNode }> = [
    {
      id: "select",
      label: "Seleção (V)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <path d="M5 3L5 15L8.5 11.5L12 16L14 14.5L10.5 10L15 10L5 3Z" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" />
        </svg>
      ),
    },
    {
      id: "shape",
      label: "Forma / Nós Bézier (F10 / N)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <path d="M4 14.5C6.5 6.5 12 4.5 16 5.5" stroke="currentColor" strokeWidth="1.5" />
          <rect x="2.5" y="13" width="3.5" height="3.5" fill="currentColor" />
          <path d="M13 7L17.5 11L13.5 13L13 7Z" stroke="#F5B800" strokeWidth="1.4" />
        </svg>
      ),
    },
    {
      id: "zoom",
      label: "Zoom (Z)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <circle cx="9" cy="9" r="5" stroke="currentColor" strokeWidth="1.5" />
          <line x1="12.8" y1="12.8" x2="16.5" y2="16.5" stroke="currentColor" strokeWidth="1.6" />
        </svg>
      ),
    },
    {
      id: "pan",
      label: "Mão / Pan (H)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <path d="M7.5 10V4.5C7.5 3.8 8.7 3.8 8.7 4.5V9.5M8.7 9V3.8C8.7 3.1 10 3.1 10 3.8V9.5M10 9V4.2C10 3.5 11.3 3.5 11.3 4.2V10M11.3 9.5V5.5C11.3 4.8 12.6 4.8 12.6 5.5V12.5C12.6 15 11 16.5 9 16.5C7 16.5 5.5 15 5 12.8L4 10C3.8 9.2 4.9 8.7 5.5 9.4L7.5 11.5" stroke="currentColor" strokeWidth="1.3" strokeLinejoin="round" />
        </svg>
      ),
    },
    { id: "sep", label: "" },
    {
      id: "bezier",
      label: "Caneta Bézier (B)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <path d="M4 15C6 8 11 5 16 6" stroke="currentColor" strokeWidth="1.5" />
          <line x1="6" y1="8" x2="13" y2="4" stroke="#38BDF8" strokeWidth="1.2" />
          <rect x="2.5" y="13.5" width="3" height="3" fill="currentColor" />
          <circle cx="13" cy="4" r="1.5" fill="#F5B800" />
        </svg>
      ),
    },
    {
      id: "freehand",
      label: "Mão Livre / Polilinha (F5 / F)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <path d="M3.5 14C5.5 9 8 15 10.5 8.5C12.2 4.5 14.5 11.5 16.5 7" stroke="currentColor" strokeWidth="1.5" />
        </svg>
      ),
    },
    {
      id: "line",
      label: "Linha 2 Pontos (L)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <line x1="4" y1="16" x2="16" y2="4" stroke="currentColor" strokeWidth="1.5" />
          <rect x="2.5" y="14.5" width="3" height="3" fill="currentColor" />
          <rect x="14.5" y="2.5" width="3" height="3" fill="currentColor" />
        </svg>
      ),
    },
    {
      id: "rect",
      label: "Retângulo (F6 / R)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <rect x="3.5" y="4.5" width="13" height="11" rx="1" stroke="currentColor" strokeWidth="1.5" />
        </svg>
      ),
    },
    {
      id: "ellipse",
      label: "Elipse / Arco (F7 / O)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <circle cx="10" cy="10" r="6.5" stroke="currentColor" strokeWidth="1.5" />
        </svg>
      ),
    },
    {
      id: "polygon",
      label: "Polígono / Estrela (Y)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <polygon points="10,3 16,6.5 16,13.5 10,17 4,13.5 4,6.5" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="miter" />
        </svg>
      ),
    },
    {
      id: "text",
      label: "Texto Vetorial (F8 / T)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <path d="M5 16L10 4L15 16" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="miter" />
          <line x1="6.8" y1="12" x2="13.2" y2="12" stroke="currentColor" strokeWidth="1.5" />
        </svg>
      ),
    },
    {
      id: "dimension",
      label: "Cota Inteligente (D)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <line x1="3.5" y1="5" x2="3.5" y2="15" stroke="currentColor" strokeWidth="1.3" />
          <line x1="16.5" y1="5" x2="16.5" y2="15" stroke="currentColor" strokeWidth="1.3" />
          <line x1="4" y1="10" x2="16" y2="10" stroke="#F5B800" strokeWidth="1.5" />
          <path d="M6.5 8L3.8 10L6.5 12M13.5 8L16.2 10L13.5 12" stroke="#F5B800" strokeWidth="1.3" strokeLinejoin="round" />
        </svg>
      ),
    },
    {
      id: "measure",
      label: "Medição / Trena (M)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <path d="M3 14.5L14.5 3L17 5.5L5.5 17L3 14.5Z" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" />
          <line x1="6.5" y1="11" x2="8.3" y2="12.8" stroke="#2DD4BF" strokeWidth="1.3" />
          <line x1="9.5" y1="8" x2="11.3" y2="9.8" stroke="#2DD4BF" strokeWidth="1.3" />
          <line x1="12.5" y1="5" x2="14.3" y2="6.8" stroke="#2DD4BF" strokeWidth="1.3" />
        </svg>
      ),
    },
    { id: "sep", label: "" },
    {
      id: "simulate",
      label: "Simulador CAM (S)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <circle cx="10" cy="10" r="6.5" stroke="currentColor" strokeWidth="1.5" />
          <line x1="10" y1="2" x2="10" y2="18" stroke="currentColor" strokeWidth="1.4" />
          <line x1="2" y1="10" x2="18" y2="10" stroke="currentColor" strokeWidth="1.4" />
        </svg>
      ),
    },
  ];

  return (
    <aside className="left-toolbox" aria-label="Caixa de ferramentas CAD">
      {tools.map((t, idx) =>
        t.id === "sep" ? (
          <div key={`sep-${idx}`} className="tool-divider" />
        ) : (
          <button
            key={t.id}
            type="button"
            className={`tool-btn ${activeTool === t.id ? "active" : ""}`}
            onClick={() => onSelectTool(t.id as ToolKind)}
            title={t.label}
            aria-label={t.label}
          >
            {t.icon}
          </button>
        )
      )}
    </aside>
  );
}

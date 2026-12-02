import type { ReactNode } from "react";
import type { ToolKind } from "../types/beeworks";

interface Props {
  activeTool: ToolKind;
  onSelectTool: (tool: ToolKind) => void;
}

export function Toolbar({ activeTool, onSelectTool }: Props) {
  const tools: Array<{ id: ToolKind; label: string; icon: ReactNode }> = [
    {
      id: "select",
      label: "Selecionar (V)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <path
            d="M5 3L5 15L8.5 11.5L12 16L14 14.5L10.5 10L15 10L5 3Z"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinejoin="round"
          />
        </svg>
      ),
    },
    {
      id: "rect",
      label: "Retângulo (R)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <rect
            x="3.5"
            y="4.5"
            width="13"
            height="11"
            rx="1"
            stroke="currentColor"
            strokeWidth="1.5"
          />
        </svg>
      ),
    },
    {
      id: "ellipse",
      label: "Elipse / Círculo (E)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <circle cx="10" cy="10" r="6.5" stroke="currentColor" strokeWidth="1.5" />
        </svg>
      ),
    },
    {
      id: "polygon",
      label: "Hexágono / Polígono (Y)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <polygon
            points="10,3 16,6.5 16,13.5 10,17 4,13.5 4,6.5"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinejoin="miter"
          />
        </svg>
      ),
    },
    {
      id: "line",
      label: "Linha Vetorial (L)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <line x1="4" y1="16" x2="16" y2="4" stroke="currentColor" strokeWidth="1.5" />
          <rect x="2.5" y="14.5" width="3" height="3" fill="currentColor" />
          <rect x="14.5" y="2.5" width="3" height="3" fill="currentColor" />
        </svg>
      ),
    },
    {
      id: "simulate",
      label: "Visualizar Trajetória CAM (S)",
      icon: (
        <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
          <circle cx="10" cy="10" r="6.5" stroke="currentColor" strokeWidth="1.5" />
          <line x1="10" y1="2" x2="10" y2="18" stroke="currentColor" strokeWidth="1.5" />
          <line x1="2" y1="10" x2="18" y2="10" stroke="currentColor" strokeWidth="1.5" />
        </svg>
      ),
    },
  ];

  return (
    <aside className="toolbar" aria-label="Ferramentas CAD">
      {tools.map((t) => (
        <button
          key={t.id}
          type="button"
          className={`tool-btn ${activeTool === t.id ? "active" : ""}`}
          onClick={() => onSelectTool(t.id)}
          title={t.label}
          aria-label={t.label}
        >
          {t.icon}
        </button>
      ))}
    </aside>
  );
}

import { useEffect, useRef, useState, type ReactNode } from "react";
import type { ToolKind } from "../types/beeworks";

interface Props {
  activeTool: ToolKind;
  onSelectTool: (tool: ToolKind) => void;
}

interface FlyoutItem {
  id: ToolKind;
  label: string;
  shortcut?: string;
  icon: ReactNode;
}

interface ToolEntry {
  kind: "single" | "flyout" | "sep";
  id: string;
  items?: FlyoutItem[];
}

const ICONS: Record<ToolKind, ReactNode> = {
  select: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <path d="M5 3L5 15L8.5 11.5L12 16L14 14.5L10.5 10L15 10L5 3Z" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" />
    </svg>
  ),
  shape: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <path d="M4 14.5C6.5 6.5 12 4.5 16 5.5" stroke="currentColor" strokeWidth="1.5" />
      <rect x="2.5" y="13" width="3.5" height="3.5" fill="currentColor" />
      <path d="M13 7L17.5 11L13.5 13L13 7Z" stroke="#F5B800" strokeWidth="1.4" />
    </svg>
  ),
  zoom: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <circle cx="9" cy="9" r="5" stroke="currentColor" strokeWidth="1.5" />
      <line x1="12.8" y1="12.8" x2="16.5" y2="16.5" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  ),
  pan: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <path d="M7.5 10V4.5C7.5 3.8 8.7 3.8 8.7 4.5V9.5M8.7 9V3.8C8.7 3.1 10 3.1 10 3.8V9.5M10 9V4.2C10 3.5 11.3 3.5 11.3 4.2V10M11.3 9.5V5.5C11.3 4.8 12.6 4.8 12.6 5.5V12.5C12.6 15 11 16.5 9 16.5C7 16.5 5.5 15 5 12.8L4 10C3.8 9.2 4.9 8.7 5.5 9.4L7.5 11.5" stroke="currentColor" strokeWidth="1.3" strokeLinejoin="round" />
    </svg>
  ),
  bezier: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <path d="M4 15C6 8 11 5 16 6" stroke="currentColor" strokeWidth="1.5" />
      <line x1="6" y1="8" x2="13" y2="4" stroke="#38BDF8" strokeWidth="1.2" />
      <rect x="2.5" y="13.5" width="3" height="3" fill="currentColor" />
      <circle cx="13" cy="4" r="1.5" fill="#F5B800" />
    </svg>
  ),
  freehand: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <path d="M3.5 14C5.5 9 8 15 10.5 8.5C12.2 4.5 14.5 11.5 16.5 7" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  ),
  line: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <line x1="4" y1="16" x2="16" y2="4" stroke="currentColor" strokeWidth="1.5" />
      <rect x="2.5" y="14.5" width="3" height="3" fill="currentColor" />
      <rect x="14.5" y="2.5" width="3" height="3" fill="currentColor" />
    </svg>
  ),
  rect: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <rect x="3.5" y="4.5" width="13" height="11" rx="1" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  ),
  rect3pt: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <polygon points="3,11 11,4 17,10 9,17" stroke="currentColor" strokeWidth="1.4" />
      <circle cx="3" cy="11" r="1.5" fill="#F5B800" />
      <circle cx="11" cy="4" r="1.5" fill="#F5B800" />
      <circle cx="9" cy="17" r="1.5" fill="#38BDF8" />
    </svg>
  ),
  ellipse: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <circle cx="10" cy="10" r="6.5" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  ),
  ellipse3pt: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <ellipse cx="10" cy="10" rx="7" ry="4.2" transform="rotate(-25 10 10)" stroke="currentColor" strokeWidth="1.4" />
      <circle cx="4" cy="13" r="1.4" fill="#F5B800" />
      <circle cx="16" cy="7" r="1.4" fill="#F5B800" />
    </svg>
  ),
  polygon: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <polygon points="10,3 16,6.5 16,13.5 10,17 4,13.5 4,6.5" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="miter" />
    </svg>
  ),
  star: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <polygon points="10,2.5 12.2,7.3 17.5,7.9 13.5,11.5 14.6,16.8 10,14 5.4,16.8 6.5,11.5 2.5,7.9 7.8,7.3" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" />
    </svg>
  ),
  spiral: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <path d="M10 10C10 8.5 11.5 8 12.5 9C13.8 10.3 12.5 13 10.2 13C7.2 13 6 10.2 6.5 7.8C7.2 4.5 11.2 3.2 14.2 4.8C17.2 6.4 17.8 11.2 15.5 14.5" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
    </svg>
  ),
  common_shape: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <path d="M4 7.5H11.5V4.5L17 10L11.5 15.5V12.5H4V7.5Z" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" />
    </svg>
  ),
  impact: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <line x1="10" y1="2.5" x2="10" y2="6.2" stroke="currentColor" strokeWidth="1.4" />
      <line x1="10" y1="13.8" x2="10" y2="17.5" stroke="currentColor" strokeWidth="1.4" />
      <line x1="2.5" y1="10" x2="6.2" y2="10" stroke="currentColor" strokeWidth="1.4" />
      <line x1="13.8" y1="10" x2="17.5" y2="10" stroke="currentColor" strokeWidth="1.4" />
      <line x1="4.7" y1="4.7" x2="7.3" y2="7.3" stroke="#F5B800" strokeWidth="1.4" />
      <line x1="12.7" y1="12.7" x2="15.3" y2="15.3" stroke="#F5B800" strokeWidth="1.4" />
      <line x1="15.3" y1="4.7" x2="12.7" y2="7.3" stroke="#F5B800" strokeWidth="1.4" />
      <line x1="7.3" y1="12.7" x2="4.7" y2="15.3" stroke="#F5B800" strokeWidth="1.4" />
    </svg>
  ),
  graph_paper: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <rect x="3.5" y="3.5" width="13" height="13" stroke="currentColor" strokeWidth="1.4" />
      <line x1="7.8" y1="3.5" x2="7.8" y2="16.5" stroke="currentColor" strokeWidth="1.1" />
      <line x1="12.2" y1="3.5" x2="12.2" y2="16.5" stroke="currentColor" strokeWidth="1.1" />
      <line x1="3.5" y1="7.8" x2="16.5" y2="7.8" stroke="currentColor" strokeWidth="1.1" />
      <line x1="3.5" y1="12.2" x2="16.5" y2="12.2" stroke="currentColor" strokeWidth="1.1" />
    </svg>
  ),
  text: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <path d="M5 16L10 4L15 16" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="miter" />
      <line x1="6.8" y1="12" x2="13.2" y2="12" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  ),
  table: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <rect x="3" y="4" width="14" height="12" stroke="currentColor" strokeWidth="1.4" />
      <line x1="3" y1="8.5" x2="17" y2="8.5" stroke="#F5B800" strokeWidth="1.2" />
      <line x1="10" y1="4" x2="10" y2="16" stroke="currentColor" strokeWidth="1.2" />
    </svg>
  ),
  dimension: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <line x1="3.5" y1="5" x2="3.5" y2="15" stroke="currentColor" strokeWidth="1.3" />
      <line x1="16.5" y1="5" x2="16.5" y2="15" stroke="currentColor" strokeWidth="1.3" />
      <line x1="4" y1="10" x2="16" y2="10" stroke="#F5B800" strokeWidth="1.5" />
      <path d="M6.5 8L3.8 10L6.5 12M13.5 8L16.2 10L13.5 12" stroke="#F5B800" strokeWidth="1.3" strokeLinejoin="round" />
    </svg>
  ),
  measure: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <path d="M3 14.5L14.5 3L17 5.5L5.5 17L3 14.5Z" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" />
      <line x1="6.5" y1="11" x2="8.3" y2="12.8" stroke="#2DD4BF" strokeWidth="1.3" />
      <line x1="9.5" y1="8" x2="11.3" y2="9.8" stroke="#2DD4BF" strokeWidth="1.3" />
      <line x1="12.5" y1="5" x2="14.3" y2="6.8" stroke="#2DD4BF" strokeWidth="1.3" />
    </svg>
  ),
  simulate: (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
      <circle cx="10" cy="10" r="6.5" stroke="currentColor" strokeWidth="1.5" />
      <line x1="10" y1="2" x2="10" y2="18" stroke="currentColor" strokeWidth="1.4" />
      <line x1="2" y1="10" x2="18" y2="10" stroke="currentColor" strokeWidth="1.4" />
    </svg>
  ),
};

const TOOL_ENTRIES: ToolEntry[] = [
  { kind: "single", id: "select", items: [{ id: "select", label: "Seleção", shortcut: "V", icon: ICONS.select }] },
  { kind: "single", id: "shape", items: [{ id: "shape", label: "Forma / Nós Bézier", shortcut: "F10", icon: ICONS.shape }] },
  { kind: "single", id: "zoom", items: [{ id: "zoom", label: "Zoom", shortcut: "Z", icon: ICONS.zoom }] },
  { kind: "single", id: "pan", items: [{ id: "pan", label: "Mão / Pan", shortcut: "H", icon: ICONS.pan }] },
  { kind: "sep", id: "sep-1" },
  { kind: "single", id: "bezier", items: [{ id: "bezier", label: "Caneta Bézier", shortcut: "B", icon: ICONS.bezier }] },
  { kind: "single", id: "freehand", items: [{ id: "freehand", label: "Mão Livre / Polilinha", shortcut: "F5", icon: ICONS.freehand }] },
  { kind: "single", id: "line", items: [{ id: "line", label: "Linha 2 Pontos", shortcut: "L", icon: ICONS.line }] },
  {
    kind: "flyout",
    id: "grp-rect",
    items: [
      { id: "rect", label: "Retângulo", shortcut: "F6", icon: ICONS.rect },
      { id: "rect3pt", label: "Retângulo de 3 pontos", icon: ICONS.rect3pt },
    ],
  },
  {
    kind: "flyout",
    id: "grp-ellipse",
    items: [
      { id: "ellipse", label: "Elipse / Arco", shortcut: "F7", icon: ICONS.ellipse },
      { id: "ellipse3pt", label: "Elipse de 3 pontos", icon: ICONS.ellipse3pt },
    ],
  },
  {
    kind: "flyout",
    id: "grp-poly",
    items: [
      { id: "polygon", label: "Polígono", shortcut: "Y", icon: ICONS.polygon },
      { id: "star", label: "Estrela", icon: ICONS.star },
      { id: "spiral", label: "Espiral", shortcut: "A", icon: ICONS.spiral },
      { id: "common_shape", label: "Formas comuns", icon: ICONS.common_shape },
      { id: "impact", label: "Ferramenta de impacto", icon: ICONS.impact },
      { id: "graph_paper", label: "Papel gráfico", shortcut: "G", icon: ICONS.graph_paper },
    ],
  },
  {
    kind: "flyout",
    id: "grp-text",
    items: [
      { id: "text", label: "Texto", shortcut: "F8", icon: ICONS.text },
      { id: "table", label: "Tabela", icon: ICONS.table },
    ],
  },
  { kind: "single", id: "dimension", items: [{ id: "dimension", label: "Cota Inteligente (Fusion)", shortcut: "D", icon: ICONS.dimension }] },
  { kind: "single", id: "measure", items: [{ id: "measure", label: "Medição / Trena", shortcut: "M", icon: ICONS.measure }] },
  { kind: "sep", id: "sep-2" },
  { kind: "single", id: "simulate", items: [{ id: "simulate", label: "Simulador CAM", shortcut: "S", icon: ICONS.simulate }] },
];

export function Toolbar({ activeTool, onSelectTool }: Props) {
  const [groupChoice, setGroupChoice] = useState<Record<string, ToolKind>>({
    "grp-rect": "rect",
    "grp-ellipse": "ellipse",
    "grp-poly": "polygon",
    "grp-text": "text",
  });
  const [openFlyout, setOpenFlyout] = useState<{ id: string; top: number } | null>(null);
  const barRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    for (const entry of TOOL_ENTRIES) {
      if (entry.kind === "flyout" && entry.items?.some((it) => it.id === activeTool)) {
        setGroupChoice((prev) =>
          prev[entry.id] === activeTool ? prev : { ...prev, [entry.id]: activeTool }
        );
      }
    }
  }, [activeTool]);

  useEffect(() => {
    const close = (e: MouseEvent) => {
      if (barRef.current && !barRef.current.contains(e.target as Node)) {
        setOpenFlyout(null);
      }
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, []);

  return (
    <aside ref={barRef} className="left-toolbox" aria-label="Caixa de ferramentas CAD">
      {TOOL_ENTRIES.map((entry) => {
        if (entry.kind === "sep") {
          return <div key={entry.id} className="tool-divider" />;
        }
        const items = entry.items ?? [];
        if (entry.kind === "single") {
          const item = items[0];
          const title = item.shortcut ? `${item.label} (${item.shortcut})` : item.label;
          return (
            <button
              key={entry.id}
              type="button"
              className={`tool-btn ${activeTool === item.id ? "active" : ""}`}
              onClick={() => {
                setOpenFlyout(null);
                onSelectTool(item.id);
              }}
              title={title}
              aria-label={title}
            >
              {item.icon}
            </button>
          );
        }

        const currentId = groupChoice[entry.id] ?? items[0].id;
        const currentItem = items.find((i) => i.id === currentId) ?? items[0];
        const isGroupActive = items.some((i) => i.id === activeTool);
        const title = currentItem.shortcut
          ? `${currentItem.label} (${currentItem.shortcut}) · Clique dir. ou ▾ para mais`
          : `${currentItem.label} · Clique dir. ou ▾ para mais`;

        return (
          <div key={entry.id} className="tool-flyout-wrap">
            <button
              type="button"
              className={`tool-btn ${isGroupActive ? "active" : ""}`}
              onClick={() => {
                setOpenFlyout(null);
                onSelectTool(currentItem.id);
              }}
              onContextMenu={(e) => {
                e.preventDefault();
                const r = e.currentTarget.getBoundingClientRect();
                setOpenFlyout((prev) =>
                  prev?.id === entry.id ? null : { id: entry.id, top: Math.round(r.top) }
                );
              }}
              title={title}
              aria-label={currentItem.label}
            >
              {currentItem.icon}
            </button>
            <button
              type="button"
              className="tool-flyout-badge"
              title="Mais ferramentas deste grupo"
              aria-label={`Abrir submenu ${currentItem.label}`}
              onClick={(e) => {
                e.stopPropagation();
                const r = e.currentTarget.parentElement?.getBoundingClientRect();
                setOpenFlyout((prev) =>
                  prev?.id === entry.id
                    ? null
                    : { id: entry.id, top: Math.round(r ? r.top : 120) }
                );
              }}
            >
              ▾
            </button>

            {openFlyout?.id === entry.id && (
              <div
                className="tool-flyout-menu"
                style={{ top: Math.min(window.innerHeight - 250, openFlyout.top) }}
              >
                {items.map((sub) => (
                  <button
                    key={sub.id}
                    type="button"
                    className={`tool-flyout-item ${activeTool === sub.id ? "active" : ""}`}
                    onClick={() => {
                      setGroupChoice((prev) => ({ ...prev, [entry.id]: sub.id }));
                      onSelectTool(sub.id);
                      setOpenFlyout(null);
                    }}
                  >
                    <span className="tool-flyout-icon">{sub.icon}</span>
                    <span className="tool-flyout-label">{sub.label}</span>
                    {sub.shortcut && <span className="tool-flyout-kbd">{sub.shortcut}</span>}
                  </button>
                ))}
              </div>
            )}
          </div>
        );
      })}
    </aside>
  );
}

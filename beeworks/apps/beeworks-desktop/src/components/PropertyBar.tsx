import { useEffect, useRef, useState } from "react";
import {
  IconAlign,
  IconBeeHex,
  IconBreakApart,
  IconCombine,
  IconConvertToCurves,
  IconGroup,
  IconIntersect,
  IconKerf,
  IconMirrorH,
  IconMirrorV,
  IconTrim,
  IconUngroup,
  IconWeld,
} from "./Icons";
import type {
  AlignOp,
  Anchor9,
  BBox2,
  BezierNode,
  BooleanOp,
  CommonShapeKind,
  EllipseMode,
  NodeType,
  ParametricSketch,
  QuickConstraintOp,
  RenderEntityDto,
  SketchSolveReport,
  ToolKind,
  UnitMode,
} from "../types/beeworks";

interface Props {
  activeTool: ToolKind;
  bedWidthMm: number;
  bedHeightMm: number;
  unitMode: UnitMode;
  nudgeMm: number;
  dupDxMm: number;
  dupDyMm: number;
  gridStepMm: number;
  entities: RenderEntityDto[];
  selectedIds: number[];
  anchor9: Anchor9;
  keepAspect: boolean;
  // Shape/F10 node state
  selectedNode: BezierNode | null;
  hasSelectedSegment: boolean;
  // Tool options
  polySides: number;
  polyIsStar: boolean;
  polyInnerRatio: number;
  ellipseMode: EllipseMode;
  ellipseStartDeg: number;
  ellipseEndDeg: number;
  textDraft: string;
  textFont: string;
  textHeightMm: number;
  textTrackingPct: number;
  systemFonts?: string[];
  spiralTurns?: number;
  spiralLog?: boolean;
  commonShapeKind?: CommonShapeKind;
  gridCols?: number;
  gridRows?: number;
  impactRays?: number;
  impactInnerPct?: number;
  onChangePolyOpts: (sides: number, isStar: boolean, innerRatio: number) => void;
  onChangeEllipseOpts: (mode: EllipseMode, startDeg: number, endDeg: number) => void;
  onChangeTextOpts: (text: string, font: string, heightMm: number, trackingPct: number) => void;
  onChangeSpiralOpts?: (turns: number, log: boolean) => void;
  onChangeCommonShapeKind?: (kind: CommonShapeKind) => void;
  onChangeGridOpts?: (cols: number, rows: number) => void;
  onChangeImpactOpts?: (rays: number, innerPct: number) => void;
  onInsertTextAtCenter: () => void;
  onNodeAction: (
    action:
      | { kind: "type"; nodeType: NodeType }
      | { kind: "to_line" }
      | { kind: "to_curve" }
      | { kind: "add_node" }
      | { kind: "del_node" }
      | { kind: "close" }
      | { kind: "break" }
      | { kind: "reverse" }
      | { kind: "set_start" }
  ) => void;
  onChangeAnchor9: (a: Anchor9) => void;
  onToggleKeepAspect: () => void;
  onSetBedSize: (w: number, h: number) => void;
  onChangeUnitMode: (u: UnitMode) => void;
  onChangeNudgeMm: (v: number) => void;
  onChangeDupOffset: (dx: number, dy: number) => void;
  onChangeGridStepMm: (v: number) => void;
  onSetBounds: (x?: number, y?: number, w?: number, h?: number) => void;
  onRotateDeg: (deg: number) => void;
  onMirror: (horizontal: boolean) => void;
  onCornerRadius4: (radii: [number, number, number, number]) => void;
  onGroup: () => void;
  onUngroup: () => void;
  onCombine: () => void;
  onBreakApart: () => void;
  onConvertToCurves: () => void;
  onAlign: (op: AlignOp) => void;
  onBoolean: (op: BooleanOp) => void;
  onOffset: (deltaMm: number) => void;
  sketch?: ParametricSketch | null;
  sketchReport?: SketchSolveReport | null;
  onFilletCorners?: (radiusMm: number) => void;
  onToggleConstruction?: () => void;
  onOpenSketchModal?: () => void;
  onApplyQuickConstraint?: (op: QuickConstraintOp) => void;
}

const ANCHOR_ORDER: Anchor9[] = [
  "top_left",
  "top_center",
  "top_right",
  "mid_left",
  "center",
  "mid_right",
  "bottom_left",
  "bottom_center",
  "bottom_right",
];

function computeSelectionBBox(entities: RenderEntityDto[], ids: number[]): BBox2 | null {
  const set = new Set(ids);
  let out: BBox2 | null = null;
  for (const e of entities) {
    if (!set.has(e.id) || !e.bbox) continue;
    if (!out) out = { ...e.bbox };
    else {
      out.min_x = Math.min(out.min_x, e.bbox.min_x);
      out.min_y = Math.min(out.min_y, e.bbox.min_y);
      out.max_x = Math.max(out.max_x, e.bbox.max_x);
      out.max_y = Math.max(out.max_y, e.bbox.max_y);
    }
  }
  return out;
}

function getAnchorCoord(bb: BBox2, a: Anchor9): { x: number; y: number } {
  const cx = (bb.min_x + bb.max_x) * 0.5;
  const cy = (bb.min_y + bb.max_y) * 0.5;
  return {
    x: a.includes("left") ? bb.min_x : a.includes("right") ? bb.max_x : cx,
    y: a.includes("top") ? bb.min_y : a.includes("bottom") ? bb.max_y : cy,
  };
}

export function PropertyBar(props: Props) {
  const factor = props.unitMode === "cm" ? 0.1 : 1;
  const unitLabel = props.unitMode;
  const selBb = computeSelectionBBox(props.entities, props.selectedIds);
  const selEntity =
    props.selectedIds.length === 1
      ? props.entities.find((e) => e.id === props.selectedIds[0]) ?? null
      : null;
  const anchorPt = selBb ? getAnchorCoord(selBb, props.anchor9) : null;

  const [bedWStr, setBedWStr] = useState((props.bedWidthMm * factor).toFixed(1));
  const [bedHStr, setBedHStr] = useState((props.bedHeightMm * factor).toFixed(1));
  const [xStr, setXStr] = useState("");
  const [yStr, setYStr] = useState("");
  const [wStr, setWStr] = useState("");
  const [hStr, setHStr] = useState("");
  const [rotStr, setRotStr] = useState("0.0");
  const [radii4, setRadii4] = useState<[number, number, number, number]>([0, 0, 0, 0]);
  const [lockCorners, setLockCorners] = useState(true);
  const [constraintsOpen, setConstraintsOpen] = useState(false);
  const [moreOpen, setMoreOpen] = useState(false);
  const [barCompact, setBarCompact] = useState(false);
  const barRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const el = barRef.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const check = () => setBarCompact(el.clientWidth < 1340);
    check();
    const ro = new ResizeObserver(check);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  useEffect(() => {
    setBedWStr((props.bedWidthMm * factor).toFixed(1));
    setBedHStr((props.bedHeightMm * factor).toFixed(1));
  }, [props.bedWidthMm, props.bedHeightMm, factor]);

  useEffect(() => {
    if (selEntity?.corner_radii) {
      const cr = selEntity.corner_radii;
      setRadii4([cr[0], cr[1], cr[2], cr[3]]);
      const allEqual =
        Math.abs(cr[0] - cr[1]) < 1e-3 &&
        Math.abs(cr[0] - cr[2]) < 1e-3 &&
        Math.abs(cr[0] - cr[3]) < 1e-3;
      setLockCorners(allEqual);
    } else {
      setRadii4([0, 0, 0, 0]);
    }
  }, [
    selEntity?.id,
    selEntity?.corner_radii?.[0],
    selEntity?.corner_radii?.[1],
    selEntity?.corner_radii?.[2],
    selEntity?.corner_radii?.[3],
  ]);

  const updateCorner = (idx: number, val: number) => {
    const clean = Math.max(0, val);
    const next: [number, number, number, number] = lockCorners
      ? [clean, clean, clean, clean]
      : ([...radii4] as [number, number, number, number]);
    if (!lockCorners) next[idx] = clean;
    setRadii4(next);
  };

  useEffect(() => {
    if (selBb && anchorPt) {
      setXStr((anchorPt.x * factor).toFixed(2));
      setYStr((anchorPt.y * factor).toFixed(2));
      setWStr(((selBb.max_x - selBb.min_x) * factor).toFixed(2));
      setHStr(((selBb.max_y - selBb.min_y) * factor).toFixed(2));
    }
  }, [selBb?.min_x, selBb?.min_y, selBb?.max_x, selBb?.max_y, props.anchor9, factor]);

  if (props.activeTool === "shape") {
    return (
      <div className="property-bar">
        <span className="prop-badge-hex">
          <IconBeeHex size={13} />
          Nós (F10)
        </span>

        <div className="prop-section">
          <span className="prop-label" style={{ color: "var(--ink-muted)" }}>Tipo:</span>
          <button
            type="button"
            className={`icon-btn ${props.selectedNode?.node_type === "Cusp" ? "active" : ""}`}
            disabled={!props.selectedNode}
            onClick={() => props.onNodeAction({ kind: "type", nodeType: "Cusp" })}
            title="Nó Cúspide (alças independentes)"
          >
            Cúspide
          </button>
          <button
            type="button"
            className={`icon-btn ${props.selectedNode?.node_type === "Smooth" ? "active" : ""}`}
            disabled={!props.selectedNode}
            onClick={() => props.onNodeAction({ kind: "type", nodeType: "Smooth" })}
            title="Nó Suave (alças colineares)"
          >
            Suave
          </button>
          <button
            type="button"
            className={`icon-btn ${props.selectedNode?.node_type === "Symmetrical" ? "active" : ""}`}
            disabled={!props.selectedNode}
            onClick={() => props.onNodeAction({ kind: "type", nodeType: "Symmetrical" })}
            title="Nó Simétrico (alças iguais)"
          >
            Simétrico
          </button>
        </div>

        <div className="prop-section">
          <span className="prop-label" style={{ color: "var(--ink-muted)" }}>Segmento:</span>
          <button
            type="button"
            className="icon-btn"
            disabled={!props.hasSelectedSegment}
            onClick={() => props.onNodeAction({ kind: "to_line" })}
            title="Converter segmento para Linha reta"
          >
            Linha
          </button>
          <button
            type="button"
            className="icon-btn"
            disabled={!props.hasSelectedSegment}
            onClick={() => props.onNodeAction({ kind: "to_curve" })}
            title="Converter segmento para Curva Bézier"
          >
            Curva
          </button>
          <button
            type="button"
            className="icon-btn"
            disabled={!props.hasSelectedSegment}
            onClick={() => props.onNodeAction({ kind: "add_node" })}
            title="Adicionar nó no meio do segmento (De Casteljau)"
          >
            + Nó
          </button>
          <button
            type="button"
            className="icon-btn"
            disabled={!props.selectedNode}
            onClick={() => props.onNodeAction({ kind: "del_node" })}
            title="Excluir nó selecionado"
          >
            - Nó
          </button>
        </div>

        <div className="prop-section">
          <span className="prop-label" style={{ color: "var(--ink-muted)" }}>Contorno:</span>
          <button
            type="button"
            className="icon-btn"
            disabled={props.selectedIds.length === 0}
            onClick={() => props.onNodeAction({ kind: "close" })}
            title="Fechar curva / Unir pontas"
          >
            Fechar
          </button>
          <button
            type="button"
            className="icon-btn"
            disabled={!props.selectedNode}
            onClick={() => props.onNodeAction({ kind: "break" })}
            title="Quebrar contorno no nó"
          >
            Quebrar
          </button>
          <button
            type="button"
            className="icon-btn"
            disabled={props.selectedIds.length === 0}
            onClick={() => props.onNodeAction({ kind: "reverse" })}
            title="Inverter sentido do corte"
          >
            Inverter
          </button>
          <button
            type="button"
            className="icon-btn"
            disabled={!props.selectedNode}
            onClick={() => props.onNodeAction({ kind: "set_start" })}
            title="Definir como ponto inicial do laser"
            style={{ color: props.selectedNode ? "var(--gold-hover)" : undefined }}
          >
            ★ Início
          </button>
        </div>

        {props.selectedNode ? (
          <div className="prop-section">
            <span className="mono" style={{ fontSize: 11, color: "var(--gold-hover)" }}>
              X:{props.selectedNode.pos.x.toFixed(2)} Y:{props.selectedNode.pos.y.toFixed(2)} mm
            </span>
          </div>
        ) : (
          <span className="prop-label" style={{ color: "var(--ink-muted)" }}>
            Arraste linha p/ curvar · Duplo clique: +Nó
          </span>
        )}

        {selEntity && (
          <>
            <div className="bar-sep" />
            <div className="prop-group" title="Arraste as alças nos cantos no canvas (Shift = canto individual)">
              <span className="prop-label">Cantos</span>
              {selEntity.corner_radii && (
                <button
                  type="button"
                  className={`icon-btn ${lockCorners ? "active" : ""}`}
                  onClick={() => setLockCorners((v) => !v)}
                  title={lockCorners ? "Cantos sincronizados" : "4 cantos independentes"}
                >
                  {lockCorners ? "≡" : "4"}
                </button>
              )}
              {lockCorners || !selEntity.corner_radii ? (
                <div className="prop-input-wrap">
                  <input
                    type="number"
                    step="0.5"
                    min="0"
                    className="prop-input narrow"
                    value={Number(radii4[0].toFixed(1))}
                    onChange={(e) => updateCorner(0, Number(e.target.value) || 0)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        if (selEntity.corner_radii) props.onCornerRadius4(radii4);
                        else props.onFilletCorners?.(radii4[0]);
                        e.currentTarget.blur();
                      }
                    }}
                  />
                  <span className="prop-unit">mm</span>
                </div>
              ) : (
                radii4.map((rv, idx) => (
                  <input
                    key={idx}
                    type="number"
                    step="0.5"
                    min="0"
                    className="prop-input narrow"
                    style={{ width: 42, padding: "0 4px" }}
                    value={Number(rv.toFixed(1))}
                    title={["Superior Esq.", "Superior Dir.", "Inferior Dir.", "Inferior Esq."][idx]}
                    onChange={(e) => updateCorner(idx, Number(e.target.value) || 0)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        props.onCornerRadius4(radii4);
                        e.currentTarget.blur();
                      }
                    }}
                  />
                ))
              )}
              {selEntity.corner_radii && (
                <button
                  type="button"
                  className="icon-btn"
                  onClick={props.onConvertToCurves}
                  title="Converter Retângulo em Curvas (Ctrl+Q)"
                >
                  <IconConvertToCurves />
                </button>
              )}
            </div>
          </>
        )}
      </div>
    );
  }

  if (props.activeTool === "polygon" || props.activeTool === "star") {
    const isStarActive = props.activeTool === "star" || props.polyIsStar;
    return (
      <div className="property-bar">
        <span className="prop-label" style={{ color: "var(--gold-hover)", fontWeight: 600 }}>
          {props.activeTool === "star" ? "Estrela:" : "Polígono / Estrela (Y):"}
        </span>
        <button
          type="button"
          className={`icon-btn ${!isStarActive ? "active" : ""}`}
          onClick={() => props.onChangePolyOpts(props.polySides, false, props.polyInnerRatio)}
        >
          Polígono
        </button>
        <button
          type="button"
          className={`icon-btn ${isStarActive ? "active" : ""}`}
          onClick={() => props.onChangePolyOpts(props.polySides, true, props.polyInnerRatio)}
        >
          Estrela
        </button>
        <div className="bar-sep" />
        <span className="prop-label">Pontas/Lados:</span>
        <input
          type="number"
          min="3"
          max="24"
          className="prop-input narrow"
          value={props.polySides}
          onChange={(e) => props.onChangePolyOpts(Math.max(3, Math.min(24, Number(e.target.value) || 5)), isStarActive, props.polyInnerRatio)}
        />
        {isStarActive && (
          <>
            <span className="prop-label">Nitidez:</span>
            <div className="prop-input-wrap">
              <input
                type="number"
                min="15"
                max="90"
                className="prop-input narrow"
                value={Math.round(props.polyInnerRatio * 100)}
                onChange={(e) => props.onChangePolyOpts(props.polySides, true, Math.max(0.15, Math.min(0.9, (Number(e.target.value) || 45) / 100)))}
              />
              <span className="prop-unit">%</span>
            </div>
          </>
        )}
        <span className="prop-label" style={{ color: "var(--ink-muted)" }}>
          Arraste na mesa para criar
        </span>
      </div>
    );
  }

  if (props.activeTool === "spiral") {
    return (
      <div className="property-bar">
        <span className="prop-label" style={{ color: "var(--gold-hover)", fontWeight: 600 }}>
          Espiral (A):
        </span>
        <span className="prop-label">Voltas:</span>
        <input
          type="number"
          min="1"
          max="30"
          className="prop-input narrow"
          value={props.spiralTurns ?? 4}
          onChange={(e) => props.onChangeSpiralOpts?.(Math.max(1, Math.min(30, Number(e.target.value) || 4)), Boolean(props.spiralLog))}
        />
        <button
          type="button"
          className={`icon-btn ${!props.spiralLog ? "active" : ""}`}
          onClick={() => props.onChangeSpiralOpts?.(props.spiralTurns ?? 4, false)}
        >
          Simétrica
        </button>
        <button
          type="button"
          className={`icon-btn ${props.spiralLog ? "active" : ""}`}
          onClick={() => props.onChangeSpiralOpts?.(props.spiralTurns ?? 4, true)}
        >
          Logarítmica
        </button>
        <span className="prop-label" style={{ color: "var(--ink-muted)" }}>
          Arraste na mesa para criar
        </span>
      </div>
    );
  }

  if (props.activeTool === "common_shape") {
    return (
      <div className="property-bar">
        <span className="prop-label" style={{ color: "var(--gold-hover)", fontWeight: 600 }}>
          Formas Comuns:
        </span>
        <select
          className="compact-select"
          value={props.commonShapeKind ?? "arrow"}
          onChange={(e) => {
            props.onChangeCommonShapeKind?.(e.target.value as CommonShapeKind);
            e.currentTarget.blur();
          }}
        >
          <option value="arrow">Seta Direcional</option>
          <option value="heart">Coração</option>
          <option value="badge">Crachá / Escudo</option>
          <option value="cross">Cruz Técnica</option>
          <option value="hex_bolt">Porca Sextavada (com furo)</option>
          <option value="banner">Faixa / Etiqueta</option>
        </select>
        <span className="prop-label" style={{ color: "var(--ink-muted)" }}>
          Arraste na mesa para criar
        </span>
      </div>
    );
  }

  if (props.activeTool === "graph_paper" || props.activeTool === "table") {
    const label = props.activeTool === "table" ? "Tabela:" : "Papel Gráfico (G):";
    return (
      <div className="property-bar">
        <span className="prop-label" style={{ color: "var(--gold-hover)", fontWeight: 600 }}>
          {label}
        </span>
        <span className="prop-label">Colunas:</span>
        <input
          type="number"
          min="1"
          max="40"
          className="prop-input narrow"
          value={props.gridCols ?? 4}
          onChange={(e) => props.onChangeGridOpts?.(Math.max(1, Math.min(40, Number(e.target.value) || 4)), props.gridRows ?? 3)}
        />
        <span className="prop-label">Linhas:</span>
        <input
          type="number"
          min="1"
          max="40"
          className="prop-input narrow"
          value={props.gridRows ?? 3}
          onChange={(e) => props.onChangeGridOpts?.(props.gridCols ?? 4, Math.max(1, Math.min(40, Number(e.target.value) || 3)))}
        />
        <span className="prop-label" style={{ color: "var(--accent-teal)" }}>
          Sem linhas sobrepostas (ideal para laser)
        </span>
      </div>
    );
  }

  if (props.activeTool === "impact") {
    return (
      <div className="property-bar">
        <span className="prop-label" style={{ color: "var(--gold-hover)", fontWeight: 600 }}>
          Ferramenta de Impacto:
        </span>
        <span className="prop-label">Raios:</span>
        <input
          type="number"
          min="4"
          max="120"
          className="prop-input narrow"
          value={props.impactRays ?? 24}
          onChange={(e) => props.onChangeImpactOpts?.(Math.max(4, Math.min(120, Number(e.target.value) || 24)), props.impactInnerPct ?? 30)}
        />
        <span className="prop-label">Miolo:</span>
        <div className="prop-input-wrap">
          <input
            type="number"
            min="10"
            max="80"
            className="prop-input narrow"
            value={props.impactInnerPct ?? 30}
            onChange={(e) => props.onChangeImpactOpts?.(props.impactRays ?? 24, Math.max(10, Math.min(80, Number(e.target.value) || 30)))}
          />
          <span className="prop-unit">%</span>
        </div>
      </div>
    );
  }

  if (props.activeTool === "rect3pt" || props.activeTool === "ellipse3pt") {
    return (
      <div className="property-bar">
        <span className="prop-label" style={{ color: "var(--gold-hover)", fontWeight: 600 }}>
          {props.activeTool === "rect3pt" ? "Retângulo de 3 Pontos:" : "Elipse de 3 Pontos:"}
        </span>
        <span className="prop-label" style={{ color: "var(--accent-sky)" }}>
          1º Clique/Arraste a linha base inclinada · 2º Clique define a altura perpendicular
        </span>
      </div>
    );
  }

  if (props.activeTool === "ellipse") {
    return (
      <div className="property-bar">
        <span className="prop-label" style={{ color: "var(--gold-hover)", fontWeight: 600 }}>
          Elipse / Arco (F7):
        </span>
        {(["Full", "Pie", "Arc"] as EllipseMode[]).map((m) => (
          <button
            key={m}
            type="button"
            className={`icon-btn ${props.ellipseMode === m ? "active" : ""}`}
            onClick={() => props.onChangeEllipseOpts(m, props.ellipseStartDeg, props.ellipseEndDeg)}
          >
            {m === "Full" ? "Elipse" : m === "Pie" ? "Setor" : "Arco"}
          </button>
        ))}
        {props.ellipseMode !== "Full" && (
          <>
            <div className="bar-sep" />
            <span className="prop-label">De:</span>
            <div className="prop-input-wrap">
              <input
                type="number"
                className="prop-input narrow"
                value={props.ellipseStartDeg}
                onChange={(e) => props.onChangeEllipseOpts(props.ellipseMode, Number(e.target.value) || 0, props.ellipseEndDeg)}
              />
              <span className="prop-unit">°</span>
            </div>
            <span className="prop-label">Até:</span>
            <div className="prop-input-wrap">
              <input
                type="number"
                className="prop-input narrow"
                value={props.ellipseEndDeg}
                onChange={(e) => props.onChangeEllipseOpts(props.ellipseMode, props.ellipseStartDeg, Number(e.target.value) || 270)}
              />
              <span className="prop-unit">°</span>
            </div>
          </>
        )}
      </div>
    );
  }

  if (props.activeTool === "text") {
    return (
      <div className="property-bar">
        <span className="prop-label" style={{ color: "var(--gold-hover)", fontWeight: 600 }}>
          Texto Vetorial (F8):
        </span>
        <input
          type="text"
          className="prop-input wide"
          value={props.textDraft}
          onChange={(e) => props.onChangeTextOpts(e.target.value, props.textFont, props.textHeightMm, props.textTrackingPct)}
          placeholder="Texto para corte..."
        />
        <select
          className="compact-select"
          style={{ maxWidth: 210 }}
          value={props.textFont}
          onChange={(e) => {
            props.onChangeTextOpts(props.textDraft, e.target.value, props.textHeightMm, props.textTrackingPct);
            e.currentTarget.blur();
          }}
        >
          {(props.systemFonts && props.systemFonts.length > 0
            ? props.systemFonts
            : [
                "Vetorial (Simplex/Offline)",
                "Arial",
                "Segoe UI",
                "Consolas",
                "Times New Roman",
              ]
          ).map((fam) => (
            <option key={fam} value={fam}>
              {fam}
            </option>
          ))}
        </select>
        <div className="prop-input-wrap">
          <input
            type="number"
            min="2"
            step="1"
            className="prop-input narrow"
            value={props.textHeightMm}
            onChange={(e) => props.onChangeTextOpts(props.textDraft, props.textFont, Math.max(2, Number(e.target.value) || 20), props.textTrackingPct)}
          />
          <span className="prop-unit">mm</span>
        </div>
        <button type="button" className="btn-primary" style={{ height: 26 }} onClick={props.onInsertTextAtCenter}>
          Inserir Texto
        </button>
        <span className="prop-label" style={{ color: "var(--ink-muted)" }}>
          ou clique no canvas
        </span>
      </div>
    );
  }

  if (props.activeTool === "dimension") {
    return (
      <div className="property-bar">
        <span className="prop-badge-hex" style={{ color: "#38BDF8" }}>
          <IconBeeHex size={13} />
          Cota Inteligente (D)
        </span>
        <span className="prop-label" style={{ color: "var(--ink-secondary)" }}>
          1 clique no objeto/borda + clique livre = medida · 2 cliques em objetos + clique livre = distância · Duplo clique edita · Del exclui
        </span>
        {props.onOpenSketchModal && (
          <>
            <div className="bar-sep" />
            <button
              type="button"
              className="btn-secondary"
              style={{ height: 22, padding: "0 8px", fontSize: 11 }}
              onClick={props.onOpenSketchModal}
              title="Abrir Variáveis Globais e Lista de Cotas (fx)"
            >
              Variáveis (fx)
            </button>
          </>
        )}
      </div>
    );
  }

  if (!selBb) {
    return (
      <div className="property-bar">
        <span className="prop-badge-hex">
          <IconBeeHex size={13} />
          Mesa &amp; Precisão
        </span>

        <div className="prop-section">
          <span className="prop-label">Área:</span>
          <div className="prop-input-wrap">
            <input
              type="number"
              className="prop-input"
              value={bedWStr}
              onChange={(e) => setBedWStr(e.target.value)}
              onBlur={() => props.onSetBedSize((Number(bedWStr) || 1300) / factor, props.bedHeightMm)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  props.onSetBedSize((Number(bedWStr) || 1300) / factor, props.bedHeightMm);
                  e.currentTarget.blur();
                }
              }}
            />
            <span className="prop-unit">{unitLabel}</span>
          </div>
          <span className="prop-label">×</span>
          <div className="prop-input-wrap">
            <input
              type="number"
              className="prop-input"
              value={bedHStr}
              onChange={(e) => setBedHStr(e.target.value)}
              onBlur={() => props.onSetBedSize(props.bedWidthMm, (Number(bedHStr) || 900) / factor)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  props.onSetBedSize(props.bedWidthMm, (Number(bedHStr) || 900) / factor);
                  e.currentTarget.blur();
                }
              }}
            />
            <span className="prop-unit">{unitLabel}</span>
          </div>
        </div>

        <div className="prop-section">
          <span className="prop-label">Unidade:</span>
          <select
            className="compact-select"
            value={props.unitMode}
            onChange={(e) => {
              props.onChangeUnitMode(e.target.value as UnitMode);
              e.currentTarget.blur();
            }}
          >
            <option value="mm">mm</option>
            <option value="cm">cm</option>
          </select>
        </div>

        <div className="prop-section" title="Distância movida pelas setas (pressione Enter no canvas para ajuste rápido)">
          <span className="prop-label">Desloc. (Enter):</span>
          <div className="prop-input-wrap">
            <input
              type="number"
              step="0.1"
              min="0.05"
              className="prop-input narrow"
              value={(props.nudgeMm * factor).toFixed(2)}
              onChange={(e) => props.onChangeNudgeMm((Number(e.target.value) || 0.5) / factor)}
              onKeyDown={(e) => {
                if (e.key === "Enter") e.currentTarget.blur();
              }}
            />
            <span className="prop-unit">{unitLabel}</span>
          </div>
        </div>

        <div className="prop-section">
          <span className="prop-label">Duplicar:</span>
          <div className="prop-input-wrap">
            <input
              type="number"
              step="1"
              className="prop-input narrow"
              value={(props.dupDxMm * factor).toFixed(1)}
              onChange={(e) => props.onChangeDupOffset((Number(e.target.value) || 0) / factor, props.dupDyMm)}
              onKeyDown={(e) => {
                if (e.key === "Enter") e.currentTarget.blur();
              }}
            />
            <span className="prop-unit">X</span>
          </div>
          <div className="prop-input-wrap">
            <input
              type="number"
              step="1"
              className="prop-input narrow"
              value={(props.dupDyMm * factor).toFixed(1)}
              onChange={(e) => props.onChangeDupOffset(props.dupDxMm, (Number(e.target.value) || 0) / factor)}
              onKeyDown={(e) => {
                if (e.key === "Enter") e.currentTarget.blur();
              }}
            />
            <span className="prop-unit">Y</span>
          </div>
        </div>

        <div className="prop-section">
          <span className="prop-label">Grade:</span>
          <div className="prop-input-wrap">
            <input
              type="number"
              step="5"
              min="1"
              className="prop-input narrow"
              value={props.gridStepMm}
              onChange={(e) => props.onChangeGridStepMm(Math.max(1, Number(e.target.value) || 50))}
              onKeyDown={(e) => {
                if (e.key === "Enter") e.currentTarget.blur();
              }}
            />
            <span className="prop-unit">mm</span>
          </div>
        </div>

        {props.onOpenSketchModal && (
          <>
            <div className="bar-sep" />
            <div className="prop-group">
              <button
                type="button"
                className="btn-secondary"
                style={{ height: 22, padding: "0 8px", fontSize: 11 }}
                onClick={props.onOpenSketchModal}
                title="Abrir Parâmetros & Variáveis Globais (fx)"
              >
                Variáveis (fx)
              </button>
            </div>
          </>
        )}
      </div>
    );
  }

  return (
    <div ref={barRef} className="property-bar">
      <div className="anchor9-grid" title="Ponto de referência 9-pontos">
        {ANCHOR_ORDER.map((a) => (
          <button
            key={a}
            type="button"
            className={`anchor9-dot ${props.anchor9 === a ? "active" : ""}`}
            onClick={() => props.onChangeAnchor9(a)}
            title={a}
          />
        ))}
      </div>

      <div className="prop-group">
        <span className="prop-label">X</span>
        <div className="prop-input-wrap">
          <input
            type="number"
            step="0.5"
            className="prop-input"
            value={xStr}
            onChange={(e) => setXStr(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                props.onSetBounds(Number(xStr) / factor, undefined, undefined, undefined);
                e.currentTarget.blur();
              }
            }}
            onBlur={() => props.onSetBounds(Number(xStr) / factor, undefined, undefined, undefined)}
          />
          <span className="prop-unit">{unitLabel}</span>
        </div>
        <span className="prop-label">Y</span>
        <div className="prop-input-wrap">
          <input
            type="number"
            step="0.5"
            className="prop-input"
            value={yStr}
            onChange={(e) => setYStr(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                props.onSetBounds(undefined, Number(yStr) / factor, undefined, undefined);
                e.currentTarget.blur();
              }
            }}
            onBlur={() => props.onSetBounds(undefined, Number(yStr) / factor, undefined, undefined)}
          />
          <span className="prop-unit">{unitLabel}</span>
        </div>
      </div>

      <div className="bar-sep" />

      <div className="prop-group">
        <span className="prop-label">L</span>
        <div className="prop-input-wrap">
          <input
            type="number"
            step="0.5"
            min="0.2"
            className="prop-input"
            value={wStr}
            onChange={(e) => setWStr(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                props.onSetBounds(undefined, undefined, Number(wStr) / factor, undefined);
                e.currentTarget.blur();
              }
            }}
            onBlur={() => props.onSetBounds(undefined, undefined, Number(wStr) / factor, undefined)}
          />
          <span className="prop-unit">{unitLabel}</span>
        </div>
        <span className="prop-label">A</span>
        <div className="prop-input-wrap">
          <input
            type="number"
            step="0.5"
            min="0.2"
            className="prop-input"
            value={hStr}
            onChange={(e) => setHStr(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                props.onSetBounds(undefined, undefined, undefined, Number(hStr) / factor);
                e.currentTarget.blur();
              }
            }}
            onBlur={() => props.onSetBounds(undefined, undefined, undefined, Number(hStr) / factor)}
          />
          <span className="prop-unit">{unitLabel}</span>
        </div>
        <button
          type="button"
          className={`icon-btn ${props.keepAspect ? "active" : ""}`}
          onClick={props.onToggleKeepAspect}
          title="Travar Proporção L×A"
        >
          <svg width="14" height="14" viewBox="0 0 20 20" fill="none">
            <rect x="4.5" y="9" width="11" height="8" rx="1.5" stroke="currentColor" strokeWidth="1.5" />
            <path d="M7 9V6.5C7 4.8 8.3 3.5 10 3.5C11.7 3.5 13 4.8 13 6.5V9" stroke="currentColor" strokeWidth="1.5" />
          </svg>
        </button>
      </div>

      <div className="bar-sep" />

      <div className="prop-group">
        <span className="prop-label">Âng</span>
        <div className="prop-input-wrap">
          <input
            type="number"
            step="15"
            className="prop-input narrow"
            value={rotStr}
            onChange={(e) => setRotStr(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                const deg = Number(rotStr) || 0;
                if (Math.abs(deg) > 1e-4) {
                  props.onRotateDeg(deg);
                  setRotStr("0.0");
                }
                e.currentTarget.blur();
              }
            }}
            title="Girar seleção (Enter)"
          />
          <span className="prop-unit">°</span>
        </div>
        <button type="button" className="icon-btn" onClick={() => props.onMirror(true)} title="Espelhar Horizontal">
          <IconMirrorH />
        </button>
        <button type="button" className="icon-btn" onClick={() => props.onMirror(false)} title="Espelhar Vertical">
          <IconMirrorV />
        </button>
      </div>

      <div className="bar-sep" />

      <div className="prop-group" title="Arredondamento de cantos (Enter para aplicar)">
        <span className="prop-label">Cantos</span>
        {selEntity?.corner_radii && (
          <button
            type="button"
            className={`icon-btn ${lockCorners ? "active" : ""}`}
            onClick={() => setLockCorners((v) => !v)}
            title={lockCorners ? "Cantos sincronizados" : "4 cantos independentes"}
          >
            {lockCorners ? "≡" : "4"}
          </button>
        )}
        {lockCorners || !selEntity?.corner_radii ? (
          <div className="prop-input-wrap">
            <input
              type="number"
              step="1"
              min="0"
              className="prop-input narrow"
              value={Number(radii4[0].toFixed(1))}
              onChange={(e) => updateCorner(0, Number(e.target.value) || 0)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  if (selEntity?.corner_radii) props.onCornerRadius4(radii4);
                  else props.onFilletCorners?.(radii4[0]);
                  e.currentTarget.blur();
                }
              }}
              onBlur={() => {
                if (radii4[0] > 0) {
                  if (selEntity?.corner_radii) props.onCornerRadius4(radii4);
                  else props.onFilletCorners?.(radii4[0]);
                }
              }}
            />
            <span className="prop-unit">mm</span>
          </div>
        ) : (
          radii4.map((rv, idx) => (
            <input
              key={idx}
              type="number"
              step="1"
              min="0"
              className="prop-input narrow"
              style={{ width: 42, padding: "0 4px" }}
              value={Number(rv.toFixed(1))}
              title={["Superior Esq.", "Superior Dir.", "Inferior Dir.", "Inferior Esq."][idx]}
              onChange={(e) => updateCorner(idx, Number(e.target.value) || 0)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  props.onCornerRadius4(radii4);
                  e.currentTarget.blur();
                }
              }}
            />
          ))
        )}
      </div>

      <div className="bar-sep" />

      <div className="prop-group">
        <button type="button" className="icon-btn" disabled={props.selectedIds.length < 2} onClick={props.onGroup} title="Agrupar (Ctrl+G)">
          <IconGroup />
        </button>
        <button type="button" className="icon-btn" onClick={props.onUngroup} title="Desagrupar (Ctrl+U)">
          <IconUngroup />
        </button>
        <button type="button" className="icon-btn" disabled={props.selectedIds.length < 2} onClick={props.onCombine} title="Combinar Curvas (Ctrl+L)">
          <IconCombine />
        </button>
        <button type="button" className="icon-btn" disabled={props.selectedIds.length !== 1} onClick={props.onBreakApart} title="Separar Curva (Ctrl+K)">
          <IconBreakApart />
        </button>
        <button type="button" className="icon-btn" onClick={props.onConvertToCurves} title="Converter em Curvas (Ctrl+Q)">
          <IconConvertToCurves />
        </button>
      </div>

      <div className="bar-sep" />

      <div className="prop-group">
        <button type="button" className="icon-btn" onClick={() => props.onAlign("center_on_bed")} title="Centralizar Mesa (P)">
          <IconAlign dir="p" />
        </button>
        {props.selectedIds.length >= 2 && (
          <>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("left")} title="Esquerda (L)"><IconAlign dir="l" /></button>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("center_horizontal")} title="Centro H (C)"><IconAlign dir="c" /></button>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("right")} title="Direita (R)"><IconAlign dir="r" /></button>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("top")} title="Topo (T)"><IconAlign dir="t" /></button>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("center_vertical")} title="Centro V (E)"><IconAlign dir="e" /></button>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("bottom")} title="Base (B)"><IconAlign dir="b" /></button>
          </>
        )}
      </div>

      {props.selectedIds.length >= 2 && props.onApplyQuickConstraint && (
        <>
          <div className="bar-sep" />
          <div className="prop-group" style={{ position: "relative" }}>
            <button
              type="button"
              className={`btn-secondary ${constraintsOpen ? "active" : ""}`}
              style={{ height: 22, padding: "0 7px", fontSize: 10 }}
              onClick={() => setConstraintsOpen((v) => !v)}
              title="Restrições Rápidas Estilo Fusion 360"
            >
              ◎ Restrições ▾
            </button>
            {constraintsOpen && (
              <div className="prop-popover" style={{ top: 96, left: "58%" }}>
                <button
                  type="button"
                  className="btn-secondary"
                  style={{ height: 24, padding: "0 8px", fontSize: 11 }}
                  onClick={() => {
                    props.onApplyQuickConstraint!("concentric");
                    setConstraintsOpen(false);
                  }}
                >
                  ◎ Concêntrico
                </button>
                <button
                  type="button"
                  className="btn-secondary"
                  style={{ height: 24, padding: "0 8px", fontSize: 11 }}
                  onClick={() => {
                    props.onApplyQuickConstraint!("equal_size");
                    setConstraintsOpen(false);
                  }}
                >
                  = Igualar
                </button>
                <button
                  type="button"
                  className="btn-secondary"
                  style={{ height: 24, padding: "0 8px", fontSize: 11 }}
                  onClick={() => {
                    props.onApplyQuickConstraint!("horizontal");
                    setConstraintsOpen(false);
                  }}
                >
                  H · Alinhar H
                </button>
                <button
                  type="button"
                  className="btn-secondary"
                  style={{ height: 24, padding: "0 8px", fontSize: 11 }}
                  onClick={() => {
                    props.onApplyQuickConstraint!("vertical");
                    setConstraintsOpen(false);
                  }}
                >
                  V · Alinhar V
                </button>
              </div>
            )}
          </div>
        </>
      )}

      {props.selectedIds.length === 2 && !barCompact && (
        <>
          <div className="bar-sep" />
          <div className="prop-group">
            <button type="button" className="icon-btn" onClick={() => props.onBoolean("weld")} title="Soldar (Weld)">
              <IconWeld />
            </button>
            <button type="button" className="icon-btn" onClick={() => props.onBoolean("trim")} title="Aparar (Trim)">
              <IconTrim />
            </button>
            <button type="button" className="icon-btn" onClick={() => props.onBoolean("intersect")} title="Interseção">
              <IconIntersect />
            </button>
          </div>
        </>
      )}

      {!barCompact && (
        <>
          <div className="bar-sep" />
          <div className="prop-group">
            <button type="button" className="icon-btn" onClick={() => props.onOffset(0.15)} title="Expandir Kerf +0.15mm">
              <IconKerf sign="+" />
            </button>
            <button type="button" className="icon-btn" onClick={() => props.onOffset(-0.15)} title="Contrair Kerf -0.15mm">
              <IconKerf sign="-" />
            </button>
            {props.onToggleConstruction && (
              <button
                type="button"
                className={`btn-secondary ${selEntity?.is_construction ? "active" : ""}`}
                style={{ height: 22, padding: "0 7px", fontSize: 10 }}
                onClick={props.onToggleConstruction}
                title="Alternar Geometria de Construção (Tecla X — não vai para o corte laser)"
              >
                Constr (X)
              </button>
            )}
            {props.onOpenSketchModal && (
              <button
                type="button"
                className="btn-secondary"
                style={{ height: 22, padding: "0 7px", fontSize: 10 }}
                onClick={props.onOpenSketchModal}
                title="Esboço Paramétrico & Variáveis Globais"
              >
                fx
              </button>
            )}
          </div>
        </>
      )}

      {barCompact && (
        <>
          <button
            type="button"
            className="prop-overflow-btn"
            onClick={() => setMoreOpen((v) => !v)}
            title="Mais propriedades e ferramentas de objeto"
          >
            »
          </button>
          {moreOpen && (
            <div className="prop-popover" style={{ top: 96, right: 12 }}>
              {props.selectedIds.length === 2 && (
                <>
                  <button type="button" className="icon-btn" onClick={() => { props.onBoolean("weld"); setMoreOpen(false); }} title="Soldar (Weld)"><IconWeld /></button>
                  <button type="button" className="icon-btn" onClick={() => { props.onBoolean("trim"); setMoreOpen(false); }} title="Aparar (Trim)"><IconTrim /></button>
                  <button type="button" className="icon-btn" onClick={() => { props.onBoolean("intersect"); setMoreOpen(false); }} title="Interseção"><IconIntersect /></button>
                </>
              )}
              <button type="button" className="icon-btn" onClick={() => { props.onOffset(0.15); setMoreOpen(false); }} title="Expandir Kerf +0.15mm"><IconKerf sign="+" /></button>
              <button type="button" className="icon-btn" onClick={() => { props.onOffset(-0.15); setMoreOpen(false); }} title="Contrair Kerf -0.15mm"><IconKerf sign="-" /></button>
              {props.onToggleConstruction && (
                <button
                  type="button"
                  className={`btn-secondary ${selEntity?.is_construction ? "active" : ""}`}
                  style={{ height: 22, padding: "0 7px", fontSize: 10 }}
                  onClick={() => { props.onToggleConstruction!(); setMoreOpen(false); }}
                >
                  Constr (X)
                </button>
              )}
              {props.onOpenSketchModal && (
                <button
                  type="button"
                  className="btn-secondary"
                  style={{ height: 22, padding: "0 7px", fontSize: 10 }}
                  onClick={() => { props.onOpenSketchModal!(); setMoreOpen(false); }}
                >
                  fx Variáveis
                </button>
              )}
            </div>
          )}
        </>
      )}
    </div>
  );
}

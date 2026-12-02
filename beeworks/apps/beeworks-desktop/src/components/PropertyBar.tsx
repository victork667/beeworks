import { useEffect, useState } from "react";
import type {
  AlignOp,
  Anchor9,
  BBox2,
  BooleanOp,
  RenderEntityDto,
  UnitMode,
} from "../types/beeworks";

interface Props {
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
  onCornerRadius: (rMm: number) => void;
  onGroup: () => void;
  onUngroup: () => void;
  onCombine: () => void;
  onBreakApart: () => void;
  onAlign: (op: AlignOp) => void;
  onBoolean: (op: BooleanOp) => void;
  onOffset: (deltaMm: number) => void;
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
  const anchorPt = selBb ? getAnchorCoord(selBb, props.anchor9) : null;

  const [bedWStr, setBedWStr] = useState((props.bedWidthMm * factor).toFixed(1));
  const [bedHStr, setBedHStr] = useState((props.bedHeightMm * factor).toFixed(1));

  const [xStr, setXStr] = useState("");
  const [yStr, setYStr] = useState("");
  const [wStr, setWStr] = useState("");
  const [hStr, setHStr] = useState("");
  const [rotStr, setRotStr] = useState("0.0");
  const [cornerStr, setCornerStr] = useState("0.0");

  useEffect(() => {
    setBedWStr((props.bedWidthMm * factor).toFixed(1));
    setBedHStr((props.bedHeightMm * factor).toFixed(1));
  }, [props.bedWidthMm, props.bedHeightMm, factor]);

  useEffect(() => {
    if (selBb && anchorPt) {
      setXStr((anchorPt.x * factor).toFixed(2));
      setYStr((anchorPt.y * factor).toFixed(2));
      setWStr(((selBb.max_x - selBb.min_x) * factor).toFixed(2));
      setHStr(((selBb.max_y - selBb.min_y) * factor).toFixed(2));
    }
  }, [selBb?.min_x, selBb?.min_y, selBb?.max_x, selBb?.max_y, props.anchor9, factor]);

  if (!selBb) {
    return (
      <div className="property-bar">
        <div className="prop-group">
          <span className="prop-label">Mesa:</span>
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
                }
              }}
            />
            <span className="prop-unit">{unitLabel}</span>
          </div>
        </div>

        <div className="bar-sep" />

        <div className="prop-group">
          <span className="prop-label">Unidades:</span>
          <select
            className="compact-select"
            value={props.unitMode}
            onChange={(e) => props.onChangeUnitMode(e.target.value as UnitMode)}
          >
            <option value="mm">milímetros (mm)</option>
            <option value="cm">centímetros (cm)</option>
          </select>
        </div>

        <div className="bar-sep" />

        <div className="prop-group">
          <span className="prop-label">Nudge (Setas):</span>
          <div className="prop-input-wrap">
            <input
              type="number"
              step="0.1"
              min="0.05"
              className="prop-input narrow"
              value={(props.nudgeMm * factor).toFixed(2)}
              onChange={(e) => props.onChangeNudgeMm((Number(e.target.value) || 0.5) / factor)}
            />
            <span className="prop-unit">{unitLabel}</span>
          </div>
        </div>

        <div className="bar-sep" />

        <div className="prop-group">
          <span className="prop-label">Duplicar (Ctrl+D):</span>
          <div className="prop-input-wrap">
            <input
              type="number"
              step="1"
              className="prop-input narrow"
              value={(props.dupDxMm * factor).toFixed(1)}
              onChange={(e) => props.onChangeDupOffset((Number(e.target.value) || 0) / factor, props.dupDyMm)}
              title="Deslocamento X ao duplicar"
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
              title="Deslocamento Y ao duplicar"
            />
            <span className="prop-unit">Y</span>
          </div>
        </div>

        <div className="bar-sep" />

        <div className="prop-group">
          <span className="prop-label">Grade:</span>
          <div className="prop-input-wrap">
            <input
              type="number"
              step="5"
              min="1"
              className="prop-input narrow"
              value={props.gridStepMm}
              onChange={(e) => props.onChangeGridStepMm(Math.max(1, Number(e.target.value) || 50))}
            />
            <span className="prop-unit">mm</span>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="property-bar">
      <div className="anchor9-grid" title="Ponto de referência (9-pontos Corel)">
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
        <span className="prop-label">X:</span>
        <div className="prop-input-wrap">
          <input
            type="number"
            step="0.5"
            className="prop-input"
            value={xStr}
            onChange={(e) => setXStr(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") props.onSetBounds(Number(xStr) / factor, undefined, undefined, undefined);
            }}
            onBlur={() => props.onSetBounds(Number(xStr) / factor, undefined, undefined, undefined)}
          />
          <span className="prop-unit">{unitLabel}</span>
        </div>
        <span className="prop-label">Y:</span>
        <div className="prop-input-wrap">
          <input
            type="number"
            step="0.5"
            className="prop-input"
            value={yStr}
            onChange={(e) => setYStr(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") props.onSetBounds(undefined, Number(yStr) / factor, undefined, undefined);
            }}
            onBlur={() => props.onSetBounds(undefined, Number(yStr) / factor, undefined, undefined)}
          />
          <span className="prop-unit">{unitLabel}</span>
        </div>
      </div>

      <div className="bar-sep" />

      <div className="prop-group">
        <span className="prop-label">L:</span>
        <div className="prop-input-wrap">
          <input
            type="number"
            step="0.5"
            min="0.2"
            className="prop-input"
            value={wStr}
            onChange={(e) => setWStr(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") props.onSetBounds(undefined, undefined, Number(wStr) / factor, undefined);
            }}
            onBlur={() => props.onSetBounds(undefined, undefined, Number(wStr) / factor, undefined)}
          />
          <span className="prop-unit">{unitLabel}</span>
        </div>
        <span className="prop-label">A:</span>
        <div className="prop-input-wrap">
          <input
            type="number"
            step="0.5"
            min="0.2"
            className="prop-input"
            value={hStr}
            onChange={(e) => setHStr(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") props.onSetBounds(undefined, undefined, undefined, Number(hStr) / factor);
            }}
            onBlur={() => props.onSetBounds(undefined, undefined, undefined, Number(hStr) / factor)}
          />
          <span className="prop-unit">{unitLabel}</span>
        </div>
        <button
          type="button"
          className={`icon-btn ${props.keepAspect ? "active" : ""}`}
          onClick={props.onToggleKeepAspect}
          title="Travar Proporção"
        >
          <svg width="14" height="14" viewBox="0 0 20 20" fill="none">
            <rect x="4.5" y="9" width="11" height="8" rx="1.5" stroke="currentColor" strokeWidth="1.5" />
            <path d="M7 9V6.5C7 4.8 8.3 3.5 10 3.5C11.7 3.5 13 4.8 13 6.5V9" stroke="currentColor" strokeWidth="1.5" />
          </svg>
        </button>
      </div>

      <div className="bar-sep" />

      <div className="prop-group">
        <span className="prop-label">Âng:</span>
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
              }
            }}
            title="Aplicar rotação em graus (Enter)"
          />
          <span className="prop-unit">°</span>
        </div>
        <button type="button" className="icon-btn" onClick={() => props.onMirror(true)} title="Espelhar Horizontal">
          ⇄
        </button>
        <button type="button" className="icon-btn" onClick={() => props.onMirror(false)} title="Espelhar Vertical">
          ⇅
        </button>
      </div>

      <div className="bar-sep" />

      <div className="prop-group">
        <span className="prop-label">Cantos:</span>
        <div className="prop-input-wrap">
          <input
            type="number"
            step="1"
            min="0"
            className="prop-input narrow"
            value={cornerStr}
            onChange={(e) => setCornerStr(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") props.onCornerRadius(Math.max(0, Number(cornerStr) || 0));
            }}
            onBlur={() => {
              const r = Number(cornerStr) || 0;
              if (r > 0) props.onCornerRadius(r);
            }}
            title="Arredondamento dos 4 cantos (Enter)"
          />
          <span className="prop-unit">mm</span>
        </div>
      </div>

      <div className="bar-sep" />

      <div className="prop-group">
        <button type="button" className="icon-btn" disabled={props.selectedIds.length < 2} onClick={props.onGroup} title="Agrupar (Ctrl+G)">
          Grp
        </button>
        <button type="button" className="icon-btn" onClick={props.onUngroup} title="Desagrupar (Ctrl+U)">
          Ung
        </button>
        <button type="button" className="icon-btn" disabled={props.selectedIds.length < 2} onClick={props.onCombine} title="Combinar (Ctrl+L)">
          Comb
        </button>
        <button type="button" className="icon-btn" disabled={props.selectedIds.length !== 1} onClick={props.onBreakApart} title="Separar Curva (Ctrl+K)">
          Sep
        </button>
      </div>

      <div className="bar-sep" />

      <div className="prop-group">
        <button type="button" className="icon-btn" onClick={() => props.onAlign("center_on_bed")} title="Centralizar Mesa (P)">
          P
        </button>
        {props.selectedIds.length >= 2 && (
          <>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("left")} title="Alinhar Esquerda (L)">L</button>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("center_horizontal")} title="Centro H (C)">C</button>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("right")} title="Alinhar Direita (R)">R</button>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("top")} title="Alinhar Topo (T)">T</button>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("center_vertical")} title="Centro V (E)">E</button>
            <button type="button" className="icon-btn" onClick={() => props.onAlign("bottom")} title="Alinhar Base (B)">B</button>
          </>
        )}
      </div>

      {props.selectedIds.length === 2 && (
        <>
          <div className="bar-sep" />
          <div className="prop-group">
            <button type="button" className="icon-btn" onClick={() => props.onBoolean("weld")} title="Soldar (Weld)">
              Soldar
            </button>
            <button type="button" className="icon-btn" onClick={() => props.onBoolean("trim")} title="Aparar (Trim)">
              Aparar
            </button>
            <button type="button" className="icon-btn" onClick={() => props.onBoolean("intersect")} title="Interseção">
              Inters.
            </button>
          </div>
        </>
      )}

      <div className="bar-sep" />
      <div className="prop-group">
        <button type="button" className="icon-btn" onClick={() => props.onOffset(0.15)} title="Expandir +0.15mm">
          +0.15
        </button>
        <button type="button" className="icon-btn" onClick={() => props.onOffset(-0.15)} title="Contrair -0.15mm">
          -0.15
        </button>
      </div>
    </div>
  );
}

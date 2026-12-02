import { useRef } from "react";
import logoUrl from "../assets/logo.jpg";
import type { AlignOp, BooleanOp } from "../types/beeworks";

interface Props {
  docName: string;
  bedW: number;
  bedH: number;
  selectedCount: number;
  canUndo: boolean;
  canRedo: boolean;
  hardwareStatus: string;
  hardwareConnected: boolean;
  onNewDoc: () => void;
  onImportFile: (file: File) => void;
  onUndo: () => void;
  onRedo: () => void;
  onAlign: (op: AlignOp) => void;
  onBoolean: (op: BooleanOp) => void;
  onOffset: (deltaMm: number) => void;
  onDelete: () => void;
  onFitBed: () => void;
}

export function TopBar({
  docName,
  bedW,
  bedH,
  selectedCount,
  canUndo,
  canRedo,
  hardwareStatus,
  hardwareConnected,
  onNewDoc,
  onImportFile,
  onUndo,
  onRedo,
  onAlign,
  onBoolean,
  onOffset,
  onDelete,
  onFitBed,
}: Props) {
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  return (
    <header className="topbar">
      <div className="topbar-brand">
        <img className="brand-logo" src={logoUrl} alt="BeeWorks" />
        <div className="brand-title">
          Bee<span>Works</span>
        </div>
        <div className="doc-pill mono">
          {docName} · {bedW.toFixed(0)}×{bedH.toFixed(0)} mm
        </div>
      </div>

      <div className="topbar-actions">
        <button type="button" className="btn-secondary btn-compact" onClick={onNewDoc} title="Novo documento limpo">
          Novo
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          onClick={() => fileInputRef.current?.click()}
          title="Importar SVG, DXF, PLT, PDF, AI ou imagem raster"
        >
          Importar
        </button>
        <input
          ref={fileInputRef}
          type="file"
          accept=".svg,.dxf,.plt,.hpgl,.pdf,.ai,.png,.jpg,.jpeg,.bmp,.tif,.tiff,.webp"
          style={{ display: "none" }}
          onChange={(e) => {
            const file = e.target.files?.[0];
            if (file) onImportFile(file);
            e.target.value = "";
          }}
        />

        <div className="topbar-sep" />

        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={!canUndo}
          onClick={onUndo}
          title="Desfazer (Ctrl+Z)"
        >
          Undo
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={!canRedo}
          onClick={onRedo}
          title="Refazer (Ctrl+Y)"
        >
          Redo
        </button>

        <div className="topbar-sep" />

        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount < 1}
          onClick={() => onAlign("center_on_bed")}
          title="Centralizar na mesa (P)"
        >
          P
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount < 2}
          onClick={() => onAlign("left")}
          title="Alinhar à Esquerda (L)"
        >
          L
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount < 2}
          onClick={() => onAlign("center_horizontal")}
          title="Centralizar Horizontalmente (C)"
        >
          C
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount < 2}
          onClick={() => onAlign("right")}
          title="Alinhar à Direita (R)"
        >
          R
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount < 2}
          onClick={() => onAlign("top")}
          title="Alinhar ao Topo (T)"
        >
          T
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount < 2}
          onClick={() => onAlign("center_vertical")}
          title="Centralizar Verticalmente (E)"
        >
          E
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount < 2}
          onClick={() => onAlign("bottom")}
          title="Alinhar à Base (B)"
        >
          B
        </button>

        <div className="topbar-sep" />

        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount !== 2}
          onClick={() => onBoolean("weld")}
          title="Soldar 2 formas fechadas"
        >
          Weld
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount !== 2}
          onClick={() => onBoolean("trim")}
          title="Aparar forma 1 com forma 2"
        >
          Trim
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount !== 2}
          onClick={() => onBoolean("intersect")}
          title="Interseção de 2 formas"
        >
          Intersect
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount < 1}
          onClick={() => onOffset(0.15)}
          title="Expandir contorno (+0.15 mm)"
        >
          +Kerf
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount < 1}
          onClick={() => onOffset(-0.15)}
          title="Contrair contorno (-0.15 mm)"
        >
          -Kerf
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          disabled={selectedCount < 1}
          onClick={onDelete}
          title="Excluir selecionados (Del)"
        >
          Del
        </button>
        <button
          type="button"
          className="btn-secondary btn-compact"
          onClick={onFitBed}
          title="Enquadrar mesa (F4)"
        >
          F4
        </button>
      </div>

      <div className="status-chip">
        <span className={`status-dot ${hardwareConnected ? "" : "preview"}`} />
        <span>{hardwareStatus}</span>
      </div>
    </header>
  );
}

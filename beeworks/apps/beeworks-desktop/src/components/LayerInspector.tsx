import { useEffect, useState } from "react";
import type { EngraveDirection, Layer, LayerParams, WorkMode } from "../types/beeworks";

interface Props {
  layers: Layer[];
  selectedLayerId: number;
  layerErrors: string[];
  onSelectLayer: (id: number) => void;
  onSaveLayerParams: (layerId: number, params: LayerParams) => void;
}

export function LayerInspector({
  layers,
  selectedLayerId,
  layerErrors,
  onSelectLayer,
  onSaveLayerParams,
}: Props) {
  const activeLayer = layers.find((l) => l.id === selectedLayerId) ?? layers[0];
  const [draft, setDraft] = useState<LayerParams | null>(activeLayer?.params ?? null);

  useEffect(() => {
    setDraft(activeLayer?.params ? { ...activeLayer.params } : null);
  }, [activeLayer]);

  if (!activeLayer || !draft) {
    return (
      <div className="panel-card">
        <div className="panel-title">Sem camadas ativas</div>
      </div>
    );
  }

  const updateField = <K extends keyof LayerParams>(key: K, val: LayerParams[K]) => {
    setDraft((prev) => (prev ? { ...prev, [key]: val } : prev));
  };

  return (
    <>
      <div className="panel-card">
        <div className="panel-title">
          <span>Camadas do Projeto</span>
          <span className="mono" style={{ color: "var(--ink-muted)", fontSize: 11 }}>
            {layers.length} ativa(s)
          </span>
        </div>
        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          {layers.map((layer) => (
            <div
              key={layer.id}
              className={`layer-row ${layer.id === activeLayer.id ? "selected" : ""}`}
              onClick={() => onSelectLayer(layer.id)}
            >
              <span className="layer-swatch" style={{ backgroundColor: layer.color_hex }} />
              <span style={{ fontWeight: 500 }}>{layer.name}</span>
              <span className="mono" style={{ fontSize: 11, color: "var(--ink-secondary)" }}>
                {layer.params.work_mode}
              </span>
              <span className="mono" style={{ fontSize: 11, color: "var(--gold-hover)" }}>
                {layer.params.speed_mms.toFixed(0)}/{layer.params.laser1_work_power_pct.toFixed(0)}%
              </span>
            </div>
          ))}
        </div>
      </div>

      {layerErrors.length > 0 && (
        <div className="panel-card">
          <div className="panel-title" style={{ color: "var(--gold-hover)" }}>
            Alertas de Camada
          </div>
          {layerErrors.map((err, i) => (
            <div key={i} className="issue-item">
              {err}
            </div>
          ))}
        </div>
      )}

      <div className="panel-card">
        <div className="panel-title">
          <span>{activeLayer.name}</span>
          <span className="layer-swatch" style={{ backgroundColor: activeLayer.color_hex }} />
        </div>

        <label className="toggle-row">
          <span>Habilitar saída (Output)</span>
          <input
            type="checkbox"
            checked={draft.is_output}
            onChange={(e) => updateField("is_output", e.target.checked)}
          />
        </label>

        <label className="toggle-row">
          <span>Sopro de ar (Air Blow)</span>
          <input
            type="checkbox"
            checked={draft.air_blow}
            onChange={(e) => updateField("air_blow", e.target.checked)}
          />
        </label>

        <div className="field">
          <label>Modo de Operação</label>
          <select
            className="select-box"
            value={draft.work_mode}
            onChange={(e) => updateField("work_mode", e.target.value as WorkMode)}
          >
            <option value="Cut">Cut (Corte)</option>
            <option value="Engrave">Engrave (Gravação)</option>
            <option value="Hole">Hole (Furação)</option>
            <option value="CenterHole">CenterHole (Ponto Central)</option>
            <option value="EngraveThenCut">EngraveThenCut</option>
          </select>
        </div>

        <div className="field-grid">
          <div className="field">
            <label>Velocidade</label>
            <div className="input-wrap">
              <input
                type="number"
                step="0.5"
                min="0.5"
                className="input-box has-unit mono"
                value={draft.speed_mms}
                onChange={(e) => updateField("speed_mms", Number(e.target.value) || 0)}
              />
              <span className="input-unit">mm/s</span>
            </div>
          </div>

          <div className="field">
            <label>Sobreposição</label>
            <div className="input-wrap">
              <input
                type="number"
                step="0.05"
                min="0"
                className="input-box has-unit mono"
                value={draft.overlap_mm}
                onChange={(e) => updateField("overlap_mm", Number(e.target.value) || 0)}
              />
              <span className="input-unit">mm</span>
            </div>
          </div>

          <div className="field">
            <label>Potência Trab.</label>
            <div className="input-wrap">
              <input
                type="number"
                step="1"
                min="0"
                max="100"
                className="input-box has-unit mono"
                value={draft.laser1_work_power_pct}
                onChange={(e) => updateField("laser1_work_power_pct", Number(e.target.value) || 0)}
              />
              <span className="input-unit">%</span>
            </div>
          </div>

          <div className="field">
            <label>Potência Canto</label>
            <div className="input-wrap">
              <input
                type="number"
                step="1"
                min="0"
                max="100"
                className="input-box has-unit mono"
                value={draft.laser1_corner_power_pct}
                onChange={(e) => updateField("laser1_corner_power_pct", Number(e.target.value) || 0)}
              />
              <span className="input-unit">%</span>
            </div>
          </div>
        </div>

        {(draft.work_mode === "Engrave" || draft.work_mode === "EngraveThenCut") && (
          <div className="field-grid">
            <div className="field">
              <label>Passo Scan</label>
              <div className="input-wrap">
                <input
                  type="number"
                  step="0.01"
                  min="0.02"
                  className="input-box has-unit mono"
                  value={draft.scan_gap_mm}
                  onChange={(e) => updateField("scan_gap_mm", Number(e.target.value) || 0.08)}
                />
                <span className="input-unit">mm</span>
              </div>
            </div>
            <div className="field">
              <label>Direção Scan</label>
              <select
                className="select-box"
                value={draft.engrave_direction}
                onChange={(e) =>
                  updateField("engrave_direction", e.target.value as EngraveDirection)
                }
              >
                <option value="XSwing">X Swing</option>
                <option value="XUnilateralism">X Unilateral</option>
                <option value="YSwing">Y Swing</option>
                <option value="YUnilateralism">Y Unilateral</option>
              </select>
            </div>
          </div>
        )}

        <button
          type="button"
          className="btn-primary"
          onClick={() => onSaveLayerParams(activeLayer.id, draft)}
        >
          Aplicar Parâmetros da Camada
        </button>
      </div>
    </>
  );
}

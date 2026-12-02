import { useState } from "react";
import type { EngraveDirection, Layer, LayerParams, WorkMode } from "../types/beeworks";

interface Props {
  layer: Layer;
  onClose: () => void;
  onSave: (layerId: number, params: LayerParams) => void;
}

export function LayerEditModal({ layer, onClose, onSave }: Props) {
  const [draft, setDraft] = useState<LayerParams>({ ...layer.params });
  const [lockCornerPower, setLockCornerPower] = useState<boolean>(
    Math.abs(layer.params.laser1_corner_power_pct - layer.params.laser1_work_power_pct) < 0.01,
  );

  const patch = <K extends keyof LayerParams>(k: K, v: LayerParams[K]) => {
    setDraft((p) => ({ ...p, [k]: v }));
  };

  const applyPreset = (preset: "mdf3" | "acrylic5" | "engrave_fast") => {
    if (preset === "mdf3") {
      setDraft((p) => ({
        ...p,
        work_mode: "Cut",
        speed_mms: 18,
        laser1_work_power_pct: 75,
        laser1_corner_power_pct: 48,
        air_blow: true,
      }));
    } else if (preset === "acrylic5") {
      setDraft((p) => ({
        ...p,
        work_mode: "Cut",
        speed_mms: 10,
        laser1_work_power_pct: 85,
        laser1_corner_power_pct: 55,
        air_blow: true,
      }));
    } else {
      setDraft((p) => ({
        ...p,
        work_mode: "Engrave",
        speed_mms: 320,
        laser1_work_power_pct: 24,
        laser1_corner_power_pct: 14,
        scan_gap_mm: 0.08,
      }));
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-dialog" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <span className="layer-color-cell" style={{ backgroundColor: layer.color_hex }} />
            <span>{layer.name}</span>
          </div>
          <button type="button" className="btn-secondary" onClick={onClose}>
            Fechar
          </button>
        </div>

        <div style={{ display: "flex", gap: 6 }}>
          <button type="button" className="btn-secondary" onClick={() => applyPreset("mdf3")}>
            Preset MDF 3mm
          </button>
          <button type="button" className="btn-secondary" onClick={() => applyPreset("acrylic5")}>
            Preset Acrílico 5mm
          </button>
          <button type="button" className="btn-secondary" onClick={() => applyPreset("engrave_fast")}>
            Gravação Rápida
          </button>
        </div>

        <div className="field-grid">
          <div className="field">
            <label>Modo de Operação</label>
            <select
              className="select-box"
              value={draft.work_mode}
              onChange={(e) => patch("work_mode", e.target.value as WorkMode)}
            >
              <option value="Cut">Cut (Corte)</option>
              <option value="Engrave">Engrave (Gravação)</option>
              <option value="Hole">Hole (Furação)</option>
              <option value="CenterHole">CenterHole</option>
              <option value="EngraveThenCut">EngraveThenCut</option>
            </select>
          </div>
          <div className="field">
            <label>Velocidade</label>
            <div className="input-wrap">
              <input
                type="number"
                step="0.5"
                min="0.5"
                className="input-box has-unit mono"
                value={draft.speed_mms}
                onChange={(e) => patch("speed_mms", Number(e.target.value) || 1)}
              />
              <span className="input-unit">mm/s</span>
            </div>
          </div>

          <div className="field">
            <label>Potência Trabalho</label>
            <div className="input-wrap">
              <input
                type="number"
                step="1"
                min="0"
                max="100"
                className="input-box has-unit mono"
                value={draft.laser1_work_power_pct}
                onChange={(e) => {
                  const val = Number(e.target.value) || 0;
                  setDraft((p) => ({
                    ...p,
                    laser1_work_power_pct: val,
                    laser1_corner_power_pct: lockCornerPower
                      ? val
                      : Math.min(p.laser1_corner_power_pct, val),
                  }));
                }}
              />
              <span className="input-unit">%</span>
            </div>
          </div>

          <div className="field">
            <label style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
              <span>Potência Canto</span>
              <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: 10, fontWeight: 400, cursor: "pointer" }}>
                <input
                  type="checkbox"
                  checked={lockCornerPower}
                  onChange={(e) => {
                    const checked = e.target.checked;
                    setLockCornerPower(checked);
                    if (checked) {
                      patch("laser1_corner_power_pct", draft.laser1_work_power_pct);
                    }
                  }}
                />
                Igual trabalho
              </label>
            </label>
            <div className="input-wrap">
              <input
                type="number"
                step="1"
                min="0"
                max="100"
                disabled={lockCornerPower}
                className="input-box has-unit mono"
                value={draft.laser1_corner_power_pct}
                onChange={(e) => patch("laser1_corner_power_pct", Number(e.target.value) || 0)}
              />
              <span className="input-unit">%</span>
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
                onChange={(e) => patch("overlap_mm", Number(e.target.value) || 0)}
              />
              <span className="input-unit">mm</span>
            </div>
          </div>

          <div className="field">
            <label>Passo Scanline</label>
            <div className="input-wrap">
              <input
                type="number"
                step="0.01"
                min="0.02"
                className="input-box has-unit mono"
                value={draft.scan_gap_mm}
                onChange={(e) => patch("scan_gap_mm", Number(e.target.value) || 0.08)}
              />
              <span className="input-unit">mm</span>
            </div>
          </div>

          <div className="field">
            <label>Direção Gravação</label>
            <select
              className="select-box"
              value={draft.engrave_direction}
              onChange={(e) => patch("engrave_direction", e.target.value as EngraveDirection)}
            >
              <option value="XSwing">X Swing (Bidirecional)</option>
              <option value="XUnilateralism">X Unilateral</option>
              <option value="YSwing">Y Swing</option>
              <option value="YUnilateralism">Y Unilateral</option>
            </select>
          </div>

          <div className="field" style={{ justifyContent: "flex-end", gap: 6 }}>
            <label style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <input
                type="checkbox"
                checked={draft.is_output}
                onChange={(e) => patch("is_output", e.target.checked)}
              />
              Habilitar Saída
            </label>
            <label style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <input
                type="checkbox"
                checked={draft.air_blow}
                onChange={(e) => patch("air_blow", e.target.checked)}
              />
              Sopro de Ar (Air Assist)
            </label>
          </div>
        </div>

        <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 4 }}>
          <button type="button" className="btn-secondary" onClick={onClose}>
            Cancelar
          </button>
          <button
            type="button"
            className="btn-primary"
            onClick={() => {
              onSave(layer.id, draft);
              onClose();
            }}
          >
            Salvar Parâmetros
          </button>
        </div>
      </div>
    </div>
  );
}

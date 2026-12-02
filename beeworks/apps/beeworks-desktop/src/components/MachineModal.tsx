import { useState } from "react";
import type {
  CamRunReq,
  HardwareProbeDto,
  LeadType,
  PulseCalibrationDto,
  RotaryCalibrationDto,
  SortAlgorithm,
} from "../types/beeworks";

interface Props {
  probe: HardwareProbeDto | null;
  camConfig: CamRunReq;
  pulseRes: PulseCalibrationDto | null;
  rotaryRes: RotaryCalibrationDto | null;
  onChangeCamConfig: (next: CamRunReq) => void;
  onCalcPulse: (currentUm: number, expectedMm: number, measuredMm: number) => void;
  onCalcRotary: (
    microsteps: number,
    drivenTeeth: number,
    motorTeeth: number,
    diameterMm?: number
  ) => void;
  onClose: () => void;
}

export function MachineModal({
  probe,
  camConfig,
  pulseRes,
  rotaryRes,
  onChangeCamConfig,
  onCalcPulse,
  onCalcRotary,
  onClose,
}: Props) {
  const [currentUm, setCurrentUm] = useState(12.5);
  const [expectedMm, setExpectedMm] = useState(100);
  const [measuredMm, setMeasuredMm] = useState(98.5);
  const [microsteps, setMicrosteps] = useState(6400);
  const [drivenTeeth, setDrivenTeeth] = useState(48);
  const [motorTeeth, setMotorTeeth] = useState(16);
  const [diameterMm, setDiameterMm] = useState(80);

  const patchCam = <K extends keyof CamRunReq>(k: K, v: CamRunReq[K]) => {
    onChangeCamConfig({ ...camConfig, [k]: v });
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-dialog" style={{ width: "min(560px, 94vw)" }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <span>Parâmetros CAM, Telemetria e Calibração</span>
          <button type="button" className="btn-secondary" onClick={onClose}>
            Fechar
          </button>
        </div>

        <div className="stat-grid">
          <div className="stat-cell">
            <div className="stat-label">Endpoint / Placa</div>
            <div className="stat-val">{probe ? `${probe.endpoint_label} (${probe.machine_key})` : "Offline"}</div>
          </div>
          <div className="stat-cell">
            <div className="stat-label">Posição Cabeçote (mm)</div>
            <div className="stat-val">
              {probe ? `X:${probe.head_x_mm?.toFixed(2) ?? "--"} Y:${probe.head_y_mm?.toFixed(2) ?? "--"}` : "--"}
            </div>
          </div>
        </div>

        <div className="field-grid">
          <div className="field">
            <label>Algoritmo de Ordenação CAM</label>
            <select
              className="select-box"
              value={camConfig.algorithm}
              onChange={(e) => patchCam("algorithm", e.target.value as SortAlgorithm)}
            >
              <option value="TwoOpt">2-Opt (Menor Viagem)</option>
              <option value="NearestNeighbor">Vizinho Mais Próximo</option>
              <option value="ByLayer">Por Camada</option>
              <option value="None">Ordem Original</option>
            </select>
          </div>
          <div className="field">
            <label>Lead-in / Out</label>
            <select
              className="select-box"
              value={camConfig.lead_kind}
              onChange={(e) => patchCam("lead_kind", e.target.value as LeadType)}
            >
              <option value="None">Desativado</option>
              <option value="Line">Linha</option>
              <option value="Arc90">Arco 90°</option>
              <option value="ArcPlusLine">Arco + Linha</option>
            </select>
          </div>
          <div className="field">
            <label>Compensação Kerf Global</label>
            <div className="input-wrap">
              <input
                type="number"
                step="0.05"
                className="input-box has-unit mono"
                value={camConfig.kerf_mm}
                onChange={(e) => patchCam("kerf_mm", Number(e.target.value) || 0)}
              />
              <span className="input-unit">mm</span>
            </div>
          </div>
          <div className="field" style={{ justifyContent: "flex-end" }}>
            <label style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <input
                type="checkbox"
                checked={camConfig.inside_first}
                onChange={(e) => patchCam("inside_first", e.target.checked)}
              />
              Furos internos antes (In-to-Out)
            </label>
          </div>
        </div>

        <div style={{ borderTop: "1px solid var(--border-hair)", paddingTop: 8 }}>
          <div style={{ fontWeight: 600, marginBottom: 6 }}>Calibração de Passo Linear (µm/pulso)</div>
          <div className="field-grid">
            <div className="field">
              <label>Atual (µm) / Esperado (mm)</label>
              <div style={{ display: "flex", gap: 6 }}>
                <input
                  type="number"
                  step="0.001"
                  className="input-box mono"
                  value={currentUm}
                  onChange={(e) => setCurrentUm(Number(e.target.value) || 0)}
                />
                <input
                  type="number"
                  step="0.5"
                  className="input-box mono"
                  value={expectedMm}
                  onChange={(e) => setExpectedMm(Number(e.target.value) || 0)}
                />
              </div>
            </div>
            <div className="field">
              <label>Medido (mm)</label>
              <div style={{ display: "flex", gap: 6 }}>
                <input
                  type="number"
                  step="0.1"
                  className="input-box mono"
                  value={measuredMm}
                  onChange={(e) => setMeasuredMm(Number(e.target.value) || 0)}
                />
                <button
                  type="button"
                  className="btn-secondary"
                  onClick={() => onCalcPulse(currentUm, expectedMm, measuredMm)}
                >
                  Calcular
                </button>
              </div>
            </div>
          </div>
          {pulseRes && (
            <div className="stat-cell mono" style={{ marginTop: 6 }}>
              Novo pulso: <b style={{ color: "var(--gold-hover)" }}>{pulseRes.new_um.toFixed(6)} µm</b>{" "}
              (erro {pulseRes.error_pct >= 0 ? "+" : ""}
              {pulseRes.error_pct.toFixed(2)}%)
            </div>
          )}
        </div>

        <div style={{ borderTop: "1px solid var(--border-hair)", paddingTop: 8 }}>
          <div style={{ fontWeight: 600, marginBottom: 6 }}>Calibração Eixo Rotativo</div>
          <div className="field-grid">
            <div className="field">
              <label>Micropassos / Polia / Motor</label>
              <div style={{ display: "flex", gap: 4 }}>
                <input type="number" className="input-box mono" value={microsteps} onChange={(e) => setMicrosteps(Number(e.target.value) || 0)} />
                <input type="number" className="input-box mono" value={drivenTeeth} onChange={(e) => setDrivenTeeth(Number(e.target.value) || 0)} />
                <input type="number" className="input-box mono" value={motorTeeth} onChange={(e) => setMotorTeeth(Number(e.target.value) || 0)} />
              </div>
            </div>
            <div className="field">
              <label>Diâmetro Peça (mm)</label>
              <div style={{ display: "flex", gap: 6 }}>
                <input type="number" className="input-box mono" value={diameterMm} onChange={(e) => setDiameterMm(Number(e.target.value) || 0)} />
                <button
                  type="button"
                  className="btn-secondary"
                  onClick={() => onCalcRotary(microsteps, drivenTeeth, motorTeeth, diameterMm)}
                >
                  Calcular
                </button>
              </div>
            </div>
          </div>
          {rotaryRes && (
            <div className="stat-cell mono" style={{ marginTop: 6 }}>
              Pulsos/volta: <b style={{ color: "var(--gold-hover)" }}>{rotaryRes.pulses_per_round.toFixed(0)}</b>
              {rotaryRes.rotary_pulse_unit_um !== null && ` · ${rotaryRes.rotary_pulse_unit_um.toFixed(4)} µm`}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

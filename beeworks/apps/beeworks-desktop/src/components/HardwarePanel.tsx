import { useState } from "react";
import type {
  HardwareProbeDto,
  PulseCalibrationDto,
  RotaryCalibrationDto,
  SerialPortDto,
} from "../types/beeworks";

interface Props {
  ports: SerialPortDto[];
  probe: HardwareProbeDto | null;
  pulseResult: PulseCalibrationDto | null;
  rotaryResult: RotaryCalibrationDto | null;
  onScanPorts: () => void;
  onProbeHardware: (mode: "usb" | "udp", target: string) => void;
  onCalcPulse: (currentUm: number, expectedMm: number, measuredMm: number) => void;
  onCalcRotary: (
    microsteps: number,
    drivenTeeth: number,
    motorTeeth: number,
    diameterMm?: number
  ) => void;
  onResetSafeMode: () => void;
}

export function HardwarePanel({
  ports,
  probe,
  pulseResult,
  rotaryResult,
  onScanPorts,
  onProbeHardware,
  onCalcPulse,
  onCalcRotary,
  onResetSafeMode,
}: Props) {
  const [connMode, setConnMode] = useState<"usb" | "udp">("usb");
  const [usbPort, setUsbPort] = useState("COM5");
  const [udpIp, setUdpIp] = useState("192.168.1.100");

  const [currentUm, setCurrentUm] = useState(12.5);
  const [expectedMm, setExpectedMm] = useState(100);
  const [measuredMm, setMeasuredMm] = useState(98.5);

  const [microsteps, setMicrosteps] = useState(6400);
  const [drivenTeeth, setDrivenTeeth] = useState(48);
  const [motorTeeth, setMotorTeeth] = useState(16);
  const [diameterMm, setDiameterMm] = useState(80);

  return (
    <>
      <div className="panel-card">
        <div className="panel-title">
          <span>Controladora (Somente Leitura)</span>
          <button type="button" className="btn-secondary btn-compact" onClick={onScanPorts}>
            Scan USB
          </button>
        </div>

        <div className="field-grid">
          <div className="field">
            <label>Transporte</label>
            <select
              className="select-box"
              value={connMode}
              onChange={(e) => setConnMode(e.target.value as "usb" | "udp")}
            >
              <option value="usb">USB FTDI (921600)</option>
              <option value="udp">Ethernet UDP</option>
            </select>
          </div>
          <div className="field">
            <label>{connMode === "usb" ? "Porta COM" : "IP Controladora"}</label>
            <input
              type="text"
              className="input-box mono"
              value={connMode === "usb" ? usbPort : udpIp}
              onChange={(e) =>
                connMode === "usb" ? setUsbPort(e.target.value) : setUdpIp(e.target.value)
              }
            />
          </div>
        </div>

        {ports.length > 0 && (
          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            {ports.map((p) => (
              <button
                key={p.port_name}
                type="button"
                className="btn-secondary btn-compact"
                style={{ justifyContent: "space-between" }}
                onClick={() => {
                  setConnMode("usb");
                  setUsbPort(p.port_name);
                }}
              >
                <span className="mono">{p.port_name}</span>
                <span style={{ color: p.is_ftdi ? "var(--state-ready)" : "var(--ink-muted)" }}>
                  {p.is_ftdi ? "FTDI Compatível" : `VID ${p.vid.toString(16)}`}
                </span>
              </button>
            ))}
          </div>
        )}

        <button
          type="button"
          className="btn-primary"
          onClick={() => onProbeHardware(connMode, connMode === "usb" ? usbPort : udpIp)}
        >
          Ler Telemetria e Identidade
        </button>

        {probe && (
          <div className="stat-grid">
            <div className="stat-cell">
              <div className="stat-label">Machine Key</div>
              <div className="stat-val">{probe.machine_key || "N/A"}</div>
            </div>
            <div className="stat-cell">
              <div className="stat-label">Status Flags</div>
              <div className="stat-val">{probe.status_flags_hex ?? "N/A"}</div>
            </div>
            <div className="stat-cell">
              <div className="stat-label">Cabeçote X / Y</div>
              <div className="stat-val">
                {probe.head_x_mm?.toFixed(2) ?? "--"} / {probe.head_y_mm?.toFixed(2) ?? "--"}
              </div>
            </div>
            <div className="stat-cell">
              <div className="stat-label">Mesa Útil (mm)</div>
              <div className="stat-val">
                {probe.work_area_x_mm?.toFixed(0) ?? "--"} × {probe.work_area_y_mm?.toFixed(0) ?? "--"}
              </div>
            </div>
          </div>
        )}
      </div>

      <div className="panel-card">
        <div className="panel-title">Calibração de Passo (µm/pulso)</div>
        <div className="field-grid">
          <div className="field">
            <label>Atual</label>
            <div className="input-wrap">
              <input
                type="number"
                step="0.001"
                className="input-box has-unit mono"
                value={currentUm}
                onChange={(e) => setCurrentUm(Number(e.target.value) || 0)}
              />
              <span className="input-unit">µm</span>
            </div>
          </div>
          <div className="field">
            <label>Esperado</label>
            <div className="input-wrap">
              <input
                type="number"
                step="0.5"
                className="input-box has-unit mono"
                value={expectedMm}
                onChange={(e) => setExpectedMm(Number(e.target.value) || 0)}
              />
              <span className="input-unit">mm</span>
            </div>
          </div>
          <div className="field">
            <label>Medido</label>
            <div className="input-wrap">
              <input
                type="number"
                step="0.1"
                className="input-box has-unit mono"
                value={measuredMm}
                onChange={(e) => setMeasuredMm(Number(e.target.value) || 0)}
              />
              <span className="input-unit">mm</span>
            </div>
          </div>
          <div className="field" style={{ justifyContent: "flex-end" }}>
            <button
              type="button"
              className="btn-secondary"
              style={{ height: 32 }}
              onClick={() => onCalcPulse(currentUm, expectedMm, measuredMm)}
            >
              Calcular
            </button>
          </div>
        </div>
        {pulseResult && (
          <div className="stat-cell mono" style={{ fontSize: 11 }}>
            Novo pulso: <strong style={{ color: "var(--gold-hover)" }}>{pulseResult.new_um.toFixed(6)} µm</strong>{" "}
            (erro {pulseResult.error_pct >= 0 ? "+" : ""}
            {pulseResult.error_pct.toFixed(2)}%)
          </div>
        )}
      </div>

      <div className="panel-card">
        <div className="panel-title">Calibração Eixo Rotativo</div>
        <div className="field-grid">
          <div className="field">
            <label>Micropassos</label>
            <input
              type="number"
              className="input-box mono"
              value={microsteps}
              onChange={(e) => setMicrosteps(Number(e.target.value) || 0)}
            />
          </div>
          <div className="field">
            <label>Diâmetro Peça</label>
            <div className="input-wrap">
              <input
                type="number"
                className="input-box has-unit mono"
                value={diameterMm}
                onChange={(e) => setDiameterMm(Number(e.target.value) || 0)}
              />
              <span className="input-unit">mm</span>
            </div>
          </div>
          <div className="field">
            <label>Dentes Polia</label>
            <input
              type="number"
              className="input-box mono"
              value={drivenTeeth}
              onChange={(e) => setDrivenTeeth(Number(e.target.value) || 0)}
            />
          </div>
          <div className="field">
            <label>Dentes Motor</label>
            <input
              type="number"
              className="input-box mono"
              value={motorTeeth}
              onChange={(e) => setMotorTeeth(Number(e.target.value) || 0)}
            />
          </div>
        </div>
        <button
          type="button"
          className="btn-secondary"
          onClick={() => onCalcRotary(microsteps, drivenTeeth, motorTeeth, diameterMm)}
        >
          Calcular Pulsos Rotativos
        </button>
        {rotaryResult && (
          <div className="stat-cell mono" style={{ fontSize: 11 }}>
            Pulsos/volta: <strong style={{ color: "var(--gold-hover)" }}>{rotaryResult.pulses_per_round.toFixed(0)}</strong>
            {rotaryResult.rotary_pulse_unit_um !== null &&
              ` · ${rotaryResult.rotary_pulse_unit_um.toFixed(4)} µm/pulso`}
          </div>
        )}
      </div>

      <button type="button" className="safety-strip" onClick={onResetSafeMode}>
        Parada de Segurança (Esc)
      </button>
    </>
  );
}

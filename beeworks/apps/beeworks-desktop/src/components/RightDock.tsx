import { useState } from "react";
import { IconBeeHex, IconHoneycombCluster } from "./Icons";
import type {
  CamPlan,
  CompiledSummaryDto,
  HardwareProbeDto,
  Layer,
  SerialPortDto,
} from "../types/beeworks";

interface Props {
  layers: Layer[];
  selectedLayerId: number;
  camPlan: CamPlan | null;
  compiled: CompiledSummaryDto | null;
  ports: SerialPortDto[];
  probe: HardwareProbeDto | null;
  onSelectLayer: (id: number) => void;
  onEditLayer: (layer: Layer) => void;
  onMoveLayer: (layerId: number, delta: number) => void;
  onToggleOutput: (layerId: number, nextOut: boolean) => void;
  onScanPorts: () => void;
  onProbeHardware: (mode: "usb" | "udp", target: string) => void;
  onOpenMachineModal: () => void;
  onRunCam: () => void;
  onAutoFix: () => void;
  onCompilePhSoft: () => void;
  onFitBed: () => void;
  onSafeStop: () => void;
  collapsed: boolean;
  onToggleCollapse: () => void;
}

export function RightDock({
  layers,
  selectedLayerId,
  camPlan,
  compiled,
  ports,
  probe,
  onSelectLayer,
  onEditLayer,
  onMoveLayer,
  onToggleOutput,
  onScanPorts,
  onProbeHardware,
  onOpenMachineModal,
  onRunCam,
  onAutoFix,
  onCompilePhSoft,
  onFitBed,
  onSafeStop,
  collapsed,
  onToggleCollapse,
}: Props) {
  const [connTarget, setConnTarget] = useState("COM5");
  const activeLayer = layers.find((l) => l.id === selectedLayerId) ?? layers[0];
  const issueCount = camPlan?.issues.length ?? 0;

  if (collapsed) {
    return (
      <aside
        className="right-dock-collapsed"
        onClick={onToggleCollapse}
        role="button"
        tabIndex={0}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onToggleCollapse();
          }
        }}
        title="Expandir painel Laser & Camadas (F9)"
        aria-label="Expandir painel Laser e Camadas"
      >
        <IconBeeHex size={13} />
        <span className="right-dock-collapsed-label">◀ Laser &amp; Camadas</span>
      </aside>
    );
  }

  return (
    <aside className="right-dock" aria-label="Camadas e Controle da Máquina">
      {/* Upper: LaserSoft-style Layer Options table */}
      <div className="dock-section">
        <div className="dock-header">
          <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
            <IconBeeHex size={13} />
            Camadas (Ordem de Corte)
          </span>
          <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
            <span className="mono" style={{ color: "var(--ink-muted)", fontSize: 10 }}>
              Duplo clique: editar
            </span>
            <button
              type="button"
              className="dock-collapse-btn"
              onClick={onToggleCollapse}
              title="Recolher painel Laser & Camadas (F9)"
              aria-label="Recolher painel direito"
            >
              »
            </button>
          </span>
        </div>

        <div className="layer-table-wrap">
          <div className="dock-watermark">
            <IconHoneycombCluster size={56} />
          </div>
          <table className="layer-table">
            <thead>
              <tr>
                <th>Cor</th>
                <th>Modo</th>
                <th>Vel.</th>
                <th>Pot.</th>
                <th>Saída</th>
              </tr>
            </thead>
            <tbody>
              {layers.map((layer) => {
                const isSel = layer.id === activeLayer?.id;
                return (
                  <tr
                    key={layer.id}
                    className={`${isSel ? "selected" : ""} ${!layer.params.is_output ? "row-disabled" : ""}`}
                    onClick={() => onSelectLayer(layer.id)}
                    onDoubleClick={() => onEditLayer(layer)}
                  >
                    <td>
                      <div
                        className="layer-color-cell"
                        style={{ backgroundColor: layer.color_hex }}
                        title={layer.name}
                      />
                    </td>
                    <td>{layer.params.work_mode}</td>
                    <td className="mono">{layer.params.speed_mms.toFixed(1)}</td>
                    <td className="mono">{layer.params.laser1_work_power_pct.toFixed(0)}%</td>
                    <td>
                      <button
                        type="button"
                        role="switch"
                        aria-checked={layer.params.is_output}
                        className={`output-switch ${layer.params.is_output ? "on" : "off"}`}
                        onClick={(e) => {
                          e.stopPropagation();
                          onToggleOutput(layer.id, !layer.params.is_output);
                        }}
                        onDoubleClick={(e) => e.stopPropagation()}
                        title={
                          layer.params.is_output
                            ? "Saída ativa (clique para desativar no corte)"
                            : "Saída desativada (clique para ativar)"
                        }
                      >
                        <span className="output-switch-thumb" />
                        <span>{layer.params.is_output ? "ON" : "OFF"}</span>
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>

        <div className="dock-actions-row">
          <button
            type="button"
            className="btn-secondary"
            disabled={!activeLayer}
            onClick={() => activeLayer && onMoveLayer(activeLayer.id, -1)}
          >
            Subir
          </button>
          <button
            type="button"
            className="btn-secondary"
            disabled={!activeLayer}
            onClick={() => activeLayer && onMoveLayer(activeLayer.id, 1)}
          >
            Descer
          </button>
          <button
            type="button"
            className="btn-secondary"
            disabled={!activeLayer}
            onClick={() => activeLayer && onEditLayer(activeLayer)}
          >
            Editar
          </button>
        </div>
      </div>

      {/* Lower: LaserSoft-style Machine Control + BeeWorks zero-red cues */}
      <div className="dock-section">
        <div className="dock-header">
          <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
            <IconBeeHex size={13} />
            Controle da Máquina
          </span>
          <span className="mono" style={{ color: probe ? "var(--state-ready)" : "var(--ink-muted)", fontSize: 10 }}>
            {probe ? probe.machine_key || "Online" : "Modo Seguro"}
          </span>
        </div>

        <div className="machine-dock">
          <div className="dock-watermark" style={{ bottom: 6, right: 8 }}>
            <IconHoneycombCluster size={38} />
          </div>
          <div className="machine-conn-row">
            <button type="button" className="btn-secondary" onClick={onScanPorts}>
              Buscar USB
            </button>
            <select
              className="compact-select mono"
              value={connTarget}
              onChange={(e) => setConnTarget(e.target.value)}
            >
              <option value="COM5">USB: COM5 (FTDI)</option>
              {ports
                .filter((p) => p.port_name !== "COM5")
                .map((p) => (
                  <option key={p.port_name} value={p.port_name}>
                    {p.port_name} {p.is_ftdi ? "(FTDI)" : ""}
                  </option>
                ))}
              <option value="udp:192.168.1.100">UDP: 192.168.1.100</option>
            </select>
            <button
              type="button"
              className="btn-secondary"
              style={{ padding: 0 }}
              onClick={onOpenMachineModal}
              title="Telemetria, Parâmetros CAM e Calibração"
            >
              ...
            </button>
          </div>

          <div className="machine-btn-grid">
            <button
              type="button"
              className="btn-secondary"
              onClick={() => {
                if (connTarget.startsWith("udp:")) {
                  onProbeHardware("udp", connTarget.slice(4));
                } else {
                  onProbeHardware("usb", connTarget);
                }
              }}
            >
              Ler Telemetria
            </button>
            <button type="button" className="btn-secondary" onClick={onOpenMachineModal}>
              Parâmetros / Calib.
            </button>
          </div>

          <div className="machine-btn-grid">
            <button type="button" className="btn-primary" onClick={onRunCam}>
              Simular CAM
            </button>
            <button type="button" className="btn-secondary" onClick={onCompilePhSoft}>
              Compilar PhSoft34
            </button>
          </div>

          <div className="machine-btn-grid3">
            <button
              type="button"
              className="btn-secondary"
              disabled={!probe}
              title={probe ? "Iniciar corte após confirmação" : "Controladora física desconectada"}
            >
              Iniciar
            </button>
            <button type="button" className="btn-secondary" onClick={onFitBed}>
              Enquadrar
            </button>
            <button
              type="button"
              className="btn-secondary"
              onClick={onAutoFix}
              style={{
                borderColor: issueCount > 0 ? "var(--state-alert)" : undefined,
                color: issueCount > 0 ? "var(--gold-hover)" : undefined,
              }}
            >
              Defeitos ({issueCount})
            </button>
          </div>

          {(camPlan || compiled) && (() => {
            const workBb = compiled?.work_bbox ?? camPlan?.toolpath.work_bbox ?? null;
            const onlyArea = Boolean(camPlan && camPlan.toolpath.segments.length === 0);
            return (
              <div className="stat-grid">
                <div className="stat-cell">
                  <div className="stat-label">Tempo / Custo</div>
                  <div className="stat-val">
                    {onlyArea
                      ? "Somente Área (0 cortes)"
                      : camPlan
                        ? `${camPlan.stats.estimated_total_time_s.toFixed(1)}s · R$${camPlan.cost.total_cost.toFixed(2)}`
                        : "--"}
                  </div>
                </div>
                <div className="stat-cell">
                  <div className="stat-label">PhSoft34</div>
                  <div className="stat-val">
                    {compiled ? `${compiled.raw_bytes_len}B (${compiled.packet_count}p)` : "Não compilado"}
                  </div>
                </div>
                {workBb && (
                  <div className="stat-cell" style={{ gridColumn: "1 / -1" }}>
                    <div className="stat-label">Área Laser</div>
                    <div className="stat-val" style={{ color: "var(--state-valid, #2DD4BF)" }}>
                      {(workBb.max_x - workBb.min_x).toFixed(1)}×{(workBb.max_y - workBb.min_y).toFixed(1)} mm
                    </div>
                  </div>
                )}
              </div>
            );
          })()}

          <div className="jog-panel">
            <div className="jog-xy" title="Movimento manual bloqueado em modo seguro offline">
              <div />
              <button type="button" className="jog-btn" disabled>Y+</button>
              <div />
              <button type="button" className="jog-btn" disabled>X-</button>
              <button type="button" className="jog-btn" disabled>Origem</button>
              <button type="button" className="jog-btn" disabled>X+</button>
              <div />
              <button type="button" className="jog-btn" disabled>Y-</button>
              <div />
            </div>
            <div className="jog-z" title="Eixo Z bloqueado em modo seguro offline">
              <button type="button" className="jog-btn" disabled>Z+</button>
              <button type="button" className="jog-btn" disabled>Datum</button>
              <button type="button" className="jog-btn" disabled>Z-</button>
            </div>
          </div>

          <button type="button" className="safety-strip" onClick={onSafeStop}>
            Parada de Segurança (Esc)
          </button>
        </div>
      </div>
    </aside>
  );
}

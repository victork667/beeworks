import { useState } from "react";
import { beeworksApi } from "../bridge/api";
import type {
  CamRunReq,
  GuardedMachineActionReq,
  HardwareProbeDto,
  InternalDocDto,
  LeadType,
  MachineBackupDto,
  MachineConnectReq,
  MachineStatusDto,
  PulseCalibrationDto,
  RegisterDiffDto,
  RotaryCalibrationDto,
  SafeWriteRegisterReq,
  SortAlgorithm,
} from "../types/beeworks";

interface Props {
  probe: HardwareProbeDto | null;
  machineStatus: MachineStatusDto;
  backups: MachineBackupDto[];
  internalDocs: InternalDocDto[];
  camConfig: CamRunReq;
  pulseRes: PulseCalibrationDto | null;
  rotaryRes: RotaryCalibrationDto | null;
  onChangeCamConfig: (next: CamRunReq) => void;
  onConnectSafe: (req: MachineConnectReq) => void;
  onDisconnect: () => void;
  onCaptureBackup: (label?: string) => void;
  onDiffBackup: (beforeIdx: number, afterIdx: number) => Promise<RegisterDiffDto[]>;
  onWriteRegisterSafe: (req: SafeWriteRegisterReq) => void;
  onExecuteGuarded: (req: GuardedMachineActionReq) => void;
  onRefreshInternalDocs: () => void;
  onDeleteInternalDoc: (slot: number, confirmed: boolean) => void;
  onCalcPulse: (currentUm: number, expectedMm: number, measuredMm: number) => void;
  onCalcRotary: (
    microsteps: number,
    drivenTeeth: number,
    motorTeeth: number,
    diameterMm?: number
  ) => void;
  onClose: () => void;
}

type ModalTab = "status" | "params" | "backup" | "calib";

export function MachineModal({
  probe,
  machineStatus,
  backups,
  internalDocs,
  camConfig,
  pulseRes,
  rotaryRes,
  onChangeCamConfig,
  onConnectSafe,
  onDisconnect,
  onCaptureBackup,
  onDiffBackup,
  onWriteRegisterSafe,
  onExecuteGuarded,
  onRefreshInternalDocs,
  onDeleteInternalDoc,
  onCalcPulse,
  onCalcRotary,
  onClose,
}: Props) {
  const [tab, setTab] = useState<ModalTab>("status");

  // Aba 1: Conexão & Estado
  const [connMode, setConnMode] = useState<"usb" | "udp">("usb");
  const [usbPort, setUsbPort] = useState("COM5");
  const [udpIp, setUdpIp] = useState("192.168.1.100");

  // Aba 2: Escrita segura de registrador
  const [regHex, setRegHex] = useState("0x0026");
  const [regVal, setRegVal] = useState("1300000");
  const [writeConfirmed, setWriteConfirmed] = useState(false);

  // Aba 3: Backup & Diff
  const [backupLabel, setBackupLabel] = useState("");
  const [beforeIdx, setBeforeIdx] = useState(0);
  const [afterIdx, setAfterIdx] = useState(1);
  const [diffRows, setDiffRows] = useState<RegisterDiffDto[] | null>(null);

  // Aba 4: Calibração & Memória
  const [currentUm, setCurrentUm] = useState(12.5);
  const [expectedMm, setExpectedMm] = useState(100);
  const [measuredMm, setMeasuredMm] = useState(98.5);
  const [microsteps, setMicrosteps] = useState(6400);
  const [drivenTeeth, setDrivenTeeth] = useState(48);
  const [motorTeeth, setMotorTeeth] = useState(16);
  const [diameterMm, setDiameterMm] = useState(80);
  const [docName, setDocName] = useState("PROJETO_BW.RD");

  const patchCam = <K extends keyof CamRunReq>(k: K, v: CamRunReq[K]) => {
    onChangeCamConfig({ ...camConfig, [k]: v });
  };

  const isConnected = machineStatus.state !== "disconnected";

  const exportBackupJson = (bk: MachineBackupDto) => {
    const blob = new Blob([JSON.stringify(bk, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${bk.label.replace(/[^a-zA-Z0-9_-]+/g, "_")}.json`;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-dialog" style={{ width: "min(680px, 95vw)" }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <span>Controladora, Segurança, Backup &amp; Calibração</span>
          <button type="button" className="btn-secondary" onClick={onClose}>
            Fechar
          </button>
        </div>

        <div className="dock-tabs-bar" style={{ marginBottom: 4 }}>
          <button
            type="button"
            className={`dock-tab-btn ${tab === "status" ? "active" : ""}`}
            onClick={() => setTab("status")}
          >
            Identidade &amp; Status
          </button>
          <button
            type="button"
            className={`dock-tab-btn ${tab === "params" ? "active" : ""}`}
            onClick={() => setTab("params")}
          >
            Parâmetros &amp; Fábrica
          </button>
          <button
            type="button"
            className={`dock-tab-btn ${tab === "backup" ? "active" : ""}`}
            onClick={() => setTab("backup")}
          >
            Backup &amp; Diff
          </button>
          <button
            type="button"
            className={`dock-tab-btn ${tab === "calib" ? "active" : ""}`}
            onClick={() => setTab("calib")}
          >
            Calibração &amp; Memória
          </button>
        </div>

        {tab === "status" && (
          <div style={{ display: "grid", gap: 10 }}>
            <div className="stat-grid">
              <div className="stat-cell">
                <div className="stat-label">Estado / Chave da Placa</div>
                <div className="stat-val mono" style={{ color: isConnected ? "#2DD4BF" : "var(--ink-muted)" }}>
                  {machineStatus.state} {machineStatus.machine_key ? `· Key ${machineStatus.machine_key}` : ""}
                </div>
              </div>
              <div className="stat-cell">
                <div className="stat-label">Cabeçote / Endpoint</div>
                <div className="stat-val mono">
                  {isConnected
                    ? `X:${machineStatus.head_x_mm?.toFixed(2) ?? "--"} Y:${machineStatus.head_y_mm?.toFixed(2) ?? "--"} · ${machineStatus.endpoint ?? ""}`
                    : probe
                      ? `${probe.endpoint_label} (${probe.machine_key})`
                      : "Desconectada (Modo Seguro)"}
                </div>
              </div>
            </div>

            <div className="field-grid">
              <div className="field">
                <label>Canal de Transporte</label>
                <select
                  className="select-box"
                  value={connMode}
                  onChange={(e) => setConnMode(e.target.value as "usb" | "udp")}
                >
                  <option value="usb">USB Serial FTDI (RawStream · 921600)</option>
                  <option value="udp">Rede UDP (Checksum16 · 40200/50200)</option>
                </select>
              </div>
              <div className="field">
                <label>{connMode === "usb" ? "Porta Serial (COM)" : "IP da Controladora"}</label>
                <input
                  type="text"
                  className="input-box mono"
                  value={connMode === "usb" ? usbPort : udpIp}
                  onChange={(e) => (connMode === "usb" ? setUsbPort(e.target.value) : setUdpIp(e.target.value))}
                />
              </div>
            </div>

            <div style={{ display: "flex", flexWrap: "wrap", gap: 8 }}>
              <button
                type="button"
                className="btn-primary"
                onClick={() =>
                  onConnectSafe({
                    mode: connMode,
                    usb_port: connMode === "usb" ? usbPort : undefined,
                    udp_ip: connMode === "udp" ? udpIp : undefined,
                    timeout_ms: 500,
                    simulate_offline: false,
                  })
                }
              >
                Conectar Hardware (Somente Leitura)
              </button>
              <button
                type="button"
                className="btn-secondary"
                onClick={() =>
                  onConnectSafe({
                    mode: connMode,
                    usb_port: usbPort,
                    timeout_ms: 200,
                    simulate_offline: true,
                  })
                }
                title="Simula placa PhSoft34 (968869) em memória sem cabo USB"
              >
                Conectar Simulador Offline
              </button>
              {isConnected && (
                <button type="button" className="btn-secondary" onClick={onDisconnect}>
                  Desconectar
                </button>
              )}
              <button
                type="button"
                className="btn-secondary"
                style={{ borderColor: "#F59E0B", color: "#F59E0B", marginLeft: "auto" }}
                onClick={() => onExecuteGuarded({ action: "stop", confirmed_by_operator: false })}
              >
                Parada de Segurança
              </button>
            </div>

            <div style={{ borderTop: "1px solid var(--border-hair)", paddingTop: 6 }}>
              <div className="stat-label" style={{ marginBottom: 4 }}>
                Console WireTap (Últimos eventos TX/RX)
              </div>
              <div
                className="mono"
                style={{
                  maxHeight: 150,
                  overflowY: "auto",
                  fontSize: 10,
                  background: "var(--bg-0)",
                  border: "1px solid var(--border-hair)",
                  borderRadius: 6,
                  padding: 6,
                  display: "grid",
                  gap: 3,
                }}
              >
                {machineStatus.wire_log.length === 0 ? (
                  <span style={{ color: "var(--ink-muted)" }}>Nenhum tráfego registrado nesta sessão.</span>
                ) : (
                  [...machineStatus.wire_log].reverse().map((entry, idx) => (
                    <div key={idx}>
                      <span style={{ color: "#2DD4BF" }}>[{entry.direction}]</span>{" "}
                      <span style={{ color: "var(--gold)" }}>{entry.command}</span>: {entry.detail}
                    </div>
                  ))
                )}
              </div>
            </div>
          </div>
        )}

        {tab === "params" && (
          <div style={{ display: "grid", gap: 10 }}>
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

            <div style={{ borderTop: "1px solid var(--border-hair)", paddingTop: 8, display: "grid", gap: 8 }}>
              <div style={{ fontWeight: 600 }}>Escrita Verificada de Registrador (Fábrica / Eixos)</div>
              <div className="field-grid">
                <div className="field">
                  <label>Registrador (hex, ex: 0x0026 área X µm)</label>
                  <input
                    type="text"
                    className="input-box mono"
                    value={regHex}
                    onChange={(e) => setRegHex(e.target.value)}
                  />
                </div>
                <div className="field">
                  <label>Valor u32 (decimal ou 0x...)</label>
                  <input
                    type="text"
                    className="input-box mono"
                    value={regVal}
                    onChange={(e) => setRegVal(e.target.value)}
                  />
                </div>
              </div>
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                <label style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 11, color: "#F59E0B" }}>
                  <input
                    type="checkbox"
                    checked={writeConfirmed}
                    onChange={(e) => setWriteConfirmed(e.target.checked)}
                  />
                  Confirmo explicitamente a gravação e leitura de verificação (ReadOnly será bloqueado)
                </label>
                <button
                  type="button"
                  className="btn-primary"
                  disabled={!isConnected}
                  onClick={() => {
                    const reg = parseInt(regHex.trim(), regHex.trim().startsWith("0x") ? 16 : 10);
                    const val = parseInt(regVal.trim(), regVal.trim().startsWith("0x") ? 16 : 10);
                    if (Number.isNaN(reg) || Number.isNaN(val)) return;
                    onWriteRegisterSafe({
                      register: reg,
                      value: val >>> 0,
                      confirmed_by_operator: writeConfirmed,
                    });
                  }}
                >
                  Gravar e Verificar
                </button>
              </div>
            </div>
          </div>
        )}

        {tab === "backup" && (
          <div style={{ display: "grid", gap: 10 }}>
            <div style={{ display: "flex", gap: 8 }}>
              <input
                type="text"
                className="input-box"
                placeholder="Rótulo do backup (ex: Fabrica_Original)"
                value={backupLabel}
                onChange={(e) => setBackupLabel(e.target.value)}
              />
              <button
                type="button"
                className="btn-primary"
                disabled={!isConnected}
                onClick={() => {
                  onCaptureBackup(backupLabel || undefined);
                  setBackupLabel("");
                }}
              >
                Capturar Snapshot (6 Grupos)
              </button>
            </div>

            {backups.length > 0 ? (
              <div style={{ display: "grid", gap: 6, maxHeight: 130, overflowY: "auto" }}>
                {backups.map((b) => (
                  <div
                    key={b.index}
                    className="stat-cell"
                    style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}
                  >
                    <span className="mono" style={{ fontSize: 11 }}>
                      #{b.index + 1} · {b.label} ({b.snapshot.entries.length} regs)
                    </span>
                    <button type="button" className="btn-secondary" onClick={() => exportBackupJson(b)}>
                      Exportar JSON
                    </button>
                  </div>
                ))}
              </div>
            ) : (
              <div className="stat-cell" style={{ color: "var(--ink-muted)" }}>
                Nenhum backup capturado ainda. Conecte a placa (ou Simulador Offline) e clique em Capturar Snapshot.
              </div>
            )}

            {backups.length >= 2 && (
              <div style={{ borderTop: "1px solid var(--border-hair)", paddingTop: 8, display: "grid", gap: 8 }}>
                <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                  <select
                    className="select-box"
                    value={beforeIdx}
                    onChange={(e) => setBeforeIdx(Number(e.target.value))}
                  >
                    {backups.map((b) => (
                      <option key={b.index} value={b.index}>
                        Antes: #{b.index + 1} {b.label}
                      </option>
                    ))}
                  </select>
                  <select
                    className="select-box"
                    value={afterIdx}
                    onChange={(e) => setAfterIdx(Number(e.target.value))}
                  >
                    {backups.map((b) => (
                      <option key={b.index} value={b.index}>
                        Depois: #{b.index + 1} {b.label}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => {
                      onDiffBackup(beforeIdx, afterIdx).then(setDiffRows).catch(() => setDiffRows([]));
                    }}
                  >
                    Comparar Diff
                  </button>
                </div>

                {diffRows && (
                  <div className="mono" style={{ fontSize: 10, maxHeight: 120, overflowY: "auto" }}>
                    {diffRows.length === 0 ? (
                      <span style={{ color: "#2DD4BF" }}>Nenhuma divergência encontrada entre os snapshots.</span>
                    ) : (
                      diffRows.map((d) => (
                        <div key={d.register} style={{ padding: "2px 0", borderBottom: "1px solid var(--border-hair)" }}>
                          <b style={{ color: "var(--gold)" }}>{d.register_hex}</b> ({d.name}): {d.before ?? "--"} →{" "}
                          <span style={{ color: "#2DD4BF" }}>{d.after ?? "--"}</span>
                        </div>
                      ))
                    )}
                  </div>
                )}
              </div>
            )}
          </div>
        )}

        {tab === "calib" && (
          <div style={{ display: "grid", gap: 10 }}>
            <div>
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

            <div style={{ borderTop: "1px solid var(--border-hair)", paddingTop: 8, display: "grid", gap: 6 }}>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                <span style={{ fontWeight: 600 }}>Memória Interna da Controladora ({internalDocs.length} arq.)</span>
                <div style={{ display: "flex", gap: 6 }}>
                  <input
                    type="text"
                    className="input-box mono"
                    style={{ width: 140, height: 24, fontSize: 11 }}
                    value={docName}
                    onChange={(e) => setDocName(e.target.value)}
                  />
                  <button
                    type="button"
                    className="btn-primary"
                    disabled={!isConnected}
                    onClick={() => {
                      void beeworksApi
                        .confirmDialog(
                          `Enviar trabalho compilado '${docName}' para a memória da controladora?`,
                        )
                        .then((ok) => {
                          if (ok) {
                            onExecuteGuarded({
                              action: "download",
                              doc_name: docName,
                              confirmed_by_operator: true,
                            });
                          }
                        });
                    }}
                  >
                    Enviar Job
                  </button>
                  <button type="button" className="btn-secondary" onClick={onRefreshInternalDocs}>
                    Atualizar
                  </button>
                </div>
              </div>
              <div style={{ display: "grid", gap: 4, maxHeight: 96, overflowY: "auto" }}>
                {internalDocs.map((d) => (
                  <div
                    key={d.slot}
                    className="stat-cell mono"
                    style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: 11 }}
                  >
                    <span>
                      Slot #{d.slot} · {d.name} ({d.size_bytes} B)
                    </span>
                    <button
                      type="button"
                      className="btn-secondary"
                      disabled={!isConnected}
                      onClick={() => {
                        void beeworksApi
                          .confirmDialog(
                            `Excluir '${d.name}' (Slot #${d.slot}) da memória da máquina?`,
                          )
                          .then((ok) => {
                            if (ok) {
                              onDeleteInternalDoc(d.slot, true);
                            }
                          });
                      }}
                    >
                      Excluir
                    </button>
                  </div>
                ))}
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

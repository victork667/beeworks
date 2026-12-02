import { useState } from "react";
import { beeworksApi } from "../bridge/api";
import { IconBeeHex, IconHoneycombCluster } from "./Icons";
import type {
  AlignOp,
  BooleanOp,
  CamPlan,
  CompiledSummaryDto,
  DistributeOp,
  DitherAlgorithm,
  GuardedMachineActionReq,
  HardwareProbeDto,
  JobOriginMode,
  Layer,
  MachineConnectReq,
  MachineStatusDto,
  RenderEntityDto,
  RenderRasterDto,
  SerialPortDto,
} from "../types/beeworks";

interface Props {
  layers: Layer[];
  entities: RenderEntityDto[];
  rasters?: RenderRasterDto[];
  selectedIds: number[];
  selectedLayerId: number;
  camPlan: CamPlan | null;
  compiled: CompiledSummaryDto | null;
  ports: SerialPortDto[];
  probe: HardwareProbeDto | null;
  machineStatus?: MachineStatusDto;
  originMode?: JobOriginMode;
  onChangeOriginMode?: (mode: JobOriginMode) => void;
  onConnectSafe?: (req: MachineConnectReq) => Promise<void> | void;
  onDisconnectSafe?: () => void;
  onSaveRdQuick?: () => void;
  onExecuteGuarded?: (req: GuardedMachineActionReq) => Promise<void> | void;
  onSelectLayer: (id: number) => void;
  onSelectIds: (ids: number[]) => void;
  onEditLayer: (layer: Layer) => void;
  onMoveLayer: (layerId: number, delta: number) => void;
  onToggleOutput: (layerId: number, nextOut: boolean) => void;
  onToggleEntityFlags: (id: number, patch: { visible?: boolean; locked?: boolean }) => void;
  onRenameEntity: (id: number, name: string) => void;
  onUpdateRasterPipeline?: (req: {
    id: number;
    brightness: number;
    contrast: number;
    invert: boolean;
    dither: DitherAlgorithm;
    dot_size_mm: number;
  }) => void;
  onAssignLayer: (ids: number[], pen: number) => void;
  onAlign: (op: AlignOp) => void;
  onDistribute: (op: DistributeOp, toBed: boolean) => void;
  onBoolean: (op: BooleanOp) => void;
  onAutoBoundary: () => void;
  onOpenArrayModal: (tab: "rect" | "circular" | "offset") => void;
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
  entities,
  rasters = [],
  selectedIds,
  selectedLayerId,
  camPlan,
  compiled,
  ports,
  probe,
  machineStatus,
  originMode = "top_left_of_job",
  onChangeOriginMode,
  onConnectSafe,
  onDisconnectSafe,
  onSaveRdQuick,
  onExecuteGuarded,
  onSelectLayer,
  onSelectIds,
  onEditLayer,
  onMoveLayer,
  onToggleOutput,
  onToggleEntityFlags,
  onRenameEntity,
  onUpdateRasterPipeline,
  onAssignLayer,
  onAlign,
  onDistribute,
  onBoolean,
  onAutoBoundary,
  onOpenArrayModal,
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
  const [dockTab, setDockTab] = useState<"laser" | "objects" | "align">("laser");
  const [renamingId, setRenamingId] = useState<number | null>(null);
  const [renameText, setRenameText] = useState("");
  const [distToBed, setDistToBed] = useState(false);
  const [downloadMenuOpen, setDownloadMenuOpen] = useState(false);
  const [jogStepMm, setJogStepMm] = useState(10);
  const [jobDocName, setJobDocName] = useState("BEEWORK");
  const activeLayer = layers.find((l) => l.id === selectedLayerId) ?? layers[0];
  const issueCount = camPlan?.issues.length ?? 0;
  const selSet = new Set(selectedIds);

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
    <aside className="right-dock" aria-label="Camadas, Dockers e Controle da Máquina">
      <div className="dock-tabs-bar">
        <button
          type="button"
          className={`dock-tab-btn ${dockTab === "laser" ? "active" : ""}`}
          onClick={() => setDockTab("laser")}
        >
          Laser
        </button>
        <button
          type="button"
          className={`dock-tab-btn ${dockTab === "objects" ? "active" : ""}`}
          onClick={() => setDockTab("objects")}
        >
          Objetos ({entities.length})
        </button>
        <button
          type="button"
          className={`dock-tab-btn ${dockTab === "align" ? "active" : ""}`}
          onClick={() => setDockTab("align")}
        >
          Alinhar
        </button>
      </div>

      {dockTab === "objects" && (
        <div className="dock-section" style={{ flex: 1, minHeight: 0 }}>
          <div className="dock-header">
            <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <IconBeeHex size={13} />
              Gerenciador de Objetos
            </span>
            <button
              type="button"
              className="dock-collapse-btn"
              onClick={onToggleCollapse}
              title="Recolher painel (F9)"
            >
              »
            </button>
          </div>
          <div className="docker-scroll">
            {layers.map((layer) => {
              const items = entities.filter((e) => e.layer_id === layer.id);
              if (items.length === 0) return null;
              return (
                <div key={layer.id} className="docker-card">
                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", fontSize: 11 }}>
                    <span style={{ display: "inline-flex", alignItems: "center", gap: 6, fontWeight: 600 }}>
                      <span
                        style={{
                          width: 10,
                          height: 10,
                          borderRadius: 2,
                          backgroundColor: layer.color_hex,
                          display: "inline-block",
                        }}
                      />
                      {layer.name}
                    </span>
                    <span className="mono" style={{ fontSize: 10, color: "var(--ink-muted)" }}>
                      {items.length} obj.
                    </span>
                  </div>
                  {items.map((ent) => {
                    const isSel = selSet.has(ent.id);
                    const isEditing = renamingId === ent.id;
                    return (
                      <div
                        key={ent.id}
                        className={`obj-tree-row ${isSel ? "selected" : ""}`}
                        onClick={(ev) => {
                          if (ev.shiftKey) {
                            onSelectIds(
                              isSel ? selectedIds.filter((x) => x !== ent.id) : [...selectedIds, ent.id]
                            );
                          } else {
                            onSelectIds([ent.id]);
                          }
                        }}
                      >
                        <span
                          style={{
                            width: 6,
                            height: 6,
                            borderRadius: "50%",
                            backgroundColor: ent.is_construction ? "#A3A8B3" : ent.color_hex,
                          }}
                        />
                        {isEditing ? (
                          <input
                            type="text"
                            autoFocus
                            className="prop-input"
                            style={{ height: 20, fontSize: 11, width: "100%" }}
                            value={renameText}
                            onClick={(ev) => ev.stopPropagation()}
                            onChange={(ev) => setRenameText(ev.target.value)}
                            onKeyDown={(ev) => {
                              if (ev.key === "Enter") {
                                onRenameEntity(ent.id, renameText);
                                setRenamingId(null);
                              } else if (ev.key === "Escape") {
                                setRenamingId(null);
                              }
                            }}
                            onBlur={() => setRenamingId(null)}
                          />
                        ) : (
                          <span
                            style={{
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                              whiteSpace: "nowrap",
                              opacity: ent.visible ? 1 : 0.45,
                            }}
                            onDoubleClick={(ev) => {
                              ev.stopPropagation();
                              setRenamingId(ent.id);
                              setRenameText(ent.name || `Objeto #${ent.id}`);
                            }}
                            title="Duplo clique para renomear"
                          >
                            {ent.name || `Objeto #${ent.id}`}
                          </span>
                        )}
                        <select
                          className="compact-select mono"
                          style={{ height: 18, width: 42, fontSize: 9, padding: "0 2px" }}
                          value={String(ent.layer_id)}
                          onClick={(ev) => ev.stopPropagation()}
                          onChange={(ev) => onAssignLayer([ent.id], Number(ev.target.value))}
                          title="Mover para outra camada"
                        >
                          {layers.map((ly) => (
                            <option key={ly.id} value={String(ly.id)}>
                              C{String(ly.id).padStart(2, "0")}
                            </option>
                          ))}
                        </select>
                        <button
                          type="button"
                          className="obj-icon-btn"
                          onClick={(ev) => {
                            ev.stopPropagation();
                            onToggleEntityFlags(ent.id, { visible: !ent.visible });
                          }}
                          title={ent.visible ? "Ocultar objeto" : "Mostrar objeto"}
                        >
                          {ent.visible ? "👁" : "○"}
                        </button>
                        <button
                          type="button"
                          className="obj-icon-btn"
                          onClick={(ev) => {
                            ev.stopPropagation();
                            onToggleEntityFlags(ent.id, { locked: !ent.locked });
                          }}
                          title={ent.locked ? "Desbloquear objeto" : "Bloquear objeto"}
                        >
                          {ent.locked ? "🔒" : "🔓"}
                        </button>
                      </div>
                    );
                  })}
                </div>
              );
            })}
            {rasters.length > 0 && (
              <div className="docker-card">
                <div className="docker-title">Imagens Raster ({rasters.length})</div>
                {rasters.map((r) => (
                  <div key={r.id} style={{ display: "grid", gap: 6, fontSize: 11 }}>
                    <div style={{ display: "flex", justifyContent: "space-between" }}>
                      <span className="mono" style={{ color: "var(--gold)" }}>
                        Raster #{r.id} ({r.pixel_width}×{r.pixel_height}px)
                      </span>
                      <span className="mono" style={{ color: "var(--ink-muted)", fontSize: 10 }}>
                        {r.width_mm.toFixed(1)}×{r.height_mm.toFixed(1)}mm
                      </span>
                    </div>
                    {onUpdateRasterPipeline && (
                      <>
                        <div className="field">
                          <label>Dithering</label>
                          <select
                            className="compact-select"
                            value={r.pipeline.dither}
                            onChange={(ev) =>
                              onUpdateRasterPipeline({
                                id: r.id,
                                brightness: r.pipeline.brightness,
                                contrast: r.pipeline.contrast,
                                invert: r.pipeline.invert,
                                dither: ev.target.value as DitherAlgorithm,
                                dot_size_mm: r.pipeline.dot_size_mm,
                              })
                            }
                          >
                            <option value="FloydSteinberg">Floyd-Steinberg</option>
                            <option value="Atkinson">Atkinson (Alto Contraste)</option>
                            <option value="Threshold">Threshold (Binarização)</option>
                          </select>
                        </div>
                        <div className="field-grid">
                          <div className="field">
                            <label>Brilho ({r.pipeline.brightness.toFixed(2)})</label>
                            <input
                              type="range"
                              min={-0.5}
                              max={0.5}
                              step={0.05}
                              value={r.pipeline.brightness}
                              onChange={(ev) =>
                                onUpdateRasterPipeline({
                                  id: r.id,
                                  brightness: Number(ev.target.value),
                                  contrast: r.pipeline.contrast,
                                  invert: r.pipeline.invert,
                                  dither: r.pipeline.dither,
                                  dot_size_mm: r.pipeline.dot_size_mm,
                                })
                              }
                            />
                          </div>
                          <div className="field">
                            <label>Contraste ({r.pipeline.contrast.toFixed(2)})</label>
                            <input
                              type="range"
                              min={0.5}
                              max={2.5}
                              step={0.05}
                              value={r.pipeline.contrast}
                              onChange={(ev) =>
                                onUpdateRasterPipeline({
                                  id: r.id,
                                  brightness: r.pipeline.brightness,
                                  contrast: Number(ev.target.value),
                                  invert: r.pipeline.invert,
                                  dither: r.pipeline.dither,
                                  dot_size_mm: r.pipeline.dot_size_mm,
                                })
                              }
                            />
                          </div>
                        </div>
                        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
                          <label style={{ display: "inline-flex", alignItems: "center", gap: 5, fontSize: 11 }}>
                            <input
                              type="checkbox"
                              checked={r.pipeline.invert}
                              onChange={(ev) =>
                                onUpdateRasterPipeline({
                                  id: r.id,
                                  brightness: r.pipeline.brightness,
                                  contrast: r.pipeline.contrast,
                                  invert: ev.target.checked,
                                  dither: r.pipeline.dither,
                                  dot_size_mm: r.pipeline.dot_size_mm,
                                })
                              }
                            />
                            Inverter queima
                          </label>
                          <label style={{ display: "inline-flex", alignItems: "center", gap: 4, fontSize: 10 }}>
                            Ponto (mm):
                            <input
                              type="number"
                              className="prop-input mono"
                              style={{ width: 52, height: 22 }}
                              min={0.05}
                              max={1.0}
                              step={0.02}
                              value={r.pipeline.dot_size_mm}
                              onChange={(ev) =>
                                onUpdateRasterPipeline({
                                  id: r.id,
                                  brightness: r.pipeline.brightness,
                                  contrast: r.pipeline.contrast,
                                  invert: r.pipeline.invert,
                                  dither: r.pipeline.dither,
                                  dot_size_mm: Number(ev.target.value) || 0.1,
                                })
                              }
                            />
                          </label>
                        </div>
                      </>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {dockTab === "align" && (
        <div className="dock-section" style={{ flex: 1, minHeight: 0 }}>
          <div className="dock-header">
            <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <IconBeeHex size={13} />
              Alinhar, Distribuir &amp; Modelar
            </span>
            <button
              type="button"
              className="dock-collapse-btn"
              onClick={onToggleCollapse}
              title="Recolher painel (F9)"
            >
              »
            </button>
          </div>
          <div className="docker-scroll">
            <div className="docker-card">
              <div className="docker-title">Alinhar Objetos ({selectedIds.length} sel.)</div>
              <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: 4 }}>
                <button type="button" className="btn-secondary" disabled={selectedIds.length < 2} onClick={() => onAlign("left")}>Esq (L)</button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length < 2} onClick={() => onAlign("center_horizontal")}>Centro H</button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length < 2} onClick={() => onAlign("right")}>Dir (R)</button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length < 2} onClick={() => onAlign("top")}>Topo (T)</button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length < 2} onClick={() => onAlign("center_vertical")}>Centro V</button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length < 2} onClick={() => onAlign("bottom")}>Base (B)</button>
              </div>
              <button type="button" className="btn-secondary" disabled={selectedIds.length < 1} onClick={() => onAlign("center_on_bed")}>
                Centralizar na Mesa (P)
              </button>
            </div>

            <div className="docker-card">
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                <span className="docker-title">Distribuir</span>
                <label style={{ display: "flex", alignItems: "center", gap: 4, fontSize: 10 }}>
                  <input type="checkbox" checked={distToBed} onChange={(e) => setDistToBed(e.target.checked)} />
                  <span>Na Mesa</span>
                </label>
              </div>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 4 }}>
                <button type="button" className="btn-secondary" disabled={selectedIds.length < 2} onClick={() => onDistribute("centers_h", distToBed)}>
                  Centros H
                </button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length < 2} onClick={() => onDistribute("centers_v", distToBed)}>
                  Centros V
                </button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length < 2} onClick={() => onDistribute("spacing_h", distToBed)}>
                  Espaço H
                </button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length < 2} onClick={() => onDistribute("spacing_v", distToBed)}>
                  Espaço V
                </button>
              </div>
            </div>

            <div className="docker-card">
              <div className="docker-title">Modelagem Booleana &amp; Limite</div>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 4 }}>
                <button type="button" className="btn-secondary" disabled={selectedIds.length !== 2} onClick={() => onBoolean("weld")}>Soldar</button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length !== 2} onClick={() => onBoolean("trim")}>Aparar</button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length !== 2} onClick={() => onBoolean("intersect")}>Interseção</button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length !== 2} onClick={() => onBoolean("xor")}>XOR</button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length !== 2} onClick={() => onBoolean("front_minus_back")}>Frente - Verso</button>
                <button type="button" className="btn-secondary" disabled={selectedIds.length !== 2} onClick={() => onBoolean("back_minus_front")}>Verso - Frente</button>
              </div>
              <button type="button" className="btn-primary" disabled={selectedIds.length < 1} onClick={onAutoBoundary}>
                Gerar Limite Automático
              </button>
            </div>

            <div className="docker-card">
              <div className="docker-title">Produção em Lote</div>
              <button type="button" className="btn-secondary" disabled={selectedIds.length < 1} onClick={() => onOpenArrayModal("rect")}>
                Matriz Retangular / Circular...
              </button>
              <button type="button" className="btn-secondary" disabled={selectedIds.length < 1} onClick={() => onOpenArrayModal("offset")}>
                Contorno Múltiplo (Kerf)...
              </button>
            </div>
          </div>
        </div>
      )}

      {dockTab === "laser" && (
        <>
          {/* Upper: LaserSoft-style Layer Options table */}
          <div className="dock-section" style={{ flex: 1, minHeight: 0 }}>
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
      <div className="dock-section" style={{ flexShrink: 0 }}>
        <div className="dock-header">
          <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
            <IconBeeHex size={13} />
            Controle da Máquina
          </span>
          <span
            className="mono"
            style={{
              color:
                machineStatus?.state && machineStatus.state !== "disconnected"
                  ? "var(--state-ready)"
                  : probe
                    ? "var(--state-ready)"
                    : "var(--ink-muted)",
              fontSize: 10,
            }}
          >
            {machineStatus && machineStatus.state !== "disconnected"
              ? `${machineStatus.machine_key || "Online"} (${machineStatus.state})`
              : probe
                ? probe.machine_key || "Online"
                : "Modo Seguro"}
          </span>
        </div>

        <div className="machine-dock">
          <div className="dock-watermark" style={{ bottom: 6, right: 8 }}>
            <IconHoneycombCluster size={38} />
          </div>
          {(() => {
            const isOnline = Boolean(machineStatus && machineStatus.state !== "disconnected");
            const isPaused = machineStatus?.work_state?.toLowerCase().includes("pausad");
            const isSim = connTarget === "sim:offline";
            const connectReq = (): MachineConnectReq =>
              isSim
                ? { mode: "usb", usb_port: "COM5", timeout_ms: 400, simulate_offline: true }
                : connTarget.startsWith("udp:")
                  ? { mode: "udp", udp_ip: connTarget.slice(4), timeout_ms: 1200, simulate_offline: false }
                  : { mode: "usb", usb_port: connTarget, timeout_ms: 1200, simulate_offline: false };

            const ensureConnected = async (): Promise<boolean> => {
              if (isOnline) return true;
              if (!onConnectSafe) return false;
              try {
                await onConnectSafe(connectReq());
                return true;
              } catch {
                return false;
              }
            };

            const confirmAndRun = async (label: string, req: GuardedMachineActionReq) => {
              if (!onExecuteGuarded) return;
              if (!isOnline) {
                const okConn = await beeworksApi.confirmDialog(
                  "Controladora offline. Deseja conectar agora antes de executar?",
                );
                if (!okConn) return;
                await ensureConnected();
                return;
              }
              const confirmed = await beeworksApi.confirmDialog(
                `Confirmar ação física na controladora: ${label}?`,
              );
              if (confirmed) {
                try {
                  await onExecuteGuarded({ ...req, confirmed_by_operator: true });
                } catch {
                  // Erro já exibido por notify() em App.tsx
                }
              }
            };

            const triggerDownload = async (andStart = false) => {
              setDownloadMenuOpen(false);
              if (!onExecuteGuarded) return;
              if (!(await ensureConnected())) return;

              const cleanName = (jobDocName.trim() || "BEEWORK")
                .toUpperCase()
                .replace(/[^A-Z0-9_.-]+/g, "_")
                .slice(0, 32) || "BEEWORK";

              try {
                await onExecuteGuarded({
                  action: "download",
                  doc_name: cleanName,
                  confirmed_by_operator: true,
                });
              } catch {
                return;
              }

              if (andStart) {
                const startNow = await beeworksApi.confirmDialog(
                  `Arquivo '${cleanName}' enviado para a controladora. Iniciar corte agora?`,
                );
                if (startNow) {
                  try {
                    await onExecuteGuarded({
                      action: "start",
                      confirmed_by_operator: true,
                    });
                  } catch {
                    // Erro já exibido por notify() em App.tsx
                  }
                }
              }
            };

            return (
              <>
                <div className="machine-conn-row">
                  <button type="button" className="btn-secondary" onClick={onScanPorts} title="Buscar portas USB FTDI">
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
                    <option value="sim:offline">Simulador Offline (968869)</option>
                  </select>
                  <button
                    type="button"
                    className={`btn-secondary ${isOnline ? "active" : ""}`}
                    style={{ padding: "0 6px" }}
                    onClick={() => {
                      if (isOnline && onDisconnectSafe) {
                        onDisconnectSafe();
                      } else if (onConnectSafe) {
                        onConnectSafe(connectReq());
                      } else if (!isSim) {
                        if (connTarget.startsWith("udp:")) onProbeHardware("udp", connTarget.slice(4));
                        else onProbeHardware("usb", connTarget);
                      }
                    }}
                    title={isOnline ? "Desconectar sessão segura" : "Conectar em modo somente leitura"}
                  >
                    {isOnline ? "Off" : "On"}
                  </button>
                </div>

                {/* Linha principal estilo LaserSoft: Parâmetros + Split-Button Download */}
                <div className="machine-conn-row" style={{ marginBottom: 4 }}>
                  <span className="muted" style={{ fontSize: 10, whiteSpace: "nowrap" }}>Arquivo:</span>
                  <input
                    type="text"
                    className="input-box mono"
                    maxLength={32}
                    value={jobDocName}
                    onChange={(e) => setJobDocName(e.target.value)}
                    placeholder="BEEWORK"
                    title="Nome do trabalho salvo na memória interna da controladora (máx. 32 chars ASCII)"
                    style={{ flex: 1, height: 22, fontSize: 11, padding: "0 6px" }}
                  />
                </div>
                <div className="machine-btn-grid">
                  <button type="button" className="btn-secondary" onClick={onOpenMachineModal}>
                    Parâmetros
                  </button>
                  <div className="split-btn-wrap">
                    <button
                      type="button"
                      className="btn-primary split-btn-main"
                      onClick={() => void triggerDownload(false)}
                      title="Compilar PhSoft34 (origem canto sup. esq.) e enviar para a máquina"
                    >
                      ⬇ Download
                    </button>
                    <button
                      type="button"
                      className="btn-primary split-btn-arrow"
                      onClick={() => setDownloadMenuOpen((v) => !v)}
                      title="Opções de Download e Exportação .RD"
                    >
                      ▾
                    </button>
                    {downloadMenuOpen && (
                      <div className="split-btn-menu">
                        <button type="button" className="menu-item" onClick={() => void triggerDownload(false)}>
                          Enviar para Controladora (COM5/UDP)
                        </button>
                        <button type="button" className="menu-item" onClick={() => void triggerDownload(true)}>
                          Enviar e Iniciar Corte
                        </button>
                        <button
                          type="button"
                          className="menu-item"
                          onClick={() => {
                            setDownloadMenuOpen(false);
                            if (onSaveRdQuick) onSaveRdQuick();
                            else onCompilePhSoft();
                          }}
                        >
                          Salvar Arquivo de Máquina (.RD)
                        </button>
                        <button
                          type="button"
                          className="menu-item"
                          onClick={() => {
                            setDownloadMenuOpen(false);
                            onOpenMachineModal();
                          }}
                        >
                          Memória Interna &amp; Telemetria...
                        </button>
                      </div>
                    )}
                  </div>
                </div>

                {/* Execução: Iniciar | Pausar/Continuar | Parar */}
                <div className="machine-btn-grid3">
                  <button
                    type="button"
                    className="btn-secondary"
                    disabled={!isOnline}
                    title={isOnline ? "Iniciar corte após confirmação" : "Conecte a controladora primeiro"}
                    onClick={() => void confirmAndRun("Iniciar Execução do Trabalho", { action: "start", confirmed_by_operator: true })}
                  >
                    Iniciar
                  </button>
                  <button
                    type="button"
                    className="btn-secondary"
                    disabled={!isOnline}
                    onClick={() => void confirmAndRun(isPaused ? "Continuar Trabalho" : "Pausar Trabalho", { action: "pause", confirmed_by_operator: true })}
                  >
                    {isPaused ? "Continuar" : "Pausar"}
                  </button>
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={onSafeStop}
                    title="Parada imediata (sem bloqueio)"
                    style={{ borderColor: "#F59E0B", color: "#F59E0B" }}
                  >
                    Parar
                  </button>
                </div>

                {/* Enquadramento & Pulso: Run Box | Clip Box | Luz/Pulso */}
                <div className="machine-btn-grid3">
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => {
                      onFitBed();
                      if (isOnline && onExecuteGuarded) {
                        void beeworksApi
                          .confirmDialog("Executar RunBox (enquadramento físico) na máquina?")
                          .then((ok) => {
                            if (ok) {
                              void onExecuteGuarded({ action: "run_box", confirmed_by_operator: true });
                            }
                          });
                      }
                    }}
                    title="Enquadrar na tela e (se conectada) executar Run Box na máquina"
                  >
                    Run Box
                  </button>
                  <button
                    type="button"
                    className="btn-secondary"
                    disabled={!isOnline}
                    onClick={() => void confirmAndRun("Executar Clip Box", { action: "clip_box", confirmed_by_operator: true })}
                    title="Recortar contorno da área de trabalho"
                  >
                    Clip Box
                  </button>
                  <button
                    type="button"
                    className="btn-secondary"
                    disabled={!isOnline}
                    onClick={() => void confirmAndRun("Disparar Pulso Teste (15% / 80ms)", { action: "pulse", confirmed_by_operator: true })}
                    title="Pulso momentâneo para alinhamento óptico"
                  >
                    Luz / Pulso
                  </button>
                </div>

                {/* Origem de Corte + Simulador / Defeitos */}
                <div className="machine-btn-grid">
                  <button type="button" className="btn-secondary" onClick={onRunCam}>
                    Simular CAM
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

                {onChangeOriginMode && (
                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6, fontSize: 10 }}>
                    <span style={{ color: "var(--ink-muted)" }}>Origem Corte:</span>
                    <select
                      className="compact-select mono"
                      style={{ height: 22, flex: 1, fontSize: 10 }}
                      value={originMode}
                      onChange={(e) => onChangeOriginMode(e.target.value as JobOriginMode)}
                      title="Ponto zero relativo enviado no Download para a máquina"
                    >
                      <option value="top_left_of_job">Sup. Esq. Objeto (Padrão)</option>
                      <option value="top_right_of_job">Sup. Dir. Objeto</option>
                      <option value="center_of_job">Centro Objeto</option>
                      <option value="bottom_left_of_job">Inf. Esq. Objeto</option>
                      <option value="bottom_right_of_job">Inf. Dir. Objeto</option>
                      <option value="absolute_bed">Absoluto Mesa (0,0)</option>
                    </select>
                  </div>
                )}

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

                <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", fontSize: 10 }}>
                  <span style={{ color: "var(--ink-muted)" }}>Passo Jog:</span>
                  <div style={{ display: "flex", gap: 3 }}>
                    {[1, 5, 10, 50].map((s) => (
                      <button
                        key={s}
                        type="button"
                        className={`btn-secondary mono ${jogStepMm === s ? "active" : ""}`}
                        style={{ height: 20, padding: "0 6px", fontSize: 10 }}
                        onClick={() => setJogStepMm(s)}
                      >
                        {s}mm
                      </button>
                    ))}
                  </div>
                </div>

                <div className="jog-panel">
                  <div
                    className="jog-xy"
                    title={isOnline ? `Jog ${jogStepMm}mm com confirmação` : "Conecte a controladora para mover"}
                  >
                    <div />
                    <button type="button" className="jog-btn" disabled={!isOnline} onClick={() => confirmAndRun(`Eixo Y +${jogStepMm}mm`, { action: "jog", axis: "Y", delta_mm: jogStepMm, confirmed_by_operator: true })}>Y+</button>
                    <div />
                    <button type="button" className="jog-btn" disabled={!isOnline} onClick={() => confirmAndRun(`Eixo X -${jogStepMm}mm`, { action: "jog", axis: "X", delta_mm: -jogStepMm, confirmed_by_operator: true })}>X-</button>
                    <button type="button" className="jog-btn" disabled={!isOnline} onClick={() => confirmAndRun("Ir para Origem (Datum)", { action: "datum", confirmed_by_operator: true })}>Origem</button>
                    <button type="button" className="jog-btn" disabled={!isOnline} onClick={() => confirmAndRun(`Eixo X +${jogStepMm}mm`, { action: "jog", axis: "X", delta_mm: jogStepMm, confirmed_by_operator: true })}>X+</button>
                    <div />
                    <button type="button" className="jog-btn" disabled={!isOnline} onClick={() => confirmAndRun(`Eixo Y -${jogStepMm}mm`, { action: "jog", axis: "Y", delta_mm: -jogStepMm, confirmed_by_operator: true })}>Y-</button>
                    <div />
                  </div>
                  <div className="jog-z" title={isOnline ? "Datum com confirmação" : "Eixo Z indisponível offline"}>
                    <button type="button" className="jog-btn" disabled>Z+</button>
                    <button type="button" className="jog-btn" disabled={!isOnline} onClick={() => confirmAndRun("Executar Datum (X=0, Y=0)", { action: "datum", confirmed_by_operator: true })}>Datum</button>
                    <button type="button" className="jog-btn" disabled>Z-</button>
                  </div>
                </div>

                <button type="button" className="safety-strip" onClick={onSafeStop}>
                  Parada de Segurança (Esc)
                </button>
              </>
            );
          })()}
        </div>
      </div>
        </>
      )}
    </aside>
  );
}

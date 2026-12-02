import { useCallback, useEffect, useState } from "react";
import { beeworksApi, isTauriRuntime } from "./bridge/api";
import { CamInspector } from "./components/CamInspector";
import { HardwarePanel } from "./components/HardwarePanel";
import { LayerInspector } from "./components/LayerInspector";
import { PaletteBar } from "./components/PaletteBar";
import { SplashOverlay } from "./components/SplashOverlay";
import { Toolbar } from "./components/Toolbar";
import { TopBar } from "./components/TopBar";
import { VectorCanvas } from "./components/VectorCanvas";
import type {
  AlignOp,
  BooleanOp,
  CamRunReq,
  CompiledSummaryDto,
  HardwareProbeDto,
  LayerParams,
  Point2,
  PulseCalibrationDto,
  RotaryCalibrationDto,
  SerialPortDto,
  ToolKind,
  WorkspaceSnapshot,
} from "./types/beeworks";

type InspectorTab = "layers" | "cam" | "hardware";

export function App() {
  const [showSplash, setShowSplash] = useState(true);
  const [snap, setSnap] = useState<WorkspaceSnapshot | null>(null);
  const [selectedIds, setSelectedIds] = useState<number[]>([]);
  const [activeTool, setActiveTool] = useState<ToolKind>("select");
  const [activePen, setActivePen] = useState(0);
  const [selectedLayerId, setSelectedLayerId] = useState(0);
  const [activeTab, setActiveTab] = useState<InspectorTab>("layers");

  const [cursorMm, setCursorMm] = useState<Point2>({ x: 0, y: 0 });
  const [zoomPct, setZoomPct] = useState(65);
  const [fitTrigger, setFitTrigger] = useState(0);

  const [camConfig, setCamConfig] = useState<CamRunReq>({
    inside_first: true,
    algorithm: "TwoOpt",
    auto_start_point: true,
    lead_kind: "Line",
    lead_in_mm: 2.0,
    lead_out_mm: 1.5,
    kerf_mm: 0.2,
    hourly_rate: 120,
    material_cost_m2: 45,
  });
  const [compiled, setCompiled] = useState<CompiledSummaryDto | null>(null);
  const [simPlaying, setSimPlaying] = useState(false);
  const [simProgress, setSimProgress] = useState(100);

  const [ports, setPorts] = useState<SerialPortDto[]>([]);
  const [probe, setProbe] = useState<HardwareProbeDto | null>(null);
  const [pulseRes, setPulseRes] = useState<PulseCalibrationDto | null>(null);
  const [rotaryRes, setRotaryRes] = useState<RotaryCalibrationDto | null>(null);

  const [toast, setToast] = useState<{ msg: string; alert?: boolean } | null>(null);

  const notify = useCallback((msg: string, alert = false) => {
    setToast({ msg, alert });
  }, []);

  useEffect(() => {
    if (!toast) return;
    const t = window.setTimeout(() => setToast(null), 3200);
    return () => window.clearTimeout(t);
  }, [toast]);

  useEffect(() => {
    beeworksApi
      .getWorkspace()
      .then((ws) => {
        setSnap(ws);
        if (ws.layers.length > 0) setSelectedLayerId(ws.layers[0].id);
      })
      .catch((e) => notify(String(e), true));
  }, [notify]);

  useEffect(() => {
    if (!simPlaying) return;
    const timer = window.setInterval(() => {
      setSimProgress((prev) => {
        if (prev >= 100) {
          setSimPlaying(false);
          return 100;
        }
        return Math.min(100, prev + 2);
      });
    }, 60);
    return () => window.clearInterval(timer);
  }, [simPlaying]);

  const applySnap = useCallback((ws: WorkspaceSnapshot) => {
    setSnap(ws);
    const valid = new Set(ws.entities.map((e) => e.id));
    setSelectedIds((prev) => prev.filter((id) => valid.has(id)));
  }, []);

  const handleAlign = useCallback(
    (op: AlignOp) => {
      if (selectedIds.length === 0) return;
      beeworksApi
        .alignSelection(selectedIds, op)
        .then(applySnap)
        .catch((e) => notify(String(e), true));
    },
    [applySnap, notify, selectedIds]
  );

  const handleUndo = useCallback(() => {
    beeworksApi.undo().then(applySnap).catch((e) => notify(String(e), true));
  }, [applySnap, notify]);

  const handleRedo = useCallback(() => {
    beeworksApi.redo().then(applySnap).catch((e) => notify(String(e), true));
  }, [applySnap, notify]);

  const handleDelete = useCallback(() => {
    if (selectedIds.length === 0) return;
    beeworksApi
      .deleteEntities(selectedIds)
      .then((ws) => {
        applySnap(ws);
        setSelectedIds([]);
      })
      .catch((e) => notify(String(e), true));
  }, [applySnap, notify, selectedIds]);

  // Corel-style keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "SELECT" || target.tagName === "TEXTAREA")) {
        return;
      }

      if (e.ctrlKey && e.key.toLowerCase() === "z") {
        e.preventDefault();
        handleUndo();
        return;
      }
      if (e.ctrlKey && (e.key.toLowerCase() === "y" || (e.shiftKey && e.key.toLowerCase() === "z"))) {
        e.preventDefault();
        handleRedo();
        return;
      }
      if (e.key === "Delete" || e.key === "Backspace") {
        e.preventDefault();
        handleDelete();
        return;
      }
      if (e.key === "F4") {
        e.preventDefault();
        setFitTrigger((n) => n + 1);
        return;
      }
      if (e.key === "Escape") {
        setActiveTool("select");
        setSimPlaying(false);
        setSelectedIds([]);
        return;
      }

      const k = e.key.toLowerCase();
      if (selectedIds.length >= 1 && k === "p") {
        e.preventDefault();
        handleAlign("center_on_bed");
        return;
      }
      if (selectedIds.length >= 2) {
        const map: Record<string, AlignOp> = {
          l: "left",
          r: "right",
          t: "top",
          b: "bottom",
          c: "center_horizontal",
          e: "center_vertical",
        };
        if (map[k]) {
          e.preventDefault();
          handleAlign(map[k]);
          return;
        }
      }

      if (k === "v") setActiveTool("select");
      if (k === "r") setActiveTool("rect");
      if (k === "e") setActiveTool("ellipse");
      if (k === "y") setActiveTool("polygon");
      if (k === "l") setActiveTool("line");
      if (k === "s") {
        setActiveTool("simulate");
        setActiveTab("cam");
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleAlign, handleDelete, handleRedo, handleUndo, selectedIds.length]);

  const handleImportFile = (file: File) => {
    const reader = new FileReader();
    reader.onload = () => {
      const buf = reader.result as ArrayBuffer;
      const bytes = new Uint8Array(buf);
      let bin = "";
      for (let i = 0; i < bytes.length; i++) {
        bin += String.fromCharCode(bytes[i]);
      }
      const b64 = btoa(bin);
      beeworksApi
        .importBytes({
          filename: file.name,
          content_base64: b64,
          center_on_bed: true,
          merge_tol_mm: 0.05,
          dedup_tol_mm: 0.01,
        })
        .then((ws) => {
          applySnap(ws);
          setFitTrigger((n) => n + 1);
          notify(`Importado: ${file.name} (${ws.entities.length} entidades)`);
        })
        .catch((err) => notify(String(err), true));
    };
    reader.readAsArrayBuffer(file);
  };

  const handleRunCam = () => {
    beeworksApi
      .runCamPlan(camConfig)
      .then((ws) => {
        applySnap(ws);
        setCompiled(null);
        setActiveTab("cam");
        setActiveTool("simulate");
        setSimProgress(100);
        notify("Trajetória CAM calculada com sucesso.");
      })
      .catch((e) => notify(String(e), true));
  };

  const handleSaveLayerParams = (layerId: number, params: LayerParams) => {
    beeworksApi
      .updateLayerParams(layerId, params)
      .then((ws) => {
        applySnap(ws);
        notify("Parâmetros da camada aplicados.");
      })
      .catch((e) => notify(String(e), true));
  };

  if (!snap) {
    return (
      <div className="app-shell" style={{ placeItems: "center", color: "var(--ink-secondary)" }}>
        Carregando workspace BeeWorks...
      </div>
    );
  }

  return (
    <div className="app-shell">
      {showSplash && <SplashOverlay onDismiss={() => setShowSplash(false)} />}

      <TopBar
        docName={snap.doc_name}
        bedW={snap.bed_width_mm}
        bedH={snap.bed_height_mm}
        selectedCount={selectedIds.length}
        canUndo={snap.can_undo}
        canRedo={snap.can_redo}
        hardwareStatus={probe ? `Conectada: ${probe.machine_key || probe.endpoint_label}` : "Controladora Offline (Seguro)"}
        hardwareConnected={Boolean(probe)}
        onNewDoc={() => {
          beeworksApi
            .newDocument("Novo Corte", 1300, 900)
            .then((ws) => {
              applySnap(ws);
              setSelectedIds([]);
              setCompiled(null);
              notify("Novo documento 1300×900 mm criado.");
            })
            .catch((e) => notify(String(e), true));
        }}
        onImportFile={handleImportFile}
        onUndo={handleUndo}
        onRedo={handleRedo}
        onAlign={handleAlign}
        onBoolean={(op: BooleanOp) => {
          if (selectedIds.length !== 2) return;
          beeworksApi
            .booleanSelection(selectedIds[0], selectedIds[1], op)
            .then((ws) => {
              applySnap(ws);
              notify(`Operação booleana ${op.toUpperCase()} aplicada.`);
            })
            .catch((e) => notify(String(e), true));
        }}
        onOffset={(deltaMm: number) => {
          if (selectedIds.length === 0) return;
          beeworksApi
            .offsetSelection(selectedIds, deltaMm)
            .then((ws) => {
              applySnap(ws);
              notify(`Offset ${deltaMm > 0 ? "+" : ""}${deltaMm.toFixed(2)} mm aplicado.`);
            })
            .catch((e) => notify(String(e), true));
        }}
        onDelete={handleDelete}
        onFitBed={() => setFitTrigger((n) => n + 1)}
      />

      <main className="workbench">
        <Toolbar
          activeTool={activeTool}
          onSelectTool={(t) => {
            setActiveTool(t);
            if (t === "simulate") setActiveTab("cam");
          }}
        />

        <VectorCanvas
          bedWidthMm={snap.bed_width_mm}
          bedHeightMm={snap.bed_height_mm}
          entities={snap.entities}
          selectedIds={selectedIds}
          activeTool={activeTool}
          camPlan={snap.cam_plan}
          simProgress={simProgress}
          fitTrigger={fitTrigger}
          onSelectIds={setSelectedIds}
          onMoveSelection={(dx, dy) => {
            beeworksApi
              .transformSelection({ ids: selectedIds, dx, dy })
              .then(applySnap)
              .catch((e) => notify(String(e), true));
          }}
          onCreateRect={(x, y, width, height) => {
            beeworksApi
              .addRectangle({ x, y, width, height, corner_radius_mm: 0, pen_index: activePen })
              .then((ws) => {
                applySnap(ws);
                setActiveTool("select");
              })
              .catch((e) => notify(String(e), true));
          }}
          onCreateEllipse={(cx, cy, rx, ry) => {
            beeworksApi
              .addEllipse({ cx, cy, rx, ry, pen_index: activePen })
              .then((ws) => {
                applySnap(ws);
                setActiveTool("select");
              })
              .catch((e) => notify(String(e), true));
          }}
          onCreatePolygon={(cx, cy, radius) => {
            beeworksApi
              .addPolygon({ cx, cy, radius, sides: 6, pen_index: activePen })
              .then((ws) => {
                applySnap(ws);
                setActiveTool("select");
              })
              .catch((e) => notify(String(e), true));
          }}
          onCreateLine={(x1, y1, x2, y2) => {
            beeworksApi
              .addLine({ x1, y1, x2, y2, pen_index: activePen })
              .then((ws) => {
                applySnap(ws);
                setActiveTool("select");
              })
              .catch((e) => notify(String(e), true));
          }}
          onCursorMoveMm={setCursorMm}
          onZoomPctChange={setZoomPct}
        />

        <aside className="inspector">
          <div className="inspector-tabs">
            <button
              type="button"
              className={`tab-btn ${activeTab === "layers" ? "active" : ""}`}
              onClick={() => setActiveTab("layers")}
            >
              Camadas
            </button>
            <button
              type="button"
              className={`tab-btn ${activeTab === "cam" ? "active" : ""}`}
              onClick={() => setActiveTab("cam")}
            >
              CAM
            </button>
            <button
              type="button"
              className={`tab-btn ${activeTab === "hardware" ? "active" : ""}`}
              onClick={() => setActiveTab("hardware")}
            >
              Hardware
            </button>
          </div>

          <div className="inspector-body">
            {activeTab === "layers" && (
              <LayerInspector
                layers={snap.layers}
                selectedLayerId={selectedLayerId}
                layerErrors={snap.layer_errors}
                onSelectLayer={setSelectedLayerId}
                onSaveLayerParams={handleSaveLayerParams}
              />
            )}

            {activeTab === "cam" && (
              <CamInspector
                config={camConfig}
                plan={snap.cam_plan}
                compiled={compiled}
                simPlaying={simPlaying}
                simProgress={simProgress}
                onChangeConfig={setCamConfig}
                onRunCam={handleRunCam}
                onAutoFix={() => {
                  beeworksApi
                    .autoFixGeometry()
                    .then(([removed, ws]) => {
                      applySnap(ws);
                      notify(`${removed} defeito(s) removido(s) automaticamente.`);
                    })
                    .catch((e) => notify(String(e), true));
                }}
                onCompilePhSoft={() => {
                  beeworksApi
                    .compileCurrentJob()
                    .then((res) => {
                      setCompiled(res);
                      notify(`Job PhSoft34 compilado (${res.raw_bytes_len} bytes).`);
                    })
                    .catch((e) => notify(String(e), true));
                }}
                onToggleSimPlay={() => {
                  if (!simPlaying && simProgress >= 100) setSimProgress(0);
                  setSimPlaying((p) => !p);
                }}
                onChangeSimProgress={(pct) => {
                  setSimPlaying(false);
                  setSimProgress(pct);
                }}
              />
            )}

            {activeTab === "hardware" && (
              <HardwarePanel
                ports={ports}
                probe={probe}
                pulseResult={pulseRes}
                rotaryResult={rotaryRes}
                onScanPorts={() => {
                  beeworksApi
                    .scanSerialPorts()
                    .then((list) => {
                      setPorts(list);
                      notify(`${list.length} porta(s) COM encontrada(s).`);
                    })
                    .catch((e) => notify(String(e), true));
                }}
                onProbeHardware={(mode, target) => {
                  beeworksApi
                    .probeHardware({
                      mode,
                      usb_port: mode === "usb" ? target : undefined,
                      udp_ip: mode === "udp" ? target : undefined,
                      timeout_ms: 500,
                    })
                    .then((res) => {
                      setProbe(res);
                      notify(`Leitura concluída: ${res.endpoint_label}`);
                    })
                    .catch((e) => notify(String(e), true));
                }}
                onCalcPulse={(current_um, expected_mm, measured_mm) => {
                  beeworksApi
                    .calcPulse({ current_um, expected_mm, measured_mm })
                    .then(setPulseRes)
                    .catch((e) => notify(String(e), true));
                }}
                onCalcRotary={(microsteps, driven_teeth, motor_teeth, diameter_mm) => {
                  beeworksApi
                    .calcRotary({ microsteps, driven_teeth, motor_teeth, diameter_mm })
                    .then(setRotaryRes)
                    .catch((e) => notify(String(e), true));
                }}
                onResetSafeMode={() => {
                  setSimPlaying(false);
                  setActiveTool("select");
                  notify("Parada de Segurança acionada: simulação interrompida.");
                }}
              />
            )}
          </div>
        </aside>
      </main>

      <PaletteBar
        palette={snap.palette}
        activePen={activePen}
        cursorMm={cursorMm}
        zoomPct={zoomPct}
        selectedCount={selectedIds.length}
        isTauri={isTauriRuntime()}
        onPickPen={(pen) => {
          setActivePen(pen);
          setSelectedLayerId(pen);
          if (selectedIds.length > 0) {
            beeworksApi
              .assignLayer(selectedIds, pen)
              .then(applySnap)
              .catch((e) => notify(String(e), true));
          }
        }}
      />

      {toast && (
        <div className={`toast ${toast.alert ? "alert" : ""}`} role="status">
          {toast.msg}
        </div>
      )}
    </div>
  );
}
export default App;

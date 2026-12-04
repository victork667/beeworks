import { useCallback, useEffect, useRef, useState } from "react";
import { beeworksApi } from "./bridge/api";
import { ArrayModal } from "./components/ArrayModal";
import { DocumentTabs } from "./components/DocumentTabs";
import { ExportFormatOptionsModal } from "./components/ExportFormatOptionsModal";
import { LayerEditModal } from "./components/LayerEditModal";
import { MachineModal } from "./components/MachineModal";
import { MenuBar } from "./components/MenuBar";
import { PropertyBar } from "./components/PropertyBar";
import { RightDock } from "./components/RightDock";
import { SketchVariablesModal } from "./components/SketchVariablesModal";
import { SplashOverlay } from "./components/SplashOverlay";
import { StandardBar } from "./components/StandardBar";
import { StatusBar } from "./components/StatusBar";
import { Toolbar } from "./components/Toolbar";
import { VectorCanvas } from "./components/VectorCanvas";
import { VerticalPalette } from "./components/VerticalPalette";
import { WelcomeView } from "./components/WelcomeView";
import type {
  AlignOp,
  Anchor9,
  BooleanOp,
  CamRunReq,
  CommonShapeKind,
  CompiledSummaryDto,
  DistributeOp,
  EllipseMode,
  EntityNodesDto,
  ExportFormat,
  GuardedMachineActionReq,
  GuideLine,
  HardwareProbeDto,
  InternalDocDto,
  JobOriginMode,
  Layer,
  LayerParams,
  LoadedProjectDto,
  MachineBackupDto,
  MachineStatusDto,
  Point2,
  PulseCalibrationDto,
  QuickConstraintOp,
  RecentFileEntry,
  RotaryCalibrationDto,
  SelectedNodeRef,
  SerialPortDto,
  SnapSettings,
  ToolKind,
  UnitMode,
  WorkspaceSnapshot,
} from "./types/beeworks";

export function App() {
  const [showSplash, setShowSplash] = useState(true);
  const [snap, setSnap] = useState<WorkspaceSnapshot | null>(null);
  const [selectedIds, setSelectedIds] = useState<number[]>([]);
  const [activeTool, setActiveTool] = useState<ToolKind>("select");
  const [activePen, setActivePen] = useState(0);
  const [selectedLayerId, setSelectedLayerId] = useState(0);

  // Node Editing (F10)
  const [entityNodes, setEntityNodes] = useState<EntityNodesDto | null>(null);
  const [selectedNodeRef, setSelectedNodeRef] = useState<SelectedNodeRef | null>(null);
  const [selectedSegment, setSelectedSegment] = useState<{
    entityId: number;
    subpathIdx: number;
    segIdx: number;
  } | null>(null);

  // Tool creation presets
  const [polySides, setPolySides] = useState(5);
  const [polyIsStar, setPolyIsStar] = useState(false);
  const [polyInnerRatio, setPolyInnerRatio] = useState(0.45);
  const [ellipseMode, setEllipseMode] = useState<EllipseMode>("Full");
  const [ellipseStartDeg, setEllipseStartDeg] = useState(0);
  const [ellipseEndDeg, setEllipseEndDeg] = useState(270);
  const [textDraft, setTextDraft] = useState("BEEWORKS");
  const [textFont, setTextFont] = useState("Arial");
  const [textHeightMm, setTextHeightMm] = useState(24);
  const [textTrackingPct, setTextTrackingPct] = useState(4);
  const [systemFonts, setSystemFonts] = useState<string[]>([]);
  const [spiralTurns, setSpiralTurns] = useState(4);
  const [spiralLog, setSpiralLog] = useState(false);
  const [commonShapeKind, setCommonShapeKind] = useState<CommonShapeKind>("arrow");
  const [gridCols, setGridCols] = useState(4);
  const [gridRows, setGridRows] = useState(3);
  const [impactRays, setImpactRays] = useState(24);
  const [impactInnerPct, setImpactInnerPct] = useState(30);

  const [unitMode, setUnitMode] = useState<UnitMode>("mm");
  const [nudgeMm, setNudgeMm] = useState(1.0);
  const [dupDxMm, setDupDxMm] = useState(10.0);
  const [dupDyMm, setDupDyMm] = useState(10.0);
  const [gridStepMm, setGridStepMm] = useState(50);

  const [anchor9, setAnchor9] = useState<Anchor9>("center");
  const [keepAspect, setKeepAspect] = useState(true);
  const [showRulers, setShowRulers] = useState(true);
  const [showGrid, setShowGrid] = useState(true);
  const [showGuides, setShowGuides] = useState(true);
  const [guides, setGuides] = useState<GuideLine[]>([]);
  const [snapSettings, setSnapSettings] = useState<SnapSettings>({
    enabled: true,
    nodes: true,
    centers: true,
    midpoints: true,
    edges: true,
    grid: true,
    guides: true,
    origin: true,
  });

  const [cursorMm, setCursorMm] = useState<Point2>({ x: 0, y: 0 });
  const [zoomPct, setZoomPct] = useState(65);
  const [fitTrigger, setFitTrigger] = useState(0);
  const [zoomPresetTrigger, setZoomPresetTrigger] = useState<{ scalePct: number; seq: number } | null>(null);
  const [zoomSelectionTrigger, setZoomSelectionTrigger] = useState(0);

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
    origin_mode: "top_left_of_job",
  });
  const [compiled, setCompiled] = useState<CompiledSummaryDto | null>(null);
  const [simPlaying, setSimPlaying] = useState(false);
  const [simProgress, setSimProgress] = useState(100);
  const [simSpeed, setSimSpeed] = useState(1);

  const [ports, setPorts] = useState<SerialPortDto[]>([]);
  const [probe, setProbe] = useState<HardwareProbeDto | null>(null);
  const [machineStatus, setMachineStatus] = useState<MachineStatusDto>({
    state: "disconnected",
    endpoint: null,
    mode: null,
    machine_key: null,
    head_x_mm: null,
    head_y_mm: null,
    bed_x_mm: null,
    bed_y_mm: null,
    work_state: "Offline",
    last_error: null,
    wire_log: [],
  });
  const [machineBackups, setMachineBackups] = useState<MachineBackupDto[]>([]);
  const [internalDocs, setInternalDocs] = useState<InternalDocDto[]>([]);
  const [pulseRes, setPulseRes] = useState<PulseCalibrationDto | null>(null);
  const [rotaryRes, setRotaryRes] = useState<RotaryCalibrationDto | null>(null);

  const [editingLayer, setEditingLayer] = useState<Layer | null>(null);
  const [showMachineModal, setShowMachineModal] = useState(false);
  const [showShortcutsModal, setShowShortcutsModal] = useState(false);
  const [exportDialogState, setExportDialogState] = useState<{
    targetPath: string | null;
    format: ExportFormat;
  } | null>(null);
  const [showSketchModal, setShowSketchModal] = useState(false);
  const [arrayModalTab, setArrayModalTab] = useState<"rect" | "circular" | "offset" | null>(null);
  const [snapMenuOpen, setSnapMenuOpen] = useState(false);
  const [quickNudgeOpen, setQuickNudgeOpen] = useState(false);
  const [bezierDraftActive, setBezierDraftActive] = useState(false);
  const [focusCanvasTrigger, setFocusCanvasTrigger] = useState(0);
  const [rightDockCollapsed, setRightDockCollapsed] = useState(false);
  const [showDimensions, setShowDimensions] = useState(true);
  const [dimensionBusy, setDimensionBusy] = useState(false);
  const [showWelcome, setShowWelcome] = useState(true);
  const [recentFiles, setRecentFiles] = useState<RecentFileEntry[]>([]);

  const [toast, setToast] = useState<{ msg: string; alert?: boolean } | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const bwFileInputRef = useRef<HTMLInputElement | null>(null);

  const refreshRecentFiles = useCallback(() => {
    beeworksApi.listRecentFiles().then(setRecentFiles).catch(() => {});
  }, []);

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
    beeworksApi.listSystemFonts().then(setSystemFonts).catch(() => {});
    refreshRecentFiles();
  }, [notify, refreshRecentFiles]);

  const refreshNodes = useCallback((ids: number[], tool: ToolKind) => {
    if (tool === "shape" && ids.length === 1) {
      beeworksApi
        .getEntityNodes(ids[0])
        .then(setEntityNodes)
        .catch(() => setEntityNodes(null));
    } else {
      setEntityNodes(null);
      setSelectedNodeRef(null);
      setSelectedSegment(null);
    }
  }, []);

  useEffect(() => {
    refreshNodes(selectedIds, activeTool);
  }, [selectedIds, activeTool, refreshNodes, snap]);

  useEffect(() => {
    if (!simPlaying) return;
    const timer = window.setInterval(() => {
      setSimProgress((prev) => {
        if (prev >= 100) {
          setSimPlaying(false);
          return 100;
        }
        return Math.min(100, prev + 2 * simSpeed);
      });
    }, 55);
    return () => window.clearInterval(timer);
  }, [simPlaying, simSpeed]);

  const applySnap = useCallback((ws: WorkspaceSnapshot) => {
    setSnap(ws);
    const valid = new Set(ws.entities.map((e) => e.id));
    setSelectedIds((prev) => prev.filter((id) => valid.has(id)));
  }, []);

  const handleAlign = useCallback(
    (op: AlignOp) => {
      if (selectedIds.length === 0) return;
      beeworksApi.alignSelection(selectedIds, op).then(applySnap).catch((e) => notify(String(e), true));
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
    if (activeTool === "shape" && selectedNodeRef && entityNodes) {
      const eid = entityNodes.entity_id;
      beeworksApi
        .commitNodeEdit(eid, {
          op: "delete_node",
          subpath_idx: selectedNodeRef.subpathIdx,
          node_idx: selectedNodeRef.nodeIdx,
        })
        .then((ws) => {
          applySnap(ws);
          setSelectedNodeRef(null);
          beeworksApi.getEntityNodes(eid).then(setEntityNodes).catch(() => {});
        })
        .catch((e) => notify(String(e), true));
      return;
    }
    if (selectedIds.length === 0) return;
    beeworksApi
      .deleteEntities(selectedIds)
      .then((ws) => {
        applySnap(ws);
        setSelectedIds([]);
      })
      .catch((e) => notify(String(e), true));
  }, [activeTool, applySnap, entityNodes, notify, selectedIds, selectedNodeRef]);

  const handleCopy = useCallback(() => {
    if (selectedIds.length === 0) return;
    beeworksApi
      .copySelection(selectedIds)
      .then((ws) => {
        applySnap(ws);
        notify("Seleção copiada.");
      })
      .catch((e) => notify(String(e), true));
  }, [applySnap, notify, selectedIds]);

  const handlePaste = useCallback(() => {
    beeworksApi
      .pasteClipboard(dupDxMm, dupDyMm)
      .then(applySnap)
      .catch((e) => notify(String(e), true));
  }, [applySnap, dupDxMm, dupDyMm, notify]);

  const handleDuplicate = useCallback(
    (dx = dupDxMm, dy = dupDyMm) => {
      if (selectedIds.length === 0) return;
      beeworksApi
        .duplicateSelection(selectedIds, dx, dy)
        .then(applySnap)
        .catch((e) => notify(String(e), true));
    },
    [applySnap, dupDxMm, dupDyMm, notify, selectedIds]
  );

  const handleRunCam = useCallback(() => {
    beeworksApi
      .runCamPlan(camConfig)
      .then((ws) => {
        applySnap(ws);
        setCompiled(null);
        setActiveTool("simulate");
        setSimProgress(0);
        setSimPlaying(true);
        notify("Simulação CAM calculada.");
      })
      .catch((e) => notify(String(e), true));
  }, [applySnap, camConfig, notify]);

  const handleSelectTool = useCallback(
    (tool: ToolKind) => {
      if (tool === "simulate") {
        handleRunCam();
        return;
      }
      setActiveTool(tool);
    },
    [handleRunCam]
  );

  const handleToggleConstruction = useCallback(() => {
    if (selectedIds.length === 0) return;
    beeworksApi
      .toggleConstruction(selectedIds)
      .then((ws) => {
        applySnap(ws);
        notify("Geometria de construção alternada.");
      })
      .catch((e) => notify(String(e), true));
  }, [applySnap, notify, selectedIds]);

  const handleExportSvg = useCallback(
    async (defaultExt: ExportFormat = "eps") => {
      if (beeworksApi.isDesktopNative()) {
        try {
          const safeStem = (snap?.doc_name ?? "projeto_beeworks")
            .replace(/[\\/:*?"<>|]/g, "_")
            .trim();
          const filters = [
            { name: "EPS - PostScript Encapsulado (*.eps)", extensions: ["eps"] },
            { name: "AI - Adobe Illustrator (*.ai)", extensions: ["ai"] },
            { name: "SVG - Vetor Escalável (*.svg)", extensions: ["svg"] },
            { name: "DXF - AutoCAD / LaserCAD (*.dxf)", extensions: ["dxf"] },
            { name: "PLT - HPGL Plotter (*.plt)", extensions: ["plt"] },
            { name: "PDF - Documento Vetorial (*.pdf)", extensions: ["pdf"] },
            { name: "PNG - Imagem Raster (*.png)", extensions: ["png"] },
            { name: "JPEG - Imagem Raster (*.jpg)", extensions: ["jpg", "jpeg"] },
            { name: "BMP - Bitmap (*.bmp)", extensions: ["bmp"] },
            { name: "WEBP - Imagem Raster (*.webp)", extensions: ["webp"] },
            { name: "RD - Controladora Ruida / PhSoft34 (*.rd)", extensions: ["rd"] },
          ];
          filters.sort((a, b) =>
            a.extensions.includes(defaultExt) === b.extensions.includes(defaultExt)
              ? 0
              : a.extensions.includes(defaultExt)
              ? -1
              : 1
          );
          const picked = await beeworksApi.pickSaveFileDialog({
            title: "Exportar Documento",
            defaultPath: `${safeStem || "projeto_beeworks"}.${defaultExt}`,
            filters,
          });
          if (!picked) return;
          const rawExt = picked.split(".").pop()?.toLowerCase() ?? defaultExt;
          const normalizedExt: ExportFormat =
            rawExt === "jpeg"
              ? "jpg"
              : rawExt === "ps"
              ? "eps"
              : ([
                  "svg",
                  "dxf",
                  "plt",
                  "pdf",
                  "eps",
                  "ai",
                  "png",
                  "jpg",
                  "bmp",
                  "webp",
                  "rd",
                ].includes(rawExt)
                  ? (rawExt as ExportFormat)
                  : defaultExt);
          setExportDialogState({ targetPath: picked, format: normalizedExt });
        } catch (e) {
          notify(String(e), true);
        }
        return;
      }
      setExportDialogState({ targetPath: null, format: defaultExt });
    },
    [notify, snap]
  );

  const handleImportClick = useCallback(async () => {
    if (beeworksApi.isDesktopNative()) {
      try {
        const picked = await beeworksApi.pickOpenFileDialog({
          title: "Importar Vetor ou Imagem (Multi-Formato)",
          filters: [
            {
              name: "Todos os Suportados (PWJ, SVG, DXF, PLT, PDF, AI, EPS, CDR, Imagens)",
              extensions: [
                "pwj",
                "pwjx",
                "svg",
                "dxf",
                "plt",
                "hpgl",
                "pdf",
                "ai",
                "eps",
                "ps",
                "cdr",
                "png",
                "jpg",
                "jpeg",
                "bmp",
                "tif",
                "tiff",
                "webp",
              ],
            },
            { name: "Projetos LaserSoft (.pwj / .pwjx)", extensions: ["pwj", "pwjx"] },
            { name: "Vetores CAD (DXF, PLT, SVG, EPS, AI, PDF, CDR)", extensions: ["dxf", "plt", "hpgl", "svg", "eps", "ps", "ai", "pdf", "cdr"] },
            { name: "Imagens Raster (PNG, JPG, BMP, TIFF, WEBP)", extensions: ["png", "jpg", "jpeg", "bmp", "tif", "tiff", "webp"] },
          ],
        });
        if (!picked) return;
        const ws = await beeworksApi.importFileDoc(picked, true);
        applySnap(ws);
        setShowWelcome(false);
        setFitTrigger((n) => n + 1);
        notify(`Importado com sucesso: ${picked.split(/[\\/]/).pop() ?? picked}`);
      } catch (e) {
        notify(String(e), true);
      }
      return;
    }
    fileInputRef.current?.click();
  }, [applySnap, notify]);

  const applyLoadedProjectDto = useCallback(
    (loaded: LoadedProjectDto, label?: string) => {
      applySnap(loaded.snapshot);
      setGuides(loaded.guides ?? []);
      if (loaded.unit_mode === "mm" || loaded.unit_mode === "cm") {
        setUnitMode(loaded.unit_mode);
      }
      if (Number.isFinite(loaded.grid_step_mm) && loaded.grid_step_mm > 0) {
        setGridStepMm(loaded.grid_step_mm);
      }
      if (Number.isFinite(loaded.nudge_mm) && loaded.nudge_mm > 0) {
        setNudgeMm(loaded.nudge_mm);
      }
      if (loaded.cam_config) {
        setCamConfig((prev) => ({ ...prev, ...(loaded.cam_config as Partial<CamRunReq>) }));
      }
      setSelectedIds([]);
      setShowWelcome(false);
      setFitTrigger((n) => n + 1);
      refreshRecentFiles();
      notify(`Projeto aberto: ${label ?? loaded.snapshot.doc_name}`);
    },
    [applySnap, notify, refreshRecentFiles]
  );

  const handleSaveBw = useCallback(
    async (forceSaveAs = false): Promise<boolean> => {
      try {
        if (beeworksApi.isDesktopNative()) {
          let targetPath = !forceSaveAs ? snap?.doc_file_path ?? null : null;
          if (!targetPath) {
            const safeStem = (snap?.doc_name ?? "projeto_beeworks")
              .replace(/[\\/:*?"<>|]/g, "_")
              .trim();
            targetPath = await beeworksApi.pickSaveFileDialog({
              title: forceSaveAs ? "Salvar Projeto BeeWorks Como" : "Salvar Projeto BeeWorks",
              defaultPath: `${safeStem || "projeto_beeworks"}.bw`,
              filters: [{ name: "Projeto BeeWorks (*.bw)", extensions: ["bw"] }],
            });
            if (!targetPath) return false;
          }
          const nextSnap = await beeworksApi.saveProjectBwToPath({
            path: targetPath,
            guides,
            unit_mode: unitMode,
            grid_step_mm: gridStepMm,
            nudge_mm: nudgeMm,
            cam_config: camConfig as unknown as Record<string, unknown>,
          });
          applySnap(nextSnap);
          refreshRecentFiles();
          notify(`Projeto salvo em: ${nextSnap.doc_file_path ?? targetPath}`);
          return true;
        }

        const exported = await beeworksApi.saveProjectBw({
          guides,
          unit_mode: unitMode,
          grid_step_mm: gridStepMm,
          nudge_mm: nudgeMm,
          cam_config: camConfig as unknown as Record<string, unknown>,
        });
        const bin = atob(exported.content_base64);
        const bytes = new Uint8Array(bin.length);
        for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
        const blob = new Blob([bytes], { type: exported.mime });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = exported.filename;
        document.body.appendChild(a);
        a.click();
        document.body.removeChild(a);
        URL.revokeObjectURL(url);
        notify(`Projeto salvo: ${exported.filename}`);
        return true;
      } catch (e) {
        notify(String(e), true);
        return false;
      }
    },
    [applySnap, camConfig, gridStepMm, guides, notify, nudgeMm, refreshRecentFiles, snap, unitMode]
  );

  const handleOpenBw = useCallback(async () => {
    if (beeworksApi.isDesktopNative()) {
      try {
        const picked = await beeworksApi.pickOpenFileDialog({
          title: "Abrir Projeto BeeWorks (.bw)",
          filters: [{ name: "Projeto BeeWorks (*.bw)", extensions: ["bw"] }],
        });
        if (!picked) return;
        const loaded = await beeworksApi.loadProjectBwFromPath(picked);
        applyLoadedProjectDto(loaded);
      } catch (e) {
        notify(String(e), true);
      }
      return;
    }
    bwFileInputRef.current?.click();
  }, [applyLoadedProjectDto, notify]);

  const handleOpenRecentPath = useCallback(
    async (path: string) => {
      try {
        const loaded = await beeworksApi.loadProjectBwFromPath(path);
        applyLoadedProjectDto(loaded);
      } catch (e) {
        notify(String(e), true);
      }
    },
    [applyLoadedProjectDto, notify]
  );

  const handleCloseTabSafe = useCallback(
    async (tabId: number) => {
      const targetTab = snap?.tabs.find((t) => t.id === tabId);
      if (targetTab?.dirty) {
        const confirmed = await beeworksApi.confirmDialog(
          `O documento "${targetTab.name}" possui alterações não salvas. Deseja fechar mesmo assim?`,
          "Alterações não salvas"
        );
        if (!confirmed) return;
      }
      beeworksApi
        .closeTab(tabId)
        .then(applySnap)
        .catch((e) => notify(String(e), true));
    },
    [applySnap, notify, snap]
  );

  const handleLoadBwFile = useCallback(
    (file: File) => {
      const reader = new FileReader();
      reader.onload = () => {
        const bytes = new Uint8Array(reader.result as ArrayBuffer);
        let bin = "";
        for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
        beeworksApi
          .loadProjectBw(btoa(bin), file.name)
          .then((loaded) => {
            applyLoadedProjectDto(loaded, file.name);
          })
          .catch((err) => notify(String(err), true));
      };
      reader.readAsArrayBuffer(file);
    },
    [applyLoadedProjectDto, notify]
  );

  const commitNodeMove = useCallback(
    (entityId: number, subpathIdx: number, nodeIdx: number, dx: number, dy: number) => {
      setEntityNodes((prev) => {
        if (!prev || prev.entity_id !== entityId) return prev;
        return {
          ...prev,
          corner_radii: null,
          subpaths: prev.subpaths.map((sp, spI) =>
            spI !== subpathIdx
              ? sp
              : {
                  ...sp,
                  nodes: sp.nodes.map((n, nI) =>
                    nI !== nodeIdx
                      ? n
                      : {
                          ...n,
                          pos: { x: n.pos.x + dx, y: n.pos.y + dy },
                          handle_in: n.handle_in ? { x: n.handle_in.x + dx, y: n.handle_in.y + dy } : null,
                          handle_out: n.handle_out ? { x: n.handle_out.x + dx, y: n.handle_out.y + dy } : null,
                        }
                  ),
                }
          ),
        };
      });
      beeworksApi
        .commitNodeEdit(entityId, { op: "move_node", subpath_idx: subpathIdx, node_idx: nodeIdx, dx, dy })
        .then((ws) => {
          applySnap(ws);
          beeworksApi.getEntityNodes(entityId).then(setEntityNodes).catch(() => {});
        })
        .catch((e) => {
          beeworksApi.getEntityNodes(entityId).then(setEntityNodes).catch(() => {});
          notify(String(e), true);
        });
    },
    [applySnap, notify]
  );

  const commitHandleMove = useCallback(
    (entityId: number, subpathIdx: number, nodeIdx: number, isOut: boolean, newPos: Point2) => {
      setEntityNodes((prev) => {
        if (!prev || prev.entity_id !== entityId) return prev;
        return {
          ...prev,
          corner_radii: null,
          subpaths: prev.subpaths.map((sp, spI) =>
            spI !== subpathIdx
              ? sp
              : {
                  ...sp,
                  nodes: sp.nodes.map((n, nI) =>
                    nI !== nodeIdx
                      ? n
                      : {
                          ...n,
                          handle_out: isOut ? newPos : n.handle_out,
                          handle_in: !isOut ? newPos : n.handle_in,
                        }
                  ),
                }
          ),
        };
      });
      beeworksApi
        .commitNodeEdit(entityId, { op: "move_handle", subpath_idx: subpathIdx, node_idx: nodeIdx, is_out: isOut, new_pos: newPos })
        .then((ws) => {
          applySnap(ws);
          beeworksApi.getEntityNodes(entityId).then(setEntityNodes).catch(() => {});
        })
        .catch((e) => {
          beeworksApi.getEntityNodes(entityId).then(setEntityNodes).catch(() => {});
          notify(String(e), true);
        });
    },
    [applySnap, notify]
  );

  const commitSegmentHandles = useCallback(
    (entityId: number, subpathIdx: number, segIdx: number, handleOut: Point2, handleIn: Point2) => {
      setEntityNodes((prev) => {
        if (!prev || prev.entity_id !== entityId) return prev;
        return {
          ...prev,
          corner_radii: null,
          subpaths: prev.subpaths.map((sp, spI) => {
            if (spI !== subpathIdx || sp.nodes.length < 2) return sp;
            const n = sp.nodes.length;
            const nextIdx = (segIdx + 1) % n;
            return {
              ...sp,
              nodes: sp.nodes.map((node, i) => {
                if (i === segIdx) return { ...node, handle_out: handleOut };
                if (i === nextIdx) return { ...node, handle_in: handleIn };
                return node;
              }),
            };
          }),
        };
      });
      beeworksApi
        .commitNodeEdit(entityId, {
          op: "set_segment_handles",
          subpath_idx: subpathIdx,
          seg_idx: segIdx,
          handle_out: handleOut,
          handle_in: handleIn,
        })
        .then((ws) => {
          applySnap(ws);
          beeworksApi.getEntityNodes(entityId).then(setEntityNodes).catch(() => {});
        })
        .catch((e) => {
          beeworksApi.getEntityNodes(entityId).then(setEntityNodes).catch(() => {});
          notify(String(e), true);
        });
    },
    [applySnap, notify]
  );

  const commitNudgeMove = useCallback(
    (
      stepMm: number,
      arrowKey: "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown",
      shiftKey: boolean,
      ctrlKey: boolean
    ) => {
      const mult = shiftKey ? 5 : ctrlKey ? 0.25 : 1;
      const step = stepMm * mult;
      const dx = arrowKey === "ArrowLeft" ? -step : arrowKey === "ArrowRight" ? step : 0;
      const dy = arrowKey === "ArrowUp" ? -step : arrowKey === "ArrowDown" ? step : 0;
      if (activeTool === "shape" && selectedNodeRef) {
        commitNodeMove(selectedNodeRef.entityId, selectedNodeRef.subpathIdx, selectedNodeRef.nodeIdx, dx, dy);
        return;
      }
      if (selectedIds.length >= 1) {
        beeworksApi.transformSelection({ ids: selectedIds, dx, dy }).then(applySnap).catch((e) => notify(String(e), true));
      }
    },
    [activeTool, applySnap, commitNodeMove, notify, selectedIds, selectedNodeRef]
  );

  // CorelDRAW keyboard shortcuts (Capture phase so F5/F6/F7/F10 and single-key tool shortcuts always work)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const isTextInput = Boolean(
        target &&
          (target.tagName === "INPUT" ||
            target.tagName === "SELECT" ||
            target.tagName === "TEXTAREA" ||
            target.isContentEditable)
      );
      const isFreeTextTyping = Boolean(
        target &&
          (target.tagName === "TEXTAREA" ||
            (target.tagName === "INPUT" && (target as HTMLInputElement).type === "text") ||
            target.isContentEditable)
      );
      const modalActive = Boolean(
        editingLayer || showMachineModal || showShortcutsModal || exportDialogState || showSketchModal || arrayModalTab
      );

      if (quickNudgeOpen) {
        if (e.key === "Escape") {
          e.preventDefault();
          e.stopPropagation();
          setQuickNudgeOpen(false);
          setFocusCanvasTrigger((n) => n + 1);
        }
        return;
      }

      // Function keys (allow switching tools even from numeric inputs/buttons/selects, blocking WebView reload/caret/menu)
      if (!isFreeTextTyping && !modalActive) {
        const keyOrCode = (k: string) => e.key === k || e.code === k;
        if (keyOrCode("F1")) {
          e.preventDefault();
          e.stopPropagation();
          setShowShortcutsModal((s) => !s);
          return;
        }
        if (keyOrCode("F4")) {
          e.preventDefault();
          e.stopPropagation();
          target?.blur?.();
          setFitTrigger((n) => n + 1);
          setFocusCanvasTrigger((n) => n + 1);
          return;
        }
        if (keyOrCode("F9")) {
          e.preventDefault();
          e.stopPropagation();
          setRightDockCollapsed((v) => !v);
          return;
        }
        if (e.shiftKey && keyOrCode("F2")) {
          e.preventDefault();
          e.stopPropagation();
          target?.blur?.();
          setZoomSelectionTrigger((n) => n + 1);
          setFocusCanvasTrigger((n) => n + 1);
          return;
        }
        const fnToolMap: Array<[string, ToolKind]> = [
          ["F5", "freehand"],
          ["F6", "rect"],
          ["F7", "ellipse"],
          ["F8", "text"],
          ["F10", "shape"],
        ];
        for (const [fnKey, tool] of fnToolMap) {
          if (keyOrCode(fnKey)) {
            e.preventDefault();
            e.stopPropagation();
            target?.blur?.();
            setActiveTool(tool);
            setFocusCanvasTrigger((n) => n + 1);
            return;
          }
        }
      }

      if (e.key === "Escape") {
        if (activeTool === "dimension" && dimensionBusy) {
          return;
        }
        setActiveTool("select");
        setSimPlaying(false);
        setEditingLayer(null);
        setShowMachineModal(false);
        setShowShortcutsModal(false);
        setExportDialogState(null);
        setShowSketchModal(false);
        setArrayModalTab(null);
        setSnapMenuOpen(false);
        setQuickNudgeOpen(false);
        setFocusCanvasTrigger((n) => n + 1);
        return;
      }

      if (isTextInput || modalActive) {
        return;
      }

      // Enter opens the quick Corel-style Nudge distance field (unless finishing an active Bezier draft)
      if (e.key === "Enter" || e.code === "NumpadEnter") {
        if (activeTool === "bezier" && bezierDraftActive) {
          return;
        }
        e.preventDefault();
        e.stopPropagation();
        setQuickNudgeOpen(true);
        return;
      }

      const lower = e.key.toLowerCase();
      if (e.ctrlKey && lower === "z") {
        e.preventDefault();
        handleUndo();
        return;
      }
      if (e.ctrlKey && (lower === "y" || (e.shiftKey && lower === "z"))) {
        e.preventDefault();
        handleRedo();
        return;
      }
      if (e.ctrlKey && lower === "c") {
        e.preventDefault();
        handleCopy();
        return;
      }
      if (e.ctrlKey && lower === "v") {
        e.preventDefault();
        handlePaste();
        return;
      }
      if (e.ctrlKey && lower === "d") {
        e.preventDefault();
        handleDuplicate();
        return;
      }
      if (e.ctrlKey && lower === "n") {
        e.preventDefault();
        beeworksApi.createTab({}).then((ws) => {
          applySnap(ws);
          setShowWelcome(false);
        });
        return;
      }
      if (e.ctrlKey && lower === "o") {
        e.preventDefault();
        void handleOpenBw();
        return;
      }
      if (e.ctrlKey && lower === "s") {
        e.preventDefault();
        void handleSaveBw(e.shiftKey);
        return;
      }
      if (e.ctrlKey && lower === "i") {
        e.preventDefault();
        void handleImportClick();
        return;
      }
      if (e.ctrlKey && lower === "e") {
        e.preventDefault();
        void handleExportSvg();
        return;
      }
      if (e.ctrlKey && lower === "a" && snap) {
        e.preventDefault();
        setSelectedIds(snap.entities.filter((en) => en.visible).map((en) => en.id));
        return;
      }
      if (e.ctrlKey && lower === "g" && selectedIds.length >= 2) {
        e.preventDefault();
        beeworksApi.groupSelection(selectedIds).then(applySnap).catch((err) => notify(String(err), true));
        return;
      }
      if (e.ctrlKey && lower === "u" && selectedIds.length >= 1) {
        e.preventDefault();
        beeworksApi.ungroupSelection(selectedIds).then(applySnap);
        return;
      }
      if (e.ctrlKey && lower === "l" && selectedIds.length >= 2) {
        e.preventDefault();
        beeworksApi.combineSelection(selectedIds).then(applySnap).catch((err) => notify(String(err), true));
        return;
      }
      if (e.ctrlKey && lower === "k" && selectedIds.length === 1) {
        e.preventDefault();
        beeworksApi.breakApartSelection(selectedIds[0]).then(applySnap).catch((err) => notify(String(err), true));
        return;
      }
      if (e.ctrlKey && lower === "q" && selectedIds.length >= 1) {
        e.preventDefault();
        beeworksApi.convertToCurves(selectedIds).then(applySnap);
        return;
      }

      if (e.key === "+" || e.code === "NumpadAdd") {
        if (selectedIds.length >= 1) {
          e.preventDefault();
          handleDuplicate(0, 0);
        }
        return;
      }

      if (e.key === "Delete" || e.key === "Backspace") {
        e.preventDefault();
        handleDelete();
        return;
      }

      if (e.key === "ArrowLeft" || e.key === "ArrowRight" || e.key === "ArrowUp" || e.key === "ArrowDown") {
        if ((activeTool === "shape" && selectedNodeRef) || selectedIds.length >= 1) {
          e.preventDefault();
          commitNudgeMove(nudgeMm, e.key, e.shiftKey, e.ctrlKey);
        }
        return;
      }

      if (e.ctrlKey || e.altKey || e.metaKey) return;

      if (selectedIds.length >= 1 && lower === "p") {
        e.preventDefault();
        handleAlign("center_on_bed");
        return;
      }
      if (selectedIds.length >= 2) {
        const alignMap: Record<string, AlignOp> = {
          l: "left",
          r: "right",
          t: "top",
          b: "bottom",
          c: "center_horizontal",
          e: "center_vertical",
        };
        if (alignMap[lower]) {
          e.preventDefault();
          handleAlign(alignMap[lower]);
          return;
        }
      }

      const singleToolKeys: Record<string, ToolKind> = {
        v: "select",
        n: "shape",
        z: "zoom",
        h: "pan",
        b: "bezier",
        f: "freehand",
        l: "line",
        r: "rect",
        o: "ellipse",
        e: "ellipse",
        y: "polygon",
        a: "spiral",
        g: "graph_paper",
        t: "text",
        d: "dimension",
        m: "measure",
      };
      if (singleToolKeys[lower]) {
        e.preventDefault();
        setActiveTool(singleToolKeys[lower]);
        setFocusCanvasTrigger((n) => n + 1);
        return;
      }
      if (lower === "u") {
        e.preventDefault();
        setSnapMenuOpen((o) => !o);
        return;
      }
      if (lower === "x" && selectedIds.length >= 1) {
        e.preventDefault();
        handleToggleConstruction();
        return;
      }
      if (lower === "s") {
        e.preventDefault();
        handleSelectTool("simulate");
      }
    };

    window.addEventListener("keydown", onKeyDown, { capture: true });
    return () => window.removeEventListener("keydown", onKeyDown, { capture: true });
  }, [
    activeTool,
    applySnap,
    bezierDraftActive,
    commitNudgeMove,
    dimensionBusy,
    editingLayer,
    handleAlign,
    handleCopy,
    handleDelete,
    handleDuplicate,
    handleExportSvg,
    handleImportClick,
    handleOpenBw,
    handlePaste,
    handleRedo,
    handleRunCam,
    handleSaveBw,
    handleSelectTool,
    handleToggleConstruction,
    handleUndo,
    notify,
    nudgeMm,
    quickNudgeOpen,
    selectedIds,
    selectedNodeRef,
    exportDialogState,
    showMachineModal,
    showShortcutsModal,
    showSketchModal,
    arrayModalTab,
    snap,
  ]);

  const handleImportFile = (file: File) => {
    if (file.name.toLowerCase().endsWith(".bw")) {
      handleLoadBwFile(file);
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      const bytes = new Uint8Array(reader.result as ArrayBuffer);
      let bin = "";
      for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
      beeworksApi
        .importBytes({
          filename: file.name,
          content_base64: btoa(bin),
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

  if (!snap) {
    return (
      <div className="desktop-shell" style={{ placeItems: "center" }}>
        Inicializando BeeWorks Desktop...
      </div>
    );
  }

  const activeNodeObj =
    selectedNodeRef && entityNodes && selectedNodeRef.entityId === entityNodes.entity_id
      ? entityNodes.subpaths[selectedNodeRef.subpathIdx]?.nodes[selectedNodeRef.nodeIdx] ?? null
      : null;

  return (
    <div className="desktop-shell">
      {showSplash && <SplashOverlay onDismiss={() => setShowSplash(false)} />}

      <input
        ref={fileInputRef}
        type="file"
        accept=".bw,.pwj,.pwjx,.svg,.dxf,.plt,.hpgl,.pdf,.ai,.eps,.ps,.cdr,.png,.jpg,.jpeg,.bmp,.tif,.tiff,.webp"
        style={{ display: "none" }}
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) handleImportFile(file);
          e.target.value = "";
        }}
      />
      <input
        ref={bwFileInputRef}
        type="file"
        accept=".bw,application/json"
        style={{ display: "none" }}
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) handleLoadBwFile(file);
          e.target.value = "";
        }}
      />

      <MenuBar
        selectedCount={selectedIds.length}
        canUndo={snap.can_undo}
        canRedo={snap.can_redo}
        hasClipboard={snap.has_clipboard}
        hasGuides={guides.length > 0}
        docName={snap.doc_name}
        rightDockCollapsed={rightDockCollapsed}
        showDimensions={showDimensions}
        onNewTab={() =>
          beeworksApi.createTab({}).then((ws) => {
            applySnap(ws);
            setShowWelcome(false);
          })
        }
        onOpenWelcome={() => {
          refreshRecentFiles();
          setShowWelcome(true);
        }}
        onOpenBw={() => void handleOpenBw()}
        onSaveBw={() => void handleSaveBw(false)}
        onSaveBwAs={() => void handleSaveBw(true)}
        onImportClick={() => void handleImportClick()}
        onExportSvg={() => void handleExportSvg()}
        onToggleRightDock={() => setRightDockCollapsed((v) => !v)}
        onToggleDimensions={() => setShowDimensions((v) => !v)}
        onUndo={handleUndo}
        onRedo={handleRedo}
        onCopy={handleCopy}
        onPaste={handlePaste}
        onDuplicate={() => handleDuplicate()}
        onDelete={handleDelete}
        onSelectAll={() => setSelectedIds(snap.entities.filter((e) => e.visible).map((e) => e.id))}
        onToggleRulers={() => setShowRulers((v) => !v)}
        onToggleGrid={() => setShowGrid((v) => !v)}
        onToggleGuides={() => setShowGuides((v) => !v)}
        onClearGuides={() => setGuides([])}
        onFitBed={() => setFitTrigger((n) => n + 1)}
        onZoomSelection={() => setZoomSelectionTrigger((n) => n + 1)}
        onAlign={handleAlign}
        onBoolean={(op: BooleanOp) => {
          if (selectedIds.length === 2) {
            beeworksApi.booleanSelection(selectedIds[0], selectedIds[1], op).then(applySnap).catch((e) => notify(String(e), true));
          }
        }}
        onAutoBoundary={() => {
          if (selectedIds.length >= 1) {
            beeworksApi
              .autoBoundarySelection(selectedIds)
              .then((ws) => {
                applySnap(ws);
                notify("Limite automático gerado.");
              })
              .catch((e) => notify(String(e), true));
          }
        }}
        onOpenArrayModal={(tab) => setArrayModalTab(tab)}
        onGroup={() => beeworksApi.groupSelection(selectedIds).then(applySnap).catch((e) => notify(String(e), true))}
        onUngroup={() => beeworksApi.ungroupSelection(selectedIds).then(applySnap)}
        onCombine={() => beeworksApi.combineSelection(selectedIds).then(applySnap).catch((e) => notify(String(e), true))}
        onBreakApart={() => beeworksApi.breakApartSelection(selectedIds[0]).then(applySnap).catch((e) => notify(String(e), true))}
        onConvertToCurves={() => beeworksApi.convertToCurves(selectedIds).then(applySnap)}
        onMirror={(h) => beeworksApi.mirrorSelection(selectedIds, h).then(applySnap).catch((e) => notify(String(e), true))}
        onOffset={(d) => beeworksApi.offsetSelection(selectedIds, d).then(applySnap).catch((e) => notify(String(e), true))}
        onRunCam={handleRunCam}
        onAutoFix={() => {
          beeworksApi.autoFixGeometry().then(([n, ws]) => { applySnap(ws); notify(`${n} defeito(s) removido(s).`); });
        }}
        onCompilePhSoft={() => {
          beeworksApi.compileCurrentJob().then((c) => { setCompiled(c); notify(`PhSoft34: ${c.raw_bytes_len} B (${c.packet_count} pcts)`); }).catch((e) => notify(String(e), true));
        }}
        onOpenMachineModal={() => setShowMachineModal(true)}
        onShowShortcuts={() => setShowShortcutsModal(true)}
        onToggleConstruction={handleToggleConstruction}
        onOpenSketchModal={() => setShowSketchModal(true)}
        onSelectDimensionTool={() => setActiveTool("dimension")}
      />

      <StandardBar
        canUndo={snap.can_undo}
        canRedo={snap.can_redo}
        selectedCount={selectedIds.length}
        hasClipboard={snap.has_clipboard}
        zoomPct={zoomPct}
        showRulers={showRulers}
        showGrid={showGrid}
        showGuides={showGuides}
        showDimensions={showDimensions}
        snap={snapSettings}
        snapOpen={snapMenuOpen}
        onToggleSnapMenu={() => setSnapMenuOpen((o) => !o)}
        onCloseSnapMenu={() => setSnapMenuOpen(false)}
        onNewTab={() =>
          beeworksApi.createTab({}).then((ws) => {
            applySnap(ws);
            setShowWelcome(false);
          })
        }
        onOpenBw={() => void handleOpenBw()}
        onSaveBw={() => void handleSaveBw(false)}
        onImportClick={() => void handleImportClick()}
        onExportSvg={() => void handleExportSvg()}
        onUndo={handleUndo}
        onRedo={handleRedo}
        onCopy={handleCopy}
        onPaste={handlePaste}
        onDuplicate={() => handleDuplicate()}
        onZoomPreset={(pct) => setZoomPresetTrigger((prev) => ({ scalePct: pct, seq: (prev?.seq ?? 0) + 1 }))}
        onFitBed={() => setFitTrigger((n) => n + 1)}
        onZoomSelection={() => setZoomSelectionTrigger((n) => n + 1)}
        onToggleRulers={() => setShowRulers((v) => !v)}
        onToggleGrid={() => setShowGrid((v) => !v)}
        onToggleGuides={() => setShowGuides((v) => !v)}
        onToggleDimensions={() => setShowDimensions((v) => !v)}
        onChangeSnap={setSnapSettings}
      />

      <PropertyBar
        activeTool={activeTool}
        bedWidthMm={snap.bed_width_mm}
        bedHeightMm={snap.bed_height_mm}
        unitMode={unitMode}
        nudgeMm={nudgeMm}
        dupDxMm={dupDxMm}
        dupDyMm={dupDyMm}
        gridStepMm={gridStepMm}
        entities={snap.entities}
        selectedIds={selectedIds}
        anchor9={anchor9}
        keepAspect={keepAspect}
        selectedNode={activeNodeObj}
        hasSelectedSegment={Boolean(selectedSegment)}
        polySides={polySides}
        polyIsStar={polyIsStar}
        polyInnerRatio={polyInnerRatio}
        ellipseMode={ellipseMode}
        ellipseStartDeg={ellipseStartDeg}
        ellipseEndDeg={ellipseEndDeg}
        textDraft={textDraft}
        textFont={textFont}
        textHeightMm={textHeightMm}
        textTrackingPct={textTrackingPct}
        systemFonts={systemFonts}
        spiralTurns={spiralTurns}
        spiralLog={spiralLog}
        commonShapeKind={commonShapeKind}
        gridCols={gridCols}
        gridRows={gridRows}
        impactRays={impactRays}
        impactInnerPct={impactInnerPct}
        onChangePolyOpts={(s, st, ir) => { setPolySides(s); setPolyIsStar(st); setPolyInnerRatio(ir); }}
        onChangeEllipseOpts={(m, sd, ed) => { setEllipseMode(m); setEllipseStartDeg(sd); setEllipseEndDeg(ed); }}
        onChangeTextOpts={(tx, fn, h, tr) => { setTextDraft(tx); setTextFont(fn); setTextHeightMm(h); setTextTrackingPct(tr); }}
        onChangeSpiralOpts={(t, lg) => { setSpiralTurns(t); setSpiralLog(lg); }}
        onChangeCommonShapeKind={setCommonShapeKind}
        onChangeGridOpts={(c, r) => { setGridCols(c); setGridRows(r); }}
        onChangeImpactOpts={(ry, ip) => { setImpactRays(ry); setImpactInnerPct(ip); }}
        onInsertTextAtCenter={() => {
          beeworksApi
            .addVectorText({
              text: textDraft,
              font_family: textFont,
              height_mm: textHeightMm,
              x: snap.bed_width_mm * 0.4,
              y: snap.bed_height_mm * 0.45,
              tracking_pct: textTrackingPct,
              pen_index: activePen,
            })
            .then((ws) => { applySnap(ws); setActiveTool("select"); notify("Texto convertido em curvas."); })
            .catch((e) => notify(String(e), true));
        }}
        onNodeAction={(action) => {
          const eid = selectedNodeRef?.entityId ?? selectedSegment?.entityId ?? entityNodes?.entity_id;
          if (!eid) return;
          const spIdx = selectedNodeRef?.subpathIdx ?? selectedSegment?.subpathIdx ?? 0;
          const nIdx = selectedNodeRef?.nodeIdx ?? 0;
          const finishNodeOp = (ws: WorkspaceSnapshot, msg?: string) => {
            applySnap(ws);
            beeworksApi.getEntityNodes(eid).then(setEntityNodes).catch(() => {});
            if (msg) notify(msg);
          };
          if (action.kind === "type") {
            beeworksApi.commitNodeEdit(eid, { op: "set_node_type", subpath_idx: spIdx, node_idx: nIdx, node_type: action.nodeType }).then((ws) => finishNodeOp(ws)).catch((e) => notify(String(e), true));
          } else if (action.kind === "to_line" && selectedSegment) {
            beeworksApi.commitNodeEdit(eid, { op: "segment_to_line", subpath_idx: selectedSegment.subpathIdx, seg_idx: selectedSegment.segIdx }).then((ws) => finishNodeOp(ws)).catch((e) => notify(String(e), true));
          } else if (action.kind === "to_curve" && selectedSegment) {
            beeworksApi.commitNodeEdit(eid, { op: "segment_to_curve", subpath_idx: selectedSegment.subpathIdx, seg_idx: selectedSegment.segIdx }).then((ws) => finishNodeOp(ws)).catch((e) => notify(String(e), true));
          } else if (action.kind === "add_node" && selectedSegment) {
            beeworksApi.commitNodeEdit(eid, { op: "insert_node", subpath_idx: selectedSegment.subpathIdx, seg_idx: selectedSegment.segIdx, t: 0.5 }).then((ws) => finishNodeOp(ws)).catch((e) => notify(String(e), true));
          } else if (action.kind === "del_node") {
            beeworksApi.commitNodeEdit(eid, { op: "delete_node", subpath_idx: spIdx, node_idx: nIdx }).then((ws) => { finishNodeOp(ws); setSelectedNodeRef(null); }).catch((e) => notify(String(e), true));
          } else if (action.kind === "close") {
            beeworksApi.nodeTopologyOp(eid, spIdx, nIdx, "join_ends").then((ws) => finishNodeOp(ws)).catch((e) => notify(String(e), true));
          } else if (action.kind === "break") {
            beeworksApi.nodeTopologyOp(eid, spIdx, nIdx, "break_at_node").then((ws) => finishNodeOp(ws)).catch((e) => notify(String(e), true));
          } else if (action.kind === "reverse") {
            beeworksApi.nodeTopologyOp(eid, spIdx, nIdx, "reverse").then((ws) => finishNodeOp(ws)).catch((e) => notify(String(e), true));
          } else if (action.kind === "set_start") {
            beeworksApi.nodeTopologyOp(eid, spIdx, nIdx, "set_start_node").then((ws) => finishNodeOp(ws, "Ponto inicial de corte atualizado.")).catch((e) => notify(String(e), true));
          }
        }}
        onChangeAnchor9={setAnchor9}
        onToggleKeepAspect={() => setKeepAspect((k) => !k)}
        onSetBedSize={(w, h) => beeworksApi.setBedSize({ width_mm: w, height_mm: h }).then(applySnap).catch((e) => notify(String(e), true))}
        onChangeUnitMode={setUnitMode}
        onChangeNudgeMm={setNudgeMm}
        onChangeDupOffset={(dx, dy) => { setDupDxMm(dx); setDupDyMm(dy); }}
        onChangeGridStepMm={setGridStepMm}
        onSetBounds={(x_mm, y_mm, width_mm, height_mm) => {
          beeworksApi
            .setSelectionBounds({ ids: selectedIds, anchor: anchor9, x_mm, y_mm, width_mm, height_mm, keep_aspect: keepAspect })
            .then(applySnap)
            .catch((e) => notify(String(e), true));
        }}
        onRotateDeg={(deg) => {
          beeworksApi.transformSelection({ ids: selectedIds, dx: 0, dy: 0, rotate_deg: deg }).then(applySnap).catch((e) => notify(String(e), true));
        }}
        onMirror={(h) => beeworksApi.mirrorSelection(selectedIds, h).then(applySnap).catch((e) => notify(String(e), true))}
        onCornerRadius4={(radii) => beeworksApi.applyCornerRadii4(selectedIds, radii).then(applySnap).catch((e) => notify(String(e), true))}
        onGroup={() => beeworksApi.groupSelection(selectedIds).then(applySnap).catch((e) => notify(String(e), true))}
        onUngroup={() => beeworksApi.ungroupSelection(selectedIds).then(applySnap)}
        onCombine={() => beeworksApi.combineSelection(selectedIds).then(applySnap).catch((e) => notify(String(e), true))}
        onBreakApart={() => beeworksApi.breakApartSelection(selectedIds[0]).then(applySnap).catch((e) => notify(String(e), true))}
        onConvertToCurves={() => beeworksApi.convertToCurves(selectedIds).then(applySnap)}
        onAlign={handleAlign}
        onBoolean={(op) => beeworksApi.booleanSelection(selectedIds[0], selectedIds[1], op).then(applySnap).catch((e) => notify(String(e), true))}
        onOffset={(d) => beeworksApi.offsetSelection(selectedIds, d).then(applySnap).catch((e) => notify(String(e), true))}
        sketch={snap.sketch}
        sketchReport={snap.sketch_report}
        onFilletCorners={(radiusMm) => {
          if (selectedIds.length === 1) {
            beeworksApi
              .filletEntityCorners(selectedIds[0], radiusMm)
              .then(applySnap)
              .catch((e) => notify(String(e), true));
          } else if (selectedIds.length > 1) {
            beeworksApi
              .applyCornerRadius(selectedIds, radiusMm)
              .then(applySnap)
              .catch((e) => notify(String(e), true));
          }
        }}
        onToggleConstruction={handleToggleConstruction}
        onOpenSketchModal={() => setShowSketchModal(true)}
        onApplyQuickConstraint={(op: QuickConstraintOp) => {
          beeworksApi
            .applyQuickConstraint(op, selectedIds)
            .then((ws) => {
              applySnap(ws);
              notify("Restrição geométrica aplicada.");
            })
            .catch((e) => notify(String(e), true));
        }}
      />

      <main className={`workbench ${rightDockCollapsed ? "dock-collapsed" : ""}`}>
        <Toolbar activeTool={activeTool} onSelectTool={handleSelectTool} />

        <section className="center-workspace">
          <DocumentTabs
            tabs={snap.tabs}
            activeTabId={snap.active_tab_id}
            showWelcome={showWelcome}
            onOpenWelcome={() => {
              refreshRecentFiles();
              setShowWelcome(true);
            }}
            onSelectTab={(id) =>
              beeworksApi.switchTab(id).then((ws) => {
                applySnap(ws);
                setShowWelcome(false);
              })
            }
            onCloseTab={(id) => void handleCloseTabSafe(id)}
            onNewTab={() =>
              beeworksApi.createTab({}).then((ws) => {
                applySnap(ws);
                setShowWelcome(false);
              })
            }
          />

          {showWelcome ? (
            <WelcomeView
              recentFiles={recentFiles}
              tabs={snap.tabs}
              activeTabId={snap.active_tab_id}
              onNewDocument={(bedW, bedH, name) =>
                beeworksApi
                  .createTab({ bed_width_mm: bedW, bed_height_mm: bedH, name })
                  .then((ws) => {
                    applySnap(ws);
                    setShowWelcome(false);
                    setFitTrigger((n) => n + 1);
                  })
              }
              onOpenProject={() => void handleOpenBw()}
              onOpenRecent={(path) => void handleOpenRecentPath(path)}
              onTogglePinRecent={(path) => {
                beeworksApi.togglePinRecentFile(path).then(setRecentFiles).catch((e) => notify(String(e), true));
              }}
              onRemoveRecent={(path) => {
                beeworksApi.removeRecentFile(path).then(setRecentFiles).catch((e) => notify(String(e), true));
              }}
              onCreateTemplate={(templateId, bedW, bedH) =>
                beeworksApi
                  .createTemplateDocument(templateId, bedW, bedH)
                  .then((ws) => {
                    applySnap(ws);
                    setShowWelcome(false);
                    setFitTrigger((n) => n + 1);
                    notify(`Modelo "${ws.doc_name}" criado.`);
                  })
                  .catch((e) => notify(String(e), true))
              }
              onSelectOpenTab={(id) =>
                beeworksApi.switchTab(id).then((ws) => {
                  applySnap(ws);
                  setShowWelcome(false);
                })
              }
              onContinueEditing={() => setShowWelcome(false)}
            />
          ) : (
            <VectorCanvas
            bedWidthMm={snap.bed_width_mm}
            bedHeightMm={snap.bed_height_mm}
            layers={snap.layers}
            entities={snap.entities}
            rasters={snap.rasters ?? []}
            selectedIds={selectedIds}
            activeTool={activeTool}
            entityNodes={entityNodes}
            selectedNodeRef={selectedNodeRef}
            selectedSegment={selectedSegment}
            camPlan={snap.cam_plan}
            jobOriginMm={snap.job_origin ?? null}
            headPosMm={
              machineStatus.state !== "disconnected" &&
              machineStatus.head_x_mm !== null &&
              machineStatus.head_y_mm !== null
                ? { x: machineStatus.head_x_mm, y: machineStatus.head_y_mm }
                : null
            }
            onAutoFix={() => {
              beeworksApi.autoFixGeometry().then(([n, ws]) => {
                applySnap(ws);
                notify(`${n} defeito(s) removido(s).`);
              });
            }}
            simPlaying={simPlaying}
            simProgress={simProgress}
            showRulers={showRulers}
            showGrid={showGrid}
            showGuides={showGuides}
            gridStepMm={gridStepMm}
            guides={guides}
            snap={snapSettings}
            keepAspect={keepAspect}
            polyIsStar={polyIsStar}
            polySides={polySides}
            polyInnerRatio={polyInnerRatio}
            ellipseMode={ellipseMode}
            fitTrigger={fitTrigger}
            zoomPresetTrigger={zoomPresetTrigger}
            zoomSelectionTrigger={zoomSelectionTrigger}
            focusCanvasTrigger={focusCanvasTrigger}
            unitMode={unitMode}
            nudgeMm={nudgeMm}
            quickNudgeOpen={quickNudgeOpen}
            onSelectIds={setSelectedIds}
            onSelectNode={setSelectedNodeRef}
            onSelectSegment={setSelectedSegment}
            onCommitMove={(dx, dy) => beeworksApi.transformSelection({ ids: selectedIds, dx, dy }).then(applySnap)}
            onCommitScale={(b) =>
              beeworksApi
                .setSelectionBounds({
                  ids: selectedIds,
                  anchor: "top_left",
                  x_mm: b.x_mm,
                  y_mm: b.y_mm,
                  width_mm: b.width_mm,
                  height_mm: b.height_mm,
                  keep_aspect: false,
                })
                .then(applySnap)
            }
            onCommitRotate={(rotate_deg, pivot) =>
              beeworksApi
                .transformSelection({ ids: selectedIds, dx: 0, dy: 0, rotate_deg, pivot_x: pivot.x, pivot_y: pivot.y })
                .then(applySnap)
            }
            onCommitSkew={(skew_x_deg, skew_y_deg, pivot) =>
              beeworksApi
                .transformSelection({ ids: selectedIds, dx: 0, dy: 0, skew_x_deg, skew_y_deg, pivot_x: pivot.x, pivot_y: pivot.y })
                .then(applySnap)
            }
            onCommitCornerRadii4={(entityId, radii) => {
              beeworksApi
                .applyCornerRadii4([entityId], radii)
                .then(applySnap)
                .catch((e) => notify(String(e), true));
            }}
            onBezierDraftActiveChange={setBezierDraftActive}
            onCommitNudge={(nextMm) => {
              setNudgeMm(nextMm);
              notify(`Deslocamento: ${(nextMm * (unitMode === "cm" ? 0.1 : 1)).toFixed(2)} ${unitMode}`);
              setFocusCanvasTrigger((n) => n + 1);
            }}
            onCommitNudgeAndMove={(nextMm, arrowKey, shiftKey, ctrlKey) => {
              setNudgeMm(nextMm);
              commitNudgeMove(nextMm, arrowKey, shiftKey, ctrlKey);
              setFocusCanvasTrigger((n) => n + 1);
            }}
            onCloseQuickNudge={() => {
              setQuickNudgeOpen(false);
              setFocusCanvasTrigger((n) => n + 1);
            }}
            onCommitNodeMove={(subpath_idx, node_idx, dx, dy) => {
              if (!entityNodes) return;
              commitNodeMove(entityNodes.entity_id, subpath_idx, node_idx, dx, dy);
            }}
            onCommitHandleMove={(subpath_idx, node_idx, is_out, new_pos) => {
              if (!entityNodes) return;
              commitHandleMove(entityNodes.entity_id, subpath_idx, node_idx, is_out, new_pos);
            }}
            onCommitSegmentHandles={(subpath_idx, seg_idx, handle_out, handle_in) => {
              if (!entityNodes) return;
              commitSegmentHandles(entityNodes.entity_id, subpath_idx, seg_idx, handle_out, handle_in);
            }}
            onInsertNodeAtSeg={(subpath_idx, seg_idx, t) => {
              if (!entityNodes) return;
              const eid = entityNodes.entity_id;
              beeworksApi
                .commitNodeEdit(eid, { op: "insert_node", subpath_idx, seg_idx, t })
                .then((ws) => {
                  applySnap(ws);
                  beeworksApi.getEntityNodes(eid).then(setEntityNodes).catch(() => {});
                })
                .catch((e) => notify(String(e), true));
            }}
            onDeleteNodeAt={(subpath_idx, node_idx) => {
              if (!entityNodes) return;
              const eid = entityNodes.entity_id;
              beeworksApi
                .commitNodeEdit(eid, { op: "delete_node", subpath_idx, node_idx })
                .then((ws) => {
                  applySnap(ws);
                  setSelectedNodeRef(null);
                  beeworksApi.getEntityNodes(eid).then(setEntityNodes).catch(() => {});
                })
                .catch((e) => notify(String(e), true));
            }}
            onNodeContextAction={(action, ref) => {
              if (!entityNodes) return;
              const eid = entityNodes.entity_id;
              const finish = (ws: WorkspaceSnapshot, msg?: string) => {
                applySnap(ws);
                beeworksApi.getEntityNodes(eid).then(setEntityNodes).catch(() => {});
                if (msg) notify(msg);
              };
              if (action === "add_node" && ref.segIdx !== undefined) {
                beeworksApi.commitNodeEdit(eid, { op: "insert_node", subpath_idx: ref.subpathIdx, seg_idx: ref.segIdx, t: ref.t ?? 0.5 }).then((ws) => finish(ws)).catch((e) => notify(String(e), true));
              } else if (action === "to_curve" && ref.segIdx !== undefined) {
                beeworksApi.commitNodeEdit(eid, { op: "segment_to_curve", subpath_idx: ref.subpathIdx, seg_idx: ref.segIdx }).then((ws) => finish(ws)).catch((e) => notify(String(e), true));
              } else if (action === "to_line" && ref.segIdx !== undefined) {
                beeworksApi.commitNodeEdit(eid, { op: "segment_to_line", subpath_idx: ref.subpathIdx, seg_idx: ref.segIdx }).then((ws) => finish(ws)).catch((e) => notify(String(e), true));
              } else if (action === "cusp" && ref.nodeIdx !== undefined) {
                beeworksApi.commitNodeEdit(eid, { op: "set_node_type", subpath_idx: ref.subpathIdx, node_idx: ref.nodeIdx, node_type: "Cusp" }).then((ws) => finish(ws)).catch((e) => notify(String(e), true));
              } else if (action === "smooth" && ref.nodeIdx !== undefined) {
                beeworksApi.commitNodeEdit(eid, { op: "set_node_type", subpath_idx: ref.subpathIdx, node_idx: ref.nodeIdx, node_type: "Smooth" }).then((ws) => finish(ws)).catch((e) => notify(String(e), true));
              } else if (action === "symmetrical" && ref.nodeIdx !== undefined) {
                beeworksApi.commitNodeEdit(eid, { op: "set_node_type", subpath_idx: ref.subpathIdx, node_idx: ref.nodeIdx, node_type: "Symmetrical" }).then((ws) => finish(ws)).catch((e) => notify(String(e), true));
              } else if (action === "del_node" && ref.nodeIdx !== undefined) {
                beeworksApi.commitNodeEdit(eid, { op: "delete_node", subpath_idx: ref.subpathIdx, node_idx: ref.nodeIdx }).then((ws) => { finish(ws); setSelectedNodeRef(null); }).catch((e) => notify(String(e), true));
              } else if (action === "break" && ref.nodeIdx !== undefined) {
                beeworksApi.nodeTopologyOp(eid, ref.subpathIdx, ref.nodeIdx, "break_at_node").then((ws) => finish(ws)).catch((e) => notify(String(e), true));
              } else if (action === "close") {
                beeworksApi.nodeTopologyOp(eid, ref.subpathIdx, ref.nodeIdx ?? 0, "join_ends").then((ws) => finish(ws)).catch((e) => notify(String(e), true));
              } else if (action === "set_start" && ref.nodeIdx !== undefined) {
                beeworksApi.nodeTopologyOp(eid, ref.subpathIdx, ref.nodeIdx, "set_start_node").then((ws) => finish(ws, "Ponto inicial de corte atualizado.")).catch((e) => notify(String(e), true));
              }
            }}
            onCreateRect={(x, y, width, height) => {
              beeworksApi.addRectangle({ x, y, width, height, corner_radius_mm: 0, pen_index: activePen }).then((ws) => { applySnap(ws); setActiveTool("select"); });
            }}
            onCreateEllipse={(cx, cy, rx, ry) => {
              beeworksApi
                .addEllipseMode({
                  cx,
                  cy,
                  rx,
                  ry,
                  start_deg: ellipseStartDeg,
                  end_deg: ellipseEndDeg,
                  mode: ellipseMode,
                  pen_index: activePen,
                })
                .then((ws) => { applySnap(ws); setActiveTool("select"); });
            }}
            onCreatePolygon={(cx, cy, outer_r, forceStar) => {
              beeworksApi
                .addStarPolygon({
                  cx,
                  cy,
                  outer_r,
                  inner_ratio: polyInnerRatio,
                  sides: polySides,
                  is_star: forceStar ?? polyIsStar,
                  pen_index: activePen,
                })
                .then((ws) => { applySnap(ws); setActiveTool("select"); });
            }}
            onCreateRect3Points={(p1, p2, p3) => {
              beeworksApi
                .addRect3Points({ p1, p2, p3, pen_index: activePen })
                .then((ws) => { applySnap(ws); setActiveTool("select"); })
                .catch((e) => notify(String(e), true));
            }}
            onCreateEllipse3Points={(p1, p2, p3) => {
              beeworksApi
                .addEllipse3Points({ p1, p2, p3, pen_index: activePen })
                .then((ws) => { applySnap(ws); setActiveTool("select"); })
                .catch((e) => notify(String(e), true));
            }}
            onCreateSpiral={(cx, cy, radius_mm) => {
              beeworksApi
                .addSpiral({ cx, cy, radius_mm, turns: spiralTurns, logarithmic: spiralLog, pen_index: activePen })
                .then((ws) => { applySnap(ws); setActiveTool("select"); })
                .catch((e) => notify(String(e), true));
            }}
            onCreateCommonShape={(x, y, width, height) => {
              beeworksApi
                .addCommonShape({ x, y, width, height, kind: commonShapeKind, pen_index: activePen })
                .then((ws) => { applySnap(ws); setActiveTool("select"); })
                .catch((e) => notify(String(e), true));
            }}
            onCreateGraphPaper={(x, y, width, height) => {
              beeworksApi
                .addGraphPaper({ x, y, width, height, cols: gridCols, rows: gridRows, pen_index: activePen })
                .then((ws) => { applySnap(ws); setActiveTool("select"); })
                .catch((e) => notify(String(e), true));
            }}
            onCreateTableGrid={(x, y, width, height) => {
              beeworksApi
                .addTableGrid({ x, y, width, height, cols: gridCols, rows: gridRows, pen_index: activePen })
                .then((ws) => { applySnap(ws); setActiveTool("select"); })
                .catch((e) => notify(String(e), true));
            }}
            onCreateImpact={(cx, cy, outer_r) => {
              beeworksApi
                .addImpact({
                  cx,
                  cy,
                  outer_r,
                  inner_r: Math.max(0.5, (outer_r * impactInnerPct) / 100),
                  rays: impactRays,
                  pen_index: activePen,
                })
                .then((ws) => { applySnap(ws); setActiveTool("select"); })
                .catch((e) => notify(String(e), true));
            }}
            onCreateLine={(x1, y1, x2, y2) => {
              beeworksApi.addLine({ x1, y1, x2, y2, pen_index: activePen }).then((ws) => { applySnap(ws); setActiveTool("select"); });
            }}
            onCreateBezier={(subpaths) => {
              beeworksApi.addBezierPath({ subpaths, pen_index: activePen }).then((ws) => { applySnap(ws); setActiveTool("select"); });
            }}
            onCreateFreehand={(points) => {
              beeworksApi.addFreehandPath({ points, simplify_tol_mm: 0.25, closed: false, pen_index: activePen }).then((ws) => { applySnap(ws); setActiveTool("select"); });
            }}
            onPlaceTextAt={(pt) => {
              beeworksApi
                .addVectorText({
                  text: textDraft,
                  font_family: textFont,
                  height_mm: textHeightMm,
                  x: pt.x,
                  y: pt.y,
                  tracking_pct: textTrackingPct,
                  pen_index: activePen,
                })
                .then((ws) => { applySnap(ws); setActiveTool("select"); notify("Texto convertido em curvas."); })
                .catch((e) => notify(String(e), true));
            }}
            onAddGuide={(axis, posMm) => setGuides((prev) => [...prev, { id: `${Date.now()}-${Math.random()}`, axis, posMm }])}
            onMoveGuide={(id, posMm) => setGuides((prev) => prev.map((g) => (g.id === id ? { ...g, posMm } : g)))}
            onRemoveGuide={(id) => setGuides((prev) => prev.filter((g) => g.id !== id))}
            onCursorMoveMm={setCursorMm}
            onZoomPctChange={setZoomPct}
            onToggleSimPlay={() => {
              if (!simPlaying && simProgress >= 100) setSimProgress(0);
              setSimPlaying((p) => !p);
            }}
            onChangeSimProgress={(pct) => {
              setSimPlaying(false);
              setSimProgress(pct);
            }}
            sketch={snap.sketch}
            sketchReport={snap.sketch_report}
            simSpeed={simSpeed}
            onChangeSimSpeed={setSimSpeed}
            onCommitMoveNodesBatch={(entityId, nodes, dx, dy) => {
              beeworksApi
                .moveNodesBatch(entityId, nodes, dx, dy)
                .then((ws) => {
                  applySnap(ws);
                  beeworksApi.getEntityNodes(entityId).then(setEntityNodes).catch(() => {});
                })
                .catch((e) => notify(String(e), true));
            }}
            onCommitFilletCorners={(entityId, radiusMm, nodes) => {
              beeworksApi
                .filletEntityCorners(entityId, radiusMm, nodes)
                .then((ws) => {
                  applySnap(ws);
                  if (activeTool === "shape") {
                    beeworksApi.getEntityNodes(entityId).then(setEntityNodes).catch(() => {});
                  }
                })
                .catch((e) => notify(String(e), true));
            }}
            onAddSmartDimension={(req) => {
              beeworksApi
                .addSmartDimension(req)
                .then((ws) => {
                  applySnap(ws);
                  notify("Cota inteligente adicionada.");
                })
                .catch((e) => notify(String(e), true));
            }}
            onEditDimension={(dim_id, target_expr) => {
              beeworksApi
                .editDimensionExpression({ dim_id, target_expr })
                .then((ws) => {
                  applySnap(ws);
                  notify("Esboço recalculado pelo Solver.");
                })
                .catch((e) => notify(String(e), true));
            }}
            onOpenSketchModal={() => setShowSketchModal(true)}
            dimensions={snap.dimensions ?? []}
            showDimensions={showDimensions}
            onDimensionBusyChange={setDimensionBusy}
            onUpsertCanvasDimension={(req) => {
              beeworksApi
                .upsertCanvasDimension(req)
                .then((ws) => {
                  applySnap(ws);
                  notify(`Cota aplicada: ${req.target_expr}`);
                })
                .catch((e) => notify(String(e), true));
            }}
            onMoveCanvasDimension={(id, offsetPt) => {
              beeworksApi.moveCanvasDimension(id, offsetPt).then(applySnap).catch((e) => notify(String(e), true));
            }}
            onDeleteCanvasDimension={(id) => {
              beeworksApi
                .deleteCanvasDimension(id)
                .then((ws) => {
                  applySnap(ws);
                  notify("Cota removida.");
                })
                .catch((e) => notify(String(e), true));
            }}
            onContextAction={(act) => {
              if (act === "copy") handleCopy();
              if (act === "paste") handlePaste();
              if (act === "duplicate") handleDuplicate();
              if (act === "center") handleAlign("center_on_bed");
              if (act === "group") beeworksApi.groupSelection(selectedIds).then(applySnap);
              if (act === "ungroup") beeworksApi.ungroupSelection(selectedIds).then(applySnap);
              if (act === "mirror_h") beeworksApi.mirrorSelection(selectedIds, true).then(applySnap);
              if (act === "delete") handleDelete();
            }}
          />
          )}
        </section>

        <RightDock
          layers={snap.layers}
          entities={snap.entities}
          rasters={snap.rasters ?? []}
          selectedIds={selectedIds}
          selectedLayerId={selectedLayerId}
          camPlan={snap.cam_plan}
          compiled={compiled}
          ports={ports}
          probe={probe}
          machineStatus={machineStatus}
          originMode={camConfig.origin_mode ?? "top_left_of_job"}
          onChangeOriginMode={(origin_mode: JobOriginMode) => {
            const nextCfg = { ...camConfig, origin_mode };
            setCamConfig(nextCfg);
            beeworksApi.runCamPlan(nextCfg).then(applySnap).catch((e) => notify(String(e), true));
          }}
          onConnectSafe={(req) =>
            beeworksApi
              .machineConnectReadonly(req)
              .then((st) => {
                setMachineStatus(st);
                beeworksApi.machineListInternalDocs().then(setInternalDocs).catch(() => {});
                notify(`Controladora conectada (somente leitura): ${st.endpoint ?? "OK"}`);
              })
              .catch((e) => {
                notify(String(e), true);
                throw e;
              })
          }
          onDisconnectSafe={() => {
            beeworksApi.machineDisconnect().then((st) => {
              setMachineStatus(st);
              notify("Controladora desconectada com segurança.");
            });
          }}
          onSaveRdQuick={() => void handleExportSvg("rd")}
          onExecuteGuarded={(req: GuardedMachineActionReq) =>
            beeworksApi
              .machineExecuteGuarded(req)
              .then((st) => {
                setMachineStatus(st);
                if (req.action === "download") {
                  beeworksApi.machineListInternalDocs().then(setInternalDocs).catch(() => {});
                }
                notify(`Ação '${req.action}' executada (${st.work_state ?? st.state}).`);
              })
              .catch((e) => {
                notify(String(e), true);
                throw e;
              })
          }
          onSelectLayer={setSelectedLayerId}
          onSelectIds={(ids) => {
            setSelectedIds(ids);
            refreshNodes(ids, activeTool);
          }}
          onEditLayer={setEditingLayer}
          onMoveLayer={(layerId, delta) => beeworksApi.moveLayerOrder(layerId, delta).then(applySnap)}
          onToggleOutput={(layerId, nextOut) => beeworksApi.toggleLayerOutput(layerId, nextOut).then(applySnap).catch((e) => notify(String(e), true))}
          onToggleEntityFlags={(id, patch) => {
            beeworksApi.setEntityFlags({ id, ...patch }).then(applySnap).catch((e) => notify(String(e), true));
          }}
          onRenameEntity={(id, name) => {
            beeworksApi.renameEntity(id, name).then(applySnap).catch((e) => notify(String(e), true));
          }}
          onUpdateRasterPipeline={(req) => {
            beeworksApi.updateRasterPipeline(req).then(applySnap).catch((e) => notify(String(e), true));
          }}
          onAssignLayer={(ids, pen) => {
            beeworksApi.assignLayer(ids, pen).then(applySnap).catch((e) => notify(String(e), true));
          }}
          onAlign={handleAlign}
          onDistribute={(op: DistributeOp, toBed: boolean) => {
            beeworksApi
              .distributeSelection(selectedIds, op, toBed)
              .then(applySnap)
              .catch((e) => notify(String(e), true));
          }}
          onBoolean={(op: BooleanOp) => {
            if (selectedIds.length === 2) {
              beeworksApi.booleanSelection(selectedIds[0], selectedIds[1], op).then(applySnap).catch((e) => notify(String(e), true));
            }
          }}
          onAutoBoundary={() => {
            if (selectedIds.length >= 1) {
              beeworksApi
                .autoBoundarySelection(selectedIds)
                .then((ws) => {
                  applySnap(ws);
                  notify("Limite automático gerado.");
                })
                .catch((e) => notify(String(e), true));
            }
          }}
          onOpenArrayModal={(tab) => setArrayModalTab(tab)}
          onScanPorts={() => {
            beeworksApi.scanSerialPorts().then((list) => { setPorts(list); notify(`${list.length} porta(s) detectada(s).`); }).catch((e) => notify(String(e), true));
          }}
          onProbeHardware={(mode, target) => {
            beeworksApi
              .probeHardware({ mode, usb_port: mode === "usb" ? target : undefined, udp_ip: mode === "udp" ? target : undefined, timeout_ms: 500 })
              .then((res) => { setProbe(res); notify(`Leitura concluída: ${res.endpoint_label}`); })
              .catch((e) => notify(String(e), true));
          }}
          onOpenMachineModal={() => setShowMachineModal(true)}
          onRunCam={handleRunCam}
          onAutoFix={() => {
            beeworksApi.autoFixGeometry().then(([n, ws]) => { applySnap(ws); notify(`${n} defeito(s) removido(s).`); });
          }}
          onCompilePhSoft={() => {
            beeworksApi.compileCurrentJob().then((c) => { setCompiled(c); notify(`PhSoft34 compilado: ${c.raw_bytes_len} bytes`); }).catch((e) => notify(String(e), true));
          }}
          onFitBed={() => setFitTrigger((n) => n + 1)}
          onSafeStop={() => {
            setSimPlaying(false);
            setActiveTool("select");
            beeworksApi
              .machineExecuteGuarded({ action: "stop", confirmed_by_operator: false })
              .then(setMachineStatus)
              .catch(() => {});
            notify("Parada de Segurança acionada.");
          }}
          collapsed={rightDockCollapsed}
          onToggleCollapse={() => setRightDockCollapsed((v) => !v)}
        />

        <VerticalPalette
          palette={snap.palette}
          activePen={activePen}
          onPickPen={(pen) => {
            setActivePen(pen);
            setSelectedLayerId(pen);
            if (selectedIds.length > 0) {
              beeworksApi.assignLayer(selectedIds, pen).then(applySnap);
            }
          }}
        />
      </main>

      <StatusBar
        entities={snap.entities}
        selectedIds={selectedIds}
        cursorMm={cursorMm}
        zoomPct={zoomPct}
        unitMode={unitMode}
        nudgeMm={nudgeMm}
        snap={snapSettings}
        hardwareLabel={
          machineStatus.state !== "disconnected"
            ? `${machineStatus.endpoint ?? "Conectada"} (${machineStatus.machine_key ?? machineStatus.state})`
            : probe
              ? `${probe.endpoint_label} (${probe.machine_key})`
              : "Controladora Offline"
        }
        hardwareConnected={machineStatus.state !== "disconnected" || Boolean(probe)}
        onOpenQuickNudge={() => setQuickNudgeOpen(true)}
      />

      {editingLayer && (
        <LayerEditModal
          layer={editingLayer}
          onClose={() => setEditingLayer(null)}
          onSave={(layerId, params: LayerParams) => {
            beeworksApi.updateLayerParams(layerId, params).then((ws) => {
              applySnap(ws);
              notify("Parâmetros da camada salvos.");
            }).catch((e) => notify(String(e), true));
          }}
        />
      )}

      {showMachineModal && (
        <MachineModal
          probe={probe}
          machineStatus={machineStatus}
          backups={machineBackups}
          internalDocs={internalDocs}
          camConfig={camConfig}
          pulseRes={pulseRes}
          rotaryRes={rotaryRes}
          onChangeCamConfig={setCamConfig}
          onConnectSafe={(req) => {
            beeworksApi
              .machineConnectReadonly(req)
              .then((st) => {
                setMachineStatus(st);
                beeworksApi.machineListInternalDocs().then(setInternalDocs).catch(() => {});
                notify(`Controladora conectada (somente leitura): ${st.endpoint ?? "OK"}`);
              })
              .catch((e) => notify(String(e), true));
          }}
          onDisconnect={() => {
            beeworksApi.machineDisconnect().then((st) => {
              setMachineStatus(st);
              notify("Controladora desconectada com segurança.");
            });
          }}
          onCaptureBackup={(label) => {
            beeworksApi
              .machineCaptureBackup(label)
              .then((bk) => {
                setMachineBackups((prev) => [...prev, bk]);
                notify(`Snapshot '${bk.label}' capturado (${bk.snapshot.entries.length} regs).`);
              })
              .catch((e) => notify(String(e), true));
          }}
          onDiffBackup={(beforeIdx, afterIdx) => beeworksApi.machineDiffBackup(beforeIdx, afterIdx)}
          onWriteRegisterSafe={(req) => {
            beeworksApi
              .machineWriteRegisterSafe(req)
              .then((st) => {
                setMachineStatus(st);
                notify(`Registrador 0x${req.register.toString(16).toUpperCase()} gravado e verificado.`);
              })
              .catch((e) => notify(String(e), true));
          }}
          onExecuteGuarded={(req) => {
            beeworksApi
              .machineExecuteGuarded(req)
              .then((st) => {
                setMachineStatus(st);
                if (req.action === "download") {
                  beeworksApi.machineListInternalDocs().then(setInternalDocs).catch(() => {});
                }
                notify(`Comando '${req.action}' concluído.`);
              })
              .catch((e) => notify(String(e), true));
          }}
          onRefreshInternalDocs={() => {
            beeworksApi.machineListInternalDocs().then(setInternalDocs).catch((e) => notify(String(e), true));
          }}
          onDeleteInternalDoc={(slot, confirmed) => {
            beeworksApi
              .machineDeleteInternalDoc(slot, confirmed)
              .then((docs) => {
                setInternalDocs(docs);
                notify(`Documento slot #${slot} removido da controladora.`);
              })
              .catch((e) => notify(String(e), true));
          }}
          onCalcPulse={(current_um, expected_mm, measured_mm) => {
            beeworksApi.calcPulse({ current_um, expected_mm, measured_mm }).then(setPulseRes).catch((e) => notify(String(e), true));
          }}
          onCalcRotary={(microsteps, driven_teeth, motor_teeth, diameter_mm) => {
            beeworksApi.calcRotary({ microsteps, driven_teeth, motor_teeth, diameter_mm }).then(setRotaryRes).catch((e) => notify(String(e), true));
          }}
          onClose={() => setShowMachineModal(false)}
        />
      )}

      {exportDialogState && (
        <ExportFormatOptionsModal
          docName={snap.doc_name}
          targetPath={exportDialogState.targetPath}
          initialFormat={exportDialogState.format}
          selectedIds={selectedIds}
          isNativeDesktop={beeworksApi.isDesktopNative()}
          onConfirmToPath={(req) =>
            beeworksApi.exportDocumentToPath(req).then((file) => {
              notify(`Exportado em disco: ${file.filename} (${file.byte_len} bytes)`);
              return file;
            })
          }
          onConfirmWebBlob={(format, only_output_layers) =>
            beeworksApi.exportDocument({ format, only_output_layers }).then((file) => {
              notify(`Exportado: ${file.filename} (${file.byte_len} bytes)`);
              return file;
            })
          }
          onClose={() => setExportDialogState(null)}
        />
      )}

      {showSketchModal && (
        <SketchVariablesModal
          variables={snap.global_vars ?? []}
          dimensions={snap.dimensions ?? []}
          onUpsertVariable={(name, value_mm, description) => {
            beeworksApi
              .upsertGlobalVar({ name, value_mm, description })
              .then((ws) => {
                applySnap(ws);
                notify(`Variável '${name}' salva e cotas atualizadas.`);
              })
              .catch((e) => notify(String(e), true));
          }}
          onDeleteVariable={(name) => {
            beeworksApi.deleteGlobalVar(name).then(applySnap);
          }}
          onUpdateDimension={(dim, expr, referenceOnly) => {
            beeworksApi
              .upsertCanvasDimension({
                id: dim.id,
                kind: dim.kind,
                a: dim.a,
                b: dim.b,
                target_expr: expr,
                offset_pt: dim.offset_pt,
                reference_only: referenceOnly,
              })
              .then((ws) => {
                applySnap(ws);
                notify(`Cota #${dim.id} atualizada.`);
              })
              .catch((e) => notify(String(e), true));
          }}
          onDeleteDimension={(id) => {
            beeworksApi
              .deleteCanvasDimension(id)
              .then((ws) => {
                applySnap(ws);
                notify(`Cota #${id} removida.`);
              })
              .catch((e) => notify(String(e), true));
          }}
          onClose={() => setShowSketchModal(false)}
        />
      )}

      {arrayModalTab && (
        <ArrayModal
          initialTab={arrayModalTab}
          selectedCount={selectedIds.length}
          onApplyRect={(req) => {
            beeworksApi
              .arrayRectSelection({ ids: selectedIds, ...req })
              .then((ws) => {
                applySnap(ws);
                setArrayModalTab(null);
                notify(`Matriz retangular ${req.count_x}x${req.count_y} aplicada.`);
              })
              .catch((e) => notify(String(e), true));
          }}
          onApplyCircular={(req) => {
            beeworksApi
              .arrayCircularSelection({ ids: selectedIds, ...req })
              .then((ws) => {
                applySnap(ws);
                setArrayModalTab(null);
                notify(`Matriz circular com ${req.count} cópias aplicada.`);
              })
              .catch((e) => notify(String(e), true));
          }}
          onApplyOffsetCopies={(req) => {
            beeworksApi
              .offsetCopiesSelection({ ids: selectedIds, ...req })
              .then((ws) => {
                applySnap(ws);
                setArrayModalTab(null);
                notify(`Contorno múltiplo (${req.copies}x) aplicado.`);
              })
              .catch((e) => notify(String(e), true));
          }}
          onClose={() => setArrayModalTab(null)}
        />
      )}

      {showShortcutsModal && (
        <div className="modal-backdrop" onClick={() => setShowShortcutsModal(false)}>
          <div className="modal-dialog" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <span>Atalhos Rápidos BeeWorks (Corel + Laser)</span>
              <button type="button" className="btn-secondary" onClick={() => setShowShortcutsModal(false)}>Fechar</button>
            </div>
            <div className="stat-grid mono" style={{ fontSize: 11 }}>
              <div className="stat-cell">V / F10 (N) / B / F5 (F) : Seleção / Nós / Bézier / Mão Livre</div>
              <div className="stat-cell">F6 (R) / F7 (O) (+Shift/Ctrl = 1:1) : Retângulo / Círculo</div>
              <div className="stat-cell">F10: Arraste curva ou 2× Clique: +Nó / -Nó / Botão Dir.</div>
              <div className="stat-cell">Enter no Canvas : Medida Rápida de Deslocamento + Setas</div>
              <div className="stat-cell">2º Clique no Objeto : Girar (setas) / Skew + Pivô</div>
              <div className="stat-cell">P / L / R / T / B / C / E (2+ sel) : Alinhamentos Corel</div>
              <div className="stat-cell">Ctrl+D / + : Duplicar · Ctrl+G/U/L/K/Q : Agrupar/Curvas</div>
              <div className="stat-cell">Setas (+Shift 5x / +Ctrl 0.25x) / F4 : Nudge / Enquadrar</div>
            </div>
          </div>
        </div>
      )}

      {toast && (
        <div className={`toast ${toast.alert ? "alert" : ""}`} role="status">
          {toast.msg}
        </div>
      )}
    </div>
  );
}
export default App;

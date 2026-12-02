import { useCallback, useEffect, useRef, useState } from "react";
import { beeworksApi } from "./bridge/api";
import { DocumentTabs } from "./components/DocumentTabs";
import { LayerEditModal } from "./components/LayerEditModal";
import { MachineModal } from "./components/MachineModal";
import { MenuBar } from "./components/MenuBar";
import { PropertyBar } from "./components/PropertyBar";
import { RightDock } from "./components/RightDock";
import { SplashOverlay } from "./components/SplashOverlay";
import { StandardBar } from "./components/StandardBar";
import { StatusBar } from "./components/StatusBar";
import { Toolbar } from "./components/Toolbar";
import { VectorCanvas } from "./components/VectorCanvas";
import { VerticalPalette } from "./components/VerticalPalette";
import type {
  AlignOp,
  Anchor9,
  BooleanOp,
  CamRunReq,
  CompiledSummaryDto,
  EllipseMode,
  EntityNodesDto,
  GuideLine,
  HardwareProbeDto,
  Layer,
  LayerParams,
  Point2,
  PulseCalibrationDto,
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
  });
  const [compiled, setCompiled] = useState<CompiledSummaryDto | null>(null);
  const [simPlaying, setSimPlaying] = useState(false);
  const [simProgress, setSimProgress] = useState(100);

  const [ports, setPorts] = useState<SerialPortDto[]>([]);
  const [probe, setProbe] = useState<HardwareProbeDto | null>(null);
  const [pulseRes, setPulseRes] = useState<PulseCalibrationDto | null>(null);
  const [rotaryRes, setRotaryRes] = useState<RotaryCalibrationDto | null>(null);

  const [editingLayer, setEditingLayer] = useState<Layer | null>(null);
  const [showMachineModal, setShowMachineModal] = useState(false);
  const [showShortcutsModal, setShowShortcutsModal] = useState(false);

  const [toast, setToast] = useState<{ msg: string; alert?: boolean } | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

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
        return Math.min(100, prev + 2);
      });
    }, 55);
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
    if (selectedIds.length === 0) return;
    beeworksApi
      .deleteEntities(selectedIds)
      .then((ws) => {
        applySnap(ws);
        setSelectedIds([]);
      })
      .catch((e) => notify(String(e), true));
  }, [applySnap, notify, selectedIds]);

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

  const handleExportSvg = useCallback(() => {
    beeworksApi
      .exportSvgString()
      .then((svgText) => {
        const blob = new Blob([svgText], { type: "image/svg+xml" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = `${snap?.doc_name ?? "beeworks"}.svg`;
        a.click();
        URL.revokeObjectURL(url);
        notify("SVG exportado em milímetros.");
      })
      .catch((e) => notify(String(e), true));
  }, [notify, snap?.doc_name]);

  // CorelDRAW keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "SELECT" || target.tagName === "TEXTAREA")) {
        return;
      }

      if (e.key === "F1") {
        e.preventDefault();
        setShowShortcutsModal((s) => !s);
        return;
      }
      if (e.key === "F4") {
        e.preventDefault();
        setFitTrigger((n) => n + 1);
        return;
      }
      if (e.shiftKey && e.key === "F2") {
        e.preventDefault();
        setZoomSelectionTrigger((n) => n + 1);
        return;
      }
      if (e.key === "F5") {
        e.preventDefault();
        setActiveTool("freehand");
        return;
      }
      if (e.key === "F6") {
        e.preventDefault();
        setActiveTool("rect");
        return;
      }
      if (e.key === "F7") {
        e.preventDefault();
        setActiveTool("ellipse");
        return;
      }
      if (e.key === "F8") {
        e.preventDefault();
        setActiveTool("text");
        return;
      }
      if (e.key === "F10") {
        e.preventDefault();
        setActiveTool("shape");
        return;
      }
      if (e.key === "Escape") {
        setActiveTool("select");
        setSimPlaying(false);
        setEditingLayer(null);
        setShowMachineModal(false);
        setShowShortcutsModal(false);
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
        beeworksApi.createTab({}).then(applySnap);
        return;
      }
      if (e.ctrlKey && lower === "i") {
        e.preventDefault();
        fileInputRef.current?.click();
        return;
      }
      if (e.ctrlKey && lower === "e") {
        e.preventDefault();
        handleExportSvg();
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

      if (selectedIds.length >= 1 && ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)) {
        e.preventDefault();
        const mult = e.shiftKey ? 5 : 1;
        const step = nudgeMm * mult;
        const dx = e.key === "ArrowLeft" ? -step : e.key === "ArrowRight" ? step : 0;
        const dy = e.key === "ArrowUp" ? -step : e.key === "ArrowDown" ? step : 0;
        beeworksApi.transformSelection({ ids: selectedIds, dx, dy }).then(applySnap);
        return;
      }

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

      if (lower === "v") setActiveTool("select");
      if (lower === "z") setActiveTool("zoom");
      if (lower === "h") setActiveTool("pan");
      if (lower === "b") setActiveTool("bezier");
      if (lower === "l") setActiveTool("line");
      if (lower === "y") setActiveTool("polygon");
      if (lower === "s") handleRunCam();
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    applySnap,
    handleAlign,
    handleCopy,
    handleDelete,
    handleDuplicate,
    handleExportSvg,
    handlePaste,
    handleRedo,
    handleRunCam,
    handleUndo,
    notify,
    nudgeMm,
    selectedIds,
    snap,
  ]);

  const handleImportFile = (file: File) => {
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
        accept=".svg,.dxf,.plt,.hpgl,.pdf,.ai,.png,.jpg,.jpeg,.bmp,.tif,.tiff,.webp"
        style={{ display: "none" }}
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) handleImportFile(file);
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
        onNewTab={() => beeworksApi.createTab({}).then(applySnap)}
        onImportClick={() => fileInputRef.current?.click()}
        onExportSvg={handleExportSvg}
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
        snap={snapSettings}
        onNewTab={() => beeworksApi.createTab({}).then(applySnap)}
        onImportClick={() => fileInputRef.current?.click()}
        onExportSvg={handleExportSvg}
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
        onChangePolyOpts={(s, st, ir) => { setPolySides(s); setPolyIsStar(st); setPolyInnerRatio(ir); }}
        onChangeEllipseOpts={(m, sd, ed) => { setEllipseMode(m); setEllipseStartDeg(sd); setEllipseEndDeg(ed); }}
        onChangeTextOpts={(tx, fn, h, tr) => { setTextDraft(tx); setTextFont(fn); setTextHeightMm(h); setTextTrackingPct(tr); }}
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
          if (action.kind === "type") {
            beeworksApi.commitNodeEdit(eid, { op: "set_node_type", subpath_idx: spIdx, node_idx: nIdx, node_type: action.nodeType }).then(applySnap).catch((e) => notify(String(e), true));
          } else if (action.kind === "to_line" && selectedSegment) {
            beeworksApi.commitNodeEdit(eid, { op: "segment_to_line", subpath_idx: selectedSegment.subpathIdx, seg_idx: selectedSegment.segIdx }).then(applySnap).catch((e) => notify(String(e), true));
          } else if (action.kind === "to_curve" && selectedSegment) {
            beeworksApi.commitNodeEdit(eid, { op: "segment_to_curve", subpath_idx: selectedSegment.subpathIdx, seg_idx: selectedSegment.segIdx }).then(applySnap).catch((e) => notify(String(e), true));
          } else if (action.kind === "add_node" && selectedSegment) {
            beeworksApi.commitNodeEdit(eid, { op: "insert_node", subpath_idx: selectedSegment.subpathIdx, seg_idx: selectedSegment.segIdx, t: 0.5 }).then(applySnap).catch((e) => notify(String(e), true));
          } else if (action.kind === "del_node") {
            beeworksApi.commitNodeEdit(eid, { op: "delete_node", subpath_idx: spIdx, node_idx: nIdx }).then(applySnap).catch((e) => notify(String(e), true));
          } else if (action.kind === "close") {
            beeworksApi.nodeTopologyOp(eid, spIdx, nIdx, "join_ends").then(applySnap).catch((e) => notify(String(e), true));
          } else if (action.kind === "break") {
            beeworksApi.nodeTopologyOp(eid, spIdx, nIdx, "break_at_node").then(applySnap).catch((e) => notify(String(e), true));
          } else if (action.kind === "reverse") {
            beeworksApi.nodeTopologyOp(eid, spIdx, nIdx, "reverse").then(applySnap).catch((e) => notify(String(e), true));
          } else if (action.kind === "set_start") {
            beeworksApi.nodeTopologyOp(eid, spIdx, nIdx, "set_start_node").then((ws) => { applySnap(ws); notify("Ponto inicial de corte atualizado."); }).catch((e) => notify(String(e), true));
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
      />

      <main className="workbench">
        <Toolbar activeTool={activeTool} onSelectTool={setActiveTool} />

        <section className="center-workspace">
          <DocumentTabs
            tabs={snap.tabs}
            activeTabId={snap.active_tab_id}
            onSelectTab={(id) => beeworksApi.switchTab(id).then(applySnap)}
            onCloseTab={(id) => beeworksApi.closeTab(id).then(applySnap)}
            onNewTab={() => beeworksApi.createTab({}).then(applySnap)}
          />

          <VectorCanvas
            bedWidthMm={snap.bed_width_mm}
            bedHeightMm={snap.bed_height_mm}
            entities={snap.entities}
            selectedIds={selectedIds}
            activeTool={activeTool}
            entityNodes={entityNodes}
            selectedNodeRef={selectedNodeRef}
            selectedSegment={selectedSegment}
            camPlan={snap.cam_plan}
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
            onCommitNodeMove={(subpath_idx, node_idx, dx, dy) => {
              if (!entityNodes) return;
              beeworksApi
                .commitNodeEdit(entityNodes.entity_id, { op: "move_node", subpath_idx, node_idx, dx, dy })
                .then(applySnap)
                .catch((e) => notify(String(e), true));
            }}
            onCommitHandleMove={(subpath_idx, node_idx, is_out, new_pos) => {
              if (!entityNodes) return;
              beeworksApi
                .commitNodeEdit(entityNodes.entity_id, { op: "move_handle", subpath_idx, node_idx, is_out, new_pos })
                .then(applySnap)
                .catch((e) => notify(String(e), true));
            }}
            onInsertNodeAtSeg={(subpath_idx, seg_idx, t) => {
              if (!entityNodes) return;
              beeworksApi
                .commitNodeEdit(entityNodes.entity_id, { op: "insert_node", subpath_idx, seg_idx, t })
                .then(applySnap)
                .catch((e) => notify(String(e), true));
            }}
            onDeleteNodeAt={(subpath_idx, node_idx) => {
              if (!entityNodes) return;
              beeworksApi
                .commitNodeEdit(entityNodes.entity_id, { op: "delete_node", subpath_idx, node_idx })
                .then((ws) => { applySnap(ws); setSelectedNodeRef(null); })
                .catch((e) => notify(String(e), true));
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
            onCreatePolygon={(cx, cy, outer_r) => {
              beeworksApi
                .addStarPolygon({
                  cx,
                  cy,
                  outer_r,
                  inner_ratio: polyInnerRatio,
                  sides: polySides,
                  is_star: polyIsStar,
                  pen_index: activePen,
                })
                .then((ws) => { applySnap(ws); setActiveTool("select"); });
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
        </section>

        <RightDock
          layers={snap.layers}
          selectedLayerId={selectedLayerId}
          camPlan={snap.cam_plan}
          compiled={compiled}
          ports={ports}
          probe={probe}
          onSelectLayer={setSelectedLayerId}
          onEditLayer={setEditingLayer}
          onMoveLayer={(layerId, delta) => beeworksApi.moveLayerOrder(layerId, delta).then(applySnap)}
          onToggleOutput={(layerId, nextOut) => beeworksApi.toggleLayerOutput(layerId, nextOut).then(applySnap).catch((e) => notify(String(e), true))}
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
            notify("Parada de Segurança acionada.");
          }}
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
        snap={snapSettings}
        hardwareLabel={probe ? `${probe.endpoint_label} (${probe.machine_key})` : "Controladora Offline"}
        hardwareConnected={Boolean(probe)}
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
          camConfig={camConfig}
          pulseRes={pulseRes}
          rotaryRes={rotaryRes}
          onChangeCamConfig={setCamConfig}
          onCalcPulse={(current_um, expected_mm, measured_mm) => {
            beeworksApi.calcPulse({ current_um, expected_mm, measured_mm }).then(setPulseRes).catch((e) => notify(String(e), true));
          }}
          onCalcRotary={(microsteps, driven_teeth, motor_teeth, diameter_mm) => {
            beeworksApi.calcRotary({ microsteps, driven_teeth, motor_teeth, diameter_mm }).then(setRotaryRes).catch((e) => notify(String(e), true));
          }}
          onClose={() => setShowMachineModal(false)}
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
              <div className="stat-cell">V / F10 / B / F5 : Seleção / Nós / Bézier / Mão Livre</div>
              <div className="stat-cell">F6 / F7 / Y / F8 : Retângulo / Elipse / Estrela / Texto</div>
              <div className="stat-cell">2º Clique no Objeto : Girar (setas) / Skew + Pivô</div>
              <div className="stat-cell">P / L / R / T / B / C / E : Alinhamentos Corel</div>
              <div className="stat-cell">Ctrl+D / + : Duplicar (com passo / no lugar)</div>
              <div className="stat-cell">Ctrl+G / U / L / K / Q : Agrupar / Combinar / Curvas</div>
              <div className="stat-cell">Arrastar da Régua : Criar Guia · Arrastar p/ Régua: Apagar</div>
              <div className="stat-cell">Setas (+Shift) / F4 : Nudge mm / Enquadrar Mesa</div>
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

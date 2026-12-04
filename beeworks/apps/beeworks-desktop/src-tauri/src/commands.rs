use bw_app::{
    Add3PointsReq, AddBezierPathReq, AddCommonShapeReq, AddEllipseModeReq, AddEllipseReq,
    AddFreehandReq, AddGridReq, AddImpactReq, AddLineReq, AddPolygonReq, AddRectReq,
    AddSpiralReq, AddStarPolygonReq, AddVectorTextReq, AlignReq, AppState, ArrayCircularReq,
    ArrayRectReq, AssignLayerReq, BooleanReq, CalPulseReq, CalRotaryReq, CamRunReq,
    CommitNodeEditReq, CompiledSummaryDto, CornerRadii4Req, CornerRadiusReq, CreateTabReq,
    CreateTemplateReq, DeleteInternalDocReq, DiffBackupReq, DistributeReq, DuplicateReq,
    EntityFlagsReq, EntityNodesDto, ExportDocReq, ExportToPathReq, ExportedFileDto,
    FilletCornersReq, GuardedMachineActionReq, HardwareProbeDto, HardwareProbeReq, ImportBytesReq,
    ImportPathReq,
    InternalDocDto, LoadProjectBwReq, LoadProjectPathReq, LoadedProjectDto, MachineBackupDto,
    MachineConnectReq, MachineStatusDto, MirrorReq, MoveCanvasDimReq, MoveLayerReq,
    MoveNodesBatchReq, NodeTopologyReq, OffsetCopiesReq, OffsetReq, PasteReq,
    PulseCalibrationDto, QuickConstraintReq, RecentFileEntry, RegisterDiffDto, RenameEntityReq,
    RotaryCalibrationDto, SafeWriteRegisterReq, SaveProjectBwReq, SaveProjectPathReq,
    SerialPortDto, SetBedSizeReq, SetBoundsReq, SketchCircleReq, SketchDimEditReq, SketchLineReq,
    SketchVariableReq, SmartDimReq, ToggleLayerOutputReq, TransformReq, UpdateLayerReq,
    UpdateRasterPipelineReq, UpsertCanvasDimReq, WorkspaceSnapshot,
};
use std::sync::Mutex;
use tauri::State;

#[tauri::command]
pub fn get_workspace(state: State<'_, Mutex<AppState>>) -> Result<WorkspaceSnapshot, String> {
    let guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.snapshot())
}

#[tauri::command]
pub fn create_tab(
    state: State<'_, Mutex<AppState>>,
    req: CreateTabReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.create_tab(req))
}

#[tauri::command]
pub fn switch_tab(
    state: State<'_, Mutex<AppState>>,
    tab_id: u64,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.switch_tab(tab_id)
}

#[tauri::command]
pub fn close_tab(
    state: State<'_, Mutex<AppState>>,
    tab_id: u64,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.close_tab(tab_id)
}

#[tauri::command]
pub fn new_document(
    state: State<'_, Mutex<AppState>>,
    name: String,
    bed_w: f64,
    bed_h: f64,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.new_document(name, bed_w, bed_h))
}

#[tauri::command]
pub fn set_bed_size(
    state: State<'_, Mutex<AppState>>,
    req: SetBedSizeReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.set_bed_size(req)
}

#[tauri::command]
pub fn add_rectangle(
    state: State<'_, Mutex<AppState>>,
    req: AddRectReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_rectangle(req)
}

#[tauri::command]
pub fn add_ellipse(
    state: State<'_, Mutex<AppState>>,
    req: AddEllipseReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_ellipse(req)
}

#[tauri::command]
pub fn add_polygon(
    state: State<'_, Mutex<AppState>>,
    req: AddPolygonReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_polygon(req)
}

#[tauri::command]
pub fn add_line(
    state: State<'_, Mutex<AppState>>,
    req: AddLineReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_line(req)
}

#[tauri::command]
pub fn delete_entities(
    state: State<'_, Mutex<AppState>>,
    ids: Vec<u64>,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.delete_entities(&ids))
}

#[tauri::command]
pub fn copy_selection(
    state: State<'_, Mutex<AppState>>,
    ids: Vec<u64>,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.copy_selection(&ids)
}

#[tauri::command]
pub fn paste_clipboard(
    state: State<'_, Mutex<AppState>>,
    req: PasteReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.paste_clipboard(req)
}

#[tauri::command]
pub fn duplicate_selection(
    state: State<'_, Mutex<AppState>>,
    req: DuplicateReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.duplicate_selection(req)
}

#[tauri::command]
pub fn group_selection(
    state: State<'_, Mutex<AppState>>,
    ids: Vec<u64>,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.group_selection(&ids)
}

#[tauri::command]
pub fn ungroup_selection(
    state: State<'_, Mutex<AppState>>,
    ids: Vec<u64>,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.ungroup_selection(&ids))
}

#[tauri::command]
pub fn combine_selection(
    state: State<'_, Mutex<AppState>>,
    ids: Vec<u64>,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.combine_selection(&ids)
}

#[tauri::command]
pub fn break_apart_selection(
    state: State<'_, Mutex<AppState>>,
    id: u64,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.break_apart_selection(id)
}

#[tauri::command]
pub fn transform_selection(
    state: State<'_, Mutex<AppState>>,
    req: TransformReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.transform_selection(req)
}

#[tauri::command]
pub fn set_selection_bounds(
    state: State<'_, Mutex<AppState>>,
    req: SetBoundsReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.set_selection_bounds(req)
}

#[tauri::command]
pub fn mirror_selection(
    state: State<'_, Mutex<AppState>>,
    req: MirrorReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.mirror_selection(req)
}

#[tauri::command]
pub fn apply_corner_radius(
    state: State<'_, Mutex<AppState>>,
    req: CornerRadiusReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.apply_corner_radius(req)
}

#[tauri::command]
pub fn align_selection(
    state: State<'_, Mutex<AppState>>,
    req: AlignReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.align_selection(req)
}

#[tauri::command]
pub fn boolean_selection(
    state: State<'_, Mutex<AppState>>,
    req: BooleanReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.boolean_selection(req)
}

#[tauri::command]
pub fn offset_selection(
    state: State<'_, Mutex<AppState>>,
    req: OffsetReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.offset_selection(req)
}

#[tauri::command]
pub fn assign_layer(
    state: State<'_, Mutex<AppState>>,
    req: AssignLayerReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.assign_layer(req))
}

#[tauri::command]
pub fn update_layer_params(
    state: State<'_, Mutex<AppState>>,
    req: UpdateLayerReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.update_layer_params(req)
}

#[tauri::command]
pub fn move_layer_order(
    state: State<'_, Mutex<AppState>>,
    req: MoveLayerReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.move_layer_order(req)
}

#[tauri::command]
pub fn toggle_layer_output(
    state: State<'_, Mutex<AppState>>,
    req: ToggleLayerOutputReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.toggle_layer_output(req)
}

#[tauri::command]
pub fn set_entity_flags(
    state: State<'_, Mutex<AppState>>,
    req: EntityFlagsReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.set_entity_flags(req)
}

#[tauri::command]
pub fn undo_action(state: State<'_, Mutex<AppState>>) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.undo())
}

#[tauri::command]
pub fn redo_action(state: State<'_, Mutex<AppState>>) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.redo())
}

#[tauri::command]
pub fn import_bytes_doc(
    state: State<'_, Mutex<AppState>>,
    req: ImportBytesReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.import_bytes_doc(req)
}

#[tauri::command]
pub fn import_file_doc(
    state: State<'_, Mutex<AppState>>,
    req: ImportPathReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.import_file_doc(req)
}

#[tauri::command]
pub fn export_svg_string(state: State<'_, Mutex<AppState>>) -> Result<String, String> {
    let guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.export_svg_string()
}

#[tauri::command]
pub fn run_cam_plan(
    state: State<'_, Mutex<AppState>>,
    req: CamRunReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.run_cam_plan(req))
}

#[tauri::command]
pub fn auto_fix_geometry(
    state: State<'_, Mutex<AppState>>,
) -> Result<(usize, WorkspaceSnapshot), String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.auto_fix_geometry()
}

#[tauri::command]
pub fn compile_current_job(
    state: State<'_, Mutex<AppState>>,
) -> Result<CompiledSummaryDto, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.compile_current_job()
}

#[tauri::command]
pub fn scan_serial_ports() -> Result<Vec<SerialPortDto>, String> {
    AppState::scan_serial_ports()
}

#[tauri::command]
pub fn probe_hardware(req: HardwareProbeReq) -> Result<HardwareProbeDto, String> {
    AppState::probe_hardware(&req)
}

#[tauri::command]
pub fn calc_pulse_calibration(req: CalPulseReq) -> Result<PulseCalibrationDto, String> {
    AppState::calc_pulse(&req)
}

#[tauri::command]
pub fn calc_rotary_calibration(req: CalRotaryReq) -> Result<RotaryCalibrationDto, String> {
    AppState::calc_rotary(&req)
}

#[tauri::command]
pub fn get_entity_nodes(
    state: State<'_, Mutex<AppState>>,
    entity_id: u64,
) -> Result<EntityNodesDto, String> {
    let guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.get_entity_nodes(entity_id)
}

#[tauri::command]
pub fn commit_node_edit(
    state: State<'_, Mutex<AppState>>,
    req: CommitNodeEditReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.commit_node_edit(req)
}

#[tauri::command]
pub fn node_topology_op(
    state: State<'_, Mutex<AppState>>,
    req: NodeTopologyReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.node_topology_op(req)
}

#[tauri::command]
pub fn add_bezier_path(
    state: State<'_, Mutex<AppState>>,
    req: AddBezierPathReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_bezier_path(req)
}

#[tauri::command]
pub fn add_freehand_path(
    state: State<'_, Mutex<AppState>>,
    req: AddFreehandReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_freehand_path(req)
}

#[tauri::command]
pub fn add_star_polygon(
    state: State<'_, Mutex<AppState>>,
    req: AddStarPolygonReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_star_polygon(req)
}

#[tauri::command]
pub fn add_ellipse_mode(
    state: State<'_, Mutex<AppState>>,
    req: AddEllipseModeReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_ellipse_mode(req)
}

#[tauri::command]
pub fn add_vector_text(
    state: State<'_, Mutex<AppState>>,
    req: AddVectorTextReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_vector_text(req)
}

#[tauri::command]
pub fn add_rect_3_points(
    state: State<'_, Mutex<AppState>>,
    req: Add3PointsReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_rect_3_points(req)
}

#[tauri::command]
pub fn add_ellipse_3_points(
    state: State<'_, Mutex<AppState>>,
    req: Add3PointsReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_ellipse_3_points(req)
}

#[tauri::command]
pub fn add_spiral(
    state: State<'_, Mutex<AppState>>,
    req: AddSpiralReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_spiral(req)
}

#[tauri::command]
pub fn add_common_shape(
    state: State<'_, Mutex<AppState>>,
    req: AddCommonShapeReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_common_shape(req)
}

#[tauri::command]
pub fn add_graph_paper(
    state: State<'_, Mutex<AppState>>,
    req: AddGridReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_graph_paper(req)
}

#[tauri::command]
pub fn add_table_grid(
    state: State<'_, Mutex<AppState>>,
    req: AddGridReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_table_grid(req)
}

#[tauri::command]
pub fn add_impact(
    state: State<'_, Mutex<AppState>>,
    req: AddImpactReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_impact(req)
}

#[tauri::command]
pub fn list_system_fonts(
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<String>, String> {
    let guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.list_system_fonts())
}

#[tauri::command]
pub fn apply_corner_radii_4(
    state: State<'_, Mutex<AppState>>,
    req: CornerRadii4Req,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.apply_corner_radii_4(req)
}

#[tauri::command]
pub fn convert_to_curves(
    state: State<'_, Mutex<AppState>>,
    ids: Vec<u64>,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.convert_to_curves(&ids))
}

#[tauri::command]
pub fn move_nodes_batch(
    state: State<'_, Mutex<AppState>>,
    req: MoveNodesBatchReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.move_nodes_batch(req)
}

#[tauri::command]
pub fn fillet_entity_corners(
    state: State<'_, Mutex<AppState>>,
    req: FilletCornersReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.fillet_entity_corners(req)
}

#[tauri::command]
pub fn add_bspline(
    state: State<'_, Mutex<AppState>>,
    req: bw_app::AddBSplineReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_bspline(req)
}

#[tauri::command]
pub fn update_bspline(
    state: State<'_, Mutex<AppState>>,
    req: bw_app::UpdateBSplineReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.update_bspline(req)
}

#[tauri::command]
pub fn extend_bspline(
    state: State<'_, Mutex<AppState>>,
    req: bw_app::ExtendBSplineReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.extend_bspline(req)
}

#[tauri::command]
pub fn update_common_shape_params(
    state: State<'_, Mutex<AppState>>,
    req: bw_app::UpdateCommonShapeReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.update_common_shape_params(req)
}

#[tauri::command]
pub fn update_impact_params(
    state: State<'_, Mutex<AppState>>,
    req: bw_app::UpdateImpactReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.update_impact_params(req)
}

#[tauri::command]
pub fn set_corner_rounding(
    state: State<'_, Mutex<AppState>>,
    req: bw_app::SetCornerRoundingReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.set_corner_rounding(req)
}

#[tauri::command]
pub fn set_corner_rounding_detail(
    state: State<'_, Mutex<AppState>>,
    req: bw_app::SetCornerRoundingDetailReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.set_corner_rounding_detail(req)
}

#[tauri::command]
pub fn export_document(
    state: State<'_, Mutex<AppState>>,
    req: ExportDocReq,
) -> Result<ExportedFileDto, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.export_document(req)
}

#[tauri::command]
pub fn export_document_to_path(
    state: State<'_, Mutex<AppState>>,
    req: ExportToPathReq,
) -> Result<ExportedFileDto, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.export_document_to_path(req)
}

#[tauri::command]
pub fn toggle_construction(
    state: State<'_, Mutex<AppState>>,
    ids: Vec<u64>,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.toggle_construction(&ids))
}

#[tauri::command]
pub fn create_or_open_sketch(
    state: State<'_, Mutex<AppState>>,
    preset_plate: bool,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.create_or_open_sketch(preset_plate))
}

#[tauri::command]
pub fn close_sketch(state: State<'_, Mutex<AppState>>) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.close_sketch())
}

#[tauri::command]
pub fn add_sketch_line(
    state: State<'_, Mutex<AppState>>,
    req: SketchLineReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.add_sketch_line(req))
}

#[tauri::command]
pub fn add_sketch_circle(
    state: State<'_, Mutex<AppState>>,
    req: SketchCircleReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.add_sketch_circle(req))
}

#[tauri::command]
pub fn add_sketch_constraint(
    state: State<'_, Mutex<AppState>>,
    constraint: bw_cad::SketchConstraint,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_sketch_constraint(constraint)
}

#[tauri::command]
pub fn add_smart_dimension(
    state: State<'_, Mutex<AppState>>,
    req: SmartDimReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.add_smart_dimension(req)
}

#[tauri::command]
pub fn edit_dimension_expression(
    state: State<'_, Mutex<AppState>>,
    req: SketchDimEditReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.edit_dimension_expression(req)
}

#[tauri::command]
pub fn upsert_sketch_variable(
    state: State<'_, Mutex<AppState>>,
    req: SketchVariableReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.upsert_sketch_variable(req)
}

#[tauri::command]
pub fn delete_sketch_variable(
    state: State<'_, Mutex<AppState>>,
    name: String,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.delete_sketch_variable(&name))
}

#[tauri::command]
pub fn solve_and_sync_sketch(state: State<'_, Mutex<AppState>>) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.solve_and_sync_sketch())
}

#[tauri::command]
pub fn upsert_canvas_dimension(
    state: State<'_, Mutex<AppState>>,
    req: UpsertCanvasDimReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.upsert_canvas_dimension(req)
}

#[tauri::command]
pub fn move_canvas_dimension(
    state: State<'_, Mutex<AppState>>,
    req: MoveCanvasDimReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.move_canvas_dimension(req))
}

#[tauri::command]
pub fn delete_canvas_dimension(
    state: State<'_, Mutex<AppState>>,
    id: u64,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.delete_canvas_dimension(id))
}

#[tauri::command]
pub fn upsert_global_var(
    state: State<'_, Mutex<AppState>>,
    req: SketchVariableReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.upsert_global_var(req)
}

#[tauri::command]
pub fn delete_global_var(
    state: State<'_, Mutex<AppState>>,
    name: String,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.delete_global_var(&name))
}

#[tauri::command]
pub fn apply_quick_constraint(
    state: State<'_, Mutex<AppState>>,
    req: QuickConstraintReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.apply_quick_constraint(req)
}

#[tauri::command]
pub fn save_project_bw(
    state: State<'_, Mutex<AppState>>,
    req: SaveProjectBwReq,
) -> Result<ExportedFileDto, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.save_project_bw(req)
}

#[tauri::command]
pub fn load_project_bw(
    state: State<'_, Mutex<AppState>>,
    req: LoadProjectBwReq,
) -> Result<LoadedProjectDto, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.load_project_bw(req)
}

#[tauri::command]
pub fn save_project_bw_to_path(
    state: State<'_, Mutex<AppState>>,
    req: SaveProjectPathReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.save_project_bw_to_path(req)
}

#[tauri::command]
pub fn load_project_bw_from_path(
    state: State<'_, Mutex<AppState>>,
    req: LoadProjectPathReq,
) -> Result<LoadedProjectDto, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.load_project_bw_from_path(req)
}

#[tauri::command]
pub fn list_recent_files(
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<RecentFileEntry>, String> {
    let guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.list_recent_files())
}

#[tauri::command]
pub fn toggle_pin_recent_file(
    state: State<'_, Mutex<AppState>>,
    path: String,
) -> Result<Vec<RecentFileEntry>, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.toggle_pin_recent_file(&path)
}

#[tauri::command]
pub fn remove_recent_file(
    state: State<'_, Mutex<AppState>>,
    path: String,
) -> Result<Vec<RecentFileEntry>, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.remove_recent_file(&path)
}

#[tauri::command]
pub fn create_template_document(
    state: State<'_, Mutex<AppState>>,
    req: CreateTemplateReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.create_template_document(req)
}

#[tauri::command]
pub fn distribute_selection(
    state: State<'_, Mutex<AppState>>,
    req: DistributeReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.distribute_selection(req)
}

#[tauri::command]
pub fn auto_boundary_selection(
    state: State<'_, Mutex<AppState>>,
    ids: Vec<u64>,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.auto_boundary_selection(&ids)
}

#[tauri::command]
pub fn array_rect_selection(
    state: State<'_, Mutex<AppState>>,
    req: ArrayRectReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.array_rect_selection(req)
}

#[tauri::command]
pub fn array_circular_selection(
    state: State<'_, Mutex<AppState>>,
    req: ArrayCircularReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.array_circular_selection(req)
}

#[tauri::command]
pub fn offset_copies_selection(
    state: State<'_, Mutex<AppState>>,
    req: OffsetCopiesReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.offset_copies_selection(req)
}

#[tauri::command]
pub fn rename_entity(
    state: State<'_, Mutex<AppState>>,
    req: RenameEntityReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.rename_entity(req)
}

#[tauri::command]
pub fn update_raster_pipeline(
    state: State<'_, Mutex<AppState>>,
    req: UpdateRasterPipelineReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.update_raster_pipeline(req)
}

#[tauri::command]
pub fn machine_connect_readonly(
    state: State<'_, Mutex<AppState>>,
    req: MachineConnectReq,
) -> Result<MachineStatusDto, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.machine_connect_readonly(req)
}

#[tauri::command]
pub fn machine_disconnect(
    state: State<'_, Mutex<AppState>>,
) -> Result<MachineStatusDto, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.machine_disconnect())
}

#[tauri::command]
pub fn machine_status(state: State<'_, Mutex<AppState>>) -> Result<MachineStatusDto, String> {
    let guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.machine_status())
}

#[tauri::command]
pub fn machine_capture_backup(
    state: State<'_, Mutex<AppState>>,
    label: Option<String>,
) -> Result<MachineBackupDto, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.machine_capture_backup(label)
}

#[tauri::command]
pub fn machine_diff_backup(
    state: State<'_, Mutex<AppState>>,
    req: DiffBackupReq,
) -> Result<Vec<RegisterDiffDto>, String> {
    let guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.machine_diff_backup(req)
}

#[tauri::command]
pub fn machine_write_register_safe(
    state: State<'_, Mutex<AppState>>,
    req: SafeWriteRegisterReq,
) -> Result<MachineStatusDto, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.machine_write_register_safe(req)
}

#[tauri::command]
pub fn machine_execute_guarded(
    state: State<'_, Mutex<AppState>>,
    req: GuardedMachineActionReq,
) -> Result<MachineStatusDto, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.machine_execute_guarded(req)
}

#[tauri::command]
pub fn machine_list_internal_docs(
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<InternalDocDto>, String> {
    let guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.machine_list_internal_docs())
}

#[tauri::command]
pub fn machine_delete_internal_doc(
    state: State<'_, Mutex<AppState>>,
    req: DeleteInternalDocReq,
) -> Result<Vec<InternalDocDto>, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.machine_delete_internal_doc(req)
}

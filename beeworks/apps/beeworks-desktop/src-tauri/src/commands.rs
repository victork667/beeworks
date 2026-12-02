use crate::state::{
    AddEllipseReq, AddLineReq, AddPolygonReq, AddRectReq, AlignReq, AppState, AssignLayerReq,
    BooleanReq, CalPulseReq, CalRotaryReq, CamRunReq, CompiledSummaryDto, HardwareProbeDto,
    HardwareProbeReq, ImportBytesReq, ImportPathReq, OffsetReq, PulseCalibrationDto,
    RotaryCalibrationDto, SerialPortDto, TransformReq, UpdateLayerReq, WorkspaceSnapshot,
};
use std::sync::Mutex;
use tauri::State;

#[tauri::command]
pub fn get_workspace(state: State<'_, Mutex<AppState>>) -> Result<WorkspaceSnapshot, String> {
    let guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    Ok(guard.snapshot())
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
pub fn transform_selection(
    state: State<'_, Mutex<AppState>>,
    req: TransformReq,
) -> Result<WorkspaceSnapshot, String> {
    let mut guard = state.lock().map_err(|_| "Estado interno bloqueado".to_string())?;
    guard.transform_selection(req)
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

pub mod commands;
pub mod state;

use state::AppState;
use std::sync::Mutex;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(AppState::new_demo()))
        .invoke_handler(tauri::generate_handler![
            commands::get_workspace,
            commands::new_document,
            commands::add_rectangle,
            commands::add_ellipse,
            commands::add_polygon,
            commands::add_line,
            commands::delete_entities,
            commands::transform_selection,
            commands::align_selection,
            commands::boolean_selection,
            commands::offset_selection,
            commands::assign_layer,
            commands::update_layer_params,
            commands::undo_action,
            commands::redo_action,
            commands::import_bytes_doc,
            commands::import_file_doc,
            commands::run_cam_plan,
            commands::auto_fix_geometry,
            commands::compile_current_job,
            commands::scan_serial_ports,
            commands::probe_hardware,
            commands::calc_pulse_calibration,
            commands::calc_rotary_calibration,
        ])
        .run(tauri::generate_context!())
        .expect("error while running BeeWorks desktop application");
}

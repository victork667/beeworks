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
            commands::create_tab,
            commands::switch_tab,
            commands::close_tab,
            commands::new_document,
            commands::set_bed_size,
            commands::add_rectangle,
            commands::add_ellipse,
            commands::add_polygon,
            commands::add_line,
            commands::delete_entities,
            commands::copy_selection,
            commands::paste_clipboard,
            commands::duplicate_selection,
            commands::group_selection,
            commands::ungroup_selection,
            commands::combine_selection,
            commands::break_apart_selection,
            commands::transform_selection,
            commands::set_selection_bounds,
            commands::mirror_selection,
            commands::apply_corner_radius,
            commands::align_selection,
            commands::boolean_selection,
            commands::offset_selection,
            commands::assign_layer,
            commands::update_layer_params,
            commands::move_layer_order,
            commands::toggle_layer_output,
            commands::set_entity_flags,
            commands::undo_action,
            commands::redo_action,
            commands::import_bytes_doc,
            commands::import_file_doc,
            commands::export_svg_string,
            commands::run_cam_plan,
            commands::auto_fix_geometry,
            commands::compile_current_job,
            commands::scan_serial_ports,
            commands::probe_hardware,
            commands::calc_pulse_calibration,
            commands::calc_rotary_calibration,
            commands::get_entity_nodes,
            commands::commit_node_edit,
            commands::node_topology_op,
            commands::add_bezier_path,
            commands::add_freehand_path,
            commands::add_star_polygon,
            commands::add_ellipse_mode,
            commands::add_vector_text,
            commands::apply_corner_radii_4,
            commands::convert_to_curves,
        ])
        .run(tauri::generate_context!())
        .expect("error while running BeeWorks desktop application");
}

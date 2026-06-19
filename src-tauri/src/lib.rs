mod compositing;
mod doc;
mod io;
mod ipc;
mod selection;

use doc::DocumentState;
use std::sync::Mutex;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(DocumentState(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![
            ipc::open_image,
            ipc::get_state,
            ipc::flood_fill,
            ipc::get_selection_mask,
            ipc::deselect,
            ipc::apply_effect,
            ipc::toggle_layer_visibility,
            ipc::delete_layer,
            ipc::reorder_layer,
            ipc::select_active_layer,
            ipc::update_layer_params,
            ipc::undo,
            ipc::redo,
            ipc::has_transparency,
            ipc::export_image,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

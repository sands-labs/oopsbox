mod commands;
mod folders;
mod storage;
mod vault;

use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(commands::Session::default()))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![
            commands::box_folder,
            commands::pick_import,
            commands::unlock,
            commands::lock,
            commands::touch,
            commands::list_entries,
            commands::details,
            commands::save_entry,
            commands::delete_entry,
            commands::copy_field,
            commands::export_vault,
            commands::generate_password
        ])
        .setup(|app| {
            commands::start_timer(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                commands::close(window.app_handle());
            }
        })
        .run(tauri::generate_context!())
        .expect("OopsBox startup failed");
}

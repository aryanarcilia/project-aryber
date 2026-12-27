mod cleaner;
mod hardware;
mod limits;
mod metadata;

use metadata::types::{MetadataResult, RemoveRequest};

// Bound peak memory even during rapid drops and manual refreshes.
static METADATA_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

#[tauri::command]
async fn read_metadata(path: String) -> Result<MetadataResult, String> {
    let large = tauri::async_runtime::spawn_blocking({
        let path = path.clone();
        move || std::fs::symlink_metadata(path).is_ok_and(|m| m.len() >= 64 * 1024 * 1024)
    })
    .await
    .map_err(|e| e.to_string())?;
    let permit = METADATA_SLOTS
        .acquire_many(if large { 2 } else { 1 })
        .await
        .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        metadata::read_metadata(&path).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn remove_metadata_fields(req: RemoveRequest) -> Result<String, String> {
    let permit = METADATA_SLOTS
        .acquire_many(2)
        .await
        .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        metadata::remove_fields(&req).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(cleaner::Cleaner::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            hardware::hardware_control,
            hardware::read_sensors,
            read_metadata,
            remove_metadata_fields,
            cleaner::capcut::capcut_scan,
            cleaner::capcut::capcut_compare,
            cleaner::capcut::capcut_backup,
            cleaner::capcut::capcut_trash,
            cleaner::capcut::capcut_preview,
            cleaner::scan_directory,
            cleaner::browse_folders,
            cleaner::cancel_job,
            cleaner::check_usage,
            cleaner::trash_items,
            cleaner::mac::open_disk_settings,
            cleaner::mac::startup_storage,
            cleaner::get_default_patterns,
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" && window.hide().is_ok() {
                    api.prevent_close();
                }
            }
        })
        .setup(|app| {
            hardware::install_menu(app.handle());
            // At login Aryber stays in the menu bar until the user opens it.
            if !std::env::args().any(|arg| arg == "--login") {
                hardware::reveal(app.handle(), None);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            tauri::RunEvent::Reopen { .. } => hardware::reveal(app, None),
            tauri::RunEvent::ExitRequested { api, .. } => {
                if hardware::call("prepareQuit", "").is_ok_and(|v| v["pending"] == true) {
                    api.prevent_exit();
                }
            }
            _ => {}
        });
}

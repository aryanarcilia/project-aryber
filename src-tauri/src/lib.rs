mod cleaner;
mod limits;
mod metadata;

use metadata::types::{MetadataResult, RemoveRequest};

#[tauri::command]
fn read_metadata(path: String) -> Result<MetadataResult, String> {
    metadata::read_metadata(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_metadata_fields(req: RemoveRequest) -> Result<String, String> {
    metadata::remove_fields(&req).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            read_metadata,
            remove_metadata_fields,
            cleaner::scan_directory,
            cleaner::get_item_size,
            cleaner::delete_items,
            cleaner::get_default_patterns,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

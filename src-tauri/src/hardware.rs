use serde_json::Value;
use std::ffi::{c_char, CStr, CString};

extern "C" {
    fn aryber_hardware(action: *const c_char, payload: *const c_char) -> *mut c_char;
    fn aryber_free(value: *mut c_char);
}

pub fn call(action: &str, payload: &str) -> Result<Value, String> {
    let action = CString::new(action).map_err(|e| e.to_string())?;
    let payload = CString::new(payload).map_err(|e| e.to_string())?;
    // Swift returns an owned, NUL-terminated JSON buffer or null on encoding error.
    unsafe {
        let ptr = aryber_hardware(action.as_ptr(), payload.as_ptr());
        if ptr.is_null() {
            return Err("Could not read hardware status".into());
        }
        let result =
            serde_json::from_slice(CStr::from_ptr(ptr).to_bytes()).map_err(|e| e.to_string());
        aryber_free(ptr);
        result
    }
}

#[tauri::command]
pub fn hardware_control(action: String, payload: Option<Value>) -> Result<Value, String> {
    match action.as_str() {
        "display" | "displayOn" | "displayOff" | "displayKeep" | "status" | "install" | "auto"
        | "apply" | "login" | "loginSet" => call(&action, &payload.unwrap_or(Value::Null).to_string()),
        _ => Err("Unsupported command".into()),
    }
}

#[tauri::command]
pub async fn read_sensors() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| call("sample", ""))
        .await
        .map_err(|e| e.to_string())?
}

use std::sync::OnceLock;
use tauri::{AppHandle, Emitter, Manager};

static APP: OnceLock<AppHandle> = OnceLock::new();

extern "C" {
    fn aryber_install_menu(route: extern "C" fn(i32));
}

pub fn install_menu(app: &AppHandle) {
    if APP.set(app.clone()).is_ok() {
        // The function pointer has process lifetime. AppKit owns the menu.
        unsafe { aryber_install_menu(menu_action) }
    }
}

pub fn reveal(app: &AppHandle, page: Option<&str>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        if let Some(page) = page {
            let _ = window.emit("aryber:navigate", page);
        }
    }
}

extern "C" fn menu_action(action: i32) {
    let Some(app) = APP.get() else { return };
    match action {
        0 => reveal(app, None),
        1 => reveal(app, Some("fans")),
        2 => reveal(app, Some("display")),
        3 => app.exit(0),
        _ => {}
    }
}

//! Tauri shell: exposes the commands of `idearm-contract` and maps the domain
//! crates to the wire types. No domain logic lives here.

use idearm_contract::AppInfo;

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo { name: "IDEARM".into(), version: env!("CARGO_PKG_VERSION").into() }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

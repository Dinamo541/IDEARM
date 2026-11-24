//! Tauri shell: exposes the commands of `idearm-contract` and maps the domain
//! crates to the wire types. No domain logic lives here.
//!
//! Served so far: opening a project and its files, building, running and
//! debugging. Every other command of the contract is still rejected.

mod composition;
mod project;
mod tasks;
mod wire;

use std::collections::HashMap;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use idearm_contract::AppInfo;

use composition::Composition;

/// What the commands share: the composed services and the tasks that are running.
pub struct Backend {
    services: Composition,
    next_task: AtomicU32,
    tasks: Mutex<HashMap<u32, tasks::Task>>,
}

type Shared<'a> = tauri::State<'a, Arc<Backend>>;

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo { name: "IDEARM".into(), version: env!("CARGO_PKG_VERSION").into() }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let backend =
        Arc::new(Backend { services: Composition::system(), next_task: AtomicU32::new(1), tasks: Mutex::default() });
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(backend)
        .invoke_handler(tauri::generate_handler![
            app_info,
            project::open_project,
            project::list_directory,
            project::read_file,
            project::write_file,
            tasks::build_project,
            tasks::run_project,
            tasks::stop_task,
            tasks::send_program_input,
            tasks::debug_start,
            tasks::debug_continue,
            tasks::debug_step_into,
            tasks::debug_step_over,
            tasks::debug_step_out,
            tasks::debug_pause,
            tasks::debug_capabilities,
            tasks::debug_memory_addressing,
            tasks::debug_registers,
            tasks::debug_read_memory,
            tasks::debug_stack,
            tasks::debug_call_stack,
            tasks::debug_disassemble,
            tasks::list_breakpoints,
            tasks::toggle_breakpoint,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

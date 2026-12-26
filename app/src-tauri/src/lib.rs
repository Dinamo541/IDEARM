//! Tauri shell: exposes the commands of `idearm-contract`. `commands` holds what Tauri calls and `backend`
//! what each command does.
//!
//! Every command the contract names is served; `tests/backend.rs` fails when one is added without being
//! registered here.

mod backend;
mod commands;
mod startup;
mod window_chrome;
mod window_placement;

use std::sync::Arc;

use backend::Backend;
use backend::composition::Composition;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    startup::begin();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(Backend::new(Composition::system())))
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                window_chrome::install(&window);
                window_placement::install(&window);
                // Last: the window is placed and sized while it is still hidden.
                startup::install(&window);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::open_project,
            commands::list_directory,
            commands::read_file,
            commands::write_file,
            commands::project_options,
            commands::create_project,
            commands::survey_folder,
            commands::set_up_folder,
            commands::get_project_properties,
            commands::save_project_properties,
            commands::check_entry_name,
            commands::create_entry,
            commands::rename_entry,
            commands::trash_available,
            commands::delete_entry,
            commands::watch_project,
            commands::lint_document,
            commands::complete,
            commands::hover,
            commands::outline,
            commands::definition,
            commands::references,
            commands::build_project,
            commands::run_project,
            commands::clean_project,
            commands::package_project,
            commands::stop_task,
            commands::send_program_input,
            commands::describe_run_target,
            commands::remember_run_choice,
            commands::build_file,
            commands::run_file,
            commands::debug_file,
            commands::debug_start,
            commands::debug_continue,
            commands::debug_step_into,
            commands::debug_step_over,
            commands::debug_step_out,
            commands::debug_pause,
            commands::debug_capabilities,
            commands::debug_memory_addressing,
            commands::debug_registers,
            commands::debug_read_memory,
            commands::debug_stack,
            commands::debug_call_stack,
            commands::debug_disassemble,
            commands::list_breakpoints,
            commands::toggle_breakpoint,
            commands::set_breakpoint_enabled,
            commands::clear_breakpoints,
            commands::debug_evaluate,
            commands::search_knowledge,
            commands::knowledge_entry,
            commands::browse_knowledge,
            commands::knowledge_sources,
            commands::open_example,
            commands::list_recent_items,
            commands::add_recent_item,
            commands::remember_opened_file,
            commands::remove_recent_item,
            commands::clear_recent_items,
            commands::load_session,
            commands::save_session,
            commands::list_tools,
            commands::rescan_tools,
            commands::add_tools_folder,
            commands::terminal_start,
            commands::terminal_write,
            commands::terminal_resize,
            commands::terminal_close,
            commands::set_maximize_button_bounds,
            commands::set_window_background,
            commands::startup_painted,
            commands::startup_ready,
            commands::startup_presented,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

mod commands;
mod controller;
mod diagnostics;
mod export;
mod history;
mod import;
mod models;
mod network;
mod paths;
mod rules;
mod runtime;
#[cfg(windows)]
mod security;
#[cfg(target_os = "macos")]
#[path = "security_macos.rs"]
mod security;
mod service_client;
#[cfg(windows)]
mod single_instance;
#[cfg(target_os = "macos")]
#[path = "single_instance_macos.rs"]
mod single_instance;
mod store;
mod subscription;
mod timeouts;
mod tray;
mod updates;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if !single_instance::acquire() {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let runtime = runtime::AppRuntime::new(app.handle().clone())?;
            app.manage(runtime.clone());
            tray::setup(app.handle(), runtime.clone())?;
            runtime::setup_window_events(app.handle(), runtime.clone());
            tauri::async_runtime::spawn(async move {
                runtime.initialize().await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            updates::download_update,
            updates::restart_for_update,
            commands::set_vpn,
            commands::set_selection,
            commands::set_sniffing,
            timeouts::set_timeout_notifications,
            timeouts::finish_timeout_notice,
            commands::ensure_service,
            commands::preview_import,
            commands::cancel_import,
            commands::confirm_import,
            commands::import_wireguard_file,
            commands::refresh_service,
            commands::test_node,
            commands::test_all_nodes,
            commands::cancel_node_test_sweep,
            commands::rename_service,
            commands::save_match_group,
            commands::delete_match_group,
            commands::save_ruleset,
            commands::save_routing_export,
            commands::delete_ruleset,
            commands::save_preset,
            commands::delete_preset,
            commands::apply_preset,
            commands::set_history_paused,
            commands::clear_history,
            commands::get_history,
            commands::get_live,
            commands::get_live_rates,
            commands::get_diagnostics,
            commands::save_custom_group,
            commands::delete_custom_group,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Clashfork");
}

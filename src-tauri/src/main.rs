#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod commands;
mod tab_url;
mod browser_identity;
mod error_page;
mod default_browser;
mod downloads;
mod site_permissions;
mod page_theme;
mod site_zoom;
mod page_language;
mod extensions;
mod extension_popup;
mod popup_focus;
#[cfg(windows)]
mod popup_geometry;
mod popup_navigation;
mod feedback_url;
mod stray_windows;
mod tab_snapshot;
mod popup_size;
mod extension_assets;
mod store_crx;
mod store_install;
mod store_page;
mod performance;
mod fullscreen;
mod picture_in_picture;
#[cfg(windows)]
mod mini_geometry;

// Set before creating *any* WebView2 environment, including the main shell.
// Deliberately preserve pre-existing arguments; do not silently reload extensions.
#[cfg(windows)]
fn configure_webview2_arguments() {
    let current_args = std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").unwrap_or_default();
    let silent_flags = "--silent-debugger-extension-api --disable-notifications --disable-background-networking";
    let combined_flags = if current_args.is_empty() {
        silent_flags.to_string()
    } else {
        format!("{} {}", current_args, silent_flags)
    };
    std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", combined_flags);
}
#[cfg(not(windows))]
fn configure_webview2_arguments() {}

fn main() {
    configure_webview2_arguments();
    let builder = tauri::Builder::default();
    // Must be the first plugin: a second launch (e.g. a clicked link) is forwarded to the running window.
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
        default_browser::open_in_running(app, &args);
    }));
    builder
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            use tauri::Manager;
            // The extension uninstall page must never open as a stray window, whichever WebView receives the request.
            if let Some(main)=app.get_webview_window("main"){feedback_url::install_guard(&main,app.handle().clone());}
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            picture_in_picture::video_pip, tab_snapshot::tab_snapshot, fullscreen::set_site_fullscreen, fullscreen::cancel_site_fullscreen, commands::new_tab, commands::navigate, commands::close_tab, commands::resolve_address, commands::search_suggestions,
            commands::show_tab, commands::set_tab_bounds, commands::tab_action, commands::set_page_zoom, commands::set_tab_zoom, commands::set_force_dark,
            commands::get_setting, commands::set_setting, commands::add_bookmark, commands::get_bookmarks,
            commands::ai_set_key, commands::ai_has_key, commands::ai_delete_key,
            commands::ai_chat, commands::vault_list, commands::vault_add, commands::vault_reveal, commands::vault_delete, commands::download_action, downloads::downloads_missing, default_browser::launch_url, default_browser::open_default_apps, commands::download_drag, commands::extension_refresh, commands::extension_install, commands::extension_prepare_store, commands::extension_install_store, commands::extension_cancel_store, commands::extension_toggle, commands::extension_remove, extension_popup::extension_open_popup, commands::get_tab_usage, commands::suspend_background
        ])
        .on_window_event(|window,event| {
            use tauri::{Emitter,Manager};
            if window.label()=="main" {
                if let tauri::WindowEvent::Focused(focused)=event {let _=window.app_handle().emit_to("main","questnet-window-focus",*focused);}
                if let tauri::WindowEvent::CloseRequested{api,..}=event {if picture_in_picture::is_detached(){api.prevent_close();picture_in_picture::close_main_requested(window.app_handle().clone());}}
            } else if window.label()=="questnet-mini-player" {
                if let tauri::WindowEvent::Resized(size)=event {picture_in_picture::round_window(window);picture_in_picture::resize_view(window.app_handle(),*size);}
                if let tauri::WindowEvent::CloseRequested{api,..}=event {api.prevent_close();picture_in_picture::close_requested(window.app_handle().clone());}
            }
        })
        .run(tauri::generate_context!())
        .expect("Ошибка запуска QuestNet");
}

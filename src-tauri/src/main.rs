#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod commands;
mod downloads;
mod site_permissions;
mod page_theme;
mod site_zoom;
mod page_language;
mod extensions;
mod performance;
mod fullscreen;
mod picture_in_picture;
#[cfg(windows)]
mod mini_geometry;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            picture_in_picture::video_pip, fullscreen::set_site_fullscreen, fullscreen::cancel_site_fullscreen, commands::new_tab, commands::navigate, commands::close_tab, commands::resolve_address, commands::search_suggestions,
            commands::show_tab, commands::set_tab_bounds, commands::tab_action, commands::set_page_zoom, commands::set_tab_zoom, commands::set_force_dark,
            commands::get_setting, commands::set_setting, commands::add_bookmark, commands::get_bookmarks,
            commands::ai_set_key, commands::ai_has_key, commands::ai_delete_key,
            commands::ai_chat, commands::vault_list, commands::vault_add, commands::vault_reveal, commands::vault_delete, commands::download_action, commands::download_drag, commands::extension_refresh, commands::extension_install, commands::extension_toggle, commands::get_tab_usage, commands::suspend_background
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

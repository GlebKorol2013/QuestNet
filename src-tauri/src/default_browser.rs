//! Support for being the Windows default browser: links passed on the command
//! line and a shortcut to the Windows "Default apps" settings page.
use tauri::Webview;
use crate::commands::shell;

/// A link or a local .htm/.html file from the command line (what Windows passes when QuestNet is the default browser).
pub fn target_from_args(args: &[String]) -> Option<String> {
    args.iter().skip(1).find_map(|a| {
        let l = a.to_ascii_lowercase();
        if (l.starts_with("http://") || l.starts_with("https://")) && a.len() <= 2048 { return Some(a.clone()); }
        if (l.ends_with(".html") || l.ends_with(".htm")) && !l.starts_with("file:") {
            let path = std::path::Path::new(a);
            if path.is_absolute() && path.is_file() {
                return tauri::Url::from_file_path(path).ok().map(|u| u.to_string());
            }
        }
        None
    })
}

/// Called in the already running instance when the user opens another link: show the window, open the link as a tab.
pub fn open_in_running(app: &tauri::AppHandle, args: &[String]) {
    use tauri::{Emitter, Manager};
    if let Some(window) = app.get_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    if let Some(url) = target_from_args(args) {
        let _ = app.emit_to("main", "open-site-tab", url);
    }
}

#[tauri::command]
pub fn launch_url(caller: Webview) -> Result<Option<String>, String> {
    shell(&caller)?;
    let args: Vec<String> = std::env::args().collect();
    Ok(target_from_args(&args))
}

#[tauri::command]
pub fn open_default_apps(caller: Webview) -> Result<(), String> {
    shell(&caller)?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", "ms-settings:defaultapps"])
            .creation_flags(0x0800_0000)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    { Err("Доступно только в Windows".into()) }
}

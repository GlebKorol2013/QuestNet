//! Support for being the Windows default browser: links passed on the command
//! line and a shortcut to the Windows "Default apps" settings page.
use tauri::Webview;
use crate::commands::shell;

/// First http(s) URL passed to the program (what Windows does when QuestNet is the default browser).
#[tauri::command]
pub fn launch_url(caller: Webview) -> Result<Option<String>, String> {
    shell(&caller)?;
    Ok(std::env::args().skip(1).find(|a| {
        let l = a.to_ascii_lowercase();
        (l.starts_with("http://") || l.starts_with("https://")) && a.len() <= 2048
    }))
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

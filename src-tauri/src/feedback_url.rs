//! Extension uninstall feedback.
//!
//! Chromium opens the extension author's "uninstall URL" in a new window when
//! an extension is removed. QuestNet never shows that external page: while a
//! removal is in progress every HTTP(S) new-window request is swallowed, and the
//! shell shows its own local feedback tab (see `extension-removed` in app.js).
use std::sync::Mutex;
use std::time::{Duration, Instant};

static REMOVAL: Mutex<Option<Instant>> = Mutex::new(None);
const WINDOW: Duration = Duration::from_secs(45);

/// Called when a removal is requested.
pub fn begin_removal() { if let Ok(mut s) = REMOVAL.lock() { *s = Some(Instant::now()); } }

fn within(now: Instant, started: Option<Instant>) -> bool {
    started.is_some_and(|s| now.checked_duration_since(s).is_some_and(|d| d <= WINDOW))
}

fn http_ok(url: &tauri::Url) -> bool {
    url.as_str().len() <= 4096 && matches!(url.scheme(), "http" | "https") && url.host_str().is_some()
}

/// True if this new-window request is the post-uninstall page and must be dropped.
pub fn capture(url: &tauri::Url) -> bool {
    if !http_ok(url) { return false }
    let Ok(mut s) = REMOVAL.lock() else { return false };
    if within(Instant::now(), *s) { *s = None; true } else { false }
}

/// Adds a raw WebView2 `NewWindowRequested` guard to a WebView that Tauri does
/// not otherwise filter (the HTML shell, extension popups). The extension
/// feedback window is raised on an unknown WebView of the profile, so every
/// WebView of the app is covered.
#[cfg(windows)]
pub fn install_guard(view: &tauri::WebviewWindow, app: tauri::AppHandle) {
    use tauri::Emitter;
    use windows::core::PWSTR;
    use webview2_com::{take_pwstr, NewWindowRequestedEventHandler};
    let _ = view.with_webview(move |native| {
        let _ = (|| -> windows::core::Result<()> {
            let core = unsafe { native.controller().CoreWebView2()? };
            let handler = NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut uri = PWSTR::null();
                    if unsafe { args.Uri(&mut uri) }.is_ok() {
                        let text = take_pwstr(uri);
                        if let Ok(url) = tauri::Url::parse(&text) {
                            if capture(&url) {
                                crate::extension_popup::diagnostic(&app, "profile", "uninstall-window-suppressed", url.host_str());
                                unsafe { args.SetHandled(true)? };
                                let _ = app.emit_to("main", "extension-feedback-window-blocked", ());
                            }
                        }
                    }
                }
                Ok(())
            }));
            unsafe { core.add_NewWindowRequested(&handler, &mut 0i64)? };
            Ok(())
        })();
    });
}
#[cfg(not(windows))]
pub fn install_guard(_: &tauri::WebviewWindow, _: tauri::AppHandle) {}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn window_logic() {
        let t = Instant::now();
        assert!(within(t + Duration::from_secs(10), Some(t)));
        assert!(!within(t + Duration::from_secs(60), Some(t)));
        assert!(!within(t, None));
    }
}

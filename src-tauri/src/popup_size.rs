//! Fits the extension popup to its content like Chrome does: the page is measured
//! after it loads (and while it changes) and the window grows up to Chrome's
//! popup limit of 800x600 CSS pixels, so content is never cut off.
pub const MAX_W: u32 = 800;
pub const MAX_H: u32 = 600;

/// Parses the JSON string returned by the measuring script, e.g. `"360,612"`.
pub fn parse(json: &str) -> Option<(u32, u32)> {
    let (w, h) = json.trim().trim_matches('"').split_once(',')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}
/// Content size (CSS px) -> physical window size, limited to the popup maximum.
pub fn target(content: (u32, u32), scale: f64) -> (u32, u32) {
    let w = content.0.clamp(25, MAX_W) as f64 * scale;
    let h = content.1.clamp(25, MAX_H) as f64 * scale;
    (w.round() as u32, h.round() as u32)
}

#[cfg(windows)]
pub fn autosize(app: tauri::AppHandle, label: String, scale: f64) {
    use std::{sync::mpsc, time::Duration};
    use tauri::Manager;
    use windows::core::PCWSTR;
    use webview2_com::ExecuteScriptCompletedHandler;
    const SCRIPT: &str = "(()=>{const d=document.documentElement,b=document.body;return Math.ceil(Math.max(d.scrollWidth,b?b.scrollWidth:0))+','+Math.ceil(Math.max(d.scrollHeight,b?b.scrollHeight:0))})()";
    std::thread::spawn(move || {
        let mut last = (0u32, 0u32);
        for tick in 0u32.. {
            std::thread::sleep(Duration::from_millis(if tick < 40 { 150 } else { 600 }));
            let Some(win) = app.get_webview_window(&label) else { return };
            let (tx, rx) = mpsc::channel::<String>();
            let _ = win.with_webview(move |native| {
                let _ = (|| -> windows::core::Result<()> {
                    let core = unsafe { native.controller().CoreWebView2()? };
                    let handler = ExecuteScriptCompletedHandler::create(Box::new(move |result, json| {
                        if result.is_ok() { let _ = tx.send(json); }
                        Ok(())
                    }));
                    let wide: Vec<u16> = SCRIPT.encode_utf16().chain(std::iter::once(0)).collect();
                    unsafe { core.ExecuteScript(PCWSTR(wide.as_ptr()), &handler) }
                })();
            });
            let Ok(json) = rx.recv_timeout(Duration::from_millis(400)) else { continue };
            let Some(content) = parse(&json) else { continue };
            let size = target(content, scale);
            // Only grow: the measured size is never smaller than the current viewport.
            if size.0 <= last.0.max(1) && size.1 <= last.1.max(1) && last != (0, 0) { continue }
            if let Ok(current) = win.inner_size() {
                if size.0 <= current.width && size.1 <= current.height { last = (current.width, current.height); continue }
            }
            last = size;
            let _ = win.set_size(tauri::PhysicalSize::new(size.0, size.1));
            // Keep the (now larger) window on screen.
            if let Ok(pos) = win.outer_position() {
                if let Some(work) = crate::popup_geometry::work_area((pos.x, pos.y)) {
                    let (x, y) = crate::popup_geometry::clamp((pos.x, pos.y), (size.0 as i32, size.1 as i32), work);
                    if (x, y) != (pos.x, pos.y) { let _ = win.set_position(tauri::PhysicalPosition::new(x, y)); }
                }
            }
        }
    });
}
#[cfg(not(windows))]
pub fn autosize(_: tauri::AppHandle, _: String, _: f64) {}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn parses_script_result() {
        assert_eq!(parse("\"360,612\""), Some((360, 612)));
        assert_eq!(parse("bad"), None);
        assert_eq!(parse("\"1,x\""), None);
    }
    #[test] fn limits_and_dpi() {
        assert_eq!(target((360, 612), 1.0), (360, 600));
        assert_eq!(target((1200, 2000), 1.5), (1200, 900));
        assert_eq!(target((10, 10), 1.0), (25, 25));
        assert_eq!(target((400, 500), 1.25), (500, 625));
    }
}

//! A still image of a site tab. A native WebView always paints above the HTML
//! shell, so a popover panel (downloads, history, ...) could only sit next to a
//! shrunken site. The shell shows this snapshot as the backdrop instead, hides
//! the native view, and the panel looks exactly like it does on the home page.
use tauri::{AppHandle, Manager, Webview};
use crate::commands::shell;

#[cfg(windows)]
async fn capture(view: Webview) -> Result<String, String> {
    use std::{sync::mpsc, time::Duration};
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows::core::{w, HSTRING};
    let (tx, rx) = mpsc::sync_channel::<Result<String, String>>(1);
    view.with_webview(move |native| {
        let tx2 = tx.clone();
        let started = unsafe {
            (|| -> windows::core::Result<()> {
                let core = native.controller().CoreWebView2()?;
                let callback = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, response| {
                    let result = if status.is_err() { Err("Снимок страницы недоступен".to_string()) } else {
                        let json: serde_json::Value = serde_json::from_str(&response).unwrap_or_default();
                        json.get("data").and_then(|v| v.as_str()).map(str::to_string).ok_or_else(|| "Пустой снимок страницы".to_string())
                    };
                    let _ = tx2.try_send(result);
                    Ok(())
                }));
                let params = HSTRING::from(serde_json::json!({"format": "jpeg", "quality": 72, "fromSurface": true}).to_string());
                core.CallDevToolsProtocolMethod(w!("Page.captureScreenshot"), &params, &callback)?;
                Ok(())
            })()
        };
        if started.is_err() { let _ = tx.try_send(Err("Не удалось запросить снимок страницы".into())); }
    }).map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(Duration::from_millis(1500)).map_err(|_| "Снимок страницы не получен вовремя".to_string())?)
        .await.map_err(|_| "Ошибка ожидания снимка".to_string())?
}
#[cfg(not(windows))]
async fn capture(_view: Webview) -> Result<String, String> { Err("Снимок доступен только в Windows".into()) }

/// Base64 JPEG of the tab's visible area. The shell falls back to the old
/// "shrink the site" layout if this fails.
#[tauri::command]
pub async fn tab_snapshot(app: AppHandle, caller: Webview, id: u64) -> Result<String, String> {
    shell(&caller)?;
    if id == 0 { return Err("Некорректная вкладка".into()) }
    let view = app.get_webview(&format!("site-{id}")).ok_or("Вкладка не найдена")?;
    capture(view).await
}

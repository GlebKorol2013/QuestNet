//! Chromium auto-dark mode via WebView2's Chrome DevTools Protocol bridge.
#[cfg(windows)]
pub fn apply(view: &tauri::Webview, app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    use tauri::Emitter;
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows::core::w;
    view.with_webview(move |platform| {
        let result = unsafe { (|| -> windows::core::Result<()> {
            let core = platform.controller().CoreWebView2()?;
            let callback_app=app.clone();
            let callback=CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, _response| {
                if status.is_err(){let _=callback_app.emit_to("main","page-theme-error","WebView2 не смог изменить режим затемнения страницы");}
                Ok(())
            }));
            let params=if enabled {w!("{\"enabled\":true}")}else{w!("{\"enabled\":false}")};
            core.CallDevToolsProtocolMethod(w!("Emulation.setAutoDarkModeOverride"),params,&callback)?;
            Ok(())
        })() };
        if result.is_err(){let _=app.emit_to("main","page-theme-error","WebView2 не поддерживает режим затемнения страницы");}
    }).map_err(|e|e.to_string())
}
#[cfg(not(windows))]
pub fn apply(_view:&tauri::Webview,_app:tauri::AppHandle,_enabled:bool)->Result<(),String>{Ok(())}

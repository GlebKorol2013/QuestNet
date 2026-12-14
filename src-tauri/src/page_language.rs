//! Detect a declared page language without extracting page text.
#[cfg(windows)]
pub fn detect(view:&tauri::Webview,app:tauri::AppHandle,id:u64)->Result<(),String>{
    use tauri::Emitter;
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows::core::w;
    view.with_webview(move|platform|{
        let result=unsafe{(||->windows::core::Result<()>{
            let core=platform.controller().CoreWebView2()?;
            let app2=app.clone();
            let handler=CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move|status,response|{
                if status.is_ok(){
                    let val:serde_json::Value=serde_json::from_str(&response).unwrap_or_default();
                    let lang=val.pointer("/result/value").and_then(|v|v.as_str()).unwrap_or("").split('-').next().unwrap_or("").to_ascii_lowercase();
                    let lang=if (2..=3).contains(&lang.len())&&lang.bytes().all(|b|b.is_ascii_lowercase()){Some(lang)}else{None};
                    let _=app2.emit_to("main","tab-language",serde_json::json!({"id":id,"language":lang}));
                }
                Ok(())
            }));
            core.CallDevToolsProtocolMethod(w!("Runtime.evaluate"),w!("{\"expression\":\"document.documentElement?.lang || ''\",\"returnByValue\":true}"),&handler)?;
            Ok(())
        })()};
        if result.is_err(){let _=app.emit_to("main","tab-language",serde_json::json!({"id":id,"language":null}));}
    }).map_err(|e|e.to_string())
}
#[cfg(not(windows))]
pub fn detect(_view:&tauri::Webview,_app:tauri::AppHandle,_id:u64)->Result<(),String>{Ok(())}

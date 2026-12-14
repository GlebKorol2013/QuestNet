//! Native WebView2 zoom events reflect Ctrl+wheel, keyboard zoom, and navigation.
#[cfg(windows)]
pub fn install(view:&tauri::Webview,app:tauri::AppHandle,id:u64)->Result<(),String>{
 use tauri::Emitter;
 use webview2_com::ZoomFactorChangedEventHandler;
 view.with_webview(move |platform|{
  let controller=platform.controller();
  let event_app=app.clone();
  let callback=ZoomFactorChangedEventHandler::create(Box::new(move |sender,_|{
   if let Some(sender)=sender {
    let mut factor=1.0;
    if unsafe{sender.ZoomFactor(&mut factor)}.is_ok() && f64::is_finite(factor) && factor>0.0 {
     let _=event_app.emit_to("main","tab-zoom",serde_json::json!({"id":id,"factor":factor}));
    }
   }
   Ok(())
  }));
  if unsafe{controller.add_ZoomFactorChanged(&callback,&mut 0i64)}.is_err(){let _=app.emit_to("main","tab-zoom-error","Не удалось подключить управление масштабом сайта");}
 }).map_err(|e|e.to_string())
}
#[cfg(not(windows))]
pub fn install(_view:&tauri::Webview,_app:tauri::AppHandle,_id:u64)->Result<(),String>{Ok(())}

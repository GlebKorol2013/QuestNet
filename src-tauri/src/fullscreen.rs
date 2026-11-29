//! HTML fullscreen is confined to a child WebView until the host resizes it.
use std::sync::Mutex;
use tauri::{AppHandle, Manager, Webview};
use crate::commands::shell;
static STATE: Mutex<Option<(u64,bool)>> = Mutex::new(None);

#[cfg(windows)]
pub fn install(view:&Webview,app:AppHandle,id:u64)->Result<(),String>{
 use tauri::Emitter;
 use webview2_com::ContainsFullScreenElementChangedEventHandler;
 view.with_webview(move |platform| {
  let result=unsafe { (|| -> windows::core::Result<()> {
   let core=platform.controller().CoreWebView2()?;
   let app2=app.clone();
   let handler=ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender,_| {
    if crate::picture_in_picture::protected(&format!("site-{id}")){return Ok(())}
    if let Some(sender)=sender { let mut value=windows::core::BOOL(0);sender.ContainsFullScreenElement(&mut value)?;
     let _=app2.emit_to("main","site-fullscreen",serde_json::json!({"id":id,"enabled":value.as_bool()}));
    } Ok(())
   }));
   core.add_ContainsFullScreenElementChanged(&handler,&mut 0i64)?;Ok(())
  })() };
  if result.is_err(){let _=app.emit_to("main","fullscreen-error","Не удалось подключить полноэкранный режим сайта");}
 }).map_err(|e|e.to_string())
}
#[cfg(not(windows))]
pub fn install(_view:&Webview,_app:AppHandle,_id:u64)->Result<(),String>{Ok(())}

#[tauri::command]
pub async fn set_site_fullscreen(app:AppHandle,caller:Webview,id:u64,enabled:bool)->Result<(),String>{
 shell(&caller)?;let win=app.get_window("main").ok_or("Главное окно не найдено")?;
 let mut state=STATE.lock().map_err(|_|"Ошибка полноэкранного режима")?;
 if enabled {
  if app.get_webview(&format!("site-{id}")).is_none(){return Err("Вкладка не найдена".into())}
  if state.as_ref().is_some_and(|(owner,_)|*owner==id){return Ok(())}
  if state.is_some(){return Err("Другая вкладка уже в полноэкранном режиме".into())}
  let was_fullscreen=win.is_fullscreen().map_err(|e|e.to_string())?;
  if !was_fullscreen{win.set_fullscreen(true).map_err(|e|e.to_string())?}
  *state=Some((id,was_fullscreen));
 } else if let Some((owner,was_fullscreen))=*state {
  if owner==id {if !was_fullscreen{win.set_fullscreen(false).map_err(|e|e.to_string())?}*state=None;}
 }
 Ok(())
}
#[tauri::command]
pub fn cancel_site_fullscreen(app:AppHandle,caller:Webview,id:u64)->Result<(),String>{
 shell(&caller)?;if let Some(view)=app.get_webview(&format!("site-{id}")){view.eval("if (document.fullscreenElement) { document.exitFullscreen().catch(() => {}); }").map_err(|e|e.to_string())?}Ok(())
}

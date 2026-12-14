//! Keep the tab's real address up to date. Single-page sites (YouTube, VK, GitHub,
//! Modrinth, Google) change the address with the History API without a page load,
//! so `on_page_load` alone leaves the saved session pointing at the site's start page.
#[cfg(windows)]
pub fn install(view:&tauri::Webview,app:tauri::AppHandle,id:u64)->Result<(),String>{
 use tauri::Emitter;
 use windows::core::PWSTR;
 use webview2_com::{take_pwstr,SourceChangedEventHandler};
 view.with_webview(move|native|{
  let _=(||->windows::core::Result<()>{
   let core=unsafe{native.controller().CoreWebView2()}?;
   let handler=SourceChangedEventHandler::create(Box::new(move|sender,_|{
    if let Some(core)=sender{
     let mut uri=PWSTR::null();
     if unsafe{core.Source(&mut uri)}.is_ok(){
      let url=take_pwstr(uri);
      if (url.starts_with("http://")||url.starts_with("https://"))&&url.len()<=4096{
       let _=app.emit_to("main","tab-url",serde_json::json!({"id":id,"url":url}));
      }
     }
    }
    Ok(())
   }));
   unsafe{core.add_SourceChanged(&handler,&mut 0i64)}?;
   Ok(())
  })();
 }).map_err(|e|e.to_string())
}
#[cfg(not(windows))]
pub fn install(_view:&tauri::Webview,_app:tauri::AppHandle,_id:u64)->Result<(),String>{Ok(())}

//! Only official HTTPS Store detail pages may request installation.
pub fn item_id(source:&str)->Option<String>{
 if source.len()>4096{return None}
 let u=tauri::Url::parse(source).ok()?;
 if u.scheme()!="https"||!u.username().is_empty()||u.password().is_some()||u.port().is_some(){return None}
 let parts:Vec<_>=u.path_segments()?.filter(|s|!s.is_empty()).collect();
 let is_detail=match u.host_str(){
  Some("chromewebstore.google.com")=>parts.len()>=2 && parts[0]=="detail",
  Some("chrome.google.com")=>parts.len()>=3 && parts[0]=="webstore" && parts[1]=="detail",
  _=>false,
 };
 let id=*parts.last()?;
 if is_detail && crate::store_crx::valid_id(id){Some(id.to_owned())}else{None}
}
#[cfg(windows)]
pub fn install(view:&tauri::Webview,app:tauri::AppHandle,tab:u64)->Result<(),String>{
 use tauri::Emitter;
 use webview2_com::{WebMessageReceivedEventHandler,CoTaskMemPWSTR};
 use windows::core::PWSTR;
 view.with_webview(move|platform|unsafe{
  if let Ok(core)=platform.controller().CoreWebView2(){
   let handler=WebMessageReceivedEventHandler::create(Box::new(move|_,args|{
    if let Some(args)=args{
     let mut text=PWSTR::null();
     if args.TryGetWebMessageAsString(&mut text).is_ok(){
      let text=CoTaskMemPWSTR::from(text).to_string();
      if text=="questnet-store:install"{
       let mut source=PWSTR::null();
       if args.Source(&mut source).is_ok(){
        let source=CoTaskMemPWSTR::from(source).to_string();
        if let Some(id)=item_id(&source){let _=app.emit_to("main","store-install-request",serde_json::json!({"tab":tab,"id":id}));}
       }
      }
     }
    }
    Ok(())
   }));
   let mut token=0;let _=core.add_WebMessageReceived(&handler,&mut token);
  }
 }).map_err(|e|e.to_string())
}
#[cfg(not(windows))]
pub fn install(_view:&tauri::Webview,_app:tauri::AppHandle,_tab:u64)->Result<(),String>{Ok(())}

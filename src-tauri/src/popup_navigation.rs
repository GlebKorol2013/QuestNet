//! Register navigation failure reporting before navigating the extension popup.
#[cfg(windows)]
pub async fn navigate(popup:&tauri::WebviewWindow,app:tauri::AppHandle,url:String)->Result<(),String>{
 use tauri::{Emitter,Manager};
 use std::sync::mpsc;
 use windows::core::{BOOL,PCWSTR,PWSTR};
 use std::sync::{Arc,atomic::{AtomicU64,Ordering}};
 use webview2_com::{take_pwstr,NavigationStartingEventHandler,NavigationCompletedEventHandler,Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_WEB_ERROR_STATUS}};
 let label=popup.label().to_string();
 let popup_id=label.strip_prefix("extension-popup-").unwrap_or(&label).to_string();
 crate::extension_popup::diagnostic(&app,&popup_id,"with-webview-enter",None);
 let (tx,rx)=mpsc::sync_channel(1);
 popup.with_webview(move|native|{
  let result=(||->windows::core::Result<()>{
   let core=unsafe{native.controller().CoreWebView2()}?;let app2=app.clone();let app_start=app2.clone();let id_for_start=popup_id.clone();
   let navigation_id=Arc::new(AtomicU64::new(u64::MAX));let starting_id=navigation_id.clone();let target=url.clone();
   let starting=NavigationStartingEventHandler::create(Box::new(move|_,args|{
    if let Some(args)=args{let mut uri=PWSTR::null();let mut n=0u64;
     if unsafe{args.Uri(&mut uri)}.is_ok(){let actual=take_pwstr(uri);if actual==target&&unsafe{args.NavigationId(&mut n)}.is_ok(){starting_id.store(n,Ordering::Release);crate::extension_popup::diagnostic(&app_start,&id_for_start,"navigation-starting",Some(&actual));}}
    }Ok(())
   }));unsafe{core.add_NavigationStarting(&starting,&mut 0i64)}?;
   let completed_app=app2.clone();let completed_id=popup_id.clone();
   let completed=NavigationCompletedEventHandler::create(Box::new(move|_,args|{
    if let Some(args)=args{let mut n=0u64;let mut success=BOOL(0);if unsafe{args.NavigationId(&mut n)}.is_ok()&&n==navigation_id.load(Ordering::Acquire)&&unsafe{args.IsSuccess(&mut success)}.is_ok(){
     if success.as_bool(){crate::extension_popup::diagnostic(&completed_app,&completed_id,"navigation-completed-success",None);}
     else {let mut status=COREWEBVIEW2_WEB_ERROR_STATUS::default();let _=unsafe{args.WebErrorStatus(&mut status)};crate::extension_popup::diagnostic(&completed_app,&completed_id,"navigation-completed-error",Some(&format!("web_error_status={}",status.0)));
      if status.0!=11&&completed_app.get_webview_window(&label).is_some(){let _=completed_app.emit_to("main","extension-popup-error",format!("WebView2 не открыл меню расширения: NavigationCompleted, код {} (в том числе отмена навигации).",status.0));}
     }
    }}Ok(())
   }));
   unsafe{core.add_NavigationCompleted(&completed,&mut 0i64)}?;
   let wide:Vec<u16>=url.encode_utf16().chain(std::iter::once(0)).collect();
   crate::extension_popup::diagnostic(&app,&popup_id,"core-navigate-call",None);
   unsafe{core.Navigate(PCWSTR(wide.as_ptr()))}?;Ok(())
  })();
  if let Err(error)=&result{crate::extension_popup::diagnostic(&app,&popup_id,"with-webview-error",Some(&error.to_string()));}
  let _=tx.send(result.map_err(|error|format!("Не удалось начать навигацию WebView2: {error}")));
 }).map_err(|e|format!("Не удалось передать запрос WebView2: {e}"))?;
 tauri::async_runtime::spawn_blocking(move||rx.recv_timeout(std::time::Duration::from_secs(10)).map_err(|_|"WebView2 не ответил на запрос открытия меню за 10 секунд".to_string()))
  .await.map_err(|e|format!("Ошибка ожидания WebView2: {e}"))??

}

//! Hosts an extension's `default_popup` page in a small frameless WebView2 window.
use crate::commands::shell;
use tauri::{AppHandle, Emitter, Manager, Webview};

/// Writes popup diagnostics independently of the WebView2 UI thread.
pub fn diagnostic(app: &AppHandle, id: &str, stage: &str, detail: Option<&str>) {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs()).unwrap_or_default();
    let line = format!("{stamp}\t{id}\t{stage}\t{}\n", detail.unwrap_or(""));
    if let Some(root) = std::env::var_os("LOCALAPPDATA") {
        let dir = std::path::PathBuf::from(root).join("QuestNet").join("logs");
        if std::fs::create_dir_all(&dir).is_ok() {
            use std::io::Write;
            if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("extension-popup.log")) {
                let _ = file.write_all(line.as_bytes());
            }
        }
    }
    let _ = app.emit_to("main", "extension-popup-stage", serde_json::json!({"id":id,"stage":stage,"detail":detail}));
}
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub struct Anchor {x:f64,y:f64,viewport_width:f64,viewport_height:f64}

#[cfg(windows)]
mod native {
 use super::*;
 use std::sync::{Mutex,atomic::{AtomicBool,Ordering}};
 use std::time::Instant;
 use tauri::{PhysicalPosition,PhysicalSize,WebviewUrl,WebviewWindowBuilder};
 use tauri::webview::NewWindowResponse;

 const POPUP_W:f64=360.0;const POPUP_H:f64=550.0;
 static OPENING:AtomicBool=AtomicBool::new(false);
 /// (extension id, when) of the last popup closed because it lost focus.
 static BLUR_CLOSED:Mutex<Option<(String,Instant)>>=Mutex::new(None);
 struct OpeningGuard;
 impl OpeningGuard{fn acquire()->Option<Self>{OPENING.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).ok().map(|_|Self)}}
 impl Drop for OpeningGuard{fn drop(&mut self){OPENING.store(false,Ordering::Release)}}

 fn belongs_to(foreground:*mut core::ffi::c_void,popup:*mut core::ffi::c_void)->bool{
  use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindow,GW_OWNER};
  let mut current=foreground;
  for _ in 0..8{if current.is_null(){return false}if current==popup{return true}current=unsafe{GetWindow(current,GW_OWNER)};}
  false
 }
 /// Closes the popup once it has really lost the foreground (see popup_focus.rs).
 fn watch_focus(app:AppHandle,label:String,id:String,hwnd:usize){
  std::thread::spawn(move||{
   use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
   let mut watch=crate::popup_focus::FocusWatch::default();
   loop{
    std::thread::sleep(crate::popup_focus::POLL);
    if app.get_webview_window(&label).is_none(){return}
    let active=belongs_to(unsafe{GetForegroundWindow()},hwnd as *mut core::ffi::c_void);
    if watch.tick(active)==crate::popup_focus::Verdict::Close{
     diagnostic(&app,&id,"popup-focus-lost-close",None);
     if let Ok(mut last)=BLUR_CLOSED.lock(){*last=Some((id.clone(),Instant::now()))}
     if let Some(w)=app.get_webview_window(&label){let _=w.close();}
     return
    }
   }
  });
 }

 pub async fn open(app:AppHandle,id:String,anchor:Anchor)->Result<serde_json::Value,String>{
  diagnostic(&app,&id,"command-entered",None);
  if !crate::extension_assets::valid_id(&id)||!crate::extensions::known_enabled(&id){return Err("Расширение не найдено среди включённых в текущем профиле. Обновите список.".into())}
  let label=format!("extension-popup-{id}");
  // Second click on the icon closes the popup (toggle).
  if let Some(existing)=app.get_webview_window(&label){
   diagnostic(&app,&id,"toggle-close-existing",None);
   let _=existing.close();
   return Ok(serde_json::json!({"created":false,"closed":true}));
  }
  // The same click first deactivated the popup (closed by focus loss) and only then reached us.
  if let Ok(mut last)=BLUR_CLOSED.lock(){
   if let Some((closed_id,at))=last.take(){
    if closed_id==id&&at.elapsed()<crate::popup_focus::REOPEN_SUPPRESS{
     diagnostic(&app,&id,"toggle-close-after-blur",None);
     return Ok(serde_json::json!({"created":false,"closed":true}));
    }
   }
  }
  let Some(_guard)=OpeningGuard::acquire() else{return Ok(serde_json::json!({"created":false,"busy":true}))};
  let meta=crate::extensions::metadata(&app,&id);
  diagnostic(&app,&id,"manifest-metadata-read",meta.popup_path.as_deref());
  let path=meta.popup_path.ok_or("Попап не найден. Для ранее установленного расширения переустановите его из исходной папки, чтобы привязать файлы.")?;
  let uri=tauri::Url::parse(&format!("chrome-extension://{id}/{path}")).map_err(|_|"Неверный адрес popup")?;
  // The main window hosts several webviews (shell + site tabs), so Tauri does not treat it as a
  // "webview window": get_webview_window("main") returned None here and the command failed
  // right after manifest-metadata-read. It must be fetched as a plain Window.
  let main=app.get_window("main").ok_or_else(||{diagnostic(&app,&id,"main-window-missing",None);"Главное окно не найдено".to_string()})?;
  let origin_pos=main.inner_position().map_err(|e|e.to_string())?;
  let main_size=main.inner_size().map_err(|e|e.to_string())?;
  let scale=main.scale_factor().map_err(|e|e.to_string())?;
  diagnostic(&app,&id,"geometry-computed",Some(&format!("scale={scale} anchor={},{} viewport={}x{}",anchor.x,anchor.y,anchor.viewport_width,anchor.viewport_height)));
  let (x,y)=crate::popup_geometry::position((origin_pos.x,origin_pos.y),(main_size.width,main_size.height),
   (anchor.x,anchor.y),(anchor.viewport_width,anchor.viewport_height)).ok_or_else(||{diagnostic(&app,&id,"bad-anchor",None);"Некорректная позиция popup".to_string()})?;
  let (w,h)=((POPUP_W*scale).round() as i32,(POPUP_H*scale).round() as i32);
  let (x,y)=match crate::popup_geometry::work_area((x,y)){Some(work)=>crate::popup_geometry::clamp((x,y),(w,h),work),None=>(x,y)};
  for (other,win) in app.webview_windows(){if other.starts_with("extension-popup-"){diagnostic(&app,&id,"closing-other-popup",Some(&other));let _=win.close();}}

  let origin=id.clone();let app_links=app.clone();let diagnostic_id=id.clone();let navigation_app=app.clone();let navigation_id=id.clone();
  // Start blank so the native failure listener is registered before the target navigation.
  let blank=tauri::Url::parse("about:blank").map_err(|_|"Ошибка начального адреса")?;
  let builder=WebviewWindowBuilder::new(&app,label.clone(),WebviewUrl::External(blank))
   .data_directory(crate::commands::profile()?).browser_extensions_enabled(true)
   .title("QuestNet — расширение").inner_size(POPUP_W,POPUP_H).decorations(false).resizable(false).always_on_top(true)
   .skip_taskbar(true).visible(false)
   .on_navigation(move|url|{
    let allowed=url.as_str()=="about:blank"||(url.scheme()=="chrome-extension"&&url.host_str()==Some(origin.as_str()));
    let detail=format!("scheme={} host={}",url.scheme(),url.host_str().unwrap_or(""));
    diagnostic(&navigation_app,&navigation_id,if allowed{"navigation-allowed"}else{"navigation-blocked"},Some(&detail));
    allowed
   })
   .on_new_window(move|url,_|{
    let host=url.host_str().unwrap_or("(без host)");
    diagnostic(&app_links,&diagnostic_id,"popup-new-window-requested",Some(host));
    if !crate::feedback_url::capture(&url)&&matches!(url.scheme(),"http"|"https"){let _=app_links.emit_to("main","open-site-tab",url.to_string());}
    NewWindowResponse::Deny
   });
  diagnostic(&app,&id,"window-build-start",None);
  let popup=builder.build()
   .map_err(|e|{diagnostic(&app,&id,"window-build-error",Some(&e.to_string()));format!("Создание WebView2 popup (профиль расширений): {e}")})?;
  diagnostic(&app,&id,"window-built-hidden",None);
  let hwnd=popup.hwnd().map_err(|e|e.to_string())?.0 as usize;
  // Exact physical size (the builder size is logical and uses the DPI of wherever the window was created).
  let _=popup.set_size(PhysicalSize::new(w.max(1) as u32,h.max(1) as u32));
  if let Err(e)=crate::popup_navigation::navigate(&popup,app.clone(),uri.to_string()).await{diagnostic(&app,&id,"navigation-request-error",Some(&e));let _=popup.close();return Err(e)}
  if let Err(e)=popup.set_position(PhysicalPosition::new(x,y)).and_then(|_|popup.show()).and_then(|_|popup.set_focus()){diagnostic(&app,&id,"show-focus-error",Some(&e.to_string()));let _=popup.close();return Err(format!("Показ или фокус окна popup: {e}"))}
  diagnostic(&app,&id,"window-shown-and-focused",None);
  crate::popup_size::autosize(app.clone(),label.clone(),scale);
  watch_focus(app.clone(),label,id,hwnd);
  Ok(serde_json::json!({"created":true}))
 }
}
#[cfg(windows)]
async fn open(app:AppHandle,id:String,anchor:Anchor)->Result<serde_json::Value,String>{native::open(app,id,anchor).await}
#[cfg(not(windows))]
async fn open(_app:AppHandle,_id:String,_anchor:Anchor)->Result<serde_json::Value,String>{Err("Попап расширения доступен только на Windows".into())}

#[tauri::command]
pub async fn extension_open_popup(app:AppHandle,caller:Webview,id:String,anchor:Anchor)->Result<serde_json::Value,String>{
 diagnostic(&app,&id,"invoke-received",None);
 shell(&caller)?;open(app,id,anchor).await
}

//! A native second QuestNet window that temporarily owns the existing site WebView.
use std::sync::{Mutex,atomic::{AtomicU64,Ordering}};
use tauri::{AppHandle,Emitter,Manager,PhysicalPosition,PhysicalSize,Webview};
use crate::commands::shell;
static OWNER:AtomicU64=AtomicU64::new(0);
static ACTIVE:AtomicU64=AtomicU64::new(0);
struct Detached{id:u64,position:PhysicalPosition<i32>,size:PhysicalSize<u32>}
static DETACHED:Mutex<Option<Detached>>=Mutex::new(None);
const LABEL:&str="questnet-mini-player";
pub fn protected(label:&str)->bool{label.strip_prefix("site-").and_then(|x|x.parse::<u64>().ok()).is_some_and(|id|id!=0&&id==OWNER.load(Ordering::Acquire))}
pub fn active(id:Option<u64>){ACTIVE.store(id.unwrap_or(0),Ordering::Release)}
pub fn is_detached()->bool{OWNER.load(Ordering::Acquire)!=0}

#[cfg(windows)]
async fn evaluate_raw(view:Webview,expression:String)->Result<String,String>{
 use std::{sync::mpsc,time::Duration};
 use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
 use windows::core::{w,HSTRING};
 let params=serde_json::json!({"expression":expression,"returnByValue":true,"awaitPromise":true,"userGesture":false}).to_string();
 let (tx,rx)=mpsc::sync_channel::<Result<String,String>>(1);
 view.with_webview(move|platform|{
  let tx2=tx.clone();
  let result=unsafe{(||->windows::core::Result<()>{
   let core=platform.controller().CoreWebView2()?;
   let callback=CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move|status,response|{
    let result=if status.is_err(){Err("WebView2 не смог подготовить видео".into())}else{
     let json:serde_json::Value=serde_json::from_str(&response).unwrap_or_default();
     if json.get("exceptionDetails").is_some(){Err("Не удалось подготовить видео".into())}
     else{json.pointer("/result/value").and_then(|v|v.as_str()).filter(|x|["already","started","none","rejected","exited","found","alive","gone"].contains(x)).map(str::to_string).ok_or("Некорректный ответ страницы".into())}
    };let _=tx2.try_send(result);Ok(())
   }));
   core.CallDevToolsProtocolMethod(w!("Runtime.evaluate"),&HSTRING::from(params),&callback)?;Ok(())
  })()};
  if result.is_err(){let _=tx.try_send(Err("WebView2 не смог подготовить видео".into()));}
 }).map_err(|e|e.to_string())?;
 tauri::async_runtime::spawn_blocking(move||rx.recv_timeout(Duration::from_millis(1800)).map_err(|_|"Видео не ответило вовремя".to_string())?).await.map_err(|_|"Ошибка ожидания видео".to_string())?
}
#[cfg(not(windows))]
async fn evaluate_raw(_view:Webview,_expression:String)->Result<String,String>{Err("Окно мини-плеера доступно только в Windows".into())}
async fn request(view:Webview,probe:bool,playing:bool)->Result<String,String>{let script=include_str!("../../src/pip-request.js");evaluate_raw(view,script.replace("})(false,false)",&format!("}})({probe},{playing})"))).await}
async fn clear_page(view:Webview)->Result<String,String>{evaluate_raw(view,include_str!("../../src/pip-exit.js").to_string()).await}

// WebView2 Chromium can hide *all* browser scrollbars without altering the
// website. Restore the original setting when the WebView returns to its tab.
#[cfg(windows)]
async fn scrollbars(view:Webview,hidden:bool)->Result<(),String>{
 use std::{sync::mpsc,time::Duration};
 use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
 use windows::core::{w,HSTRING};
 let (tx,rx)=mpsc::sync_channel::<Result<(),String>>(1);
 view.with_webview(move |native|{
  let tx2=tx.clone();
  let setup=unsafe{(||->windows::core::Result<()>{
   let core=native.controller().CoreWebView2()?;
   let callback=CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move|status,_|{
    let _=tx2.try_send(status.map_err(|_|"WebView2 не скрыл полосу прокрутки".to_string()));Ok(())
   }));
   let params=HSTRING::from(serde_json::json!({"hidden":hidden}).to_string());
   core.CallDevToolsProtocolMethod(w!("Emulation.setScrollbarsHidden"),&params,&callback)?;Ok(())
  })()};
  if setup.is_err(){let _=tx.try_send(Err("Не удалось скрыть полосу прокрутки".into()));}
 }).map_err(|e|e.to_string())?;
 tauri::async_runtime::spawn_blocking(move||rx.recv_timeout(Duration::from_millis(1800)).map_err(|_|"WebView2 не ответил".to_string())?).await.map_err(|_|"Ошибка ожидания WebView2".to_string())?
}
#[cfg(not(windows))]
async fn scrollbars(_view:Webview,_hidden:bool)->Result<(),String>{Err("Окно мини-плеера доступно только в Windows".into())}

// Wry's existing WebMessage handler accepts only strings. Sending an object
// caused it to reject the event before our mini-player bridge could handle it.
// No Tauri permissions are exposed to site content; only these window actions
// are accepted for the currently detached tab.
#[cfg(windows)]
pub fn install_controls(view:&Webview,app:AppHandle,id:u64)->Result<(),String>{
 use std::ptr;
 use webview2_com::{WebMessageReceivedEventHandler,CoTaskMemPWSTR};
 use windows::core::PWSTR;
 view.with_webview(move |native| unsafe {
  if let Ok(core)=native.controller().CoreWebView2(){
   let callback=WebMessageReceivedEventHandler::create(Box::new(move |_,args|{
    if OWNER.load(Ordering::Acquire)!=id{return Ok(())}
    if let Some(args)=args {
     let mut raw=PWSTR(ptr::null_mut());
     if args.TryGetWebMessageAsString(&mut raw).is_ok(){
      let text=CoTaskMemPWSTR::from(raw).to_string();
      if let Some(action)=text.strip_prefix("questnet-mini:"){
       if action=="return"{if let Some(main)=app.get_window("main"){let _=main.unminimize();let _=main.show();let _=main.set_focus();}let _=app.emit_to("main","mini-player-return-requested",id);}
       else if action=="close"{close_requested(app.clone());}
       else if action=="drag" {
        if let Some(mini)=app.get_window(LABEL){track_pointer(mini,id,"drag".into());}
       }
       else if let Some(ratio)=action.strip_prefix("aspect:") {
        let mut parts=ratio.split(':').map(|x|x.parse::<f64>().ok());
        if let (Some(Some(w)),Some(Some(h)))=(parts.next(),parts.next()) {
         if w>0.0&&h>0.0 { if let Some(mini)=app.get_window(LABEL){std::thread::spawn(move||fit_window(mini,w/h));} }
        }
       }
       else if action.strip_prefix("resize-").is_some_and(|edge|matches!(edge,"n"|"s"|"e"|"w"|"ne"|"nw"|"se"|"sw")) {
        if let Some(mini)=app.get_window(LABEL){track_pointer(mini,id,action.to_string());}
       }
      }
     }
    }
    Ok(())
   }));
   let mut token=0;let _=core.add_WebMessageReceived(&callback,&mut token);
  }
 }).map_err(|e|e.to_string())
}
#[cfg(not(windows))]
pub fn install_controls(_view:&Webview,_app:AppHandle,_id:u64)->Result<(),String>{Ok(())}

// Track the real desktop cursor in physical pixels until mouse-up. Unlike
// synthetic non-client messages, this keeps working while WebView2 owns capture.
#[cfg(windows)]
fn track_pointer(window:tauri::Window,id:u64,mode:String){
 use std::{sync::atomic::AtomicBool,thread,time::{Duration,Instant}};
 use windows::Win32::{Foundation::POINT,UI::{Input::KeyboardAndMouse::{GetAsyncKeyState,VK_LBUTTON},WindowsAndMessaging::GetCursorPos}};
 static TRACKING:AtomicBool=AtomicBool::new(false);
 if TRACKING.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).is_err(){return;}
 thread::spawn(move||{
  let run=||{
   let mut start=POINT::default();
   if unsafe{GetCursorPos(&mut start)}.is_err(){return;}
   let Ok(pos)=window.outer_position() else{return};
   let Ok(size)=window.outer_size() else{return};
   let scale=window.scale_factor().unwrap_or(1.0);
   let min=((240.0*scale) as i64,(150.0*scale) as i64);
   let start_rect=crate::mini_geometry::Rect{x:pos.x as i64,y:pos.y as i64,w:size.width as i64,h:size.height as i64};
   let mut last=(0,0);let started=Instant::now();
   while OWNER.load(Ordering::Acquire)==id && started.elapsed()<Duration::from_secs(120) && (unsafe{GetAsyncKeyState(VK_LBUTTON.0 as i32)} as u16 & 0x8000)!=0 {
    let mut now=POINT::default();if unsafe{GetCursorPos(&mut now)}.is_err(){break;}
    let dx=now.x as i64-start.x as i64;let dy=now.y as i64-start.y as i64;
    if (dx,dy)!=last {
     last=(dx,dy);
     let r=crate::mini_geometry::adjusted_aspect(start_rect,&mode,dx,dy,min,(8192,8192),start_rect.w as f64/start_rect.h.max(1) as f64);
     if mode!="drag"{let _=window.set_size(PhysicalSize::new(r.w as u32,r.h as u32));}
     let _=window.set_position(PhysicalPosition::new(r.x as i32,r.y as i32));
    }
    thread::sleep(Duration::from_millis(16));
   }
  };
  run();save_geometry(&window);TRACKING.store(false,Ordering::Release);
 });
}

// Reshape the mini-player for the video's proportions (e.g. a vertical clip gets a vertical window).
#[cfg(windows)]
fn fit_window(window:tauri::Window,aspect:f64){
 use crate::mini_geometry::{Rect,fit_aspect};
 let (Ok(pos),Ok(size))=(window.outer_position(),window.outer_size()) else{return};
 let scale=window.scale_factor().unwrap_or(1.0);
 let area=window.current_monitor().ok().flatten().map(|m|{let a=m.work_area();Rect{x:a.position.x as i64,y:a.position.y as i64,w:a.size.width as i64,h:a.size.height as i64}}).unwrap_or(Rect{x:0,y:0,w:1920,h:1080});
 let cur=Rect{x:pos.x as i64,y:pos.y as i64,w:size.width as i64,h:size.height as i64};
 let min=((240.0*scale) as i64,(150.0*scale) as i64);
 let r=fit_aspect(cur,aspect,min,area);
 if r!=cur{let _=window.set_size(PhysicalSize::new(r.w as u32,r.h as u32));let _=window.set_position(PhysicalPosition::new(r.x as i32,r.y as i32));save_geometry(&window);}
}

// Clip the borderless native window on both Windows 10 and 11. Windows owns
// the successful region, which is recreated whenever the window is resized.
#[cfg(windows)]
pub fn round_window(window:&tauri::Window){
 use windows::Win32::{Foundation::HWND,Graphics::{Dwm::{DwmSetWindowAttribute,DWMWA_WINDOW_CORNER_PREFERENCE,DWMWCP_ROUND,DWMWA_BORDER_COLOR,DWMWA_COLOR_NONE},Gdi::{CreateRoundRectRgn,DeleteObject,SetWindowRgn,HGDIOBJ}}};
 if let (Ok(hwnd),Ok(size))=(window.hwnd(),window.inner_size()){
  let hwnd=HWND(hwnd.0 as _);let scale=window.scale_factor().unwrap_or(1.0);let diameter=(28.0*scale).round().clamp(14.0,80.0) as i32;
  unsafe {
   // Windows 11 may draw a light native accent border around borderless windows.
   let border=DWMWA_COLOR_NONE;
   let _=DwmSetWindowAttribute(hwnd,DWMWA_BORDER_COLOR,&border as *const _ as _,std::mem::size_of_val(&border) as u32);
   let corner=DWMWCP_ROUND;
   let _=DwmSetWindowAttribute(hwnd,DWMWA_WINDOW_CORNER_PREFERENCE,&corner as *const _ as _,std::mem::size_of_val(&corner) as u32);
   let region=CreateRoundRectRgn(0,0,size.width as i32+1,size.height as i32+1,diameter,diameter);
   if !region.0.is_null() && SetWindowRgn(hwnd,Some(region),true)==0 {let _=DeleteObject(HGDIOBJ(region.0));}
  }
 }
}
#[cfg(not(windows))]
pub fn round_window(_window:&tauri::Window){}

// Explicitly size the transferred child WebView; relying on the original
// parent's auto-resize subscription is unreliable after a reparent.
pub fn resize_view(app:&AppHandle,size:PhysicalSize<u32>){
 let id=OWNER.load(Ordering::Acquire);
 if id!=0 && DETACHED.lock().ok().and_then(|d|d.as_ref().map(|x|x.id))==Some(id){
  if let Some(view)=app.get_webview(&format!("site-{id}")){let _=view.set_position(PhysicalPosition::new(0,0));let _=view.set_size(size);}
 }
}

// Physical desktop coordinates survive DPI scaling and are checked against connected monitors.
#[cfg(windows)]
fn save_geometry(window:&tauri::Window){
 use tauri_plugin_store::StoreExt;
 if OWNER.load(Ordering::Acquire)==0{return}
 if let (Ok(p),Ok(s),Ok(store))=(window.outer_position(),window.outer_size(),window.app_handle().store("questnet.json")){
  store.set("miniPlayerGeometry",serde_json::json!({"x":p.x,"y":p.y,"w":s.width,"h":s.height}));let _=store.save();
 }
}
#[cfg(not(windows))]
fn save_geometry(_window:&tauri::Window){}
#[cfg(windows)]
fn place_window(app:&AppHandle,window:&tauri::Window){
 use tauri_plugin_store::StoreExt;
 use crate::mini_geometry::{Rect,place};
 let main=app.get_window("main");
 let current=main.as_ref().and_then(|w|w.current_monitor().ok().flatten());
 let mut monitors=main.as_ref().and_then(|w|w.available_monitors().ok()).unwrap_or_default();
 if let Some(m)=current.as_ref(){monitors.sort_by_key(|x|if x.position()==m.position(){0}else{1});}
 let areas:Vec<Rect>=monitors.iter().map(|m|{let a=m.work_area();Rect{x:a.position.x as i64,y:a.position.y as i64,w:a.size.width as i64,h:a.size.height as i64}}).collect();
 let scale=current.as_ref().map(|m|m.scale_factor()).unwrap_or(1.0);let area=areas.first().copied().unwrap_or(Rect{x:0,y:0,w:1920,h:1080});
 let default=Rect{x:area.x+(12.0*scale) as i64,y:area.y+(12.0*scale) as i64,w:(480.0*scale) as i64,h:(300.0*scale) as i64};
 let saved=app.store("questnet.json").ok().and_then(|s|s.get("miniPlayerGeometry")).and_then(|v|Some(Rect{x:v.get("x")?.as_i64()?,y:v.get("y")?.as_i64()?,w:v.get("w")?.as_i64()?,h:v.get("h")?.as_i64()?})).filter(|r|r.w>=240&&r.h>=150&&r.w<=16384&&r.h<=16384&&r.x.unsigned_abs()<1_000_000&&r.y.unsigned_abs()<1_000_000);
 let r=place(saved,&areas,default);let _=window.set_size(PhysicalSize::new(r.w as u32,r.h as u32));let _=window.set_position(PhysicalPosition::new(r.x as i32,r.y as i32));
}
#[cfg(not(windows))]
fn place_window(_app:&AppHandle,_window:&tauri::Window){}

async fn open(app:AppHandle,id:u64,playing:bool)->Result<String,String>{
 if OWNER.load(Ordering::Acquire)==id{return Ok("already".into())}
 if OWNER.compare_exchange(0,id,Ordering::AcqRel,Ordering::Acquire).is_err(){return Err("Сначала закройте открытый мини-плеер".into())}
 let result=open_inner(&app,id,playing).await;
 if !matches!(&result,Ok(s) if s=="started"||s=="already"){let _=OWNER.compare_exchange(id,0,Ordering::AcqRel,Ordering::Acquire);}
 result
}
async fn open_inner(app:&AppHandle,id:u64,playing:bool)->Result<String,String>{
 let view=app.get_webview(&format!("site-{id}")).ok_or("Вкладка не найдена")?;
 let status=request(view.clone(),true,playing).await?;
 if status!="found"{return if status=="already"{Err("Видео уже изменено; обновите страницу и повторите".into())}else{Ok(status)}}
 let position=view.position().map_err(|e|e.to_string())?;let size=view.size().map_err(|e|e.to_string())?;
 let status=request(view.clone(),false,playing).await?;if status!="started"{return Ok(status)}
 if let Err(e)=scrollbars(view.clone(),true).await{let _=clear_page(view.clone()).await;return Err(e)}
 let mut builder=tauri::Window::builder(app,LABEL).title("QuestNet — Мини-плеер").inner_size(480.0,300.0).min_inner_size(240.0,150.0).resizable(false).decorations(false).shadow(false).always_on_top(true).skip_taskbar(false).visible(false).focused(false);
 if let Some(icon)=app.default_window_icon(){builder=match builder.icon(icon.clone()){Ok(b)=>b,Err(e)=>{let _=scrollbars(view.clone(),false).await;let _=clear_page(view.clone()).await;return Err(e.to_string())}};}
 let create=builder.build();
 let mini=match create{Ok(w)=>w,Err(e)=>{let _=scrollbars(view.clone(),false).await;let _=clear_page(view).await;return Err(format!("Не удалось создать окно: {e}"))}};
 place_window(app,&mini);
 round_window(&mini);
 let moved=(||->Result<(),String>{view.reparent(&mini).map_err(|e|e.to_string())?;view.set_position(PhysicalPosition::new(0,0)).map_err(|e|e.to_string())?;view.set_size(mini.inner_size().map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;view.set_auto_resize(false).map_err(|e|e.to_string())?;view.show().map_err(|e|e.to_string())?;Ok(())})();
 if let Err(e)=moved {if let Some(main)=app.get_window("main"){let _=view.set_auto_resize(false);let _=view.reparent(&main);let _=view.set_position(position);let _=view.set_size(size);}let _=mini.destroy();let _=scrollbars(view.clone(),false).await;let _=clear_page(view).await;return Err(format!("Не удалось перенести вкладку в окно: {e}"))}
 *DETACHED.lock().map_err(|_|"Ошибка мини-плеера")?=Some(Detached{id,position,size});
 if let Err(e)=mini.show(){let _=restore(app.clone(),id).await;return Err(format!("Не удалось показать мини-плеер: {e}"))}
 Ok("started".into())
}
pub async fn restore(app:AppHandle,id:u64)->Result<String,String>{
 if let Some(w)=app.get_window(LABEL){save_geometry(&w);}
 let detached={let mut guard=DETACHED.lock().map_err(|_|"Ошибка мини-плеера")?;if guard.as_ref().is_some_and(|d|d.id==id){guard.take()}else{None}};
 let Some(detached)=detached else{return if OWNER.load(Ordering::Acquire)==id{Err("Мини-плеер ещё открывается, попробуйте снова".into())}else{Ok("none".into())}};
 let Some(view)=app.get_webview(&format!("site-{id}"))else{OWNER.store(0,Ordering::Release);if let Some(w)=app.get_window(LABEL){let _=w.destroy();}return Ok("none".into())};
 let main=app.get_window("main").ok_or("Главное окно не найдено")?;
 let _=view.set_auto_resize(false);
 if let Err(e)=view.reparent(&main){*DETACHED.lock().map_err(|_|"Ошибка мини-плеера")?=Some(detached);return Err(format!("Не удалось вернуть вкладку: {e}"))}
 let _=view.set_position(detached.position);let _=view.set_size(detached.size);
 let _=scrollbars(view.clone(),false).await;
 if !matches!(clear_page(view.clone()).await,Ok(ref status) if status=="exited"||status=="none"){let _=app.emit_to("main","mini-player-error","Не удалось вернуть оформление страницы. Обновите вкладку.");}
 if ACTIVE.load(Ordering::Acquire)==id{let _=view.show();}else{let _=view.hide();}
 OWNER.store(0,Ordering::Release);
 if let Some(w)=app.get_window(LABEL){let _=w.destroy();}
 let _=app.emit_to("main","mini-player-closed",id);
 Ok("exited".into())
}
pub fn close_requested(app:AppHandle){let id=OWNER.load(Ordering::Acquire);if id!=0{tauri::async_runtime::spawn(async move{if let Err(e)=restore(app.clone(),id).await{let _=app.emit_to("main","mini-player-error",e);}});}}
pub fn close_main_requested(app:AppHandle){let id=OWNER.load(Ordering::Acquire);tauri::async_runtime::spawn(async move{if id==0||restore(app.clone(),id).await.is_ok(){if let Some(w)=app.get_window("main"){let _=w.destroy();}}else{let _=app.emit_to("main","mini-player-error","Не удалось вернуть видео в основное окно; закройте мини-плеер вручную");}});}
#[tauri::command]
pub async fn video_pip(app:AppHandle,caller:Webview,id:u64,action:String)->Result<String,String>{shell(&caller)?;if id==0{return Err("Некорректная вкладка".into())}match action.as_str(){"enter"=>open(app,id,false).await,"auto"=>open(app,id,true).await,"exit"=>restore(app,id).await,"alive"=>{
  // Is the mini-player's video still on the page? (An in-page navigation keeps it, a real navigation does not.)
  let view=app.get_webview(&format!("site-{id}")).ok_or("Вкладка не найдена")?;
  evaluate_raw(view,"(()=>{const s=window.__questnetMiniPlayerV1;return s&&s.video&&s.video.isConnected?'alive':'gone'})()".to_string()).await
 },_=>Err("Некорректное действие".into())}}

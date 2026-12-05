//! Approximate per-tab renderer attribution from WebView2 frame/process data.
#[cfg(windows)]
mod native {
    use std::{collections::{HashMap,HashSet},sync::{Mutex,OnceLock,mpsc},time::{Duration,Instant}};
    use tauri::{AppHandle,Manager};
    use windows::core::{Interface,BOOL};
    use sysinfo::{System,ProcessesToUpdate,ProcessRefreshKind,Pid};
    use webview2_com::{GetProcessExtendedInfosCompletedHandler,Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_20,ICoreWebView2Environment13,ICoreWebView2FrameInfo2,ICoreWebView2ProcessExtendedInfoCollection}};
    static SAMPLE:OnceLock<Mutex<(System,Option<Instant>)>>=OnceLock::new();
    #[derive(Debug)] struct ProcessFrames{pid:u32,roots:Vec<u32>}
    unsafe fn read_processes(collection:&ICoreWebView2ProcessExtendedInfoCollection)->windows::core::Result<Vec<ProcessFrames>>{
        let mut n=0;collection.Count(&mut n)?;let mut rows=Vec::new();
        for i in 0..n.min(2048){let info=collection.GetValueAtIndex(i)?;let proc=info.ProcessInfo()?;let mut pid=0;proc.ProcessId(&mut pid)?;if pid<=0{continue}
            let mut roots=Vec::new();if let Ok(frames)=info.AssociatedFrameInfos(){if let Ok(iter)=frames.GetIterator(){let mut has=BOOL(0);iter.HasCurrent(&mut has)?;let mut steps=0;
                while has.as_bool()&&steps<4096 {steps+=1;let frame=iter.GetCurrent()?;if let Ok(mut f)=frame.cast::<ICoreWebView2FrameInfo2>(){let mut root=0;for _ in 0..32{let mut id=0;if f.FrameId(&mut id).is_ok()&&id!=0{root=id;}match f.ParentFrameInfo().and_then(|parent|parent.cast::<ICoreWebView2FrameInfo2>()){Ok(parent)=>f=parent,Err(_)=>break,}}if root!=0&&!roots.contains(&root){roots.push(root)}}iter.MoveNext(&mut has)?;}
            }} rows.push(ProcessFrames{pid:pid as u32,roots});
        }Ok(rows)
    }
    pub async fn measure(app:AppHandle)->Result<serde_json::Value,String>{
        let views:Vec<_>=app.webviews().into_iter().filter(|(key,_)|key.starts_with("site-")).collect();
        if views.is_empty(){return Err("Откройте вкладку с сайтом для измерения ресурсов".into())}
        let (tx,rx)=mpsc::channel();let n=views.len();
        for (key,view) in &views {let key=key.clone();let tx=tx.clone();view.with_webview(move|native|{let id=unsafe{native.controller().CoreWebView2().and_then(|core|core.cast::<ICoreWebView2_20>()).and_then(|core|{let mut id=0;core.FrameId(&mut id)?;Ok(id)})};let _=tx.send((key,id.ok()));}).map_err(|e|e.to_string())?;}
        drop(tx);let deadline=Instant::now()+Duration::from_secs(4);let mut frames=HashMap::new();
        for _ in 0..n{let Some(left)=deadline.checked_duration_since(Instant::now())else{break};match rx.recv_timeout(left){Ok((key,Some(frame)))=>{frames.insert(key,frame);},Ok(_)=>{},Err(_)=>break}}
        let (tx,rx)=mpsc::sync_channel(1);views[0].1.with_webview(move|native|{
            let result=(||->windows::core::Result<()>{let env:ICoreWebView2Environment13=native.environment().cast()?;let tx2=tx.clone();let callback=GetProcessExtendedInfosCompletedHandler::create(Box::new(move|status,collection|{
                let result=match (status,collection){(Ok(()),Some(c))=>unsafe{read_processes(&c).map_err(|_|"Не удалось получить процессы WebView2".to_string())},_=>Err("Не удалось получить процессы WebView2".to_string())};let _=tx2.send(result);Ok(())
            }));unsafe{env.GetProcessExtendedInfos(&callback)?;}Ok(())})();if result.is_err(){let _=tx.send(Err("WebView2 не поддерживает сведения о процессах".to_string()));}
        }).map_err(|e|e.to_string())?;
        let rows=rx.recv_timeout(Duration::from_secs(5)).map_err(|_|"Тайм-аут измерения ресурсов".to_string())??;
        let sample=SAMPLE.get_or_init(||Mutex::new((System::new(),None)));let mut guard=sample.lock().map_err(|_|"Ошибка измерения ресурсов")?;
        let ready=guard.1.is_some_and(|t|t.elapsed()>=Duration::from_secs(1));guard.0.refresh_processes_specifics(ProcessesToUpdate::All,true,ProcessRefreshKind::nothing().with_cpu().with_memory());guard.1=Some(Instant::now());
        let cores=std::thread::available_parallelism().map(|n|n.get()).unwrap_or(1) as f64;
        let mut pids:HashSet<u32>=rows.iter().map(|r|r.pid).collect();pids.insert(std::process::id());let mut total_mem=0u64;let mut total_cpu=0f64;
        for pid in pids{if let Some(p)=guard.0.process(Pid::from_u32(pid)){total_mem=total_mem.saturating_add(p.memory());total_cpu+=p.cpu_usage() as f64/cores;}}
        let mut tabs:HashMap<u64,(f64,f64,bool)>=HashMap::new();for (key,_) in &views {if let Ok(id)=key.trim_start_matches("site-").parse(){tabs.insert(id,(0.,0.,false));}}
        for row in rows {let matching:Vec<u64>=frames.iter().filter_map(|(label,frame)|if row.roots.contains(frame){label.trim_start_matches("site-").parse().ok()}else{None}).collect();if matching.is_empty(){continue}let share=matching.len() as f64;
            if let Some(p)=guard.0.process(Pid::from_u32(row.pid)){for id in matching {if let Some(item)=tabs.get_mut(&id){item.0+=p.memory() as f64/share;item.1+=p.cpu_usage() as f64/cores/share;item.2=true}}}
        }
        let data:Vec<_>=tabs.into_iter().map(|(id,(memory,cpu,known))|serde_json::json!({"id":id,"bytes":if known{Some(memory as u64)}else{None},"cpu":if known&&ready{Some(cpu)}else{None}})).collect();
        Ok(serde_json::json!({"bytes":total_mem,"cpu":if ready{Some(total_cpu)}else{None},"tabs":data,"estimated":true}))
    }
}
#[cfg(windows)] pub use native::measure;
#[cfg(not(windows))] pub async fn measure(_:tauri::AppHandle)->Result<serde_json::Value,String>{Err("Измерение WebView2 доступно только в Windows".into())}

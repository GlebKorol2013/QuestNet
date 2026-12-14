//! When an extension is removed, the WebView2 runtime may open the extension's
//! "uninstall" page in a window of its own, without raising any event that the
//! application can intercept (the log shows no NewWindowRequested for it).
//! QuestNet shows its own local feedback tab instead, so during a short period
//! after a removal request, any *new* visible top-level window that belongs to
//! QuestNet's own process tree (our process or its msedgewebview2 children) and
//! is not one of QuestNet's Tauri windows is logged and closed.
#[cfg(windows)]
mod native {
    use std::{collections::HashSet,time::{Duration,Instant}};
    use tauri::{AppHandle,Emitter,Manager};
    use windows_sys::Win32::Foundation::{HWND,LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows,GetClassNameW,GetWindowTextW,GetWindowThreadProcessId,IsWindowVisible,PostMessageW,WM_CLOSE};
    use sysinfo::{System,ProcessesToUpdate,ProcessRefreshKind,Pid};

    unsafe extern "system" fn collect(hwnd:HWND,lparam:LPARAM)->i32{
        let list=&mut *(lparam as *mut Vec<usize>);
        if IsWindowVisible(hwnd)!=0{list.push(hwnd as usize)}
        1
    }
    fn visible_top_level()->Vec<usize>{
        let mut list:Vec<usize>=Vec::new();
        unsafe{EnumWindows(Some(collect),&mut list as *mut Vec<usize> as LPARAM);}
        list
    }
    fn text(f:unsafe extern "system" fn(HWND,*mut u16,i32)->i32,hwnd:usize)->String{
        let mut buffer=[0u16;256];let n=unsafe{f(hwnd as HWND,buffer.as_mut_ptr(),256)};
        String::from_utf16_lossy(&buffer[..n.clamp(0,256) as usize])
    }
    fn in_our_process_tree(system:&System,mut pid:u32)->bool{
        let ours=std::process::id();
        for _ in 0..8{
            if pid==ours{return true}
            match system.process(Pid::from_u32(pid)).and_then(|p|p.parent()){Some(parent)=>pid=parent.as_u32(),None=>return false}
        }
        false
    }
    pub fn watch(app:AppHandle,id:String){
        std::thread::spawn(move||{
            let baseline:HashSet<usize>=visible_top_level().into_iter().collect();
            let mut handled:HashSet<usize>=HashSet::new();
            let deadline=Instant::now()+Duration::from_secs(25);
            while Instant::now()<deadline{
                std::thread::sleep(Duration::from_millis(120));
                let own:HashSet<usize>=app.windows().values().filter_map(|w|w.hwnd().ok()).map(|h|h.0 as usize).collect();
                let fresh:Vec<usize>=visible_top_level().into_iter().filter(|h|!baseline.contains(h)&&!handled.contains(h)&&!own.contains(h)).collect();
                if fresh.is_empty(){continue}
                let mut system=System::new();system.refresh_processes_specifics(ProcessesToUpdate::All,true,ProcessRefreshKind::nothing());
                for hwnd in fresh{
                    let mut pid=0u32;unsafe{GetWindowThreadProcessId(hwnd as HWND,&mut pid);}
                    let detail=format!("class={} title={} pid={} ours={}",text(GetClassNameW,hwnd),text(GetWindowTextW,hwnd),pid,in_our_process_tree(&system,pid));
                    crate::extension_popup::diagnostic(&app,&id,"new-toplevel-window-after-removal",Some(&detail));
                    if in_our_process_tree(&system,pid){
                        handled.insert(hwnd);
                        unsafe{PostMessageW(hwnd as HWND,WM_CLOSE,0,0);}
                        crate::extension_popup::diagnostic(&app,&id,"stray-window-closed",None);
                        let _=app.emit_to("main","extension-feedback-window-blocked",());
                    }
                }
            }
        });
    }
}
#[cfg(windows)]
pub fn watch_after_removal(app:tauri::AppHandle,id:String){native::watch(app,id)}
#[cfg(not(windows))]
pub fn watch_after_removal(_:tauri::AppHandle,_:String){}

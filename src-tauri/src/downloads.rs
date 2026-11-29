//! WebView2 download integration. COM objects live only on WebView2's UI thread.
#[cfg(windows)]
mod native {
    use std::{cell::RefCell, collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::{LazyLock,Mutex,atomic::{AtomicU64, Ordering}}};
    use tauri::{AppHandle, Emitter, Webview};
    use windows::{core::{Interface, PWSTR, BOOL}};
    use webview2_com::{BytesReceivedChangedEventHandler, DownloadStartingEventHandler, StateChangedEventHandler, take_pwstr,
        Microsoft::Web::WebView2::Win32::{ICoreWebView2_4, ICoreWebView2DownloadOperation,
            COREWEBVIEW2_DOWNLOAD_STATE, COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED,
            COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED, COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON,
            COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED}};

    thread_local! { static OPERATIONS: RefCell<HashMap<u64, ICoreWebView2DownloadOperation>> = RefCell::new(HashMap::new()); }
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);
    static DELETED: LazyLock<Mutex<HashSet<u64>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
    static DELETING: LazyLock<Mutex<HashSet<u64>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
    struct Deleting(u64);
    impl Drop for Deleting { fn drop(&mut self) { if let Ok(mut ids)=DELETING.lock(){ids.remove(&self.0);} } }

    // The path is always fetched from WebView2's own operation by id, not
    // supplied by the frontend. Reject directories, links and invalid paths.
    fn validate_file(path:&str) -> Result<PathBuf,String> {
        use std::os::windows::fs::MetadataExt;
        let p=Path::new(path);
        if !p.is_absolute() || path.contains(['\0','*','?']) || path.starts_with(r"\\?\") {return Err("Недопустимый путь файла".into());}
        let metadata=std::fs::symlink_metadata(p).map_err(|e|if e.kind()==std::io::ErrorKind::NotFound {"Файл не найден: возможно, он уже перемещён или удалён".to_string()} else {format!("Не удалось проверить файл: {e}")})?;
        if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {return Err("Операция доступна только для обычного файла, не для папки или ссылки".into());}
        Ok(p.to_path_buf())
    }

    // Native Shell operations on a blocking thread with its own COM apartment.
    fn operate_file(id:u64,action:&str,path:String,owner:usize)->Result<(),String>{
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::System::Com::{CoInitializeEx,CoUninitialize,COINIT_APARTMENTTHREADED,COINIT_DISABLE_OLE1DDE};
        use windows_sys::Win32::UI::{Shell::{ShellExecuteW,SHFileOperationW,SHFILEOPSTRUCTW,FO_DELETE,FOF_ALLOWUNDO,FOF_NOCONFIRMATION,FOF_WANTNUKEWARNING},WindowsAndMessaging::SW_SHOWNORMAL};
        let p=validate_file(&path)?;
        let mut wide:Vec<u16>=p.as_os_str().encode_wide().collect();wide.push(0);
        let initialized=unsafe{CoInitializeEx(None,COINIT_APARTMENTTHREADED|COINIT_DISABLE_OLE1DDE)};
        if initialized.is_err(){return Err("Не удалось подготовить Проводник Windows".into());}
        let hwnd=owner as *mut std::ffi::c_void;
        let result=unsafe {
            if action=="open" {
                let h=ShellExecuteW(hwnd,std::ptr::null(),wide.as_ptr(),std::ptr::null(),std::ptr::null(),SW_SHOWNORMAL);
                if (h as isize)<=32 {Err("Не удалось открыть файл: проверьте приложение по умолчанию и доступ к файлу".into())} else {Ok(())}
            } else {
                // SHFileOperation requires a double-NUL-terminated list of full paths.
                // FOF_WANTNUKEWARNING asks again if Windows cannot recycle the file.
                wide.push(0);
                let mut op=SHFILEOPSTRUCTW {hwnd,wFunc:FO_DELETE,pFrom:wide.as_ptr(),fFlags:(FOF_ALLOWUNDO|FOF_NOCONFIRMATION|FOF_WANTNUKEWARNING) as u16,..Default::default()};
                let code=SHFileOperationW(&mut op);
                if op.fAnyOperationsAborted!=0{Err("Удаление отменено".into())}
                else if code!=0 {Err(format!("Не удалось удалить файл (ошибка Windows {code})"))}
                else {match std::fs::symlink_metadata(&p) {
                    Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{if let Ok(mut ids)=DELETED.lock(){ids.insert(id);}Ok(())},
                    Ok(_)=>Err("Windows не удалил файл".into()),
                    Err(_)=>Err("Не удалось проверить результат удаления".into()),
                }}
            }
        };
        unsafe{CoUninitialize()};result
    }


    unsafe fn emit_update(app: &AppHandle, id: u64, op: &ICoreWebView2DownloadOperation) -> windows::core::Result<()> {
        let mut received = 0i64;
        let mut total = -1i64;
        let mut status = COREWEBVIEW2_DOWNLOAD_STATE::default();
        let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
        let mut resumable = BOOL(0);
        let mut path = PWSTR::null();
        let mut uri = PWSTR::null();
        op.BytesReceived(&mut received)?;
        op.TotalBytesToReceive(&mut total)?;
        op.State(&mut status)?;
        let _ = op.CanResume(&mut resumable);
        if status == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED { let _ = op.InterruptReason(&mut reason); }
        let _ = op.ResultFilePath(&mut path);
        let _ = op.Uri(&mut uri);
        let status = if status == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED { "done" }
            else if status == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED && reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED { "paused" }
            else if status == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED { "interrupted" }
            else { "downloading" };
        let _ = app.emit_to("main", "download-update", serde_json::json!({
            "id":id, "received":received, "total":total, "status":status,
            "canResume":resumable.as_bool(), "path":take_pwstr(path), "url":take_pwstr(uri)
        }));
        Ok(())
    }

    pub fn install(view: &Webview, app: AppHandle) -> Result<(), String> {
        view.with_webview(move |platform| {
            let result = (|| -> windows::core::Result<()> {
                let core = unsafe { platform.controller().CoreWebView2()? };
                let core4: ICoreWebView2_4 = core.cast()?;
                let handler_app = app.clone();
                let handler = DownloadStartingEventHandler::create(Box::new(move |_sender, args| {
                    let Some(args) = args else { return Ok(()); };
                    let op = unsafe { args.DownloadOperation()? };
                    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
                    let progress_app = handler_app.clone();
                    let progress = BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
                        if let Some(op) = op { let _ = unsafe { emit_update(&progress_app, id, &op) }; }
                        Ok(())
                    }));
                    let state_app = handler_app.clone();
                    let changed = StateChangedEventHandler::create(Box::new(move |op, _| {
                        if let Some(op) = op { let _ = unsafe { emit_update(&state_app, id, &op) }; }
                        Ok(())
                    }));
                    unsafe {
                        op.add_BytesReceivedChanged(&progress, &mut 0i64)?;
                        op.add_StateChanged(&changed, &mut 0i64)?;
                        args.SetHandled(true)?;
                    }
                    OPERATIONS.with(|ops| { ops.borrow_mut().insert(id,op.clone()); });
                    let _ = unsafe { emit_update(&handler_app, id, &op) };
                    Ok(())
                }));
                unsafe { core4.add_DownloadStarting(&handler, &mut 0i64)?; }
                Ok(())
            })();
            if result.is_err() { let _ = app.emit_to("main", "download-error", "Не удалось подключить менеджер загрузок WebView2"); }
        }).map_err(|e| e.to_string())
    }

    pub async fn action(app: AppHandle, id: u64, action: String) -> Result<(), String> {
        use tauri::Manager;
        if !matches!(action.as_str(),"pause"|"resume"|"cancel"|"folder"|"open"|"delete"){return Err("Неизвестное действие".into());}
        if DELETED.lock().map_err(|_|"Ошибка загрузок")?.contains(&id){return Err("Файл уже удалён".into());}
        let guard=if action=="delete" {
            let mut ids=DELETING.lock().map_err(|_|"Ошибка загрузок")?;
            if !ids.insert(id){return Err("Удаление файла уже выполняется".into());}
            Some(Deleting(id))
        } else {None};
        let (tx,rx)=std::sync::mpsc::sync_channel::<Result<Option<String>,String>>(1);
        let requested=action.clone();
        app.run_on_main_thread(move || {
            let result=OPERATIONS.with(|ops| {
                let ops=ops.borrow();
                let op=ops.get(&id).ok_or_else(||"Загрузка больше недоступна".to_string())?;
                unsafe {match requested.as_str() {
                    "pause"=>{op.Pause().map_err(|_|"Не удалось приостановить загрузку".to_string())?;Ok(None)},
                    "resume"=>{op.Resume().map_err(|_|"Эту загрузку нельзя возобновить".to_string())?;Ok(None)},
                    "cancel"=>{op.Cancel().map_err(|_|"Не удалось отменить загрузку".to_string())?;Ok(None)},
                    "folder"|"open"|"delete"=>{
                        if requested!="folder" {let mut status=COREWEBVIEW2_DOWNLOAD_STATE::default();op.State(&mut status).map_err(|_|"Статус загрузки недоступен".to_string())?;if status!=COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED{return Err("Действие доступно после завершения загрузки".into());}}
                        let mut raw=PWSTR::null();op.ResultFilePath(&mut raw).map_err(|_|"Путь файла недоступен".to_string())?;
                        let path=take_pwstr(raw);if path.is_empty(){return Err("Путь файла недоступен".into());}Ok(Some(path))
                    },
                    _=>Err("Неизвестное действие".into()),
                }}
            });
            let _=tx.send(result);
        }).map_err(|e|e.to_string())?;
        let path=rx.recv_timeout(std::time::Duration::from_secs(5)).map_err(|_|"Операция с загрузкой не ответила".to_string())??;
        let Some(path)=path else{return Ok(())};
        if action=="folder" {
            std::process::Command::new("explorer.exe").arg("/select,").arg(path).spawn().map_err(|_|"Не удалось открыть проводник".to_string())?;
            return Ok(());
        }
        let owner=app.get_window("main").and_then(|w|w.hwnd().ok()).map(|h|h.0 as usize).unwrap_or(0);
        // Use a fresh native thread to guarantee an STA COM apartment, even
        // if Tokio's blocking-pool workers already have a different COM mode.
        tauri::async_runtime::spawn_blocking(move || {
            std::thread::spawn(move || {let _guard=guard;operate_file(id,&action,path,owner)})
                .join().map_err(|_|"Ошибка операции с файлом".to_string())?
        }).await.map_err(|_|"Ошибка операции с файлом".to_string())?
    }

}

#[cfg(windows)]
pub use native::{action, install};
#[cfg(not(windows))]
pub fn install(_view: &tauri::Webview, _app: tauri::AppHandle) -> Result<(), String> { Ok(()) }
#[cfg(not(windows))]
pub async fn action(_app: tauri::AppHandle, _id: u64, _action: String) -> Result<(), String> { Err("Управление загрузками доступно только в Windows".into()) }

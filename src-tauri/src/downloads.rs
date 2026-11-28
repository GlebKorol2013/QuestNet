//! WebView2 download integration. COM objects live only on WebView2's UI thread.
#[cfg(windows)]
mod native {
    use std::{cell::RefCell, collections::HashMap, sync::atomic::{AtomicU64, Ordering}};
    use tauri::{AppHandle, Emitter, Webview};
    use windows::{core::{Interface, PWSTR, BOOL}};
    use webview2_com::{BytesReceivedChangedEventHandler, DownloadStartingEventHandler, StateChangedEventHandler, take_pwstr,
        Microsoft::Web::WebView2::Win32::{ICoreWebView2_4, ICoreWebView2DownloadOperation,
            COREWEBVIEW2_DOWNLOAD_STATE, COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED,
            COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED, COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON,
            COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED}};

    thread_local! { static OPERATIONS: RefCell<HashMap<u64, ICoreWebView2DownloadOperation>> = RefCell::new(HashMap::new()); }
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);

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
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        app.run_on_main_thread(move || {
            let result = OPERATIONS.with(|ops| {
                let ops = ops.borrow();
                let op = ops.get(&id).ok_or_else(|| "Загрузка больше недоступна".to_string())?;
                unsafe {
                    match action.as_str() {
                        "pause" => op.Pause().map_err(|_| "Не удалось приостановить загрузку".to_string()),
                        "resume" => op.Resume().map_err(|_| "Эту загрузку нельзя возобновить".to_string()),
                        "cancel" => op.Cancel().map_err(|_| "Не удалось отменить загрузку".to_string()),
                        "folder" => {
                            let mut path = PWSTR::null();
                            op.ResultFilePath(&mut path).map_err(|_| "Путь файла недоступен".to_string())?;
                            let path = take_pwstr(path);
                            if path.is_empty() { return Err("Путь файла недоступен".to_string()); }
                            std::process::Command::new("explorer.exe").arg("/select,").arg(path).spawn().map_err(|_| "Не удалось открыть проводник".to_string())?;
                            Ok(())
                        },
                        _ => Err("Неизвестное действие".to_string()),
                    }
                }
            });
            let _ = tx.send(result);
        }).map_err(|e| e.to_string())?;
        rx.recv_timeout(std::time::Duration::from_secs(5)).map_err(|_| "Операция с загрузкой не ответила".to_string())?
    }
}

#[cfg(windows)]
pub use native::{action, install};
#[cfg(not(windows))]
pub fn install(_view: &tauri::Webview, _app: tauri::AppHandle) -> Result<(), String> { Ok(()) }
#[cfg(not(windows))]
pub async fn action(_app: tauri::AppHandle, _id: u64, _action: String) -> Result<(), String> { Err("Управление загрузками доступно только в Windows".into()) }

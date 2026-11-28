//! WebView2 profile extension API; no Chrome Web Store integration.
#[cfg(windows)]
mod native {
    use std::{path::{Path,PathBuf}, io::{Read,Seek,SeekFrom}, sync::atomic::{AtomicU64,Ordering}};
    use tauri::{AppHandle,Emitter,Manager,Webview};
    use tauri_plugin_dialog::DialogExt;
    use windows::core::{Interface,PCWSTR,PWSTR,BOOL};
    use webview2_com::{take_pwstr,ProfileAddBrowserExtensionCompletedHandler,ProfileGetBrowserExtensionsCompletedHandler,BrowserExtensionEnableCompletedHandler,
        Microsoft::Web::WebView2::Win32::{ICoreWebView2_13,ICoreWebView2Profile7}};
    static IMPORT_ID:AtomicU64=AtomicU64::new(1);
    fn site(app:&AppHandle)->Result<Webview,String>{app.webviews().into_iter().find(|(label,_)|label.starts_with("site-")).map(|(_,v)|v).ok_or("Откройте любую вкладку с сайтом перед настройкой расширений".into())}
    fn fail(app:&AppHandle,message:&str){let _=app.emit_to("main","extensions-error",message);}
    fn profile(platform:&tauri::webview::PlatformWebview)->windows::core::Result<ICoreWebView2Profile7>{unsafe{let core:ICoreWebView2_13=platform.controller().CoreWebView2()?.cast()?;core.Profile()?.cast()}}
    pub fn refresh(app:AppHandle)->Result<(),String>{
        let view=site(&app)?;
        view.with_webview(move|platform|{
            let result=(||->windows::core::Result<()>{
                let profile=profile(&platform)?;let app2=app.clone();
                let done=ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move|status,list|{
                    if status.is_err(){fail(&app2,"Не удалось получить расширения WebView2");return Ok(())}
                    let Some(list)=list else {fail(&app2,"Пустой ответ WebView2");return Ok(())};
                    let mut count=0;unsafe{list.Count(&mut count)?;}
                    let mut rows=Vec::new();
                    for i in 0..count.min(1000){unsafe{
                        let ext=list.GetValueAtIndex(i)?;let(mut id,mut name,mut enabled)=(PWSTR::null(),PWSTR::null(),BOOL(0));
                        ext.Id(&mut id)?;ext.Name(&mut name)?;ext.IsEnabled(&mut enabled)?;
                        rows.push(serde_json::json!({"id":take_pwstr(id),"name":take_pwstr(name),"enabled":enabled.as_bool()}));
                    }}
                    let _=app2.emit_to("main","extensions-list",rows);Ok(())
                }));
                unsafe{profile.GetBrowserExtensions(&done)?;}Ok(())
            })();if result.is_err(){fail(&app,"WebView2 не поддерживает управление расширениями")}
        }).map_err(|e|e.to_string())
    }
    fn install(app:AppHandle,path:PathBuf)->Result<(),String>{
        if !path.join("manifest.json").is_file(){return Err("В папке расширения нет manifest.json".into())}
        let view=site(&app)?;
        view.with_webview(move|platform|{
            let result=(||->windows::core::Result<()>{let profile=profile(&platform)?;
                let path:Vec<u16>=path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                let app2=app.clone();let done=ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move|status,_ext|{
                    if status.is_ok(){let _=app2.emit_to("main","extensions-changed",());}
                    else{fail(&app2,"Не удалось установить расширение. Оно может быть несовместимо с WebView2.")};Ok(())
                }));unsafe{profile.AddBrowserExtension(PCWSTR(path.as_ptr()),&done)?;}Ok(())
            })();if result.is_err(){fail(&app,"Не удалось начать установку расширения")}
        }).map_err(|e|e.to_string())
    }
    use std::os::windows::ffi::OsStrExt;
    pub async fn pick_install(app:AppHandle,kind:String)->Result<(),String>{
        site(&app)?;
        let selected=match kind.as_str(){"folder"=>app.dialog().file().blocking_pick_folder(),"crx"=>app.dialog().file().add_filter("Chrome extension",&["crx"]).blocking_pick_file(),_=>return Err("Неизвестный тип расширения".into())};
        let Some(file)=selected else{return Ok(())};let path=file.into_path().map_err(|_|"Не удалось открыть выбранный путь")?;
        let path=if kind=="crx"{unpack_crx(&path)?}else{path};install(app,path)
    }
    pub fn toggle(app:AppHandle,id:String,enabled:bool)->Result<(),String>{
        if id.len()>100||!id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'||c==b'_'){return Err("Некорректный идентификатор".into())}
        let view=site(&app)?;
        view.with_webview(move|platform|{
            let result=(||->windows::core::Result<()>{let profile=profile(&platform)?;let app2=app.clone();
                let done=ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move|status,list|{
                    if status.is_err(){fail(&app2,"Не удалось получить расширения");return Ok(())}let Some(list)=list else{return Ok(())};
                    let mut n=0;unsafe{list.Count(&mut n)?;}for i in 0..n.min(1000){unsafe{let ext=list.GetValueAtIndex(i)?;let mut key=PWSTR::null();ext.Id(&mut key)?;if take_pwstr(key)==id{
                        let app3=app2.clone();let complete=BrowserExtensionEnableCompletedHandler::create(Box::new(move|status|{if status.is_ok(){let _=app3.emit_to("main","extensions-changed",());}else{fail(&app3,"Не удалось изменить состояние расширения")};Ok(())}));ext.Enable(enabled,&complete)?;return Ok(())
                    }}}fail(&app2,"Расширение не найдено");Ok(())
                }));unsafe{profile.GetBrowserExtensions(&done)?;}Ok(())
            })();if result.is_err(){fail(&app,"Управление расширениями недоступно")}
        }).map_err(|e|e.to_string())
    }
    fn is_windows_device(component:&str)->bool {
        let stem=component.split('.').next().unwrap_or("").to_ascii_uppercase();
        matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"COM1"|"COM2"|"COM3"|"COM4"|"COM5"|"COM6"|"COM7"|"COM8"|"COM9"|"LPT1"|"LPT2"|"LPT3"|"LPT4"|"LPT5"|"LPT6"|"LPT7"|"LPT8"|"LPT9")
    }
    /// Extracts CRX2/CRX3 ZIP payload with strict path and size limits. This does
    /// not verify CRX publisher signatures: the UI must clearly warn the user.
    fn unpack_crx(path:&Path)->Result<PathBuf,String>{
        const MAX_PACKAGE:u64=150*1024*1024;const MAX_UNPACKED:u64=250*1024*1024;
        let mut file=std::fs::File::open(path).map_err(|_|"Не удалось открыть CRX")?;
        let len=file.metadata().map_err(|_|"Не удалось проверить размер CRX")?.len();if len>MAX_PACKAGE||len<12{return Err("CRX слишком большой или повреждён".into())}
        let mut header=[0u8;12];file.read_exact(&mut header).map_err(|_|"Повреждённый CRX")?;
        if &header[..4]!=b"Cr24"{return Err("Неверный формат CRX".into())}let version=u32::from_le_bytes(header[4..8].try_into().unwrap());let first=u32::from_le_bytes(header[8..12].try_into().unwrap()) as u64;
        let offset=match version{3=>12u64.checked_add(first),2=>{let mut b=[0u8;4];file.read_exact(&mut b).map_err(|_|"Повреждённый CRX")?;16u64.checked_add(first).and_then(|n|n.checked_add(u32::from_le_bytes(b) as u64))},_=>None}.ok_or("Версия CRX не поддерживается")?;
        if offset>4*1024*1024||offset>=len{return Err("Некорректный заголовок CRX".into())}file.seek(SeekFrom::Start(offset)).map_err(|_|"Повреждённый CRX")?;
        let mut payload=Vec::new();file.read_to_end(&mut payload).map_err(|_|"Не удалось прочитать CRX")?;let mut zip=zip::ZipArchive::new(std::io::Cursor::new(payload)).map_err(|_|"CRX не содержит корректный ZIP")?;
        if zip.len()>2000{return Err("Слишком много файлов в CRX".into())}
        let root=std::env::var_os("APPDATA").ok_or("Не задан APPDATA")?;let parent=PathBuf::from(root).join("QuestNet").join("extensions");std::fs::create_dir_all(&parent).map_err(|_|"Не удалось создать каталог расширений")?;let dest=parent.join(format!("import-{}-{}",std::process::id(),IMPORT_ID.fetch_add(1,Ordering::Relaxed)));
        std::fs::create_dir(&dest).map_err(|_|"Не удалось создать новую папку расширения")?;
        let extract=(||->Result<(),String>{let mut total=0u64;for i in 0..zip.len(){let item=zip.by_index(i).map_err(|_|"Ошибка чтения CRX")?;let name=item.name().to_owned();
            if name.contains('\\')||name.contains(':')||name.split('/').any(|s|s==".."||s=="."||s.ends_with(' ')||s.ends_with('.')||is_windows_device(s)){return Err("Недопустимый путь в CRX".into())}
            let relative=item.enclosed_name().ok_or("Недопустимый путь в CRX")?;if item.unix_mode().is_some_and(|m|m&0o170000==0o120000){return Err("Ссылки внутри CRX не разрешены".into())}
            total=total.checked_add(item.size()).ok_or("CRX слишком большой")?;if total>MAX_UNPACKED{return Err("CRX слишком большой после распаковки".into())}
            let out=dest.join(relative);if item.is_dir(){std::fs::create_dir_all(out).map_err(|_|"Ошибка распаковки")?;}else{if let Some(parent)=out.parent(){std::fs::create_dir_all(parent).map_err(|_|"Ошибка распаковки")?;}let mut target=std::fs::OpenOptions::new().write(true).create_new(true).open(out).map_err(|_|"Конфликт или ошибка файла CRX")?;let expected=item.size();let copied=std::io::copy(&mut item.take(expected.saturating_add(1)),&mut target).map_err(|_|"Ошибка распаковки CRX")?;if copied!=expected{return Err("Неверный размер файла CRX".into())}}}
            if !dest.join("manifest.json").is_file(){return Err("В CRX нет manifest.json в корне".into())}Ok(())})();
        if let Err(e)=extract{let _=std::fs::remove_dir_all(&dest);return Err(e)}Ok(dest)
    }
}
#[cfg(windows)] pub use native::{pick_install,refresh,toggle};
#[cfg(not(windows))] pub async fn pick_install(_:tauri::AppHandle,_:String)->Result<(),String>{Err("Расширения доступны только в Windows".into())}
#[cfg(not(windows))] pub fn refresh(_:tauri::AppHandle)->Result<(),String>{Err("Расширения доступны только в Windows".into())}
#[cfg(not(windows))] pub fn toggle(_:tauri::AppHandle,_:String,_:bool)->Result<(),String>{Err("Расширения доступны только в Windows".into())}

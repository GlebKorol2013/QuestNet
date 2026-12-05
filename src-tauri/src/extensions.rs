//! WebView2 Profile7 extension management.
#[cfg(windows)]
mod native {
    use std::{path::{Path,PathBuf}, io::{Read,Seek,SeekFrom}, sync::{atomic::{AtomicU64,Ordering},Mutex,OnceLock},collections::HashSet};
    static ENABLED:OnceLock<Mutex<HashSet<String>>>=OnceLock::new();
    pub fn known_enabled(id:&str)->bool{ENABLED.get_or_init(Default::default).lock().map(|x|x.contains(id)).unwrap_or(false)}
    use tauri::{AppHandle,Emitter,Manager,Webview};
    use tauri_plugin_dialog::DialogExt;
    use windows::core::{Interface,PCWSTR,PWSTR,BOOL};
    use webview2_com::{take_pwstr,ProfileAddBrowserExtensionCompletedHandler,ProfileGetBrowserExtensionsCompletedHandler,BrowserExtensionEnableCompletedHandler,
        Microsoft::Web::WebView2::Win32::{ICoreWebView2_13,ICoreWebView2Profile7}};
    static IMPORT_ID:AtomicU64=AtomicU64::new(1);
    fn site(app:&AppHandle)->Result<Webview,String>{app.webviews().into_iter().find(|(label,_)|label.starts_with("site-")).map(|(_,v)|v).ok_or("Откройте любую вкладку с сайтом перед настройкой расширений".into())}
    fn fail(app:&AppHandle,message:&str){let _=app.emit_to("main","extensions-error",message);}
    fn profile(platform:&tauri::webview::PlatformWebview)->windows::core::Result<ICoreWebView2Profile7>{unsafe{let core:ICoreWebView2_13=platform.controller().CoreWebView2()?.cast()?;core.Profile()?.cast()}}
    pub fn ensure_site(app:&AppHandle)->Result<(),String>{site(app).map(|_|())}
    pub fn refresh(app:AppHandle)->Result<(),String>{
        let view=site(&app)?;
        view.with_webview(move|platform|{
            let result=(||->windows::core::Result<()>{
                let profile=profile(&platform)?;let app2=app.clone();
                let done=ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move|status,list|{
                    if status.is_err(){fail(&app2,"Не удалось получить расширения WebView2");return Ok(())}
                    let Some(list)=list else {fail(&app2,"Пустой ответ WebView2");return Ok(())};
                    let mut count=0;unsafe{list.Count(&mut count)?;}
                    let mut rows=Vec::new();let mut enabled_ids=HashSet::new();let mut icon_budget=2*1024*1024usize;
                    for i in 0..count.min(1000){unsafe{
                        let ext=list.GetValueAtIndex(i)?;let(mut id,mut name,mut enabled)=(PWSTR::null(),PWSTR::null(),BOOL(0));
                        ext.Id(&mut id)?;ext.Name(&mut name)?;ext.IsEnabled(&mut enabled)?;
                        let id=take_pwstr(id);let api_name=take_pwstr(name);
                        let is_enabled=enabled.as_bool();if is_enabled{enabled_ids.insert(id.clone());}
                        let mut meta=metadata(&app2,&id);let title=meta.name.clone().unwrap_or(api_name);
                        if let Some(icon)=&meta.icon_data {if icon.len()>icon_budget{meta.icon_data=None}else{icon_budget-=icon.len()}}
                        rows.push(serde_json::json!({"id":id,"name":title,"enabled":is_enabled,"popup":meta.popup_path.is_some(),"iconData":meta.icon_data}));
                    }}
                    if let Ok(mut known)=ENABLED.get_or_init(Default::default).lock(){*known=enabled_ids;}
                    let _=app2.emit_to("main","extensions-list",rows);Ok(())
                }));
                unsafe{profile.GetBrowserExtensions(&done)?;}Ok(())
            })();if result.is_err(){fail(&app,"WebView2 не поддерживает управление расширениями")}
        }).map_err(|e|e.to_string())
    }
    pub fn metadata(app:&AppHandle,id:&str)->crate::extension_assets::Metadata{
        use tauri_plugin_store::StoreExt;
        use std::os::windows::fs::MetadataExt;
        if !crate::store_crx::valid_id(id){return Default::default()}
        let indexed=|name:&str|app.store(name).ok().and_then(|s|s.get(id)).and_then(|v|v.as_str().map(PathBuf::from));
        if let (Some(root),Some(path))=(std::env::var_os("LOCALAPPDATA").map(PathBuf::from).map(|p|p.join("QuestNet").join("extensions")),indexed("store-extension-index.json")){
            if let (Ok(root),Ok(path))=(std::fs::canonicalize(root),std::fs::canonicalize(path)){
                if path.parent()==Some(root.as_path())&&crate::extension_assets::manifest_id(&path).as_deref()==Some(id){return crate::extension_assets::inspect(&path)}
            }
        }
        // Manual installations are indexed exclusively after the native file picker and WebView2 callback.
        if let Some(path)=indexed("manual-extension-index.json"){
            if let Ok(meta)=std::fs::symlink_metadata(&path){if meta.is_dir()&&meta.file_attributes()&0x400==0 {
                if let Ok(path)=std::fs::canonicalize(path){let declared=crate::extension_assets::manifest_id(&path);
                    if declared.as_deref().is_none_or(|key|key==id){return crate::extension_assets::inspect(&path)}
                }
            }}
        }
        Default::default()
    }
    pub fn install_store_path(app:AppHandle,path:PathBuf,id:String)->Result<(),String>{let cleanup=path.clone();let result=install_verified(app,path,id);if result.is_err(){let _=std::fs::remove_dir_all(cleanup);}result}
    fn install_verified(app:AppHandle,path:PathBuf,expected_id:String)->Result<(),String>{
        use tauri_plugin_store::StoreExt;
        if !path.join("manifest.json").is_file(){return Err("В папке расширения нет manifest.json".into())}
        let view=site(&app)?;let immediate_path=path.clone();
        let scheduled=view.with_webview(move|platform|{
            let result=(||->windows::core::Result<()>{let profile=profile(&platform)?;
                let path_wide:Vec<u16>=path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                let app2=app.clone();let saved_path=path.clone();let expected=expected_id.clone();
                let done=ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move|status,ext|{
                    if status.is_err(){let _=std::fs::remove_dir_all(&saved_path);fail(&app2,&format!("WebView2 отклонил расширение: {status:?}"));return Ok(())}
                    let Some(ext)=ext else{fail(&app2,"WebView2 не вернул сведения об установленном расширении");return Ok(())};
                    let mut id=PWSTR::null();if let Err(error)=unsafe{ext.Id(&mut id)}{fail(&app2,&format!("WebView2 не вернул ID: {error}"));return Ok(())}
                    let actual=take_pwstr(id);
                    if actual!=expected {
                        let app3=app2.clone();let cleanup=saved_path.clone();
                        let removed=webview2_com::BrowserExtensionRemoveCompletedHandler::create(Box::new(move|result|{if result.is_ok(){let _=std::fs::remove_dir_all(&cleanup);}else{fail(&app3,"Не удалось удалить расширение с неверным ID")}Ok(())}));
                        if unsafe{ext.Remove(&removed)}.is_err(){fail(&app2,"Не удалось запросить удаление расширения с неверным ID")}
                        fail(&app2,"WebView2 вернул неверный ID; запрошено удаление расширения");return Ok(())
                    }
                    if let Ok(manual)=app2.store("manual-extension-index.json"){manual.delete(&actual);let _=manual.save();}
                    match app2.store("store-extension-index.json") {
                        Ok(index)=>{index.set(actual.clone(),serde_json::Value::String(saved_path.to_string_lossy().to_string()));if let Err(e)=index.save(){fail(&app2,&format!("Расширение установлено, но индекс не сохранён: {e}"));}},
                        Err(e)=>fail(&app2,&format!("Расширение установлено, но индекс недоступен: {e}")),
                    }
                    let _=app2.emit_to("main","extension-installed",serde_json::json!({"id":actual}));
                    let _=app2.emit_to("main","extensions-changed",());Ok(())
                }));unsafe{profile.AddBrowserExtension(PCWSTR(path_wide.as_ptr()),&done)?;}Ok(())
            })();if let Err(error)=result{let _=std::fs::remove_dir_all(&path);fail(&app,&format!("WebView2 не смог начать установку: {error}"));}
        }).map_err(|e|e.to_string());
        if scheduled.is_err(){let _=std::fs::remove_dir_all(immediate_path);}scheduled
    }
    fn install(app:AppHandle,path:PathBuf)->Result<(),String>{
        if !path.join("manifest.json").is_file(){return Err("В папке расширения нет manifest.json".into())}
        let view=site(&app)?;
        view.with_webview(move|platform|{
            let result=(||->windows::core::Result<()>{let profile=profile(&platform)?;
                let selected=path.clone();let path:Vec<u16>=path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                let app2=app.clone();let done=ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move|status,ext|{
                    if status.is_ok(){
                        if let Some(ext)=ext {let mut id=PWSTR::null();if unsafe{ext.Id(&mut id)}.is_ok(){let id=take_pwstr(id);if crate::store_crx::valid_id(&id){use tauri_plugin_store::StoreExt;if let Ok(index)=app2.store("manual-extension-index.json"){index.set(id.clone(),serde_json::Value::String(selected.to_string_lossy().to_string()));let _=index.save();}if let Ok(index)=app2.store("store-extension-index.json"){index.delete(&id);let _=index.save();}}}}
                        let _=app2.emit_to("main","extensions-changed",());
                    }else{fail(&app2,"Не удалось установить расширение. Оно может быть несовместимо с WebView2.")};Ok(())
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
                        let app3=app2.clone();let changed=id.clone();let complete=BrowserExtensionEnableCompletedHandler::create(Box::new(move|status|{if status.is_ok(){if let Ok(mut ids)=ENABLED.get_or_init(Default::default).lock(){if enabled{ids.insert(changed.clone());}else{ids.remove(&changed);}}if !enabled{if let Some(w)=app3.get_webview_window(&format!("extension-popup-{changed}")){let _=w.close();}}let _=app3.emit_to("main","extensions-changed",());}else{fail(&app3,"Не удалось изменить состояние расширения")};Ok(())}));ext.Enable(enabled,&complete)?;return Ok(())
                    }}}fail(&app2,"Расширение не найдено");Ok(())
                }));unsafe{profile.GetBrowserExtensions(&done)?;}Ok(())
            })();if result.is_err(){fail(&app,"Управление расширениями недоступно")}
        }).map_err(|e|e.to_string())
    }
    /// Folder of a Web Store installation, only if it sits directly in the extensions root and its manifest key matches the ID.
    fn store_dir_of(app:&AppHandle,id:&str)->Option<PathBuf>{
        use tauri_plugin_store::StoreExt;
        let root=std::fs::canonicalize(std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?.join("QuestNet").join("extensions")).ok()?;
        let path=std::fs::canonicalize(app.store("store-extension-index.json").ok()?.get(id)?.as_str().map(PathBuf::from)?).ok()?;
        if path.parent()==Some(root.as_path())&&crate::extension_assets::manifest_id(&path).as_deref()==Some(id){Some(path)}else{None}
    }
    pub fn remove(app:AppHandle,id:String)->Result<(),String>{
        if !crate::store_crx::valid_id(&id){return Err("Некорректный ID расширения".into())}
        crate::extension_popup::diagnostic(&app,&id,"remove-command-start",None);
        let view=site(&app)?;
        crate::feedback_url::begin_removal();
        crate::stray_windows::watch_after_removal(app.clone(),id.clone());
        let store_dir=store_dir_of(&app,&id);
        view.with_webview(move|platform|{
            let result=(||->windows::core::Result<()>{let profile=profile(&platform)?;let app2=app.clone();
                let list_done=ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move|status,list|{
                    if status.is_err(){crate::extension_popup::diagnostic(&app2,&id,"remove-list-error",Some("GetBrowserExtensions failed"));fail(&app2,"Не удалось получить расширения WebView2");return Ok(())}
                    let Some(list)=list else{fail(&app2,"Пустой ответ WebView2");return Ok(())};let mut n=0;unsafe{list.Count(&mut n)?};
                    crate::extension_popup::diagnostic(&app2,&id,"remove-list-ready",Some(&format!("count={n}")));
                    for i in 0..n.min(1000){unsafe{let ext=list.GetValueAtIndex(i)?;let mut key=PWSTR::null();ext.Id(&mut key)?;if take_pwstr(key)!=id{continue}
                        let app3=app2.clone();let removed_id=id.clone();let store_dir=store_dir.clone();
                        let done=webview2_com::BrowserExtensionRemoveCompletedHandler::create(Box::new(move|status|{
                            if status.is_err(){crate::extension_popup::diagnostic(&app3,&removed_id,"remove-completed-error",Some(&format!("{status:?}")));fail(&app3,&format!("WebView2 не удалил расширение: {status:?}"));return Ok(())}
                            crate::extension_popup::diagnostic(&app3,&removed_id,"remove-completed-success",None);
                            if let Ok(mut enabled)=ENABLED.get_or_init(Default::default).lock(){enabled.remove(&removed_id);}
                            if let Some(w)=app3.get_webview_window(&format!("extension-popup-{removed_id}")){let _=w.close();}
                            use tauri_plugin_store::StoreExt;
                            for name in ["store-extension-index.json","manual-extension-index.json"]{if let Ok(index)=app3.store(name){index.delete(&removed_id);let _=index.save();}}
                            // Only a folder created by the verified Chrome Web Store installer is deleted; manually imported folders belong to the user.
                            let files_deleted=store_dir.as_ref().is_some_and(|dir|std::fs::remove_dir_all(dir).is_ok());
                            let _=app3.emit_to("main","extension-removed",serde_json::json!({"id":removed_id,"filesDeleted":files_deleted}));
                            let _=app3.emit_to("main","extensions-changed",());Ok(())
                        }));
                        crate::extension_popup::diagnostic(&app2,&id,"remove-request-submitted",None);
                        if let Err(e)=ext.Remove(&done){crate::extension_popup::diagnostic(&app2,&id,"remove-request-error",Some(&e.to_string()));fail(&app2,&format!("Не удалось начать удаление: {e}"))}return Ok(())
                    }}
                    fail(&app2,"Расширение не найдено в профиле WebView2");Ok(())
                }));unsafe{profile.GetBrowserExtensions(&list_done)?;}Ok(())
            })();if let Err(e)=result{fail(&app,&format!("Удаление расширений недоступно: {e}"));}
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
#[cfg(windows)] pub use native::{pick_install,refresh,toggle,ensure_site,install_store_path,metadata,known_enabled,remove};
#[cfg(not(windows))] pub async fn pick_install(_:tauri::AppHandle,_:String)->Result<(),String>{Err("Расширения доступны только в Windows".into())}
#[cfg(not(windows))] pub fn refresh(_:tauri::AppHandle)->Result<(),String>{Err("Расширения доступны только в Windows".into())}
#[cfg(not(windows))] pub fn toggle(_:tauri::AppHandle,_:String,_:bool)->Result<(),String>{Err("Расширения доступны только в Windows".into())}

#[cfg(not(windows))] pub fn ensure_site(_: &tauri::AppHandle)->Result<(),String>{Err("Расширения доступны только в Windows".into())}
#[cfg(not(windows))] pub fn install_store_path(_:tauri::AppHandle,_:std::path::PathBuf,_:String)->Result<(),String>{Err("Расширения доступны только в Windows".into())}

#[cfg(not(windows))] pub fn remove(_:tauri::AppHandle,_:String)->Result<(),String>{Err("Расширения доступны только в Windows".into())}

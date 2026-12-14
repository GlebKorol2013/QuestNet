use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, Webview, WebviewUrl, LogicalPosition, LogicalSize};
use tauri::webview::{WebviewBuilder, NewWindowResponse, PageLoadEvent};
use tauri_plugin_store::StoreExt;
use questai_core::{Message, Provider, QuestAiSession, custom_endpoint};
use sha2::{Digest, Sha256};

pub(crate) fn shell(view: &Webview) -> Result<(), String> {
    if view.label() == "main" { Ok(()) } else { Err("Доступ запрещён".into()) }
}
fn label(id: u64) -> String { format!("site-{id}") }
pub(crate) fn profile() -> Result<PathBuf, String> {
    let appdata = std::env::var_os("APPDATA").ok_or("Не задан APPDATA")?;
    let dir = PathBuf::from(appdata).join("QuestNet").join("profile");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}
/// A local .htm/.html file opened through "Open with QuestNet".
fn is_local_html(url: &tauri::Url) -> bool {
    if url.scheme() != "file" { return false; }
    let p = url.path().to_ascii_lowercase();
    p.ends_with(".html") || p.ends_with(".htm")
}
fn parse_site(url: &str) -> Result<tauri::Url, String> {
    let parsed = tauri::Url::parse(url).map_err(|_| "Некорректный адрес")?;
    if is_local_html(&parsed) { return Ok(parsed); }
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() || !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Разрешены только адреса HTTP(S) без учётных данных".into());
    }
    Ok(parsed)
}
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bounds { x: f64, y: f64, width: f64, height: f64 }
impl Bounds {
    fn valid(&self) -> Result<(), String> {
        if [self.x,self.y,self.width,self.height].iter().any(|v| !v.is_finite()) || self.x < 0.0 || self.y < 0.0 || self.width < 1.0 || self.height < 1.0 || self.width > 20000.0 || self.height > 20000.0 {
            Err("Некорректные размеры".into())
        } else { Ok(()) }
    }
}
#[derive(Clone, Serialize)]
struct Navigation { id: u64, url: String }
#[derive(Clone, Serialize)]
struct TitleChanged { id: u64, title: String }

#[tauri::command]
pub fn resolve_address(caller: Webview, input: String, search: String) -> Result<String, String> {
    shell(&caller)?;
    if let Ok(url) = tauri::Url::parse(input.trim()) { if is_local_html(&url) { return Ok(url.to_string()); } }
    use questnet_browser_core::{interpret_address, SearchEngine};
    let engine = match search.as_str() {
        "yandex" => SearchEngine::Yandex, "google" => SearchEngine::Google,
        "bing" => SearchEngine::Bing, "duckduckgo" => SearchEngine::DuckDuckGo,
        "yahoo" => SearchEngine::Yahoo, _ => return Err("Неизвестный поисковик".into()),
    };
    interpret_address(&input, engine).map(|url| url.to_string()).map_err(|e| format!("Некорректный адрес: {e:?}"))
}

/// Sends the typed query only to the user's selected search provider.
#[tauri::command]
pub async fn search_suggestions(caller: Webview, search: String, query: String) -> Result<Vec<String>, String> {
    shell(&caller)?;
    let query=query.trim();
    if query.is_empty(){return Ok(Vec::new());}
    if query.chars().count()>200{return Err("Слишком длинный запрос".into());}
    let (base,param,extras):(&str,&str,&[(&str,&str)])=match search.as_str(){
        "yandex" => ("https://suggest.yandex.ru/suggest-ff.cgi","part",&[]),
        "google" => ("https://suggestqueries.google.com/complete/search","q",&[("client","firefox")]),
        "bing" => ("https://api.bing.com/osjson.aspx","query",&[]),
        "duckduckgo" => ("https://duckduckgo.com/ac/","q",&[("type","list")]),
        "yahoo" => ("https://search.yahoo.com/sugg/gossip/gossip-us-ura/","command",&[("output","fxjson")]),
        _ => return Err("Неизвестный поисковик".into()),
    };
    let mut url=tauri::Url::parse(base).map_err(|_|"Ошибка адреса подсказок")?;
    {let mut pairs=url.query_pairs_mut();pairs.append_pair(param,query);for (k,v) in extras {pairs.append_pair(k,v);}}
    let response=tauri::async_runtime::spawn_blocking(move||questnet_http::request(questnet_http::Request{
        url:url.as_str(),headers:&[("User-Agent","Mozilla/5.0")],body:None,max_bytes:65536,
        timeout:std::time::Duration::from_secs(5),connect_timeout:std::time::Duration::from_secs(5)
    })).await.map_err(|_|"Ошибка подсказок")?.map_err(|_|"Подсказки недоступны")?;
    if !(200..300).contains(&response.status){return Err("Подсказки недоступны".into());}
    let bytes=response.body;
    let value:Value=serde_json::from_slice(&bytes).map_err(|_|"Некорректный ответ подсказок")?;
    Ok(value.get(1).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).filter(|v|v.chars().count()<=200).take(8).map(str::to_string).collect())
}

#[tauri::command]
pub async fn new_tab(app: AppHandle, caller: Webview, id: u64, url: String, bounds: Bounds) -> Result<(), String> {
    shell(&caller)?; bounds.valid()?;
    if app.get_webview(&label(id)).is_some() { return Err("Вкладка уже существует".into()); }
    let parsed = parse_site(&url)?;
    let win = app.get_window("main").ok_or("Главное окно не найдено")?;
    let app_events = app.clone();
    let app_title = app.clone();
    let app_popup = app.clone();
    let builder = WebviewBuilder::new(label(id), WebviewUrl::External(parsed))
        // Tauri's native file-drop handler intercepts WebView2 drops; websites
        // need the original HTML5 drag/drop events and browser-provided File objects.
        .disable_drag_drop_handler()
        .data_directory(profile()?)
        .browser_extensions_enabled(true)
        .initialization_script(include_str!("../../src/store-click.js"))
        .initialization_script(include_str!("../../src/clipboard-fix.js"))
        .zoom_hotkeys_enabled(true)
        .on_navigation(move |url| matches!(url.scheme(), "https" | "http") || is_local_html(url) || crate::error_page::allow_data_navigation(id, url))
        .on_document_title_changed(move |_view, title| {
            let _ = app_title.emit_to("main", "tab-title", TitleChanged { id, title });
        })
        // Preserve ordinary site popups as browser tabs too; Browsec/uninstall
        // links are included when WebView2 raises this event for this site view.
        .on_new_window(move |url, _features| {
            let host = url.host_str().unwrap_or("(без host)");
            if crate::feedback_url::capture(&url) {
                // Extension uninstall page: replaced by QuestNet's local feedback tab.
                crate::extension_popup::diagnostic(&app_popup, "profile", "uninstall-window-suppressed", Some(host));
                return NewWindowResponse::Deny;
            }
            crate::extension_popup::diagnostic(&app_popup, "profile", "site-new-window-requested", Some(host));
            if matches!(url.scheme(), "https" | "http") {
                let _ = app_popup.emit_to("main", "open-site-tab", url.to_string());
            }
            NewWindowResponse::Deny
        })
        .on_page_load(move |view, payload| {
            let _ = app_events.emit_to("main", "tab-navigation", Navigation { id, url: payload.url().to_string() });
            match payload.event() {
                PageLoadEvent::Started => {let _=app_events.emit_to("main","tab-language",serde_json::json!({"id":id,"language":null}));},
                PageLoadEvent::Finished => {let _=crate::page_language::detect(&view,app_events.clone(),id);},
            }
        });
    let view = win.add_child(builder, LogicalPosition::new(bounds.x, bounds.y), LogicalSize::new(bounds.width, bounds.height))
        .map_err(|e| e.to_string())?;
    let zoom = app.store("questnet.json").ok().and_then(|s| s.get("settings"))
        .and_then(|v| v.get("zoom").and_then(Value::as_f64)).filter(|v| (0.5..=3.0).contains(v)).unwrap_or(1.0);
    view.set_zoom(zoom).map_err(|e| e.to_string())?;
    crate::site_zoom::install(&view, app.clone(), id)?;
    crate::picture_in_picture::install_controls(&view, app.clone(), id)?;
    crate::fullscreen::install(&view, app.clone(), id)?;
    crate::tab_url::install(&view, app.clone(), id)?;
    crate::browser_identity::install(&view)?;
    crate::error_page::install(&view, id)?;
    crate::downloads::install(&view, app.clone())?;
    crate::store_page::install(&view, app.clone(), id)?;
    crate::site_permissions::install(&view, app.clone())?;
    let dark = app.store("questnet.json").ok().and_then(|s|s.get("settings")).and_then(|v|v.get("forceDark").and_then(Value::as_bool)).unwrap_or(false);
    crate::page_theme::apply(&view,app.clone(),dark)?;
    Ok(())
}
#[tauri::command]
pub fn navigate(app: AppHandle, caller: Webview, id: u64, url: String) -> Result<(), String> {
    shell(&caller)?;
    app.get_webview(&label(id)).ok_or("Вкладка не найдена")?.navigate(parse_site(&url)?).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn close_tab(app: AppHandle, caller: Webview, id: u64) -> Result<(), String> {
    shell(&caller)?;
    if crate::picture_in_picture::protected(&label(id)){return Err("Сначала верните видео в браузер".into())}
    if let Some(view) = app.get_webview(&label(id)) { view.close().map_err(|e| e.to_string())?; }
    Ok(())
}
/// Ask WebView2 to keep hidden tabs small (LOW) and give the visible tab full resources (NORMAL).
/// Best effort: older WebView2 runtimes without this API simply ignore the call.
#[cfg(windows)]
fn memory_level(view: &Webview, low: bool) {
    use windows::core::Interface;
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL};
    let _ = view.with_webview(move |native| {
        let _ = unsafe { (|| -> windows::core::Result<()> {
            let core = native.controller().CoreWebView2()?;
            let tuned: ICoreWebView2_19 = core.cast()?;
            tuned.SetMemoryUsageTargetLevel(if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL })?;
            Ok(())
        })() };
    });
}
#[cfg(not(windows))]
fn memory_level(_view: &Webview, _low: bool) {}

#[cfg(windows)]
fn suspend_hidden(view: &Webview, app: AppHandle) -> Result<(), String> {
    if crate::picture_in_picture::protected(view.label()){return Ok(())}
    use windows::core::Interface;
    use webview2_com::{Microsoft::Web::WebView2::Win32::ICoreWebView2_3, TrySuspendCompletedHandler};
    let name = view.label().to_string();
    view.with_webview(move |native| {
        // WebView2 COM calls and callbacks run on the owning UI thread.
        let result = unsafe { (|| -> windows::core::Result<()> {
            let core = native.controller().CoreWebView2()?;
            let suspender: ICoreWebView2_3 = core.cast()?;
            let event_app = app.clone();
            let event_name = name.clone();
            let controller = native.controller();
            let callback = TrySuspendCompletedHandler::create(Box::new(move |result, suspended| {
                // A tab can become visible while TrySuspend is pending.
                if result.is_ok() && suspended {
                    let mut visible = windows::core::BOOL(0);
                    if (controller.IsVisible(&mut visible).is_ok() && visible.as_bool()) || crate::picture_in_picture::protected(&event_name) {
                        if let Ok(core) = controller.CoreWebView2() { if let Ok(suspender) = core.cast::<ICoreWebView2_3>() { let _ = suspender.Resume(); } }
                    }
                }
                let _ = event_app.emit_to("main", "tab-suspend-result", serde_json::json!({"label":event_name,"suspended":result.is_ok() && suspended}));
                Ok(())
            }));
            suspender.TrySuspend(&callback)?;
            Ok(())
        })() };
        if result.is_err() { let _ = app.emit_to("main", "tab-suspend-result", serde_json::json!({"label":name,"suspended":false})); }
    }).map_err(|e| e.to_string())
}
#[cfg(windows)]
fn resume_view(view: &Webview) -> Result<(), String> {
    use windows::core::Interface;
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    view.with_webview(|native| { let _ = unsafe { native.controller().CoreWebView2().and_then(|core|core.cast::<ICoreWebView2_3>()).and_then(|core|core.Resume()) }; }).map_err(|e|e.to_string())
}
#[cfg(not(windows))]
fn resume_view(_: &Webview) -> Result<(),String> { Ok(()) }
#[cfg(not(windows))]
fn suspend_hidden(_view: &Webview, _app: AppHandle) -> Result<(), String> { Ok(()) }

#[tauri::command]
pub fn show_tab(app: AppHandle, caller: Webview, id: Option<u64>) -> Result<(), String> {
    shell(&caller)?;
    crate::picture_in_picture::active(id);
    let freeze = app.store("questnet.json").ok().and_then(|s| s.get("settings"))
        .and_then(|v| v.get("freezeInactive").and_then(Value::as_bool)).unwrap_or(false);
    // Low memory target for hidden tabs is opt-in (settings.liteMode == "on"): it is not needed on normal PCs.
    let lite = app.store("questnet.json").ok().and_then(|s| s.get("settings"))
        .and_then(|v| v.get("liteMode").and_then(|m| m.as_str().map(|x| x == "on"))).unwrap_or(false);
    for (key, view) in app.webviews() {
        if key.starts_with("site-") {
            if crate::picture_in_picture::protected(&key){continue;}
            if id.map(label).as_deref() == Some(key.as_str()) { resume_view(&view)?; if lite { memory_level(&view, false); } view.show().map_err(|e| e.to_string())?; }
            else { view.hide().map_err(|e| e.to_string())?; if lite { memory_level(&view, true); } if freeze && !crate::picture_in_picture::protected(&key) { suspend_hidden(&view, app.clone())?; } }
        }
    }
    Ok(())
}
#[tauri::command]
pub fn set_tab_bounds(app: AppHandle, caller: Webview, id: u64, bounds: Bounds) -> Result<(), String> {
    shell(&caller)?; bounds.valid()?;
    if crate::picture_in_picture::protected(&label(id)){return Ok(())}
    let view = app.get_webview(&label(id)).ok_or("Вкладка не найдена")?;
    view.set_position(LogicalPosition::new(bounds.x, bounds.y)).map_err(|e| e.to_string())?;
    view.set_size(LogicalSize::new(bounds.width, bounds.height)).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn tab_action(app: AppHandle, caller: Webview, id: u64, action: String) -> Result<(), String> {
    shell(&caller)?;
    let script = match action.as_str() {
        "back" => "history.back()", "forward" => "history.forward()", "reload" => "location.reload()", _ => return Err("Неизвестное действие".into())
    };
    app.get_webview(&label(id)).ok_or("Вкладка не найдена")?.eval(script).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn set_page_zoom(app: AppHandle, caller: Webview, factor: f64) -> Result<(), String> {
    shell(&caller)?;
    if !(0.5..=3.0).contains(&factor) || !factor.is_finite() { return Err("Некорректный масштаб".into()); }
    for (label, view) in app.webviews() { if label.starts_with("site-") {view.set_zoom(factor).map_err(|e|e.to_string())?;} }
    Ok(())
}
#[tauri::command]
pub fn set_tab_zoom(app:AppHandle,caller:Webview,id:u64,factor:f64)->Result<(),String>{
    shell(&caller)?;
    if !factor.is_finite() || !(0.25..=5.0).contains(&factor) {return Err("Некорректный масштаб".into())}
    app.get_webview(&label(id)).ok_or("Вкладка не найдена")?.set_zoom(factor).map_err(|e|e.to_string())
}
#[tauri::command]
pub fn set_force_dark(app:AppHandle, caller:Webview, enabled:bool) -> Result<(),String> {
    shell(&caller)?;
    for (label,view) in app.webviews(){if label.starts_with("site-"){crate::page_theme::apply(&view,app.clone(),enabled)?;}}
    Ok(())
}
#[tauri::command]
pub fn get_setting(app: AppHandle, caller: Webview, key: String) -> Result<Option<Value>, String> {
    shell(&caller)?;
    if key.len() > 128 { return Err("Некорректный ключ".into()); }
    Ok(app.store("questnet.json").map_err(|e| e.to_string())?.get(&key))
}
#[tauri::command]
pub fn set_setting(app: AppHandle, caller: Webview, key: String, value: Value) -> Result<(), String> {
    shell(&caller)?;
    if key.len() > 128 { return Err("Некорректный ключ".into()); }
    let store = app.store("questnet.json").map_err(|e| e.to_string())?;
    store.set(key, value);
    store.save().map_err(|e| e.to_string())
}
fn entry(provider:Provider,base_url:Option<&str>) -> Result<keyring::Entry, String> {
    let name=match provider {
        Provider::Openai=>"openai-api-key".to_string(), // compatible with previous versions
        Provider::Gemini=>"gemini-api-key".to_string(),
        Provider::Anthropic=>"anthropic-api-key".to_string(),
        Provider::Deepseek=>"deepseek-api-key".to_string(),
        Provider::Custom=>{
            let url=custom_endpoint(base_url.unwrap_or("")).map_err(|e|e.to_string())?;
            format!("custom-api-key-{:x}",Sha256::digest(url.as_bytes()))
        }
    };
    keyring::Entry::new("QuestNet", &name).map_err(|e|e.to_string())
}
#[tauri::command]
pub fn ai_set_key(caller: Webview, provider:Provider, base_url:Option<String>, key:String) -> Result<(), String> {
    shell(&caller)?;
    QuestAiSession::new(key.clone()).map_err(|e|e.to_string())?;
    entry(provider,base_url.as_deref())?.set_password(&key).map_err(|_|"Не удалось сохранить ключ в Windows Credential Manager".into())
}
#[tauri::command]
pub fn ai_has_key(caller:Webview,provider:Provider,base_url:Option<String>)->Result<bool,String>{
    shell(&caller)?;
    match entry(provider,base_url.as_deref())?.get_password(){Ok(_)=>Ok(true),Err(keyring::Error::NoEntry)=>Ok(false),Err(_)=>Err("Не удалось открыть хранилище ключей".into())}
}
#[tauri::command]
pub fn ai_delete_key(caller:Webview,provider:Provider,base_url:Option<String>)->Result<(),String>{
    shell(&caller)?;
    match entry(provider,base_url.as_deref())?.delete_credential(){Ok(())|Err(keyring::Error::NoEntry)=>Ok(()),Err(_)=>Err("Не удалось удалить ключ".into())}
}
#[tauri::command]
pub async fn ai_chat(caller:Webview,provider:Provider,base_url:Option<String>,model:String,messages:Vec<Message>)->Result<String,String>{
    shell(&caller)?;
    let key=entry(provider,base_url.as_deref())?.get_password().map_err(|_|"Сначала введите API-ключ для выбранного провайдера".to_string())?;
    let session=QuestAiSession::new(key).map_err(|e|e.to_string())?;
    session.chat(provider,base_url.as_deref(),&model,&messages).await.map_err(|e|e.to_string())
}

#[tauri::command]
pub async fn download_action(app: AppHandle, caller: Webview, id: u64, action: String) -> Result<(), String> {
    shell(&caller)?;
    crate::downloads::action(app, id, action).await
}

#[tauri::command]
pub fn download_drag(app:AppHandle,caller:Webview,id:u64)->Result<(),String>{shell(&caller)?;crate::downloads::start_drag(app,id)}

#[tauri::command]
pub fn extension_refresh(app:AppHandle,caller:Webview)->Result<(),String>{shell(&caller)?;crate::extensions::refresh(app)}
#[tauri::command]
pub async fn extension_install(app:AppHandle,caller:Webview,kind:String)->Result<(),String>{shell(&caller)?;crate::extensions::pick_install(app,kind).await}
#[tauri::command]
pub fn extension_toggle(app:AppHandle,caller:Webview,id:String,enabled:bool)->Result<(),String>{shell(&caller)?;crate::extensions::toggle(app,id,enabled)}

#[tauri::command]
pub async fn get_tab_usage(app:AppHandle,caller:Webview)->Result<serde_json::Value,String>{shell(&caller)?;crate::performance::measure(app).await}
#[tauri::command]
pub fn suspend_background(app:AppHandle,caller:Webview,active:Option<u64>)->Result<(),String>{
    shell(&caller)?;
    for (key,view) in app.webviews(){if key.starts_with("site-")&&active.map(label).as_deref()!=Some(key.as_str())&&!crate::picture_in_picture::protected(&key) {suspend_hidden(&view,app.clone())?;}}
    Ok(())
}

#[tauri::command]
pub fn get_bookmarks(app: AppHandle, caller: Webview) -> Result<Vec<Value>, String> {
    shell(&caller)?;
    Ok(app.store("questnet.json").map_err(|e|e.to_string())?.get("bookmarks").and_then(|v|v.as_array().cloned()).unwrap_or_default())
}
#[tauri::command]
pub fn add_bookmark(app: AppHandle, caller: Webview, url: String, title: String) -> Result<Vec<Value>, String> {
    shell(&caller)?; let url=parse_site(&url)?.to_string(); if title.len()>4096{return Err("Слишком длинное название".into())}
    let store=app.store("questnet.json").map_err(|e|e.to_string())?;
    let mut entries=store.get("bookmarks").and_then(|v|v.as_array().cloned()).unwrap_or_default();
    if !entries.iter().any(|v|v.get("url").and_then(Value::as_str)==Some(&url)){entries.push(serde_json::json!({"url":url,"title":title}));store.set("bookmarks",serde_json::json!(entries));store.save().map_err(|e|e.to_string())?;}
    Ok(entries)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct VaultRecord { id: String, url: String, username: String }
fn vault_entry(id: &str) -> Result<keyring::Entry,String> {
    if id.len()>64 || id.is_empty() || !id.bytes().all(|b|b.is_ascii_hexdigit() || b==b'-') {return Err("Некорректный идентификатор записи".into())}
    keyring::Entry::new("QuestNet-site-password",id).map_err(|_|"Не удалось открыть хранилище паролей Windows".into())
}
fn vault_records(app:&AppHandle)->Result<Vec<VaultRecord>,String>{
    let store=app.store("questnet.json").map_err(|e|e.to_string())?;
    match store.get("vaultRecords"){Some(v)=>serde_json::from_value(v).map_err(|_|"Не удалось прочитать список паролей".into()),None=>Ok(Vec::new())}
}
#[tauri::command]
pub fn vault_list(app:AppHandle,caller:Webview)->Result<Vec<VaultRecord>,String>{shell(&caller)?;vault_records(&app)}
#[tauri::command]
pub fn vault_add(app:AppHandle,caller:Webview,url:String,username:String,password:String)->Result<Vec<VaultRecord>,String>{
    shell(&caller)?;let url=parse_site(&url)?.to_string();let username=username.trim().to_string();
    if username.is_empty()||username.len()>512||password.is_empty()||password.len()>2000{return Err("Проверьте логин и пароль".into())}
    let mut rows=vault_records(&app)?;if rows.len()>=2000{return Err("Слишком много записей".into())}
    static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|_|"Ошибка системного времени")?.as_nanos();
    let id=format!("{:x}-{:x}",stamp,NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed));
    let entry=vault_entry(&id)?;entry.set_password(&password).map_err(|_|"Не удалось сохранить пароль в Windows Credential Manager")?;
    rows.push(VaultRecord{id,url,username});let store=app.store("questnet.json").map_err(|e|e.to_string())?;
    store.set("vaultRecords",serde_json::json!(rows));
    if store.save().is_err(){rows.pop();store.set("vaultRecords",serde_json::json!(rows));let _=entry.delete_credential();return Err("Не удалось сохранить список паролей".into())}
    Ok(rows)
}
#[tauri::command]
pub fn vault_reveal(app:AppHandle,caller:Webview,id:String)->Result<String,String>{
    shell(&caller)?;if !vault_records(&app)?.iter().any(|r|r.id==id){return Err("Запись не найдена".into())}
    vault_entry(&id)?.get_password().map_err(|_|"Не удалось прочитать пароль из Windows Credential Manager".into())
}
#[tauri::command]
pub fn vault_delete(app:AppHandle,caller:Webview,id:String)->Result<Vec<VaultRecord>,String>{
    shell(&caller)?;let mut rows=vault_records(&app)?;if !rows.iter().any(|r|r.id==id){return Err("Запись не найдена".into())}
    match vault_entry(&id)?.delete_credential(){Ok(())|Err(keyring::Error::NoEntry)=>(),Err(_)=>return Err("Не удалось удалить пароль из Windows Credential Manager".into())}
    rows.retain(|r|r.id!=id);let store=app.store("questnet.json").map_err(|e|e.to_string())?;store.set("vaultRecords",serde_json::json!(rows));store.save().map_err(|_|"Не удалось обновить список паролей")?;Ok(rows)
}

#[tauri::command]
pub async fn extension_prepare_store(app:AppHandle,caller:Webview,id:String)->Result<Value,String>{shell(&caller)?;crate::store_install::prepare(app,id).await}
#[tauri::command]
pub async fn extension_install_store(app:AppHandle,caller:Webview,id:String,token:String)->Result<(),String>{shell(&caller)?;crate::store_install::install(app,id,token).await}
#[tauri::command]
pub fn extension_cancel_store(caller:Webview,token:String)->Result<(),String>{shell(&caller)?;crate::store_install::cancel(token)}

#[tauri::command]
pub fn extension_remove(app:AppHandle,caller:Webview,id:String)->Result<(),String>{shell(&caller)?;crate::extensions::remove(app,id)}

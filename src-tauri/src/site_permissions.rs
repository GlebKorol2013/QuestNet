//! Apply global site-permission settings to WebView2 permission requests.
#[cfg(windows)]
pub fn install(view: &tauri::Webview, app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    use tauri_plugin_store::StoreExt;
    use webview2_com::{PermissionRequestedEventHandler, Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_CAMERA, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
        COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION, COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
        COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
    }};
    view.with_webview(move |platform| {
        let result = unsafe { (|| -> windows::core::Result<()> {
            let core = platform.controller().CoreWebView2()?;
            let app2 = app.clone();
            let handler = PermissionRequestedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args)=args else {return Ok(())};
                let mut kind=COREWEBVIEW2_PERMISSION_KIND::default();
                args.PermissionKind(&mut kind)?;
                let field = if kind==COREWEBVIEW2_PERMISSION_KIND_CAMERA {"camera"}
                    else if kind==COREWEBVIEW2_PERMISSION_KIND_MICROPHONE {"microphone"}
                    else if kind==COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION {"geolocation"}
                    else if kind==COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS {"notifications"}
                    else {return Ok(())};
                let settings=app2.store("questnet.json").ok().and_then(|store|store.get("settings"));
                let mut mode=settings.as_ref().and_then(|v|v.get(field)).and_then(|v|v.as_str()).unwrap_or("ask");
                if field=="notifications" && settings.as_ref().and_then(|v|v.get("doNotDisturb")).and_then(|v|v.as_bool()).unwrap_or(false) {mode="deny";}
                let state=match mode {"allow"=>COREWEBVIEW2_PERMISSION_STATE_ALLOW,"deny"=>COREWEBVIEW2_PERMISSION_STATE_DENY,_=>COREWEBVIEW2_PERMISSION_STATE_DEFAULT};
                args.SetState(state)?;
                Ok(())
            }));
            core.add_PermissionRequested(&handler, &mut 0i64)?;
            Ok(())
        })() };
        if result.is_err(){let _=app.emit_to("main","permission-error","Не удалось подключить обработчик разрешений сайтов");}
    }).map_err(|e|e.to_string())
}
#[cfg(not(windows))]
pub fn install(_view: &tauri::Webview, _app: tauri::AppHandle) -> Result<(), String> {Ok(())}

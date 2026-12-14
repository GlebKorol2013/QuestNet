//! QuestNet should not announce itself as Microsoft Edge. WebView2 adds an `Edg/<version>` token to the
//! User-Agent and "Microsoft Edge" to the client-hint brands; sites then show Edge-specific banners and
//! behave as in Edge. Present a plain Chromium identity instead.

/// How QuestNet introduces itself, like YaBrowser/OPR do: a product token after the Chromium ones.
pub const PRODUCT: &str = "QuestNet";
pub const PRODUCT_VERSION: &str = "26.1";
pub const PRODUCT_FULL_VERSION: &str = "26.1.0.0";

/// The User-Agent without the Edge token and with `QuestNet/26.1` at the end. `None` if it is already so.
pub fn clean_user_agent(ua: &str) -> Option<String> {
    let mut out = String::with_capacity(ua.len() + 16);
    for part in ua.split(' ') {
        if part.starts_with("Edg/") || part.starts_with("EdgA/") || part.starts_with("EdgiOS/") || part.starts_with("QuestNet/") { continue; }
        if !out.is_empty() { out.push(' '); }
        out.push_str(part);
    }
    out.push_str(&format!(" {PRODUCT}/{PRODUCT_VERSION}"));
    if out == ua { None } else { Some(out) }
}

/// Major version of Chromium inside a User-Agent ("Chrome/131.0.0.0" -> "131").
pub fn chromium_major(ua: &str) -> Option<String> {
    let rest = ua.split("Chrome/").nth(1)?;
    let major: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if major.is_empty() { None } else { Some(major) }
}

/// CDP `Emulation.setUserAgentOverride` parameters: the cleaned UA and matching client hints
/// (brands: "Chromium", "QuestNet" and a GREASE brand, no "Microsoft Edge").
pub fn override_params(ua: &str) -> Option<String> {
    let clean = clean_user_agent(ua)?;
    let major = chromium_major(&clean)?;
    let full = clean.split("Chrome/").nth(1)?.split(' ').next()?.to_string();
    let (product, pv, pfull) = (PRODUCT, PRODUCT_VERSION.split('.').next().unwrap_or("26"), PRODUCT_FULL_VERSION);
    let q = |t: &str| t.replace('\\', "\\\\").replace('"', "\\\"");
    Some(format!(
        r#"{{"userAgent":"{ua}","userAgentMetadata":{{"brands":[{{"brand":"Chromium","version":"{major}"}},{{"brand":"{product}","version":"{pv}"}},{{"brand":"Not.A/Brand","version":"24"}}],"fullVersionList":[{{"brand":"Chromium","version":"{full}"}},{{"brand":"{product}","version":"{pfull}"}},{{"brand":"Not.A/Brand","version":"24.0.0.0"}}],"platform":"Windows","platformVersion":"10.0.0","architecture":"x86","model":"","mobile":false,"bitness":"64"}}}}"#,
        ua = q(&clean), major = q(&major), full = q(&full), product = product, pv = pv, pfull = pfull
    ))
}

#[cfg(windows)]
pub fn install(view: &tauri::Webview) -> Result<(), String> {
    use windows::core::{w, Interface, PWSTR, HSTRING};
    use webview2_com::{take_pwstr, CallDevToolsProtocolMethodCompletedHandler, Microsoft::Web::WebView2::Win32::ICoreWebView2Settings2};
    view.with_webview(move |native| {
        let _ = unsafe { (|| -> windows::core::Result<()> {
            let core = native.controller().CoreWebView2()?;
            let settings: ICoreWebView2Settings2 = core.Settings()?.cast()?;
            let mut raw = PWSTR::null();
            settings.UserAgent(&mut raw)?;
            let ua = take_pwstr(raw);
            if let Some(clean) = clean_user_agent(&ua) { settings.SetUserAgent(&HSTRING::from(clean))?; }
            if let Some(params) = override_params(&ua) {
                let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
                core.CallDevToolsProtocolMethod(w!("Emulation.setUserAgentOverride"), &HSTRING::from(params), &done)?;
            }
            Ok(())
        })() };
    }).map_err(|e| e.to_string())
}
#[cfg(not(windows))]
pub fn install(_view: &tauri::Webview) -> Result<(), String> { Ok(()) }

#[cfg(test)]
mod tests {
    use super::*;
    const EDGE: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.2903.51";
    #[test] fn edge_token_is_replaced_by_questnet() {
        let c = clean_user_agent(EDGE).unwrap();
        assert!(!c.contains("Edg") && c.ends_with("Safari/537.36 QuestNet/26.1") && c.contains("Chrome/131.0.0.0"));
        assert_eq!(clean_user_agent(&c), None);
    }
    #[test] fn hints_name_questnet_not_edge() {
        let p = override_params(EDGE).unwrap();
        assert!(!p.contains("Edge") && !p.contains("Edg/") && p.contains("\"Chromium\"") && p.contains("\"131\"")
            && p.contains("{\"brand\":\"QuestNet\",\"version\":\"26\"}") && p.contains("QuestNet/26.1"));
    }
}

//! QuestNet's own page for connection errors (WebView2 would show an Edge-branded one).

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { NotFound, CannotConnect, Timeout, Reset, Offline, Certificate, Other }

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

fn describe(kind: Kind) -> (&'static str, &'static str, &'static [&'static str]) {
    match kind {
        Kind::NotFound => ("Не удалось найти сайт", "Адрес сайта не найден. Возможно, в нём опечатка или сайт больше не существует.",
            &["Проверьте, правильно ли написан адрес", "Проверьте подключение к интернету", "Если сайт открывается в других браузерах, проверьте настройки DNS или VPN"]),
        Kind::CannotConnect => ("Не удаётся подключиться к сайту", "Сайт не принимает подключение или оно заблокировано.",
            &["Проверьте подключение к интернету", "Попробуйте позже: сервер мог временно отключиться", "Проверьте, не блокируют ли сайт брандмауэр, антивирус, VPN или провайдер"]),
        Kind::Timeout => ("Сайт слишком долго отвечает", "Сервер не ответил вовремя.",
            &["Проверьте скорость соединения", "Обновите страницу чуть позже", "Если сайт работает только через VPN, включите его"]),
        Kind::Reset => ("Соединение было прервано", "Связь с сайтом оборвалась во время загрузки страницы.",
            &["Обновите страницу", "Проверьте стабильность соединения", "Попробуйте отключить VPN или прокси"]),
        Kind::Offline => ("Нет подключения к интернету", "Компьютер не подключён к сети или соединение пропало.",
            &["Проверьте Wi-Fi или кабель", "Перезапустите роутер", "Проверьте, не включён ли режим «в самолёте»"]),
        Kind::Certificate => ("Соединение не защищено", "У сайта проблема с сертификатом безопасности, поэтому QuestNet не открыл его.",
            &["Проверьте дату и время на компьютере", "Не вводите на этом сайте пароли и данные карт", "Если сайт важен, сообщите о проблеме его владельцам"]),
        Kind::Other => ("Не удалось открыть страницу", "Во время загрузки страницы произошла ошибка.",
            &["Обновите страницу", "Проверьте подключение к интернету", "Попробуйте открыть сайт позже"]),
    }
}

/// Self-contained dark QuestNet error page. `url` is the address that failed, `code` a short technical code.
pub fn html(url: &str, kind: Kind, code: &str) -> String {
    let (title, text, hints) = describe(kind);
    let host = url.split("://").nth(1).and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or(url);
    let list: String = hints.iter().map(|h| format!("<li>{}</li>", escape(h))).collect();
    format!(r#"<!doctype html><html lang="ru"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title><style>
html,body{{height:100%;margin:0;background:#12131a;color:#f2f3f8;font-family:"Segoe UI",system-ui,sans-serif}}
main{{max-width:560px;margin:0 auto;padding:12vh 24px 0}}
.logo{{font-weight:800;letter-spacing:2px;font-size:13px;color:#ff2a2a;margin-bottom:28px}}
h1{{font-size:28px;margin:0 0 10px}}p{{color:#b8bbd0;line-height:1.55}}.host{{color:#fff;font-weight:600}}
ul{{color:#b8bbd0;line-height:1.7;padding-left:20px}}
a.btn{{display:inline-block;margin-top:14px;padding:11px 22px;border-radius:10px;background:#ff2a2a;color:#fff;text-decoration:none;font-weight:600}}
.code{{margin-top:34px;font-size:12px;color:#6c7089}}
</style></head><body><main><div class="logo">QUESTNET</div>
<h1>{title}</h1><p><span class="host">{host}</span><br>{text}</p><ul>{list}</ul>
<a class="btn" href="{url}">Повторить</a><div class="code">Код ошибки: {code}</div></main></body></html>"#,
        title = escape(title), host = escape(host), text = escape(text), list = list, url = escape(url), code = escape(code))
}

#[cfg(windows)]
mod windows_impl {
    use std::{collections::HashSet, sync::Mutex};
    static EXPECTED: Mutex<Option<HashSet<u64>>> = Mutex::new(None);
    /// The error page is shown with NavigateToString; the navigation filter must let that one data: navigation through.
    pub fn expect(id: u64) { if let Ok(mut g) = EXPECTED.lock() { g.get_or_insert_with(HashSet::new).insert(id); } }
    pub fn take(id: u64) -> bool { EXPECTED.lock().ok().and_then(|mut g| g.as_mut().map(|s| s.remove(&id))).unwrap_or(false) }
}

/// True for the single data: navigation that shows our own error page in tab `id`.
#[cfg(windows)]
pub fn allow_data_navigation(id: u64, url: &tauri::Url) -> bool { url.scheme() == "data" && windows_impl::take(id) }
#[cfg(not(windows))]
pub fn allow_data_navigation(_id: u64, _url: &tauri::Url) -> bool { false }

#[cfg(windows)]
pub fn install(view: &tauri::Webview, id: u64) -> Result<(), String> {
    use windows::core::{BOOL, PWSTR, HSTRING};
    use webview2_com::{take_pwstr, NavigationCompletedEventHandler, Microsoft::Web::WebView2::Win32::*};
    view.with_webview(move |native| {
        let _ = unsafe { (|| -> windows::core::Result<()> {
            let core = native.controller().CoreWebView2()?;
            let handler = NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                let (Some(core), Some(args)) = (sender, args) else { return Ok(()) };
                let mut ok = BOOL(0);
                if args.IsSuccess(&mut ok).is_err() || ok.as_bool() { return Ok(()) }
                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                let _ = args.WebErrorStatus(&mut status);
                if status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED { return Ok(()) }
                let mut uri = PWSTR::null();
                if core.Source(&mut uri).is_err() { return Ok(()) }
                let url = take_pwstr(uri);
                if !(url.starts_with("http://") || url.starts_with("https://")) { return Ok(()) }
                let kind = if status == COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED { Kind::NotFound }
                    else if status == COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT { Kind::Timeout }
                    else if status == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET || status == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED { Kind::Reset }
                    else if status == COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED { Kind::Offline }
                    else if status == COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT || status == COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE { Kind::CannotConnect }
                    else if status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT || status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
                        || status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED || status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID { Kind::Certificate }
                    else { Kind::Other };
                windows_impl::expect(id);
                let _ = core.NavigateToString(&HSTRING::from(html(&url, kind, &format!("WEBVIEW2_{}", status.0))));
                Ok(())
            }));
            core.add_NavigationCompleted(&handler, &mut 0i64)?;
            Ok(())
        })() };
    }).map_err(|e| e.to_string())
}
#[cfg(not(windows))]
pub fn install(_view: &tauri::Webview, _id: u64) -> Result<(), String> { Ok(()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn page_is_branded_and_escaped() {
        let p = html("https://exa\"mple.com/a?x=<b>", Kind::NotFound, "X");
        assert!(p.contains("QUESTNET") && !p.contains("Edge") && !p.contains("<b>") && p.contains("Повторить") && p.contains("exa&quot;mple.com"));
    }
    #[test] fn every_kind_has_text() {
        for k in [Kind::NotFound, Kind::CannotConnect, Kind::Timeout, Kind::Reset, Kind::Offline, Kind::Certificate, Kind::Other] {
            assert!(html("https://a.b/", k, "c").contains("<li>"));
        }
    }
}

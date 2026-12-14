//! Pure browser state and address interpretation. No native webviews are created here.
use std::collections::BTreeMap;
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchEngine { Yandex, Google, Bing, DuckDuckGo, Yahoo }
impl SearchEngine {
    fn base(self) -> &'static str {
        match self {
            Self::Yandex => "https://yandex.ru/search/",
            Self::Google => "https://www.google.com/search",
            Self::Bing => "https://www.bing.com/search",
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Yahoo => "https://search.yahoo.com/search",
        }
    }
    fn query_key(self) -> &'static str { if self == Self::Yandex { "text" } else if self == Self::Yahoo { "p" } else { "q" } }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddressError { Empty, DisallowedScheme, InvalidUrl }

/// Interpret explicit http(s), local hosts, IPs, or a dotted DNS name as a URL;
/// otherwise construct a search URL with proper percent encoding.
/// Reject explicit unsupported schemes instead of accidentally navigating them.
pub fn interpret_address(raw: &str, search: SearchEngine) -> Result<Url, AddressError> {
    let text = raw.trim();
    if text.is_empty() { return Err(AddressError::Empty); }
    if text.chars().any(|ch| ch.is_control()) { return Err(AddressError::InvalidUrl); }
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let parsed = Url::parse(text).map_err(|_| AddressError::InvalidUrl)?;
        if parsed.host_str().is_none() || !parsed.username().is_empty() || parsed.password().is_some() { return Err(AddressError::InvalidUrl); }
        return Ok(parsed);
    }
    // Reject scheme-looking strings that are not an ordinary host:port.
    if let Some(colon) = text.find(':') {
        let prefix = &text[..colon];
        let after = &text[colon+1..];
        let host_port = !prefix.is_empty() && after.chars().next().is_some_and(|c| c.is_ascii_digit());
        if !host_port && !prefix.contains(char::is_whitespace) && prefix.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
            return Err(AddressError::DisallowedScheme);
        }
    }
    if !text.chars().any(char::is_whitespace) {
        let host_part = text.split(['/', '?', '#']).next().unwrap_or("");
        let looks_like_host = host_part.eq_ignore_ascii_case("localhost") || host_part.to_ascii_lowercase().starts_with("localhost:") || host_part.contains('.') || host_part.starts_with('[');
        if looks_like_host {
            let candidate = format!("https://{text}");
            let url = Url::parse(&candidate).map_err(|_| AddressError::InvalidUrl)?;
            if url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() { return Err(AddressError::InvalidUrl); }
            return Ok(url);
        }
    }
    let mut url = Url::parse(search.base()).map_err(|_| AddressError::InvalidUrl)?;
    url.query_pairs_mut().append_pair(search.query_key(), text);
    Ok(url)
}

pub type TabId = u64;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page { Home, Site(Url) }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab { pub id: TabId, pub page: Page, pub title: String }
#[derive(Debug, PartialEq, Eq)]
pub enum TabError { NotFound, LimitReached, IdExhausted }

/// Ordered tab model, designed to be owned by a single manager.
/// The Tauri layer must separately create/hide/show/destroy native webviews.
#[derive(Debug)]
pub struct Tabs {
    order: Vec<TabId>,
    entries: BTreeMap<TabId, Tab>,
    active: TabId,
    next_id: TabId,
}
impl Default for Tabs { fn default() -> Self { Self::new() } }
impl Tabs {
    pub fn new() -> Self {
        let tab = Tab { id: 1, page: Page::Home, title: "Новая вкладка".into() };
        Self { order: vec![1], entries: BTreeMap::from([(1, tab)]), active: 1, next_id: 2 }
    }
    pub fn active(&self) -> TabId { self.active }
    pub fn get(&self, id: TabId) -> Option<&Tab> { self.entries.get(&id) }
    pub fn ordered(&self) -> impl Iterator<Item = &Tab> { self.order.iter().filter_map(|id| self.entries.get(id)) }
    pub fn create(&mut self, page: Page) -> Result<TabId, TabError> {
        if self.order.len() >= 256 { return Err(TabError::LimitReached); }
        let id = self.next_id;
        let next = self.next_id.checked_add(1).ok_or(TabError::IdExhausted)?;
        let title = match &page { Page::Home => "Новая вкладка".into(), Page::Site(url) => url.host_str().unwrap_or("Сайт").to_string() };
        self.entries.insert(id, Tab { id, page, title });
        self.order.push(id);
        self.active = id;
        self.next_id = next;
        Ok(id)
    }
    pub fn activate(&mut self, id: TabId) -> Result<(), TabError> {
        if !self.entries.contains_key(&id) { return Err(TabError::NotFound); }
        self.active = id; Ok(())
    }
    pub fn navigate(&mut self, id: TabId, page: Page) -> Result<(), TabError> {
        let tab = self.entries.get_mut(&id).ok_or(TabError::NotFound)?;
        tab.title = match &page { Page::Home => "Новая вкладка".into(), Page::Site(url) => url.host_str().unwrap_or("Сайт").to_string() };
        tab.page = page;
        Ok(())
    }
    pub fn set_title(&mut self, id: TabId, title: &str) -> Result<(), TabError> {
        let tab = self.entries.get_mut(&id).ok_or(TabError::NotFound)?;
        let title: String = title.trim().chars().take(256).collect();
        if !title.is_empty() { tab.title = title; }
        Ok(())
    }
    /// Closing the last tab leaves a fresh Home tab so the browser is never empty.
    pub fn close(&mut self, id: TabId) -> Result<(), TabError> {
        let index = self.order.iter().position(|x| *x == id).ok_or(TabError::NotFound)?;
        if self.order.len() == 1 {
            self.navigate(id, Page::Home)?;
            return Ok(());
        }
        self.entries.remove(&id);
        self.order.remove(index);
        if self.active == id { self.active = self.order[index.min(self.order.len() - 1)]; }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn address_url_and_search() {
        assert_eq!(interpret_address("example.com/path", SearchEngine::Google).unwrap().as_str(), "https://example.com/path");
        assert_eq!(interpret_address("http://localhost:4000", SearchEngine::Google).unwrap().as_str(), "http://localhost:4000/");
        assert_eq!(interpret_address("rust web browser", SearchEngine::Bing).unwrap().query_pairs().find(|(k,_)| k == "q").unwrap().1, "rust web browser");
        assert_eq!(interpret_address("что такое rust", SearchEngine::Yandex).unwrap().query_pairs().find(|(k,_)| k == "text").unwrap().1, "что такое rust");
    }
    #[test] fn blocks_unsafe_schemes_and_credentials() {
        for s in ["javascript:alert(1)", "file:///etc/passwd", "data:text/html,hi"] { assert_eq!(interpret_address(s, SearchEngine::Google), Err(AddressError::DisallowedScheme)); }
        assert_eq!(interpret_address("https://user:secret@example.com", SearchEngine::Google), Err(AddressError::InvalidUrl));
        assert_eq!(interpret_address("", SearchEngine::Google), Err(AddressError::Empty));
    }
    #[test] fn manages_order_and_active_tabs() {
        let mut tabs = Tabs::new();
        let one = tabs.active();
        let two = tabs.create(Page::Site(Url::parse("https://example.com/").unwrap())).unwrap();
        let three = tabs.create(Page::Home).unwrap();
        tabs.activate(two).unwrap();
        tabs.close(two).unwrap();
        assert_eq!(tabs.active(), three);
        assert_eq!(tabs.ordered().map(|t| t.id).collect::<Vec<_>>(), vec![one, three]);
        tabs.close(three).unwrap();
        tabs.navigate(one, Page::Site(Url::parse("https://example.com/").unwrap())).unwrap();
        tabs.close(one).unwrap();
        assert_eq!(tabs.get(one).unwrap().page, Page::Home);
    }
    #[test] fn nonexistent_tab_does_not_change_state() {
        let mut tabs = Tabs::new();
        assert_eq!(tabs.close(99), Err(TabError::NotFound));
        assert_eq!(tabs.activate(99), Err(TabError::NotFound));
        assert_eq!(tabs.active(), 1);
    }
}

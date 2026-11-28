//! Network backend for QuestAI, independent from the Tauri UI.
//! API secrets live in memory only. Persistent Windows credential storage and
//! integration with the shell are separate tasks; this crate does not provide them.
use reqwest::{redirect::Policy, Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::{fmt, time::Duration};
use zeroize::Zeroizing;

const OPENAI_CHAT_URL: &str = "https://api.openai.com/v1/chat/completions";
const MAX_MESSAGES: usize = 40;
const MAX_MESSAGE_CHARS: usize = 16_000;
const MAX_TOTAL_CHARS: usize = 64_000;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AiError {
    InvalidKey,
    InvalidModel,
    InvalidHistory,
    Authentication,
    RateLimited,
    ServiceUnavailable,
    UnexpectedHttp(u16),
    Network,
    InvalidResponse,
}

impl fmt::Display for AiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKey => write!(f, "Введите корректный API-ключ."),
            Self::InvalidModel => write!(f, "Некорректное имя модели."),
            Self::InvalidHistory => write!(f, "Пустой или слишком длинный запрос."),
            Self::Authentication => write!(f, "Сервис отклонил API-ключ или доступ к модели."),
            Self::RateLimited => write!(f, "Превышен лимит запросов или средств у провайдера."),
            Self::ServiceUnavailable => write!(f, "Сервис нейросети временно недоступен."),
            Self::UnexpectedHttp(code) => write!(f, "Сервис вернул ошибку HTTP {code}."),
            Self::Network => write!(f, "Не удалось связаться с сервисом нейросети."),
            Self::InvalidResponse => write!(f, "Сервис вернул некорректный ответ."),
        }
    }
}
impl std::error::Error for AiError {}

#[derive(Serialize)]
struct RequestBody<'a> {
    model: &'a str,
    messages: &'a [Message],
}
#[derive(Deserialize)]
struct ResponseBody {
    choices: Vec<Choice>,
}
#[derive(Deserialize)]
struct Choice {
    message: ResponseMessage,
}
#[derive(Deserialize)]
struct ResponseMessage {
    content: Option<String>,
}

/// The key and the client remain Rust-side. No Debug/Clone implementation.
pub struct QuestAiSession {
    api_key: Zeroizing<String>,
    client: Client,
}

impl QuestAiSession {
    pub fn new(key: String) -> Result<Self, AiError> {
        let key = Zeroizing::new(key);
        if key.trim().is_empty() || key.len() > 512 || key.chars().any(char::is_whitespace)
            || !key.is_ascii() || key.bytes().any(|b| b.is_ascii_control()) {
            return Err(AiError::InvalidKey);
        }
        let client = Client::builder()
            .https_only(true)
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(90))
            .build()
            .map_err(|_| AiError::Network)?;
        Ok(Self { api_key: key, client })
    }

    /// Sends the supplied text to OpenAI. It is the caller's responsibility to
    /// obtain consent before transmitting messages or context to a provider.
    pub async fn chat(&self, model: &str, messages: &[Message]) -> Result<String, AiError> {
        validate_model(model)?;
        validate_messages(messages)?;
        let response = self.client
            .post(OPENAI_CHAT_URL)
            .bearer_auth(self.api_key.as_str())
            .json(&RequestBody { model, messages })
            .send().await.map_err(|_| AiError::Network)?;
        let status = response.status();
        if !status.is_success() { return Err(map_http_status(status)); }
        // Reject excessively large responses before JSON decoding. The length
        // header is only an early check; the stream is bounded separately below.
        if response.content_length().is_some_and(|n| n > 1_048_576) {
            return Err(AiError::InvalidResponse);
        }
        let mut response = response;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| AiError::Network)? {
            if body.len().saturating_add(chunk.len()) > 1_048_576 { return Err(AiError::InvalidResponse); }
            body.extend_from_slice(&chunk);
        }
        parse_response(&body)
    }
}

fn validate_model(model: &str) -> Result<(), AiError> {
    if model.is_empty() || model.len() > 128 || !model.bytes().all(|b|
        b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':')) {
        return Err(AiError::InvalidModel);
    }
    Ok(())
}

fn validate_messages(messages: &[Message]) -> Result<(), AiError> {
    if messages.is_empty() || messages.len() > MAX_MESSAGES || messages.last().map(|m| m.role) != Some(Role::User) {
        return Err(AiError::InvalidHistory);
    }
    let mut total = 0usize;
    for message in messages {
        let len = message.content.chars().count();
        if message.content.trim().is_empty() || len > MAX_MESSAGE_CHARS { return Err(AiError::InvalidHistory); }
        total = total.saturating_add(len);
    }
    if total > MAX_TOTAL_CHARS { return Err(AiError::InvalidHistory); }
    Ok(())
}

fn map_http_status(status: StatusCode) -> AiError {
    match status.as_u16() {
        401 | 403 => AiError::Authentication,
        429 => AiError::RateLimited,
        500..=599 => AiError::ServiceUnavailable,
        code => AiError::UnexpectedHttp(code),
    }
}

fn parse_response(bytes: &[u8]) -> Result<String, AiError> {
    let response: ResponseBody = serde_json::from_slice(bytes).map_err(|_| AiError::InvalidResponse)?;
    let text = response.choices.into_iter().next()
        .and_then(|choice| choice.message.content)
        .filter(|s| !s.trim().is_empty())
        .ok_or(AiError::InvalidResponse)?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn user(s: &str) -> Message { Message { role: Role::User, content: s.to_string() } }
    #[test] fn validates_api_key() {
        assert!(matches!(QuestAiSession::new(" ".into()), Err(AiError::InvalidKey)));
        assert!(matches!(QuestAiSession::new("sk-test\nmalicious".into()), Err(AiError::InvalidKey)));
        assert!(QuestAiSession::new("sk-test".into()).is_ok());
    }
    #[test] fn validates_models() {
        assert_eq!(validate_model("gpt-4o-mini"), Ok(()));
        assert_eq!(validate_model(""), Err(AiError::InvalidModel));
        assert_eq!(validate_model("x\r\ny"), Err(AiError::InvalidModel));
    }
    #[test] fn validates_history() {
        assert_eq!(validate_messages(&[]), Err(AiError::InvalidHistory));
        assert_eq!(validate_messages(&[user("Привет")]), Ok(()));
        assert_eq!(validate_messages(&[user(" ")]), Err(AiError::InvalidHistory));
        assert_eq!(validate_messages(&[Message { role: Role::Assistant, content: "x".into() }]), Err(AiError::InvalidHistory));
        assert_eq!(validate_messages(&[user(&"x".repeat(MAX_MESSAGE_CHARS + 1))]), Err(AiError::InvalidHistory));
    }
    #[test] fn parses_response() {
        assert_eq!(parse_response(br#"{"choices":[{"message":{"content":"hello"}}]}"#), Ok("hello".to_string()));
        assert_eq!(parse_response(br#"{"choices":[]}"#), Err(AiError::InvalidResponse));
        assert_eq!(parse_response(b"not json"), Err(AiError::InvalidResponse));
    }
    #[test] fn classifies_failures_without_body_or_key() {
        assert_eq!(map_http_status(StatusCode::UNAUTHORIZED), AiError::Authentication);
        assert_eq!(map_http_status(StatusCode::TOO_MANY_REQUESTS), AiError::RateLimited);
        assert_eq!(map_http_status(StatusCode::SERVICE_UNAVAILABLE), AiError::ServiceUnavailable);
        assert_eq!(map_http_status(StatusCode::BAD_REQUEST), AiError::UnexpectedHttp(400));
    }
}

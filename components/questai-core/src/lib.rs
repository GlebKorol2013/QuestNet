//! QuestAI's provider adapters. Secrets never enter logs or error messages.
use reqwest::{redirect::Policy, Client, StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fmt, time::Duration};
use zeroize::Zeroizing;

const MAX_MESSAGES:usize=40;
const MAX_MESSAGE_CHARS:usize=16_000;
const MAX_TOTAL_CHARS:usize=64_000;
const MAX_RESPONSE_BYTES:usize=1_048_576;

#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="lowercase")]
pub enum Provider { Openai, Gemini, Anthropic, Deepseek, Custom }
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="lowercase")]
pub enum Role { User, Assistant }
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
pub struct Message { pub role:Role, pub content:String }

#[derive(Debug,PartialEq,Eq)]
pub enum AiError { InvalidKey, InvalidModel, InvalidHistory, InvalidEndpoint, Authentication, Quota, RateLimited, ModelUnavailable, BadRequest, ServiceUnavailable, UnexpectedHttp(u16), Network, InvalidResponse }
impl fmt::Display for AiError {
 fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result {match self {
  Self::InvalidKey=>write!(f,"Введите корректный API-ключ."),
  Self::InvalidModel=>write!(f,"Некорректное имя модели. Проверьте название модели у провайдера."),
  Self::InvalidHistory=>write!(f,"Пустой или слишком длинный запрос."),
  Self::InvalidEndpoint=>write!(f,"Укажите корректный HTTPS-адрес API без логина, пароля, параметров и якоря."),
  Self::Authentication=>write!(f,"Провайдер отклонил API-ключ или доступ. Проверьте ключ и права доступа."),
  Self::Quota=>write!(f,"У провайдера недостаточно средств или исчерпана квота. Проверьте оплату и лимиты API."),
  Self::RateLimited=>write!(f,"Превышен лимит запросов или квота провайдера. Проверьте лимиты и оплату, затем повторите."),
  Self::ModelUnavailable=>write!(f,"Модель или адрес API недоступны. Проверьте название модели и доступ к ней."),
  Self::BadRequest=>write!(f,"Провайдер отклонил запрос. Проверьте модель, формат API и доступные средства."),
  Self::ServiceUnavailable=>write!(f,"Сервис нейросети временно недоступен."),
  Self::UnexpectedHttp(code)=>write!(f,"Сервис вернул ошибку HTTP {code}."),
  Self::Network=>write!(f,"Не удалось связаться с сервисом. Проверьте интернет, адрес и доступность провайдера."),
  Self::InvalidResponse=>write!(f,"Сервис вернул пустой или некорректный ответ."),
 }}
}
impl std::error::Error for AiError {}

/// Normalized explicit HTTPS endpoint. No secrets in URL; no redirects are followed.
pub fn custom_endpoint(base:&str)->Result<String,AiError>{
 if base.len()>2048 {return Err(AiError::InvalidEndpoint)}
 let mut url=Url::parse(base.trim()).map_err(|_|AiError::InvalidEndpoint)?;
 if url.scheme()!="https" || url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some(){return Err(AiError::InvalidEndpoint)}
 let path=url.path().trim_end_matches('/').to_owned();
 let path=if path.ends_with("/chat/completions"){path}else{format!("{path}/chat/completions")};
 url.set_path(&path);Ok(url.to_string())
}
fn validate_model(model:&str, provider:Provider)->Result<(),AiError>{
 if model.is_empty()||model.len()>128||!model.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'|b':')||(provider==Provider::Custom&&b==b'/'))||model.starts_with('/')||model.ends_with('/')||model.contains("..")||model.contains("//") {return Err(AiError::InvalidModel)}
 Ok(())
}
fn validate_messages(messages:&[Message])->Result<(),AiError>{
 if messages.is_empty()||messages.len()>MAX_MESSAGES||messages.last().map(|m|m.role)!=Some(Role::User){return Err(AiError::InvalidHistory)}
 let mut total=0usize;
 for m in messages {let n=m.content.chars().count();if m.content.trim().is_empty()||n>MAX_MESSAGE_CHARS{return Err(AiError::InvalidHistory)}total=total.saturating_add(n);}
 if total>MAX_TOTAL_CHARS{return Err(AiError::InvalidHistory)}Ok(())
}
// Anthropic and Gemini require alternating turns and a user first.
fn alternating(messages:&[Message])->Vec<Message>{
 let mut out:Vec<Message>=Vec::new();
 for m in messages {
  if out.is_empty()&&m.role!=Role::User {continue}
  if let Some(last)=out.last_mut(){if last.role==m.role{last.content.push_str("\n\n");last.content.push_str(&m.content);continue}}
  out.push(m.clone());
 }
 out
}
fn payload(provider:Provider,model:&str,messages:&[Message])->Value{
 match provider {
  Provider::Gemini=>json!({"contents":alternating(messages).iter().map(|m|json!({"role":if m.role==Role::User{"user"}else{"model"},"parts":[{"text":m.content}]})).collect::<Vec<_>>()}),
  Provider::Anthropic=>json!({"model":model,"max_tokens":2048,"messages":alternating(messages)}),
  _=>json!({"model":model,"messages":messages}),
 }
}
fn classify(status:StatusCode,body:&[u8])->AiError{
 let v:Value=serde_json::from_slice(body).unwrap_or(Value::Null);
 // Inspect only known public error fields and never show the provider body.
 let message=v.pointer("/error/message").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
 let code=v.pointer("/error/code").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
 let kind=v.pointer("/error/type").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
 let status_text=v.pointer("/error/status").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
 if [message.as_str(),code.as_str(),kind.as_str(),status_text.as_str()].iter().any(|s|s.contains("api_key_invalid")||s.contains("invalid_api_key")){return AiError::Authentication}
 if status.as_u16()==402||[message.as_str(),code.as_str(),kind.as_str()].iter().any(|s|s.contains("insufficient_quota")||s.contains("insufficient balance")||s.contains("credit balance")||s.contains("insufficient credit")||s.contains("billing")||s.contains("payment required")||s.contains("quota exceeded")){return AiError::Quota}
 match status.as_u16(){401|403=>AiError::Authentication,429=>AiError::RateLimited,404=>AiError::ModelUnavailable,400|422=>AiError::BadRequest,500..=599=>AiError::ServiceUnavailable,n=>AiError::UnexpectedHttp(n)}
}
fn parse_response(provider:Provider,body:&[u8])->Result<String,AiError>{
 let v:Value=serde_json::from_slice(body).map_err(|_|AiError::InvalidResponse)?;
 let parts:Vec<&str>=match provider {
  Provider::Gemini=>v.pointer("/candidates/0/content/parts").and_then(Value::as_array).map(|a|a.iter().filter(|p|p.get("thought").and_then(Value::as_bool)!=Some(true)).filter_map(|p|p.get("text").and_then(Value::as_str)).collect()).unwrap_or_default(),
  Provider::Anthropic=>v.get("content").and_then(Value::as_array).map(|a|a.iter().filter(|p|p.get("type").and_then(Value::as_str)==Some("text")).filter_map(|p|p.get("text").and_then(Value::as_str)).collect()).unwrap_or_default(),
  _=>v.pointer("/choices/0/message/content").and_then(Value::as_str).into_iter().collect(),
 };
 let text=parts.join("\n");if text.trim().is_empty(){return Err(AiError::InvalidResponse)}Ok(text)
}

pub struct QuestAiSession { api_key:Zeroizing<String>,client:Client }
impl QuestAiSession {
 pub fn new(key:String)->Result<Self,AiError>{
  let key=Zeroizing::new(key);
  if key.trim().is_empty()||key.len()>512||key.chars().any(char::is_whitespace)||!key.is_ascii()||key.bytes().any(|b|b.is_ascii_control()){return Err(AiError::InvalidKey)}
  let client=Client::builder().https_only(true).redirect(Policy::none()).connect_timeout(Duration::from_secs(15)).timeout(Duration::from_secs(90)).build().map_err(|_|AiError::Network)?;
  Ok(Self{api_key:key,client})
 }
 pub async fn chat(&self,provider:Provider,base:Option<&str>,model:&str,messages:&[Message])->Result<String,AiError>{
  validate_model(model,provider)?;validate_messages(messages)?;
  let endpoint=match provider {
   Provider::Openai=>"https://api.openai.com/v1/chat/completions".into(),
   Provider::Deepseek=>"https://api.deepseek.com/chat/completions".into(),
   Provider::Anthropic=>"https://api.anthropic.com/v1/messages".into(),
   Provider::Gemini=>format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"),
   Provider::Custom=>custom_endpoint(base.ok_or(AiError::InvalidEndpoint)?)?,
  };
  let mut request=self.client.post(endpoint).json(&payload(provider,model,messages));
  request=match provider {
   Provider::Gemini=>request.header("x-goog-api-key",self.api_key.as_str()),
   Provider::Anthropic=>request.header("x-api-key",self.api_key.as_str()).header("anthropic-version","2023-06-01"),
   _=>request.bearer_auth(self.api_key.as_str()),
  };
  let mut response=request.send().await.map_err(|_|AiError::Network)?;let status=response.status();
  if response.content_length().is_some_and(|n|n>MAX_RESPONSE_BYTES as u64){return Err(AiError::InvalidResponse)}
  let mut body=Vec::new();while let Some(chunk)=response.chunk().await.map_err(|_|AiError::Network)?{if body.len().saturating_add(chunk.len())>MAX_RESPONSE_BYTES{return Err(AiError::InvalidResponse)}body.extend_from_slice(&chunk);}
  if !status.is_success(){return Err(classify(status,&body))}parse_response(provider,&body)
 }
}

#[cfg(test)]
mod tests {
 use super::*;
 fn m(role:Role,s:&str)->Message{Message{role,content:s.into()}}
 #[test] fn key_and_model_validation(){assert!(QuestAiSession::new("\n".into()).is_err());assert!(QuestAiSession::new("sk-test".into()).is_ok());assert!(validate_model("openai/gpt-4o",Provider::Custom).is_ok());assert!(validate_model("../evil",Provider::Gemini).is_err());assert!(validate_model("model/evil",Provider::Gemini).is_err());}
 #[test] fn custom_addresses_are_https_no_credentials_or_redirects(){assert_eq!(custom_endpoint("https://example.com/v1/").unwrap(),"https://example.com/v1/chat/completions");assert_eq!(custom_endpoint("https://EXAMPLE.com/v1/chat/completions").unwrap(),"https://example.com/v1/chat/completions");for url in ["http://example.com/v1","https://key@example.com/","https://example.com/v1?key=secret","https://example.com/#x"]{assert_eq!(custom_endpoint(url),Err(AiError::InvalidEndpoint));}}
 #[test] fn validation_and_alternating_turns(){let history=vec![m(Role::Assistant,"skip"),m(Role::User,"one"),m(Role::User,"two")];assert!(validate_messages(&history).is_ok());let result=alternating(&history);assert_eq!(result,vec![m(Role::User,"one\n\ntwo")]);assert!(validate_messages(&[]).is_err());}
 #[test] fn all_provider_payloads(){let h=vec![m(Role::User,"hello"),m(Role::Assistant,"hi"),m(Role::User,"next")];assert_eq!(payload(Provider::Gemini,"g",&h)["contents"][1]["role"],"model");assert_eq!(payload(Provider::Anthropic,"c",&h)["max_tokens"],2048);assert_eq!(payload(Provider::Deepseek,"d",&h)["messages"][0]["content"],"hello");}
 #[test] fn parses_provider_responses(){assert_eq!(parse_response(Provider::Openai,br#"{"choices":[{"message":{"content":"hello"}}]}"#).unwrap(),"hello");assert_eq!(parse_response(Provider::Gemini,br#"{"candidates":[{"content":{"parts":[{"text":"answer"}]}}]}"#).unwrap(),"answer");assert_eq!(parse_response(Provider::Anthropic,br#"{"content":[{"type":"text","text":"claude"}]}"#).unwrap(),"claude");assert_eq!(parse_response(Provider::Deepseek,b"{}"),Err(AiError::InvalidResponse));}
 #[test] fn errors_classified_without_leaking_secrets(){assert_eq!(classify(StatusCode::UNAUTHORIZED,b"{}"),AiError::Authentication);assert_eq!(classify(StatusCode::PAYMENT_REQUIRED,b"{}"),AiError::Quota);assert_eq!(classify(StatusCode::BAD_REQUEST,br#"{"error":{"message":"Your credit balance is too low"}}"#),AiError::Quota);assert_eq!(classify(StatusCode::TOO_MANY_REQUESTS,b"{}"),AiError::RateLimited);assert_eq!(classify(StatusCode::NOT_FOUND,b"{}"),AiError::ModelUnavailable);assert!(!classify(StatusCode::BAD_REQUEST,br#"{"error":{"message":"sk-secret"}}"#).to_string().contains("sk-secret"));}
}

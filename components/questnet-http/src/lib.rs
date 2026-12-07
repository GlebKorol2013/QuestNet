//! Bounded HTTPS requests using Windows' system curl, without secrets in argv or files.
use std::{io::{Read,Write},process::{Command,Stdio},time::Duration};
use zeroize::Zeroizing;
pub struct Response { pub status:u16, pub body:Vec<u8>, pub redirect:Option<String> }
pub struct Request<'a> {pub url:&'a str,pub headers:&'a [(&'a str,&'a str)],pub body:Option<&'a str>,pub max_bytes:usize,pub timeout:Duration,pub connect_timeout:Duration}
fn escape(value:&str)->Result<String,()> {
 if value.bytes().any(|b|b==0 || b==b'\r' || b==b'\n'){return Err(())}
 Ok(value.replace('\\',"\\\\").replace('"',"\\\""))
}
fn line(config:&mut String,key:&str,value:&str)->Result<(),()>{config.push_str(key);config.push_str(" = \"");config.push_str(&escape(value)?);config.push_str("\"\n");Ok(())}
fn validate_url(raw:&str)->Result<url::Url,()> {
 let u=url::Url::parse(raw).map_err(|_|())?;
 if u.scheme()!="https"||u.host_str().is_none()||!u.username().is_empty()||u.password().is_some()||u.fragment().is_some(){return Err(())}Ok(u)
}
#[cfg(windows)]
fn curl_path()->Result<std::path::PathBuf,()> {
 // Do not search the current directory or untrusted PATH for an executable.
 Ok(std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or(())?).join("System32").join("curl.exe"))
}
#[cfg(not(windows))]
fn curl_path()->Result<std::path::PathBuf,()>{Ok("curl".into())}
/// Does not follow redirects. Credentials and body are sent through stdin only.
pub fn request(request:Request<'_>)->Result<Response,()> {
 let url=validate_url(request.url)?;
 if request.max_bytes>80*1024*1024||request.timeout.is_zero()||request.connect_timeout.is_zero(){return Err(())}
 let mut config=Zeroizing::new(String::new());line(&mut config,"url",url.as_str())?;
 for (key,value) in request.headers {
  if key.is_empty()||!key.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'){return Err(())}
  line(&mut config,"header",&format!("{key}: {value}"))?;
 }
 if let Some(body)=request.body {line(&mut config,"data-binary",body)?;}
 let timeout=request.timeout.as_secs().max(1).to_string();let connect=request.connect_timeout.as_secs().max(1).to_string();
 let mut cmd=Command::new(curl_path()?);
 cmd.args(["-q","--silent","--show-error","--proto","=https","--max-time",&timeout,"--connect-timeout",&connect,"--write-out","\nQNET_HTTP_%{http_code}\n%{redirect_url}","--config","-"])
  .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
 #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
 let mut child=cmd.spawn().map_err(|_|())?;
 if child.stdin.take().ok_or(())?.write_all(config.as_bytes()).is_err(){let _=child.kill();let _=child.wait();return Err(())}drop(config);
 let mut stdout=child.stdout.take().ok_or(())?;let mut output=Vec::new();let mut buf=[0u8;8192];
 let cap=request.max_bytes.saturating_add(8192);
 loop {match stdout.read(&mut buf){Ok(0)=>break,Ok(n)=>{if output.len().saturating_add(n)>cap{let _=child.kill();let _=child.wait();return Err(())}output.extend_from_slice(&buf[..n])},Err(_)=>{let _=child.kill();let _=child.wait();return Err(())}}}
 if !child.wait().map_err(|_|())?.success(){return Err(())}
 const MARK:&[u8]=b"\nQNET_HTTP_";
 let pos=output.windows(MARK.len()).rposition(|w|w==MARK).ok_or(())?;
 if pos>request.max_bytes{return Err(())}
 let footer=std::str::from_utf8(&output[pos+MARK.len()..]).map_err(|_|())?;
 let (status,redirect)=footer.split_once('\n').ok_or(())?;
 if status.len()!=3||!status.bytes().all(|b|b.is_ascii_digit())||redirect.len()>4096||redirect.contains(['\n','\r']){return Err(())}
 let status=status.parse::<u16>().map_err(|_|())?;let redirect=if redirect.is_empty(){None}else{Some(redirect.to_string())};
 output.truncate(pos);Ok(Response{status,body:output,redirect})
}
/// Chrome Web Store follows only approved HTTPS redirects, revalidating each hop.
pub fn store_get(mut url:String,max_bytes:usize)->Result<Response,()> {
 let started=std::time::Instant::now();
 for _ in 0..=5 {
  let remaining=Duration::from_secs(90).checked_sub(started.elapsed()).ok_or(())?;
  if remaining.as_secs()==0{return Err(())}
  let u=validate_url(&url)?;
  if u.port_or_known_default()!=Some(443)||!matches!(u.host_str(),Some("clients2.google.com"|"clients2.googleusercontent.com")){return Err(())}
  let result=request(Request{url:&url,headers:&[],body:None,max_bytes,timeout:remaining,connect_timeout:Duration::from_secs(15).min(remaining)})?;
  if (300..400).contains(&result.status){url=result.redirect.ok_or(())?;continue}
  return Ok(result)
 }Err(())
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn injection_and_url_validation(){assert!(escape("evil\nheader = ").is_err());assert_eq!(escape("a\\\"b").unwrap(),"a\\\\\\\"b");assert!(validate_url("https://example.com/").is_ok());for u in ["http://example.com","https://user:pw@example.com/","https://example.com/#x"]{assert!(validate_url(u).is_err())}}
 #[test] fn store_host_allowlist(){assert!(store_get("https://example.com/".into(),100).is_err());assert!(store_get("https://clients2.google.com.evil.test/".into(),100).is_err());assert!(store_get("https://clients2.google.com:444/".into(),100).is_err())}
}

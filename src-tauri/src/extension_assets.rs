//! Bounded, read-only manifest/icon handling for an extension installation folder.
use std::{fs,io::Read,path::{Path,PathBuf}};
use serde_json::Value;

pub fn valid_id(id:&str)->bool{id.len()==32 && id.bytes().all(|c|(b'a'..=b'p').contains(&c))}
fn safe_file(root:&Path, path:&str)->Option<PathBuf>{
 let rel=path.strip_prefix('/').unwrap_or(path);
 if rel.is_empty()||rel.len()>1024||!rel.bytes().all(|c|c.is_ascii_alphanumeric()||b"-_./".contains(&c))||rel.split('/').any(|p|p.is_empty()||p=="."||p==".."||p.ends_with('.')){return None}
 let root=fs::canonicalize(root).ok()?;
 let candidate=fs::canonicalize(root.join(rel)).ok()?;
 if !candidate.starts_with(&root)||!candidate.is_file(){return None} Some(candidate)
}
fn bounded(path:&Path,max:u64)->Option<Vec<u8>>{
 let file=fs::File::open(path).ok()?;if file.metadata().ok()?.len()>max{return None}
 let mut b=Vec::new();file.take(max+1).read_to_end(&mut b).ok()?;if b.len() as u64>max{None}else{Some(b)}
}
fn b64(bytes:&[u8])->String{
 const TABLE:&[u8;64]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
 let mut out=String::with_capacity((bytes.len()+2)/3*4);
 for c in bytes.chunks(3){let a=c[0];let b=*c.get(1).unwrap_or(&0);let d=*c.get(2).unwrap_or(&0);
  out.push(TABLE[(a>>2) as usize] as char);out.push(TABLE[(((a&3)<<4)|(b>>4)) as usize] as char);
  out.push(if c.len()>1{TABLE[(((b&15)<<2)|(d>>6)) as usize] as char}else{'='});out.push(if c.len()>2{TABLE[(d&63) as usize] as char}else{'='});}
 out
}
fn icon_paths(value:&Value)->Vec<String>{
 if let Some(s)=value.as_str(){return vec![s.to_string()]}
 let mut paths:Vec<_>=value.as_object().into_iter().flat_map(|o|o.iter()).filter_map(|(k,v)|{let size=k.parse::<i64>().ok()?;if !(1..=1024).contains(&size){return None}Some((size,v.as_str()?.to_string()))}).collect();
 paths.sort_by_key(|(s,_)|(s-48).abs());paths.into_iter().map(|(_,p)|p).collect()
}
#[derive(Default,Debug)]
pub struct Metadata {pub popup_path:Option<String>,pub icon_data:Option<String>,pub name:Option<String>}
pub fn inspect(root:&Path)->Metadata{
 let Some(manifest)=bounded(&root.join("manifest.json"),1024*1024).and_then(|v|serde_json::from_slice::<Value>(&v).ok()) else{return Metadata::default()};
 let name=manifest.get("name").and_then(Value::as_str).and_then(|v|localize_name(root,&manifest,v));
 let action=manifest.get("action").or_else(||manifest.get("browser_action"));
 let popup_path=action.and_then(|a|a.get("default_popup")).and_then(Value::as_str).filter(|p|safe_file(root,p).is_some()).map(|p|p.trim_start_matches('/').to_string());
 let mut paths=manifest.get("icons").map(icon_paths).unwrap_or_default();
 paths.extend(action.and_then(|a|a.get("default_icon")).map(icon_paths).unwrap_or_default());
 let icon_data=paths.into_iter().find_map(|p|{
  if !p.to_ascii_lowercase().ends_with(".png"){return None}let b=bounded(&safe_file(root,&p)?,128*1024)?;
  if b.len()<24 || &b[..8]!=b"\x89PNG\r\n\x1a\n" || &b[12..16]!=b"IHDR"{return None}
  let w=u32::from_be_bytes(b[16..20].try_into().ok()?);let h=u32::from_be_bytes(b[20..24].try_into().ok()?);
  if w==0||h==0||w>1024||h>1024{return None}Some(format!("data:image/png;base64,{}",b64(&b)))
 });
 Metadata {popup_path,icon_data,name}
}
pub fn manifest_id(root:&Path)->Option<String>{
 use sha2::{Digest,Sha256};use base64::Engine;
 let path=safe_file(root,"manifest.json")?;
 let manifest:Value=serde_json::from_slice(&bounded(&path,1024*1024)?).ok()?;
 let key=manifest.get("key")?.as_str()?;if key.len()>24000{return None}
 let bytes=base64::engine::general_purpose::STANDARD.decode(key).ok()?;if bytes.is_empty()||bytes.len()>16384{return None}
 let hash=Sha256::digest(bytes);Some(hash[..16].iter().flat_map(|b|[(b'a'+(b>>4)) as char,(b'a'+(b&15)) as char]).collect())
}
pub fn discover_unique(root:&Path,id:&str)->Option<PathBuf>{
 if !valid_id(id){return None}let mut found=None;
 for (index,entry) in fs::read_dir(root).ok()?.enumerate(){if index>=1000{return None}let entry=entry.ok()?;let meta=fs::symlink_metadata(entry.path()).ok()?;if meta.file_type().is_symlink()||!meta.is_dir(){continue}
  #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if meta.file_attributes() & 0x400 != 0 {continue}}
  let path=entry.path();if manifest_id(&path).as_deref()==Some(id){if found.is_some(){return None}found=Some(path)}
 }
 found
}
fn clean_name(value:&str)->Option<String>{let value:String=value.chars().filter(|c|!c.is_control()).take(200).collect();let trimmed=value.trim();if trimmed.is_empty(){None}else{Some(trimmed.to_string())}}
fn localize_name(root:&Path,manifest:&Value,name:&str)->Option<String>{
 let Some(key)=name.strip_prefix("__MSG_").and_then(|s|s.strip_suffix("__")) else{return clean_name(name)};
 if key.is_empty()||key.len()>128||!key.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'){return None}
 let mut locales=vec!["ru".to_owned()];
 if let Some(default)=manifest.get("default_locale").and_then(Value::as_str){locales.push(default.to_owned())}locales.push("en".into());
 for locale in locales {if locale.is_empty()||locale.len()>40||!locale.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'){continue}
  let Some(file)=safe_file(root,&format!("_locales/{locale}/messages.json")) else{continue};
  let Some(json)=bounded(&file,1024*1024).and_then(|b|serde_json::from_slice::<Value>(&b).ok()) else{continue};
  if let Some(object)=json.as_object(){for (k,v) in object{if k.eq_ignore_ascii_case(key){if let Some(name)=v.get("message").and_then(Value::as_str).and_then(clean_name){return Some(name)}}}}
 }
 None
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn ids_and_base64(){assert!(valid_id("omghfjlpggmjjaagoclmmobgdodcjboh"));assert!(!valid_id("../x"));assert_eq!(b64(b"hello"),"aGVsbG8=");}
 #[test] fn optional_public_browsec_manifest(){
  let Ok(root)=std::env::var("QUESTNET_BROWSEC_FIXTURE") else{return};
  let meta=inspect(Path::new(&root));
  assert_eq!(meta.popup_path.as_deref(),Some("popup/popup.html"));
  assert!(meta.icon_data.as_deref().is_some_and(|s|s.starts_with("data:image/png;base64,")));
 }
 #[test] fn localization_and_discovery(){
  let root=std::env::temp_dir().join(format!("questnet-locales-{}",std::process::id()));let _=fs::remove_dir_all(&root);
  let ext=root.join("extension");fs::create_dir_all(ext.join("_locales/ru")).unwrap();fs::create_dir_all(ext.join("_locales/en")).unwrap();
  fs::write(ext.join("_locales/ru/messages.json"),r#"{"Extension_Name":{"message":"Browsec VPN"}}"#).unwrap();
  fs::write(ext.join("manifest.json"),r#"{"name":"__MSG_extension_name__","key":"aGVsbG8=","default_locale":"en"}"#).unwrap();
  assert_eq!(inspect(&ext).name.as_deref(),Some("Browsec VPN"));let id=manifest_id(&ext).unwrap();assert_eq!(discover_unique(&root,&id),Some(ext.clone()));
  let dup=root.join("duplicate");fs::create_dir_all(&dup).unwrap();fs::copy(ext.join("manifest.json"),dup.join("manifest.json")).unwrap();assert!(discover_unique(&root,&id).is_none());
  fs::remove_dir_all(root).unwrap();
 }
 #[test] fn paths_and_manifest(){let root=std::env::temp_dir().join(format!("questnet-extension-assets-{}",std::process::id()));let _=fs::remove_dir_all(&root);fs::create_dir_all(&root).unwrap();
  fs::write(root.join("popup.html"),"ok").unwrap();fs::write(root.join("manifest.json"),r#"{"action":{"default_popup":"popup.html"}}"#).unwrap();
  assert_eq!(inspect(&root).popup_path.as_deref(),Some("popup.html"));assert!(safe_file(&root,"../popup.html").is_none());assert!(safe_file(&root,"%2e%2e/a").is_none());
  fs::remove_dir_all(root).unwrap();}
}

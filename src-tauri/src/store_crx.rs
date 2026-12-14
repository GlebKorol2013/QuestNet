//! Bounded Chrome Web Store package handling. A verified developer key is
//! injected into the unpacked manifest so WebView2 derives the signed CRX ID.
use std::{io::{Cursor, Read},path::{Path,PathBuf},sync::atomic::{AtomicU64,Ordering}};
static NEXT:AtomicU64=AtomicU64::new(1);
const MAX_PACKAGE:usize=80*1024*1024;
const MAX_EXPANDED:u64=250*1024*1024;
pub fn valid_id(id:&str)->bool{id.len()==32 && id.bytes().all(|b|(b'a'..=b'p').contains(&b))}
fn b64(bytes:&[u8])->String {const C:&[u8]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";let mut out=String::new();for c in bytes.chunks(3){let a=c[0];let b=*c.get(1).unwrap_or(&0);let d=*c.get(2).unwrap_or(&0);out.push(C[(a>>2)as usize]as char);out.push(C[(((a&3)<<4)|(b>>4))as usize]as char);out.push(if c.len()>1{C[(((b&15)<<2)|(d>>6))as usize]as char}else{'='});out.push(if c.len()>2{C[(d&63)as usize]as char}else{'='});}out}
fn device(s:&str)->bool{let n=s.split('.').next().unwrap_or("").to_ascii_uppercase();matches!(n.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"COM1"|"COM2"|"COM3"|"COM4"|"COM5"|"COM6"|"COM7"|"COM8"|"COM9"|"LPT1"|"LPT2"|"LPT3"|"LPT4"|"LPT5"|"LPT6"|"LPT7"|"LPT8"|"LPT9")}
pub fn extract_verified(bytes:&[u8],expected:&str,root:&Path)->Result<PathBuf,String>{
 if !valid_id(expected) || bytes.len()>MAX_PACKAGE{return Err("Неверный ID или слишком большой CRX".into())}
 let publisher=[crx3::WEBSTORE_PUBLISHER_KEY_HASH];
 let verified=crx3::verify(bytes,&crx3::Policy{required_keys:&publisher,any_of:&[]}).map_err(|_|"Подпись CRX3 или Chrome Web Store не прошла проверку")?;
 if verified.id!=expected || verified.diff{return Err("ID или тип пакета CRX не совпадает с запросом".into())}
 let mut zip=zip::ZipArchive::new(Cursor::new(verified.archive)).map_err(|_|"В CRX нет корректного ZIP")?;
 if zip.len()>5000{return Err("Слишком много файлов в CRX".into())}
 std::fs::create_dir_all(root).map_err(|_|"Не удалось создать каталог расширений")?;
 let dest=root.join(format!("store-{}-{}-{}",expected,std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
 std::fs::create_dir(&dest).map_err(|_|"Не удалось создать папку расширения")?;
 let res=(||->Result<(),String>{let mut total=0u64;
  for i in 0..zip.len(){let item=zip.by_index(i).map_err(|_|"Ошибка чтения ZIP")?;let name=item.name().to_owned();
   if name.contains('\\')||name.contains(':')||name.split('/').any(|s|s==".."||s=="."||s.ends_with(' ')||s.ends_with('.')||device(s)){return Err("Недопустимый путь в CRX".into())}
   let relative=item.enclosed_name().ok_or("Недопустимый путь в CRX")?;
   if item.unix_mode().is_some_and(|m|m&0o170000==0o120000){return Err("Ссылки внутри CRX запрещены".into())}
   total=total.checked_add(item.size()).ok_or("CRX слишком большой")?;if total>MAX_EXPANDED{return Err("CRX слишком большой после распаковки".into())}
   let out=dest.join(relative);
   if item.is_dir(){std::fs::create_dir_all(out).map_err(|_|"Ошибка распаковки")?;}else{if let Some(p)=out.parent(){std::fs::create_dir_all(p).map_err(|_|"Ошибка распаковки")?}let expected=item.size();let mut target=std::fs::OpenOptions::new().write(true).create_new(true).open(out).map_err(|_|"Конфликт файлов CRX")?;let n=std::io::copy(&mut item.take(expected.saturating_add(1)),&mut target).map_err(|_|"Ошибка распаковки CRX")?;if n!=expected{return Err("Неверный размер файла CRX".into())}}
  }
  let manifest_path=dest.join("manifest.json");let meta=std::fs::metadata(&manifest_path).map_err(|_|"Нет manifest.json в корне")?;if meta.len()>1024*1024{return Err("manifest.json слишком большой".into())}
  let mut manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(&manifest_path).map_err(|_|"Ошибка чтения manifest.json")?).map_err(|_|"Некорректный manifest.json")?;
  let object=manifest.as_object_mut().ok_or("Некорректный manifest.json")?;
  object.insert("key".into(),serde_json::Value::String(b64(verified.public_key)));
  std::fs::write(manifest_path,serde_json::to_vec(&manifest).map_err(|_|"Ошибка записи manifest.json")?).map_err(|_|"Ошибка записи manifest.json")?;Ok(())})();
 if let Err(e)=res{let _=std::fs::remove_dir_all(&dest);return Err(e)}Ok(dest)
}

/// Reads the verified archive without extracting it. No consent => no files written.
pub fn preview_verified(bytes:&[u8], expected:&str)->Result<serde_json::Value,String>{
 if !valid_id(expected)||bytes.len()>MAX_PACKAGE{return Err("Неверный ID или слишком большой CRX".into())}
 let keys=[crx3::WEBSTORE_PUBLISHER_KEY_HASH];
 let verified=crx3::verify(bytes,&crx3::Policy{required_keys:&keys,any_of:&[]}).map_err(|_|"Подпись CRX3 или Chrome Web Store не прошла проверку")?;
 if verified.id!=expected||verified.diff{return Err("ID или тип пакета CRX не совпадает с запросом".into())}
 preview_zip(verified.archive,expected)
}
/// Preview a verified ZIP. Private to the crate; only the signature gate calls this in production.
pub(crate) fn preview_zip(archive:&[u8],expected:&str)->Result<serde_json::Value,String>{
 let mut zip=zip::ZipArchive::new(Cursor::new(archive)).map_err(|_|"В CRX нет корректного ZIP")?;
 if zip.len()>5000{return Err("Слишком много файлов в CRX".into())}
 let mut names=std::collections::HashSet::new();let mut total=0u64;
 for i in 0..zip.len(){let item=zip.by_index(i).map_err(|_|"Ошибка чтения ZIP")?;let n=item.name();
  if n.len()>1024||n.contains('\\')||n.contains(':')||n.contains('\0')||n.split('/').any(|s|s==".."||s=="."||s.ends_with(' ')||s.ends_with('.')||device(s))||item.enclosed_name().is_none()||item.unix_mode().is_some_and(|m|m&0o170000==0o120000){return Err("Недопустимый путь или ссылка в CRX".into())}
  if !names.insert(n.to_lowercase()){return Err("Повторяющееся имя файла в CRX".into())}
  total=total.checked_add(item.size()).ok_or("CRX слишком большой")?;if total>MAX_EXPANDED{return Err("CRX слишком большой после распаковки".into())}
 }
 fn read_json<R:std::io::Read+std::io::Seek>(zip:&mut zip::ZipArchive<R>,name:&str)->Option<serde_json::Value>{
  let entry=zip.by_name(name).ok()?;if entry.size()>1024*1024{return None}let mut data=Vec::new();entry.take(1024*1024+1).read_to_end(&mut data).ok()?;if data.len()>1024*1024{return None}serde_json::from_slice(&data).ok()
 }
 let manifest=read_json(&mut zip,"manifest.json").ok_or("Некорректный или отсутствующий manifest.json")?;
 let name=manifest.get("name").and_then(|v|v.as_str()).ok_or("В manifest.json отсутствует название")?;
 let display=if let Some(key)=name.strip_prefix("__MSG_").and_then(|s|s.strip_suffix("__")) {
  if key.is_empty()||key.len()>128||!key.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'){return Err("Некорректный ключ локализации") .map_err(String::from)}
  let mut languages=vec!["ru".to_owned()];if let Some(l)=manifest.get("default_locale").and_then(|v|v.as_str()){languages.push(l.to_string())}languages.push("en".into());
  let mut found=None;
  for locale in languages {if locale.len()>40||locale.is_empty()||!locale.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'){continue}
   if let Some(data)=read_json(&mut zip,&format!("_locales/{locale}/messages.json")) {if let Some(obj)=data.as_object(){for (k,v) in obj{if k.eq_ignore_ascii_case(key){found=v.get("message").and_then(|v|v.as_str()).map(str::to_owned);break}}}}
   if found.is_some(){break}
  }
  found.unwrap_or_else(||format!("Название не найдено ({expected})"))
 }else{name.to_string()};
 let display:String=display.chars().filter(|c|!c.is_control()).take(200).collect();if display.trim().is_empty(){return Err("Пустое название расширения".into())}
 let mut permissions=Vec::new();
 for (field,label) in [("permissions","Обязательное"),("host_permissions","Доступ к сайтам"),("optional_permissions","Необязательное"),("optional_host_permissions","Необязательный доступ к сайтам")] {
  if let Some(value)=manifest.get(field) {let list=value.as_array().ok_or("Некорректный список разрешений")?;for item in list{
   let p=item.as_str().ok_or("Некорректное разрешение")?;if p.len()>500||permissions.len()>=500{return Err("Слишком большой список разрешений".into())}
   permissions.push(format!("{label}: {p}"));
  }}
 }
 if let Some(scripts)=manifest.get("content_scripts").and_then(|v|v.as_array()) {for script in scripts {if let Some(matches)=script.get("matches").and_then(|v|v.as_array()) {for item in matches {let p=item.as_str().ok_or("Некорректный шаблон сайта")?;if p.len()>500||permissions.len()>=500{return Err("Слишком большой список разрешений".into())}permissions.push(format!("Скрипты на сайтах: {p}"));}}}}
 // The icon is read from the already verified archive; it is bounded and never fetched remotely.
 let mut icons:Vec<_>=manifest.get("icons").and_then(|x|x.as_object()).into_iter().flat_map(|o|o.iter()).filter_map(|(k,v)|{let size=k.parse::<u32>().ok()?;if size==0||size>1024{return None}let path=v.as_str()?;if !path.to_ascii_lowercase().ends_with(".png"){return None}Some((size,path.to_owned()))}).collect();
 icons.sort_by_key(|(n,_)|n.abs_diff(64));
 let mut icon=None;
 for (_,path) in icons {
  if let Ok(entry)=zip.by_name(path.trim_start_matches('/')) {if entry.size()>128*1024 {continue}let mut data=Vec::new();if entry.take(128*1024+1).read_to_end(&mut data).is_err()||data.len()>128*1024||data.len()<24||&data[..8]!=b"\x89PNG\r\n\x1a\n"||&data[12..16]!=b"IHDR" {continue}
   let w=u32::from_be_bytes(data[16..20].try_into().unwrap());let h=u32::from_be_bytes(data[20..24].try_into().unwrap());if w==0||h==0||w>1024||h>1024{continue}icon=Some(format!("data:image/png;base64,{}",b64(&data)));break
  }
 }
 let version=manifest.get("version").and_then(|v|v.as_str()).unwrap_or("").chars().filter(|c|!c.is_control()).take(64).collect::<String>();
 Ok(serde_json::json!({"id":expected,"name":display,"version":version,"iconData":icon,"permissions":permissions}))
}

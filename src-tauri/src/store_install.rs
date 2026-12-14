//! Two-phase Store installation: verified in memory, consent, then extract.
use std::{sync::{Mutex,OnceLock,atomic::{AtomicU64,Ordering}},time::{Duration,Instant},path::PathBuf};
use tauri::AppHandle;
struct Pending {id:String,token:String,bytes:Vec<u8>,created:Instant}
static PENDING:OnceLock<Mutex<Option<Pending>>>=OnceLock::new();
static SERIAL:AtomicU64=AtomicU64::new(1);
const MAX:usize=80*1024*1024;
const TTL:Duration=Duration::from_secs(300);

pub async fn prepare(app:AppHandle,id:String)->Result<serde_json::Value,String>{
 if !crate::store_crx::valid_id(&id){return Err("Введите ID расширения: 32 буквы от a до p".into())}
 crate::extensions::ensure_site(&app)?;
 let mut url=tauri::Url::parse("https://clients2.google.com/service/update2/crx").map_err(|_|"Ошибка адреса Store")?;
 url.query_pairs_mut().append_pair("response","redirect").append_pair("prodversion","130.0.6723.0").append_pair("acceptformat","crx3").append_pair("x",&format!("id={id}&installsource=ondemand&uc"));
 let response=tauri::async_runtime::spawn_blocking(move||questnet_http::store_get(url.to_string(),MAX)).await.map_err(|_|"Ошибка процесса загрузки Store")?.map_err(|_|"Не удалось скачать CRX через системный curl")?;
 if !(200..300).contains(&response.status){return Err(format!("Store не вернул пакет: HTTP {}",response.status))}
 let bytes=response.body;
 let check_id=id.clone();let (bytes,mut preview)=tauri::async_runtime::spawn_blocking(move||{let preview=crate::store_crx::preview_verified(&bytes,&check_id)?;Ok::<_,String>((bytes,preview))}).await.map_err(|e|format!("Ошибка обработки CRX: {e}"))??;
 let token=format!("{}-{}",std::process::id(),SERIAL.fetch_add(1,Ordering::Relaxed));
 *PENDING.get_or_init(Default::default).lock().map_err(|_|"Ошибка состояния установки")?=Some(Pending{id,token:token.clone(),bytes,created:Instant::now()});
 let expiry_token=token.clone();std::thread::spawn(move||{std::thread::sleep(TTL);if let Ok(mut slot)=PENDING.get_or_init(Default::default).lock(){if slot.as_ref().is_some_and(|p|p.token==expiry_token && p.created.elapsed()>=TTL){*slot=None}}});
 preview["token"]=serde_json::Value::String(token);Ok(preview)
}
pub fn cancel(token:String)->Result<(),String>{let mut pending=PENDING.get_or_init(Default::default).lock().map_err(|_|"Ошибка состояния установки")?;if pending.as_ref().is_some_and(|p|p.token==token){*pending=None}Ok(())}
#[cfg(windows)]
fn root()->Result<PathBuf,String>{
 use std::os::windows::fs::MetadataExt;
 let base=std::env::var_os("LOCALAPPDATA").ok_or("Не задан LOCALAPPDATA")?;
 let parent=PathBuf::from(base).join("QuestNet");let root=parent.join("extensions");
 std::fs::create_dir_all(&root).map_err(|e|format!("Не удалось создать папку расширений: {e}"))?;
 for p in [&parent,&root]{let m=std::fs::symlink_metadata(p).map_err(|e|e.to_string())?;if !m.is_dir()||m.file_attributes()&0x400!=0{return Err("Папка расширений не должна быть ссылкой или точкой повторной обработки".into())}}
 Ok(root)
}
#[cfg(not(windows))] fn root()->Result<PathBuf,String>{Err("Расширения доступны только в Windows".into())}
pub async fn install(app:AppHandle,id:String,token:String)->Result<(),String>{
 crate::extensions::ensure_site(&app)?;
 let pending={let mut slot=PENDING.get_or_init(Default::default).lock().map_err(|_|"Ошибка состояния установки")?;
  if !slot.as_ref().is_some_and(|p|p.id==id && p.token==token && p.created.elapsed()<TTL){return Err("Предварительный просмотр истёк или не совпадает".into())}
  slot.take().ok_or("Установка отменена")?};
 let root=root()?;let expected=id.clone();
 let path=tauri::async_runtime::spawn_blocking(move||crate::store_crx::extract_verified(&pending.bytes,&expected,&root)).await.map_err(|e|format!("Ошибка распаковки CRX: {e}"))??;
 crate::extensions::install_store_path(app,path,id)
}

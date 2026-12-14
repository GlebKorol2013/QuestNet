extern crate self as tauri;
pub use url::Url;
#[path="../../../src-tauri/src/popup_focus.rs"]
mod popup_focus;
#[path="../../../src-tauri/src/popup_geometry.rs"]
mod popup_geometry;
#[path="../../../src-tauri/src/feedback_url.rs"]
mod feedback_url;
#[path="../../../src-tauri/src/store_crx.rs"]
mod store_crx;
#[path="../../../src-tauri/src/extension_assets.rs"]
mod extension_assets;
#[cfg(test)]
mod tests {
 use super::store_crx::*;
 use std::path::PathBuf;
 #[test]
 fn identifiers() { assert!(preview_verified(b"Cr24", "omghfjlpggmjjaagoclmmobgdodcjboh").is_err()); assert!(valid_id("omghfjlpggmjjaagoclmmobgdodcjboh")); assert!(!valid_id("omghfjlpggmjjaagoclmmobgdodcjbox")); assert!(!valid_id("../evil")); }
 #[test]
 fn zip_preview_localization_permissions_and_paths(){
  use std::io::{Cursor,Write};
  fn zip(entries:&[(&str,&str)])->Vec<u8>{let mut w=zip::ZipWriter::new(Cursor::new(Vec::new()));for (name,data) in entries{w.start_file(*name,zip::write::SimpleFileOptions::default()).unwrap();w.write_all(data.as_bytes()).unwrap()}w.finish().unwrap().into_inner()}
  let manifest=r#"{"name":"__MSG_title__","default_locale":"en","permissions":["proxy"],"host_permissions":["<all_urls>"],"optional_permissions":["tabs"]}"#;
  let ru=r#"{"Title":{"message":"Браузер VPN"}}"#;
  let data=zip(&[("manifest.json",manifest),("_locales/ru/messages.json",ru)]);
  let v=super::store_crx::preview_zip(&data,"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
  assert_eq!(v["name"],"Браузер VPN");assert!(v["permissions"].to_string().contains("<all_urls>"));
  assert!(super::store_crx::preview_zip(&zip(&[("manifest.json",manifest),("../evil","x")]),"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").is_err());
  assert!(super::store_crx::preview_zip(&zip(&[("manifest.json",manifest),("CON.txt","x")]),"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").is_err());
  assert!(super::store_crx::preview_zip(&zip(&[("manifest.json",manifest),("MANIFEST.JSON",manifest)]),"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").is_err());
 }
 #[test]
 fn store_fixture_signature_id_and_tamper() {
  let Ok(path)=std::env::var("QUESTNET_STORE_CRX_FIXTURE") else {eprintln!("fixture not provided; skipping integration check");return};
  let mut bytes=std::fs::read(path).unwrap();let root:PathBuf=std::env::temp_dir().join(format!("questnet-store-test-{}",std::process::id()));let _=std::fs::remove_dir_all(&root);
  let id="omghfjlpggmjjaagoclmmobgdodcjboh";
  let preview=preview_verified(&bytes,id).expect("preview valid Store package");
  assert!(preview["iconData"].as_str().is_some_and(|s|s.starts_with("data:image/png;base64,")));
  assert!(!preview["version"].as_str().unwrap().is_empty());
  assert!(preview["name"].as_str().unwrap().to_lowercase().contains("browsec"));
  assert!(!root.exists(),"preview must not extract files");
  let dir=extract_verified(&bytes,id,&root).expect("valid store signed Browsec");
  assert_eq!(super::extension_assets::manifest_id(&dir).as_deref(),Some(id));
  let metadata=super::extension_assets::inspect(&dir);
  assert_eq!(metadata.popup_path.as_deref(),Some("popup/popup.html"));
  assert!(metadata.icon_data.as_deref().is_some_and(|s|s.starts_with("data:image/png;base64,")));
  let manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();assert!(manifest["key"].as_str().unwrap().len()>80);
  assert!(preview_verified(&bytes,"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").is_err());
  assert!(extract_verified(&bytes,"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",&root).is_err());
  let last=bytes.len()-1;bytes[last]^=1;assert!(preview_verified(&bytes,id).is_err());assert!(extract_verified(&bytes,id,&root).is_err());
  assert_eq!(std::fs::read_dir(&root).unwrap().count(),1);std::fs::remove_dir_all(root).unwrap();
 }
}

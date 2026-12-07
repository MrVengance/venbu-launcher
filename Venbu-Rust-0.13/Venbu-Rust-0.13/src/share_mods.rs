//! Portable Modrinth manifests. Exact versions are identified by project, version and SHA-1.
use super::{App,egui};
use serde::{Serialize,Deserialize};
use std::{path::Path,fs,io::{Read,Write}};
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LockedMod{pub project:String,pub version:String,pub sha1:String}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest{pub schema:u8,pub mc:String,pub loader:String,pub projects:Vec<String>,pub unrecognized:usize,#[serde(default)]pub locked:Vec<LockedMod>}
fn valid_id(p:&str)->bool{!p.is_empty()&&p.len()<=80&&p.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_')}
impl Manifest{pub(crate) fn validate(&self)->Result<(),String>{
 if !matches!(self.schema,1|2)||self.mc.is_empty()||self.mc.len()>80||!self.mc.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'|b'+'))||self.mc=="."||self.mc==".."||!matches!(self.loader.as_str(),"fabric"|"quilt"|"forge"|"neoforge")||self.projects.len()>64||self.projects.iter().any(|p|!valid_id(p)){return Err("Invalid mod manifest".into())}
 let set:std::collections::BTreeSet<_>=self.projects.iter().collect();if set.len()!=self.projects.len(){return Err("Duplicate projects".into())}
 if self.schema==1{if !self.locked.is_empty(){return Err("Invalid legacy manifest".into())}}else{let ids:std::collections::BTreeSet<_>=self.locked.iter().map(|m|&m.project).collect();if self.locked.len()!=self.projects.len()||ids!=set||self.locked.iter().any(|m|!valid_id(&m.version)||m.sha1.len()!=40||!m.sha1.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))){return Err("Incomplete or invalid exact-version manifest".into())}}Ok(())
}}
fn export(path:&Path,dir:&Path,mc:&str,loader:&str)->Result<String,String>{let m=crate::engine::share_mod_manifest(dir,mc,loader).map_err(|e|e.to_string())?;m.validate()?;let mut tmp=tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing destination")?).map_err(|e|e.to_string())?;serde_json::to_writer_pretty(&mut tmp,&m).map_err(|e|e.to_string())?;tmp.flush().map_err(|e|e.to_string())?;tmp.as_file().sync_all().map_err(|e|e.to_string())?;tmp.persist_noclobber(path).map_err(|e|e.to_string())?;Ok(format!("Exported {} exact Modrinth versions; {} unrecognized active mods omitted.",m.projects.len(),m.unrecognized))}
fn read(path:&Path)->Result<Manifest,String>{if !crate::mod_library::plain(path).is_ok_and(|m|m.is_file()&&m.len()<=65536){return Err("Manifest must be a regular file up to 64 KiB".into())}let mut b=Vec::new();fs::File::open(path).map_err(|e|e.to_string())?.take(65537).read_to_end(&mut b).map_err(|e|e.to_string())?;if b.len()>65536{return Err("Manifest too large".into())}let m:Manifest=serde_json::from_slice(&b).map_err(|e|e.to_string())?;m.validate()?;Ok(m)}
pub(super) fn controls(app:&mut App,ui:&mut egui::Ui,ctx:&egui::Context){
 ui.heading("Profile Sharing · dokładne wersje modów");ui.label("Eksport identyfikatorów, wersji i SHA-1 Modrinth. Import zachowuje istniejące pliki; nieznane mody wymagają ręcznego przeniesienia.");
 let loader=if app.cfg.neo{"neoforge"}else if app.cfg.forge{"forge"}else if app.cfg.quilt{"quilt"}else if app.cfg.fabric{"fabric"}else{"vanilla"};
 ui.horizontal_wrapped(|ui|{
  if ui.add_enabled(app.import_idle()&&loader!="vanilla",egui::Button::new("Eksportuj listę")).clicked(){if let Some(path)=rfd::FileDialog::new().set_file_name("venbu-mods.json").save_file(){let dir=app.cfg.active();let mc=app.cfg.mc.clone();app.operation(ctx,"Export mod manifest…",move||export(&path,&dir,&mc,loader));}}
  if ui.add_enabled(app.import_idle()&&loader!="vanilla",egui::Button::new("Podgląd importu")).clicked(){if let Some(path)=rfd::FileDialog::new().pick_file(){match read(&path){Ok(m)=>{app.status=format!("Minecraft {} · {} · {} projektów · {} nieznanych pominiętych\nTryb: {}\n{}",m.mc,m.loader,m.projects.len(),m.unrecognized,if m.schema==2{"dokładne wersje"}else{"starsza lista"},m.projects.join("\n"));if m.mc!=app.cfg.mc||m.loader!=loader{app.status.push_str("\nUwaga: niezgodność aktualnej wersji lub loadera.");}app.status_open=true;},Err(e)=>{app.status=e;app.status_open=true;}}}}
  if ui.add_enabled(app.import_idle()&&loader!="vanilla",egui::Button::new("Importuj i zainstaluj listę")).clicked(){if let Some(path)=rfd::FileDialog::new().pick_file(){let dir=app.cfg.active();let mc=app.cfg.mc.clone();app.operation(ctx,"Import mod manifest…",move||{let m=read(&path)?;if m.mc!=mc||m.loader!=loader{return Err("Manifest targets a different game version or loader".into())}crate::engine::import_mod_manifest(&dir,&m).map_err(|e|e.to_string())});}}
 });
}
#[cfg(test)]mod tests{use super::*;#[test]fn strict_lock_validation(){let mut m=Manifest{schema:2,mc:"1.21.4".into(),loader:"fabric".into(),projects:vec!["Abc123".into()],unrecognized:0,locked:vec![LockedMod{project:"Abc123".into(),version:"v123".into(),sha1:"a".repeat(40)}]};assert!(m.validate().is_ok());m.locked[0].sha1="bad".into();assert!(m.validate().is_err());m.schema=1;m.locked.clear();assert!(m.validate().is_ok());m.projects.push("Abc123".into());assert!(m.validate().is_err());}}

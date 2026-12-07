//! Explicit portable sync bundles. No accounts, credentials, paths or executable bytes.
use super::{App,Config,egui,tr,ui_shell,portable_profile::Profile,share_mods::Manifest};
use serde::{Serialize,Deserialize};
use std::{fs,io::{Read,Write},path::Path};
const MAX:u64=128*1024;
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle{schema:u8,profile:Profile,mods:Option<Manifest>,reduce_motion:bool,ui_zoom:f32}
impl Bundle{
 fn capture(c:&Config,mods:Option<Manifest>)->Self{Self{schema:1,profile:Profile::capture(c),mods,reduce_motion:c.reduce_motion,ui_zoom:c.ui_zoom}}
 fn validate(&self)->Result<(),String>{
  if self.schema!=1||!self.ui_zoom.is_finite()||!(0.85..=1.30).contains(&self.ui_zoom){return Err("Invalid sync bundle".into())}
  self.profile.validate()?;
  if let Some(m)=&self.mods{m.validate()?;if m.schema!=2||self.profile.game()!=(m.mc.as_str(),m.loader.as_str()){return Err("Inconsistent exact mod bundle".into())}}
  Ok(())
 }
 fn matches(&self,c:&Config)->bool{self.profile.game()==Profile::capture(c).game()}
 fn restore(&self,c:&mut Config)->Result<(),String>{
  self.validate()?;if !self.matches(c){return Err("Select the matching game version and loader first".into())}
  self.profile.clone().apply(c)?;c.reduce_motion=self.reduce_motion;c.ui_zoom=self.ui_zoom;Ok(())
 }
}
fn write(path:&Path,b:&Bundle)->Result<(),String>{
 b.validate()?;let data=serde_json::to_vec_pretty(b).map_err(|e|e.to_string())?;
 if data.len() as u64>MAX{return Err("Bundle too large".into())}
 let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).ok_or("Missing destination")?;
 let mut tmp=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;
 tmp.write_all(&data).map_err(|e|e.to_string())?;tmp.as_file().sync_all().map_err(|e|e.to_string())?;
 tmp.persist_noclobber(path).map_err(|e|e.to_string())?;Ok(())
}
fn read(path:&Path)->Result<Bundle,String>{
 if !super::mod_library::plain(path).is_ok_and(|m|m.is_file()&&m.len()<=MAX){return Err("Select a regular bundle file up to 128 KiB".into())}
 let mut data=Vec::new();fs::File::open(path).map_err(|e|e.to_string())?.take(MAX+1).read_to_end(&mut data).map_err(|e|e.to_string())?;
 if data.len() as u64>MAX{return Err("Bundle too large".into())}
 let b:Bundle=serde_json::from_slice(&data).map_err(|e|e.to_string())?;b.validate()?;Ok(b)
}
#[derive(Default)]
pub struct State{preview:Option<Bundle>}
pub fn show(app:&mut App,ui:&mut egui::Ui,ctx:&egui::Context){
 ui_shell::panel(ui,|ui|{
  ui.heading(tr("Pakiet synchronizacji"));
  ui.label(tr("Zapisz w wybranym folderze, np. synchronizowanym przez usługę chmurową. Bez kont, tokenów, światów i lokalnych ścieżek."));
  let idle=app.import_idle()&&app.mod_scan.is_none();
  ui.horizontal_wrapped(|ui|{
   if ui.add_enabled(idle,egui::Button::new(tr("Eksportuj pakiet"))).clicked(){
    if let Some(path)=rfd::FileDialog::new().set_file_name("venbu-sync.json").add_filter("Venbu JSON",&["json"]).save_file(){
     let mut b=Bundle::capture(&app.cfg,None);let dir=app.cfg.active();
     app.operation(ctx,"Export sync bundle…",move||{
      let (mc,loader)=b.profile.game();
      if loader!="vanilla"{b.mods=Some(super::engine::share_mod_manifest(&dir,mc,loader).map_err(|e|e.to_string())?);}
      write(&path,&b)?;Ok(format!("Bundle saved. {} exact projects; {} unrecognized omitted.",b.mods.as_ref().map_or(0,|m|m.projects.len()),b.mods.as_ref().map_or(0,|m|m.unrecognized)))
     });
    }
   }
   if ui.add_enabled(idle,egui::Button::new(tr("Podgląd pakietu"))).clicked(){if let Some(path)=rfd::FileDialog::new().add_filter("Venbu JSON",&["json"]).pick_file(){app.sync_bundle.preview=None;match read(&path){Ok(b)=>app.sync_bundle.preview=Some(b),Err(e)=>{app.status=e;app.status_open=true;}}}}
  });
  let mut restore=false;let mut install=false;let mut cancel=false;
  if let Some(b)=&app.sync_bundle.preview{
   let (mc,loader)=b.profile.game();ui.label(egui::RichText::new(format!("Minecraft {mc} · {loader}")).strong());
   if let Some(m)=&b.mods{ui.label(format!("{} Modrinth · {} unrecognized omitted",m.projects.len(),m.unrecognized));}
   if !b.matches(&app.cfg){ui.colored_label(ui_shell::GOLD,tr("Wymaga tej samej wersji gry i modloadera."));}
   ui.horizontal_wrapped(|ui|{
    restore=ui.add_enabled(idle&&b.matches(&app.cfg),egui::Button::new(tr("Przywróć ustawienia"))).clicked();
    install=ui.add_enabled(idle&&b.matches(&app.cfg)&&b.mods.as_ref().is_some_and(|m|!m.projects.is_empty())&&super::mod_sets::owned_instance(&app.cfg.active(),&super::base()),egui::Button::new(tr("Zainstaluj brakujące mody"))).clicked();
    cancel=ui.button(tr("Anuluj")).clicked();
   });
  }
  if restore{if let Some(b)=app.sync_bundle.preview.clone(){let previous=app.cfg.clone();match b.restore(&mut app.cfg){
   Ok(())=>{app.save();if app.settings_error.is_some(){app.cfg=previous;app.status="Settings save failed; in-memory changes reverted.".into();}else{super::apply_config_theme(ctx,&app.cfg);app.reset_mods();app.status="Bundle settings restored.".into();}},Err(e)=>app.status=e}app.status_open=true;}}
  if install{if let Some(b)=app.sync_bundle.preview.clone(){if b.matches(&app.cfg){if let Some(m)=b.mods{let dir=app.cfg.active();app.operation(ctx,"Import exact mod bundle…",move||super::engine::import_mod_manifest(&dir,&m).map_err(|e|e.to_string()));}}}}
  if cancel{app.sync_bundle.preview=None;}
 });
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn no_credentials_or_local_paths_and_no_overwrite(){
  let mut c=Config::default();c.client_id="PRIVATE_TOKEN_MARKER".into();c.selected_folder=Some("PRIVATE_PATH_MARKER".into());c.reduce_motion=true;
  let b=Bundle::capture(&c,None);let d=tempfile::tempdir().unwrap();let p=d.path().join("sync.json");
  write(&p,&b).unwrap();assert!(write(&p,&b).is_err());let raw=fs::read_to_string(&p).unwrap();assert!(!raw.contains("PRIVATE"));assert!(!raw.contains("client_id"));assert!(!raw.contains("selected_folder"));
  let mut other=Config::default();other.client_id="LOCAL".into();read(&p).unwrap().restore(&mut other).unwrap();assert!(other.reduce_motion);assert_eq!(other.client_id,"LOCAL");
  other.mc="1.20.6".into();assert!(b.restore(&mut other).is_err());assert_eq!(other.mc,"1.20.6");
 }
 #[test]fn reject_inconsistent_manifest_and_extra_fields(){let c=Config::default();let b=Bundle::capture(&c,Some(Manifest{schema:2,mc:"1.20.6".into(),loader:"fabric".into(),projects:vec![],unrecognized:0,locked:vec![]}));assert!(b.validate().is_err());let mut raw=serde_json::to_value(Bundle::capture(&c,None)).unwrap();raw["token"]="secret".into();assert!(serde_json::from_value::<Bundle>(raw).is_err());}
}

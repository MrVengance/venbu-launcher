use super::{App,Config,egui,ui_shell};
use serde::{Serialize,Deserialize};
use std::{fs,io::{Read,Write},path::Path};
const MAX_PROFILE:u64=16*1024;
fn default_accent()->[u8;3]{[255,195,22]}
fn default_background()->[u8;3]{[17,18,20]}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profile{schema:u8,mc:String,loader:String,ram:u32,smart_ram:bool,zgc:bool,profile:usize,apply_profile_on_launch:bool,theme:u8,#[serde(default="default_accent")] theme_accent:[u8;3],#[serde(default="default_background")] theme_background:[u8;3],#[serde(default)] target_fps:u16}
impl Profile{
 pub(crate) fn game(&self)->(&str,&str){(&self.mc,&self.loader)}
 pub(crate) fn capture(c:&Config)->Self{Self{schema:1,mc:c.mc.clone(),loader:if c.neo{"neoforge"}else if c.forge{"forge"}else if c.quilt{"quilt"}else if c.fabric{"fabric"}else{"vanilla"}.to_owned(),ram:c.ram,smart_ram:c.smart_ram,zgc:c.zgc,profile:c.profile,apply_profile_on_launch:c.apply_profile_on_launch,theme:c.theme,theme_accent:c.theme_accent,theme_background:c.theme_background,target_fps:c.core.target_fps}}
 pub(crate) fn validate(&self)->Result<(),String>{if self.schema!=1||self.mc.is_empty()||self.mc.len()>80||!self.mc.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'|b'+'))||self.mc=="."||self.mc==".."||!(2..=16).contains(&self.ram)||self.profile>3||self.theme>4||crate::performance::normalize_target(self.target_fps)!=self.target_fps||!matches!(self.loader.as_str(),"vanilla"|"fabric"|"quilt"|"forge"|"neoforge"){return Err("Invalid or unsupported Venbu profile.".into())}Ok(())}
 pub(crate) fn apply(self,c:&mut Config)->Result<(),String>{self.validate()?;c.mc=self.mc;c.fabric=self.loader=="fabric";c.quilt=self.loader=="quilt";c.forge=self.loader=="forge";c.neo=self.loader=="neoforge";c.ram=self.ram;c.smart_ram=self.smart_ram;c.zgc=false;c.profile=self.profile;c.apply_profile_on_launch=false;c.theme=self.theme;c.theme_accent=self.theme_accent;c.theme_background=self.theme_background;c.core.target_fps=0;Ok(())}
}
fn export(path:&Path,c:&Config)->Result<(),String>{
 let p=Profile::capture(c);p.validate()?;let data=serde_json::to_vec_pretty(&p).map_err(|e|e.to_string())?;
 let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).ok_or("Invalid output path")?;
 let mut temp=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;
 temp.write_all(&data).map_err(|e|e.to_string())?;temp.as_file().sync_all().map_err(|e|e.to_string())?;
 temp.persist_noclobber(path).map_err(|e|e.to_string())?;Ok(())
}
fn import(path:&Path)->Result<Profile,String>{
 if !crate::mod_library::plain(path).is_ok_and(|m|m.is_file()&&m.len()<=MAX_PROFILE){return Err("Profile must be a regular JSON file up to 16 KiB.".into())}
 let mut bytes=Vec::new();fs::File::open(path).map_err(|e|e.to_string())?.take(MAX_PROFILE+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
 if bytes.len() as u64>MAX_PROFILE{return Err("Profile is too large.".into())}
 let p:Profile=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;p.validate()?;Ok(p)
}
pub(super) fn show(app:&mut App,ui:&mut egui::Ui,ctx:&egui::Context){
 ui_shell::panel(ui,|ui|{
  ui.heading(super::tr("Profile Venbu"));
  ui.label(super::tr("Przenośne ustawienia: wersja gry, loader, RAM, profil wydajności i akcent UI. Bez kont, tokenów, modów, światów i ścieżek lokalnych."));
  ui.horizontal_wrapped(|ui|{
   if ui.button(super::tr("Eksportuj profil")).clicked(){if let Some(path)=rfd::FileDialog::new().set_file_name("venbu-profile.json").add_filter("Venbu JSON",&["json"]).save_file(){app.status=export(&path,&app.cfg).map(|_|"Zapisano profil (bez nadpisywania plików).".into()).unwrap_or_else(|e|e);app.status_open=true;}}
   if ui.add_enabled(app.import_idle(),egui::Button::new(super::tr("Importuj ustawienia"))).on_hover_text("Zastępuje tylko ustawienia wymienione powyżej; nie kopiuje plików gry.").clicked(){if let Some(path)=rfd::FileDialog::new().add_filter("Venbu JSON",&["json"]).pick_file(){match import(&path).and_then(|p|p.apply(&mut app.cfg)){Ok(())=>{app.reset_mods();app.save();crate::apply_config_theme(ctx,&app.cfg);app.status=if app.settings_error.is_none(){"Zaimportowano ustawienia profilu.".into()}else{"Profil wczytany, ale zapis ustawień nie powiódł się.".into()};},Err(e)=>app.status=e}app.status_open=true;}}
  });
 });
 ui.add_space(8.);
 ui_shell::panel(ui,|ui|{
  ui.heading(super::tr("Motywy"));let old=app.cfg.theme;
  ui.horizontal_wrapped(|ui|{for (i,label) in ["Venbu Gold","Ocean Blue","Amethyst","Emerald","Własny"].into_iter().enumerate(){let raw=if i==4{app.cfg.theme_accent}else{super::theme::preset_color(i as u8)};let color=egui::Color32::from_rgb(raw[0],raw[1],raw[2]);let selected=app.cfg.theme==i as u8;let r=ui.add(egui::Button::new(egui::RichText::new(format!("● {}",super::tr(label))).color(if selected{super::theme::ink(color)}else{super::theme::readable_accent(raw,ui.visuals().window_fill)})).fill(if selected{color}else{ui.visuals().window_fill}).stroke(egui::Stroke::new(1.,if selected{color}else{super::theme::border(ui)})));if r.clicked(){app.cfg.theme=i as u8;}}});
  let mut changed=old!=app.cfg.theme;if app.cfg.theme==4{ui.horizontal(|ui|{ui.label(super::tr("Akcent"));changed|=ui.color_edit_button_srgb(&mut app.cfg.theme_accent).changed();ui.label(super::tr("Tło"));changed|=ui.color_edit_button_srgb(&mut app.cfg.theme_background).changed();});}if changed{crate::apply_config_theme(ctx,&app.cfg);app.save();ctx.request_repaint();}
  crate::theme::controls(app,ui,ctx);
  ui.label(super::tr("Logo Venbu pozostaje bez zmian. Motyw obejmuje panele, nawigację, przyciski i grafikę startową."));
 });

}
#[cfg(test)]mod tests{use super::*;#[test]fn profile_has_no_paths_or_secrets_and_roundtrips(){let mut c=Config::default();c.client_id="PRIVATE".into();c.theme=2;let d=tempfile::tempdir().unwrap();let p=d.path().join("profile.json");export(&p,&c).unwrap();assert!(export(&p,&c).is_err());let raw=fs::read_to_string(&p).unwrap();assert!(!raw.contains("PRIVATE"));assert!(!raw.contains("instance"));let mut other=Config::default();other.client_id="UNCHANGED".into();import(&p).unwrap().apply(&mut other).unwrap();assert_eq!(other.client_id,"UNCHANGED");assert_eq!(other.theme,2);}#[test]fn rejects_invalid_profiles(){let mut p=Profile::capture(&Config::default());p.mc="../bad".into();assert!(p.validate().is_err());p.mc="1.21.4".into();p.ram=99;assert!(p.validate().is_err());}}

//! Modrinth discovery: explicit searches, bounded results and context-bound installs.
use super::{App,egui,tr,engine,guardian,ui_shell};
use std::{path::PathBuf,sync::mpsc,time::Duration};
const PAGE:usize=12;
const MAX_OFFSET:usize=1000;
#[derive(Clone,Debug,PartialEq,Eq)]
struct Context{dir:PathBuf,mc:String,loader:&'static str}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Request{context:Context,query:String,offset:usize}
struct ResultRow{hit:engine::ModSearchHit,icon:Option<egui::TextureHandle>}
#[derive(Default)]
pub struct State{
 query:String,request:Option<Request>,pending:Option<(Request,mpsc::Receiver<Result<Vec<engine::ModSearchHit>,String>>)>,rows:Vec<ResultRow>,error:Option<String>,received:bool,
}
impl State{
 fn invalidate(&mut self,context:&Context){
  if self.request.as_ref().is_some_and(|r|&r.context!=context){self.request=None;self.rows.clear();self.error=None;self.received=false;}
  // Let an existing request finish; its result is discarded unless the captured
  // context still matches. Avoid spawning a thread for every profile switch.
 }
 fn start(&mut self,context:Context,query:String,offset:usize,ctx:&egui::Context){
  if self.pending.is_some()||context.loader=="vanilla"||query.len()>256||offset>MAX_OFFSET{return}
  let request=Request{context,query,offset};self.request=Some(request.clone());self.rows.clear();self.error=None;self.received=false;
  let(tx,rx)=mpsc::channel();self.pending=Some((request.clone(),rx));let ctx=ctx.clone();
  std::thread::spawn(move||{let r=engine::search_mods(&request.query,&request.context.mc,request.context.loader,request.offset).map_err(|e|e.to_string());let _=tx.send(r);ctx.request_repaint();});
 }
 fn poll(&mut self,context:&Context,ctx:&egui::Context){
  let done=self.pending.as_ref().and_then(|(req,rx)|match rx.try_recv(){
   Ok(r)=>Some((req.clone(),r)),Err(mpsc::TryRecvError::Disconnected)=>Some((req.clone(),Err("Modrinth request interrupted".into()))),Err(mpsc::TryRecvError::Empty)=>None});
  if let Some((request,result))=done{
   self.pending=None;
   if self.request.as_ref()!=Some(&request)||&request.context!=context{return}
   self.received=true;
   match result{
    Ok(hits)=>{self.rows=hits.into_iter().take(PAGE).map(|mut hit|{let icon=hit.icon_rgba.take().filter(|b|b.len()==48*48*4).map(|b|ctx.load_texture(format!("modrinth-{}",hit.project),egui::ColorImage::from_rgba_unmultiplied([48,48],&b),egui::TextureOptions::LINEAR));ResultRow{hit,icon}}).collect();}
    Err(e)=>self.error=Some(e.chars().take(500).collect())
   }
  }
  if self.pending.is_some(){ctx.request_repaint_after(Duration::from_millis(150));}
 }
 fn can_install(&self,context:&Context,project:&str)->bool{
  self.pending.is_none()&&self.received&&self.error.is_none()&&self.request.as_ref().is_some_and(|r|&r.context==context)&&self.rows.iter().any(|r|r.hit.project==project)
 }
}
fn loader(app:&App)->&'static str{if app.cfg.neo{"neoforge"}else if app.cfg.forge{"forge"}else if app.cfg.quilt{"quilt"}else if app.cfg.fabric{"fabric"}else{"vanilla"}}
pub fn show(app:&mut App,ui:&mut egui::Ui,ctx:&egui::Context){
 let context=Context{dir:app.cfg.active(),mc:app.cfg.mc.clone(),loader:loader(app)};
 let idle=app.import_idle()&&app.mod_scan.is_none();
 let state=&mut app.mod_catalog;
 state.invalidate(&context);state.poll(&context,ctx);
 ui.label(egui::RichText::new(format!("Minecraft {} · {}",context.mc,context.loader)).strong().size(16.));
 ui.label(egui::RichText::new(tr("Wyniki zgodne z wybraną wersją i modloaderem.")).color(ui_shell::MUTED));
 if context.loader=="vanilla"{ui.label(tr("Wybierz modloader przed wyszukiwaniem."));return}
 let mut search=false;let mut popular=false;
 ui.horizontal_wrapped(|ui|{
  let field=ui.add_sized([ui.available_width().min(390.),34.],egui::TextEdit::singleline(&mut state.query).char_limit(128).hint_text(tr("Szukaj w Modrinth…")));
  let ready=state.pending.is_none()&&state.query.len()<=256;
  search=ui.add_enabled(ready,egui::Button::new(tr("Wyszukaj"))).clicked()||(ready&&field.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)));
  popular=ui.add_enabled(state.pending.is_none(),egui::Button::new(tr("Popularne mody"))).clicked();
  if !state.query.is_empty()&&ui.small_button("×").on_hover_text(tr("Wyczyść wyszukiwanie")).clicked(){state.query.clear();}
 });
 if popular{state.query.clear();}
 if search||popular{state.start(context.clone(),state.query.trim().to_owned(),0,ctx);}
 if state.pending.is_some(){ui.horizontal(|ui|{ui.spinner();ui.label(tr("Wyszukiwanie…"));});}
 if let Some(error)=&state.error{ui.colored_label(ui_shell::GOLD,error);}
 if state.rows.is_empty()&&state.pending.is_none()&&state.error.is_none(){ui.label(if state.received{tr("Brak zgodnych wyników.")}else{tr("Zmień zapytanie lub wyszukaj popularne mody.")});}
 let mut navigate=None;
 if let Some(req)=&state.request{
  ui.horizontal(|ui|{
   if ui.add_enabled(state.pending.is_none()&&req.offset>=PAGE,egui::Button::new(tr("Poprzednia"))).clicked(){navigate=Some((req.query.clone(),req.offset-PAGE));}
   ui.label(format!("{} {}",tr("Strona"),req.offset/PAGE+1));
   if ui.add_enabled(state.pending.is_none()&&state.rows.len()==PAGE&&req.offset+PAGE<=MAX_OFFSET,egui::Button::new(tr("Następna"))).clicked(){navigate=Some((req.query.clone(),req.offset+PAGE));}
  });
 }
 if let Some((q,offset))=navigate{state.start(context.clone(),q,offset,ctx);}
 let mut install=None;
 let height=ui.available_height().max(40.);
 egui::ScrollArea::vertical().id_salt("modrinth-results").max_height(height).auto_shrink([false,true]).show(ui,|ui|{
  for row in &state.rows{
   ui.push_id(&row.hit.project,|ui|{
    egui::Frame::new().fill(ui.visuals().window_fill).stroke(egui::Stroke::new(1.,super::theme::border(ui))).corner_radius(9).inner_margin(10).show(ui,|ui|{
     ui.set_width((ui.available_width()-22.).max(1.));
     ui.horizontal(|ui|{
      if let Some(icon)=&row.icon{ui.image((icon.id(),egui::vec2(48.,48.)));}else{let(rect,_)=ui.allocate_exact_size(egui::vec2(48.,48.),egui::Sense::hover());ui.painter().rect_filled(rect,6.,ui.visuals().extreme_bg_color);ui_shell::draw_icon(ui.painter(),rect.center(),1,ui_shell::MUTED,24.);}
      let w=(ui.available_width()-122.).max(80.);
      ui.vertical(|ui|{ui.set_width(w);ui.add(egui::Label::new(egui::RichText::new(&row.hit.title).strong().size(16.)).truncate()).on_hover_text(&row.hit.title);ui.add(egui::Label::new(egui::RichText::new(format!("{} · {}: {}",row.hit.author,tr("Pobrania"),row.hit.downloads)).size(12.).color(ui_shell::MUTED)).truncate());ui.add(egui::Label::new(&row.hit.description).truncate()).on_hover_text(&row.hit.description);});
      if ui_shell::button(ui,tr("Instaluj"),usize::MAX,100.,34.,true,idle&&state.can_install(&context,&row.hit.project)).clicked(){install=Some(row.hit.project.clone());}
     });
    });
   });
  }
 });
 if let Some(project)=install{
  if idle&&state.can_install(&context,&project){
   let Context{dir,mc,loader}=context;
   app.operation(ctx,tr("Instalacja moda i zależności…"),move||{
    guardian::ensure_game_stopped(&dir).map_err(|e|e.to_string())?;
    engine::install_project(&dir,&mc,loader,&project).map_err(|e|e.to_string())
   });
  }
 }
}
#[cfg(test)]mod tests{
 use super::*;
 fn context(mc:&str)->Context{Context{dir:PathBuf::from("a"),mc:mc.into(),loader:"fabric"}}
 fn hit()->engine::ModSearchHit{engine::ModSearchHit{project:"test123".into(),title:"Example".into(),author:"Author".into(),description:"Example mod".into(),downloads:123,icon_url:None,icon_rgba:None}}
 #[test]fn results_cannot_install_in_another_context(){let c=context("1.21.4");let mut s=State::default();s.request=Some(Request{context:c.clone(),query:"x".into(),offset:0});s.rows.push(ResultRow{hit:hit(),icon:None});s.received=true;assert!(s.can_install(&c,"test123"));assert!(!s.can_install(&c,"other"));let mut other=c.clone();other.dir=PathBuf::from("b");assert!(!s.can_install(&other,"test123"));assert!(!s.can_install(&context("1.21.3"),"test123"));other.loader="forge";assert!(!s.can_install(&other,"test123"));s.invalidate(&other);assert!(s.rows.is_empty());}
 #[test]fn stale_network_response_is_discarded(){let c=context("1.21.4");let request=Request{context:c.clone(),query:"x".into(),offset:0};let (tx,rx)=mpsc::channel();let mut s=State::default();s.request=Some(request.clone());s.pending=Some((request,rx));let other=context("1.21.3");s.invalidate(&other);tx.send(Ok(vec![hit()])).unwrap();s.poll(&other,&egui::Context::default());assert!(s.rows.is_empty());assert!(s.pending.is_none());}
}

#[cfg(test)]pub(crate) fn populate_test(app:&mut App){
 let context=Context{dir:app.cfg.active(),mc:app.cfg.mc.clone(),loader:loader(app)};
 let state=&mut app.mod_catalog;
 state.request=Some(Request{context,query:"fixture".into(),offset:0});state.received=true;
 state.rows=(0..12).map(|i|ResultRow{hit:engine::ModSearchHit{project:format!("fixture{i}"),title:"A very long example mod title for a layout regression".into(),author:"Example developer with long name".into(),description:"An intentionally long synthetic test description for layout only. No actual network result.".repeat(3),downloads:123456,icon_url:None,icon_rgba:None},icon:None}).collect();
}

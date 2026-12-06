//! Explicit repair preview and confirmation; no changes during analysis.
use super::{App,egui,tr,mod_library,ui_shell};
use std::{path::PathBuf,sync::mpsc,time::Duration};
#[derive(Clone,Debug,PartialEq,Eq)]
struct Context{dir:PathBuf,mc:String,loader:&'static str}
#[derive(Default)]
pub struct State{pending:Option<(Context,mpsc::Receiver<Result<mod_library::RepairPlan,String>>)>,plan:Option<(Context,mod_library::RepairPlan)>,error:Option<String>}
pub fn show(app:&mut App,ui:&mut egui::Ui,ctx:&egui::Context){
 let current=Context{dir:app.cfg.active(),mc:app.cfg.mc.clone(),loader:if app.cfg.neo{"neoforge"}else if app.cfg.forge{"forge"}else if app.cfg.quilt{"quilt"}else if app.cfg.fabric{"fabric"}else{"vanilla"}};
 let idle=app.import_idle()&&app.mod_scan.is_none();
 let state=&mut app.repair;
 if state.plan.as_ref().is_some_and(|(c,_)|c!=&current){state.plan=None;state.error=None;}
 let finished=state.pending.as_ref().and_then(|(c,rx)|match rx.try_recv(){Ok(r)=>Some((c.clone(),r)),Err(mpsc::TryRecvError::Disconnected)=>Some((c.clone(),Err("Repair analysis interrupted".into()))),Err(mpsc::TryRecvError::Empty)=>None});
 if let Some((c,r))=finished{state.pending=None;if c==current{match r{Ok(p)=>{state.plan=Some((c,p));state.error=None;},Err(e)=>state.error=Some(e)}}}
 ui.horizontal_wrapped(|ui|{
  ui.label(egui::RichText::new("Smart Repair 2.0").strong().size(16.));
  if ui.add_enabled(idle&&state.pending.is_none(),egui::Button::new(tr("Analizuj przed naprawą"))).clicked(){
   state.plan=None;state.error=None;let(tx,rx)=mpsc::channel();state.pending=Some((current.clone(),rx));let c=current.clone();let ctx=ctx.clone();
   std::thread::spawn(move||{let r=mod_library::repair_plan(&c.dir,&c.mc,c.loader).map_err(|e|e.to_string());let _=tx.send(r);ctx.request_repaint();});
  }
 });
 if state.pending.is_some(){ui.horizontal(|ui|{ui.spinner();ui.label(tr("Smart Repair: analiza instancji…"));});ctx.request_repaint_after(Duration::from_millis(150));}
 if let Some(e)=&state.error{ui.colored_label(ui_shell::GOLD,e);}
 let mut apply=false;let mut cancel=false;
 if let Some((_,plan))=&state.plan{
  ui.label(egui::RichText::new(format!("{} · {}",tr("Plan naprawy"),plan.targets.len())).strong());
  if plan.targets.is_empty(){ui.label(tr("Brak jednoznacznych konfliktów do automatycznej naprawy."));}
  else{
   ui.label(tr("Bez zmian w plikach. Zatwierdzenie utworzy kopię i wyłączy wyłącznie wymienione pliki."));
   egui::ScrollArea::vertical().id_salt("repair-preview").max_height(160.).show(ui,|ui|{for target in &plan.targets{ui.add(egui::Label::new(format!("{} · {}",target.name,target.reason)).truncate()).on_hover_text(target.path.display().to_string());}});
  }
  ui.horizontal_wrapped(|ui|{
   apply=ui.add_enabled(idle&&!plan.targets.is_empty()&&super::mod_sets::owned_instance(&current.dir,&super::base()),egui::Button::new(tr("Zatwierdź naprawę"))).clicked();
   cancel=ui.button(tr("Anuluj")).clicked();
  });
 }
 if cancel{state.plan=None;}
 if apply{if let Some((c,plan))=state.plan.take(){if c==current&&idle{app.operation(ctx,tr("Naprawa wybranych plików…"),move||mod_library::apply_repair(&plan).map_err(|e|e.to_string()));}}}
 ui.separator();
}

#[cfg(test)]pub(crate) fn populate_test(app:&mut App){
 let current=Context{dir:app.cfg.active(),mc:app.cfg.mc.clone(),loader:if app.cfg.fabric{"fabric"}else{"vanilla"}};
 if let Ok(plan)=mod_library::repair_plan(&current.dir,&current.mc,current.loader){app.repair.plan=Some((current,plan));}
}

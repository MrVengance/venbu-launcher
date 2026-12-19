//! Dashboard, instance management and guided launcher import.
use super::{App,Config,base,egui,tr,ui_shell,import_discovery as discovery};
use std::{path::PathBuf,sync::mpsc,time::{Duration,Instant}};
use ui_shell::{GOLD,GREEN,MUTED};
use egui::{Color32,RichText};
#[derive(Default)]
pub struct State{
 pub page:usize,
 selected_launcher:Option<discovery::Launcher>,
 scan:Option<mpsc::Receiver<Result<discovery::Discovery,String>>>,
 result:Option<discovery::Discovery>,
 error:Option<String>,
 choice:usize,
 excluded_sources:std::collections::BTreeSet<usize>,
 pub(crate) selection:super::migration::ImportSelection,
 supplement_existing:bool,
}
impl State{
 pub(crate) fn import_label(&self,mc:&str)->String{format!("Venbu Launcher · {mc}")}
}
fn selected_sources(candidates:&[discovery::Candidate],primary:usize,excluded:&std::collections::BTreeSet<usize>)->Vec<PathBuf>{
 let Some(first)=candidates.get(primary)else{return vec![]};let mut sources=vec![first.source.clone()];
 for (i,candidate) in candidates.iter().enumerate(){if i!=primary&&!excluded.contains(&i)&&!sources.contains(&candidate.source){sources.push(candidate.source.clone());}}sources
}
impl App{
 pub(crate) fn poll_discovery(&mut self,ctx:&egui::Context){
  let ready=self.dashboard.scan.as_ref().and_then(|rx|match rx.try_recv(){
   Ok(r)=>Some(r),Err(mpsc::TryRecvError::Disconnected)=>Some(Err("Przerwano wyszukiwanie folderów.".into())),Err(_)=>None});
  if let Some(result)=ready{
   self.dashboard.scan=None;self.dashboard.choice=0;self.dashboard.excluded_sources.clear();
   match result{Ok(result)=>{self.dashboard.result=Some(result);self.dashboard.error=None;},Err(e)=>{self.dashboard.error=Some(e);self.dashboard.result=None;}}
  }
  if self.dashboard.scan.is_some(){ctx.request_repaint_after(Duration::from_millis(150));}

 }
 fn scan_launcher(&mut self,launcher:discovery::Launcher,ctx:&egui::Context){
  if self.dashboard.scan.is_some()||!self.import_idle(){return}
  let source=if launcher==discovery::Launcher::Custom{match rfd::FileDialog::new().set_title("Wybierz folder danych gry").pick_folder(){Some(p)=>Some(p),None=>return}}else{None};
  self.dashboard.selected_launcher=Some(launcher);self.dashboard.result=None;self.dashboard.error=None;self.dashboard.choice=0;self.dashboard.excluded_sources.clear();
  let(tx,rx)=mpsc::channel();self.dashboard.scan=Some(rx);let ctx=ctx.clone();
  std::thread::spawn(move||{let result=match source{Some(p)=>discovery::manual(p),None=>Ok(discovery::discover(launcher))};let _=tx.send(result);ctx.request_repaint();});
 }
 pub(crate) fn dashboard(&mut self,ui:&mut egui::Ui,ctx:&egui::Context){
  let loader=if self.cfg.neo{"NeoForge"}else if self.cfg.forge{"Forge"}else if self.cfg.quilt{"Quilt"}else if self.cfg.fabric{"Fabric"}else{"Vanilla"};
  let mapped=super::performance::core_supported(&self.cfg.mc,self.cfg.fabric);
  if self.dashboard.page==0{
   ui_shell::hero(ui,self,loader,mapped);
   let pl=self.cfg.language==super::i18n::Language::Pl;
   let active=self.sessions.active();
   let (total,available)=ui_shell::display_memory(ctx);
   let limit=super::performance::session_limit(total,available,self.cfg.ram,self.cfg.smart_ram,active);
   let cap=super::performance::plan(total,available,0,Some(limit),false).ram;
   let bg=if mapped&&!self.cfg.core.safe_mode&&matches!(self.cfg.background_fps,15|30|60){format!("{} FPS",self.cfg.background_fps)}else{String::from("—")};
   let cells=[(tr("Aktywne sesje"),format!("{active}")),(if pl{"Limit JVM"}else{"Heap limit"},format!("≤ {cap} GiB")),(if pl{"W tle"}else{"Background"},bg)];
   let accent=super::theme::accent(ctx);
   egui::Frame::new().fill(super::theme::blend(ui.visuals().window_fill,accent,0.045)).inner_margin(9).corner_radius(10).show(ui,|ui|{
    ui.columns(3,|cols|{
     for (column,(label,value)) in cols.iter_mut().zip(cells){
      column.add(egui::Label::new(RichText::new(label).size(12.).color(MUTED)).truncate()).on_hover_text(label);
      column.add(egui::Label::new(RichText::new(&value).size(17.).strong()).truncate()).on_hover_text(value);
     }
    });
   });
  }else{
   // Keep the full artwork on the overview; reserve vertical space for working pages.
   ui.horizontal(|ui|{
     ui.image((self.grass_art.id(),egui::vec2(36.,36.)));
     ui.vertical(|ui|{
      let title=format!("Minecraft {} · {loader}",self.cfg.mc);
      ui.add(egui::Label::new(RichText::new(&title).size(23.).strong()).truncate()).on_hover_text(title);
      let active=self.cfg.active();ui.add(egui::Label::new(RichText::new(self.cfg.label(&active)).size(13.).color(MUTED)).truncate()).on_hover_text(active.display().to_string());
     });
   });
  }
  ui.add_space(8.);
  ui_shell::subnav(ui,&mut self.dashboard.page,&[tr("Przegląd"),tr("Instancje"),tr("Wersje i konto"),tr("Import")]);
  ui.add_space(6.);
  match self.dashboard.page{
   1=>self.instances_page(ui),
   2=>self.version_account_page(ui,ctx),
   3=>self.import_layout(ui,ctx),
   _=>self.overview_page(ui,ctx)
  }
 }
 fn overview_page(&mut self,ui:&mut egui::Ui,ctx:&egui::Context){
  let active=self.cfg.active();
  ui.horizontal(|ui|{
   ui.label(RichText::new(tr("Profil gry")).size(19.).strong());
   if self.pending_update.is_some(){ui.colored_label(super::theme::accent(ctx),tr("Dostępna aktualizacja"));}
  });
  ui_shell::panel(ui,|ui|{
   ui.horizontal(|ui|{
    ui.image((self.grass_art.id(),egui::vec2(44.,44.)));
    ui.vertical(|ui|{ui.add(egui::Label::new(RichText::new(self.cfg.label(&active)).size(17.).strong()).truncate()).on_hover_text(active.display().to_string());ui.label(RichText::new(&self.cfg.mc).color(MUTED));});
   });
   ui.add_space(4.);
   let w=((ui.available_width()-ui.spacing().item_spacing.x)/2.).max(1.);
   ui.horizontal(|ui|{
    if ui_shell::button(ui,tr("Zmień instancję"),1,w,38.,false,true).clicked(){self.dashboard.page=1;}
    if ui_shell::button(ui,tr("Wersje i konto"),8,w,38.,false,true).clicked(){self.dashboard.page=2;}
   });
  });
  ui.add_space(14.);
  ui.label(RichText::new(tr("Szybkie akcje")).size(19.).strong());ui.add_space(3.);
  let available=ui.available_width();let columns=if available>=680.{4.}else if available>=350.{2.}else{1.};let w=((available-ui.spacing().item_spacing.x*(columns-1.))/columns).max(1.);
  ui.horizontal_wrapped(|ui|{
   if ui_shell::button(ui,tr("Import z launchera"),6,w,42.,false,self.import_idle()).clicked(){self.dashboard.page=3;}
   if ui_shell::button(ui,tr("Otwórz folder gry"),5,w,42.,false,true).clicked(){self.status=ui_shell::open_folder(&active).unwrap_or_else(|e|e);}
   if ui_shell::button(ui,tr("Sprawdź aktualizacje"),4,w,42.,false,self.update_idle()).clicked(){self.tab=4;self.check_updates(ctx);}
   if ui_shell::button(ui,tr("Przygotuj pliki gry"),usize::MAX,w,42.,false,self.import_idle()&&self.mod_scan.is_none()).clicked(){self.prepare_game_files();}
  });
 }

 fn instance_paths(&mut self)->Vec<PathBuf>{
  if self.folder_cache.as_ref().is_none_or(|(t,_)|t.elapsed()>=Duration::from_secs(3)){self.folder_cache=Some((Instant::now(),self.cfg.remembered()));}
  let mut paths=self.folder_cache.as_ref().map(|(_,p)|p.clone()).unwrap_or_default();
  let active=Config::folder_key(&self.cfg.active());paths.retain(|p|!Config::same_folder(p,&active));paths.insert(0,active);paths
 }
 fn instances_page(&mut self,ui:&mut egui::Ui){
  let active=self.cfg.active();let paths=self.instance_paths();let idle=self.import_idle();
  ui_shell::panel(ui,|ui|{
   ui.heading(tr("Instancje gry"));
   ui.label(RichText::new(tr("Wybierz instancję lub zarządzaj jej nazwą i folderem. Usuwanie z listy nie usuwa plików.")).color(MUTED).size(13.));
   ui.horizontal_wrapped(|ui|{
    if ui.add_enabled(idle,egui::Button::new(tr("Import z launchera"))).clicked(){self.dashboard.page=3;}
    if ui.add_enabled(idle,egui::Button::new(tr("Dodaj istniejący folder"))).clicked(){if let Some(p)=rfd::FileDialog::new().pick_folder(){self.cfg.set_active(p);self.reset_mods();self.save();}}
   });
   let per=((ui.available_height()-150.).max(68.)/68.).floor() as usize;
   let(first,end)=ui_shell::page_range(ui,&mut self.folder_page,paths.len(),per.clamp(1,5));
   for p in &paths[first..end]{
    let selected=Config::same_folder(p,&active);let exists=p.is_dir();
    egui::Frame::new().fill(if selected{super::theme::accent_surface(ui)}else{ui.visuals().window_fill}).stroke(egui::Stroke::new(1.,if selected{super::theme::accent(ui.ctx())}else{super::theme::border(ui)})).corner_radius(8).inner_margin(7).show(ui,|ui|{
     ui.horizontal(|ui|{
      ui.image((self.grass_art.id(),egui::vec2(34.,34.)));let label=self.cfg.label(p);let width=(ui.available_width()-330.).max(90.);
      if ui.add_enabled_ui(idle&&(exists||selected),|ui|ui.add_sized([width,30.],egui::Button::new(RichText::new(label).strong().color(if selected{super::theme::accent(ui.ctx())}else{ui.visuals().text_color()})).truncate().fill(Color32::TRANSPARENT))).inner.on_hover_text(p.display().to_string()).clicked(){if !selected{self.cfg.set_active(p.clone());self.reset_mods();self.save();}}
      ui.label(RichText::new(if selected{tr("AKTYWNA")}else if exists{tr("GOTOWA")}else{tr("BRAK FOLDERU")}).size(10.).strong().color(if selected{super::theme::accent(ui.ctx())}else if exists{GREEN}else{MUTED}));
      if ui.add_enabled(idle,egui::Button::new(tr("Nazwa")).small()).clicked(){self.folder_edit=Some((p.clone(),self.cfg.label(p)));self.folder_remove=None;}
      if ui.add_enabled(exists,egui::Button::new(tr("Folder")).small()).clicked(){self.status=ui_shell::open_folder(p).unwrap_or_else(|e|e);}
      if ui.add_enabled(idle,egui::Button::new(tr("Usuń")).small()).clicked(){self.folder_remove=Some(p.clone());self.folder_edit=None;}
     });
    });
   }
   if let Some((p,mut name))=self.folder_edit.take(){
    ui.horizontal(|ui|{ui.label(tr("Nazwa"));ui.add(egui::TextEdit::singleline(&mut name).desired_width(200.).char_limit(80));let mut keep=true;if ui.button(tr("Zapisz")).clicked(){match self.cfg.rename_folder(&p,&name){Ok(())=>{self.folder_cache=None;self.save();keep=false;},Err(e)=>self.status=e}}if ui.button(tr("Anuluj")).clicked(){keep=false;}if keep{self.folder_edit=Some((p,name));}});
   }
   if let Some(p)=self.folder_remove.clone(){ui.horizontal_wrapped(|ui|{ui.label(format!("{}: {}. {}",tr("Usuń wpis z listy"),self.cfg.label(&p),tr("Pliki pozostaną na dysku.")));if ui.button(tr("Potwierdź")).clicked(){self.cfg.forget_folder(&p);self.reset_mods();self.folder_remove=None;self.save();}if ui.button(tr("Anuluj")).clicked(){self.folder_remove=None;}});}
  });
 }
 fn import_layout(&mut self,ui:&mut egui::Ui,ctx:&egui::Context){
  egui::ScrollArea::vertical().id_salt("import-content").auto_shrink([false,false]).show(ui,|ui|self.import_page(ui,ctx));
 }

 fn import_page(&mut self,ui:&mut egui::Ui,ctx:&egui::Context){
  ui_shell::panel(ui,|ui|{
   ui.heading(tr("Import z launchera"));ui.label(RichText::new(tr("Przenieś mody, paczki, światy i ustawienia.")).size(13.).color(MUTED));
   let idle=self.import_idle()&&self.dashboard.scan.is_none();
   let loader=if self.cfg.neo{"neoforge"}else if self.cfg.forge{"forge"}else if self.cfg.quilt{"quilt"}else if self.cfg.fabric{"fabric"}else{"vanilla"};
   ui.add_enabled_ui(idle,|ui|super::modpack::menu(self,ui,ctx,loader));
   let step=if self.rx.is_some(){3}else if self.dashboard.scan.is_some(){2}else if self.dashboard.result.is_some(){3}else{1};
   let gap=ui.spacing().item_spacing.x;let w=(ui.available_width()-gap*2.)/3.;ui.horizontal(|ui|{for (i,label) in ["Wybierz launcher","Skanowanie","Wynik"].iter().enumerate(){let (rect,_)=ui.allocate_exact_size(egui::vec2(w,32.),egui::Sense::hover());let p=ui.painter_at(rect);p.circle_filled(egui::pos2(rect.left()+15.,rect.center().y),12.,if step==i+1{GOLD}else{Color32::from_rgb(50,52,55)});p.text(egui::pos2(rect.left()+15.,rect.center().y),egui::Align2::CENTER_CENTER,(i+1).to_string(),egui::FontId::proportional(13.),if step==i+1{Color32::BLACK}else{MUTED});p.text(egui::pos2(rect.left()+35.,rect.center().y),egui::Align2::LEFT_CENTER,tr(label),egui::FontId::proportional(13.),if step==i+1{GOLD}else{MUTED});}});
   ui.add_space(4.);let w=(ui.available_width()-gap*3.)/4.;
   for group in discovery::Launcher::ALL.chunks(4){ui.horizontal(|ui|{for &launcher in group{let selected=self.dashboard.selected_launcher==Some(launcher);let (rect,res)=ui.allocate_exact_size(egui::vec2(w,56.),if idle{egui::Sense::click()}else{egui::Sense::hover()});let p=ui.painter_at(rect);p.rect_filled(rect,9.,if selected{Color32::from_rgb(46,39,23)}else{Color32::from_rgb(31,32,35)});p.rect_stroke(rect,9.,egui::Stroke::new(if selected{1.8}else{1.},if selected{GOLD}else{Color32::from_rgb(57,59,64)}),egui::StrokeKind::Inside);ui_shell::draw_icon(&p,egui::pos2(rect.center().x,rect.top()+17.),if launcher==discovery::Launcher::Custom{5}else{1},if selected{GOLD}else{Color32::WHITE},20.);p.text(egui::pos2(rect.center().x,rect.bottom()-12.),egui::Align2::CENTER_CENTER,tr(launcher.label()),egui::FontId::proportional(13.),if selected{GOLD}else{Color32::WHITE});if res.clicked(){self.scan_launcher(launcher,ctx);}}});}
   ui.add_space(6.);
   if self.dashboard.scan.is_some(){
    ui.horizontal(|ui|{ui.spinner();ui.label(RichText::new(tr("Wyszukiwanie folderów gry…")).color(GOLD).strong());});
    ui.label(tr("Sprawdzamy typowe lokalizacje i lokalne dyski. Nie odczytujemy danych kont."));ui.label(RichText::new(tr("Skanowanie w toku · liczba plików nie jest jeszcze znana")).size(12.).color(MUTED));
   }else if self.rx.is_some(){ui.horizontal(|ui|{ui.spinner();ui.label(tr("Trwa kopiowanie wybranej instancji…"));});}
   else if let Some(error)=&self.dashboard.error{ui.colored_label(GOLD,error);}
   else if self.dashboard.result.is_none(){ui.label(RichText::new(tr("Wybierz launcher. Venbu sam wyszuka jego foldery.")).color(MUTED));}
   if let Some(result)=&self.dashboard.result{
    let count=result.candidates.len();let limited=result.limited;let candidates=result.candidates.clone();
    if count==0{ui.colored_label(GOLD,tr("Nie znaleziono danych tego launchera. Wybierz Własny folder."));}
    else{
     ui.horizontal(|ui|{ui.label(RichText::new(format!("{}: {count}",tr("Wykryte instancje"))).strong().color(GREEN));if limited{ui.label(RichText::new(tr("Ograniczony zakres skanowania")).size(11.).color(MUTED));}});
     self.dashboard.choice=self.dashboard.choice.min(count-1);
     if count<2{self.dashboard.excluded_sources.clear();}
     let merge=count>1;
     let choice_name=|i:usize|{let v=&candidates[i];format!("{} · {} JAR · {} paczek",v.source.file_name().unwrap_or_default().to_string_lossy(),v.mods,v.packs)};
     let combo_width=(ui.available_width()-12.).max(80.);
     if merge{ui.horizontal(|ui|{ui.label(RichText::new(tr("Instancja główna")).size(12.).color(MUTED));ui.add_enabled_ui(idle,|ui|{ui.menu_button(tr("Wybierz źródła"),|ui|{if ui.button(tr("Zaznacz wszystkie")).clicked(){self.dashboard.excluded_sources.clear();}egui::ScrollArea::vertical().max_height(240.).show(ui,|ui|{for i in 0..count{let primary=i==self.dashboard.choice;let mut selected=primary||!self.dashboard.excluded_sources.contains(&i);if ui.add_enabled(!primary,egui::Checkbox::new(&mut selected,choice_name(i))).on_hover_text(candidates[i].source.display().to_string()).changed(){if selected{self.dashboard.excluded_sources.remove(&i);}else{self.dashboard.excluded_sources.insert(i);}}}});});});});}
     ui.add_enabled_ui(idle,|ui|{
      egui::ComboBox::from_id_salt("import-candidate").width(combo_width).height(230.).selected_text(choice_name(self.dashboard.choice)).show_ui(ui,|ui|{
       for (i,candidate) in candidates.iter().enumerate(){if ui.selectable_label(self.dashboard.choice==i,choice_name(i)).on_hover_text(candidate.source.display().to_string()).clicked(){self.dashboard.choice=i;}}
      });
     });
     let chosen=candidates[self.dashboard.choice].clone();
     self.dashboard.excluded_sources.remove(&self.dashboard.choice);
     let sources=selected_sources(&candidates,self.dashboard.choice,&self.dashboard.excluded_sources);
     let selected_count=sources.len();
     ui.separator();
     let source_text=if merge{format!("{} · {}: {selected_count}/{count}",chosen.source.display(),tr("Źródła do scalenia"))}else{chosen.source.display().to_string()};
     ui.add(egui::Label::new(RichText::new(&source_text).size(12.).color(MUTED)).truncate()).on_hover_text(&source_text);
     let (mods,packs,worlds,settings)=(chosen.mods,chosen.packs,chosen.worlds,chosen.settings);
     ui.small(tr("Statystyki wybranej instancji"));
     let (rect,_)=ui.allocate_exact_size(egui::vec2(ui.available_width(),45.),egui::Sense::hover());let p=ui.painter_at(rect);
     p.rect_filled(rect,egui::CornerRadius::same(8),ui.visuals().window_fill);
     let w=rect.width()/4.;
     for(i,(label,value))in [("Mody",mods.to_string()),("Paczki",packs.to_string()),("Światy",worlds.to_string()),("Ustawienia",if settings{tr("Tak").into()}else{"—".into()})].into_iter().enumerate(){
      let x=rect.left()+w*(i as f32+0.5);if i>0{let a=rect.left()+w*i as f32;p.line_segment([egui::pos2(a,rect.top()+7.),egui::pos2(a,rect.bottom()-7.)],egui::Stroke::new(1.,super::theme::border(ui)));}
      p.text(egui::pos2(x,rect.top()+13.),egui::Align2::CENTER_CENTER,value,egui::FontId::proportional(19.),GOLD);
      p.text(egui::pos2(x,rect.bottom()-10.),egui::Align2::CENTER_CENTER,tr(label),egui::FontId::proportional(12.),MUTED);
     }
     ui.label(RichText::new(format!("Minecraft {} · {}",self.cfg.mc,tr("Zamknij poprzednią grę."))).size(12.).color(MUTED));
     ui.horizontal_wrapped(|ui|{
      ui.add_enabled_ui(idle,|ui|{ui.menu_button(tr("Zakres i podgląd"),|ui|{
       let sel=&mut self.dashboard.selection;ui.checkbox(&mut sel.mods,tr("Mody"));ui.checkbox(&mut sel.packs,tr("Paczki i shadery"));ui.checkbox(&mut sel.worlds,tr("Światy"));ui.checkbox(&mut sel.settings,tr("Konfiguracje i bindy"));ui.checkbox(&mut sel.servers,tr("Serwery"));ui.checkbox(&mut sel.other,tr("Pozostałe dane"));ui.label(tr("Pomiń konkretne pozycje (jedna na linię, kategoria/nazwa)"));ui.add(egui::TextEdit::multiline(&mut sel.exclusions).desired_rows(3).desired_width(230.).hint_text("mods/example.jar\nresourcepacks/Pack.zip\nsaves/World"));ui.checkbox(&mut self.dashboard.supplement_existing,tr("Uzupełnij aktywną instancję (bez nadpisywania)"));
       let has_selection=sel.any();
       if ui.add_enabled(has_selection,egui::Button::new(tr("Analizuj konflikty przed importem"))).clicked(){self.preview_import(vec![chosen.source.clone()],ctx);ui.close_menu();}
       if ui.add_enabled(has_selection&&(2..=64).contains(&selected_count),egui::Button::new(tr("Analizuj scalanie"))).clicked(){self.preview_import(sources.clone(),ctx);ui.close_menu();}
      });});
      if ui.button(tr("Zmień wersję")).clicked(){self.dashboard.page=2;}
     });
     let gap=ui.spacing().item_spacing.x;let width=(ui.available_width()-gap)/2.;
     ui.horizontal(|ui|{
      let ready=self.import_idle()&&self.dashboard.scan.is_none()&&self.dashboard.selection.any();
      if ui_shell::button(ui,tr("Importuj do Venbu"),6,width,44.,true,ready).clicked(){
       if self.dashboard.supplement_existing{self.supplement_import(vec![chosen.source.clone()],ctx);}else{self.begin_import(chosen.source.clone(),ctx);}
      }
      if ui_shell::button(ui,tr("Importuj jako jedność"),6,width,44.,true,ready&&self.import_idle()&&(2..=64).contains(&selected_count)).clicked(){
       let sources=sources.clone();
       if self.dashboard.supplement_existing{self.supplement_import(sources,ctx);}else{self.begin_merge_import(sources,ctx);}
      }
     });
     if self.dashboard.supplement_existing{ui.small(tr("Uzupełnij aktywną instancję (bez nadpisywania)"));}
    }
   }
  });
 }
}


#[cfg(test)]mod gui_tests{
 use super::*;
 #[test]fn primary_is_first_and_duplicates_are_not_merged(){let make=|name:&str|discovery::Candidate{source:PathBuf::from(name),mods:0,packs:0,worlds:0,settings:false};let candidates=[make("a"),make("b"),make("a"),make("c")];let excluded=std::collections::BTreeSet::from([1,3]);assert_eq!(selected_sources(&candidates,1,&excluded),vec![PathBuf::from("b"),PathBuf::from("a")]);assert_eq!(selected_sources(&candidates,0,&excluded),vec![PathBuf::from("a")]);assert!(selected_sources(&candidates,9,&excluded).is_empty());}
 #[test]fn render_every_main_page_at_supported_layout_sizes(){
  let dir=tempfile::tempdir().unwrap();
  let instance=dir.path().join("test-game");std::fs::create_dir_all(instance.join("mods")).unwrap();
  let ctx=egui::Context::default();super::super::configure_theme(&ctx,0);
  let mut cfg=Config::default();cfg.language=super::super::i18n::Language::Pl;cfg.instance=instance.clone();cfg.onboarding_done=true;cfg.fabric=true;cfg.quilt=false;cfg.forge=false;cfg.neo=false;cfg.mc="1.21.4".into();
  let mut app=super::super::create_app(&ctx,cfg,vec![],String::new(),None,None);
  app.folder_cache=Some((Instant::now(),vec![instance.clone(),dir.path().join("very-long-example-import-folder-name")]));
  app.dashboard.result=Some(discovery::Discovery{candidates:vec![discovery::Candidate{source:instance.clone(),mods:12,packs:2,worlds:1,settings:true},discovery::Candidate{source:dir.path().join("very-long-example-import-folder-name"),mods:2,packs:0,worlds:0,settings:false}],limited:false});
  app.dashboard.selected_launcher=Some(discovery::Launcher::Ogulniega);
  {
   use std::io::Write;
   for i in 0..24{
    let name=format!("example-extremely-long-mod-filename-{i}-fabric-minecraft-1.21.4.jar{}",if i%3==0{".disabled"}else{""});
    let mut z=zip::ZipWriter::new(std::fs::File::create(instance.join("mods").join(name)).unwrap());
    z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(&serde_json::to_vec(&serde_json::json!({"id":format!("example_long_mod_identifier_{i}"),"version":"1.0","depends":{"minecraft":"1.21.4"}})).unwrap()).unwrap();z.finish().unwrap();
   }
   let rows=super::super::mod_library::scan(&instance).unwrap();
   assert_eq!(rows.len(),24);
   app.mod_context=Some(instance.clone());app.mod_cache=Some((instance,Instant::now(),std::sync::Arc::new(rows)));
  }
  super::super::mod_catalog::populate_test(&mut app);
  super::super::performance_ui::populate_test(&mut app);
  super::super::repair_ui::populate_test(&mut app);
  for(width,height,theme,language)in [(1480.,900.,0,super::super::i18n::Language::Pl),(1580.,960.,1,super::super::i18n::Language::En),(1920.,1080.,2,super::super::i18n::Language::De),(2560.,1440.,3,super::super::i18n::Language::Pl),(1480.,900.,4,super::super::i18n::Language::Pl)]{
   app.cfg.theme=theme;app.cfg.language=language;app.cfg.reduce_motion=theme==4;app.cfg.theme_accent=[10,20,30];app.cfg.theme_background=[34,28,44];super::super::apply_config_theme(&ctx,&app.cfg);
   for(tab,sub,merge)in [(0,0,false),(0,1,false),(0,2,false),(0,3,false),(0,3,true),(1,0,false),(1,1,false),(2,0,false),(2,1,false),(2,2,false),(2,3,false),(3,0,false),(4,0,false)]{
    app.tab=tab;app.dashboard.page=sub;app.settings_page=sub;app.mod_page=0;app.mod_section=if tab==1{sub}else{0};app.dashboard.excluded_sources.clear();if merge{app.dashboard.excluded_sources.insert(1);}
    let input=egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(width,height))),..Default::default()};
    let output=ctx.run(input,|ctx|{
     super::super::i18n::set(app.cfg.language);
     ui_shell::navigation(&mut app,ctx);ui_shell::status(&mut app,ctx);ui_shell::sidebar(&mut app,ctx);
     egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(18)).show(ctx,|ui|{
      let limit=ui.max_rect();
      if matches!(tab,2|3|4)||(tab==0&&app.dashboard.page!=3){egui::ScrollArea::vertical().id_salt(("test-page",tab,sub)).auto_shrink([false,false]).show(ui,|ui|app.render_page(ui,ctx,false,Duration::from_secs(1)));}else{app.render_page(ui,ctx,false,Duration::from_secs(1));}
      let used=ui.min_rect();
      assert!(used.right()<=limit.right()+3.,"tab {tab} / {sub}: horizontal overflow at {width}x{height}: {:?} vs {:?}",used,limit);
      assert!(used.bottom()<=limit.bottom()+3.,"tab {tab} / {sub}: vertical overflow at {width}x{height}: {:?} vs {:?}",used,limit);
     });
    });
    assert!(!output.shapes.is_empty(),"tab {tab}/{sub}");
    assert!(ctx.style().visuals.dark_mode);assert_eq!(super::super::theme::motion(&ctx),!app.cfg.reduce_motion);
   }
  }
 }
}

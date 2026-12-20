#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod engine;
mod migration;
mod performance;
mod updater;
mod diagnostics;
mod instances;
mod benchmark;
mod settings;
mod distribution;
mod singleton;
mod sessions;
mod selftest;
mod branding;
mod mod_library;
mod mod_sets;
mod ui_shell;
mod i18n;
mod account_vault;
mod oauth_browser;
mod extras;
mod guardian;
mod import_discovery;
mod dashboard;
mod onboarding;
mod servers;
mod changelog;
mod portable_profile;
mod curseforge;
mod theme;
mod game_profile;
mod packs;
mod modpack;
mod notification;
mod share_mods;
mod sync_bundle;
mod hero_artwork;
mod mod_catalog;
mod repair_ui;
mod performance_ui;
use i18n::tr;
use eframe::egui;
use serde::{Serialize,Deserialize};
use std::{path::{Path,PathBuf},process::Command,sync::mpsc};
// OAuth public application identifier, never a client secret.
const DEFAULT_CLIENT_ID:&str="2f41395c-123b-40c7-bdac-893059b5b223";
#[derive(Serialize,Deserialize,Clone)]
#[serde(default)]
struct Config { reduce_motion:bool, theme:u8, theme_accent:[u8;3], theme_background:[u8;3], auto_update_mods:bool, last_seen_changelog:String, servers:Vec<servers::Server>, isolate_versions:bool, remember_accounts:bool, ui_zoom:f32, onboarding_done:bool, language:i18n::Language, selected_folder:Option<PathBuf>, instances:std::collections::BTreeMap<String,PathBuf>, known_folders:Vec<PathBuf>, folder_names:std::collections::BTreeMap<PathBuf,String>, forgotten_folders:Vec<PathBuf>, mc:String, fabric:bool, quilt:bool, forge:bool, neo:bool, ram:u32, smart_ram:bool,background_fps:u32,copy_disabled:bool,light_session:bool,warm_start:bool, zgc:bool, profile:usize, close:bool, reopen_after_game:bool, instance:PathBuf, command:PathBuf, client_id:String, auto_prepare_updates:bool, include_previews:bool, apply_profile_on_launch:bool, core:performance::CoreSettings }
impl Default for Config { fn default()->Self { Self{reduce_motion:false,theme:0,theme_accent:[255,195,22],theme_background:[17,18,20],auto_update_mods:false,last_seen_changelog:String::new(),servers:vec![],isolate_versions:false,remember_accounts:false,ui_zoom:1.0,onboarding_done:false,language:i18n::Language::default(),selected_folder:None,instances:Default::default(),known_folders:Vec::new(),folder_names:Default::default(),forgotten_folders:Vec::new(),mc:"1.21.4".into(),fabric:true,quilt:false,forge:false,neo:false,ram:4,smart_ram:true,background_fps:30,copy_disabled:false,light_session:false,warm_start:false,zgc:false,profile:0,close:true,reopen_after_game:true,instance:base().join("instance"),command:PathBuf::new(),client_id:DEFAULT_CLIENT_ID.into(),auto_prepare_updates:false,include_previews:false,apply_profile_on_launch:false,core:Default::default()} } }
impl Config {
 fn normalize(&mut self){self.theme=self.theme.min(4);self.ui_zoom=if self.ui_zoom.is_finite(){self.ui_zoom.clamp(0.85,1.3)}else{1.0};if self.client_id.trim().is_empty(){self.client_id=DEFAULT_CLIENT_ID.into();}self.ram=self.ram.clamp(2,16);self.profile=self.profile.min(3);self.apply_profile_on_launch=false;self.zgc=false;let recovery=self.core.safe_mode;let target=0;self.core=performance::CoreSettings::managed();self.core.safe_mode=recovery;self.core.target_fps=target;if [self.fabric,self.quilt,self.forge,self.neo].into_iter().filter(|v|*v).count()>1{self.fabric=false;self.quilt=false;self.forge=false;self.neo=false;}if self.mc.is_empty()||self.mc=="."||self.mc==".."||self.mc.len()>80||!self.mc.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'|b'+')){self.mc="1.21.4".into();}}
 fn key(&self)->String {format!("{}-{}",if self.neo{"neoforge"}else if self.forge{"forge"}else if self.quilt{"quilt"}else if self.fabric{"fabric"}else{"vanilla"},self.mc.replace(|c:char|!c.is_ascii_alphanumeric()&&c!='.'&&c!='-',"_"))}
 fn active(&self)->PathBuf {if !self.isolate_versions{if let Some(p)=&self.selected_folder{return p.clone()}}self.instances.get(&self.key()).cloned().unwrap_or_else(||if self.mc=="1.21.4"&&self.fabric{self.instance.clone()}else{base().join("instances").join(self.key())})}
 fn folder_key(p:&Path)->PathBuf {p.canonicalize().unwrap_or_else(|_|p.to_path_buf())}
 fn same_folder(a:&Path,b:&Path)->bool {a==b||Self::folder_key(a)==Self::folder_key(b)}
 fn label(&self,p:&Path)->String {
  let name=self.folder_names.get(p).cloned().unwrap_or_else(||p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned());
  if name.eq_ignore_ascii_case("Ogulniega Minecraft"){return "Venbu Launcher".into()}
  if let Some(suffix)=name.strip_prefix("Ogulniega · "){return format!("Venbu Launcher · {suffix}")}
  name
 }
 fn remember_path(&mut self,p:PathBuf){
  if !self.known_folders.iter().any(|q|Self::same_folder(q,&p)){self.known_folders.push(p);}
 }
 fn set_active(&mut self,p:PathBuf){
  let p=Self::folder_key(&p);
  let key=self.key();
  if let Some(old)=self.instances.get(&key).cloned(){self.remember_path(Self::folder_key(&old));}
  self.forgotten_folders.retain(|q|!Self::same_folder(q,&p));
  self.remember_path(p.clone());
  self.instances.insert(key,p.clone());self.selected_folder=if self.isolate_versions{None}else{Some(p)};
 }
 fn select_default(&mut self){
  if let Some(p)=self.selected_folder.take(){self.remember_path(Self::folder_key(&p));}
  let key=self.key();
  if let Some(p)=self.instances.remove(&key){self.remember_path(Self::folder_key(&p));}
 }
 fn rename_folder(&mut self,p:&Path,name:&str)->Result<(),String>{
  let name=name.trim();
  if name.is_empty()||name.chars().count()>80||name.chars().any(char::is_control){return Err("Nazwa musi mieć od 1 do 80 znaków bez znaków sterujących.".into())}
  let p=Self::folder_key(p);
  self.folder_names.retain(|q,_|!Self::same_folder(q,&p));
  self.folder_names.insert(p,name.to_owned());Ok(())
 }
 fn forget_folder(&mut self,p:&Path){
  let p=Self::folder_key(p);
  self.instances.retain(|_,q|!Self::same_folder(q,&p));
  self.known_folders.retain(|q|!Self::same_folder(q,&p));
  self.folder_names.retain(|q,_|!Self::same_folder(q,&p));
  if self.selected_folder.as_ref().is_some_and(|q|Self::same_folder(q,&p)){self.selected_folder=None;}
  if !self.forgotten_folders.iter().any(|q|Self::same_folder(q,&p)){self.forgotten_folders.push(p);}
 }
 fn remembered_at(&self,imports:&Path)->Vec<PathBuf>{
  let mut paths=self.instances.values().cloned().collect::<Vec<_>>();
  paths.extend(self.known_folders.iter().cloned());paths.extend(self.selected_folder.iter().cloned());
  paths.extend(migration::previous_imports(imports));
  let hidden=self.forgotten_folders.iter().map(|p|Self::folder_key(p)).collect::<std::collections::HashSet<_>>();
  let mut seen=std::collections::HashSet::new();
  let mut rows=paths.into_iter().map(|p|Self::folder_key(&p)).filter(|p|!hidden.contains(p)&&seen.insert(p.clone())).map(|p|(self.label(&p).to_lowercase(),p)).collect::<Vec<_>>();
  rows.sort();rows.into_iter().map(|(_,p)|p).collect()
 }
 fn remembered(&self)->Vec<PathBuf>{self.remembered_at(&base().join("imports"))}
}
fn base()->PathBuf { std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Venbu") }
enum Event { GameStarted(Result<(String,mpsc::Receiver<guardian::GameExit>,LaunchMeasurement),String>,PathBuf), UpdateCommitted(Result<String,String>), Status(String), Browser(engine::BrowserLogin), Login(engine::Account), Refreshed(String,Result<engine::Account,engine::RefreshFailure>), Done(Result<String,String>,bool), Installed(Result<PathBuf,String>), Restart(Result<updater::Update,String>) }
struct App { onboarding: onboarding::Wizard, notifications:notification::History, custom_hero:Option<egui::TextureHandle>, changelog_open:bool,changelog_all:bool,dashboard:dashboard::State, import_result:Option<Result<String,String>>, sessions:sessions::Group, prepared_packs:Option<mpsc::Receiver<instances::PackStage>>,prepared_nested:Option<mpsc::Receiver<instances::NestedStage>>, settings_page:usize, folder_page:usize, sets_page:usize, status_page:usize, install_anchor:Option<Result<updater::InstallAnchor,String>>, update_ack:Option<(String,std::time::Instant)>, accounts:Vec<engine::Account>, login_cancel:Option<std::sync::Arc<std::sync::atomic::AtomicBool>>, login_browser:Option<engine::BrowserLogin>, next_refresh:std::time::Instant, mod_view:Option<std::sync::Arc<mod_library::LibraryView>>, mod_context:Option<PathBuf>, folder_cache:Option<(std::time::Instant,Vec<PathBuf>)>, folder_edit:Option<(PathBuf,String)>, folder_remove:Option<PathBuf>, settings_error:Option<String>, status_open:bool, foreign_repair:Option<PathBuf>, launch_diagnostic:Option<PathBuf>, mod_error:Option<String>, mod_sets:Vec<PathBuf>, overlaps:Vec<String>, mod_search:String, mod_page:usize, mod_section:usize, mod_filter:usize, mod_catalog:mod_catalog::State, repair:repair_ui::State, performance_view:performance_ui::State, sync_bundle:sync_bundle::State, mod_scan:Option<(PathBuf,mpsc::Receiver<Result<Option<(std::sync::Arc<Vec<mod_library::ModFile>>,Vec<PathBuf>,Vec<String>,std::sync::Arc<mod_library::LibraryView>)>,String>>)>, mod_cache:Option<(PathBuf,std::time::Instant,std::sync::Arc<Vec<mod_library::ModFile>>)>, logo:egui::TextureHandle, hero_art:egui::TextureHandle, grass_art:egui::TextureHandle, versions:Vec<(String,String)>, catalog_rx:Option<mpsc::Receiver<Result<Vec<(String,String)>,String>>>, version_query:String, snapshots:bool, account:Option<engine::Account>, launch_clock:Option<std::time::Instant>,launch_history:std::collections::VecDeque<LaunchMeasurement>,work:Option<mpsc::Receiver<Event>>, cfg:Config, tab:usize, status:String, pending_update:Option<updater::Update>, installed_update:Option<PathBuf>, update_check_rx:Option<mpsc::Receiver<Result<Option<updater::Update>,String>>>, update_notice:String, update_auto_pending:bool, update_busy:bool, rx:Option<mpsc::Receiver<Result<migration::ImportOutcome,String>>>, import_name:Option<String> }
impl App {
 fn session_idle(&self)->bool{!self.sessions.preparing()&&self.update_ack.is_none()&&!self.update_busy&&self.work.is_none()&&self.rx.is_none()}
 fn import_idle(&self)->bool{self.sessions.active()==0&&self.session_idle()}
 fn prepare_game_files(&mut self){if !self.import_idle()||self.mod_scan.is_some(){return}let mut cfg=self.cfg.clone();cfg.instance=cfg.active();let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Sprawdzanie integralności…".into();std::thread::spawn(move||{let mut stage=String::new();let r=engine::launch(&base().join("runtime"),&cfg.instance,cfg.ram,cfg.smart_ram,cfg.zgc,cfg.profile,false,cfg.core,None,&cfg.mc,cfg.fabric,cfg.quilt,cfg.forge,cfg.neo,|s|{stage=s.to_owned();let _=tx.send(Event::Status(stage.clone()));}).map(|_|"Weryfikacja plików zakończona (bez uruchamiania gry)".into()).map_err(|e|format!("{stage}: {e}"));let _=tx.send(Event::Done(r,false));});}
 fn operation(&mut self,ctx:&egui::Context,status:&str,job:impl FnOnce()->Result<String,String>+Send+'static){
  if !self.import_idle(){return}
  let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status=status.into();self.status_open=true;self.status_page=0;
  let ctx=ctx.clone();std::thread::spawn(move||{let _=tx.send(Event::Done(job(),false));ctx.request_repaint();});
 }
 fn supplement_import(&mut self,sources:Vec<PathBuf>,ctx:&egui::Context){
  if !self.import_idle(){return}
  let selection=self.dashboard.selection.clone();let mc=self.cfg.mc.clone();let dir=self.cfg.active();
  let loader=if self.cfg.neo{"neoforge"}else if self.cfg.forge{"forge"}else if self.cfg.quilt{"quilt"}else if self.cfg.fabric{"fabric"}else{"vanilla"};
  self.operation(ctx,"Uzupełnianie aktywnej instancji…",move||migration::supplement(&sources,&dir,&base(),&mc,loader,&selection));
 }
 fn preview_import(&mut self,sources:Vec<PathBuf>,ctx:&egui::Context){
  if !self.import_idle(){return}
  let selection=self.dashboard.selection.clone();let mc=self.cfg.mc.clone();
  let loader=if self.cfg.neo{"neoforge"}else if self.cfg.forge{"forge"}else if self.cfg.quilt{"quilt"}else if self.cfg.fabric{"fabric"}else{"vanilla"};
  let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Analizowanie źródeł importu…".into();self.status_open=true;let ctx=ctx.clone();
  std::thread::spawn(move||{let _=tx.send(Event::Done(migration::preview(&sources,&mc,loader,&selection),false));ctx.request_repaint();});
 }
 fn begin_import(&mut self,src:PathBuf,ctx:&egui::Context){
  if !self.import_idle(){return}
  // A passive read-only mod scan must not prevent starting a fresh import.
  self.reset_mods();self.import_result=None;
  let dst=base().join("imports");let mc=self.cfg.mc.clone();let(tx,rx)=mpsc::channel();self.rx=Some(rx);self.import_name=Some(self.dashboard.import_label(&mc));
  self.status=format!("Importowanie danych gry z {}…",src.display());
  let selection=self.dashboard.selection.clone();let worker_ctx=ctx.clone();std::thread::spawn(move||{
   let result=migration::import_selected(&src,&dst,&mc,&selection);
   let _=tx.send(result);worker_ctx.request_repaint();
  });
  ctx.request_repaint();
 }

 fn begin_merge_import(&mut self,sources:Vec<PathBuf>,ctx:&egui::Context){
  if !self.import_idle()||sources.len()<2{return}
  self.reset_mods();self.import_result=None;
  let dst=base().join("imports");let mc=self.cfg.mc.clone();let loader=if self.cfg.neo{"neoforge"}else if self.cfg.forge{"forge"}else if self.cfg.quilt{"quilt"}else if self.cfg.fabric{"fabric"}else{"vanilla"};
  let(tx,rx)=mpsc::channel();self.rx=Some(rx);self.import_name=Some(format!("{} · Merge ({})",self.dashboard.import_label(&mc),sources.len()));
  self.status=format!("Scalanie {} instancji w jedną…",sources.len());
  let selection=self.dashboard.selection.clone();let worker_ctx=ctx.clone();std::thread::spawn(move||{
   let result=migration::merge_selected(&sources,&dst,&mc,loader,&selection);
   let _=tx.send(result);worker_ctx.request_repaint();
  });
  ctx.request_repaint();
 }
 fn can_play(&self)->bool{self.session_idle()&&self.mod_scan.is_none()&&self.account.as_ref().is_some_and(|a|!a.expired())}
 fn play(&mut self){self.play_server(None);}
 fn play_server(&mut self,server:Option<String>){
  if !self.can_play(){return}
  self.foreign_repair=None;self.launch_diagnostic=None;self.save();if self.settings_error.is_some(){return}
  let mut cfg=self.cfg.clone();cfg.instance=cfg.active();let a=self.account.clone().unwrap();let active_sessions=self.sessions.active();let parallel=self.sessions.begin();
  let original=cfg.instance.clone();
  let prepared=self.prepared_packs.take();
  let prev_nested=self.prepared_nested.take();
  let (nested_tx,nested_rx)=mpsc::channel();
  if cfg.fabric&&!cfg.core.safe_mode{self.prepared_nested=Some(nested_rx);}
  let (pack_tx,pack_rx)=mpsc::channel();
  if !cfg.light_session&&!cfg.core.safe_mode{self.prepared_packs=Some(pack_rx);}
  self.launch_clock=Some(std::time::Instant::now());
  let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Pobieranie i weryfikacja plików gry…".into();
  std::thread::spawn(move||{
   let started=std::time::Instant::now();let mut stage=String::from("Przygotowanie");
   let mut phase="Przygotowanie";let mut phase_start=started;let mut timings=Vec::new();let mut last_progress=started;
   let mut updated_receipts=Vec::new();
   if parallel{
    let _=tx.send(Event::Status("Przygotowywanie osobnej sesji Minecraft…".into()));
    match instances::clone_prepared(&cfg.instance,&base().join("sessions"),cfg.copy_disabled,cfg.light_session,prepared,|label|{
     let now=std::time::Instant::now();timings.push((label,now.duration_since(phase_start)));phase_start=now;
    }){
     Ok(dir)=>{timings.push(("GRAJ+ · finalizacja sesji",phase_start.elapsed()));phase_start=std::time::Instant::now();cfg.instance=dir;cfg.auto_update_mods=false;cfg.apply_profile_on_launch=false;},
     Err(e)=>{let _=tx.send(Event::GameStarted(Err(format!("Nie udało się przygotować dodatkowej sesji: {e}")),cfg.instance.clone()));return;}
    }
   }
   let loader=if cfg.neo{"neoforge"}else if cfg.forge{"forge"}else if cfg.quilt{"quilt"}else if cfg.fabric{"fabric"}else{"vanilla"};
   if !cfg.core.safe_mode&&cfg.instance.is_dir(){match instances::apply_pending_mods(&cfg.instance,&cfg.mc,loader){Ok(n) if n>0=>{let _=tx.send(Event::Status(format!("Applied {n} queued mod changes")));},Ok(_)=>{},Err(e)=>{let _=tx.send(Event::GameStarted(Err(format!("Pending mod changes: {e}. Tools → cancel pending mod changes.")),cfg.instance.clone()));return;}}}
   if cfg.auto_update_mods&&!cfg.core.safe_mode&&(cfg.fabric||cfg.quilt||cfg.forge||cfg.neo)&&cfg.instance.is_dir()&&mod_sets::owned_instance(&cfg.instance,&base()){
    let loader=if cfg.neo{"neoforge"}else if cfg.forge{"forge"}else if cfg.quilt{"quilt"}else{"fabric"};
    timings.push((phase,phase_start.elapsed()));phase="Aktualizacje modów";phase_start=std::time::Instant::now();
    let _=tx.send(Event::Status("Auto Mod Update: checking compatible ordinary mods…".into()));
    match engine::update_ordinary_mods_recorded(&cfg.instance,&cfg.mc,loader,&mut updated_receipts){
     Ok(message)=>{let _=tx.send(Event::Status(message));}
     Err(e)=>{let reverted=engine::rollback_recent_updates(&cfg.instance,&cfg.mc,loader,&updated_receipts);let _=tx.send(Event::GameStarted(Err(format!("Auto Mod Update stopped: {e}. {reverted}\nYou can disable automatic updates in Mod tools and retry.")),cfg.instance.clone()));return;}
    }
   }
   let mut milestones=Vec::new();
   let nested=if parallel&&cfg.fabric&&!cfg.core.safe_mode{prev_nested.and_then(|rx|rx.try_recv().ok())}else{None};
   let mut nested_count=None;
   let result=engine::launch_with_server(&base().join("runtime"),&cfg.instance,cfg.ram,cfg.smart_ram,cfg.zgc,cfg.profile,cfg.apply_profile_on_launch,cfg.core,Some(&a),&cfg.mc,cfg.fabric,cfg.quilt,cfg.forge,cfg.neo,active_sessions,cfg.background_fps,server.as_deref(),parallel.then_some(original.as_path()),nested,|s|{
    if let Some(n)=s.strip_prefix("VENBU_NESTED ").and_then(|v|v.parse::<usize>().ok()){
     nested_count=Some(n);phase="GRAJ+ · gotowe biblioteki modów";return
    }
    if let Some(i)=s.strip_prefix("VENBU_MARK ").and_then(|v|v.parse::<usize>().ok()){
     if i<engine::GAME_MARKERS.len(){milestones.push((i,phase_start.elapsed()));}
     return
    }
    if s.starts_with("Ponowny start z wyłączonymi optymalizacjami"){milestones.clear();}
    // Only fixed stage names are recorded; no account or raw log values.
    let next=match s{
     "Sprawdzanie konta Minecraft"=>Some("Konto Minecraft"),
     "Katalog wersji i metadane"=>Some("Katalog i metadane"),
     "Odświeżanie paczki FPS z Modrinth"=>Some("FPS Pack · aktualizacja"),
     "Sprawdzanie Java"=>Some("Java"),
     "Przygotowanie modloadera"=>Some("Modloader"),
     "Sprawdzanie zgodności modów"=>Some("Zgodność modów"),
     "Automatyczna weryfikacja Venbu FPS Pack (Modrinth, sumy SHA-1)"=>Some("FPS Pack"),
     "Fast Launch: równoległa weryfikacja bibliotek"=>Some("Biblioteki, JAR i indeks zasobów"),
     "Weryfikacja bibliotek natywnych"=>Some("Biblioteki natywne"),
     "Weryfikacja pliku gry"=>Some("JAR gry"),
     "Weryfikacja i pobieranie zasobów"=>Some("Zasoby"),
     "Przygotowanie instancji i ustawień"=>Some("Instancja"),
     "Weryfikacja obowiązkowego Venbu Core"=>Some("Venbu Core"),
     "GRAJ+ · sprawdzanie klienta Fabric"=>Some("GRAJ+ · sprawdzanie klienta Fabric"),
     "GRAJ+ · klient Fabric z potwierdzonej sesji"=>{phase="GRAJ+ · gotowy klient Fabric";Some("GRAJ+ · weryfikacja bibliotek modów")},
     "Uruchamianie procesu Minecraft"=>Some("Uruchomienie JVM"),
     "Sprawdzanie startu procesu gry"=>Some("Okno Minecraft"),
     "Ponowny start z wyłączonymi optymalizacjami Core (jedna próba)"=>Some("Tryb odzyskiwania"),
     _=>None,
    };
    if let Some(next)=next{if next!=phase{timings.push((phase,phase_start.elapsed()));phase=next;phase_start=std::time::Instant::now();}}
    stage=s.to_owned();if !s.starts_with("VENBU_ASSETS ")||s.strip_prefix("VENBU_ASSETS ").and_then(|v|v.split_once('/')).is_some_and(|(done,total)|done==total)||last_progress.elapsed()>=std::time::Duration::from_millis(100){let _=tx.send(Event::Status(stage.clone()));last_progress=std::time::Instant::now();}
   });
   timings.push((phase,phase_start.elapsed()));
   let total=started.elapsed();
   let slowest=timings.iter().max_by_key(|(_,d)|*d).map(|(label,time)|format!("{label} {:.1} s",time.as_secs_f64())).unwrap_or_default();
   let mut details=format!("\n\nFAST LAUNCH · {:.2} s\n",total.as_secs_f64());
   for (name,elapsed) in &timings{details.push_str(&format!("{name}: {:.2} s\n",elapsed.as_secs_f64()));}
   if let Some(n)=nested_count{details.push_str(&format!("Fabric · processedMods: {n} JAR\n"));}
   let r=result.map_err(|e|{let reverted=if updated_receipts.is_empty()||!(stage.starts_with("Sprawdzanie zgodności modów")||stage.starts_with("Sprawdzanie startu procesu gry")||stage.starts_with("Oczekiwanie na okno Minecraft")||stage.starts_with("Krytyczna awaria wątku gry")||stage.starts_with("Ponowny start z wyłączonymi optymalizacjami")){String::new()}else{engine::rollback_recent_updates(&cfg.instance,&cfg.mc,loader,&updated_receipts)};format!("{stage}: {e}{details}\n{reverted}")}).and_then(|watch|watch.map(|rx|{let message=if stage.contains("nie potwierdzono responsywnego okna"){format!("{}\n{details}",pending_window_report(&milestones,cfg.language==i18n::Language::Pl))}else{format!("Uruchomiono proces gry · {:.1} s · {slowest}{details}",total.as_secs_f64())};(message,rx,LaunchMeasurement{parallel,mc:cfg.mc.clone(),total,stages:timings,milestones,confirmed:!stage.contains("nie potwierdzono responsywnego okna")})}).ok_or_else(||"Nie otrzymano potwierdzenia procesu Minecraft".to_owned()));
   let confirmed=r.as_ref().is_ok_and(|(_,_,m)|m.confirmed);let warm=confirmed&&!cfg.light_session&&!cfg.core.safe_mode;
   let _=tx.send(Event::GameStarted(r,cfg.instance.clone()));
   if cfg.fabric&&!cfg.core.safe_mode&&confirmed{
    let source=original.clone();let version=cfg.mc.clone();
    let _=std::thread::Builder::new().name("venbu-mod-prep".into()).spawn(move||{
     if let Some(batch)=instances::NestedStage::prepare(&source,&base(),&version){let _=nested_tx.send(batch);}
    });
   }
   if warm{
    if let Some(packs)=instances::prepare_packs(&original,&base()){let _=pack_tx.send(packs);}
   }
  });
 }

 fn repair_foreign_integration(&mut self,dir:PathBuf,ctx:&egui::Context){
  if !self.import_idle(){return}
  // The target is the captured launch folder, not a path parsed from an error.
  // An explicit button press authorizes this reversible rename.
  if !Config::same_folder(&self.cfg.active(),&dir){self.status="Instancja została zmieniona. Uruchom ją ponownie, aby sprawdzić właściwy folder.".into();self.foreign_repair=None;return}
  self.reset_mods();self.foreign_repair=None;
  let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Wyłączanie wykrytych modów poprzedniego launchera…".into();
  let ctx=ctx.clone();std::thread::spawn(move||{
   let result=(||->Result<String,String>{
    guardian::ensure_game_stopped(&dir).map_err(|e|e.to_string())?;
    let disabled=mod_library::disable_foreign_launcher(&dir).map_err(|e|e.to_string())?;
    if disabled.is_empty(){Ok("Nie ma już aktywnych modów poprzedniego launchera. Kliknij GRAJ.".into())}
    else{Ok(format!("Wyłączono {} modów (pliki zachowano):\n{}\nKliknij GRAJ ponownie.",disabled.len(),disabled.join("\n")))}
   })();let _=tx.send(Event::Done(result,false));ctx.request_repaint();
  });
 }

 fn diagnose_failed_launch(&mut self,dir:PathBuf,ctx:&egui::Context){
  if !self.import_idle(){return}
  let mc=self.cfg.mc.clone();let loader=if self.cfg.neo{"neoforge"}else if self.cfg.forge{"forge"}else if self.cfg.quilt{"quilt"}else if self.cfg.fabric{"fabric"}else{"vanilla"};
  if !Config::same_folder(&self.cfg.active(),&dir){self.status="Instancja została zmieniona. Ponownie wybierz instancję, której dotyczył błąd.".into();return}
  let previous=original_launch_error(&self.status);
  let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Smart Repair: analiza instancji…".into();self.status_page=0;self.status_open=true;let ctx=ctx.clone();
  std::thread::spawn(move||{
   let mods=mod_library::dependency_report(&dir,&mc,loader).unwrap_or_else(|e|format!("Nie udało się odczytać modów: {e}"));
   let log=diagnostics::inspect(&dir).unwrap_or_else(|e|e);
   let message=format!("SMART REPAIR\nMinecraft: {mc} · {loader}\nInstancja: {}\n\nPIERWOTNY BŁĄD\n{previous}\n\nANALIZA MODÓW\n{mods}\n\nOSTATNI LOG (może dotyczyć wcześniejszego uruchomienia)\n{log}\n\nNie zmieniono żadnych plików.",dir.display());
   let _=tx.send(Event::Done(Ok(message),false));ctx.request_repaint();
  });
 }
 fn refresh_catalog(&mut self){if self.catalog_rx.is_some(){return}let(tx,rx)=mpsc::channel();self.catalog_rx=Some(rx);std::thread::spawn(move||{let _=tx.send(engine::versions().map_err(|e|e.to_string()));});}fn update_idle(&self)->bool{self.sessions.active()==0&&self.update_ack.is_none()&&!self.update_busy&&self.work.is_none()&&self.rx.is_none()&&self.mod_scan.is_none()&&self.update_check_rx.is_none()}
 fn prepare_update(&mut self,version:updater::Update){
  if !self.update_idle(){return}
  let(tx,rx)=mpsc::channel();self.work=Some(rx);self.update_busy=true;self.update_auto_pending=false;self.status="Pobieranie i przygotowywanie aktualizacji…".into();
  std::thread::spawn(move||{let r=updater::install_side_by_side(&version,&base().join("updates"),&base().join("launcher-versions")).map_err(|e|e.to_string());let _=tx.send(Event::Installed(r));});
 }
 fn apply_update(&mut self,version:updater::Update){
  if !self.update_idle(){return}
  let prepared=self.installed_update.is_some();
  let(tx,rx)=mpsc::channel();self.work=Some(rx);self.update_busy=true;self.update_auto_pending=false;self.status="Pobieranie, weryfikacja i uruchamianie aktualizacji…".into();
  std::thread::spawn(move||{
   let downloads=base().join("updates");let versions=base().join("launcher-versions");
   let result=(||->Result<updater::Update,String>{if !prepared{updater::install_side_by_side(&version,&downloads,&versions).map_err(|e|e.to_string())?;}let path=updater::reverify_prepared(&version,&downloads,&versions).map_err(|e|e.to_string())?;updater::self_test_prepared(&path).map_err(|e|e.to_string())?;updater::reverify_prepared(&version,&downloads,&versions).map_err(|e|e.to_string())?;Ok(version)})();
   let _=tx.send(Event::Restart(result));
  });
 }
 fn check_updates(&mut self,ctx:&egui::Context){
  if distribution::store_managed(){self.update_notice="Aktualizacje tej instalacji obsługuje Microsoft Store.".into();return}
  if self.update_check_rx.is_some()||self.update_busy{return}
  let(tx,rx)=mpsc::channel();self.update_check_rx=Some(rx);self.update_notice="Sprawdzanie aktualizacji Venbu…".into();let ctx=ctx.clone();let previews=self.cfg.include_previews;
  std::thread::spawn(move||{let _=tx.send(updater::check_channel(previews).map_err(|e|e.to_string()));ctx.request_repaint();});
 }
 fn poll_updates(&mut self,ctx:&egui::Context){
  let result=self.update_check_rx.as_ref().and_then(|rx|match rx.try_recv(){Ok(r)=>Some(r),Err(mpsc::TryRecvError::Disconnected)=>Some(Err("Przerwano sprawdzanie aktualizacji".into())),Err(_)=>None});
  if let Some(result)=result{
   self.update_check_rx=None;
   match result{
    Ok(Some(version))=>{
     if self.pending_update.as_ref()!=Some(&version){self.installed_update=None;}
     self.update_notice=format!("Dostępna aktualizacja {}",version.tag);
     self.pending_update=Some(version);
     self.update_auto_pending=self.cfg.auto_prepare_updates&&self.installed_update.is_none();
    },
    Ok(None)=>{self.pending_update=None;self.installed_update=None;self.update_auto_pending=false;self.update_notice="Brak nowszego wydania Venbu.".into();},
    Err(e)=>{self.update_notice=e;self.update_auto_pending=false;}
   }
  }
  if self.update_auto_pending&&self.cfg.auto_prepare_updates&&self.update_idle(){if let Some(version)=self.pending_update.clone(){self.prepare_update(version);}else{self.update_auto_pending=false;}}
  if self.update_check_rx.is_some(){ctx.request_repaint_after(std::time::Duration::from_secs(1));}
 }
 fn update_banner(&mut self,ctx:&egui::Context){
  let Some(version)=self.pending_update.clone()else{return};
  if distribution::store_managed(){return}
  egui::TopBottomPanel::top("update_banner").frame(egui::Frame::new().fill(egui::Color32::from_rgb(35,30,15)).inner_margin(12)).show(ctx,|ui|{
   ui.horizontal_wrapped(|ui|{
    ui.label(egui::RichText::new(format!("{}: Venbu {}",tr("Dostępna aktualizacja"),version.tag)).strong().color(ui_shell::GOLD));
    if self.update_busy{ui.spinner();ui.label(tr("Aktualizowanie…"));}
    else if ui.add_enabled(self.update_idle(),egui::Button::new(egui::RichText::new(if self.installed_update.is_some(){tr("Uruchom nową wersję")}else{tr("Zaktualizuj i uruchom ponownie")}).strong().color(egui::Color32::from_rgb(14,14,12))).fill(ui_shell::GOLD)).clicked(){self.apply_update(version);}
    if ui.small_button(tr("Szczegóły")).clicked(){self.tab=4;}
   });
  });
 }

    fn save(&mut self) {
        self.settings_error = settings::save(&base(), &self.cfg)
            .err()
            .map(|error| format!("Nie udało się zapisać ustawień. {error}"));
    }
}
impl eframe::App for App {fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){self.sessions.apply_visibility(ctx);let focused=ctx.input(|i|i.viewport().focused.unwrap_or(true));let poll=performance::poll_interval(focused);i18n::set(self.cfg.language);let size=ctx.screen_rect().size()*ctx.zoom_factor();let fitted=fitted_zoom(self.cfg.ui_zoom,size.x,size.y);if (ctx.zoom_factor()-fitted).abs()>0.01{ctx.set_zoom_factor(fitted);}if ctx.input(|i|i.viewport().close_requested()){if self.update_ack.is_some()||self.update_busy||self.sessions.preparing(){ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);}else if self.sessions.active()>0{ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);self.sessions.hide(ctx,self.cfg.reopen_after_game);}else if self.work.is_none(){self.save();}}if let Some((id,since))=&self.update_ack{if since.elapsed()>=std::time::Duration::from_secs(25){self.update_ack=None;ctx.send_viewport_cmd(egui::ViewportCommand::Close);return;}else if since.elapsed()>=std::time::Duration::from_secs(2){if updater::acknowledge(id).is_ok(){self.update_ack=None;if let Some(anchor)=self.install_anchor.take(){self.update_busy=true;self.status="Trwa trwałe zatwierdzanie aktualizacji…".into();let(tx,rx)=mpsc::channel();self.work=Some(rx);std::thread::spawn(move||{let result=anchor.and_then(|a|updater::commit_installed_update(a).map_err(|e|e.to_string()));let _=tx.send(Event::UpdateCommitted(result));});}}else{ctx.request_repaint_after(std::time::Duration::from_millis(500));}}else{ctx.request_repaint_after(std::time::Duration::from_millis(200));}}if self.update_ack.is_some(){egui::CentralPanel::default().show(ctx,|ui|{ui.heading("Venbu");ui.label(tr("Sprawdzanie gotowości nowej wersji…"));});return;}if let Some(rx)=&self.work { match next_worker_event(rx,ctx){ Ok(Event::GameStarted(result,launch_dir))=>{self.launch_clock=None;
 self.work=None;self.mod_view=None;self.mod_sets.clear();self.overlaps.clear();self.mod_cache=None;self.mod_scan=None;self.mod_error=None;
 match result{
 Err(e)=>{self.sessions.failed(ctx);self.status_page=0;self.status_open=true;if e.contains(mod_library::FOREIGN_LAUNCHER_MESSAGE){self.foreign_repair=Some(launch_dir.clone());}self.launch_diagnostic=Some(launch_dir);self.status=e;},
 Ok((message,watch,measurement))=>{
  let pending=!measurement.confirmed;
  self.launch_history.push_front(measurement);self.launch_history.truncate(12);
  self.status=format!("{message}\n{}: {}",tr("Folder sesji"),launch_dir.display());
  self.launch_diagnostic=Some(launch_dir.clone());
  if pending{self.status_open=true;self.status_page=0;}
  self.sessions.register(ctx,launch_dir,watch,self.cfg.close&&self.settings_error.is_none()&&!pending,self.cfg.reopen_after_game);
 }
 }
 },Ok(Event::UpdateCommitted(r))=>{self.work=None;self.update_busy=false;match r{Ok(s)=>{self.update_notice=s.clone();self.status=s;},Err(e)=>{let s=format!("Nowa wersja działa, lecz trwała aktualizacja nie została zatwierdzona: {e}. Użyj instalatora tej wersji, aby naprawić skrót.");self.update_notice=s.clone();self.status=s;}}},Ok(Event::Status(s))=>{self.status=s;if self.login_cancel.is_some(){self.login_browser=None;}},Ok(Event::Browser(d))=>{if self.login_cancel.as_ref().is_some_and(|c|!c.load(std::sync::atomic::Ordering::Relaxed)){ctx.open_url(egui::OpenUrl::new_tab(d.url.clone()));self.login_browser=Some(d);self.status="Kontynuuj logowanie w przeglądarce".into();}}, Ok(Event::Restart(r))=>{self.work=None;self.update_busy=false;match r{Ok(version)=>{self.save();if self.settings_error.is_none(){if self.cfg.remember_accounts{if let Err(e)=account_vault::save(&base(),&self.cfg.client_id,&self.accounts){self.status=format!("Nie udało się zabezpieczyć sesji przed aktualizacją: {e}");return;}}match updater::start_supervisor(&version){Ok(())=>ctx.send_viewport_cmd(egui::ViewportCommand::Close),Err(e)=>self.status=e.to_string()}}},Err(e)=>self.status=e}},Ok(Event::Installed(r))=>{self.work=None;self.update_busy=false;self.status=match r{Ok(p)=>{self.installed_update=Some(p.clone());format!("Aktualizacja przygotowana: {}",p.display())},Err(e)=>e};}, Ok(Event::Login(a))=>{let cancelled=self.login_cancel.take().is_some_and(|c|c.load(std::sync::atomic::Ordering::Relaxed));self.login_browser=None;if !cancelled{self.status=format!("{}: {}",tr("Zalogowano"),a.name);self.accounts.retain(|old|old.uuid!=a.uuid&&(!old.expired()||old.renewable()));self.accounts.insert(0,a.clone());self.accounts.truncate(8);self.account=Some(a);self.next_refresh=std::time::Instant::now();self.persist_accounts();}else{self.status="Logowanie anulowane".into();}self.work=None;}, Ok(Event::Refreshed(uuid,result))=>{self.work=None;self.next_refresh=std::time::Instant::now()+std::time::Duration::from_secs(120);if self.account.as_ref().is_some_and(|a|a.uuid==uuid){match result{Ok(a)=>{self.accounts.retain(|old|old.uuid!=uuid);self.accounts.insert(0,a.clone());self.account=Some(a);self.status=tr("Sesja Microsoft odnowiona").into();self.persist_accounts();},Err(engine::RefreshFailure::Reauthenticate)=>{for a in &mut self.accounts{if a.uuid==uuid{a.refresh_token=None;}}if let Some(a)=self.account.as_mut(){a.refresh_token=None;}self.status=tr("Microsoft wymaga ponownego logowania.").into();self.persist_accounts();},Err(engine::RefreshFailure::Temporary)=>{self.status=tr("Nie można teraz odnowić sesji. Venbu spróbuje ponownie.").into();}}}}, Ok(Event::Done(r,launch))=>{self.login_cancel=None;self.login_browser=None;self.mod_view=None;self.mod_sets.clear();self.overlaps.clear();self.mod_cache=None;self.mod_scan=None;self.mod_error=None;let ok=r.is_ok();self.status=r.unwrap_or_else(|e|e);self.work=None;if ok&&launch&&self.cfg.close&&self.settings_error.is_none(){ctx.send_viewport_cmd(egui::ViewportCommand::Close);}},Err(mpsc::TryRecvError::Disconnected)=>{self.work=None;self.launch_clock=None;self.sessions.failed(ctx);self.login_cancel=None;self.login_browser=None;self.update_busy=false;self.status="Przerwano operację".into();},Err(_)=>ctx.request_repaint_after(poll)} }
// Keep exit notifications queued while a launch, login or other worker owns the status.
if self.work.is_none(){if let Some(ended)=select_session_report(self.sessions.drain()){
 if self.sessions.active()==0{
  self.prepared_packs=None;self.prepared_nested=None;
  static MAINTENANCE:std::sync::Once=std::sync::Once::new();
  MAINTENANCE.call_once(||{let _=std::thread::Builder::new().name("venbu-cleanup".into()).spawn(||{
   let _=guardian::clean_partial_cache(&base().join("runtime"));
  });});
 }
 let count=self.sessions.active();
 self.status=match ended.result{
  Ok(true)=>{self.launch_diagnostic=None;format!("{} · {}: {count}",tr("Minecraft zakończył grę."),tr("Aktywne sesje"))},
  Ok(false)=>{self.status_open=true;self.status_page=0;let detail=diagnostics::inspect(&ended.dir).unwrap_or_default();self.launch_diagnostic=Some(ended.dir);format!("{}\n{}\n{}: {count}",tr("Minecraft zakończył się błędem. Sprawdź logi."),detail,tr("Aktywne sesje"))},
  Err(e)=>{self.launch_diagnostic=Some(ended.dir);format!("Monitor procesu Minecraft: {e}")}
 };
}}
if let Some(rx)=&self.catalog_rx{match rx.try_recv(){Ok(r)=>{self.catalog_rx=None;match r{Ok(v)=>{self.versions=v;},Err(e)=>{if self.work.is_none(){self.status=format!("Katalog wersji: {e}. Dostępna jest lista wbudowana.");}}}},Err(mpsc::TryRecvError::Disconnected)=>{self.catalog_rx=None;},Err(_)=>ctx.request_repaint_after(std::time::Duration::from_millis(200))}}
if let Some(rx)=&self.rx {match rx.try_recv(){
 Ok(r)=>{self.rx=None;let name=self.import_name.take();match r{
  Ok(outcome)=>{let n=outcome.files;let p=outcome.path;self.cfg.apply_profile_on_launch=false;
   if let Some(loader)=outcome.loader{self.cfg.fabric=loader=="fabric";self.cfg.quilt=loader=="quilt";self.cfg.forge=loader=="forge";self.cfg.neo=loader=="neoforge";}
   self.cfg.set_active(p.clone());if let Some(name)=name{let _=self.cfg.rename_folder(&p,&name);}self.reset_mods();self.save();self.tab=0;self.dashboard.page=1;
   let mut message=if n==0{format!("Przywrócono kopię do nowej instancji: {}. Sprawdź zgodność wersji gry.",p.display())}else{format!("Zaimportowano {n} plików.\nInstancja: {}\nRaport: venbu-import-report.txt. Sprawdź zgodność wersji gry.",p.display())};
   if let Some(loader)=outcome.loader{message.push_str(&format!("\nWykryty modloader: {loader}"));}
   for note in outcome.notes{message.push('\n');message.push_str(&note);}
   self.status=message.clone();self.import_result=Some(if let Some(e)=&self.settings_error{Err(format!("{message}\nPliki skopiowano, lecz zapis wyboru instancji nie powiódł się: {e}"))}else{Ok(message)});
  },
  Err(e)=>{let message=format!("Import nie powiódł się.\n{e}\nZamknij poprzedni launcher i Minecraft, a następnie spróbuj ponownie.");self.status=message.clone();self.import_result=Some(Err(message));}
 }},
 Err(mpsc::TryRecvError::Disconnected)=>{self.rx=None;self.import_name=None;let message="Przerwano import — proces kopiowania nie zwrócił wyniku.".to_owned();self.status=message.clone();self.import_result=Some(Err(message));},
 Err(mpsc::TryRecvError::Empty)=>ctx.request_repaint_after(std::time::Duration::from_millis(200))
 }}
 if let Some(result)=self.import_result.clone(){let mut open=true;let message=result.as_ref().unwrap_or_else(|e|e);egui::Window::new(if result.is_ok(){"Import zakończony"}else{"Błąd importu"}).id(egui::Id::new("import-result")).open(&mut open).collapsible(false).default_width(520.).show(ctx,|ui|{
  ui.label(egui::RichText::new(message).color(if result.is_ok(){ui_shell::GREEN}else{ui_shell::GOLD}));
  ui.horizontal(|ui|{if ui.button(tr("Kopiuj wynik")).clicked(){ctx.copy_text(message.clone());}if ui.button(tr("Otwórz folder importów")).clicked(){let _=ui_shell::open_folder(&base().join("imports"));}if ui.button("OK").clicked(){self.import_result=None;}});
 });if !open{self.import_result=None;}}

 if self.work.is_none(){let old=self.accounts.len();self.accounts.retain(|a|!a.expired()||a.renewable());if old!=self.accounts.len(){self.persist_accounts();}if self.account.as_ref().is_some_and(|a|a.expired()&&!a.renewable()){self.account=None;self.status="Sesja wygasła. Zaloguj się ponownie.".into();}self.maybe_renew(ctx);}
 if self.work.is_some()||self.rx.is_some(){ctx.request_repaint_after(poll);}
 // Long settings/tools pages remain accessible at small window sizes and high UI scaling.
 let finished=self.mod_scan.as_ref().and_then(|(p,rx)|match rx.try_recv(){Ok(r)=>Some((p.clone(),r)),Err(mpsc::TryRecvError::Disconnected)=>Some((p.clone(),Err("Przerwano odczyt modów".into()))),Err(_)=>None});
 if let Some((path,result))=finished{
  self.mod_scan=None;
  let now=std::time::Instant::now();
  match result{
   Ok(None)=>{
    if let Some((cached,stamp,_))=&mut self.mod_cache{
     if cached==&path{*stamp=now;self.mod_error=None;}
    }
   }
   Ok(Some((rows,sets,overlaps,view)))=>{
    self.overlaps=overlaps;self.mod_view=Some(view);self.mod_error=None;self.mod_sets=sets;
    self.mod_cache=Some((path,now,rows));
   }
   Err(e)=>{
    self.mod_view=None;self.status=e.clone();self.mod_error=Some(e);self.mod_sets.clear();self.overlaps.clear();
    self.mod_cache=Some((path,now,std::sync::Arc::new(vec![])));
   }
  }
 }

 if self.mod_scan.is_some(){ctx.request_repaint_after(poll);}
 self.poll_discovery(ctx);
 self.poll_updates(ctx);
 // Process all worker events above even while the launcher is minimized.
 if !focused&&(ctx.input(|i|i.viewport().minimized.unwrap_or(false))||self.sessions.hidden())&&self.work.is_none()&&self.rx.is_none()&&self.update_ack.is_none()&&!self.update_busy{
  self.mod_view=None;self.mod_cache=None;self.folder_cache=None;self.mod_sets.clear();self.overlaps.clear();
  ctx.request_repaint_after(std::time::Duration::from_secs(3));
  return
 }
 self.update_banner(ctx);
 if self.cfg.warm_start&&self.cfg.fabric&&self.cfg.onboarding_done&&self.work.is_none()&&self.sessions.active()==0&&focused{
  let id=egui::Id::new("warm-fabric-version");
  let warm=ctx.data_mut(|d|{
   if d.get_temp::<String>(id).as_ref()==Some(&self.cfg.mc){false}else{d.insert_temp(id,self.cfg.mc.clone());true}
  });
  if warm{engine::warm_fabric(self.cfg.mc.clone());}
 }
 ui_shell::navigation(self,ctx);
 if self.cfg.onboarding_done{ui_shell::login_panel(self,ctx);}
 self.notifications.observe(&self.status,self.work.is_some()||self.rx.is_some());
 ui_shell::status(self,ctx);
 ui_shell::sidebar(self,ctx);
 egui::CentralPanel::default().frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill).inner_margin(18)).show(ctx,|ui|{
  if matches!(self.tab,2|3|4)||(self.tab==0&&self.dashboard.page!=3){egui::ScrollArea::vertical().id_salt(("venbu-page",self.tab)).auto_shrink([false,false]).show(ui,|ui|self.render_page(ui,ctx,focused,poll));}else{self.render_page(ui,ctx,focused,poll);}
 });if self.cfg.onboarding_done{changelog::show(self,ctx);notification::show(self,ctx);}else{onboarding::show(self,ctx);}}}
impl App{
 pub(crate) fn render_page(&mut self,ui:&mut egui::Ui,ctx:&egui::Context,focused:bool,poll:std::time::Duration){
 if self.tab!=0{ui_shell::page_header(ui,self.tab);}
 match self.tab {0=>{self.dashboard(ui,ctx);
 },1=>{
 ui_shell::subnav(ui,&mut self.mod_section,&[tr("Biblioteka modów"),tr("Katalog Modrinth")]);
 if self.mod_section==1{mod_catalog::show(self,ui,ctx);return}
 ui.horizontal(|ui|{if ui.button(tr("Zmień instancję")).clicked(){self.tab=0;self.dashboard.page=1;}let label=self.cfg.label(&self.cfg.active());ui.add(egui::Label::new(egui::RichText::new(&label).strong().size(16.)).truncate()).on_hover_text(label);});
 let active_dir=self.cfg.active();
 let loader=if self.cfg.neo{"neoforge"}else if self.cfg.forge{"forge"}else if self.cfg.quilt{"quilt"}else if self.cfg.fabric{"fabric"}else{"vanilla"};
 if self.mod_context.as_ref()!=Some(&active_dir){self.reset_mods();self.mod_context=Some(active_dir.clone());}
 if (focused||self.mod_cache.as_ref().is_none_or(|(p,_,_)|p!=&active_dir))&&self.work.is_none()&&self.rx.is_none()&&self.mod_scan.is_none()&&self.mod_cache.as_ref().is_none_or(|(p,t,_)|p!=&active_dir||t.elapsed().as_secs()>=if self.tab==1{6}else if self.sessions.active()>0{120}else{30}){
 let path=active_dir.clone();
 let previous=self.mod_cache.as_ref().filter(|(p,_,_)|p==&path&&self.mod_error.is_none()).map(|(_,_,rows)|rows.clone());
 let(tx,rx)=mpsc::channel();
 self.mod_scan=Some((path.clone(),rx));
 let version=self.cfg.mc.clone();let filter=self.mod_filter;
 let query=self.mod_search.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
 let wake=ctx.clone();
 std::thread::spawn(move||{
  let result=mod_library::refresh_live(&path,previous.as_deref().map(Vec::as_slice))
   .map(|changed|changed.map(|rows|{
    let sets=mod_sets::folders_from_rows(&path,&rows);
    let overlaps=performance::renderer_overlaps(&rows,&path);
    let rows=std::sync::Arc::new(rows);
    let view=std::sync::Arc::new(mod_library::LibraryView::current_only(rows.clone(),&path,&query,filter,&version,None));
    (rows,sets,overlaps,view)
   })).map_err(|e|e.to_string());
  let _=tx.send(result);
  wake.request_repaint();
 });
 }
 if self.mod_scan.is_some(){ctx.request_repaint_after(poll);}
 if focused&&self.work.is_none()&&self.rx.is_none()&&self.mod_scan.is_none(){if let Some((p,t,_))=&self.mod_cache{if p==&active_dir{ctx.request_repaint_after(std::time::Duration::from_secs(if self.tab==1{6}else if self.sessions.active()>0{120}else{30}).saturating_sub(t.elapsed()));}}}
 let rows=self.mod_cache.as_ref().filter(|(p,_,_)|p==&active_dir).map(|(_,_,rows)|rows.clone()).unwrap_or_else(||{static EMPTY:std::sync::OnceLock<std::sync::Arc<Vec<mod_library::ModFile>>>=std::sync::OnceLock::new();EMPTY.get_or_init(Default::default).clone()});
 let view=self.library_view(&rows,&active_dir);
 let browsing=self.cfg.mc.clone();
 let active_version=true;
 if !self.overlaps.is_empty()&&self.mod_cache.as_ref().is_some_and(|(p,_,_)|p==&active_dir){
  let label=if self.cfg.language==i18n::Language::Pl{"Możliwy konflikt optymalizacji"}else{"Possible optimization conflict"};
  ui.colored_label(ui_shell::GOLD,format!("{label} · {}",self.overlaps.join(" / ")));
 }
 ui.horizontal(|ui|{
  ui.label(egui::RichText::new(format!("{} / {}",tr("Mody"),&browsing)).size(20.).strong());
  ui.colored_label(theme::accent(ctx),tr("Aktualna wersja"));
  let pl=self.cfg.language==i18n::Language::Pl;
  if ui.button(if pl{"Duplikaty"}else{"Duplicates"}).clicked(){
   let mut ids=std::collections::BTreeMap::<String,Vec<String>>::new();
   for item in rows.iter().filter(|r|r.enabled&&mod_library::is_root_mod(&active_dir,r)){
    for id in &item.ids{ids.entry(id.clone()).or_default().push(item.name.clone());}
   }
   let conflicts=ids.into_iter().filter(|(_,names)|names.len()>1).map(|(id,names)|format!("{id} · {}",names.join(", "))).collect::<Vec<_>>();
   self.status=if conflicts.is_empty(){(if pl{"Brak powtarzających się ID w aktywnych modach głównego folderu."}else{"No duplicate IDs in active root mods."}).to_string()}else{conflicts.join("\n")};
   self.status_open=true;self.status_page=0;
  }
  if loader!="vanilla"&&ui.add_enabled(self.import_idle()&&self.mod_scan.is_none()&&mod_sets::owned_instance(&active_dir,&base()),egui::Button::new(if pl{"Włącz zgodne"}else{"Enable compatible"})).clicked(){
   let dir=active_dir.clone();let mc=browsing.clone();
   self.operation(ctx,"Mod Manager",move||{
    guardian::ensure_game_stopped(&dir).map_err(|e|e.to_string())?;
    mod_library::enable_compatible_version(&dir,loader,&mc).map_err(|e|e.to_string())
   });
  }
 });
  ui.horizontal_wrapped(|ui|{
 ui.label(egui::RichText::new(loader).strong());
 let (on,off)=(view.on,view.off);ui.label(egui::RichText::new(format!("{} {}",view.groups.iter().find(|(v,_)|v==&browsing).map(|(_,n)|*n).unwrap_or(0),tr("modów"))).color(ui_shell::MUTED));ui.colored_label(ui_shell::GREEN,format!("{on} {}",tr("Włączone")));ui.label(egui::RichText::new(format!("{off} {}",tr("Wyłączone"))).color(ui_shell::MUTED));
 if self.mod_scan.is_some(){ui.spinner();}
 });
 let matching_sets=self.mod_sets.iter().filter(|p|mod_sets::matches_version(p,&active_dir.join("mods"),&browsing)).count();
 if active_version&&matching_sets>0{ui.menu_button(format!("{} ({matching_sets})",tr("Zestawy")),|ui|{
 ui.colored_label(ui_shell::GOLD,tr("Wykryto zestawy modów w podfolderach."));
 ui.label(tr("Aktywuj zestaw zgodny z wybraną wersją. Pozostałe pliki zachowano, ale nie są wyświetlane."));
 let owned=mod_sets::owned_import(&active_dir,&base().join("imports"));
 if !owned{ui.label(tr("Aby aktywować zestaw, najpierw użyj importu z innego launchera."));}
 let mods_root=active_dir.join("mods");let matching=self.mod_sets.iter().filter(|p|mod_sets::matches_version(p,&mods_root,&browsing)).cloned().collect::<Vec<_>>();let (first,end)=ui_shell::page_range(ui,&mut self.sets_page,matching.len(),5);for choice in matching.into_iter().skip(first).take(end-first){let label=choice.strip_prefix(active_dir.join("mods")).unwrap_or(&choice).display().to_string();if ui.add_enabled(owned&&self.import_idle()&&self.mod_scan.is_none(),egui::Button::new(format!("{}: {label}",tr("Aktywuj")))).clicked(){let dir=active_dir.clone();let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Przenoszenie zestawu do aktywnych modów…".into();std::thread::spawn(move||{let r=guardian::ensure_game_stopped(&dir).map_err(|e|e.to_string()).and_then(|_|mod_sets::activate(&dir,&choice,&base().join("imports")).map_err(|e|e.to_string()));let _=tx.send(Event::Done(r,false));});}}
 });}
 ui.add_space(8.);
 let action_width=ui.available_width().min(210.);
 if ui_shell::button(ui,tr("Folder modów"),5,action_width,36.,false,true).clicked(){self.status=ui_shell::open_folder(&active_dir.join("mods")).unwrap_or_else(|e|e);}
 if active_version{if let Some(detected)=view.loader{if detected!=loader&&!(loader=="quilt"&&detected=="fabric"){ui.label(format!("{}: {detected}",tr("Wykryty modloader")));if ui.add_enabled(self.work.is_none()&&self.rx.is_none()&&self.mod_scan.is_none(),egui::Button::new(format!("{}: {detected}",tr("Użyj wykrytego modloadera")))).clicked(){let dir=self.cfg.active();self.cfg.fabric=detected=="fabric";self.cfg.quilt=detected=="quilt";self.cfg.forge=detected=="forge";self.cfg.neo=detected=="neoforge";self.cfg.set_active(dir);self.save();}}}}

 ui.add_space(4.);
 ui.horizontal_wrapped(|ui|{if ui.add_sized([ui.available_width().min(280.),32.],egui::TextEdit::singleline(&mut self.mod_search).char_limit(128).hint_text(tr("Szukaj moda…"))).changed(){self.mod_page=0;}if !self.mod_search.is_empty()&&ui.small_button("×").on_hover_text(tr("Wyczyść wyszukiwanie")).clicked(){self.mod_search.clear();self.mod_page=0;}for (i,label) in [(0,"Wszystkie"),(1,"Włączone"),(2,"Wyłączone"),(3,"Zestawy"),(4,"Problemy")]{if ui.selectable_label(self.mod_filter==i,tr(label)).clicked(){self.mod_filter=i;self.mod_page=0;}}});
 ui.separator();
 let view=self.library_view(&rows,&active_dir);
 let visible=&view.visible;
 if visible.is_empty(){if let Some(err)=&self.mod_error{ui.colored_label(ui_shell::GOLD,tr("Nie udało się odczytać modów."));ui.label(err);}else if self.mod_scan.is_some()||self.mod_cache.is_none(){ui.label(tr("Wczytywanie modów…"));}else if view.groups.first().is_none_or(|(_,n)|*n==0){ui.label(format!("Brak modów z potwierdzoną zgodnością z Minecraft {}.",browsing));ui.label(tr("Inne wersje i nieustalone pliki pozostają na dysku."));}else{ui.label(tr("Brak wyników wyszukiwania."));}}
 else{
 let columns=if ui.available_width()>=780.{2}else{1};
 let per_page=(((ui.available_height()-155.).max(68.)/68.).floor() as usize).clamp(1,14)*columns;
 let pages=visible.len().div_ceil(per_page);self.mod_page=self.mod_page.min(pages.saturating_sub(1));
 ui.horizontal(|ui|{if ui.add_enabled(self.mod_page>0,egui::Button::new("◀")).clicked(){self.mod_page-=1;}ui.label(format!("{} {} / {}   ·   {} {}",tr("Strona"),self.mod_page+1,pages,visible.len(),tr("wyników")));if ui.add_enabled(self.mod_page+1<pages,egui::Button::new("▶")).clicked(){self.mod_page+=1;}});
 let first=self.mod_page*per_page;let end=(first+per_page).min(visible.len());
 let card_width=(ui.available_width()-ui.spacing().item_spacing.x*(columns-1) as f32)/columns as f32;
 for start in (first..end).step_by(columns){ui.horizontal(|ui|{for i in start..(start+columns).min(end){let row=&rows[visible[i]];ui.push_id(&row.path,|ui|{
 egui::Frame::new().fill(ui.visuals().window_fill).stroke(egui::Stroke::new(1.,theme::border(ui))).corner_radius(8).inner_margin(6).show(ui,|ui|{ui.set_width((card_width-16.).max(150.));
 ui.allocate_ui_with_layout(egui::vec2(ui.available_width(),38.),egui::Layout::left_to_right(egui::Align::Center),|ui|{
 let nested=!mod_library::is_root_mod(&active_dir,row);let compatible=mod_library::supports(row,loader);let color=if row.enabled&&!nested{ui_shell::GREEN}else{ui_shell::MUTED};
 let managed_core=row.ids.contains("venbu_core");let managed=mod_library::managed_component(row);let click=ui.add_enabled(!managed&&active_version&&!nested&&self.import_idle()&&self.mod_scan.is_none()&&self.mod_error.is_none(),egui::Button::new(egui::RichText::new(if managed_core{"CORE"}else if managed{"AUTO"}else if nested{tr("ZESTAW")}else if row.enabled{"ON"}else{"OFF"}).strong().color(if row.enabled&&!nested{egui::Color32::from_rgb(12,12,10)}else{ui_shell::MUTED})).fill(if row.enabled&&!nested{ui_shell::GREEN}else{ui.visuals().widgets.inactive.bg_fill}).min_size(egui::vec2(65.,34.))).clicked();
 if click{
 let dir=active_dir.clone();let row=row.clone();let mc=browsing.clone();let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Zmienianie stanu moda…".into();
 std::thread::spawn(move||{let r=(||->Result<String,String>{guardian::ensure_game_stopped(&dir).map_err(|e|e.to_string())?;let fresh=mod_library::scan(&dir).map_err(|e|e.to_string())?;let current=fresh.iter().find(|r|r.path==row.path&&r.enabled==row.enabled).ok_or("Lista modów zmieniła się. Odśwież widok.")?;
 if !current.enabled&&(!mod_library::version_matches(&dir,current,&mc)||current.error.is_some()||!mod_library::supports(current,loader)||fresh.iter().any(|other|other.enabled&&!other.ids.is_disjoint(&current.ids))){return Err("Nie można włączyć: niezgodny modloader lub duplikat.".into())}
 instances::toggle_mod(&dir,&current.path).map(|p|format!("Zmieniono stan: {}",p.file_name().unwrap_or_default().to_string_lossy())).map_err(|e|e.to_string())})();let _=tx.send(Event::Done(r,false));});
 }
 ui.vertical(|ui|{ui.set_width(ui.available_width());let title=row.ids.iter().next().map(String::as_str).unwrap_or(&row.name);let short=title.chars().take(64).collect::<String>();ui.add(egui::Label::new(egui::RichText::new(short).strong().size(15.)).truncate()).on_hover_text(title);
 let relative=row.path.strip_prefix(active_dir.join("mods")).or_else(|_|row.path.strip_prefix(&active_dir)).unwrap_or(&row.path).display().to_string();let name=relative.chars().take(100).collect::<String>();let state=if managed{tr("Zarządzany przez Venbu")}else if row.error.is_some(){tr("Nieznany mod")}else if nested{if row.enabled{tr("Podfolder · plik JAR")}else{tr("Podfolder · wyłączony plik")}}else if !compatible{tr("Inny modloader")}else if row.enabled{tr("Włączony")}else{tr("Wyłączony")};
 ui.add(egui::Label::new(egui::RichText::new(format!("{state}  ·  {name}")).size(11.).color(if compatible&&row.error.is_none(){color}else{ui_shell::GOLD})).truncate()).on_hover_text(row.error.as_deref().unwrap_or(&relative));});
 });
 });});}});}
 }
 ui.add_space(4.);
 ui.menu_button(tr("Narzędzia modów"),|ui|{if ui.add_enabled(self.import_idle(),egui::Checkbox::new(&mut self.cfg.auto_update_mods,tr("Automatyczne aktualizacje modów"))).changed(){self.save();}ui.separator();if ui.add_enabled(self.work.is_none()&&self.rx.is_none()&&self.mod_scan.is_none()&&active_version&&loader!="vanilla",egui::Button::new(tr("Sprawdź aktualizacje modów"))).on_hover_text(tr("Sprawdza sumy SHA-1 aktywnych modów w Modrinth.")).clicked(){let dir=active_dir.clone();let mc=self.cfg.mc.clone();let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Checking mod updates…".into();self.status_open=true;std::thread::spawn(move||{let _=tx.send(Event::Done(engine::check_mod_updates(&dir,&mc,loader).map_err(|e|e.to_string()),false));});}if ui.add_enabled(self.work.is_none()&&self.rx.is_none()&&self.mod_scan.is_none(),egui::Button::new(tr("Sprawdź zależności"))).clicked(){let dir=active_dir.clone();let mc=self.cfg.mc.clone();let(tx,rx)=mpsc::channel();self.work=Some(rx);std::thread::spawn(move||{let _=tx.send(Event::Done(mod_library::dependency_report(&dir,&mc,loader).map_err(|e|e.to_string()),false));});self.status_open=true;}ui.label(tr("Zamknij Minecraft przed zmianami. Venbu automatycznie sprawdza sumy SHA-1 modów w Modrinth, bez wysyłania plików."));if ui.add_enabled(self.work.is_none()&&self.rx.is_none()&&self.mod_scan.is_none(),egui::Button::new(tr("Sprawdź konflikty"))).clicked(){let dir=self.cfg.active();let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Sprawdzanie konfliktów…".into();self.status_open=true;std::thread::spawn(move||{let issues=performance::audit(&dir);let status=if issues.is_empty(){"Brak wykrytych konfliktów".into()}else{issues.join("\n")};let _=tx.send(Event::Done(Ok(status),false));});}});
},2=>{
 ui_shell::subnav(ui,&mut self.settings_page,&[tr("Ogólne"),tr("Wydajność"),tr("Personalizacja"),tr("Zasoby")]);
 match self.settings_page{0=>{
 ui_shell::panel(ui,|ui|{ui.horizontal_wrapped(|ui|{ui.label(tr("Skala interfejsu"));let response=ui.add(egui::Slider::new(&mut self.cfg.ui_zoom,0.85..=1.30).step_by(0.05));if response.changed(){ctx.request_repaint();}if response.drag_stopped()||response.changed()&&!response.dragged(){self.save();}});let before=self.cfg.remember_accounts;ui.add_enabled(self.work.is_none(),egui::Checkbox::new(&mut self.cfg.remember_accounts,tr("Bezpiecznie zapamiętuj konta dla tego użytkownika Windows")));if before!=self.cfg.remember_accounts{self.save();if self.settings_error.is_none(){self.persist_accounts();}}ui.label(tr("Zapamiętane konto jest odnawiane automatycznie, chyba że Microsoft wymaga ponownego logowania."));let before=self.cfg.isolate_versions;ui.checkbox(&mut self.cfg.isolate_versions,tr("Oddzielne instancje według wersji i modloadera"));if before!=self.cfg.isolate_versions{if self.cfg.isolate_versions{self.cfg.selected_folder=None;}self.reset_mods();self.save();}});ui.add_space(12.);
 ui_shell::panel(ui,|ui|{ui.horizontal_wrapped(|ui|{ui.label(egui::RichText::new(tr("Język")).size(18.).strong());let before=self.cfg.language;egui::ComboBox::from_id_salt("interface-language").width(200.).selected_text(self.cfg.language.name()).show_ui(ui,|ui|{for language in i18n::Language::ALL{ui.selectable_value(&mut self.cfg.language,language,language.name());}});if before!=self.cfg.language{i18n::set(self.cfg.language);self.save();ctx.request_repaint();}});});ui.add_space(8.);
 ui_shell::panel(ui,|ui|{ui.heading(tr("Zachowanie launchera"));ui.add_enabled_ui(self.sessions.active()==0&&self.work.is_none(),|ui|{let a=ui_shell::toggle(ui,tr("Zamknij Venbu po uruchomieniu"),&mut self.cfg.close);let b=ui_shell::toggle(ui,tr("Otwórz launcher po zamknięciu gry"),&mut self.cfg.reopen_after_game);if a||b{self.save();}});ui.label(tr("Gdy obie opcje są włączone, okno Venbu znika podczas gry i wraca dopiero po zamknięciu wszystkich sesji."));ui.small(tr("Ponowne otwarcie skrótu przywraca to samo okno. Dodatkowe sesje mają osobne kopie modów i ustawień, bez aktywnych światów."));});
 },1=>{
  let pl=self.cfg.language==crate::i18n::Language::Pl;
  let mut changed=ui_shell::profiles(ui,&mut self.cfg.profile);
  ui.add_space(16.);
  let (total,available)=ui_shell::display_memory(ctx);
  let active=self.sessions.active();
  let limit=performance::session_limit(total,available,self.cfg.ram,self.cfg.smart_ram,active);
  let cap=performance::plan(total,available,0,Some(limit),false).ram;
  let width=ui.available_width();
  let mut help=if pl{"Smart RAM uwzględnia dostępne zasoby i liczbę uruchomionych sesji. Limit sterty nie obejmuje całej pamięci procesu gry."}else{"Smart RAM accounts for free memory and active sessions. Heap limits exclude other process memory."};
  ui.horizontal_top(|ui|{
   ui.vertical(|ui|{
    ui.set_width((width*0.62-12.).max(180.));
    ui.heading(tr("Pamięć RAM"));
    changed|=ui_shell::toggle(ui,tr("Automatycznie dobieraj RAM"),&mut self.cfg.smart_ram);
    ui.horizontal_wrapped(|ui|{
     ui.label(tr("Maksymalna sterta JVM (GB)"));ui.spacing_mut().slider_width=(width*0.22).clamp(90.,280.);
     let r=ui.add(egui::Slider::new(&mut self.cfg.ram,2..=16));
     changed|=r.drag_stopped()||r.changed()&&!r.dragged();
    });
    ui.add_space(12.);ui.separator();ui.add_space(8.);
    ui.heading(if pl{"Sesje i wydajność"}else{"Sessions and performance"});
    let fps=ui.horizontal_wrapped(|ui|{
     ui.label(if pl{"FPS w tle · Fabric"}else{"Background FPS · Fabric"});
     for (n,title) in [(0,if pl{"Wył."}else{"Off"}),(15,"15"),(30,"30"),(60,"60")]{
      changed|=ui.selectable_value(&mut self.cfg.background_fps,n,title).changed();
     }
    });
    if fps.response.contains_pointer(){help=if pl{"Limit działa po utracie fokusu w świecie gry z obsługiwanym Venbu Core. Po powrocie do okna limit znika."}else{"Supported Venbu Core sessions apply this cap in an unfocused world. Focus the window to release it."};}
    ui.scope(|ui|{
     changed|=ui_shell::toggle(ui,if pl{"GRAJ+ · kopiuj wyłączone mody"}else{"PLAY+ · copy disabled mods"},&mut self.cfg.copy_disabled);
     if ui.rect_contains_pointer(ui.min_rect()){help=if pl{"Wyłącz tę opcję, aby pomijać nieaktywne mody przy tworzeniu dodatkowej sesji. Oryginały pozostaną na dysku."}else{"Skip inactive mods when preparing a second session. The original files stay on disk."};}
    });
    changed|=ui_shell::toggle(ui,if pl{"Lekki GRAJ+ · bez paczek i shaderów"}else{"Light PLAY+ · skip packs and shaders"},&mut self.cfg.light_session);
    changed|=ui_shell::toggle(ui,if pl{"Przygotuj profil Fabric i lokalny indeks zasobów w tle"}else{"Preload Fabric profile and local asset index"},&mut self.cfg.warm_start);
    ui.small(if pl{"Zmiany dotyczą kolejnego uruchomienia."}else{"Changes apply on the next launch."});
   });
   ui.vertical(|ui|{
    ui.set_width((width*0.38-10.).max(115.));
    ui_shell::panel(ui,|ui|{
     ui.label(egui::RichText::new(format!("RAM   {cap} / {total} GiB")).strong());
     ui.add(egui::ProgressBar::new((cap as f32/total.max(1) as f32).min(1.)).fill(crate::theme::accent(ctx)).desired_width(ui.available_width()));
     ui.small(format!("{}: {available} GiB",if pl{"Dostępne"}else{"Available"}));
    });
    ui.add_space(10.);
    ui_shell::panel(ui,|ui|{ui.label(egui::RichText::new(if pl{"Jak to działa?"}else{"How it works"}).strong());ui.label(help);});
   });
  });
  if changed{self.save();}
  ui.add_space(12.);launch_history_panel(ui,&self.launch_history,self.cfg.language==i18n::Language::Pl);performance_ui::show(self,ui,ctx);
 },2=>{portable_profile::show(self,ui,ctx);ui.add_space(8.);sync_bundle::show(self,ui,ctx);},_=>{packs::show(self,ui,ctx);}}
 },3=>{
 ui_shell::session_manager(self,ui,ctx);
 ui_shell::panel(ui,|ui|{ui.heading(tr("Diagnostyka"));ui.vertical(|ui|{
 repair_ui::show(self,ui,ctx);
 if ui.add_enabled(self.import_idle()&&self.mod_scan.is_none(),egui::Button::new(tr("Analiza Smart Guardian"))).clicked(){let dir=self.cfg.active();let mc=self.cfg.mc.clone();let loader=if self.cfg.neo{"neoforge"}else if self.cfg.forge{"forge"}else if self.cfg.quilt{"quilt"}else if self.cfg.fabric{"fabric"}else{"vanilla"};self.operation(ctx,"Smart Guardian…",move||diagnostics::guardian_report(&dir,&mc,loader));}
 if ui.add_enabled(self.work.is_none()&&self.rx.is_none()&&self.mod_scan.is_none(),egui::Button::new(tr("Sprawdź ostatni log gry")).min_size(egui::vec2(240.,34.))).clicked(){let dir=self.cfg.active();let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Analizowanie logu gry…".into();std::thread::spawn(move||{let _=tx.send(Event::Done(diagnostics::inspect(&dir),false));});}
 if ui.add_enabled(self.import_idle()&&self.mod_scan.is_none(),egui::Button::new(tr("Napraw pliki gry")).min_size(egui::vec2(240.,34.))).clicked(){self.prepare_game_files();}
 if self.cfg.active().join("venbu-pending-mods.txt").is_file()&&ui.add_enabled(self.import_idle(),egui::Button::new(tr("Anuluj oczekujące zmiany modów"))).clicked(){let dir=self.cfg.active();self.operation(ctx,"Pending mods…",move||instances::clear_pending_mods(&dir).map_err(|e|e.to_string()));}
 if ui.add_enabled(self.import_idle(),egui::Button::new(tr("Analiza miejsca na dysku"))).clicked(){let dir=self.cfg.active();self.operation(ctx,"Smart Storage…",move||diagnostics::storage_report(&dir));}
 });});
 ui.add_space(10.);
 ui_shell::panel(ui,|ui|{ui.heading(tr("Kopie zapasowe"));ui.label(tr("Zamknij grę przed wykonaniem kopii."));if ui.add_enabled(self.import_idle()&&self.mod_scan.is_none(),egui::Button::new(tr("Kopia światów, modów i ustawień")).min_size(egui::vec2(260.,34.))).clicked(){let dir=self.cfg.active();let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Tworzenie kopii instancji…".into();std::thread::spawn(move||{let r=guardian::ensure_game_stopped(&dir).map_err(|e|e.to_string()).and_then(|_|instances::snapshot(&dir,&base().join("backups")).map(|p|format!("Kopia gotowa: {}",p.display())).map_err(|e|e.to_string()));let _=tx.send(Event::Done(r,false));});}if ui.add_enabled(self.import_idle(),egui::Button::new(tr("Przywróć kopię jako osobną instancję"))).clicked(){if let Some(source)=rfd::FileDialog::new().set_directory(base().join("backups")).pick_folder(){self.operation(ctx,"Restore backup…",move||instances::restore_snapshot(&source,&base().join("imports")).map(|p|format!("Restored independent instance: {}. Add this folder in Instances.",p.display())).map_err(|e|e.to_string()));}}
 if ui.add(egui::Button::new(tr("Otwórz folder kopii")).min_size(egui::vec2(260.,34.))).clicked(){let p=base().join("backups");self.status=ui_shell::open_folder(&p).unwrap_or_else(|e|e);}});
 },_=>{
 ui_shell::panel(ui,|ui|{ui.heading(tr("Aktualizacje"));if distribution::store_managed(){ui.label(tr("Aktualizacje tej instalacji obsługuje Microsoft Store."));}else{ui.label(tr("Nowe wydania są sprawdzane przy każdym uruchomieniu."));if ui.add_enabled(self.update_idle(),egui::Checkbox::new(&mut self.cfg.include_previews,tr("Uwzględniaj wydania testowe (beta)"))).changed(){self.pending_update=None;self.installed_update=None;self.update_auto_pending=false;self.save();self.check_updates(ctx);}if ui.checkbox(&mut self.cfg.auto_prepare_updates,tr("Automatycznie pobieraj i przygotowuj aktualizacje")).changed(){self.save();}ui.label(tr("Aktualizacja wymaga Twojej zgody na restart."));if self.account.is_some()&&!self.cfg.remember_accounts{ui.label(tr("Zapamiętywanie konta jest wyłączone. Po restarcie musisz zalogować się ponownie."));}if !self.update_notice.is_empty(){ui.add(egui::Label::new(tr(&self.update_notice)).truncate()).on_hover_text(tr(&self.update_notice));}if ui.add_enabled(self.update_idle(),egui::Button::new(tr("Sprawdź aktualizacje")).min_size(egui::vec2(240.,34.))).clicked(){self.check_updates(ctx);}if let Some(u)=self.pending_update.clone(){ui.label(format!("{}: {}",tr("Dostępna wersja"),u.tag));if ui.add_enabled(self.update_idle(),egui::Button::new(if self.installed_update.is_some(){tr("Uruchom nową wersję")}else{tr("Zaktualizuj i uruchom ponownie")}).min_size(egui::vec2(240.,34.))).clicked(){self.apply_update(u.clone());}if ui.add_enabled(self.work.is_none()&&self.rx.is_none()&&self.mod_scan.is_none(),egui::Button::new(tr("Pobierz zweryfikowany pakiet")).min_size(egui::vec2(240.,34.))).clicked(){let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status="Pobieranie i weryfikacja SHA-256…".into();std::thread::spawn(move||{let r=updater::download(&u,&base().join("updates")).map(|p|format!("Pakiet gotowy: {}. Rozpakuj po zamknięciu launchera.",p.display())).map_err(|e|e.to_string());let _=tx.send(Event::Done(r,false));});}}}});
 ui.add_space(12.);ui_shell::panel(ui,|ui|{if ui.button(tr("Informacje o licencjach")).clicked(){self.status=selftest::export_notices(&base()).map(|p|format!("Informacje o licencjach: {}",p.display())).unwrap_or_else(|e|e.to_string());}ui.label(tr("Venbu jest niezależnym launcherem, nie jest produktem Mojang ani Microsoft."));});
 }}
 
 }
}

impl App{
 pub(crate) fn version_account_page(&mut self,ui:&mut egui::Ui,ctx:&egui::Context){
 let before=self.cfg.key();let before_profile=self.cfg.profile;
 ui.columns(2,|cols|{
 ui_shell::panel(&mut cols[0],|ui|{ui.heading(tr("Wersja gry"));ui.add_enabled_ui(self.import_idle()&&self.mod_scan.is_none(),|ui|{ui.label(tr("Modloader"));centered_control(ui,|ui|{egui::ComboBox::from_id_salt("Modloader").width(240.).selected_text(if self.cfg.neo{"NeoForge"}else if self.cfg.forge{"Forge"}else if self.cfg.quilt{"Quilt"}else if self.cfg.fabric{"Fabric"}else{"Vanilla"}).show_ui(ui,|ui|{for (name,f,q,g,n) in [("Vanilla",false,false,false,false),("Fabric",true,false,false,false),("Quilt",false,true,false,false),("Forge",false,false,true,false),("NeoForge",false,false,false,true)]{if ui.selectable_label(self.cfg.fabric==f && self.cfg.quilt==q && self.cfg.forge==g && self.cfg.neo==n,name).clicked(){self.cfg.fabric=f;self.cfg.quilt=q;self.cfg.forge=g;self.cfg.neo=n;}}});});ui.checkbox(&mut self.snapshots,tr("Pokaż wersje starsze i testowe"));if ui.add_enabled(self.catalog_rx.is_none(),egui::Button::new(tr("Odśwież wersje")).min_size(egui::vec2(240.,34.))).clicked(){self.refresh_catalog();}if self.catalog_rx.is_some(){ui.spinner();}ui.add_sized([240.,32.],egui::TextEdit::singleline(&mut self.version_query).char_limit(128).hint_text(tr("Szukaj wersji…")));ui.label(tr("Wersja"));centered_control(ui,|ui|{egui::ComboBox::from_id_salt("Wersja").width(240.).selected_text(&self.cfg.mc).show_ui(ui,|ui|{for (id,kind) in &self.versions{if (kind=="release"||self.snapshots)&&id.to_ascii_lowercase().contains(&self.version_query.to_ascii_lowercase()){ui.selectable_value(&mut self.cfg.mc,id.clone(),id);}}});});});});
 ui_shell::panel(&mut cols[1],|ui|{ui.heading(tr("Twoje konto"));ui.label(egui::RichText::new(self.account.as_ref().map(|a|a.name.as_str()).unwrap_or(tr("Nie zalogowano"))).strong().color(if self.account.is_some(){egui::Color32::from_rgb(143,216,179)}else{egui::Color32::from_rgb(180,180,174)}));if ui.add_enabled(self.account.is_some()&&self.work.is_none(),egui::Button::new(tr("Wyloguj")).min_size(egui::vec2(240.,30.))).clicked(){if let Some(a)=self.account.take(){self.accounts.retain(|old|old.uuid!=a.uuid);}self.persist_accounts();self.status="Wylogowano z Venbu".into();}
if ui.add_enabled(self.work.is_none(),egui::Checkbox::new(&mut self.cfg.remember_accounts,tr("Zapamiętaj konto i odnawiaj sesję automatycznie"))).changed(){self.save();if self.settings_error.is_none(){self.persist_accounts();}}
if self.cfg.remember_accounts&&self.account.as_ref().is_some_and(|a|!a.renewable()){ui.small(tr("Zaloguj się ponownie, aby włączyć automatyczne odnawianie."));}
if ui.add_enabled(self.session_idle()&&self.mod_scan.is_none()&&!self.cfg.client_id.trim().is_empty(),egui::Button::new(if self.account.is_some(){tr("Dodaj konto Microsoft")}else{tr("Zaloguj Microsoft")}).min_size(egui::vec2(260.,42.))).clicked(){self.begin_microsoft_login(ctx);}
if !self.accounts.is_empty(){ui.menu_button(tr("Konta"),|ui|{for account in self.accounts.clone().into_iter().filter(|a|!a.expired()||a.renewable()){if ui.add_enabled(self.work.is_none(),egui::Button::new(&account.name)).clicked(){self.accounts.retain(|a|a.uuid!=account.uuid);self.accounts.insert(0,account.clone());self.account=Some(account);self.next_refresh=std::time::Instant::now();self.persist_accounts();}}});}
ui.add_space(8.);ui.separator();ui.heading(tr("Wydajność"));centered_control(ui,|ui|{egui::ComboBox::from_id_salt("Profil").width(240.).selected_text([tr("Najwięcej FPS"),tr("Rywalizacja"),tr("Zbalansowany"),tr("Własny")][self.cfg.profile.min(3)]).show_ui(ui,|ui|{for(i,t)in [tr("Najwięcej FPS"),tr("Rywalizacja"),tr("Zbalansowany"),tr("Własny")].iter().enumerate(){ui.selectable_value(&mut self.cfg.profile,i,*t);}});});ui.label(if self.cfg.smart_ram{format!("{} · ≤ {} GB",tr("RAM: automatycznie"),self.cfg.ram)}else{format!("RAM: {} GB",self.cfg.ram)});if self.cfg.fabric||self.cfg.quilt||self.cfg.forge||self.cfg.neo{ui.label("Venbu FPS Pack · automatyczny");}else{ui.label("Vanilla · bez paczki modów FPS");}
});
 });
 if before!=self.cfg.key()||before_profile!=self.cfg.profile{self.reset_mods();self.save();}
 ui.add_space(4.);if ui.add_enabled(self.work.is_none(),egui::Checkbox::new(&mut self.cfg.core.safe_mode,"Tryb awaryjny Core (diagnostyka startu)")).on_hover_text("Wyłącza hooki Venbu Core, agent JVM i ZGC na czas testu. Nie usuwa modów ani ustawień gry. Najpierw zamknij poprzedni proces Minecraft.").changed(){self.save();}


 }
 fn begin_microsoft_login(&mut self,ctx:&egui::Context){
  if !self.session_idle()||self.mod_scan.is_some()||self.cfg.client_id.trim().is_empty(){return}
  let id=self.cfg.client_id.clone();let remember=self.cfg.remember_accounts;let(tx,rx)=mpsc::channel();self.work=Some(rx);let cancel=std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));self.login_cancel=Some(cancel.clone());self.status="Przygotowywanie logowania Microsoft…".into();let ctx=ctx.clone();std::thread::spawn(move||{match engine::login(&id,remember,|s|{let _=tx.send(Event::Status(s));ctx.request_repaint();},|d|{let _=tx.send(Event::Browser(d));ctx.request_repaint();},&cancel){Ok(a)=>{let _=tx.send(Event::Login(a));},Err(e)=>{let _=tx.send(Event::Done(Err(e.to_string()),false));}}ctx.request_repaint();});
 }
 fn maybe_renew(&mut self,ctx:&egui::Context){
  if !self.cfg.remember_accounts||self.update_ack.is_some()||self.update_busy||self.work.is_some()||self.rx.is_some()||self.mod_scan.is_some(){return}
  let Some(account)=self.account.as_ref().filter(|a|a.renewable())else{return};
  let now=std::time::Instant::now();
  if !account.needs_refresh(){ctx.request_repaint_after(account.expires.saturating_duration_since(now).saturating_sub(std::time::Duration::from_secs(300)).min(std::time::Duration::from_secs(60)));return}
  if now<self.next_refresh{ctx.request_repaint_after(self.next_refresh.saturating_duration_since(now));return}
  let old=account.clone();let uuid=old.uuid.clone();let id=self.cfg.client_id.clone();let(tx,rx)=mpsc::channel();self.work=Some(rx);self.status=tr("Odnawianie sesji Microsoft…").into();let ctx=ctx.clone();
  std::thread::spawn(move||{let result=engine::refresh_account(&id,&old);let _=tx.send(Event::Refreshed(uuid,result));ctx.request_repaint();});
 }
 fn persist_accounts(&mut self){
  let result=if self.cfg.remember_accounts{account_vault::save(&base(),&self.cfg.client_id,&self.accounts)}else{for a in &mut self.accounts{a.refresh_token=None;}if let Some(a)=self.account.as_mut(){a.refresh_token=None;}account_vault::clear(&base())};
  if result.is_err(){self.status="Could not update secure account storage".into();}
 }
 fn library_view(&mut self,rows:&std::sync::Arc<Vec<mod_library::ModFile>>,dir:&Path)->std::sync::Arc<mod_library::LibraryView>{
  let query=self.mod_search.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
  let current=&self.cfg.mc;
  if let Some(view)=&self.mod_view{if view.matches_scoped(rows,dir,&query,self.mod_filter,Some(current.as_str()),current){return view.clone()}}
  let groups=self.mod_view.as_ref().and_then(|v|v.reusable_groups(rows,dir,current));
  let view=std::sync::Arc::new(mod_library::LibraryView::current_only(rows.clone(),dir,&query,self.mod_filter,current,groups));
  self.mod_view=Some(view.clone());view
 }
 fn reset_mods(&mut self){self.mod_view=None;self.folder_cache=None;self.mod_sets.clear();self.overlaps.clear();self.mod_cache=None;self.mod_scan=None;self.mod_error=None;self.mod_search.clear();self.mod_page=0;self.mod_filter=0;}
}
// Re-running Smart Repair must replace the report, not embed it recursively.
fn original_launch_error(status:&str)->String{
 let original=if status.starts_with("SMART REPAIR\n"){status.rsplit("\nPIERWOTNY BŁĄD\n").next().unwrap_or(status).split("\n\nANALIZA MODÓW\n").next().unwrap_or(status)}else{status};
 original.chars().take(16384).collect()
}
#[cfg(test)]mod diagnostic_repeat_tests{use super::*;#[test]fn repeated_reports_keep_only_the_original_error(){let first="Sprawdzanie zgodności modów: invalid TOML";let mut text=first.to_owned();for _ in 0..30{text=format!("SMART REPAIR\nMinecraft: 1.21.4\n\nPIERWOTNY BŁĄD\n{}\n\nANALIZA MODÓW\nreport",original_launch_error(&text));}assert_eq!(original_launch_error(&text),first);assert_eq!(text.matches("SMART REPAIR").count(),1);}}
#[cfg(test)]mod instance_binding_tests{
 use super::*;
 #[test]fn imported_folder_survives_loader_version_and_settings(){let mut c=Config::default();let p=PathBuf::from("test-import");c.set_active(p.clone());c.mc="1.21".into();c.fabric=false;c.forge=true;assert_eq!(c.active(),p);let c:Config=serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();assert_eq!(c.active(),p);}
 #[test]fn import_names_and_forgetting_survive_restart(){
  let root=std::env::temp_dir().join(format!("venbu-folder-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let p=root.join("import-test");std::fs::create_dir_all(p.join("mods")).unwrap();
  std::fs::write(p.join("mods/a.jar"),b"unchanged").unwrap();
  let p=p.canonicalize().unwrap();
  let mut c=Config::default();c.set_active(p.clone());c.rename_folder(&p,"  Practice  ").unwrap();
  assert!(c.rename_folder(&p," ").is_err());assert!(c.rename_folder(&p,"a\nb").is_err());
  let mut c:Config=serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
  assert_eq!(c.label(&p),"Practice");assert_eq!(c.remembered_at(&root),vec![p.clone()]);
  c.forget_folder(&p);assert_ne!(c.active(),p);assert!(c.remembered_at(&root).is_empty());
  let mut c:Config=serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
  assert!(c.remembered_at(&root).is_empty());assert_eq!(std::fs::read(p.join("mods/a.jar")).unwrap(),b"unchanged");
  c.set_active(p.clone());assert_eq!(c.remembered_at(&root),vec![p]);std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn legacy_import_label_is_displayed_as_venbu(){let mut c=Config::default();let p=PathBuf::from("legacy-test");c.rename_folder(&p,"Ogulniega Minecraft").unwrap();assert_eq!(c.label(&p),"Venbu Launcher");c.rename_folder(&p,"Ogulniega · 1.21.4").unwrap();assert_eq!(c.label(&p),"Venbu Launcher · 1.21.4");c.rename_folder(&p,"My own profile").unwrap();assert_eq!(c.label(&p),"My own profile");}
 #[test]fn default_selection_preserves_previous_folders(){
  let mut c=Config::default();let first=PathBuf::from("test-folder-a");let second=PathBuf::from("test-folder-b");
  c.set_active(first.clone());c.set_active(second.clone());c.select_default();
  assert!(c.selected_folder.is_none());assert!(!c.instances.contains_key(&c.key()));
  assert!(c.known_folders.contains(&first));assert!(c.known_folders.contains(&second));
 }

}
fn create_app(ctx:&egui::Context,cfg:Config,accounts:Vec<engine::Account>,status:String,install_anchor:Option<Result<updater::InstallAnchor,String>>,update_ack:Option<String>)->App{
 let logo=ctx.load_texture("venbu-mark",egui::ColorImage::from_rgba_unmultiplied([96,96],&branding::rgba(96)),egui::TextureOptions::LINEAR);
 let hero_art=hero_artwork::texture(ctx);
 let grass_art=ui_shell::artwork(ctx,"venbu-grass",include_str!("grass-art.b64"),image::ImageFormat::Png);
 let account=accounts.first().cloned();let changelog_open=changelog::should_show(&cfg.last_seen_changelog);App{onboarding:Default::default(),notifications:Default::default(),custom_hero:theme::load_hero(ctx).ok(),changelog_open,changelog_all:false,dashboard:Default::default(),import_result:None,sessions:Default::default(),prepared_packs:None,prepared_nested:None,settings_page:0,folder_page:0,sets_page:0,status_page:0,install_anchor,update_ack:update_ack.map(|id|(id,std::time::Instant::now())),accounts,login_cancel:None,login_browser:None,next_refresh:std::time::Instant::now(),mod_view:None,mod_context:None,folder_cache:None,folder_edit:None,folder_remove:None,settings_error:None,status_open:false,foreign_repair:None,launch_diagnostic:None,mod_error:None,mod_sets:Vec::new(),overlaps:Vec::new(),mod_search:String::new(),mod_page:0,mod_section:0,mod_filter:0,mod_catalog:Default::default(),repair:Default::default(),performance_view:Default::default(),sync_bundle:Default::default(),mod_scan:None,mod_cache:None,logo,hero_art,grass_art,versions:["1.21.4","1.21.3","1.21.2","1.21.1","1.21","1.20.6"].into_iter().map(|v|(v.into(),"release".into())).collect(),catalog_rx:None,version_query:String::new(),snapshots:false,account,launch_clock:None,launch_history:Default::default(),work:None,cfg,tab:0,status,pending_update:None,installed_update:None,update_check_rx:None,update_notice:String::new(),update_auto_pending:false,update_busy:false,rx:None,import_name:None}
}
fn main()->eframe::Result {let args=std::env::args().skip(1).collect::<Vec<_>>();if args.first().is_some_and(|a|a=="--manual-rollback"){std::process::exit(if updater::manual_rollback().is_ok(){0}else{1})}if args.first().is_some_and(|a|a=="--update-supervisor"){std::process::exit(if updater::supervise(&args[1..]).is_ok(){0}else{1})}let update_ack=if args.len()==2&&args[0]=="--update-child"&&updater::valid_ack(&args[1]){Some(args[1].clone())}else{None};let install_anchor=update_ack.as_ref().map(|_|updater::capture_install_anchor().map_err(|e|e.to_string()));let rolled_back=args.first().is_some_and(|a|a=="--rollback-return");if args.first().is_some_and(|a|a=="--update-persistence-self-test"){std::process::exit(if updater::persistence_self_test().is_ok(){0}else{1})}if std::env::args_os().any(|a|a=="--self-test"){std::process::exit(if selftest::run().is_ok(){0}else{1})}let guard=if update_ack.is_some()||rolled_back{singleton::acquire_ui_for_handover()}else{singleton::acquire()};let Some(_guard)=guard else{return Ok(())};let (mut cfg,notice)=settings::load::<Config>(&base());cfg.normalize();eframe::run_native("Venbu Launcher",eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_decorations(false).with_resizable(true).with_inner_size([1580.,960.]).with_min_inner_size([1080.,700.]).with_icon(std::sync::Arc::new(egui::IconData{rgba:branding::rgba(64),width:64,height:64})),..Default::default()},Box::new(move|cc|{apply_config_theme(&cc.egui_ctx,&cfg);cc.egui_ctx.set_zoom_factor(cfg.ui_zoom);let (accounts,account_notice)=if cfg.remember_accounts{match account_vault::load(&base(),&cfg.client_id){Ok(a) if a.is_empty()=>(a,Some("Brak ważnej zapisanej sesji Minecraft. Zaloguj się ponownie.".to_owned())),Ok(a)=>(a,None),Err(_)=>(vec![],Some("Nie można odczytać zaszyfrowanej sesji Minecraft. Dane nie zostały usunięte.".to_owned()))}}else{(vec![],None)};let status=if rolled_back{"Przywrócono poprzednią wersję po nieudanej aktualizacji.".into()}else{notice.or(account_notice).unwrap_or_default()};let mut app=create_app(&cc.egui_ctx,cfg,accounts,status,install_anchor,update_ack);singleton::listen(cc.egui_ctx.clone(),app.sessions.clone());app.refresh_catalog();if !rolled_back&&app.update_ack.is_none()&&!distribution::store_managed(){app.check_updates(&cc.egui_ctx);}Ok(Box::new(app))}))}

// Preserve the user's preferred scale but fit a complete no-scroll page to
// the actual available viewport, including Windows DPI changes.
#[cfg(test)]mod game_return_settings_tests{use super::*;#[test]fn defaults_on_and_preserved_for_old_configs(){let old:Config=serde_json::from_str("{}").unwrap();assert!(old.reopen_after_game);assert!(old.close);let mut cfg=old;cfg.reopen_after_game=false;let new:Config=serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();assert!(!new.reopen_after_game);assert!(new.close);}}
fn fitted_zoom(preferred:f32,width:f32,height:f32)->f32{
 if !width.is_finite()||!height.is_finite()||width<=0.||height<=0.{return preferred}
 preferred.min(width/1480.).min(height/900.).max(0.5)
}
#[cfg(test)]mod compact_layout_tests{use super::*;#[test]fn zoom_fits_small_windows_without_changing_preference(){assert_eq!(fitted_zoom(1.,1580.,960.),1.);assert!(fitted_zoom(1.3,1080.,700.)<=1080./1480.);assert!(fitted_zoom(1.3,1080.,700.)<=700./900.);assert_eq!(fitted_zoom(0.85,2560.,1440.),0.85);assert_eq!(fitted_zoom(1.3,1920.,1080.),1.2);assert_eq!(fitted_zoom(1.3,2560.,1440.),1.3);}}
fn apply_config_theme(ctx:&egui::Context,cfg:&Config){
 configure_theme(ctx,cfg.theme);
 theme::set_accent(ctx,cfg);
 let mut style=(*ctx.style()).clone();style.animation_time=if cfg.reduce_motion{0.0}else{0.12};ctx.set_style(style);
 theme::set_motion(ctx,!cfg.reduce_motion);
 if cfg.theme==4{let mut style=(*ctx.style()).clone();let v=&mut style.visuals;let dark=cfg.theme_background.map(|x|x.min(48));let accent=cfg.theme_accent.map(|x|x.max(48));v.panel_fill=egui::Color32::from_rgb(dark[0],dark[1],dark[2]);v.window_fill=v.panel_fill.gamma_multiply(1.3);v.extreme_bg_color=v.panel_fill.gamma_multiply(0.7);v.selection.bg_fill=egui::Color32::from_rgb(accent[0]/3,accent[1]/3,accent[2]/3);v.widgets.hovered.bg_fill=v.selection.bg_fill;v.widgets.hovered.weak_bg_fill=v.selection.bg_fill;v.widgets.active.bg_fill=v.selection.bg_fill;v.widgets.active.weak_bg_fill=v.selection.bg_fill;ctx.set_style(style);}
}
fn configure_theme(ctx:&egui::Context,theme:u8){
 ctx.set_theme(egui::ThemePreference::Dark);
 theme::set_preset_accent(ctx,theme);
 let mut style=(*ctx.style()).clone();
 style.animation_time=0.12;
 style.spacing.item_spacing=egui::vec2(9.,6.);
 style.text_styles.insert(egui::TextStyle::Body,egui::FontId::proportional(15.));
 style.text_styles.insert(egui::TextStyle::Button,egui::FontId::proportional(14.));
 style.text_styles.insert(egui::TextStyle::Heading,egui::FontId::proportional(23.));
 style.text_styles.insert(egui::TextStyle::Small,egui::FontId::proportional(12.));
 style.spacing.window_margin=egui::Margin::same(18);
 style.spacing.button_padding=egui::vec2(10.,5.);
 style.spacing.interact_size.y=35.;
 let mut v=egui::Visuals::dark();
 v.override_text_color=None;
 v.widgets.noninteractive.fg_stroke.color=egui::Color32::from_rgb(234,236,240);
 v.widgets.inactive.fg_stroke.color=egui::Color32::from_rgb(235,238,244);
 v.widgets.hovered.fg_stroke.color=egui::Color32::from_rgb(255,244,208);
 v.widgets.active.fg_stroke.color=egui::Color32::from_rgb(255,244,208);
 v.widgets.open.fg_stroke.color=egui::Color32::from_rgb(235,238,244);
 v.panel_fill=egui::Color32::from_rgb(17,19,23);
 v.window_fill=egui::Color32::from_rgb(25,28,34);
 v.extreme_bg_color=egui::Color32::from_rgb(12,14,18);
 v.selection.bg_fill=egui::Color32::from_rgb(100,77,0);
 v.widgets.inactive.bg_fill=egui::Color32::from_rgb(31,32,35);v.widgets.inactive.bg_stroke=egui::Stroke::new(1.,egui::Color32::from_rgb(45,47,51));
 v.widgets.inactive.weak_bg_fill=egui::Color32::from_rgb(35,37,41);
 v.widgets.hovered.bg_fill=egui::Color32::from_rgb(47,51,58);
 v.widgets.hovered.weak_bg_fill=egui::Color32::from_rgb(47,51,58);
 v.widgets.active.bg_fill=egui::Color32::from_rgb(91,74,14);
 v.widgets.active.weak_bg_fill=egui::Color32::from_rgb(91,74,14);
 v.widgets.open.bg_fill=egui::Color32::from_rgb(35,37,41);v.widgets.open.weak_bg_fill=v.widgets.open.bg_fill;
 for w in [&mut v.widgets.inactive,&mut v.widgets.hovered,&mut v.widgets.active,&mut v.widgets.open] {w.corner_radius=egui::CornerRadius::same(6);}
 if theme!=0{
  let (selection,hover,active)=match theme{1=>((38,78,129),(34,57,88),(40,75,116)),2=>((85,49,126),(58,39,79),(76,50,106)),_=>((26,91,67),(29,65,52),(34,88,68))};
  let color=|(r,g,b)|egui::Color32::from_rgb(r,g,b);
  v.selection.bg_fill=color(selection);
  let (panel,window)=match theme{1=>((15,22,32),(25,35,49)),2=>((24,17,32),(35,26,47)),3=>((15,25,23),(24,38,33)),_=>((17,18,20),(26,27,30))};v.panel_fill=color(panel);v.window_fill=color(window);v.extreme_bg_color=v.panel_fill.gamma_multiply(0.7);
  v.widgets.hovered.bg_fill=color(hover);v.widgets.hovered.weak_bg_fill=color(hover);
  v.widgets.active.bg_fill=color(active);v.widgets.active.weak_bg_fill=color(active);
 }
 style.visuals=v;
 ctx.set_style(style);
}

// Reserve a centered, fixed-width row for controls whose internal layout is horizontal.
fn centered_control(ui:&mut egui::Ui,add:impl FnOnce(&mut egui::Ui)){
 let width=ui.available_width().min(240.);ui.allocate_ui_with_layout(egui::vec2(width,34.),egui::Layout::left_to_right(egui::Align::Center),|ui|{ui.set_max_width(width);add(ui);});
}


#[cfg(test)]mod language_settings_tests{use super::*;#[test]fn legacy_config_and_roundtrip(){let mut c:Config=serde_json::from_str("{}").unwrap();assert_eq!(c.language,i18n::Language::En);c.language=i18n::Language::De;let restored:Config=serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();assert_eq!(restored.language,i18n::Language::De);}}

impl App{

}

#[cfg(test)]mod isolated_instance_tests{use super::*;#[test]fn keeps_selected_import_per_version(){let mut c=Config::default();c.isolate_versions=true;let p=PathBuf::from("first-version");c.set_active(p.clone());c.mc="1.21".into();assert_ne!(c.active(),p);c.mc="1.21.4".into();assert_eq!(c.active(),p);}}

#[cfg(test)]mod removed_discord_settings_tests{use super::*;#[test]fn legacy_config_ignores_removed_discord_fields(){let c:Config=serde_json::from_value(serde_json::json!({"discord_rpc":true,"discord_app_id":"123456789012345678","mc":"1.21.3"})).unwrap();assert_eq!(c.mc,"1.21.3");let out=serde_json::to_value(c).unwrap();assert!(out.get("discord_rpc").is_none());assert!(out.get("discord_app_id").is_none());}}

#[cfg(test)]mod cleanup_config_tests{use super::*;#[test]fn removed_manual_controls_use_automatic_defaults(){let mut c=Config::default();c.apply_profile_on_launch=true;c.zgc=true;c.core.target_fps=240;c.core.safe_mode=true;c.mc="..".into();c.normalize();assert!(!c.apply_profile_on_launch);assert!(!c.zgc);assert_eq!(c.core.target_fps,0);assert!(c.core.safe_mode);assert_eq!(c.mc,"1.21.4");}}

 // Prefer the most recent abnormal exit to a clean exit in the same queued batch.
 // The per-session diagnostic files remain on disk.
fn select_session_report(mut ended:Vec<sessions::Ended>)->Option<sessions::Ended>{
 let index=ended.iter().rposition(|e|!matches!(&e.result,Ok(true))).or_else(||ended.len().checked_sub(1))?;
 Some(ended.remove(index))
}
#[cfg(test)]mod session_report_tests{
 use super::*;
 fn event(name:&str,result:guardian::GameExit)->sessions::Ended{sessions::Ended{dir:PathBuf::from(name),result}}
 #[test]fn retains_failure_when_clean_session_exits_later(){
  let report=select_session_report(vec![event("crash",Ok(false)),event("clean",Ok(true))]).unwrap();
  assert_eq!(report.dir,PathBuf::from("crash"));assert!(matches!(report.result,Ok(false)));
 }
 #[test]fn newest_failure_or_latest_clean_exit_is_reported(){
  let report=select_session_report(vec![event("old",Ok(false)),event("new",Err("monitor failed".into())),event("clean",Ok(true))]).unwrap();
  assert_eq!(report.dir,PathBuf::from("new"));assert!(report.result.is_err());
  assert_eq!(select_session_report(vec![event("first",Ok(true)),event("last",Ok(true))]).unwrap().dir,PathBuf::from("last"));
  assert!(select_session_report(vec![]).is_none());
 }
}

fn next_worker_event(rx:&mpsc::Receiver<Event>,ctx:&egui::Context)->Result<Event,mpsc::TryRecvError>{
 let mut current=rx.try_recv()?;
 // Only replace progress. Never read past a result, account prompt or error.
 for _ in 1..64{
  if !matches!(&current,Event::Status(_)){return Ok(current)}
  match rx.try_recv(){
   Ok(event)=>current=event,
   Err(mpsc::TryRecvError::Empty)=>return Ok(current),
   Err(e)=>return Err(e)
  }
 }
 ctx.request_repaint();
 Ok(current)
}
#[cfg(test)]
mod worker_queue_tests{
 use super::*;
 #[test]fn results_keep_their_order(){
  let ctx=egui::Context::default();let(tx,rx)=mpsc::channel();
  for i in 0..15{tx.send(Event::Status(i.to_string())).unwrap();}
  tx.send(Event::Done(Err("test".into()),false)).unwrap();
  tx.send(Event::Status("next".into())).unwrap();
  assert!(matches!(next_worker_event(&rx,&ctx),Ok(Event::Done(Err(e),false)) if e=="test"));
  assert!(matches!(next_worker_event(&rx,&ctx),Ok(Event::Status(s)) if s=="next"));
 }
 #[test]fn bursts_are_bounded(){
  let ctx=egui::Context::default();let(tx,rx)=mpsc::channel();
  for i in 0..90{tx.send(Event::Status(i.to_string())).unwrap();}
  assert!(matches!(next_worker_event(&rx,&ctx),Ok(Event::Status(s)) if s=="63"));
  assert!(matches!(next_worker_event(&rx,&ctx),Ok(Event::Status(s)) if s=="89"));
  drop(tx);assert!(matches!(next_worker_event(&rx,&ctx),Err(mpsc::TryRecvError::Disconnected)));
 }
}

fn pending_window_report(milestones:&[(usize,std::time::Duration)],pl:bool)->String{
 let mut message=if pl{
  String::from("Minecraft nadal działa. Nie potwierdzono responsywnego okna. Nie uruchamiaj drugiej kopii.\n")
 }else{
  String::from("Minecraft is still running. No responsive game window was confirmed. Do not start a second copy.\n")
 };
 let last=milestones.iter().rev().find_map(|&(i,t)|engine::GAME_MARKERS.get(i).map(|&(_,polish,english)|(if pl{polish}else{english},t)));
 match last{
  Some((label,t))=>message.push_str(&format!("{} · {label} (+{:.1} s)",if pl{"Ostatni wykryty etap"}else{"Last detected stage"},t.as_secs_f64())),
  None=>message.push_str(if pl{"Brak rozpoznanych etapów w logu gry."}else{"No recognized startup stages in the game log."})
 }
 message.push_str(if pl{"\nLog w folderze sesji: venbu-game.log"}else{"\nSession log: venbu-game.log"});
 message
}
#[test]
fn legacy_class_cache_setting_is_ignored(){
 let cfg:Config=serde_json::from_str(r#"{"play_cds":true,"warm_start":true}"#).unwrap();
 assert!(cfg.warm_start);
 assert!(serde_json::to_value(cfg).unwrap().get("play_cds").is_none());
}
#[test]
fn pending_window_reports_last_observation_without_claiming_success(){
 let t=std::time::Duration::from_secs(68);
 let pl=pending_window_report(&[(0,t),(4,t),(99,t)],true);
 assert!(pl.contains("LWJGL")&&pl.contains("68.0")&&pl.contains("venbu-game.log"));
 assert!(pending_window_report(&[],false).contains("No recognized"));
}
struct LaunchMeasurement{
 parallel:bool,mc:String,total:std::time::Duration,
 stages:Vec<(&'static str,std::time::Duration)>,milestones:Vec<(usize,std::time::Duration)>,confirmed:bool
}
fn launch_history_panel(ui:&mut egui::Ui,records:&std::collections::VecDeque<LaunchMeasurement>,pl:bool){
 if records.is_empty(){return}
 ui.collapsing(if pl{"Czasy uruchamiania · GRAJ / GRAJ+"}else{"Launch times · PLAY / PLAY+"},|ui|{
  ui.small(if pl{"Ostatnie starty od otwarcia Venbu. Czas do wykrycia okna gry, bez oczekiwania na wejście do świata."}else{"Launches since opening Venbu. Time to window detection, excluding world entry."});
  ui.horizontal_wrapped(|ui|{
   for parallel in [false,true]{
    let mut times=records.iter().filter(|r|r.parallel==parallel&&r.confirmed&&r.mc==records[0].mc).map(|r|r.total.as_secs_f64()).collect::<Vec<_>>();
    if times.is_empty(){continue}
    let latest=times[0];times.sort_by(f64::total_cmp);let n=times.len();
    let median=(times[n/2]+times[(n-1)/2])*0.5;
    let mode=if pl{"GRAJ"}else{"PLAY"};let plus=if parallel{"+"}else{""};
    egui::Frame::new().fill(ui.visuals().faint_bg_color).corner_radius(8).inner_margin(10).show(ui,|ui|{
     ui.strong(format!("{mode}{plus}   ·   {}",records[0].mc));
     ui.label(egui::RichText::new(format!("{latest:.2} s")).size(23.).strong().color(ui_shell::GOLD));
     ui.small(format!("{} {median:.2} s   ·   n = {n}",if pl{"Mediana"}else{"Median"}));
    });
   }
  });
  for (i,row) in records.iter().enumerate(){
   let mode=match(pl,row.parallel){(true,true)=>"GRAJ+",(true,false)=>"GRAJ",(false,true)=>"PLAY+",_=>"PLAY"};
   let title=if row.confirmed{format!("{mode}  ·  {}  ·  {:.2} s",row.mc,row.total.as_secs_f64())}
    else{format!("{mode}  ·  {}  ·  {}",row.mc,if pl{"Nie potwierdzono okna"}else{"Window unconfirmed"})};
   ui.push_id(i,|ui|{ui.collapsing(title,|ui|{
    for (name,duration) in &row.stages{
     let ratio=duration.as_secs_f32()/row.total.as_secs_f32().max(0.001);
     ui.label(format!("{name}  ·  {:.2} s",duration.as_secs_f64()));
     ui.add(egui::ProgressBar::new(ratio.clamp(0.,1.)).desired_width(ui.available_width()));
     if matches!(*name,"Okno Minecraft"|"Tryb odzyskiwania")&&!row.milestones.is_empty()&&(*name=="Tryb odzyskiwania"||!row.stages.iter().any(|(n,_)|*n=="Tryb odzyskiwania")){
      ui.small(if pl{"Od startu procesu · przybliżony czas wykrycia w logu"}else{"Since process start · approximate log detection time"});
      let mut last=0.0f64;
      for &(i,at) in &row.milestones{
       let (_,polish,english)=engine::GAME_MARKERS[i];
       let now=at.as_secs_f64();
       ui.small(format!("+{now:.1} s  ·  {}   (Δ {:.1} s)",if pl{polish}else{english},(now-last).max(0.)));
       last=now;
      }
     }
    }
   });});
  }
 });
}

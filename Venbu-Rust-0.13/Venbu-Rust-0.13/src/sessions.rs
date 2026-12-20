//! Shared lifecycle for all Minecraft processes. No new launcher is spawned.
use eframe::egui;
use std::{path::PathBuf,sync::{Arc,Mutex,mpsc},time::Duration};
pub struct Ended{pub dir:PathBuf,pub result:crate::guardian::GameExit}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]enum Visibility{Show,Hide}
#[derive(Default)]struct State{active:usize,preparing:bool,hidden:bool,reopen:bool,ended:Vec<Ended>,visibility:Option<Visibility>}
impl State{
 fn begin(&mut self)->bool{self.preparing=true;self.active>0}
 fn registered(&mut self,hide:bool,reopen:bool){self.active+=1;self.preparing=false;if hide{self.hide(reopen);}}
 fn hide(&mut self,reopen:bool){self.hidden=true;self.reopen=reopen;self.visibility=Some(Visibility::Hide);}
 fn show(&mut self){self.hidden=false;self.visibility=Some(Visibility::Show);}
 fn should_restore(&mut self)->bool{if self.active==0&&!self.preparing&&self.hidden&&self.reopen{self.show();true}else{false}}
 fn finished(&mut self)->bool{self.active=self.active.saturating_sub(1);self.should_restore()}
 fn failed(&mut self)->bool{self.preparing=false;self.should_restore()}
}
#[derive(Default,Clone)]pub struct Group(Arc<Mutex<State>>);
fn wake(ctx:&egui::Context){crate::guardian::restore_launcher_window();ctx.request_repaint();}
impl Group{
 pub fn hidden(&self)->bool{self.0.lock().unwrap().hidden}
 pub fn active(&self)->usize{self.0.lock().unwrap().active}
 pub fn preparing(&self)->bool{self.0.lock().unwrap().preparing}
 pub fn begin(&self)->bool{self.0.lock().unwrap().begin()}
 pub fn failed(&self,ctx:&egui::Context){let restore={self.0.lock().unwrap().failed()};if restore{wake(ctx);}}
 pub fn show(&self,ctx:&egui::Context){{self.0.lock().unwrap().show();}wake(ctx);}
 pub fn hide(&self,ctx:&egui::Context,reopen:bool){{let mut s=self.0.lock().unwrap();if s.active>0{s.hide(reopen);}}self.apply_visibility(ctx);}
 // Only the UI thread sends viewport commands. The native async wake is used
 // by workers so the UI can process pending events even when hidden.
 pub fn apply_visibility(&self,ctx:&egui::Context){
  let pending={self.0.lock().unwrap().visibility.take()};
  match pending{
   Some(Visibility::Show)=>{ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));ctx.send_viewport_cmd(egui::ViewportCommand::Focus);},
   Some(Visibility::Hide)=>{if !crate::guardian::hide_launcher_window(){ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));}},
   None=>{}
  }
 }
 pub fn register(&self,ctx:&egui::Context,dir:PathBuf,watch:mpsc::Receiver<crate::guardian::GameExit>,hide:bool,reopen:bool){
  {self.0.lock().unwrap().registered(hide,reopen);}self.apply_visibility(ctx);
  let group=self.clone();let ctx=ctx.clone();
  std::thread::spawn(move||{
   let result=watch.recv().unwrap_or_else(|_|Err("Utracono monitor procesu Minecraft".into()));
   if result.is_err(){while crate::guardian::ensure_game_stopped(&dir).is_err(){std::thread::sleep(Duration::from_secs(2));}}
   let restore={let mut s=group.0.lock().unwrap();s.ended.push(Ended{dir,result});s.finished()};
   if restore{wake(&ctx);}else{ctx.request_repaint();}
  });
 }
 pub fn drain(&self)->Vec<Ended>{std::mem::take(&mut self.0.lock().unwrap().ended)}
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn final_exit_only(){let mut s=State::default();assert!(!s.begin());s.registered(true,true);assert!(s.begin());s.registered(true,true);assert!(s.begin());s.registered(true,true);assert!(!s.finished());assert!(!s.finished());assert!(s.finished());assert!(!s.should_restore());assert_eq!(s.visibility,Some(Visibility::Show));}
 #[test]fn preparing_counts_until_success_or_failure(){let mut s=State::default();s.begin();s.registered(true,true);assert!(s.begin());assert!(!s.finished());assert!(s.failed());assert_eq!(s.active,0);}
 #[test]fn monitor_channels_count_independently(){let ctx=egui::Context::default();let g=Group::default();let (a,ar)=mpsc::channel();let(b,br)=mpsc::channel();assert!(!g.begin());g.register(&ctx,PathBuf::from("first"),ar,false,true);assert!(g.begin());g.register(&ctx,PathBuf::from("second"),br,false,true);assert_eq!(g.active(),2);a.send(Ok(true)).unwrap();let wait=|expected|{let deadline=std::time::Instant::now()+Duration::from_secs(3);while g.active()!=expected&&std::time::Instant::now()<deadline{std::thread::sleep(Duration::from_millis(10));}assert_eq!(g.active(),expected);};wait(1);let ended=g.drain();assert_eq!(ended.len(),1);assert_eq!(ended[0].dir,PathBuf::from("first"));b.send(Ok(false)).unwrap();wait(0);let ended=g.drain();assert_eq!(ended.len(),1);assert_eq!(ended[0].dir,PathBuf::from("second"));assert!(matches!(ended[0].result,Ok(false)));}
 #[test]fn manual_restore_and_disabled_reopen(){let mut s=State::default();s.begin();s.registered(true,true);s.show();assert!(!s.finished());s.begin();s.registered(true,false);assert!(!s.finished());assert!(s.hidden);}
 #[test]fn newest_visibility_wins(){let mut s=State::default();s.begin();s.registered(true,true);s.show();assert_eq!(s.visibility,Some(Visibility::Show));s.hide(true);assert_eq!(s.visibility,Some(Visibility::Hide));assert!(s.finished());assert_eq!(s.visibility,Some(Visibility::Show));}
}

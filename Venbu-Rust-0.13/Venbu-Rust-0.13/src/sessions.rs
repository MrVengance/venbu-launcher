//! Shared lifecycle for all Minecraft processes. No new launcher is spawned.
use eframe::egui;
use std::{path::PathBuf,sync::{Arc,Mutex,mpsc},time::Duration};
pub struct Ended{pub dir:PathBuf,pub result:crate::guardian::GameExit}
#[derive(Default)]struct State{active:usize,preparing:bool,hidden:bool,reopen:bool,ended:Vec<Ended>}
impl State{
 fn begin(&mut self)->bool{self.preparing=true;self.active>0}
 fn registered(&mut self,hide:bool,reopen:bool){self.active+=1;self.preparing=false;if hide{self.hidden=true;self.reopen=reopen;}}
 fn should_restore(&mut self)->bool{if self.active==0&&!self.preparing&&self.hidden&&self.reopen{self.hidden=false;true}else{false}}
 fn finished(&mut self)->bool{self.active=self.active.saturating_sub(1);self.should_restore()}
 fn failed(&mut self)->bool{self.preparing=false;self.should_restore()}
}
#[derive(Default,Clone)]pub struct Group(Arc<Mutex<State>>);
fn restore(ctx:&egui::Context){crate::guardian::restore_launcher_window();ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));ctx.send_viewport_cmd(egui::ViewportCommand::Focus);ctx.request_repaint();}
fn hide_window(ctx:&egui::Context){if !crate::guardian::hide_launcher_window(){ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));}}
impl Group{
 pub fn active(&self)->usize{self.0.lock().unwrap().active}
 pub fn preparing(&self)->bool{self.0.lock().unwrap().preparing}
 pub fn begin(&self)->bool{self.0.lock().unwrap().begin()}
 pub fn failed(&self,ctx:&egui::Context){let mut s=self.0.lock().unwrap();if s.failed(){restore(ctx);}}
 pub fn show(&self,ctx:&egui::Context){let mut s=self.0.lock().unwrap();s.hidden=false;restore(ctx);}
 pub fn hide(&self,ctx:&egui::Context,reopen:bool){let mut s=self.0.lock().unwrap();if s.active>0{s.hidden=true;s.reopen=reopen;hide_window(ctx);}}
 pub fn register(&self,ctx:&egui::Context,dir:PathBuf,watch:mpsc::Receiver<crate::guardian::GameExit>,hide:bool,reopen:bool){
  {let mut s=self.0.lock().unwrap();s.registered(hide,reopen);if hide{hide_window(ctx);}}
  let group=self.clone();let ctx=ctx.clone();
  std::thread::spawn(move||{
   let result=watch.recv().unwrap_or_else(|_|Err("Utracono monitor procesu Minecraft".into()));
   // A monitor failure does not establish that the JVM has exited.
   if result.is_err(){while crate::guardian::ensure_game_stopped(&dir).is_err(){std::thread::sleep(Duration::from_secs(2));}}
   let mut s=group.0.lock().unwrap();s.ended.push(Ended{dir,result});if s.finished(){restore(&ctx);}ctx.request_repaint();
  });
 }
 pub fn drain(&self)->Vec<Ended>{std::mem::take(&mut self.0.lock().unwrap().ended)}
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn final_exit_only(){let mut s=State::default();assert!(!s.begin());s.registered(true,true);assert!(s.begin());s.registered(true,true);assert!(s.begin());s.registered(true,true);assert!(!s.finished());assert!(!s.finished());assert!(s.finished());assert!(!s.should_restore());}
 #[test]fn preparing_counts_until_success_or_failure(){let mut s=State::default();s.begin();s.registered(true,true);assert!(s.begin());assert!(!s.finished());assert!(s.failed());assert_eq!(s.active,0);}
 #[test]fn manual_restore_and_disabled_reopen(){let mut s=State::default();s.begin();s.registered(true,true);s.hidden=false;assert!(!s.finished());s.begin();s.registered(true,false);assert!(!s.finished());assert!(s.hidden);}
}

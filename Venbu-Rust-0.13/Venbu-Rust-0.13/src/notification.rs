//! Session-only status history. No log files, credentials or background telemetry.
use super::{App,egui};
#[derive(Default)]pub struct History{pub open:bool,entries:std::collections::VecDeque<String>,previous:String}
impl History{
 pub fn len(&self)->usize{self.entries.len()}
 pub fn observe(&mut self,status:&str,busy:bool){if busy||status.is_empty(){return}
  // Only short UI summaries. Do not retain diagnostic reports or multiline raw output.
  let summary=status.chars().take(200).take_while(|c|*c!='\n'&&*c!='\r');
  if summary.clone().eq(self.previous.chars()){return}
  let line=summary.collect::<String>();
  if line.is_empty(){return}
  self.previous.clone_from(&line);
  self.entries.push_front(line);self.entries.truncate(40);
 }
}
pub fn show(app:&mut App,ctx:&egui::Context){let mut open=app.notifications.open;if !open{return}
 egui::Window::new(super::tr("Centrum powiadomień")).open(&mut open).default_width(480.).show(ctx,|ui|{
  ui.small("Historia bieżącej sesji, przechowywana wyłącznie w pamięci.");
  if ui.button(super::tr("Wyczyść historię")).clicked(){app.notifications.entries.clear();}
  egui::ScrollArea::vertical().max_height(350.).show(ui,|ui|{for item in &app.notifications.entries{ui.label(item);ui.separator();}});
 });app.notifications.open=open;
}
#[cfg(test)]mod tests{use super::*;#[test]fn dedup_and_bound(){let mut h=History::default();h.observe("running",true);assert_eq!(h.len(),0);h.observe("done\nextra",false);h.observe("done",false);assert_eq!(h.len(),1);for i in 0..60{h.observe(&i.to_string(),false);}assert_eq!(h.len(),40);}}

#[test]
fn repeated_unicode_and_multiline_summaries_do_not_grow_history(){
 let mut h=History::default();
 let prefix="ą".repeat(200);
 h.observe(&format!("{prefix}A\r\nextra"),false);
 h.observe(&format!("{prefix}B\nother"),false);
 assert_eq!(h.len(),1);
 assert_eq!(h.entries[0],prefix);
 h.observe("nowy\r\nextra",false);
 h.observe("nowy",false);
 assert_eq!(h.len(),2);
}

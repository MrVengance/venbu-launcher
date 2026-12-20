//! Local, on-demand metrics view. Never synthesize measurements or alter JVM settings.
use super::{App,egui,tr,benchmark,performance,ui_shell};
use std::{path::PathBuf,sync::mpsc,time::Duration};
#[derive(Clone,Debug,PartialEq,Eq)]
struct Context{dir:PathBuf,mc:String,key:String,ram_limit:u32,smart:bool,active:usize}
struct Snapshot{startup:Vec<(String,u32,u32)>,available:u32,total:u32,mods:usize,plan:performance::Plan,report:Result<benchmark::Report,String>,history:Vec<benchmark::SessionRecord>}
#[derive(Default)]
pub struct State{pending:Option<(Context,mpsc::Receiver<Snapshot>)>,snapshot:Option<(Context,Snapshot)>}
fn capture(c:&Context)->Snapshot{
 let(total,available)=performance::memory();let mods=performance::mod_count(&c.dir);
 Snapshot{startup:benchmark::startup_mods(&c.dir),available,total,mods,plan:performance::configured_plan(total,available,mods,performance::live_limit(total,available,c.ram_limit,c.smart,c.active),c.smart,false),report:benchmark::report(&c.dir),history:benchmark::history_for(&c.dir,&super::base().join("benchmark-history"))}
}
fn plot(ui:&mut egui::Ui,label:&str,data:&[(f64,f64)],index:usize){
 let height=130.;let width=ui.available_width().max(1.);
 if width<110.{ui.label(label);return}
 let(rect,response)=ui.allocate_exact_size(egui::vec2(width,height),egui::Sense::hover());if !ui.is_rect_visible(rect){return}let p=ui.painter_at(rect);
 p.rect_filled(rect,6.,ui.visuals().extreme_bg_color);
 let r=egui::Rect::from_min_max(rect.left_top()+egui::vec2(54.,27.),rect.right_bottom()-egui::vec2(12.,23.));
 let value=|v:&(f64,f64)|if index==0{v.0}else{v.1};
 let max=data.iter().map(value).filter(|x|x.is_finite()&&*x>=0.).fold(0.,f64::max).max(1.);
 p.text(rect.left_top()+egui::vec2(12.,8.),egui::Align2::LEFT_TOP,label,egui::FontId::proportional(13.),ui.visuals().text_color());
 for n in 0..=2{let y=r.bottom()-r.height()*n as f32/2.;p.line_segment([egui::pos2(r.left(),y),egui::pos2(r.right(),y)],egui::Stroke::new(1.,ui.visuals().widgets.inactive.bg_stroke.color));p.text(egui::pos2(r.left()-6.,y),egui::Align2::RIGHT_CENTER,format!("{:.1}",max*n as f64/2.),egui::FontId::proportional(11.),ui_shell::MUTED);}
 let point=|i:usize,v:f64|egui::pos2(r.left()+r.width()*i as f32/(data.len().saturating_sub(1).max(1) as f32),r.bottom()-r.height()*(v/max).clamp(0.,1.) as f32);
 let stroke=egui::Stroke::new(1.6,if index==0{super::theme::accent(ui.ctx())}else{ui_shell::GREEN});
 if data.len()==1{p.circle_filled(point(0,value(&data[0])),3.,stroke.color);}else{
  let points=plot_indices(data,index,r.width().ceil() as usize).into_iter().map(|i|point(i,value(&data[i]))).collect::<Vec<_>>();if points.len()>=2{p.with_clip_rect(r).add(egui::Shape::line(points,stroke));}
 }
 p.text(egui::pos2(r.left(),rect.bottom()-6.),egui::Align2::LEFT_BOTTOM,"1",egui::FontId::proportional(11.),ui_shell::MUTED);
 p.text(egui::pos2(r.right(),rect.bottom()-6.),egui::Align2::RIGHT_BOTTOM,format!("{}",data.len()),egui::FontId::proportional(11.),ui_shell::MUTED);
 if let Some(pos)=response.hover_pos().filter(|pos|r.contains(*pos)){if !data.is_empty(){let i=(((pos.x-r.left())/r.width()).clamp(0.,1.)*(data.len().saturating_sub(1) as f32)).round() as usize;let at=point(i,value(&data[i]));p.with_clip_rect(r).line_segment([egui::pos2(at.x,r.top()),egui::pos2(at.x,r.bottom())],egui::Stroke::new(1.,ui_shell::MUTED));p.circle_filled(at,3.5,stroke.color);response.on_hover_text(format!("#{} · {}: {:.2}",i+1,label,value(&data[i])));}}
}
pub fn show(app:&mut App,ui:&mut egui::Ui,ctx:&egui::Context){
 let current=Context{dir:app.cfg.active(),mc:app.cfg.mc.clone(),key:app.cfg.key(),ram_limit:app.cfg.ram,smart:app.cfg.smart_ram,active:app.sessions.active()};
 let idle=app.import_idle()&&app.mod_scan.is_none();
 let pl=app.cfg.language==super::i18n::Language::Pl;
 let state=&mut app.performance_view;
 if state.snapshot.as_ref().is_some_and(|(c,_)|c!=&current){state.snapshot=None;}
 let finished=state.pending.as_ref().and_then(|(c,rx)|match rx.try_recv(){Ok(r)=>Some((c.clone(),Some(r))),Err(mpsc::TryRecvError::Disconnected)=>Some((c.clone(),None)),Err(mpsc::TryRecvError::Empty)=>None});
 if let Some((c,result))=finished{state.pending=None;if c==current{state.snapshot=result.map(|s|(c,s));}}
 let mut export=false;let mut archive=false;
 ui_shell::panel(ui,|ui|{
  ui.horizontal_wrapped(|ui|{
   ui.label(egui::RichText::new(tr("Pomiary wydajności")).strong().size(19.));
   if ui.add_enabled(state.pending.is_none(),egui::Button::new(tr("Analizuj sesję"))).clicked(){let(tx,rx)=mpsc::channel();state.pending=Some((current.clone(),rx));let c=current.clone();let ctx=ctx.clone();state.snapshot=None;std::thread::spawn(move||{let _=tx.send(capture(&c));ctx.request_repaint();});}
   export=ui.add_enabled(idle&&state.snapshot.as_ref().is_some_and(|(_,s)|s.report.is_ok()),egui::Button::new(tr("Eksport CSV"))).clicked();
   archive=ui.add_enabled(idle&&state.snapshot.as_ref().is_some_and(|(_,s)|s.report.is_ok()),egui::Button::new(tr("Zapisz sesję"))).clicked();
  });
  ui.label(egui::RichText::new(tr("Pomiary pochodzą z ostatniej sesji gry, nie z symulacji.")).color(ui_shell::MUTED));
  if state.pending.is_some(){ui.spinner();ctx.request_repaint_after(Duration::from_millis(150));}
  if let Some((_,s))=&state.snapshot{
   ui.label(egui::RichText::new(tr("Szacowany plan pamięci przy starcie")).strong());
   ui.label(format!("RAM: {} / {} GiB available · {} JAR · Xms {} GiB · Xmx {} GiB",s.available,s.total,s.mods,s.plan.initial,s.plan.ram));
   if !s.startup.is_empty(){
    ui.add_space(10.);
    ui.strong(if pl{"Mody podczas uruchamiania"}else{"Mods during startup"});
    ui.small(if pl{"Obecność na stosie głównego wątku od Mixin do pierwszej klatki. To wskazówki do porównania, nie czas własny moda."}else{"Main thread stack samples from Mixin to first frame. Use as leads, not exclusive mod timings."});
    for (name,count,total) in &s.startup{
     let ratio=*count as f32 / *total as f32;
     ui.label(format!("{name}    ·    {count}/{total}    ·    {:.0}%",100.*ratio));
     ui.add(egui::ProgressBar::new(ratio).desired_width(ui.available_width()).desired_height(5.));
    }
   }
   match &s.report{Ok(r)=>{
    ui.add_space(8.);
    ui.columns(2,|columns|{plot(&mut columns[0],"FPS",&r.current,0);plot(&mut columns[1],"p95 (ms)",&r.current,1);});
    ui.label(egui::RichText::new(tr("Próbki okien")).size(11.).color(ui_shell::MUTED));
    ui.add_space(4.);ui.label(&r.summary);
    ui.add_space(10.);ui.heading(tr("Historia pomiarów"));
    if s.history.is_empty(){ui.small(tr("Brak zapisanych sesji dla tego kontekstu."));}else{egui::ScrollArea::vertical().id_salt("benchmark-history").max_height(180.).show(ui,|ui|{egui::Grid::new("benchmark-history-grid").striped(true).show(ui,|ui|{for label in ["FPS","1% low","0.1% low","p95 (ms)","s"]{ui.strong(label);}ui.end_row();for r in &s.history{ui.label(format!("{:.1}",r.fps));ui.label(format!("{:.1}",r.low1));ui.label(format!("{:.1}",r.low01));ui.label(format!("{:.2}",r.p95));ui.label(format!("{:.0}",r.seconds));ui.end_row();}});});}
   },Err(e)=>{ui.label(tr("Brak pomiarów. Uruchom grę i zagraj przed analizą."));ui.small(e);}}
  }
 });
 if archive{let dir=current.dir.clone();app.operation(ctx,"Archive measurement…",move||benchmark::archive(&dir,&super::base().join("benchmark-history")).map_err(|e|e.to_string()));}
 if export{let dir=current.dir;app.operation(ctx,"CSV…",move||benchmark::analyze(&dir,&super::base().join("benchmarks")).map_err(|e|e.to_string()));}
}

#[cfg(test)]pub(crate) fn populate_test(app:&mut App){
 let current=Context{dir:app.cfg.active(),mc:app.cfg.mc.clone(),key:app.cfg.key(),ram_limit:app.cfg.ram,smart:app.cfg.smart_ram,active:app.sessions.active()};
 app.performance_view.snapshot=Some((current,Snapshot{startup:vec![],available:18,total:32,mods:30,plan:performance::configured_plan(32,18,30,4,true,false),report:Ok(benchmark::Report{current:vec![(120.,8.3),(110.,9.1),(160.,6.25)],previous:vec![(100.,10.)],summary:"Synthetic layout fixture only — not benchmark evidence.".into()}),history:vec![]}));
}

fn plot_indices(data:&[(f64,f64)],index:usize,width:usize)->Vec<usize>{
 let width=width.max(1);
 if data.len()<=width.saturating_mul(2){return (0..data.len()).collect()}
 let mut result=Vec::with_capacity(width*2+2);
 result.push(0);
 let get=|i:usize|if index==0{data[i].0}else{data[i].1};
 for column in 0..width{
  let start=column*data.len()/width;
  let end=(column+1)*data.len()/width;
  let(mut lo,mut hi)=(start,start);
  for i in start+1..end{
   if get(i)<get(lo){lo=i}
   if get(i)>get(hi){hi=i}
  }
  for i in [lo.min(hi),lo.max(hi)]{if result.last()!=Some(&i){result.push(i);}}
 }
 let end=data.len()-1;if result.last()!=Some(&end){result.push(end)}
 result
}
#[test]
fn dense_plots_keep_spikes_and_dips(){
 let mut data=vec![(180.,5.);2000];
 data[301]=(12.,92.);data[302]=(250.,3.);
 for k in 0..2{
  let ids=plot_indices(&data,k,100);
  assert!(ids.len()<=202&&ids.contains(&301)&&ids.contains(&302));
  assert!(ids.windows(2).all(|p|p[0]<p[1]));
  assert_eq!(ids.first(),Some(&0));assert_eq!(ids.last(),Some(&1999));
 }
 assert!(plot_indices(&[],0,0).is_empty());
}

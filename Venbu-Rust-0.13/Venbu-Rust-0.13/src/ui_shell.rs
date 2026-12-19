use crate::App;
use crate::i18n::tr;
use eframe::egui;
pub const GOLD:egui::Color32=egui::Color32::from_rgb(255,195,22);
pub const MUTED:egui::Color32=egui::Color32::from_rgb(172,174,181);
pub const GREEN:egui::Color32=egui::Color32::from_rgb(125,206,141);
const SURFACE:egui::Color32=egui::Color32::from_rgb(25,26,29);
const BORDER:egui::Color32=egui::Color32::from_rgb(43,46,52);
pub fn panel(ui:&mut egui::Ui,body:impl FnOnce(&mut egui::Ui)){
 let width=(ui.available_width()-34.).max(1.);
 egui::Frame::new().fill(ui.visuals().window_fill).stroke(egui::Stroke::new(1.,crate::theme::border(ui))).corner_radius(13).inner_margin(16).show(ui,|ui|{ui.set_width(width);body(ui);});
}
pub fn artwork(ctx:&egui::Context,label:&str,encoded:&str,format:image::ImageFormat)->egui::TextureHandle{
 use base64::Engine;
 let bytes=base64::engine::general_purpose::STANDARD.decode(encoded.trim()).expect("Embedded UI artwork must be valid base64");
 let decoded=image::load_from_memory_with_format(&bytes,format).expect("Embedded UI artwork must decode").to_rgba8();
 ctx.load_texture(label,egui::ColorImage::from_rgba_unmultiplied([decoded.width() as usize,decoded.height() as usize],decoded.as_raw()),egui::TextureOptions::LINEAR)
}
// Constrain text to actual allocated pixels; never paint over an adjacent control.
pub fn fit_text(p:&egui::Painter,rect:egui::Rect,label:&str,size:f32,color:egui::Color32,left:bool){
 let mut text=label.to_owned();
 let mut font=size;
 let mut galley=p.layout_no_wrap(text.clone(),egui::FontId::proportional(font),color);
 while galley.size().x>rect.width()&&font>12.{font=(font-0.5).max(12.);galley=p.layout_no_wrap(text.clone(),egui::FontId::proportional(font),color);}
 if galley.size().x>rect.width(){
  let boundaries=std::iter::once(0).chain(text.char_indices().skip(1).map(|(i,_)|i)).chain(std::iter::once(text.len())).collect::<Vec<_>>();
  let mut lo=0;let mut hi=boundaries.len().saturating_sub(1);
  while lo<hi{let mid=(lo+hi+1)/2;let candidate=format!("{}…",&text[..boundaries[mid]]);let measured=p.layout_no_wrap(candidate,egui::FontId::proportional(font),color);if measured.size().x<=rect.width(){lo=mid}else{hi=mid-1}}
  galley=p.layout_no_wrap(format!("{}…",&text[..boundaries[lo]]),egui::FontId::proportional(font),color);
 }
 let at=egui::pos2(if left{rect.left()}else{rect.center().x-galley.size().x/2.},rect.center().y-galley.size().y/2.);
 p.with_clip_rect(rect).galley(at,galley,color);
}
pub fn button(ui:&mut egui::Ui,label:&str,icon:usize,width:f32,height:f32,selected:bool,enabled:bool)->egui::Response{
 let (rect,response)=ui.allocate_exact_size(egui::vec2(width.max(24.),height),if enabled{egui::Sense::click()}else{egui::Sense::hover()});
 let p=ui.painter_at(rect);
 let accent=crate::theme::accent(ui.ctx());
 let hover=if crate::theme::motion(ui.ctx()){ui.ctx().animate_bool_with_time(response.id.with("venbu-hover"),enabled&&response.hovered(),0.10)}else if enabled&&response.hovered(){1.0}else{0.0};
 let base=if !enabled{crate::theme::blend(ui.visuals().window_fill,ui.visuals().panel_fill,0.6)}else if selected{accent}else{ui.visuals().widgets.inactive.bg_fill};
 let target=if !enabled{base}else if selected{crate::theme::blend(accent,egui::Color32::WHITE,0.13)}else{ui.visuals().widgets.hovered.bg_fill};
 let fill=crate::theme::blend(base,target,hover);
 let fill=if enabled&&response.is_pointer_button_down_on(){crate::theme::blend(fill,egui::Color32::BLACK,0.12)}else{fill};
 let ink=if !enabled{MUTED}else if selected{crate::theme::ink(fill)}else{ui.visuals().text_color()};
 p.rect_filled(rect,10.,fill);
 if !selected || response.has_focus(){
  let edge=if response.has_focus(){ink}else{crate::theme::blend(crate::theme::border(ui),accent,hover*0.65)};
  p.rect_stroke(rect,10.,egui::Stroke::new(if response.has_focus(){2.}else{1.},edge),egui::StrokeKind::Inside);
 }
 if enabled&&response.has_focus(){p.rect_stroke(rect.shrink(2.),6.,egui::Stroke::new(2.,ink),egui::StrokeKind::Inside);}
 if icon!=usize::MAX&&rect.width()>=55.{draw_icon(&p,egui::pos2(rect.left()+22.,rect.center().y),icon,if selected&&enabled{ink}else{MUTED},16.);}
 let text=egui::Rect::from_min_max(egui::pos2(rect.left()+if icon==usize::MAX||rect.width()<55.{8.}else{38.},rect.top()+2.),rect.right_bottom()-egui::vec2(8.,2.));
 fit_text(&p,text,label,14.,ink,!selected);response.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,enabled,label));response.on_hover_text(label)
}
pub fn draw_icon(p:&egui::Painter,c:egui::Pos2,kind:usize,color:egui::Color32,size:f32){
 let s=size/20.;let q=|x:f32,y:f32|c+egui::vec2(x*s,y*s);
 let stroke=egui::Stroke::new(1.7,color);
 let line=|pts:&[(f32,f32)]|{p.add(egui::Shape::line(pts.iter().map(|(x,y)|q(*x,*y)).collect(),stroke));};
 match kind{
  0=>{p.add(egui::Shape::convex_polygon(vec![q(-6.,-9.),q(9.,0.),q(-6.,9.)],color,egui::Stroke::NONE));},
  1=>{line(&[(-8.,-6.),(0.,-10.),(8.,-6.),(8.,5.),(0.,10.),(-8.,5.),(-8.,-6.),(0.,-2.),(8.,-6.)]);line(&[(0.,-2.),(0.,10.)]);},
  2=>{p.circle_stroke(c,5.5*s,stroke);for i in 0..8{let a=i as f32*std::f32::consts::TAU/8.;line(&[(a.cos()*7.,a.sin()*7.),(a.cos()*10.,a.sin()*10.)]);}},
  3=>{line(&[(-8.,-8.),(8.,8.)]);line(&[(-8.,8.),(5.,-5.),(3.,-9.),(9.,-9.),(9.,-3.),(5.,-5.)]);},
  4=>{p.circle_stroke(c,8.*s,stroke);line(&[(3.,-9.),(9.,-9.),(9.,-3.)]);line(&[(-3.,9.),(-9.,9.),(-9.,3.)]);},
  5=>{line(&[(-8.,7.),(-8.,-5.),(-2.,-5.),(0.,-8.),(8.,-8.),(8.,7.),(-8.,7.)]);},
  6=>{line(&[(0.,-9.),(0.,4.),(-5.,-1.)]);line(&[(0.,4.),(5.,-1.)]);line(&[(-9.,3.),(-9.,9.),(9.,9.),(9.,3.)]);},
  7=>{p.circle_stroke(c,8.*s,stroke);line(&[(0.,0.),(0.,-5.)]);line(&[(0.,0.),(4.,2.)]);},
  8=>{p.circle_stroke(q(0.,-5.),4.*s,stroke);line(&[(-8.,9.),(-8.,5.),(-4.,2.),(4.,2.),(8.,5.),(8.,9.)]);},
  _=>{line(&[(-8.,7.),(-8.,2.),(-4.,2.),(-4.,7.)]);line(&[(-2.,7.),(-2.,-3.),(2.,-3.),(2.,7.)]);line(&[(4.,7.),(4.,-8.),(8.,-8.),(8.,7.)]);}
 }
}
// Window controls share the existing Venbu header; no secondary title bar.
// Drag hit testing is restricted to unused header space, never to buttons.
fn window_control(ui:&mut egui::Ui,kind:usize,maximized:bool)->egui::Response{
 let (rect,response)=ui.allocate_exact_size(egui::vec2(34.,36.),egui::Sense::click());
 let p=ui.painter_at(rect);
 let hovered=response.hovered();let pressed=response.is_pointer_button_down_on();
 let fill=if kind==2&&hovered{if pressed{egui::Color32::from_rgb(151,37,43)}else{egui::Color32::from_rgb(190,44,53)}}else if pressed{egui::Color32::from_rgb(53,54,59)}else if hovered{egui::Color32::from_rgb(39,40,44)}else{egui::Color32::TRANSPARENT};
 p.rect_filled(rect.shrink(1.),7.,fill);
 let center=rect.center();let color=if hovered{egui::Color32::WHITE}else{egui::Color32::from_rgb(166,169,177)};
 let stroke=egui::Stroke::new(1.55,color);
 match kind{
  0=>{p.line_segment([center+egui::vec2(-5.5,2.),center+egui::vec2(5.5,2.)],stroke);},
  1 if maximized=>{
   let back=egui::Rect::from_center_size(center+egui::vec2(2.,-2.),egui::vec2(9.,9.));
   p.line_segment([back.left_top(),back.right_top()],stroke);
   p.line_segment([back.right_top(),back.right_bottom()],stroke);
   let front=egui::Rect::from_center_size(center+egui::vec2(-2.,2.),egui::vec2(9.,9.));
   p.rect_stroke(front,1.,stroke,egui::StrokeKind::Inside);
  },
  1=>{p.rect_stroke(egui::Rect::from_center_size(center,egui::vec2(11.,11.)),1.,stroke,egui::StrokeKind::Inside);},
  _=>{p.line_segment([center+egui::vec2(-4.5,-4.5),center+egui::vec2(4.5,4.5)],stroke);p.line_segment([center+egui::vec2(-4.5,4.5),center+egui::vec2(4.5,-4.5)],stroke);}
 }
 let tip=match kind{0=>"Minimalizuj",1 if maximized=>"Przywróć",1=>"Maksymalizuj",_=>"Zamknij"};
 response.on_hover_text(tr(tip))
}
pub fn navigation(app:&mut App,ctx:&egui::Context){
 let maximized=ctx.input(|i|i.viewport().maximized.unwrap_or(false));
 egui::TopBottomPanel::top("nav").resizable(false).frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill).inner_margin(10)).show(ctx,|ui|{
  ui.horizontal(|ui|{
   ui.image((app.logo.id(),egui::vec2(34.,34.)));
   ui.label(egui::RichText::new("VENBU").size(23.).strong().italics().color(crate::theme::accent(ctx)));
   let wide=ui.available_width()>850.;
   let space=(ui.available_width()-if wide{345.}else{215.}).max(275.).min(690.);
   ui.scope(|ui|{
    ui.spacing_mut().item_spacing.x=3.;
    for (i,title,weight) in [(0,tr("Graj"),0.14),(2,tr("Ustawienia"),0.24),(1,tr("Mody"),0.15),(3,tr("Narzędzia"),0.22),(4,tr("Aktualizacje"),0.25)]{
     if slant(ui,&title.to_uppercase(),space*weight,38.,app.tab==i,true).clicked(){app.tab=i;}
    }
   });
   ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
    ui.spacing_mut().item_spacing.x=4.;
    if window_control(ui,2,maximized).clicked(){ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
    if window_control(ui,1,maximized).clicked(){ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));}
    if window_control(ui,0,maximized).clicked(){ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));}
    ui.add_space(7.);ui.separator();ui.add_space(7.);
    let nick=app.account.as_ref().map(|a|a.name.as_str()).unwrap_or(tr("Nie zalogowano")).to_owned();
    let nick_short=nick.chars().take(24).collect::<String>();
    if button(ui,&nick_short,8,if wide{155.}else{65.},36.,false,true).on_hover_text(nick).clicked(){app.tab=0;app.dashboard.page=2;}
    let width=ui.available_width().max(0.);
    if width>0.{
     let (_,drag)=ui.allocate_exact_size(egui::vec2(width,48.),egui::Sense::click_and_drag());
     if drag.double_clicked(){ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));}
     else if drag.drag_started(){ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);}
    }
   });
  });
 });
}
fn slant(ui:&mut egui::Ui,name:&str,w:f32,h:f32,selected:bool,enabled:bool)->egui::Response{
 let (r,response)=ui.allocate_exact_size(egui::vec2(w,h),if enabled{egui::Sense::click()}else{egui::Sense::hover()});
 let p=ui.painter_at(r);let accent=crate::theme::accent(ui.ctx());
 let hot=enabled&&(response.hovered()||response.has_focus());
 let base=if selected&&enabled{accent}else{ui.visuals().widgets.inactive.bg_fill};
 let fill=if hot{crate::theme::blend(base,egui::Color32::WHITE,0.12)}else{base};
 let ink=if !enabled{MUTED}else if selected{crate::theme::ink(fill)}else if hot{accent}else{ui.visuals().text_color()};
 let dx=egui::vec2(7.,0.);
 p.add(egui::Shape::convex_polygon(vec![r.left_top()+dx,r.right_top(),r.right_bottom()-dx,r.left_bottom()],fill,if response.has_focus(){egui::Stroke::new(1.5,ink)}else{egui::Stroke::NONE}));
 let size=((w-14.)/(name.chars().count().max(1) as f32*0.68)).clamp(10.,if h>42.{19.}else{15.});
 let mut job=egui::text::LayoutJob::default();
 job.append(name,0.,egui::TextFormat{font_id:egui::FontId::proportional(size),color:ink,italics:true,..Default::default()});
 let g=p.layout_job(job);
 if g.size().x>w-10.{fit_text(&p,r.shrink2(egui::vec2(5.,0.)),name,size,ink,false);}
 else{let pos=r.center()-g.size()*0.5;p.galley(pos,g.clone(),ink);p.galley(pos+egui::vec2(0.55,0.),g,ink);}
 response.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,enabled,name));
 response.on_hover_text(name)
}
pub fn sidebar(app:&mut App,ctx:&egui::Context){
 egui::TopBottomPanel::bottom("venbu-launch-bar").resizable(false).frame(egui::Frame::new().fill(ctx.style().visuals.extreme_bg_color).inner_margin(9)).show(ctx,|ui|{
  ui.horizontal(|ui|{
   if ui.button(egui::RichText::new(concat!("v",env!("CARGO_PKG_VERSION"))).strong()).on_hover_text(tr("Co nowego?")).clicked(){app.changelog_open=true;app.changelog_all=true;}
   ui.separator();
   let ready=app.can_play();let plus=app.sessions.active()>0;
   ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
    let label=if plus{tr("GRAJ +")}else{tr("GRAJ")};
    let w=(ui.available_width()*0.30).clamp(126.,230.);
    let action=slant(ui,label,w,46.,true,ready);
    if action.clicked(){app.play();}
    if !ready{action.on_hover_text(if app.account.as_ref().is_none_or(|a|a.expired()){tr("Zaloguj się do Microsoft, aby zagrać.")}else{tr("W TOKU")});}
    if plus&&ui.button(tr("Aktywne sesje")).clicked(){app.tab=3;}
    if ui.button(tr("Wersje i konto")).clicked(){app.tab=0;app.dashboard.page=2;}
    let summary=format!("{}  ·  Minecraft {}  ·  {}: {}",app.cfg.label(&app.cfg.active()),app.cfg.mc,tr("Aktywne sesje"),app.sessions.active());
    ui.add(egui::Label::new(egui::RichText::new(&summary).strong()).truncate()).on_hover_text(summary);
   });
  });
 });
}
pub fn toggle(ui:&mut egui::Ui,label:&str,value:&mut bool)->bool{
 let (rect,mut r)=ui.allocate_exact_size(egui::vec2(ui.available_width(),40.),egui::Sense::click());
 if r.clicked(){*value=!*value;r.mark_changed();}
 let p=ui.painter_at(rect);let accent=crate::theme::accent(ui.ctx());
 if r.hovered()||r.has_focus(){p.rect_filled(rect,7.,ui.visuals().widgets.hovered.bg_fill);}
 let pos=rect.right_center()-egui::vec2(32.,0.);
 let track=egui::Rect::from_center_size(pos,egui::vec2(44.,24.));
 let fill=if *value{accent}else{egui::Color32::from_gray(72)};
 p.rect_filled(track,12.,fill);
 let t=if crate::theme::motion(ui.ctx()){ui.ctx().animate_bool_with_time(r.id,*value,0.12)}else if *value{1.}else{0.};
 p.circle_filled(pos+egui::vec2(-10.+20.*t,0.),9.,if *value{crate::theme::ink(fill)}else{egui::Color32::WHITE});
 fit_text(&p,egui::Rect::from_min_max(rect.left_top()+egui::vec2(8.,0.),rect.right_bottom()-egui::vec2(64.,0.)),label,14.,ui.visuals().text_color(),true);
 r.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Checkbox,true,label));
 r.on_hover_text(label).changed()
}
pub fn profiles(ui:&mut egui::Ui,profile:&mut usize)->bool{
 let mut changed=false;
 let w=((ui.available_width()-3.*ui.spacing().item_spacing.x)/4.).max(20.);
 ui.horizontal(|ui|{for (i,label) in [tr("Najwięcej FPS"),tr("Rywalizacja"),tr("Zbalansowany"),tr("Własny")].iter().enumerate(){
 if slant(ui,label,w,50.,*profile==i,true).clicked(){*profile=i;changed=true;}
 }});
 changed
}
pub fn subnav(ui:&mut egui::Ui,page:&mut usize,labels:&[&str]){
 let width=((ui.available_width()-ui.spacing().item_spacing.x*labels.len().saturating_sub(1) as f32)/labels.len().max(1) as f32).clamp(24.,245.);
 ui.horizontal(|ui|{for (i,label) in labels.iter().enumerate(){
  let(rect,response)=ui.allocate_exact_size(egui::vec2(width,34.),egui::Sense::click());let p=ui.painter_at(rect);let active=*page==i;let accent=crate::theme::accent(ui.ctx());
  let hover=if crate::theme::motion(ui.ctx()){ui.ctx().animate_bool_with_time(response.id.with("subnav-hover"),response.hovered(),0.12)}else if response.hovered(){1.}else{0.};
  if hover>0.{p.rect_filled(rect,5.,crate::theme::blend(ui.visuals().panel_fill,ui.visuals().window_fill,hover));}
  let selected=if crate::theme::motion(ui.ctx()){ui.ctx().animate_bool_with_time(response.id.with("subnav-selected"),active,0.14)}else if active{1.}else{0.};
  if selected>0.{let half=(rect.width()/2.-8.).max(0.)*selected;let center=egui::pos2(rect.center().x,rect.bottom()-1.);p.line_segment([center-egui::vec2(half,0.),center+egui::vec2(half,0.)],egui::Stroke::new(2.,accent.gamma_multiply(selected)));}
  if response.has_focus(){p.rect_stroke(rect.shrink(1.),4.,egui::Stroke::new(1.,accent),egui::StrokeKind::Inside);}
  fit_text(&p,rect.shrink(3.),label,14.,if active{egui::Color32::WHITE}else{MUTED},false);
  response.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,*label));let response=response.on_hover_text(*label);if response.clicked(){*page=i;}
 }});ui.separator();ui.add_space(9.);
}
pub fn page_range(ui:&mut egui::Ui,page:&mut usize,len:usize,per:usize)->(usize,usize){
 let per=per.max(1);let pages=len.div_ceil(per).max(1);*page=(*page).min(pages-1);
 if pages>1{ui.horizontal(|ui|{if ui.add_enabled(*page>0,egui::Button::new("◀")).clicked(){*page-=1;}ui.label(format!("{} / {}",*page+1,pages));if ui.add_enabled(*page+1<pages,egui::Button::new("▶")).clicked(){*page+=1;}});}
 let first=page.saturating_mul(per);(first,first.saturating_add(per).min(len))
}
pub fn status(app:&mut App,ctx:&egui::Context){
 egui::TopBottomPanel::bottom("status").frame(egui::Frame::new().fill(ctx.style().visuals.window_fill).inner_margin(10)).show(ctx,|ui|{ui.horizontal(|ui|{
 let busy=app.work.is_some()||app.rx.is_some()||app.mod_scan.is_some()||app.update_check_rx.is_some()||app.catalog_rx.is_some()||app.update_busy;if busy{ui.spinner();
 if let Some(start)=app.launch_clock.filter(|_|app.sessions.preparing()){
  let secs=start.elapsed().as_secs();
  ui.label(egui::RichText::new(format!("{:02}:{:02}",secs/60,secs%60)).monospace().strong().color(crate::theme::accent(ctx)));
  ctx.request_repaint_after(std::time::Duration::from_secs(1));
 }
}else{let (r,_)=ui.allocate_exact_size(egui::vec2(10.,10.),egui::Sense::hover());ui.painter().circle_filled(r.center(),3.,if app.status.is_empty(){GREEN}else{MUTED});}ui.label(egui::RichText::new(if busy{tr("W TOKU")}else{tr("STATUS")}).size(11.).strong().color(if busy{crate::theme::accent(ctx)}else{MUTED}));
 if let Some((done,total))=app.status.strip_prefix("VENBU_ASSETS ").and_then(|s|s.split_once('/')).and_then(|(a,b)|Some((a.parse::<u64>().ok()?,b.parse::<u64>().ok()?))){if total>0{ui.add(egui::ProgressBar::new((done.min(total) as f32/total as f32).clamp(0.,1.)).desired_width(ui.available_width().min(200.)).show_percentage());ui.label(format!("{} / {total} · {}",done.min(total),tr("Zasoby gry")));}}else{
 let summary=if app.status.is_empty(){tr("Gotowy").to_owned()}else{tr(app.status.lines().next().unwrap_or("")).chars().take(160).collect()};
 if !app.status.is_empty()&&ui.small_button(tr("Szczegóły")).clicked(){app.status_open=true;}
 ui.add(egui::Label::new(&summary).truncate()).on_hover_text(tr(&app.status));
 }
 });
 if let Some(error) = &app.settings_error {
     ui.add(egui::Label::new(egui::RichText::new(tr(error)).color(GOLD)).truncate()).on_hover_text(error);
 }
 });
 if app.status_open{
  let mut open=app.status_open;
  let mut go_to_mods=false;
  egui::Window::new(tr("Szczegóły operacji")).open(&mut open).default_width(560.).resizable(true).show(ctx,|ui|{
   egui::ScrollArea::vertical().id_salt("operation-details-text").max_height(280.).auto_shrink([false,true]).show(ui,|ui|{ui.add(egui::Label::new(tr(&app.status)).wrap());});
   if let Some(dir)=app.foreign_repair.clone().filter(|_|app.status.contains(crate::mod_library::FOREIGN_LAUNCHER_MESSAGE)){
    ui.separator();
    ui.label(egui::RichText::new(super::tr("Co zrobić?")).strong().size(18.).color(GOLD));
    ui.label("1. Zamknij Minecraft i poprzedni launcher.\n2. Wyłącz wykryte mody lub otwórz folder mods i dopisz .disabled do wymienionych plików JAR.\n3. Kliknij GRAJ ponownie.");
    ui.label(egui::RichText::new("Wyłączenie zmienia nazwy plików w tym folderze. Jeżeli korzystasz z niego także w innym launcherze, wybierz import do nowej instancji, aby nie zmieniać oryginału.").size(13.).color(MUTED));
    ui.horizontal_wrapped(|ui|{
     if ui.button(super::tr("Otwórz folder mods")).clicked(){
      let folder=dir.join("mods");if folder.is_dir(){let _=std::process::Command::new("explorer.exe").arg(folder).spawn();}
     }
     if ui.add_enabled(app.import_idle(),egui::Button::new(super::tr("Wyłącz wykryte mody")).fill(GOLD).stroke(egui::Stroke::NONE)).clicked(){app.repair_foreign_integration(dir.clone(),ctx);}
     if ui.button("Importuj do Venbu").clicked(){app.tab=0;app.dashboard.page=3;}
    });
   }
   if let Some(dir)=app.launch_diagnostic.clone(){
    ui.separator();
    ui.horizontal_wrapped(|ui|{
     if ui.add_enabled(app.import_idle(),egui::Button::new(super::tr("Analizuj problem · Smart Repair"))).clicked(){app.diagnose_failed_launch(dir.clone(),ctx);}
     if ui.button(super::tr("Otwórz folder mods")).clicked(){let _=open_folder(&dir.join("mods"));}
     if ui.button(super::tr("Przejdź do modów")).clicked(){app.mod_search.clear();app.mod_page=0;app.mod_view=None;app.mod_section=0;app.mod_filter=0;app.tab=1;go_to_mods=true;}
    });
   }
   if ui.button(tr("Kopiuj tekst")).clicked(){ctx.copy_text(app.status.clone());}
  });
  app.status_open=open&&!go_to_mods;
 }
}
pub fn page_header(ui:&mut egui::Ui,tab:usize){let (title,sub)=match tab{0=>(tr("Graj"),"Minecraft Java Edition"),1=>(tr("Mody"),tr("Biblioteka modów")),2=>(tr("Ustawienia"),tr("Dostosuj launcher do siebie")),3=>(tr("Narzędzia"),tr("Kopie zapasowe i naprawa gry")),_=>(tr("Aktualizacje"),tr("Zarządzaj wersją Venbu"))};ui.horizontal(|ui|{ui.vertical(|ui|{ui.label(egui::RichText::new(title).size(27.).strong());ui.label(egui::RichText::new(sub).size(13.).color(MUTED));});});ui.add_space(4.);}
// Single editorial composition: dedicated text region, edge-to-edge artwork,
// and a single accent line. Avoid placing text over unpredictable custom images.
pub fn hero(ui:&mut egui::Ui,app:&App,loader:&str,mapped:bool){
 let width=ui.available_width().max(1.);
 let (rect,_)=ui.allocate_exact_size(egui::vec2(width,180.),egui::Sense::hover());
 let p=ui.painter_at(rect);
 p.rect_filled(rect,0.,ui.visuals().window_fill);
 let split=rect.left()+(width*0.49).max(315.).min(width);
 let landscape=egui::Rect::from_min_max(egui::pos2(split,rect.top()),rect.right_bottom());
 if landscape.width()>50.{let texture=app.custom_hero.as_ref().unwrap_or(&app.hero_art);let size=texture.size();let aspect=size[0] as f32/size[1].max(1) as f32;let v=landscape.width()/landscape.height()/aspect;
 let uv=if v<=1.{egui::Rect::from_min_max(egui::pos2((1.-v)*0.5,0.),egui::pos2((1.+v)*0.5,1.))}else{egui::Rect::from_min_max(egui::pos2(0.,(1.-1./v)*0.5),egui::pos2(1.,(1.+1./v)*0.5))};
 p.with_clip_rect(landscape).image(texture.id(),landscape,uv,egui::Color32::WHITE);
  // Fade into the existing text region; no animation, downloads or per-frame texture decoding.
  for i in 0..24{let x=landscape.left()+i as f32*2.;let a=((1.-i as f32/24.).powi(2)*245.) as u8;let c=ui.visuals().window_fill;let fade=egui::Color32::from_rgba_unmultiplied(c.r(),c.g(),c.b(),a);p.with_clip_rect(landscape).rect_filled(egui::Rect::from_min_size(egui::pos2(x,rect.top()),egui::vec2(2.2,rect.height())),0.,fade);}
 }
 let x=rect.left()+24.;let right=(split-20.).max(x+16.);let region=|y:f32,h:f32|egui::Rect::from_min_max(egui::pos2(x,rect.top()+y),egui::pos2(right,rect.top()+y+h));
 let accent=crate::theme::accent(ui.ctx());p.rect_filled(egui::Rect::from_min_size(egui::pos2(x,rect.top()+17.),egui::vec2(44.,3.)),0.,accent);
 fit_text(&p,region(30.,20.),&app.cfg.label(&app.cfg.active()),12.,accent,true);
 fit_text(&p,region(51.,54.),&format!("Minecraft {}",app.cfg.mc),if width<700.{30.}else{38.},ui.visuals().text_color(),true);
 fit_text(&p,region(108.,27.),&format!("{loader}  ·  {}",if mapped{"Venbu Core"}else{"Universal Core"}),15.,egui::Color32::WHITE,true);
 let (state,color)=if app.sessions.preparing(){let label=if app.sessions.active()>0{"GRAJ+"}else{"GRAJ"};let label=if app.cfg.language==crate::i18n::Language::Pl{label}else if label=="GRAJ+"{"PLAY+"}else{"PLAY"};let stage=if app.status.starts_with("VENBU_ASSETS "){tr("Zasoby gry")}else{app.status.lines().next().unwrap_or("")};(format!("{label}  ·  {}",stage.chars().take(100).collect::<String>()),accent)}else if app.sessions.active()>0{(format!("{}: {}",tr("Aktywne sesje"),app.sessions.active()),GREEN)}else if app.can_play(){(tr("Gotowy do gry").to_owned(),GREEN)}else{(tr("Sprawdź konto i stan instancji").to_owned(),MUTED)};
 p.circle_filled(egui::pos2(x+4.,rect.top()+154.),3.5,color);fit_text(&p,egui::Rect::from_min_max(region(141.,26.).min+egui::vec2(14.,0.),region(141.,26.).max),&state,14.,color,true);
}
pub fn open_folder(path:&std::path::Path)->Result<String,String>{
 std::fs::create_dir_all(path).map_err(|e|e.to_string())?;
 std::process::Command::new("explorer.exe").arg(path).spawn().map_err(|e|e.to_string())?;
 Ok("Otwarto folder.".into())
}

pub fn login_panel(app:&mut App,ctx:&egui::Context){
 let Some(cancel)=app.login_cancel.clone()else{return};
 egui::TopBottomPanel::top("microsoft-sign-in").resizable(false).frame(egui::Frame::new().fill(egui::Color32::from_rgb(34,30,21)).inner_margin(12)).show(ctx,|ui|{
  ui.horizontal_wrapped(|ui|{
   ui.spinner();
   let cancelled=cancel.load(std::sync::atomic::Ordering::Relaxed);
   ui.label(egui::RichText::new(if cancelled{tr("Anulowanie…")}else if app.login_browser.is_some(){tr("Kontynuuj logowanie w przeglądarce")}else{tr(&app.status)}).size(17.).strong().color(GOLD));
   if !cancelled{
    if let Some(device)=&app.login_browser{
     ui.label(tr("Po zalogowaniu wróć do Venbu. Nie wpisuj żadnego kodu."));
     if ui.button(tr("Otwórz przeglądarkę")).clicked(){ctx.open_url(egui::OpenUrl::new_tab(device.url.clone()));}
    }
    if ui.button(tr("Anuluj")).clicked(){cancel.store(true,std::sync::atomic::Ordering::Relaxed);app.login_browser=None;}
   }
  });
 });
}

pub fn session_manager(app:&mut App,ui:&mut egui::Ui,ctx:&egui::Context){
 let live=crate::guardian::live();
 let pl=app.cfg.language==crate::i18n::Language::Pl;
 if live.is_empty(){return}
 if ctx.input(|i|i.viewport().focused.unwrap_or(true)){
  crate::guardian::request_metrics();
  ctx.request_repaint_after(std::time::Duration::from_secs(2));
 }
 panel(ui,|ui|{
  ui.horizontal_wrapped(|ui|{
   ui.heading(tr("Aktywne sesje"));
   if ui.button(if pl{"FPS następnej sesji"}else{"Next session FPS"}).clicked(){app.tab=2;app.settings_page=1;}
  });
  for row in live{
   ui.separator();
   ui.push_id(row.pid,|ui|{
    ui.horizontal_wrapped(|ui|{
     let seconds=row.since.elapsed().as_secs();
     ui.label(egui::RichText::new(format!("Minecraft · PID {} · {}:{:02}",row.pid,seconds/60,seconds%60)).strong()).on_hover_text(row.dir.display().to_string());
     if let Some((fps,heap))=row.sample{ui.colored_label(crate::theme::accent(ctx),format!("{fps:.0} FPS · JVM {heap:.0} MiB")).on_hover_text(if pl{"Ostatnia próbka Venbu Core"}else{"Last Venbu Core sample"});}
     if let Some(cap)=row.cap{
      ui.label(if pl{"FPS w tle"}else{"Background FPS"});
      for (v,name) in [(0,if pl{"Wył."}else{"Off"}),(15,"15"),(30,"30"),(60,"60")]{
       if ui.selectable_label(cap==v,name).clicked()&&cap!=v{
        if row.send.try_send(crate::guardian::Action::Limit(v)).is_err(){
         app.status=(if pl{"Sesja jest zajęta. Spróbuj ponownie."}else{"Session busy. Try again."}).to_owned();
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(150));
       }
      }
     }
     if ui.button(if pl{"Przełącz"}else{"Focus"}).clicked(){let _=row.send.try_send(crate::guardian::Action::Window(false));}
     if ui.button(tr("Folder")).clicked(){if let Err(e)=open_folder(&row.dir){app.status=e;}}
     let key=ui.id().with("close-game");
     let confirm=ctx.data_mut(|d|d.get_temp::<std::time::Instant>(key)).is_some_and(|t|t.elapsed().as_secs()<5);
     let label=match(pl,confirm){(true,true)=>"Potwierdź zamknięcie",(true,false)=>"Zamknij grę",(false,true)=>"Confirm close",_=>"Close game"};
     if ui.button(label).clicked(){
      if confirm{let _=row.send.try_send(crate::guardian::Action::Window(true));ctx.data_mut(|d|d.remove::<std::time::Instant>(key));}
      else{ctx.data_mut(|d|d.insert_temp(key,std::time::Instant::now()));}
     }
    });
   });
  }
 });
 ui.add_space(12.);
}

pub fn display_memory(ctx:&egui::Context)->(u32,u32){
 let key=egui::Id::new("venbu-memory-preview");
 if let Some((at,value))=ctx.data_mut(|d|d.get_temp::<(std::time::Instant,(u32,u32))>(key)){
  if at.elapsed()<std::time::Duration::from_secs(2){return value}
 }
 let value=crate::performance::memory();
 ctx.data_mut(|d|d.insert_temp(key,(std::time::Instant::now(),value)));
 value
}

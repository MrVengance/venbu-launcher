//! One-time, local first-launch guide. Uses the existing Microsoft login and normal pages.
use super::{App,egui,tr,ui_shell};
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
enum Step{#[default] Login,Choice,Fresh,Import}
impl Step{
 fn number(self)->usize{match self{Self::Login=>1,Self::Choice=>2,Self::Fresh|Self::Import=>3}}
 fn with_session(self,valid:bool)->Self{if valid{self}else{Self::Login}}
 fn destination(self)->Option<usize>{match self{Self::Fresh=>Some(2),Self::Import=>Some(3),_=>None}}
 fn back(self)->Self{match self{Self::Fresh|Self::Import=>Self::Choice,Self::Choice|Self::Login=>Self::Login}}
}
#[derive(Default)]
pub(crate) struct Wizard{step:Step,attempted:bool}
fn finish(app:&mut App,page:usize){
 // Persist only after the user explicitly completes or skips the guide.
 // Do not install, copy or alter an existing instance automatically.
 app.cfg.onboarding_done=true;
 app.save();
 if app.settings_error.is_some(){app.cfg.onboarding_done=false;return}
 app.tab=0;app.dashboard.page=page;
}
fn action(ui:&mut egui::Ui,label:&str,enabled:bool)->bool{
 let width=ui.available_width().max(24.);
 ui_shell::button(ui,tr(label),usize::MAX,width,43.,true,enabled).clicked()
}
pub(crate) fn show(app:&mut App,ctx:&egui::Context){
 if app.cfg.onboarding_done{return}
 let valid=app.account.as_ref().is_some_and(|a|!a.expired());
 app.onboarding.step=app.onboarding.step.with_session(valid);
 let step=app.onboarding.step;
 let busy=app.work.is_some()||app.rx.is_some()||app.update_busy||app.update_ack.is_some();
 egui::Window::new(tr("Pierwsze uruchomienie"))
  .id(egui::Id::new("venbu-first-launch"))
  .anchor(egui::Align2::CENTER_CENTER,egui::vec2(0.,0.))
  .order(egui::Order::Foreground)
  .collapsible(false).resizable(false).default_width(460.)
  .show(ctx,|ui|{
   ui.set_min_width(420.);
   ui.horizontal(|ui|{
    ui.image((app.logo.id(),egui::vec2(44.,44.)));
    ui.vertical(|ui|{
     ui.label(egui::RichText::new("VENBU").size(23.).strong().color(ui_shell::GOLD));
     ui.small(tr("First Launch Helper"));
    });
   });
   ui.add_space(6.);
   ui.label(format!("{} {} / 3",tr("Krok"),step.number()));
   ui.add(egui::ProgressBar::new(step.number() as f32/3.).desired_width(ui.available_width()));
   ui.add_space(10.);
   match step{
    Step::Login=>{
     ui.heading(tr("Zaloguj się do Minecrafta"));
     ui.label(tr("Użyj konta Microsoft z zakupionym Minecraft Java Edition. Logowanie odbywa się w przeglądarce."));
     ui.horizontal_wrapped(|ui|{
      ui.label(tr("Język"));
      egui::ComboBox::from_id_salt("first-launch-language").width(185.).selected_text(app.cfg.language.name()).show_ui(ui,|ui|{
       for language in super::i18n::Language::ALL{if ui.selectable_value(&mut app.cfg.language,language,language.name()).changed(){super::i18n::set(language);app.save();ctx.request_repaint();}}
      });
     });
     ui.add_space(4.);
     if valid{
      if let Some(a)=&app.account{ui.colored_label(ui_shell::GREEN,format!("{}: {}",tr("Zalogowano"),a.name));}
      if action(ui,"Dalej",!busy){app.onboarding.step=Step::Choice;}
     }else{
      if let Some(cancel)=app.login_cancel.clone(){
       ui.horizontal_wrapped(|ui|{ui.spinner();ui.label(tr("Kontynuuj logowanie w przeglądarce"));});
       if let Some(device)=app.login_browser.clone(){
        ui.label(tr("Po zalogowaniu wróć do Venbu. Nie wpisuj żadnego kodu."));
        ui.horizontal_wrapped(|ui|{
         if ui.button(tr("Otwórz przeglądarkę")).clicked(){ctx.open_url(egui::OpenUrl::new_tab(device.url.clone()));}
        });
       }
       if ui.add_enabled(!cancel.load(std::sync::atomic::Ordering::Relaxed),egui::Button::new(tr("Anuluj"))).clicked(){
        cancel.store(true,std::sync::atomic::Ordering::Relaxed);app.login_browser=None;
       }
      }else{
       if app.onboarding.attempted&&!app.status.is_empty(){
        let message=app.status.lines().next().unwrap_or("").chars().take(240).collect::<String>();
        ui.colored_label(ui_shell::GOLD,tr(&message));
       }
       if ui.add_enabled(!busy,egui::Checkbox::new(&mut app.cfg.remember_accounts,tr("Zapamiętaj konto i odnawiaj sesję automatycznie"))).changed(){app.save();if app.settings_error.is_none(){app.persist_accounts();}}
       if action(ui,"Zaloguj Microsoft",!busy&&app.mod_scan.is_none()&&!app.cfg.client_id.trim().is_empty()){
        app.onboarding.attempted=true;app.begin_microsoft_login(ctx);
       }
      }
     }
    },
    Step::Choice=>{
     ui.heading(tr("Jak chcesz zacząć?"));
     ui.label(tr("Wybierz nową grę albo przenieś swoją dotychczasową konfigurację."));
     if action(ui,"Zaczynam od zera",!busy){app.onboarding.step=Step::Fresh;}
     ui.small(tr("Pobierz czystą grę i wybrane dodatki automatycznie."));
     ui.add_space(8.);
     if action(ui,"Importuję z innego launchera",!busy){app.onboarding.step=Step::Import;}
     ui.small(tr("Przenieś mody, paczki, światy i ustawienia."));
    },
    Step::Fresh=>{
     ui.heading(tr("Nowa gra"));
     for (i,key) in ["Wybierz wersję Minecrafta i modloader. Fabric jest zalecany dla obsługiwanych wersji Core.","Kliknij GRAJ na górze launchera.","Venbu pobierze i zweryfikuje pliki gry. Poczekaj na uruchomienie."].into_iter().enumerate(){ui.label(format!("{}. {}",i+1,tr(key)));ui.add_space(4.);}
     if action(ui,"Przejdź do wyboru wersji",!busy){if let Some(page)=step.destination(){finish(app,page);}}
    },
    Step::Import=>{
     ui.heading(tr("Import z launchera"));
     for (i,key) in ["Zamknij Minecraft i poprzedni launcher, a następnie wybierz jego nazwę.","Wybierz wykrytą instancję lub wskaż własny folder. Sprawdź wersję i zakres importu.","Kliknij Importuj do Venbu albo Importuj jako jedność. Po zakończeniu kliknij GRAJ."].into_iter().enumerate(){ui.label(format!("{}. {}",i+1,tr(key)));ui.add_space(4.);}
     ui.small(tr("Oryginalne pliki nie zostaną usunięte."));
     if action(ui,"Przejdź do importu",!busy){if let Some(page)=step.destination(){finish(app,page);}}
    }
   }
   ui.add_space(10.);ui.separator();
   ui.horizontal_wrapped(|ui|{
    if step!=Step::Login&&ui.add_enabled(!busy,egui::Button::new(tr("Wstecz"))).clicked(){app.onboarding.step=step.back();}
    if ui.add_enabled(!busy,egui::Button::new(tr("Pomiń samouczek"))).clicked(){finish(app,if valid{0}else{2});}
   });
   if let Some(error)=&app.settings_error{ui.colored_label(ui_shell::GOLD,error);}
  });
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn routing_and_session_expiry(){
  assert_eq!(Wizard::default().step,Step::Login);
  assert_eq!(Step::Login.number(),1);assert_eq!(Step::Choice.number(),2);assert_eq!(Step::Fresh.number(),3);assert_eq!(Step::Import.number(),3);
  assert_eq!(Step::Fresh.destination(),Some(2));assert_eq!(Step::Import.destination(),Some(3));assert_eq!(Step::Choice.destination(),None);
  assert_eq!(Step::Import.back(),Step::Choice);assert_eq!(Step::Fresh.back(),Step::Choice);assert_eq!(Step::Choice.back(),Step::Login);
  for step in [Step::Login,Step::Choice,Step::Fresh,Step::Import]{assert_eq!(step.with_session(false),Step::Login);assert_eq!(step.with_session(true),step);}
 }
 #[test]fn completion_flag_survives_reload(){
  let mut config=crate::Config::default();assert!(!config.onboarding_done);config.onboarding_done=true;
  let restored:crate::Config=serde_json::from_slice(&serde_json::to_vec(&config).unwrap()).unwrap();assert!(restored.onboarding_done);
 }
 #[test]fn login_popup_renders_all_languages(){
  let ctx=egui::Context::default();crate::configure_theme(&ctx,0);
  let mut config=crate::Config::default();config.onboarding_done=false;
  let mut app=crate::create_app(&ctx,config,vec![],String::new(),None,None);
  for language in crate::i18n::Language::ALL{
   app.cfg.language=language;crate::i18n::set(language);
   let output=ctx.run(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1480.,900.))),..Default::default()},|ctx|show(&mut app,ctx));
   assert!(!output.shapes.is_empty());assert!(!app.cfg.onboarding_done);
  }
 }
}

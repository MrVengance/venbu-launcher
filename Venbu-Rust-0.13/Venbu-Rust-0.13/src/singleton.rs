// Single owner of shared files plus a local activation signal.
#[cfg(windows)]
mod platform{
 use std::ffi::c_void;
 #[link(name="kernel32")]
 extern "system"{
  fn CreateMutexW(attributes:*mut c_void,initial_owner:i32,name:*const u16)->*mut c_void;
  fn CreateEventW(attributes:*mut c_void,manual_reset:i32,initial_state:i32,name:*const u16)->*mut c_void;
  fn OpenEventW(access:u32,inherit:i32,name:*const u16)->*mut c_void;
  fn SetEvent(event:*mut c_void)->i32;
  fn WaitForSingleObject(handle:*mut c_void,millis:u32)->u32;
  fn ReleaseMutex(handle:*mut c_void)->i32;
  fn CloseHandle(handle:*mut c_void)->i32;
 }
 #[link(name="user32")]
 extern "system"{fn MessageBoxW(hwnd:*mut c_void,text:*const u16,caption:*const u16,kind:u32)->i32;}
 pub struct Guard{mutex:*mut c_void,event:*mut c_void}
 impl Drop for Guard{fn drop(&mut self){unsafe{ReleaseMutex(self.mutex);CloseHandle(self.mutex);if !self.event.is_null(){CloseHandle(self.event);}}}}
 fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
 fn activation_event()->*mut c_void{let name=wide("Local\\VenbuLauncher-Activate-v1");unsafe{CreateEventW(std::ptr::null_mut(),0,0,name.as_ptr())}}
 fn acquire_impl(millis:u32,activate:bool)->Option<Guard>{
  let name=wide("Local\\VenbuLauncher-SharedState-v1");
  let handle=unsafe{CreateMutexW(std::ptr::null_mut(),0,name.as_ptr())};
  if !handle.is_null(){let status=unsafe{WaitForSingleObject(handle,millis)};
   if status==0||status==0x80{
    let event=if activate{activation_event()}else{std::ptr::null_mut()};
    return Some(Guard{mutex:handle,event})
   }
   unsafe{CloseHandle(handle);}
   if activate&&status==258{
    let name=wide("Local\\VenbuLauncher-Activate-v1");
    for _ in 0..20{
     let event=unsafe{OpenEventW(0x0002,0,name.as_ptr())};
     if !event.is_null(){let signaled=unsafe{SetEvent(event)!=0};unsafe{CloseHandle(event);}if signaled{return None}}
     std::thread::sleep(std::time::Duration::from_millis(50));
    }
   }
  }
  if activate{let msg=wide("Venbu działa, lecz nie można przywrócić okna. Sprawdź, czy nie jest uruchomiona starsza wersja launchera.");let title=wide("Venbu Launcher");unsafe{MessageBoxW(std::ptr::null_mut(),msg.as_ptr(),title.as_ptr(),0x40);}}
  None
 }
 pub fn acquire()->Option<Guard>{acquire_impl(0,true)}
 pub fn acquire_for_handover()->Option<Guard>{acquire_impl(30000,false)}
 pub fn acquire_ui_for_handover()->Option<Guard>{acquire_impl(30000,true)}
 pub fn listen(ctx:eframe::egui::Context,sessions:crate::sessions::Group){
  std::thread::spawn(move||{
   let event=activation_event();if event.is_null(){return}
   loop{if unsafe{WaitForSingleObject(event,u32::MAX)}!=0{break}sessions.show(&ctx);}
   unsafe{CloseHandle(event);}
  });
 }
 #[cfg(test)]mod tests{use super::*;#[test]fn named_activation_event_is_shared_and_auto_resets(){let name=wide(&format!("Local\\VenbuActivationTest-{}",std::process::id()));unsafe{let a=CreateEventW(std::ptr::null_mut(),0,0,name.as_ptr());let b=CreateEventW(std::ptr::null_mut(),0,0,name.as_ptr());assert!(!a.is_null()&&!b.is_null());assert_ne!(SetEvent(a),0);assert_eq!(WaitForSingleObject(b,1000),0);assert_eq!(WaitForSingleObject(a,0),258);CloseHandle(a);CloseHandle(b);}}}
}
#[cfg(windows)]pub use platform::{acquire,acquire_for_handover,acquire_ui_for_handover,listen};
#[cfg(not(windows))]pub fn acquire()->Option<()>{Some(())}
#[cfg(not(windows))]pub fn acquire_for_handover()->Option<()>{Some(())}
#[cfg(not(windows))]pub fn acquire_ui_for_handover()->Option<()>{Some(())}
#[cfg(not(windows))]pub fn listen(_:eframe::egui::Context,_:crate::sessions::Group){}

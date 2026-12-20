//! Local preflight and advisory monitoring. Never force-terminates Minecraft.
use std::{fs,path::{Path,PathBuf},io,process::Child,time::{Duration,Instant}};
type R<T>=Result<T,Box<dyn std::error::Error>>;
const MIN_FREE:u64=512*1024*1024;
#[cfg(windows)]
pub fn free_space(path:&Path)->io::Result<u64>{
 use std::os::windows::ffi::OsStrExt;
 #[link(name="kernel32")]extern "system"{fn GetDiskFreeSpaceExW(path:*const u16,available:*mut u64,total:*mut u64,free:*mut u64)->i32;}
 let mut wide:Vec<u16>=path.as_os_str().encode_wide().collect();wide.push(0);let mut available=0;
 if unsafe{GetDiskFreeSpaceExW(wide.as_ptr(),&mut available,std::ptr::null_mut(),std::ptr::null_mut())}==0{return Err(io::Error::last_os_error())}Ok(available)
}
#[cfg(not(windows))]pub fn free_space(_: &Path)->io::Result<u64>{Err(io::ErrorKind::Unsupported.into())}
fn download_space_needed(bytes:u64)->u64{bytes.saturating_add(MIN_FREE)}
pub fn require_download_space(path:&Path,bytes:u64)->R<()>{
 let existing=path.ancestors().find(|p|p.is_dir()).ok_or("Download destination missing")?;
 if let Ok(available)=free_space(existing){
  if available<download_space_needed(bytes){return Err(format!("Za mało miejsca na zasoby Minecraft: potrzeba co najmniej {:.1} GiB (w tym rezerwa), dostępne {:.1} GiB.",download_space_needed(bytes) as f64/1073741824.,available as f64/1073741824.).into())}
 }
 Ok(())
}
#[cfg(test)]mod download_space_tests{use super::*;#[test]fn safe_reserve(){assert_eq!(download_space_needed(0),MIN_FREE);assert_eq!(download_space_needed(1024),MIN_FREE+1024);assert_eq!(download_space_needed(u64::MAX),u64::MAX);}}
pub fn preflight(runtime:&Path,instance:&Path,playing:bool)->R<()>{
 let canonical_runtime=runtime.canonicalize()?;let canonical_instance=instance.canonicalize()?;
 if canonical_runtime.starts_with(&canonical_instance)||canonical_instance.starts_with(&canonical_runtime){return Err("Runtime and game directory must be separate and cannot contain one another".into())}
 for p in [runtime,instance]{
  if !crate::mod_library::plain(p)?.is_dir(){return Err("Invalid game/runtime directory".into())}
  if free_space(p).is_ok_and(|n|n<MIN_FREE){return Err("Less than 512 MiB disk space available. Free storage before continuing.".into())}
  let probe=tempfile::NamedTempFile::new_in(p)?;probe.as_file().sync_all()?;
 }
 if playing&&crate::performance::memory().1<4{return Err("Less than 4 GiB available RAM. Close other applications before playing.".into())}
 Ok(())
}
pub type GameExit=Result<bool,String>;
pub struct CapFile{file:tempfile::NamedTempFile,pub value:u32}
impl CapFile{
 pub fn create(dir:&Path,value:u32)->io::Result<Self>{
  let file=tempfile::Builder::new().prefix("venbu-fps-").suffix(".bin").tempfile_in(dir)?;
  let mut cap=Self{file,value};cap.set(value)?;Ok(cap)
 }
 pub fn name(&self)->&str{self.file.path().file_name().and_then(|n|n.to_str()).unwrap_or("")}
 fn set(&mut self,value:u32)->io::Result<()>{
  use std::io::{Seek,Write};
  if !matches!(value,0|15|30|60){return Err(io::Error::from(io::ErrorKind::InvalidInput))}
  let out=self.file.as_file_mut();out.rewind()?;out.write_all(&[value as u8])?;self.value=value;Ok(())
 }
}
#[test]fn isolated_session_caps(){
 let tmp=tempfile::tempdir().unwrap();
 let mut a=CapFile::create(tmp.path(),30).unwrap();
 let b=CapFile::create(tmp.path(),15).unwrap();
 a.set(60).unwrap();assert!(a.set(90).is_err());
 assert_eq!(fs::read(a.file.path()).unwrap(),vec![60u8]);
 assert_eq!(fs::read(b.file.path()).unwrap(),vec![15u8]);
}
pub enum Action{Window(bool),Limit(u32)}
pub fn monitor(child:Child,dir:PathBuf,cap:Option<CapFile>)->std::sync::mpsc::Receiver<GameExit>{
 monitor_with_heap(child,dir,cap,0)
}
pub fn monitor_with_heap(mut child:Child,dir:PathBuf,mut cap:Option<CapFile>,heap_gib:u32)->std::sync::mpsc::Receiver<GameExit>{
 let(tx,rx)=std::sync::mpsc::channel();
 let (send,commands)=std::sync::mpsc::sync_channel(2);
 let item=Live{heap_gib,cap:cap.as_ref().map(|f|f.value),sample:None,pid:child.id(),dir:dir.clone(),since:Instant::now(),send};
 if let Ok(mut list)=LIVE.lock(){list.push(item);}
 std::thread::spawn(move||{
  let log=dir.join("venbu-game.log");let mut tail=crate::benchmark::SampleTail::default();let mut sampled_len=None;let mut last_len=None;let mut unchanged=Instant::now();let mut warned=false;
  let _=write_status(&dir,"Game process running");
  let pid=child.id();let mut hung=false;let mut next_diagnostic=Instant::now();
  loop{
   match child.try_wait(){Ok(Some(code))=>{let _=clear_exited_game(&child,&dir);if code.success()&&record_clean_session(&dir,&log).is_ok(){crate::engine::remember_clean_video(&dir);}let _=write_status(&dir,if code.success(){"Game exited normally"}else{"Game exited with an error. Check diagnostics."});let _=tx.send(Ok(code.success()));break},Err(e)=>{let _=tx.send(Err(e.to_string()));break},_=>{}}

   if Instant::now()>=next_diagnostic{next_diagnostic=Instant::now()+Duration::from_secs(5);
   let len=fs::metadata(&log).ok().map(|m|m.len());
   if len!=sampled_len&&metrics_requested(){
    let sample=tail.update(&log);
    sampled_len=len;
    if let Ok(mut list)=LIVE.lock(){if let Some(row)=list.iter_mut().find(|r|r.pid==pid){row.sample=sample;}}
   }
   let is_hung=window_hung(pid);
   if is_hung!=hung{hung=is_hung;let _=write_status(&dir,if hung{"Windows reports an unresponsive game window. No process was terminated."}else{"Game process running"});}
   if len!=last_len{last_len=len;unchanged=Instant::now();if warned&&!hung{let _=write_status(&dir,"Game process running");warned=false;}}
   else if !hung&&!warned&&unchanged.elapsed()>=Duration::from_secs(180){let _=write_status(&dir,"Game process running; no recent log output. This does not establish a freeze.");warned=true;}
   }
   match commands.recv_timeout(Duration::from_millis(750)){
    Ok(Action::Window(close))=>{if matches!(child.try_wait(),Ok(None)){window_action(pid,Some(close));}}
    Ok(Action::Limit(value))=>if let Some(file)=cap.as_mut(){
     let current=file.set(value).ok().map(|_|value);
     if let Ok(mut list)=LIVE.lock(){if let Some(row)=list.iter_mut().find(|r|r.pid==pid){row.cap=current;}}
    },
    Err(std::sync::mpsc::RecvTimeoutError::Disconnected)=>std::thread::sleep(Duration::from_millis(750)),
    Err(_)=>{}
   }
  }
  if let Ok(mut list)=LIVE.lock(){list.retain(|v|v.pid!=pid);}
 });rx
}
fn record_clean_session(dir:&Path,log:&Path)->R<()>{use std::io::{BufRead,Read,Write};if !crate::mod_library::plain(log)?.is_file(){return Err("Invalid game log".into())}let mut reader=std::io::BufReader::new(fs::File::open(log)?.take(1024));let mut first=String::new();reader.read_line(&mut first)?;let key=first.trim_end().strip_prefix("VENBU_CONTEXT ").filter(|s|s.len()==40&&s.bytes().all(|b|b.is_ascii_hexdigit())).ok_or("Missing normal session context")?;let mut bytes=Vec::new();reader.read_to_end(&mut bytes)?;let rest=String::from_utf8_lossy(&bytes);if !rest.lines().any(|l|l=="VENBU_STARTUP_SAFE_MODE false")||rest.lines().any(|l|l=="VENBU_STARTUP_SAFE_MODE true"){return Ok(())}let mut tmp=tempfile::NamedTempFile::new_in(dir)?;writeln!(tmp,"{key}")?;tmp.as_file().sync_all()?;tmp.persist(dir.join("venbu-last-clean-context.txt"))?;Ok(())}
fn write_status(dir:&Path,message:&str)->io::Result<()>{use std::io::Write;let mut tmp=tempfile::NamedTempFile::new_in(dir)?;tmp.write_all(message.as_bytes())?;tmp.persist(dir.join("venbu-process-status.txt"))?;Ok(())}
pub fn report(runtime:&Path,instance:&Path)->R<String>{
 let mut out=String::new();
 for (name,path) in [("Runtime",runtime),("Instance",instance)]{let p=if path.exists(){path}else{path.parent().unwrap_or(path)};let disk=free_space(p).map(|n|format!("{:.1} GiB free",n as f64/1073741824.)).unwrap_or_else(|_|"unknown free space".into());out.push_str(&format!("{name}: {disk}\n"));}
 let(t,a)=crate::performance::memory();out.push_str(&format!("RAM: {a} / {t} GiB available\n"));
 if let Ok(f)=fs::File::open(instance.join("venbu-process-status.txt")){use std::io::Read;let mut text=String::new();if f.take(512).read_to_string(&mut text).is_ok(){if ["Game exited normally","Game exited with an error. Check diagnostics.","Game process running","Game process running; no recent log output. This does not establish a freeze.","Windows reports an unresponsive game window. No process was terminated."].contains(&text.as_str()){out.push_str(&format!("Last recorded observation: {text}\n"));}}}
 Ok(out)
}
#[cfg(test)]mod tests{use super::*;#[test]fn same_directory_rejected(){let d=tempfile::tempdir().unwrap();assert!(preflight(d.path(),d.path(),false).is_err());}#[test]fn status_is_local_and_bounded(){let d=tempfile::tempdir().unwrap();write_status(d.path(),"Game exited normally").unwrap();assert!(report(d.path(),d.path()).unwrap().contains("Game exited normally"));}}

// A Java process alone is not proof of game startup. Require its visible,
 // responsive LWJGL/GLFW window (not a Windows Terminal or console window).
#[derive(Clone)]
pub struct Live{pub heap_gib:u32,pub cap:Option<u32>,pub sample:Option<(f64,f64)>,pub pid:u32,pub dir:PathBuf,pub since:Instant,pub send:std::sync::mpsc::SyncSender<Action>}
static LIVE:std::sync::Mutex<Vec<Live>>=std::sync::Mutex::new(Vec::new());
static LAST_VIEW:std::sync::Mutex<Option<Instant>>=std::sync::Mutex::new(None);
fn metrics_requested()->bool{
 LAST_VIEW.lock().is_ok_and(|at|at.as_ref().is_some_and(|t|t.elapsed()<Duration::from_secs(8)))
}
pub fn request_metrics(){
 if let Ok(mut at)=LAST_VIEW.lock(){*at=Some(Instant::now());}
}
pub fn live()->Vec<Live>{LIVE.lock().map(|l|l.clone()).unwrap_or_default()}
#[cfg(not(windows))]fn window_action(_:u32,_:Option<bool>)->bool{false}
#[cfg(windows)]pub fn game_window_ready(pid:u32)->bool{window_action(pid,None)}
#[cfg(windows)]fn window_action(pid:u32,action:Option<bool>)->bool{
 use std::ffi::c_void;
 #[link(name="user32")]extern "system"{
  fn EnumWindows(callback:extern "system" fn(*mut c_void,isize)->i32,param:isize)->i32;
  fn GetWindowThreadProcessId(window:*mut c_void,pid:*mut u32)->u32;
  fn IsWindowVisible(window:*mut c_void)->i32;
  fn IsHungAppWindow(window:*mut c_void)->i32;
  fn GetClassNameW(window:*mut c_void,name:*mut u16,max:i32)->i32;
 }
 #[link(name="user32")]extern "system"{
 fn ShowWindowAsync(hwnd:*mut c_void,cmd:i32)->i32;
 fn SetForegroundWindow(hwnd:*mut c_void)->i32;
 fn PostMessageW(hwnd:*mut c_void,msg:u32,w:usize,l:isize)->i32;
 fn IsIconic(hwnd:*mut c_void)->i32;
 }
 struct Query{pid:u32,found:bool,action:Option<bool>}
 extern "system" fn check(window:*mut c_void,param:isize)->i32{
  let q=unsafe{&mut *(param as *mut Query)};let mut owner=0;
  unsafe{
   GetWindowThreadProcessId(window,&mut owner);
   if owner!=q.pid||IsWindowVisible(window)==0||IsHungAppWindow(window)!=0{return 1}
   let mut name=[0u16;128];let n=GetClassNameW(window,name.as_mut_ptr(),name.len() as i32);
   if n>0&&game_window_class(&String::from_utf16_lossy(&name[..n as usize])){
    match q.action{
     Some(true)=>{PostMessageW(window,0x0010,0,0);},
     Some(false)=>{if IsIconic(window)!=0{ShowWindowAsync(window,9);}SetForegroundWindow(window);},
     None=>{}
    }
    q.found=true;return 0}
  }1
 }
 let mut q=Query{pid,found:false,action};unsafe{EnumWindows(check,&mut q as *mut Query as isize);}q.found
}
#[cfg(not(windows))]pub fn game_window_ready(_:u32)->bool{false}
fn game_window_class(class:&str)->bool{matches!(class,"GLFW30"|"LWJGL")}
#[cfg(test)]mod startup_window_tests{use super::*;#[test]fn console_never_counts_as_game(){for c in ["ConsoleWindowClass","CASCADIA_HOSTING_WINDOW_CLASS","WindowsTerminal","SunAwtFrame",""]{assert!(!game_window_class(c))}assert!(game_window_class("GLFW30"));assert!(game_window_class("LWJGL"));}}
#[cfg(windows)]fn window_hung(pid:u32)->bool{
 use std::ffi::c_void;
 #[link(name="user32")]extern "system"{
  fn EnumWindows(callback:extern "system" fn(*mut c_void,isize)->i32,param:isize)->i32;
  fn GetWindowThreadProcessId(window:*mut c_void,pid:*mut u32)->u32;
  fn IsWindowVisible(window:*mut c_void)->i32;
  fn IsHungAppWindow(window:*mut c_void)->i32;
 }
 struct Query{pid:u32,hung:bool}
 extern "system" fn check(window:*mut c_void,param:isize)->i32{
  let q=unsafe{&mut *(param as *mut Query)};let mut owner=0;
  unsafe{GetWindowThreadProcessId(window,&mut owner);if owner==q.pid&&IsWindowVisible(window)!=0&&IsHungAppWindow(window)!=0{q.hung=true;return 0;}}
  1
 }
 let mut q=Query{pid,hung:false};unsafe{EnumWindows(check,&mut q as *mut Query as isize);}q.hung
}
#[cfg(not(windows))]fn window_hung(_:u32)->bool{false}
fn disposable_name(name:&str)->bool{
 // Only our interrupted transfers, never normal assets, JARs, updates or settings.
 let Some((_,tail))=name.rsplit_once(".venbu-part-")else{return false};
 let Some((pid,stamp))=tail.split_once('-')else{return false};
 !pid.is_empty()&&!stamp.is_empty()&&pid.bytes().all(|b|b.is_ascii_digit())&&stamp.bytes().all(|b|b.is_ascii_digit())
}
pub fn clean_partial_cache(runtime:&Path)->R<String>{
 if !runtime.exists(){return Ok("No runtime cache exists.".into())}
 if !crate::mod_library::plain(runtime)?.is_dir(){return Err("Invalid cache root".into())}
 let mut stack=vec![(runtime.to_owned(),0usize)];let mut visited=0usize;let mut count=0usize;let mut bytes=0u64;
 while let Some((dir,depth))=stack.pop(){
  if depth>16{continue}
  for ent in fs::read_dir(dir)?{
   let ent=ent?;visited+=1;if visited>500000{return Ok(format!("Scan limit reached. Removed {count} stale partial files, {bytes} bytes."))}
   let path=ent.path();let Ok(meta)=crate::mod_library::plain(&path)else{continue};
   if meta.is_dir(){stack.push((path,depth+1));continue}
   if !meta.is_file()||!disposable_name(&ent.file_name().to_string_lossy()){continue}
   if !meta.modified().ok().and_then(|m|m.elapsed().ok()).is_some_and(|age|age>=Duration::from_secs(7*86400)){continue}
   if fs::remove_file(&path).is_ok(){count+=1;bytes=bytes.saturating_add(meta.len());}
  }
 }
 Ok(format!("Removed {count} interrupted downloads older than seven days ({:.1} MiB). Game data and valid cache preserved.",bytes as f64/1048576.))
}
#[cfg(test)]mod cleanup_tests{use super::*;#[test]fn allowlist_and_recent_files(){assert!(disposable_name("x.venbu-part-12-123456"));for name in ["x.jar","options.txt","x.venbu-part-12-abc","x.venbu-part-12-123.jar","venbu-game.log"]{assert!(!disposable_name(name));}let d=tempfile::tempdir().unwrap();let p=d.path().join("x.venbu-part-12-123456");fs::write(&p,b"recent").unwrap();clean_partial_cache(d.path()).unwrap();assert!(p.exists());}}

#[cfg(test)]mod nested_tests{use super::*;#[test]fn nested_instance_rejected(){let d=tempfile::tempdir().unwrap();let game=d.path().join("game");fs::create_dir(&game).unwrap();assert!(preflight(d.path(),&game,false).is_err());assert!(preflight(&game,d.path(),false).is_err());}}

 
// Instance-specific process identity survives launcher restarts. A recycled PID
// alone is never treated as proof that the previous Minecraft process exists.
#[cfg(windows)]mod game_identity{
 use super::*;
 use std::{ffi::c_void,os::windows::io::AsRawHandle,io::{Read,Write}};
 const QUERY:u32=0x1000;
 const SYNCHRONIZE:u32=0x100000;
 #[repr(C)]struct FileTime{low:u32,high:u32}
 #[repr(C)]struct ProcessEntry{size:u32,usage:u32,pid:u32,heap:usize,module:u32,threads:u32,parent:u32,priority:i32,flags:u32,exe:[u16;260]}
 #[link(name="kernel32")]extern "system"{
  fn GetProcessTimes(process:*mut c_void,creation:*mut FileTime,exit:*mut FileTime,kernel:*mut FileTime,user:*mut FileTime)->i32;
  fn OpenProcess(access:u32,inherit:i32,pid:u32)->*mut c_void;
  fn WaitForSingleObject(handle:*mut c_void,millis:u32)->u32;
  fn GetExitCodeProcess(handle:*mut c_void,code:*mut u32)->i32;
  fn QueryFullProcessImageNameW(handle:*mut c_void,flags:u32,name:*mut u16,size:*mut u32)->i32;
  fn CreateToolhelp32Snapshot(flags:u32,pid:u32)->*mut c_void;
  fn Process32FirstW(snapshot:*mut c_void,entry:*mut ProcessEntry)->i32;
  fn Process32NextW(snapshot:*mut c_void,entry:*mut ProcessEntry)->i32;
  fn CloseHandle(handle:*mut c_void)->i32;
 }
 struct Handle(*mut c_void);
 impl Drop for Handle{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
 fn open(pid:u32,rights:u32)->io::Result<Handle>{let h=unsafe{OpenProcess(rights,0,pid)};if h.is_null(){Err(io::Error::last_os_error())}else{Ok(Handle(h))}}
 fn created(handle:*mut c_void)->io::Result<u64>{
  let mut c=FileTime{low:0,high:0};let mut e=FileTime{low:0,high:0};let mut k=FileTime{low:0,high:0};let mut u=FileTime{low:0,high:0};
  if unsafe{GetProcessTimes(handle,&mut c,&mut e,&mut k,&mut u)}==0{return Err(io::Error::last_os_error())}
  Ok((u64::from(c.high)<<32)|u64::from(c.low))
 }
 fn image_name(handle:*mut c_void)->io::Result<String>{
  let mut name=vec![0u16;32768];let mut len=name.len() as u32;
  if unsafe{QueryFullProcessImageNameW(handle,0,name.as_mut_ptr(),&mut len)}==0{return Err(io::Error::last_os_error())}
  let path=String::from_utf16_lossy(&name[..len as usize]);path.rsplit(['\\','/']).next().filter(|n|!n.is_empty()).map(str::to_owned).ok_or_else(||io::Error::new(io::ErrorKind::InvalidData,"Missing process image"))
 }
 #[derive(serde::Serialize,serde::Deserialize,PartialEq,Eq,Debug)]struct Identity{pid:u32,created:u64,#[serde(default)]image:Option<String>}
 fn marker(dir:&Path)->PathBuf{dir.join("venbu-game-process.json")}
 fn read_identity(dir:&Path)->R<Option<Identity>>{
  let path=marker(dir);
  match fs::symlink_metadata(&path){Ok(_)=>{let meta=crate::mod_library::plain(&path)?;if !meta.is_file()||meta.len()>4096{return Err("Nieprawidłowy znacznik procesu Minecraft".into())}},Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.into())}
  let id:Identity=serde_json::from_reader(fs::File::open(&path)?.take(4096))?;
  if id.pid==0||id.created==0||id.image.as_ref().is_some_and(|s|s.is_empty()||s.len()>260||s.contains(['\\','/'])){return Err("Nieprawidłowa tożsamość procesu gry".into())}
  Ok(Some(id))
 }
 pub fn record(child:&Child,dir:&Path)->R<()>{
  let handle=child.as_raw_handle().cast();
  let id=Identity{pid:child.id(),created:created(handle)?,image:Some(image_name(handle)?)};
  let mut tmp=tempfile::NamedTempFile::new_in(dir)?;serde_json::to_writer(&mut tmp,&id)?;tmp.flush()?;tmp.as_file().sync_all()?;tmp.persist(marker(dir))?;Ok(())
 }
 fn clear_if_same(dir:&Path,id:&Identity)->R<()>{
  if read_identity(dir)?.as_ref()==Some(id){match fs::remove_file(marker(dir)){Ok(_)=>{},Err(e) if e.kind()==io::ErrorKind::NotFound=>{},Err(e)=>return Err(e.into())}}
  Ok(())
 }
 // The Child handle proves identity and exit even after a ten-hour session.
 // Remove only this child's marker before signaling the launcher.
 pub fn clear_exited(child:&Child,dir:&Path)->R<()>{
  let handle=child.as_raw_handle().cast();
  if unsafe{WaitForSingleObject(handle,0)}!=0{return Ok(())}
  if let Some(id)=read_identity(dir)?{if id.pid==child.id()&&id.created==created(handle)?{clear_if_same(dir,&id)?;}}
  Ok(())
 }
 fn snapshot_image(pid:u32)->io::Result<Option<String>>{
  let h=unsafe{CreateToolhelp32Snapshot(2,0)};
  if h as isize == -1{return Err(io::Error::last_os_error())}
  let snapshot=Handle(h);
  let mut row:ProcessEntry=unsafe{std::mem::zeroed()};row.size=std::mem::size_of::<ProcessEntry>() as u32;
  let mut ok=unsafe{Process32FirstW(snapshot.0,&mut row)};
  loop{
   if ok==0{let e=io::Error::last_os_error();return if e.raw_os_error()==Some(18){Ok(None)}else{Err(e)}}
   if row.pid==pid{let len=row.exe.iter().position(|c|*c==0).unwrap_or(row.exe.len());if len==0{return Err(io::Error::new(io::ErrorKind::InvalidData,"Empty process image"))}return Ok(Some(String::from_utf16_lossy(&row.exe[..len])))}
   ok=unsafe{Process32NextW(snapshot.0,&mut row)};
  }
 }
 fn snapshot_proves_stale(id:&Identity,observed:Option<&str>)->bool{
  // Legacy Venbu game markers were only written for java.exe. Keep both
  // conventional JVM names as possible matches; never unlock an inaccessible JVM.
  match observed{None=>true,Some(name)=>match &id.image{Some(expected)=>!name.eq_ignore_ascii_case(expected),None=>!name.eq_ignore_ascii_case("java.exe")&&!name.eq_ignore_ascii_case("javaw.exe")}}
 }
 fn active_error(id:&Identity)->Box<dyn std::error::Error>{format!("Minecraft tej instancji nadal działa (PID {}). Zamknij poprzednią grę przed kolejnym startem.",id.pid).into()}
 pub fn ensure_stopped(dir:&Path)->R<()>{
  let Some(id)=read_identity(dir)? else{return Ok(())};
  match open(id.pid,QUERY|SYNCHRONIZE){
   Ok(h)=>{
    if created(h.0)?==id.created{match unsafe{WaitForSingleObject(h.0,0)}{0=>{},258=>return Err(active_error(&id)),_=>return Err(io::Error::last_os_error().into())}}
   },
   Err(e) if e.raw_os_error()==Some(87)=>{},
   Err(e) if e.raw_os_error()==Some(5)=>{
    // A reduced-rights query can still establish a reused PID.
    match open(id.pid,QUERY){
     Ok(h)=>{
      if created(h.0)?==id.created{
       let mut code=259;
       if unsafe{GetExitCodeProcess(h.0,&mut code)}==0{return Err(io::Error::last_os_error().into())}
       if code==259{return Err(active_error(&id))}
      }
     },
     Err(q) if q.raw_os_error()==Some(87)=>{},
     Err(q) if q.raw_os_error()==Some(5)=>{
      let observed=snapshot_image(id.pid)?;
      if !snapshot_proves_stale(&id,observed.as_deref()){return Err(format!("Nie można potwierdzić zakończenia poprzedniego procesu Java (PID {}). Zamknij poprzednią grę; nie usuwaj blokady aktywnej instancji.",id.pid).into())}
     },
     Err(q)=>return Err(q.into())
    }
   },
   Err(e)=>return Err(format!("Nie można sprawdzić poprzedniego procesu Minecraft: {e}").into())
  }
  clear_if_same(dir,&id)
 }
 #[cfg(test)]mod tests{use super::*;
  #[test]fn tracks_exact_live_child_and_clears_after_exit(){let d=tempfile::tempdir().unwrap();let mut child=std::process::Command::new("cmd.exe").args(["/D","/C","ping -n 8 127.0.0.1 >nul"]).spawn().unwrap();record(&child,d.path()).unwrap();assert!(ensure_stopped(d.path()).is_err());assert!(snapshot_image(child.id()).unwrap().is_some());clear_exited(&child,d.path()).unwrap();assert!(marker(d.path()).exists());child.kill().unwrap();child.wait().unwrap();clear_exited(&child,d.path()).unwrap();assert!(!marker(d.path()).exists());assert!(ensure_stopped(d.path()).is_ok());}
  #[test]fn stale_pid_and_legacy_access_denied(){let id:Identity=serde_json::from_str(r#"{"pid":4,"created":1}"#).unwrap();assert!(snapshot_proves_stale(&id,Some("System")));assert!(snapshot_proves_stale(&id,None));assert!(!snapshot_proves_stale(&id,Some("JAVA.EXE")));assert!(!snapshot_proves_stale(&id,Some("javaw.exe")));let d=tempfile::tempdir().unwrap();fs::write(marker(d.path()),serde_json::to_vec(&id).unwrap()).unwrap();ensure_stopped(d.path()).unwrap();assert!(!marker(d.path()).exists());}
  #[test]fn reused_pid_never_treated_as_original(){let d=tempfile::tempdir().unwrap();let mut child=std::process::Command::new("cmd.exe").args(["/D","/C","ping -n 8 127.0.0.1 >nul"]).spawn().unwrap();let id=Identity{pid:child.id(),created:1,image:Some("java.exe".into())};fs::write(marker(d.path()),serde_json::to_vec(&id).unwrap()).unwrap();ensure_stopped(d.path()).unwrap();assert!(!marker(d.path()).exists());assert!(child.try_wait().unwrap().is_none());child.kill().unwrap();child.wait().unwrap();}
 }
}
#[cfg(windows)]pub use game_identity::{record as record_game_process,ensure_stopped as ensure_game_stopped,clear_exited as clear_exited_game};
#[cfg(not(windows))]pub fn record_game_process(_: &Child,_:&Path)->R<()>{Ok(())}
#[cfg(not(windows))]pub fn ensure_game_stopped(_:&Path)->R<()>{Ok(())}
#[cfg(not(windows))]pub fn clear_exited_game(_: &Child,_:&Path)->R<()>{Ok(())}

// Hide or restore only the top-level window owned by the exact Venbu process.
// No foreign window or Minecraft process is affected.
#[cfg(windows)]fn launcher_visibility(show:bool)->bool{
 use std::ffi::c_void;
 #[link(name="user32")]extern "system"{
  fn EnumWindows(callback:extern "system" fn(*mut c_void,isize)->i32,param:isize)->i32;
  fn GetWindowThreadProcessId(window:*mut c_void,pid:*mut u32)->u32;
  fn GetWindowTextW(window:*mut c_void,name:*mut u16,max:i32)->i32;
  fn IsIconic(window:*mut c_void)->i32;
  fn ShowWindow(window:*mut c_void,command:i32)->i32;
  fn ShowWindowAsync(window:*mut c_void,command:i32)->i32;
 }
 struct Query{pid:u32,show:bool,found:bool}
 extern "system" fn visit(window:*mut c_void,param:isize)->i32{
  let q=unsafe{&mut *(param as *mut Query)};let mut pid=0;unsafe{
   GetWindowThreadProcessId(window,&mut pid);
   if pid!=q.pid{return 1}
   let mut title=[0u16;128];let n=GetWindowTextW(window,title.as_mut_ptr(),title.len() as i32);
   if n>0&&String::from_utf16_lossy(&title[..n as usize])=="Venbu Launcher"{
    q.found=true;
    if q.show{ShowWindowAsync(window,if IsIconic(window)!=0{9}else{5});}
    else{ShowWindow(window,0);}
    return 0
   }
  }1
 }
 let mut q=Query{pid:std::process::id(),show,found:false};unsafe{EnumWindows(visit,&mut q as *mut Query as isize);}q.found
}
#[cfg(windows)]pub fn hide_launcher_window()->bool{launcher_visibility(false)}
#[cfg(windows)]pub fn restore_launcher_window(){launcher_visibility(true);}
#[cfg(not(windows))]pub fn hide_launcher_window()->bool{false}
#[cfg(not(windows))]pub fn restore_launcher_window(){}
#[cfg(all(test,windows))]mod game_return_tests{use super::*;
 #[test]fn monitor_signals_exact_game_exit(){for expected in [true,false]{let d=tempfile::tempdir().unwrap();let child=std::process::Command::new("cmd.exe").args(["/D","/C",if expected{"exit /b 0"}else{"exit /b 7"}]).spawn().unwrap();let rx=monitor(child,d.path().to_owned(),None);assert_eq!(rx.recv_timeout(Duration::from_secs(8)).unwrap().unwrap(),expected);assert!(d.path().join("venbu-process-status.txt").is_file());}}
}

#[cfg(test)]mod clean_context_tests{use super::*;#[test]fn clean_context_only_for_normal_run(){let d=tempfile::tempdir().unwrap();let p=d.path().join("log");let key="0123456789012345678901234567890123456789";fs::write(&p,format!("VENBU_CONTEXT {key}\nVENBU_GC G1\nVENBU_STARTUP_SAFE_MODE false\n")).unwrap();record_clean_session(d.path(),&p).unwrap();assert_eq!(fs::read_to_string(d.path().join("venbu-last-clean-context.txt")).unwrap().trim(),key);fs::write(&p,"VENBU_SAFE_RETRY early_exit=1\n").unwrap();assert!(record_clean_session(d.path(),&p).is_err());}}

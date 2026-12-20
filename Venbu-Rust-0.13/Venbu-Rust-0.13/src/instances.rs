use std::{fs,io,path::{Path,PathBuf},time::{SystemTime,UNIX_EPOCH}};
type R<T>=io::Result<T>;
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidInput,s)}
fn stamp()->u128{SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos()}
fn safe(p:&Path)->R<fs::Metadata>{
 let m=fs::symlink_metadata(p)?;
 if m.file_type().is_symlink(){return Err(invalid("Dowiązanie symboliczne"))}
 #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err(invalid("Reparse point"))}}
 Ok(m)
}
pub fn create(root:&Path)->R<PathBuf>{fs::create_dir_all(root)?;safe(root)?;let p=root.join(format!("instance-{}-{}",std::process::id(),stamp()));fs::create_dir(&p)?;Ok(p)}
fn toggle_name(name:&str)->R<String>{
 if let Some(base)=crate::mod_library::disabled_base(name){if base.len()<=4{return Err(invalid("Nieprawidłowa nazwa moda"))}return Ok(base.to_owned())}
 if crate::mod_library::active_name(name)&&name.len()>4{return Ok(format!("{name}.disabled"))}
 Err(invalid("Wybierz plik JAR lub JAR.disabled"))
}
#[cfg(windows)]
fn move_without_replace(src:&Path,dst:&Path)->R<()>{
 use std::os::windows::ffi::OsStrExt;
 #[link(name="kernel32")]
 extern "system" {fn MoveFileExW(existing:*const u16,new:*const u16,flags:u32)->i32;}
 let src:Vec<u16>=src.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
 let dst:Vec<u16>=dst.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
 // Same directory; no REPLACE_EXISTING and no cross-volume copy.
 if unsafe{MoveFileExW(src.as_ptr(),dst.as_ptr(),0)}==0{return Err(io::Error::last_os_error())}Ok(())
}
pub fn toggle_mod(dir:&Path,path:&Path)->R<PathBuf>{toggle_mod_impl(dir,path,false)}
// Only the mandatory-pack reconciler may restore a disabled managed FPS JAR.
pub(crate) fn restore_fps_mod(dir:&Path,path:&Path)->R<PathBuf>{toggle_mod_impl(dir,path,true)}
fn toggle_mod_impl(dir:&Path,path:&Path,restore_fps:bool)->R<PathBuf>{
 let root=dir.join("mods");safe(&root)?;
 if !safe(path)?.is_file(){return Err(invalid("To nie jest plik"))}
 let root=root.canonicalize()?;let src=path.canonicalize()?;
 if src.parent()!=Some(root.as_path()){return Err(invalid("Plik nie należy do aktywnego folderu mods"))}
 let name=src.file_name().and_then(|s|s.to_str()).ok_or_else(||invalid("Nieprawidłowa nazwa"))?;
 let described=crate::mod_library::describe(&src).ok();
 if restore_fps{
  if !described.as_ref().is_some_and(|m|crate::mod_library::managed_fps(m)&&!m.enabled&&m.error.is_none()){return Err(invalid("Nieprawidłowy plik zarządzanej paczki FPS"))}
 }else if name.to_ascii_lowercase().starts_with("venbu-fps-")||described.as_ref().is_some_and(crate::mod_library::managed_component){return Err(invalid("Komponent wydajności jest zarządzany automatycznie"))}
 let dest=root.join(toggle_name(name)?);
 #[cfg(windows)]
 {move_without_replace(&src,&dest)?;Ok(dest)}
 #[cfg(not(windows))]
 {
  // Retain the portable create-new fallback for non-Windows builds.
  let mut target=fs::OpenOptions::new().write(true).create_new(true).open(&dest)?;
  let result=(||->R<()>{let meta=safe(&src)?;let mut input=fs::File::open(&src)?;let n=io::copy(&mut std::io::Read::take(&mut input,meta.len().saturating_add(1)),&mut target)?;if n!=meta.len(){return Err(invalid("Plik zmienił się podczas przełączania"))}target.sync_all()?;drop(target);fs::remove_file(&src)?;Ok(())})();
  if result.is_err(){let _=fs::remove_file(&dest);}result?;Ok(dest)
 }
}
fn copy_file(src:&Path,dst:&Path)->R<()>{
 if !safe(src)?.is_file(){return Err(invalid("Nie jest zwykłym plikiem"))}
 let mut output=fs::OpenOptions::new().write(true).create_new(true).open(dst)?;io::copy(&mut fs::File::open(src)?,&mut output)?;Ok(())
}
fn backup_mods(src:&Path,dst:&Path,depth:u8,files:&mut usize,bytes:&mut u64)->R<()>{
 if depth>40||!safe(src)?.is_dir(){return Err(invalid("Nieprawidłowy folder kopii modów"))}
 fs::create_dir(dst)?;
 for entry in fs::read_dir(src)?{
  let e=entry?;let name=e.file_name();let path=e.path();let m=safe(&path)?;
  if m.is_dir(){backup_mods(&path,&dst.join(&name),depth+1,files,bytes)?;}
  else if m.is_file()&&(crate::mod_library::active_name(&name.to_string_lossy())||crate::mod_library::disabled_base(&name.to_string_lossy()).is_some()){
   snapshot_copy(&path,&dst.join(&name),depth+1,files,bytes)?;
  }
 }Ok(())
}
pub fn backup(dir:&Path,root:&Path)->R<PathBuf>{
 safe(dir)?;fs::create_dir_all(root)?;safe(root)?;
 let dir=dir.canonicalize()?;let root=root.canonicalize()?;
 if root.starts_with(&dir)||dir.starts_with(&root){return Err(invalid("Foldery nie mogą się zawierać"))}
 let dst=root.join(format!("backup-{}-{}",std::process::id(),stamp()));fs::create_dir(&dst)?;
 let result=(||->R<()>{
  for name in ["options.txt","options.venbu-backup.txt","servers.dat"]{let p=dir.join(name);if p.exists(){copy_file(&p,&dst.join(name))?;}}
  let mods=dir.join("mods");
  if mods.exists(){let mut files=0;let mut bytes=0;backup_mods(&mods,&dst.join("mods"),0,&mut files,&mut bytes)?;}
  Ok(())
 })();if result.is_err(){let _=fs::remove_dir_all(&dst);}result?;Ok(dst)
}
#[cfg(test)]mod tests{use super::*;#[test]fn reversible_names(){assert_eq!(toggle_name("a.jar").unwrap(),"a.jar.disabled");assert_eq!(toggle_name("a.jar.disabled").unwrap(),"a.jar");assert!(toggle_name("a.exe").is_err());}#[test]fn toggle_preserves_bytes_and_removes_old_name(){let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();let src=mods.join("a.jar");fs::write(&src,b"jar contents").unwrap();let disabled=toggle_mod(d.path(),&src).unwrap();assert!(!src.exists());assert_eq!(fs::read(&disabled).unwrap(),b"jar contents");let restored=toggle_mod(d.path(),&disabled).unwrap();assert!(!disabled.exists());assert_eq!(fs::read(restored).unwrap(),b"jar contents");}#[test]fn toggle_never_overwrites(){let root=std::env::temp_dir().join(format!("venbu-test-{}",stamp()));let dir=root.join("mods");fs::create_dir_all(&dir).unwrap();let a=dir.join("a.jar");let b=dir.join("a.jar.disabled");fs::write(&a,b"first").unwrap();fs::write(&b,b"second").unwrap();assert!(toggle_mod(&root,&a).is_err());assert_eq!(fs::read(&a).unwrap(),b"first");assert_eq!(fs::read(&b).unwrap(),b"second");fs::remove_dir_all(root).unwrap();}}

const SNAPSHOT_ROOTS:[&str;10]=["saves","mods","config","resourcepacks","shaderpacks","options.txt","servers.dat","optionsof.txt","optionsshaders.txt","defaultconfigs"];
const SNAPSHOT_MAX:u64=8*1024*1024*1024;
const SNAPSHOT_FILES:usize=100_000;
fn skip_snapshot_entry(low:&str)->bool{
 matches!(low,"session.lock"|".git"|".env")||["token","credential","password","secret"].iter().any(|s|low.contains(s))
}
fn snapshot_copy(src:&Path,dst:&Path,depth:u8,files:&mut usize,bytes:&mut u64)->R<()>{
 if depth>40{return Err(invalid("Zbyt głęboka struktura kopii"))}
 let m=safe(src)?;
 if m.is_dir(){fs::create_dir(dst)?;for entry in fs::read_dir(src)?{let e=entry?;let n=e.file_name();let low=n.to_string_lossy().to_ascii_lowercase();if skip_snapshot_entry(&low){continue}snapshot_copy(&e.path(),&dst.join(n),depth+1,files,bytes)?;}}
 else if m.is_file(){
  if *files>=SNAPSHOT_FILES||m.len()>SNAPSHOT_MAX.saturating_sub(*bytes){return Err(invalid("Przekroczono limit kopii (8 GiB / 100 000 plików)"))}
  let mut input=fs::File::open(src)?;let mut output=fs::OpenOptions::new().write(true).create_new(true).open(dst)?;
  let limit=SNAPSHOT_MAX.saturating_sub(*bytes);let mut bounded=std::io::Read::take(&mut input,limit+1);
  let n=if m.len()>=256*1024{
   let mut reader=io::BufReader::with_capacity(256*1024,bounded);
   io::copy(&mut reader,&mut output)?
  }else{io::copy(&mut bounded,&mut output)?};

  let after=safe(src)?;
  if n!=m.len()||n>limit||after.len()!=n||after.modified().ok()!=m.modified().ok(){return Err(invalid("Plik zmienił się podczas kopiowania"))}
  *files+=1;*bytes+=n;
 }else{return Err(invalid("Niedozwolony typ pliku"))}Ok(())
}
pub fn snapshot(dir:&Path,root:&Path)->R<PathBuf>{
 crate::guardian::ensure_game_stopped(dir).map_err(|e|invalid(&e.to_string()))?;safe(dir)?;fs::create_dir_all(root)?;safe(root)?;let dir=dir.canonicalize()?;let root=root.canonicalize()?;
 if root.starts_with(&dir)||dir.starts_with(&root){return Err(invalid("Foldery nie mogą się zawierać"))}
 let dst=root.join(format!("snapshot-{}-{}",std::process::id(),stamp()));fs::create_dir(&dst)?;
 let result=(||->R<()>{let mut files=0;let mut bytes=0;
 for name in SNAPSHOT_ROOTS{let src=dir.join(name);if src.exists(){snapshot_copy(&src,&dst.join(name),0,&mut files,&mut bytes)?;}}
 fs::write(dst.join("venbu-snapshot.txt"),format!("Files: {files}\nBytes: {bytes}\nRestore as a new independent instance in Venbu.\n"))?;Ok(())})();
 if result.is_err(){let _=fs::remove_dir_all(&dst);}result?;Ok(dst)
}
#[cfg(test)]mod snapshot_tests{use super::*;#[test]fn saves_and_settings(){let root=std::env::temp_dir().join(format!("venbu-snapshot-test-{}",stamp()));let game=root.join("game");fs::create_dir_all(game.join("saves/world")).unwrap();fs::write(game.join("saves/world/level.dat"),b"world").unwrap();fs::write(game.join("saves/world/session.lock"),b"lock").unwrap();fs::write(game.join("accounts.json"),b"private").unwrap();let p=snapshot(&game,&root.join("backups")).unwrap();assert_eq!(fs::read(p.join("saves/world/level.dat")).unwrap(),b"world");assert!(!p.join("accounts.json").exists());assert!(!p.join("saves/world/session.lock").exists());fs::remove_dir_all(root).unwrap();}}

#[cfg(test)]mod polish_tests{use super::*;#[test]fn backup_preserves_nested_and_disabled_mods(){let root=std::env::temp_dir().join(format!("venbu-polish-backup-{}",stamp()));let game=root.join("game");let mods=game.join("mods/1.21.4");fs::create_dir_all(&mods).unwrap();fs::write(mods.join("a.JAR.OFF"),b"mod").unwrap();fs::write(mods.join("readme.txt"),b"note").unwrap();let p=backup(&game,&root.join("backups")).unwrap();assert_eq!(fs::read(p.join("mods/1.21.4/a.JAR.OFF")).unwrap(),b"mod");assert!(!p.join("mods/1.21.4/readme.txt").exists());fs::remove_dir_all(root).unwrap();}}

 // Restore to a new instance, never replace the user's working worlds.
pub fn restore_snapshot(source:&Path,root:&Path)->R<PathBuf>{
 if !safe(source)?.is_dir()||!safe(&source.join("venbu-snapshot.txt"))?.is_file(){return Err(invalid("Wybierz folder kopii snapshot utworzonej przez Venbu"))}
 fs::create_dir_all(root)?;if !safe(root)?.is_dir(){return Err(invalid("Nieprawidłowy katalog instancji"))}
 let source=source.canonicalize()?;let root=root.canonicalize()?;
 if source.starts_with(&root)||root.starts_with(&source){return Err(invalid("Foldery nie mogą się zawierać"))}
 let stage=tempfile::Builder::new().prefix(".restore-").tempdir_in(&root)?;
 let mut files=0;let mut bytes=0;
 for name in SNAPSHOT_ROOTS{let src=source.join(name);if fs::symlink_metadata(&src).is_ok(){snapshot_copy(&src,&stage.path().join(name),0,&mut files,&mut bytes)?;}}
 if files==0{return Err(invalid("Kopia jest pusta"))}
 let dest=root.join(format!("instance-restored-{}-{}",std::process::id(),stamp()));
 fs::rename(stage.path(),&dest)?;Ok(dest)
}
#[cfg(test)]mod restore_snapshot_tests{use super::*;#[test]fn restore_creates_independent_copy(){
 let d=tempfile::tempdir().unwrap();let game=d.path().join("game");fs::create_dir_all(game.join("saves/world")).unwrap();fs::write(game.join("saves/world/level.dat"),b"before").unwrap();
 let backup=snapshot(&game,&d.path().join("backups")).unwrap();fs::write(game.join("saves/world/level.dat"),b"after").unwrap();
 let out=restore_snapshot(&backup,&d.path().join("instances")).unwrap();assert_eq!(fs::read(out.join("saves/world/level.dat")).unwrap(),b"before");assert_eq!(fs::read(game.join("saves/world/level.dat")).unwrap(),b"after");
}}

const PENDING_MODS:&str="venbu-pending-mods.txt";
pub fn clear_pending_mods(dir:&Path)->R<String>{
 crate::guardian::ensure_game_stopped(dir).map_err(|e|invalid(&e.to_string()))?;
 let p=dir.join(PENDING_MODS);
 match fs::symlink_metadata(&p){Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok("Brak zmian oczekujących.".into()),Err(e)=>Err(e),Ok(_)=>{if !safe(&p)?.is_file(){return Err(invalid("Invalid pending mod file"))}fs::remove_file(p)?;Ok("Anulowano zmiany oczekujące; pliki JAR nie zostały zmienione.".into())}}
}
pub fn apply_pending_mods(dir:&Path,mc:&str,loader:&str)->R<usize>{
 use crate::mod_library as lib;
 use std::collections::BTreeSet;
 let p=dir.join(PENDING_MODS);
 let metadata=match fs::symlink_metadata(&p){Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(0),Err(e)=>return Err(e),Ok(_)=>safe(&p)?};
 if loader!="fabric"{return Err(invalid("Pending Fabric mod changes: select Fabric or cancel queued changes in Tools."))}
 if !safe(dir)?.is_dir(){return Err(invalid("Invalid instance directory"))}
 let dir=dir.canonicalize()?;let dir=dir.as_path();let p=dir.join(PENDING_MODS);
 crate::guardian::ensure_game_stopped(dir).map_err(|e|invalid(&e.to_string()))?;
 if !metadata.is_file()||metadata.len()>65536{return Err(invalid("Invalid pending mod file"))}
 let raw=fs::read_to_string(&p)?;let mut lines=raw.lines();
 if lines.next()!=Some("VENBU_MOD_QUEUE_1"){return Err(invalid("Invalid pending mod header"))}
 let rows=lib::scan(dir).map_err(|e|invalid(&e.to_string()))?;
 let mut trial=rows.clone();let mut plan=Vec::<(PathBuf,PathBuf)>::new();let mut seen=BTreeSet::new();
 for line in lines{
  if plan.len()>=256{return Err(invalid("Too many pending changes"))}
  let parts=line.split('\t').collect::<Vec<_>>();let [want,name,len,mtime]=parts.as_slice()else{return Err(invalid("Invalid pending mod row"))};
  crate::engine::safe_mod_filename(name).map_err(|e|invalid(&e.to_string()))?;
  let enabled=match *want{"1"=>true,"0"=>false,_=>return Err(invalid("Invalid pending mod state"))};
  if !seen.insert(name.to_ascii_lowercase()){return Err(invalid("Duplicate pending mod"))}
  let idx=rows.iter().position(|m|m.name==*name).ok_or_else(||invalid("Queued JAR missing or renamed; cancel pending changes in Tools"))?;
  let row=&rows[idx];
  if row.enabled==enabled||row.error.is_some()||lib::managed_component(row)||!lib::supports(row,loader){return Err(invalid("Queued mod changed, invalid, or managed by Venbu"))}
  let meta=safe(&row.path)?;
  let ms=meta.modified()?.duration_since(UNIX_EPOCH).map_err(|_|invalid("Invalid file timestamp"))?.as_millis();
  if len.parse::<u64>().ok()!=Some(meta.len())||mtime.parse::<u128>().ok()!=Some(ms){return Err(invalid("Queued JAR changed on disk; cancel pending changes in Tools"))}
  let src=row.path.canonicalize()?;let dest=src.with_file_name(toggle_name(name)?);
  if fs::symlink_metadata(&dest).is_ok(){return Err(invalid("Destination JAR already exists"))}
  trial[idx].enabled=enabled;
  plan.push((src,dest));
 }
 let issues=lib::preflight_rows(&trial,mc,loader);
 if !issues.is_empty(){return Err(invalid(&issues.join("\n")))}
 let original=rows.iter().filter(|m|m.enabled).flat_map(|m|m.ids.iter()).collect::<BTreeSet<_>>();
 let provided=trial.iter().filter(|m|m.enabled).flat_map(|m|m.ids.iter()).collect::<BTreeSet<_>>();
 for m in trial.iter().filter(|m|m.enabled){if m.required.iter().any(|id|original.contains(id)&&!provided.contains(id)){return Err(invalid("Pending change removes a known required dependency"))}}
 if fs::read_to_string(&p)?!=raw{return Err(invalid("Pending changes modified concurrently"))}
 let mut applied=Vec::<(PathBuf,PathBuf)>::new();
 for (src,_dst) in &plan{
  match toggle_mod(dir,src){
   Ok(actual)=>applied.push((src.clone(),actual)),
   other=>{for (old,new) in applied.iter().rev(){if fs::symlink_metadata(old).is_ok(){return Err(invalid("Rollback conflict; JARs preserved"))}#[cfg(windows)] move_without_replace(new,old)?;#[cfg(not(windows))] fs::rename(new,old)?;}return Err(invalid(&format!("Pending change failed: {other:?}")))}
  }
 }
 if let Err(e)=fs::remove_file(&p){for (old,new) in applied.iter().rev(){if fs::symlink_metadata(old).is_ok(){return Err(invalid("Queue cleanup failed; rollback conflict; JARs preserved"))}#[cfg(windows)] move_without_replace(new,old)?;#[cfg(not(windows))] fs::rename(new,old)?;}return Err(e)}Ok(applied.len())
}
#[cfg(test)]mod pending_mod_tests{use super::*;
 fn jar(p:&Path,id:&str){use std::io::Write;let mut z=zip::ZipWriter::new(fs::File::create(p).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":id,"version":"1"})).unwrap()).unwrap();z.finish().unwrap();}
 fn row(p:&Path,want:u8)->String{let m=fs::metadata(p).unwrap();format!("{want}\t{}\t{}\t{}",p.file_name().unwrap().to_str().unwrap(),m.len(),m.modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_millis())}
 #[test]fn enable_disable_and_stale(){let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();let a=mods.join("a.jar");let b=mods.join("b.jar.off");jar(&a,"a");jar(&b,"b");let q=d.path().join(PENDING_MODS);fs::write(&q,format!("VENBU_MOD_QUEUE_1\n{}\n{}\n",row(&a,0),row(&b,1))).unwrap();assert_eq!(apply_pending_mods(d.path(),"1.21.4","fabric").unwrap(),2);assert!(mods.join("a.jar.disabled").is_file()&&mods.join("b.jar").is_file());assert!(!q.exists());fs::write(&q,"VENBU_MOD_QUEUE_1\n1\t../a.jar\t1\t1\n").unwrap();assert!(apply_pending_mods(d.path(),"1.21.4","fabric").is_err());assert!(q.exists());clear_pending_mods(d.path()).unwrap();}
}

fn exists_checked(p:&Path)->R<bool>{match fs::symlink_metadata(p){Ok(_)=>Ok(true),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(false),Err(e)=>Err(e)}}
const IAS_STORE:&str="_IAS_ACCOUNTS_DO_NOT_SEND_TO_ANYONE";
const IAS_BLOB:&str="accounts_v1.do_not_send_to_anyone";
fn copy_ias_local(source:&Path,dest:&Path,files:&mut usize,bytes:&mut u64)->R<()>{
 let root=source.join(IAS_STORE);
 if !exists_checked(&root)?{return Ok(())}
 // Only the documented storage for an active IAS mod in the selected instance.
 let active=crate::mod_library::scan_active_root(source).map_err(|_|invalid("Nie można sprawdzić aktywnego moda IAS"))?.iter().any(|m|m.enabled&&m.ids.contains("ias")&&m.error.is_none());
 if !active{return Ok(())}
 if !safe(&root)?.is_dir(){return Err(invalid("Nieprawidłowy katalog IAS"))}
 let hidden=root.join(".hidden");if !exists_checked(&hidden)?{return Ok(())}
 if !safe(&hidden)?.is_dir(){return Err(invalid("Nieprawidłowy katalog IAS"))}
 let blob=hidden.join(IAS_BLOB);if !exists_checked(&blob)?{return Ok(())}
 let meta=safe(&blob)?;if !meta.is_file()||meta.len()>16*1024*1024{return Err(invalid("Nieprawidłowy lokalny zapis IAS"))}
 let target=dest.join(IAS_STORE).join(".hidden");fs::create_dir_all(&target)?;
 // Preserve the bytes exactly as IAS wrote them. No keys or account contents are inspected.
 snapshot_copy(&blob,&target.join(IAS_BLOB),0,files,bytes).map_err(|_|invalid("Lokalny zapis IAS zmienił się podczas startu lub nie można go skopiować. Ponów GRAJ+."))?;
 let shown=hidden.join("game_disclaimer_shown");
 if exists_checked(&shown)?{let m=safe(&shown)?;if m.is_file()&&m.len()<=1024{snapshot_copy(&shown,&target.join("game_disclaimer_shown"),0,files,bytes)?;}}
 Ok(())
}
#[cfg(test)]mod ias_session_tests{use super::*;use std::io::Write;
 fn ias_jar(dir:&Path){fs::create_dir_all(dir.join("mods")).unwrap();let f=fs::File::create(dir.join("mods/ias.jar")).unwrap();let mut z=zip::ZipWriter::new(f);z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(br#"{"schemaVersion":1,"id":"ias","version":"9.0.6","name":"IAS","depends":{"minecraft":"1.21.4"}}"#).unwrap();z.finish().unwrap();}
 #[test]fn ias_store_is_local_only_and_independent(){let d=tempfile::tempdir().unwrap();let game=d.path().join("game");let hidden=game.join(IAS_STORE).join(".hidden");fs::create_dir_all(&hidden).unwrap();ias_jar(&game);fs::write(hidden.join(IAS_BLOB),b"synthetic opaque fixture").unwrap();fs::write(hidden.join("game_disclaimer_shown"),b"").unwrap();fs::write(hidden.join("unrelated.json"),b"exclude").unwrap();fs::write(game.join("accounts.json"),b"exclude").unwrap();let root=d.path().join("sessions");let a=clone_parallel(&game,&root).unwrap();let b=clone_parallel(&game,&root).unwrap();let rel=Path::new(IAS_STORE).join(".hidden");assert_eq!(fs::read(a.join(&rel).join(IAS_BLOB)).unwrap(),b"synthetic opaque fixture");assert!(b.join(&rel).join("game_disclaimer_shown").is_file());assert!(!a.join(&rel).join("unrelated.json").exists());assert!(!a.join("accounts.json").exists());fs::write(a.join(&rel).join(IAS_BLOB),b"changed").unwrap();assert_eq!(fs::read(hidden.join(IAS_BLOB)).unwrap(),b"synthetic opaque fixture");assert_eq!(fs::read(b.join(&rel).join(IAS_BLOB)).unwrap(),b"synthetic opaque fixture");let snap=snapshot(&game,&d.path().join("backups")).unwrap();assert!(!snap.join(IAS_STORE).exists());}
 #[test]fn no_active_ias_means_no_account_copy(){let d=tempfile::tempdir().unwrap();let game=d.path().join("game");let hidden=game.join(IAS_STORE).join(".hidden");fs::create_dir_all(&hidden).unwrap();fs::write(hidden.join(IAS_BLOB),b"synthetic").unwrap();let a=clone_parallel(&game,&d.path().join("sessions")).unwrap();assert!(!a.join(IAS_STORE).exists());}
}
#[cfg(test)]
pub fn clone_parallel(source:&Path,root:&Path)->R<PathBuf>{clone_for_play(source,root,true)}
#[cfg(test)]
pub fn clone_for_play(source:&Path,root:&Path,include_disabled:bool)->R<PathBuf>{clone_session(source,root,include_disabled,false)}
pub fn clone_session(source:&Path,root:&Path,include_disabled:bool,light:bool)->R<PathBuf>{
 clone_session_timed(source,root,include_disabled,light,|_|{})
}
pub fn clone_session_timed(source:&Path,root:&Path,include_disabled:bool,light:bool,completed:impl FnMut(&'static str))->R<PathBuf>{
 clone_prepared(source,root,include_disabled,light,None,completed)
}
pub fn clone_prepared(source:&Path,root:&Path,include_disabled:bool,light:bool,prepared:Option<std::sync::mpsc::Receiver<PackStage>>,mut completed:impl FnMut(&'static str))->R<PathBuf>{
 if !safe(source)?.is_dir(){return Err(invalid("Nieprawidłowa instancja źródłowa"))}
 let source=source.canonicalize()?;
 let root_path=std::path::absolute(root)?;
 if root_path.starts_with(&source){return Err(invalid("Foldery sesji nie mogą się zawierać"))}
 fs::create_dir_all(&root_path)?;if !safe(&root_path)?.is_dir(){return Err(invalid("Nieprawidłowy folder sesji"))}
 let canonical_root=root_path.canonicalize()?;
 if canonical_root.starts_with(&source)||source.starts_with(&canonical_root){return Err(invalid("Foldery sesji nie mogą się zawierać"))}
 let stage=tempfile::Builder::new().prefix("session-").tempdir_in(&root_path)?;
 let mut files=0;let mut bytes=0;
 for name in ["config","options.txt","servers.dat","optionsof.txt","optionsshaders.txt","defaultconfigs"]{
  let src=source.join(name);match fs::symlink_metadata(&src){Ok(_)=>snapshot_copy(&src,&stage.path().join(name),0,&mut files,&mut bytes)?,Err(e) if e.kind()==io::ErrorKind::NotFound=>{},Err(e)=>return Err(e)}
 }
 completed("GRAJ+ · ustawienia");
 if !light{
  let staged=prepared.and_then(|rx|rx.recv_timeout(std::time::Duration::from_secs(8)).ok());
  if let Some(p)=staged.filter(|p|p.matches(&source,files,bytes)){
   p.transfer(stage.path(),&mut files,&mut bytes)?;
   completed("GRAJ+ · gotowe paczki i shadery");
  }else{
   copy_session_packs(&source,stage.path(),&mut files,&mut bytes)?;
   completed("GRAJ+ · paczki zasobów i shadery");
  }
 }
 let mods=source.join("mods");
 if exists_checked(&mods)?{
  if !safe(&mods)?.is_dir(){return Err(invalid("Nieprawidłowy folder mods"))}
  let dest=stage.path().join("mods");fs::create_dir(&dest)?;
  copy_session_mods(&mods,&dest,include_disabled,&mut files,&mut bytes)?;
 }
 completed("GRAJ+ · mody");
 let managed=source.join("venbu-core-managed");
 if exists_checked(&managed)?{
  if !safe(&managed)?.is_dir(){return Err(invalid("Nieprawidłowy katalog Core"))}
  let dest=stage.path().join("venbu-core-managed");fs::create_dir(&dest)?;
  for e in fs::read_dir(&managed)?{let e=e?;let name=e.file_name();let n=name.to_string_lossy();
   if n.strip_suffix(".receipt").is_some_and(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())){
    let p=e.path();let m=safe(&p)?;if !m.is_file()||m.len()>256{return Err(invalid("Nieprawidłowe potwierdzenie Core"))}snapshot_copy(&p,&dest.join(&name),0,&mut files,&mut bytes)?;
   }
  }
 }
 copy_ias_local(&source,stage.path(),&mut files,&mut bytes)?;
 fs::write(stage.path().join("venbu-session.txt"),format!("Independent local session. Files: {files}\\nBytes: {bytes}\\nWorlds, logs and launcher account data are not copied. If IAS is active, its private local store may be present. Never share this folder. No automatic merge or deletion.\\n"))?;
 Ok(stage.keep())
}
#[cfg(test)]mod parallel_copy_tests{use super::*;#[test]fn independent_session_preserves_active_files_and_excludes_live_state(){let d=tempfile::tempdir().unwrap();let source=d.path().join("game");fs::create_dir_all(source.join("mods/archived")).unwrap();fs::create_dir_all(source.join("saves/live")).unwrap();fs::create_dir_all(source.join("config")).unwrap();fs::write(source.join("mods/test.jar"),b"mod").unwrap();fs::write(source.join("mods/off.jar.disabled"),b"disabled").unwrap();fs::write(source.join("mods/archived/old.jar"),b"archive").unwrap();fs::write(source.join("config/settings.json"),b"{}").unwrap();fs::write(source.join("options.txt"),b"original").unwrap();fs::write(source.join("saves/live/level.dat"),b"world").unwrap();fs::write(source.join("venbu-game.log"),b"log").unwrap();fs::write(source.join("venbu-game-process.json"),b"pid").unwrap();fs::write(source.join("accounts.json"),b"secret").unwrap();let root=d.path().join("sessions");fs::create_dir_all(source.join("shaderpacks")).unwrap();
 fs::write(source.join("shaderpacks/test.zip"),b"pack").unwrap();
 let light=clone_session(&source,&root,false,true).unwrap();
 assert!(!light.join("shaderpacks").exists());
 let lean=clone_for_play(&source,&root,false).unwrap();
 assert!(lean.join("shaderpacks/test.zip").is_file());
 assert!(lean.join("mods/test.jar").is_file());
 assert!(!lean.join("mods/off.jar.disabled").exists());
 assert!(source.join("mods/off.jar.disabled").is_file());
 let a=clone_parallel(&source,&root).unwrap();let b=clone_parallel(&source,&root).unwrap();assert_ne!(a,b);for p in [&a,&b]{assert_eq!(fs::read(p.join("mods/test.jar")).unwrap(),b"mod");assert!(p.join("mods/off.jar.disabled").is_file());assert!(p.join("config/settings.json").is_file());for n in ["saves","mods/archived","venbu-game.log","venbu-game-process.json","accounts.json"]{assert!(!p.join(n).exists());}}fs::write(a.join("options.txt"),b"changed").unwrap();assert_eq!(fs::read(source.join("options.txt")).unwrap(),b"original");assert_eq!(fs::read(b.join("options.txt")).unwrap(),b"original");assert!(clone_parallel(&source,&source.join("sessions")).is_err());}}

// Queue loose files from both pack directories together. Unpacked trees
// retain the recursive snapshot filters, depth limit and byte budget.
fn copy_session_packs(source:&Path,dest:&Path,files:&mut usize,bytes:&mut u64)->R<()>{
 let mut jobs=Vec::new();
 let mut queued_bytes=0;
 let (mut count,mut size)=(*files,*bytes);
 for folder in ["resourcepacks","shaderpacks"]{
  let src=source.join(folder);
  let dst=dest.join(folder);
  if !exists_checked(&src)?{continue}
  if !safe(&src)?.is_dir(){return Err(invalid("Nieprawidłowy folder paczek"))}
  fs::create_dir(&dst)?;
  for entry in fs::read_dir(&src)?{
   let entry=entry?;
   let name=entry.file_name();
   if skip_snapshot_entry(&name.to_string_lossy().to_ascii_lowercase()){continue}
   let path=entry.path();
   let target=dst.join(name);
   let meta=safe(&path)?;
   if meta.is_dir(){
    snapshot_copy(&path,&target,1,&mut count,&mut size)?;
    continue
   }
   if !meta.is_file(){return Err(invalid("Niedozwolony typ pliku paczki"))}
   if count>=SNAPSHOT_FILES||meta.len()>SNAPSHOT_MAX.saturating_sub(size){
    return Err(invalid("Przekroczono limit kopii (8 GiB / 100 000 plików)"))
   }
   count+=1;
   size+=meta.len();
   queued_bytes+=meta.len();
   jobs.push(SessionFile{src:path,dst:target,size:meta.len(),modified:meta.modified().ok()});
  }
 }
 run_session_copy(jobs,queued_bytes,2)?;
 *files=count;
 *bytes=size;
 Ok(())
}
struct SessionFile{src:PathBuf,dst:PathBuf,size:u64,modified:Option<SystemTime>}
fn copy_file_batch(batch:&[SessionFile])->R<()>{
 use std::io::{Read,Write};
 if batch.is_empty(){return Ok(())}
 let mut buffer=vec![0u8;256*1024];
 for job in batch{
  let meta=safe(&job.src)?;
  if !meta.is_file()||meta.len()!=job.size||meta.modified().ok()!=job.modified{return Err(invalid("Plik sesji zmienił się przed kopiowaniem"))}
  let mut input=fs::File::open(&job.src)?;
  let mut output=fs::OpenOptions::new().write(true).create_new(true).open(&job.dst)?;
  let mut left=job.size;
  while left!=0{
   let n=left.min(buffer.len() as u64) as usize;
   input.read_exact(&mut buffer[..n])?;
   output.write_all(&buffer[..n])?;
   left-=n as u64;
  }
  let after=safe(&job.src)?;
  if !after.is_file()||after.len()!=job.size||after.modified().ok()!=job.modified||input.read(&mut buffer[..1])?!=0{
   return Err(invalid("Plik sesji zmienił się podczas kopiowania"))
  }
 }
 Ok(())
}
fn copy_session_mods(src:&Path,dst:&Path,disabled:bool,files:&mut usize,bytes:&mut u64)->R<()>{
 let mut jobs=Vec::new();
 let mut total=0u64;
 for entry in fs::read_dir(src)?{
  let entry=entry?;let name=entry.file_name();let n=name.to_string_lossy();
  if !(crate::mod_library::active_name(&n)||(disabled&&crate::mod_library::disabled_base(&n).is_some())){continue}
  let m=safe(&entry.path())?;
  if !m.is_file(){return Err(invalid("Nieprawidłowy plik moda"))}
  if jobs.len()>=SNAPSHOT_FILES.saturating_sub(*files)||m.len()>SNAPSHOT_MAX.saturating_sub(*bytes).saturating_sub(total){
   return Err(invalid("Przekroczono limit kopii (8 GiB / 100 000 plików)"))
  }
  total+=m.len();
  jobs.push(SessionFile{src:entry.path(),dst:dst.join(&name),size:m.len(),modified:m.modified().ok()});
 }
 let count=jobs.len();
 run_session_copy(jobs,total,4)?;
 *files+=count;*bytes+=total;Ok(())
}
fn run_session_copy(jobs:Vec<SessionFile>,total:u64,min_files:usize)->R<()>{
 if jobs.len()>=min_files&&total>=8*1024*1024&&crate::performance::logical_cpus()>=4&&crate::performance::memory().1>=6{
  copy_two_lanes(jobs)?;
 }else{copy_file_batch(&jobs)?;}
 Ok(())
}
#[test]
fn session_jar_limits_and_independence(){
 let t=tempfile::tempdir().unwrap();let src=t.path().join("mods");let dst=t.path().join("out");
 fs::create_dir(&src).unwrap();fs::create_dir(&dst).unwrap();
 let p=src.join("a.jar");fs::write(&p,vec![42u8;262145]).unwrap();
 let mut files=0;let mut size=SNAPSHOT_MAX-1;
 assert!(copy_session_mods(&src,&dst,false,&mut files,&mut size).is_err());
 assert!(!dst.join("a.jar").exists());
 size=0;copy_session_mods(&src,&dst,false,&mut files,&mut size).unwrap();
 assert_eq!((files,size),(1,262145));
 fs::write(dst.join("a.jar"),b"edited").unwrap();
 assert_eq!(fs::read(&p).unwrap(),vec![42u8;262145]);
 assert!(copy_session_mods(&src,&dst,false,&mut files,&mut size).is_err());
}

fn copy_two_lanes(mut jobs:Vec<SessionFile>)->R<()>{
  jobs.sort_unstable_by_key(|j|std::cmp::Reverse(j.size));
  let mut lanes=[Vec::new(),Vec::new()];let mut load=[0u64;2];
  for job in jobs{let i=usize::from(load[1]<load[0]);load[i]+=job.size;lanes[i].push(job);}
  std::thread::scope(|scope|->R<()>{
   let worker=scope.spawn(||copy_file_batch(&lanes[1]));
   let local=copy_file_batch(&lanes[0]);
   worker.join().map_err(|_|invalid("Przerwano kopiowanie plików sesji"))??;
   local
  })?;
 Ok(())
}
#[test]
fn parallel_session_jars_are_exact(){
 let t=tempfile::tempdir().unwrap();
 let mut jobs=Vec::new();
 for i in 1..=6{
  let src=t.path().join(format!("src{i}.jar"));let dst=t.path().join(format!("dst{i}.jar"));
  fs::write(&src,vec![i as u8;65537*i]).unwrap();
  let meta=safe(&src).unwrap();jobs.push(SessionFile{src,dst,size:meta.len(),modified:meta.modified().ok()});
 }
 copy_two_lanes(jobs).unwrap();
 for i in 1..=6{assert_eq!(fs::read(t.path().join(format!("dst{i}.jar"))).unwrap(),vec![i as u8;65537*i]);}
}

#[test]
fn session_pack_copy_filters_and_limits(){
 let t=tempfile::tempdir().unwrap();
 let game=t.path().join("game");
 let out=t.path().join("out");
 fs::create_dir_all(game.join("resourcepacks/custom")).unwrap();
 fs::create_dir_all(game.join("shaderpacks")).unwrap();
 fs::create_dir(&out).unwrap();
 for (name,data) in [("resourcepacks/custom/pack.mcmeta","meta"),("resourcepacks/a.zip","aaa"),
  ("shaderpacks/b.zip","bbb"),("shaderpacks/Token.txt","private"),("resourcepacks/custom/.env","private")]{
  fs::write(game.join(name),data).unwrap();
 }
 let mut count=1;
 let mut size=5;
 copy_session_packs(&game,&out,&mut count,&mut size).unwrap();
 assert_eq!((count,size),(4,15));
 assert_eq!(fs::read(out.join("resourcepacks/custom/pack.mcmeta")).unwrap(),b"meta");
 assert!(!out.join("shaderpacks/Token.txt").exists());
 assert!(!out.join("resourcepacks/custom/.env").exists());
 fs::write(out.join("shaderpacks/b.zip"),"changed").unwrap();
 assert_eq!(fs::read(game.join("shaderpacks/b.zip")).unwrap(),b"bbb");
 for (mut files,mut bytes) in [(SNAPSHOT_FILES-2,0),(0,SNAPSHOT_MAX-9)]{
  let tmp=tempfile::tempdir().unwrap();
  let before=(files,bytes);
  assert!(copy_session_packs(&game,tmp.path(),&mut files,&mut bytes).is_err());
  assert_eq!((files,bytes),before);
 }
}
#[test]
fn session_pack_timings_and_light_mode(){
 let t=tempfile::tempdir().unwrap();
 let game=t.path().join("game");
 let root=t.path().join("sessions");
 for folder in ["resourcepacks","shaderpacks"]{
  fs::create_dir_all(game.join(folder)).unwrap();
  fs::write(game.join(folder).join("test.zip"),vec![42u8;4*1024*1024]).unwrap();
 }
 for light in [true,false]{
  let mut phases=Vec::new();
  let dir=clone_session_timed(&game,&root,false,light,|phase|phases.push(phase)).unwrap();
  assert_eq!(phases.len(),if light{2}else{3});
  for folder in ["resourcepacks","shaderpacks"]{
   let p=dir.join(folder).join("test.zip");
   if light{assert!(!p.exists())}else{assert_eq!(fs::read(p).unwrap(),vec![42u8;4*1024*1024]);}
  }
 }
}

// A single disposable copy. No hard links, no shared writable game files.
#[derive(PartialEq,Debug,Default)]
struct PackIndex {
 entries:std::collections::BTreeMap<PathBuf,(bool,u64,SystemTime)>,
 files:usize, bytes:u64,
}
impl PackIndex {
 fn scan(base:&Path)->R<Self>{
  let mut idx=Self::default();
  for name in ["resourcepacks","shaderpacks"]{
   if exists_checked(&base.join(name))?{idx.visit(base,PathBuf::from(name),0)?;}
  }
  Ok(idx)
 }
 fn visit(&mut self,base:&Path,rel:PathBuf,depth:u8)->R<()>{
  if depth>40||self.entries.len()>=SNAPSHOT_FILES{return Err(invalid("Pack index limit"))}
  let path=base.join(&rel);
  let m=safe(&path)?;
  self.entries.insert(rel.clone(),(m.is_dir(),m.len(),m.modified()?));
  if m.is_dir(){
   for entry in fs::read_dir(path)?{
    let name=entry?.file_name();
    if !skip_snapshot_entry(&name.to_string_lossy().to_ascii_lowercase()){
     self.visit(base,rel.join(name),depth+1)?;
    }
   }
  }else if m.is_file()&&m.len()<=SNAPSHOT_MAX.saturating_sub(self.bytes){
   self.files+=1;self.bytes+=m.len();
  }else{return Err(invalid("Invalid pack file"))}
  Ok(())
 }
}
pub struct PackStage{dir:tempfile::TempDir,source:PathBuf,original:PackIndex,copy:PackIndex}
impl PackStage {
 fn build(source:&Path,root:&Path,original:PackIndex)->R<Self>{
  let dir=tempfile::Builder::new().prefix("venbu-packs-").tempdir_in(root)?;
  let (mut files,mut bytes)=(0,0);
  copy_session_packs(source,dir.path(),&mut files,&mut bytes)?;
  let copy=PackIndex::scan(dir.path())?;
  if (files,bytes)!=(original.files,original.bytes)||copy.files!=files||copy.bytes!=bytes||
   !copy.entries.keys().eq(original.entries.keys())||PackIndex::scan(source)?!=original{return Err(invalid("Packs changed"))}
  Ok(Self{dir,source:source.into(),original,copy})
 }
 fn matches(&self,source:&Path,files:usize,bytes:u64)->bool{
  self.source==source&&files+self.original.files<=SNAPSHOT_FILES&&bytes+self.original.bytes<=SNAPSHOT_MAX
   &&safe(self.dir.path()).is_ok_and(|m|m.is_dir())
   &&PackIndex::scan(source).is_ok_and(|i|i==self.original)
   &&PackIndex::scan(self.dir.path()).is_ok_and(|i|i==self.copy)
 }
 fn transfer(self,dest:&Path,files:&mut usize,bytes:&mut u64)->R<()>{
  for name in ["resourcepacks","shaderpacks"]{
   if self.copy.entries.contains_key(Path::new(name)){
    fs::rename(self.dir.path().join(name),dest.join(name))?;
   }
  }
  *files+=self.copy.files;*bytes+=self.copy.bytes;Ok(())
 }
}
pub fn prepare_packs(source:&Path,root:&Path)->Option<PackStage>{
 if !safe(source).ok()?.is_dir(){return None}
 let source=source.canonicalize().ok()?;
 let root=root.canonicalize().ok()?;
 if root.starts_with(&source)||!safe(&root).ok()?.is_dir(){return None}
 let index=PackIndex::scan(&source).ok()?;
 if index.files==0||index.bytes>2*1024*1024*1024||crate::guardian::free_space(&root).ok()?<index.bytes+3*1024*1024*1024{return None}
 PackStage::build(&source,&root,index).ok()
}
#[test]
fn ready_packs_are_independent_and_stale_copies_are_refused(){
 let temp=tempfile::tempdir().unwrap();
 let game=temp.path().join("game");
 let file=game.join("resourcepacks/custom/pack.mcmeta");
 fs::create_dir_all(file.parent().unwrap()).unwrap();
 fs::write(&file,b"one").unwrap();
 let game=game.canonicalize().unwrap();
 let make=||PackStage::build(&game,temp.path(),PackIndex::scan(&game).unwrap()).unwrap();
 let p=make();
 assert!(p.matches(&game,0,0));
 assert!(!p.matches(&game,SNAPSHOT_FILES,0));
 assert!(!p.matches(&game,0,SNAPSHOT_MAX));
 let(tx,rx)=std::sync::mpsc::channel();tx.send(p).unwrap();
 let mut labels=Vec::new();
 let dest=clone_prepared(&game,&temp.path().join("sessions"),false,false,Some(rx),|l|labels.push(l)).unwrap();
 assert!(labels.contains(&"GRAJ+ · gotowe paczki i shadery"));
 fs::write(dest.join("resourcepacks/custom/pack.mcmeta"),b"two").unwrap();
 assert_eq!(fs::read(&file).unwrap(),b"one");
 let p=make();
 fs::write(p.dir.path().join("resourcepacks/extra"),b"x").unwrap();
 assert!(!p.matches(&game,0,0));
 let p=make();
 fs::write(&file,b"changed").unwrap();
 assert!(!p.matches(&game,0,0));
}

// Only remember a client already used by a confirmed normal Fabric launch.
// Never carry arbitrary .fabric contents, lock files or processed mods across.
#[derive(PartialEq,Clone)]
pub struct FabricClient{source:PathBuf,folder:String,identity:String}
static CONFIRMED_CLIENT:std::sync::Mutex<Option<(FabricClient,[u8;32])>>=std::sync::Mutex::new(None);
impl FabricClient {
 pub fn key(source:&Path,mc:&str,profile:&serde_json::Value,game_hash:&str)->Option<Self>{
  let loader=profile["libraries"].as_array()?.iter().find_map(|v|v["name"].as_str()?.strip_prefix("net.fabricmc:fabric-loader:"))?;
  if ![mc,loader].iter().all(|v|!v.is_empty()&&v.bytes().all(|b|b.is_ascii_digit()||b==b'.')){return None}
  Some(Self{source:source.canonicalize().ok()?,folder:format!("minecraft-{mc}-{loader}"),identity:format!("{game_hash}:{profile}")})
 }
 fn read(&self)->Option<Vec<u8>>{
  let mut path=self.source.clone();
  for part in [".fabric","remappedJars",self.folder.as_str()]{
   path.push(part);if !safe(&path).ok()?.is_dir(){return None}
  }
  if exists_checked(&path.join("client-intermediary.jar.tmp")).ok()?{return None}
  path.push("client-intermediary.jar");
  let m=safe(&path).ok()?;
  if !m.is_file()||m.len()==0||m.len()>128*1024*1024{return None}
  let mut bytes=Vec::with_capacity(m.len() as usize);
  let mut input=io::Read::take(fs::File::open(&path).ok()?,m.len()+1);
  io::Read::read_to_end(&mut input,&mut bytes).ok()?;
  if bytes.len() as u64!=m.len()||safe(&path).ok()?.modified().ok()?!=m.modified().ok()?{return None}
  Some(bytes)
 }
 fn digest(data:&[u8])->[u8;32]{use sha2::Digest;sha2::Sha256::digest(data).into()}
 pub fn confirm(&self){
  let Some(data)=self.read() else{return};
  let Ok(mut jar)=zip::ZipArchive::new(io::Cursor::new(&data)) else{return};
  if jar.by_name("net/minecraft/client/main/Main.class").is_err()||jar.by_name("net/minecraft/class_310.class").is_err(){return}
  let hash=Self::digest(&data);
  if let Ok(mut cache)=CONFIRMED_CLIENT.lock(){*cache=Some((self.clone(),hash));}
 }
 pub fn install(&self,dest:&Path)->Option<()>{
  let hash={let cache=CONFIRMED_CLIENT.lock().ok()?;let (key,hash)=cache.as_ref()?;if key!=self{return None}*hash};
  self.install_verified(dest,hash)
 }
 fn install_verified(&self,dest:&Path,hash:[u8;32])->Option<()>{
  let data=self.read()?;
  if Self::digest(&data)!=hash{return None}
  let mut path=dest.to_owned();
  for part in [".fabric","remappedJars",self.folder.as_str()]{
   path.push(part);fs::create_dir(&path).ok()?;
  }
  let mut tmp=tempfile::NamedTempFile::new_in(&path).ok()?;
  io::Write::write_all(&mut tmp,&data).ok()?;
  tmp.persist_noclobber(path.join("client-intermediary.jar")).ok()?;
  Some(())
 }
}
#[test]
fn fabric_client_requires_same_input_and_never_overwrites(){
 let tmp=tempfile::tempdir().unwrap();
 let profile=serde_json::json!({"libraries":[{"name":"net.fabricmc:fabric-loader:0.20.1"}]});
 let key=FabricClient::key(tmp.path(),"1.21.4",&profile,"abc").unwrap();
 assert!(FabricClient::key(tmp.path(),"../x",&profile,"abc").is_none());
 assert!(Some(&key)!=FabricClient::key(tmp.path(),"1.21.4",&profile,"def").as_ref());
 let folder=tmp.path().join(".fabric/remappedJars/minecraft-1.21.4-0.20.1");
 fs::create_dir_all(&folder).unwrap();
 let src=folder.join("client-intermediary.jar");
 fs::write(&src,b"jar").unwrap();
 let out=tempfile::tempdir().unwrap();
 let hash=FabricClient::digest(b"jar");
 key.confirm();
 assert!(key.install(out.path()).is_none());
 let lock=folder.join("client-intermediary.jar.tmp");
 fs::write(&lock,b"x").unwrap();
 assert!(key.install_verified(out.path(),hash).is_none());
 fs::remove_file(lock).unwrap();
 assert!(key.install_verified(out.path(),[0;32]).is_none());
 key.install_verified(out.path(),hash).unwrap();
 assert!(key.install_verified(out.path(),hash).is_none());
 fs::write(src,b"new").unwrap();
 assert_eq!(fs::read(out.path().join(".fabric/remappedJars").join(&key.folder).join("client-intermediary.jar")).unwrap(),b"jar");
}

// Fabric Loader 0.20.1 uses per-gameDir processedMods. Produce fresh files
// from declared nested entries only. Never copy executable bytes from a cache.
type Digests=std::collections::BTreeMap<std::ffi::OsString,[u8;32]>;
pub struct NestedStage{
 source:PathBuf,mc:String,dir:tempfile::TempDir,parents:Digests,outputs:Digests,
}
const NESTED_MAX:u64=128*1024*1024;
fn bounded_file(path:&Path,budget:&mut u64)->Option<Vec<u8>>{
 use io::Read;
 let m=safe(path).ok()?;
 if !m.is_file()||m.len()>*budget||m.len()>NESTED_MAX{return None}
 *budget-=m.len();
 let mut data=Vec::with_capacity(m.len() as usize);
 fs::File::open(path).ok()?.take(m.len()+1).read_to_end(&mut data).ok()?;
 (data.len() as u64==m.len()).then_some(data)
}
fn nested_json<R:io::Read+io::Seek>(jar:&mut zip::ZipArchive<R>)->Option<serde_json::Value>{
 use io::Read;
 let entry=jar.by_name("fabric.mod.json").ok()?;
 if entry.size()>512*1024{return None}
 serde_json::from_reader(entry.take(512*1024)).ok()
}
// Match the standard filename for simple mod IDs and friendly versions.
// Unsupported names are left to the loader, including names needing sanitization.
fn nested_name(data:&[u8],crc:u32)->Option<String>{
 let mut jar=zip::ZipArchive::new(io::Cursor::new(data)).ok()?;
 let json=nested_json(&mut jar)?;
 let id=json["id"].as_str()?;
 let v=json["version"].as_str()?;
 if id.is_empty()||v.is_empty()||!id.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'-'))
  ||!v.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'.'|b'-'|b'+')){return None}
 Some(loader_filename(id,v,crc,data.len() as u64))
}
fn loader_filename(id:&str,v:&str,crc:u32,size:u64)->String{
 // Fabric ModCandidateImpl.getDefaultFileName uses the MurmurHash3 finalizer.
 let mut x=((crc as u64)<<32)|size;
 x=(x^(x>>33)).wrapping_mul(0xff51afd7ed558ccd);
 x=(x^(x>>33)).wrapping_mul(0xc4ceb9fe1a85ec53);
 x^=x>>33;
 let name=format!("{id}-{v}-{x:x}.jar");
 if name.len()>64{format!("{}{}",&name[..32],&name[name.len()-32..])}else{name}
}
impl NestedStage{
 pub fn prepare(source:&Path,root:&Path,mc:&str)->Option<Self>{
  if crate::guardian::free_space(root).ok()?<1024*1024*1024{return None}
  Self::build(source,root,mc)
 }
 fn build(source:&Path,root:&Path,mc:&str)->Option<Self>{
  use io::Read;
  let source=source.canonicalize().ok()?;
  let mods=source.join("mods");
  let fabric=source.join(".fabric");
  let processed=fabric.join("processedMods");
  for path in [&mods,&fabric,&processed]{if !safe(path).ok()?.is_dir(){return None}}
  let dir=tempfile::Builder::new().prefix("venbu-nested-").tempdir_in(root).ok()?;
  let mut parents=Digests::new();
  let mut outputs=Digests::new();
  let mut remaining=4*NESTED_MAX;
  let mut unpack=NESTED_MAX;
  let mut count=0usize;
  for e in fs::read_dir(&mods).ok()?.take(2048){
   let e=e.ok()?;
   let parent=e.file_name();
   if !crate::mod_library::active_name(&parent.to_string_lossy()){continue}
   let Some(data)=bounded_file(&e.path(),&mut remaining) else{continue};
   let Ok(mut jar)=zip::ZipArchive::new(io::Cursor::new(&data)) else{continue};
   let Some(json)=nested_json(&mut jar) else{continue};
   let Some(jars)=json["jars"].as_array() else{continue};
   let before=outputs.len();
   for value in jars{
    count+=1;if count>1024{return None}
    let Some(name)=value["file"].as_str().filter(|n|n.ends_with(".jar")) else{continue};
    let Ok(entry)=jar.by_name(name) else{continue};
    let size=entry.size();
    if size==0||size>unpack||size>32*1024*1024{continue}
    unpack-=size;
    let crc=entry.crc32();
    let mut bytes=Vec::with_capacity(size as usize);
    if entry.take(size+1).read_to_end(&mut bytes).ok()? as u64!=size{return None}
    let Some(filename)=nested_name(&bytes,crc) else{continue};
    if !safe(&processed.join(&filename)).is_ok_and(|m|m.is_file()&&m.len()==size){continue}
    let key=std::ffi::OsString::from(filename);
    let digest=FabricClient::digest(&bytes);
    if let Some(old)=outputs.get(&key){if *old!=digest{return None}continue}
    let mut out=fs::OpenOptions::new().write(true).create_new(true).open(dir.path().join(&key)).ok()?;
    io::Write::write_all(&mut out,&bytes).ok()?;
    outputs.insert(key,digest);
   }
   if outputs.len()!=before{parents.insert(parent,FabricClient::digest(&data));}
  }
  if outputs.is_empty(){return None}
  Some(Self{source,mc:mc.into(),dir,parents,outputs})
 }
 fn check(base:&Path,expected:&Digests,mut budget:u64)->Option<()>{
  if !safe(base).ok()?.is_dir(){return None}
  for (name,hash) in expected{
   if FabricClient::digest(&bounded_file(&base.join(name),&mut budget)?)!=*hash{return None}
  }
  Some(())
 }
 pub fn install(self,source:&Path,dest:&Path,mc:&str)->Option<usize>{
  if self.source!=source.canonicalize().ok()?||self.mc!=mc{return None}
  let fabric=dest.join(".fabric");
  if !safe(&fabric).ok()?.is_dir(){return None}
  let target=fabric.join("processedMods");
  if exists_checked(&target).ok()?{return None}
  Self::check(&dest.join("mods"),&self.parents,4*NESTED_MAX)?;
  Self::check(self.dir.path(),&self.outputs,NESTED_MAX)?;
  let mut n=0;
  for entry in fs::read_dir(self.dir.path()).ok()?{
   if !self.outputs.contains_key(&entry.ok()?.file_name()){return None}
   n+=1;
  }
  if n!=self.outputs.len(){return None}
  fs::rename(self.dir.path(),target).ok()?;
  Some(n)
 }
}

#[cfg(test)]
mod nested_tests{
 use super::*;
 fn archive(meta:&str,child:Option<&[u8]>)->Vec<u8>{
  use io::Write;
  let mut z=zip::ZipWriter::new(io::Cursor::new(Vec::new()));
  let opts=zip::write::SimpleFileOptions::default();
  z.start_file("fabric.mod.json",opts).unwrap();
  z.write_all(meta.as_bytes()).unwrap();
  if let Some(data)=child{z.start_file("META-INF/jars/lib.jar",opts).unwrap();z.write_all(data).unwrap();}
  z.finish().unwrap().into_inner()
 }
 #[test]
 fn nested_stage_only_uses_declared_bytes_and_checks_both_sides(){
  let t=tempfile::tempdir().unwrap();
  let src=t.path().join("game");let dst=t.path().join("session");
  for d in [&src,&dst]{fs::create_dir_all(d.join("mods")).unwrap();fs::create_dir(d.join(".fabric")).unwrap();}
  let processed=src.join(".fabric/processedMods");
  fs::create_dir(&processed).unwrap();
  let child=archive(r#"{"id":"test_lib","version":"0.1+mc"}"#,None);
  let parent=archive(r#"{"id":"test","version":"1","jars":[{"file":"META-INF/jars/lib.jar"}]}"#,Some(&child));
  let mut jar=zip::ZipArchive::new(io::Cursor::new(&parent)).unwrap();
  let crc=jar.by_name("META-INF/jars/lib.jar").unwrap().crc32();
  let file=nested_name(&child,crc).unwrap();
  fs::write(processed.join(&file),vec![0u8;child.len()]).unwrap();
  fs::write(processed.join("unrelated.jar"),b"extra").unwrap();
  fs::write(src.join("mods/test.jar"),&parent).unwrap();
  let make=||NestedStage::build(&src,t.path(),"1.21.4").unwrap();
  assert!(make().install(&src,&dst,"1.21.4").is_none());
  fs::write(dst.join("mods/test.jar"),b"changed").unwrap();
  assert!(make().install(&src,&dst,"1.21.4").is_none());
  fs::write(dst.join("mods/test.jar"),&parent).unwrap();
  assert!(make().install(&src,&dst,"1.21.3").is_none());
  let stage=make();
  fs::write(stage.dir.path().join(&file),b"bad").unwrap();
  assert!(stage.install(&src,&dst,"1.21.4").is_none());
  let stage=make();
  fs::write(stage.dir.path().join("injected.jar"),b"extra").unwrap();
  assert!(stage.install(&src,&dst,"1.21.4").is_none());
  assert_eq!(make().install(&src,&dst,"1.21.4"),Some(1));
  assert!(make().install(&src,&dst,"1.21.4").is_none());
  let out=dst.join(".fabric/processedMods");
  assert_eq!(fs::read(out.join(file)).unwrap(),child);
  assert!(!out.join("unrelated.jar").exists());
 }
 #[test]
 fn loader_filename_matches_fabric_layout(){
  assert_eq!(loader_filename("example","1.0",0x12345678,1000),"example-1.0-1479b26f959b84cb.jar");
  let long=loader_filename(&"a".repeat(48),"2.1",0x12345678,1000);
  assert_eq!(long.len(),64);assert!(long.ends_with("-2.1-1479b26f959b84cb.jar"));
 }
 #[test]
 fn unsupported_nested_names_are_left_to_fabric(){
  assert!(nested_name(&archive(r#"{"id":"../x","version":"1"}"#,None),0).is_none());
  assert!(nested_name(&archive(r#"{"id":"abc","version":"../../x"}"#,None),0).is_none());
  assert!(nested_name(b"not a jar",0).is_none());
 }
}

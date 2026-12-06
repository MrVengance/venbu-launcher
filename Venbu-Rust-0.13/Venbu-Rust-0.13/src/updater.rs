//! Stable release checks and verified, non-executing downloads.
use std::{fs,io::{Read,Seek,Write},path::{Path,PathBuf},time::Duration};
use sha2::{Digest,Sha256};
use serde_json::Value;
type R<T>=Result<T,Box<dyn std::error::Error>>;
const API:&str="https://api.github.com/repos/MrVengance/venbu-launcher/releases/latest";
const DOWNLOAD_ROOT:&str="https://github.com/MrVengance/venbu-launcher/releases/download/";
const ASSET:&str="venbu-windows-x64.zip";
const LIMIT:u64=128*1024*1024;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Update{pub tag:String,url:String,digest:String,size:u64}
fn version(raw:&str)->Option<(u32,u32,u32)>{
 let s=raw.strip_prefix('v').unwrap_or(raw);
 let parts=s.split('.').collect::<Vec<_>>();
 if parts.len()!=3||parts.iter().any(|p|p.is_empty()||p.len()>1&&p.starts_with('0')||!p.bytes().all(|b|b.is_ascii_digit())){return None}
 Some((parts[0].parse().ok()?,parts[1].parse().ok()?,parts[2].parse().ok()?))
}
fn client()->R<reqwest::blocking::Client>{
 Ok(reqwest::blocking::Client::builder().user_agent(concat!("VenbuLauncher/",env!("CARGO_PKG_VERSION"))).connect_timeout(Duration::from_secs(10)).timeout(Duration::from_secs(180)).redirect(reqwest::redirect::Policy::custom(|a|{
 if a.previous().len()>=6{return a.error("Too many redirects")}
 if a.url().scheme()=="https"&&matches!(a.url().host_str(),Some("github.com"|"api.github.com"|"release-assets.githubusercontent.com"|"objects.githubusercontent.com")){a.follow()}else{a.error("Unexpected update redirect")}
 })).build()?)
}
fn parse_release(v:&Value,current:&str)->R<Option<Update>>{parse_release_channel(v,current,false)}
fn parse_release_channel(v:&Value,current:&str,preview:bool)->R<Option<Update>>{
 if v["draft"]!=false||!(v["prerelease"]==false||preview&&v["prerelease"]==true){return Err("Wydanie nie jest stabilne".into())}
 let tag=v["tag_name"].as_str().ok_or("Brak wersji wydania")?;
 let latest=version(tag).ok_or("Nieobsługiwany format wersji")?;
 if tag!=format!("v{}.{}.{}",latest.0,latest.1,latest.2){return Err("Niekanoniczny tag wydania".into())}
 if latest<=version(current).ok_or("Invalid current version")?{return Ok(None)}
 let mut assets=v["assets"].as_array().ok_or("Brak plików wydania")?.iter().filter(|a|a["name"]==ASSET);
 let a=assets.next().ok_or("Brak pakietu Windows w wydaniu")?;
 if assets.next().is_some()||a["state"]!="uploaded"{return Err("Pakiet aktualizacji nie jest jednoznacznie opublikowany".into())}
 let expected=format!("{DOWNLOAD_ROOT}{tag}/{ASSET}");
 if a["browser_download_url"].as_str()!=Some(expected.as_str()){return Err("Nieprawidłowy adres aktualizacji".into())}
 let digest=a["digest"].as_str().and_then(|s|s.strip_prefix("sha256:")).filter(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())).ok_or("Brak prawidłowej sumy SHA-256 wydania")?.to_ascii_lowercase();
 let size=a["size"].as_u64().filter(|n|*n>0&&*n<=LIMIT).ok_or("Nieprawidłowy rozmiar pakietu")?;
 Ok(Some(Update{tag:tag.to_owned(),url:expected,digest,size}))
}
pub fn check()->R<Option<Update>>{
 let response=client()?.get(API).header("Accept","application/vnd.github+json").send()?;
 if response.status()==reqwest::StatusCode::NOT_FOUND{return Err("Brak publicznego wydania Venbu lub repozytorium jest prywatne".into())}
 let mut bytes=Vec::new();response.error_for_status()?.take(2*1024*1024+1).read_to_end(&mut bytes)?;
 if bytes.len()>2*1024*1024{return Err("Metadane wydania są za duże".into())}
 parse_release(&serde_json::from_slice(&bytes)?,env!("CARGO_PKG_VERSION"))
}
pub fn check_channel(previews:bool)->R<Option<Update>>{
 let stable=check()?;if !previews{return Ok(stable)}
 let response=client()?.get("https://api.github.com/repos/MrVengance/venbu-launcher/releases?per_page=20").header("Accept","application/vnd.github+json").send()?.error_for_status()?;
 let mut bytes=Vec::new();response.take(4*1024*1024+1).read_to_end(&mut bytes)?;if bytes.len()>4*1024*1024{return Err("Preview release metadata too large".into())}
 let list:Vec<Value>=serde_json::from_slice(&bytes)?;let mut best=stable;
 for v in list.iter().take(20).filter(|v|v["prerelease"]==true&&v["draft"]==false){if let Ok(Some(candidate))=parse_release_channel(v,env!("CARGO_PKG_VERSION"),true){if best.as_ref().is_none_or(|old|version(&candidate.tag)>version(&old.tag)){best=Some(candidate)}}}
 Ok(best)
}
fn verify_copy(input:&mut impl Read,output:&mut impl Write,size:u64,digest:&str)->R<()>{
 let mut hasher=Sha256::new();let mut total=0u64;let mut buf=[0u8;65536];
 loop{let n=input.read(&mut buf)?;if n==0{break}total+=n as u64;if total>size||total>LIMIT{return Err("Pakiet przekracza deklarowany rozmiar".into())}hasher.update(&buf[..n]);output.write_all(&buf[..n])?;}
 if total!=size||format!("{:x}",hasher.finalize())!=digest{return Err("Weryfikacja pakietu nie powiodła się".into())}
 Ok(())
}
pub fn download(update:&Update,dir:&Path)->R<PathBuf>{
 fs::create_dir_all(dir)?;
 let dest=dir.join(format!("venbu-{}-windows-x64.zip",update.tag));
 match fs::symlink_metadata(&dest){Ok(_)=>{if !plain_meta(&dest)?.is_file(){return Err("Nieprawidłowy plik aktualizacji".into())}if verify_copy(&mut fs::File::open(&dest)?,&mut std::io::sink(),update.size,&update.digest).is_ok(){return Ok(dest)}},Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(e.into())}
 let client=client()?;
 for attempt in 0..3{
  let result=(||->R<()>{let mut response=client.get(&update.url).send()?.error_for_status()?;publish_download(update,dir,&dest,&mut response)})();
  match result{Ok(())=>return Ok(dest),Err(e) if attempt<2&&crate::engine::retryable_transfer(e.as_ref())=>std::thread::sleep(Duration::from_millis(500*(attempt+1))),Err(e)=>return Err(e)}
 }
 Err("Update retries exhausted".into())
}
fn publish_download(update:&Update,dir:&Path,dest:&Path,input:&mut impl Read)->R<()>{
 let mut file=tempfile::Builder::new().prefix(".venbu-update-").suffix(".part").tempfile_in(dir)?;
 verify_copy(input,&mut file,update.size,&update.digest)?;file.as_file().sync_all()?;
 match fs::symlink_metadata(dest){Ok(_)=>{if !plain_meta(dest)?.is_file(){return Err("Nieprawidłowy plik aktualizacji".into())}},Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(e.into())}
 // Replace a damaged cache entry only after the new bytes pass verification.
 file.persist(dest)?;Ok(())
}
#[cfg(test)]
mod tests{
 use super::*;
 fn release()->Value{serde_json::json!({"tag_name":"v0.19.0","draft":false,"prerelease":false,"assets":[{"name":ASSET,"state":"uploaded","browser_download_url":format!("{DOWNLOAD_ROOT}v0.19.0/{ASSET}"),"digest":format!("sha256:{}","a".repeat(64)),"size":42}]})}
 #[test]fn numeric_versions(){assert!(version("v0.10.0")>version("0.9.9"));assert!(version("v0.19.0-beta").is_none());assert!(version("v../0.1").is_none());assert!(version("00.1.0").is_none());}
 #[test]fn stable_release(){assert!(parse_release(&release(),"0.18.0").unwrap().is_some());assert!(parse_release(&release(),"0.19.0").unwrap().is_none());}
 #[test]fn refuses_untrusted_asset(){let mut v=release();v["assets"][0]["browser_download_url"]=serde_json::json!("https://example.com/a.zip");assert!(parse_release(&v,"0.18.0").is_err());let mut v=release();v["assets"][0]["digest"]=Value::Null;assert!(parse_release(&v,"0.18.0").is_err());let mut v=release();v["prerelease"]=true.into();assert!(parse_release(&v,"0.18.0").is_err());}
 #[test]fn verified_retry_preserves_old_cache_on_failure(){
 let d=tempfile::tempdir().unwrap();let dest=d.path().join("cached.zip");fs::write(&dest,b"damaged").unwrap();let data=b"correct";
 let update=Update{tag:"v1.0.6".into(),url:String::new(),digest:format!("{:x}",Sha256::digest(data)),size:data.len() as u64};
 assert!(publish_download(&update,d.path(),&dest,&mut &b"bad"[..]).is_err());assert_eq!(fs::read(&dest).unwrap(),b"damaged");
 publish_download(&update,d.path(),&dest,&mut &data[..]).unwrap();assert_eq!(fs::read(&dest).unwrap(),data);
 }
 #[test]fn verifies_bytes(){let data=b"venbu";let hash=format!("{:x}",Sha256::digest(data));let mut out=Vec::new();assert!(verify_copy(&mut &data[..],&mut out,5,&hash).is_ok());assert_eq!(out,data);assert!(verify_copy(&mut &data[..],&mut std::io::sink(),4,&hash).is_err());assert!(verify_copy(&mut &data[..],&mut std::io::sink(),5,&"0".repeat(64)).is_err());}
}

const MAX_UNPACKED:u64=256*1024*1024;
fn plain_meta(path:&Path)->R<fs::Metadata>{let m=fs::symlink_metadata(path)?;if m.file_type().is_symlink(){return Err("Niedozwolone dowiązanie aktualizacji".into())}#[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err("Niedozwolony reparse point".into())}}Ok(m)}
fn allowed_entry(name:&str)->bool{
 if name=="venbu-launcher.exe"{return true}
 if let Some(v)=name.strip_prefix("core-versions/venbu-core-").and_then(|s|s.strip_suffix(".jar")){
  return !v.is_empty()&&v.len()<=40&&v.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'-'|b'_'))&&v!="."&&v!=".."
 }
 false
}
fn extract_package(input:impl Read+std::io::Seek,stage:&Path)->R<()>{
 let mut zip=zip::ZipArchive::new(input)?;
 if zip.len()>256{return Err("Za dużo plików w pakiecie".into())}
 let mut total=0u64;let mut has_exe=false;
 for i in 0..zip.len(){
  let mut entry=zip.by_index(i)?;let name=entry.name()?.into_owned();
  if entry.is_dir(){if name=="core-versions/"{continue}else{return Err("Nieznany katalog aktualizacji".into())}}
  if !allowed_entry(&name)||entry.unix_mode().is_some_and(|m|m&0o170000==0o120000){return Err("Niedozwolony plik aktualizacji".into())}
  total=total.checked_add(entry.size()).ok_or("Przekroczony rozmiar")?;
  if total>MAX_UNPACKED{return Err("Pakiet po rozpakowaniu jest za duży".into())}
  let path=stage.join(&name);fs::create_dir_all(path.parent().ok_or("Invalid parent")?)?;
  let mut out=fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
  let limit=entry.size();let count=std::io::copy(&mut (&mut entry).take(limit+1),&mut out)?;
  if count!=limit{return Err("Nieprawidłowy rozmiar pliku".into())}
  out.sync_all()?;
  if name=="venbu-launcher.exe"{has_exe=true;}
 }
 if !has_exe{return Err("Pakiet nie zawiera launchera".into())}
 let mut mz=[0u8;2];fs::File::open(stage.join("venbu-launcher.exe"))?.read_exact(&mut mz)?;
 if mz!=*b"MZ"{return Err("Nieprawidłowy plik EXE".into())}
 Ok(())
}
// Keep a private, verified snapshot; large archives spill to a temporary file
// rather than allocating up to LIMIT bytes of RAM.
fn verified_archive(update:&Update,path:&Path)->R<tempfile::SpooledTempFile>{
 if !plain_meta(path)?.is_file(){return Err("Nieprawidłowy pakiet aktualizacji".into())}
 let mut snapshot=tempfile::spooled_tempfile(8*1024*1024);
 verify_copy(&mut fs::File::open(path)?,&mut snapshot,update.size,&update.digest)?;
 snapshot.rewind()?;Ok(snapshot)
}
pub fn install_side_by_side(update:&Update,downloads:&Path,root:&Path)->R<PathBuf>{
 let archive=download(update,downloads)?;
 let snapshot=verified_archive(update,&archive)?;
 fs::create_dir_all(root)?;
 if !plain_meta(root)?.is_dir(){return Err("Nieprawidłowy katalog aktualizacji".into())}
 let dst=root.join(&update.tag);
 if dst.exists(){verify_prepared(snapshot,&dst)?;return Ok(dst.join("venbu-launcher.exe"))}
 let stage=root.join(format!(".stage-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()));fs::create_dir(&stage)?;
 let r=(||->R<()>{extract_package(snapshot,&stage)?;fs::rename(&stage,&dst)?;Ok(())})();
 if r.is_err(){let _=fs::remove_dir_all(&stage);}r?;Ok(dst.join("venbu-launcher.exe"))
}
#[cfg(test)]mod install_tests{use super::*;#[test]fn allowlist(){assert!(allowed_entry("venbu-launcher.exe"));assert!(allowed_entry("core-versions/venbu-core-1.21.4.jar"));for name in ["../venbu-launcher.exe","core-versions/../evil.exe","core-versions/venbu-core-../../x.jar","anything.dll","C:/venbu-launcher.exe"]{assert!(!allowed_entry(name));}}}

fn verify_prepared(input:impl Read+std::io::Seek,root:&Path)->R<()>{
 if !plain_meta(root)?.is_dir(){return Err("Nieprawidłowa instalacja".into())}
 let core=root.join("core-versions");if core.exists()&&!plain_meta(&core)?.is_dir(){return Err("Nieprawidłowy katalog Core".into())}
 let mut archive=zip::ZipArchive::new(input)?;
 let mut expected=std::collections::BTreeSet::new();let mut total=0u64;
 if archive.len()>256{return Err("Za dużo plików w pakiecie".into())}
 for i in 0..archive.len(){let mut entry=archive.by_index(i)?;let name=entry.name()?.into_owned();if entry.is_dir(){if name=="core-versions/"{continue}else{return Err("Nieznany katalog aktualizacji".into())}}
 if !allowed_entry(&name)||entry.unix_mode().is_some_and(|m|m&0o170000==0o120000)||!expected.insert(name.clone()){return Err("Nieprawidłowy plik pakietu".into())}
 total=total.checked_add(entry.size()).ok_or("Przekroczony rozmiar")?;if total>MAX_UNPACKED{return Err("Pakiet po rozpakowaniu jest za duży".into())}
 let path=root.join(&name);let meta=plain_meta(&path)?;if !meta.is_file()||meta.len()!=entry.size(){return Err("Zmieniono przygotowaną aktualizację".into())}
 let mut actual=fs::File::open(path)?;let mut a=[0u8;65536];let mut b=[0u8;65536];let mut remaining=entry.size();while remaining>0{let n=remaining.min(a.len() as u64) as usize;entry.read_exact(&mut a[..n])?;actual.read_exact(&mut b[..n])?;if a[..n]!=b[..n]{return Err("Zmieniono przygotowaną aktualizację".into())}remaining-=n as u64;}
 }
 if !expected.contains("venbu-launcher.exe"){return Err("Brak launchera".into())}
 // Extra files beside an EXE could affect DLL loading. Reject them rather than running.
 for e in fs::read_dir(root)?{let e=e?;let n=e.file_name().to_string_lossy().into_owned();if n=="core-versions"&&e.file_type()?.is_dir(){for core in fs::read_dir(e.path())?{let core=core?;if !core.file_type()?.is_file()||!expected.contains(&format!("core-versions/{}",core.file_name().to_string_lossy())){return Err("Nieoczekiwany plik aktualizacji".into())}}}else if !e.file_type()?.is_file()||!expected.contains(&n){return Err("Nieoczekiwany plik aktualizacji".into())}}
 Ok(())
}

#[cfg(test)]mod package_regression_tests{
 use super::*;
 fn archive(entries:&[(&str,&[u8])])->Vec<u8>{
  let mut z=zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));for(name,data)in entries{z.start_file(*name,zip::write::SimpleFileOptions::default()).unwrap();z.write_all(data).unwrap();}z.finish().unwrap().into_inner()
 }
 fn temp()->PathBuf{let p=std::env::temp_dir().join(format!("venbu-package-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&p).unwrap();p}
 #[test]fn snapshot_remains_verified_after_source_changes(){
 let p=temp();let file=p.join("package.zip");let original=archive(&[("venbu-launcher.exe",b"MZfake")]);fs::write(&file,&original).unwrap();
 let update=Update{tag:"v1.0.6".into(),url:String::new(),digest:format!("{:x}",Sha256::digest(&original)),size:original.len() as u64};
 let snapshot=verified_archive(&update,&file).unwrap();fs::write(&file,b"tampered").unwrap();
 assert!(verified_archive(&update,&file).is_err());let stage=p.join("stage");fs::create_dir(&stage).unwrap();extract_package(snapshot,&stage).unwrap();assert_eq!(fs::read(stage.join("venbu-launcher.exe")).unwrap(),b"MZfake");fs::remove_dir_all(p).unwrap();
 }
 #[test]fn valid_layout_and_tamper(){let p=temp();let b=archive(&[("venbu-launcher.exe",b"MZfake"),("core-versions/venbu-core-1.21.4.jar",b"fake")]);extract_package(std::io::Cursor::new(&b),&p).unwrap();verify_prepared(std::io::Cursor::new(&b),&p).unwrap();fs::write(p.join("venbu-launcher.exe"),b"MZevil").unwrap();assert!(verify_prepared(std::io::Cursor::new(&b),&p).is_err());fs::remove_dir_all(p).unwrap();}
 #[test]fn rejects_unexpected_files(){let p=temp();let b=archive(&[("../escape.dll",b"bad"),("venbu-launcher.exe",b"MZfake")]);assert!(extract_package(std::io::Cursor::new(b),&p).is_err());assert!(fs::read_dir(&p).unwrap().next().is_none());fs::remove_dir_all(p).unwrap();}
 #[test]fn rejects_added_dll(){let p=temp();let b=archive(&[("venbu-launcher.exe",b"MZfake")]);extract_package(std::io::Cursor::new(&b),&p).unwrap();fs::write(p.join("extra.dll"),b"fake").unwrap();assert!(verify_prepared(std::io::Cursor::new(&b),&p).is_err());fs::remove_dir_all(p).unwrap();}
}

// Revalidate the exact release bytes and prepared directory immediately before a user-requested restart.
pub fn reverify_prepared(update:&Update,downloads:&Path,root:&Path)->R<PathBuf>{
 if !plain_meta(root)?.is_dir()||!plain_meta(downloads)?.is_dir(){return Err("Nieprawidłowy katalog aktualizacji".into())}
 let archive=downloads.join(format!("venbu-{}-windows-x64.zip",update.tag));
 if !plain_meta(&archive)?.is_file(){return Err("Brak zweryfikowanego pakietu".into())}
 let snapshot=verified_archive(update,&archive)?;
 let dst=root.join(&update.tag);verify_prepared(snapshot,&dst)?;
 Ok(dst.join("venbu-launcher.exe"))
}

pub fn self_test_prepared(path:&Path)->R<()>{
 if !plain_meta(path)?.is_file(){return Err("Invalid prepared launcher".into())}
 let mut child=std::process::Command::new(path).arg("--self-test").current_dir(path.parent().ok_or("No package directory")?).spawn()?;
 let deadline=std::time::Instant::now()+Duration::from_secs(30);
 loop{
  if let Some(status)=child.try_wait()?{return if status.success(){Ok(())}else{Err("New launcher self-test failed; current version preserved".into())}}
  if std::time::Instant::now()>=deadline{let _=child.kill();let _=child.wait();return Err("New launcher self-test timed out; current version preserved".into())}
  std::thread::sleep(Duration::from_millis(100));
 }
}

pub fn start_supervisor(update:&Update)->R<()>{
 if version(&update.tag).is_none()||update.digest.len()!=64||!update.digest.bytes().all(|b|b.is_ascii_hexdigit())||update.size==0||update.size>LIMIT{return Err("Invalid update supervisor metadata".into())}
 let exe=std::env::current_exe()?;
 std::process::Command::new(&exe).arg("--update-supervisor").arg(&update.tag).arg(&update.digest).arg(update.size.to_string()).current_dir(exe.parent().ok_or("Missing launcher directory")?).spawn()?;
 Ok(())
}
fn ack_root()->PathBuf{crate::base().join("update-handovers")}
pub fn valid_ack(id:&str)->bool{id.len()<=64&&id.starts_with("handover-")&&id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-')&&id.len()>9}
pub fn acknowledge(id:&str)->R<()>{
 if !valid_ack(id){return Err("Invalid handover ID".into())}
 let dir=ack_root().join(id);
 if !plain_meta(&ack_root())?.is_dir()||!plain_meta(&dir)?.is_dir(){return Err("Invalid handover directory".into())}
 let mut f=tempfile::NamedTempFile::new_in(&dir)?;f.write_all(b"ready-v1")?;f.as_file().sync_all()?;f.persist(dir.join("ready"))?;Ok(())
}
fn ready(dir:&Path)->bool{
 if !plain_meta(dir).is_ok_and(|m|m.is_dir()){return false}
 let p=dir.join("ready");if !plain_meta(&p).is_ok_and(|m|m.is_file()&&m.len()==8){return false}
 fs::read(p).is_ok_and(|b|b==b"ready-v1")
}
pub fn supervise(args:&[String])->R<()>{
 if args.len()!=3{return Err("Invalid update arguments".into())}
 let tag=&args[0];let digest=&args[1];let size=args[2].parse::<u64>()?;
 if version(tag).is_none()||version(tag)<=version(env!("CARGO_PKG_VERSION"))||digest.len()!=64||!digest.bytes().all(|b|b.is_ascii_hexdigit())||size==0||size>LIMIT{return Err("Invalid update metadata".into())}
 let update=Update{tag:tag.clone(),url:format!("{DOWNLOAD_ROOT}{tag}/{ASSET}"),digest:digest.to_ascii_lowercase(),size};
 // Wait for the initiating UI to exit before opening shared settings.
 let Some(guard)=crate::singleton::acquire_for_handover()else{return Err("Previous launcher is still running".into())};
 let old=std::env::current_exe()?;
 let fallback=||->R<()>{std::process::Command::new(&old).arg("--rollback-return").current_dir(old.parent().ok_or("Missing launcher directory")?).spawn()?;Ok(())};
 let candidate=(||->R<(PathBuf,tempfile::TempDir,String)>{
  let path=reverify_prepared(&update,&crate::base().join("updates"),&crate::base().join("launcher-versions"))?;
  fs::create_dir_all(ack_root())?;
  if !plain_meta(&ack_root())?.is_dir(){return Err("Invalid handover root".into())}
  let stage=tempfile::Builder::new().prefix("handover-").tempdir_in(ack_root())?;
  let id=stage.path().file_name().and_then(|n|n.to_str()).ok_or("Invalid handover directory name")?.to_owned();
  if !valid_ack(&id){return Err("Invalid handover directory name".into())}
  Ok((path,stage,id))
 })();
 drop(guard);
 let(path,stage,id)=match candidate{Ok(c)=>c,Err(_)=>return fallback()};
 let mut child=match std::process::Command::new(&path).arg("--update-child").arg(id).current_dir(path.parent().ok_or("Missing update directory")?).spawn(){Ok(c)=>c,Err(_)=>return fallback()};
 let deadline=std::time::Instant::now()+Duration::from_secs(35);
 loop{
  if child.try_wait()?.is_some(){return fallback()}
  if ready(stage.path()){if child.try_wait()?.is_some(){return fallback()}return Ok(())}
  if std::time::Instant::now()>=deadline{
   // Only the just-spawned launcher, never a game or an arbitrary PID.
   // The process may exit naturally between try_wait and kill; still restore the prior launcher.
   if let Err(e)=child.kill(){if child.try_wait()?.is_none(){return Err(e.into())}}
   child.wait()?;return fallback()
  }
  std::thread::sleep(Duration::from_millis(100));
 }
}
#[cfg(test)]mod handover_tests{use super::*;#[test]fn ack_validation(){assert!(valid_ack("handover-ABC123"));for id in ["../bad","handover-../bad","handover-","handover-foo/bar"]{assert!(!valid_ack(id))}let d=tempfile::tempdir().unwrap();assert!(!ready(d.path()));fs::write(d.path().join("ready"),b"bad").unwrap();assert!(!ready(d.path()));fs::write(d.path().join("ready"),b"ready-v1").unwrap();assert!(ready(d.path()));}}

#[cfg(test)]mod update_271_272_tests{use super::*;#[test]fn stable_update_detects_newer_not_old_or_prerelease(){let mut release=serde_json::json!({"tag_name":"v2.7.2","draft":false,"prerelease":false,"assets":[{"name":ASSET,"state":"uploaded","browser_download_url":format!("{DOWNLOAD_ROOT}v2.7.2/{ASSET}"),"digest":format!("sha256:{}","a".repeat(64)),"size":42}]});assert_eq!(parse_release(&release,"2.7.1").unwrap().unwrap().tag,"v2.7.2");assert!(parse_release(&release,"2.7.2").unwrap().is_none());assert!(parse_release(&release,"2.8.0").unwrap().is_none());release["draft"]=true.into();assert!(parse_release(&release,"2.7.1").is_err());release["draft"]=false.into();release["prerelease"]=true.into();assert!(parse_release(&release,"2.7.1").is_err());}}

 
// The installed EXE is the durable entry point. The old supervisor may be
// running it, so the acknowledged child commits only after it becomes writable.
// Version-specific Core directories are staged before the EXE changes; a failed
// replacement therefore leaves the old launcher and its Core untouched.
const CORE_TARGETS:&[&str]=&["1.20.6","1.21","1.21.1","1.21.2","1.21.3","1.21.4"];
pub fn core_directory(exe:&Path)->R<PathBuf>{
 let parent=exe.parent().ok_or("Missing launcher directory")?;
 let specific=parent.join(concat!("core-versions-v",env!("CARGO_PKG_VERSION")));
 match fs::symlink_metadata(&specific){
  Ok(_)=>{if !plain_meta(&specific)?.is_dir(){return Err("Invalid versioned Core directory".into())}Ok(specific)},
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(parent.join("core-versions")),
  Err(e)=>Err(e.into()),
 }
}
#[derive(Clone,Debug,serde::Serialize,serde::Deserialize)]
pub struct InstallAnchor{path:PathBuf,digest:String}
fn exe_digest(path:&Path)->R<String>{
 let meta=plain_meta(path)?;
 if !meta.is_file()||meta.len()>MAX_UNPACKED{return Err("Invalid launcher executable".into())}
 let mut file=fs::File::open(path)?;let mut magic=[0;2];file.read_exact(&mut magic)?;
 if magic!=*b"MZ"{return Err("Not a launcher executable".into())}
 file.rewind()?;let mut hasher=Sha256::new();let mut buf=[0u8;65536];loop{let n=file.read(&mut buf)?;if n==0{break}hasher.update(&buf[..n]);}Ok(format!("{:x}",hasher.finalize()))
}
fn anchor_for(path:&Path)->R<InstallAnchor>{
 if path.file_name().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case("venbu-launcher.exe")){return Err("Unexpected installed launcher filename".into())}
 let parent=path.parent().ok_or("Missing installation directory")?;
 if !plain_meta(parent)?.is_dir(){return Err("Invalid installation directory".into())}
 let digest=exe_digest(path)?;let path=path.canonicalize()?;
 Ok(InstallAnchor{path,digest})
}
fn anchor_receipt(root:&Path)->PathBuf{root.join("update-install-anchor.json")}
fn read_anchor(root:&Path)->R<InstallAnchor>{
 let p=anchor_receipt(root);if !plain_meta(&p)?.is_file(){return Err("Invalid installation receipt".into())}
 let a:InstallAnchor=serde_json::from_reader(fs::File::open(p)?.take(16384))?;
 let actual=anchor_for(&a.path)?;if actual.digest!=a.digest{return Err("Installed launcher changed since last update".into())}Ok(actual)
}
fn write_anchor(root:&Path,a:&InstallAnchor)->R<()>{
 fs::create_dir_all(root)?;let mut f=tempfile::NamedTempFile::new_in(root)?;
 serde_json::to_writer(&mut f,a)?;f.as_file().sync_all()?;f.persist(anchor_receipt(root))?;Ok(())
}
#[cfg(windows)]
fn parent_executable()->R<PathBuf>{
 use std::{ffi::c_void,os::windows::ffi::OsStringExt};
 #[repr(C)]struct Entry{size:u32,usage:u32,pid:u32,heap:usize,module:u32,threads:u32,parent:u32,priority:i32,flags:u32,name:[u16;260]}
 #[link(name="kernel32")]extern "system"{
  fn CreateToolhelp32Snapshot(flags:u32,pid:u32)->*mut c_void;
  fn Process32FirstW(snapshot:*mut c_void,entry:*mut Entry)->i32;
  fn Process32NextW(snapshot:*mut c_void,entry:*mut Entry)->i32;
  fn OpenProcess(access:u32,inherit:i32,pid:u32)->*mut c_void;
  fn QueryFullProcessImageNameW(process:*mut c_void,flags:u32,name:*mut u16,size:*mut u32)->i32;
  fn CloseHandle(handle:*mut c_void)->i32;
 }
 struct Handle(*mut c_void);impl Drop for Handle{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
 let snap=unsafe{CreateToolhelp32Snapshot(2,0)};
 if snap as isize == -1{return Err(std::io::Error::last_os_error().into())}
 let snap=Handle(snap);let mut entry:Entry=unsafe{std::mem::zeroed()};entry.size=std::mem::size_of::<Entry>() as u32;
 let mut ok=unsafe{Process32FirstW(snap.0,&mut entry)};let mut parent=0;
 while ok!=0{if entry.pid==std::process::id(){parent=entry.parent;break}ok=unsafe{Process32NextW(snap.0,&mut entry)};}
 if parent==0{return Err("Missing update supervisor process".into())}
 let handle=unsafe{OpenProcess(0x1000,0,parent)};if handle.is_null(){return Err(std::io::Error::last_os_error().into())}
 let handle=Handle(handle);let mut name=vec![0u16;32768];let mut len=name.len() as u32;
 if unsafe{QueryFullProcessImageNameW(handle.0,0,name.as_mut_ptr(),&mut len)}==0{return Err(std::io::Error::last_os_error().into())}
 Ok(PathBuf::from(std::ffi::OsString::from_wide(&name[..len as usize])))
}
#[cfg(not(windows))]fn parent_executable()->R<PathBuf>{Err("Windows update required".into())}
#[cfg(windows)]
fn registered_install_anchor()->R<InstallAnchor>{
 use std::{ffi::c_void,os::windows::ffi::OsStringExt};
 #[link(name="advapi32")]extern "system"{
  fn RegGetValueW(key:isize,subkey:*const u16,value:*const u16,flags:u32,kind:*mut u32,data:*mut c_void,size:*mut u32)->i32;
 }
 fn value(name:&str)->R<Vec<u16>>{
  let key="Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\VenbuLauncher_is1".encode_utf16().chain(Some(0)).collect::<Vec<_>>();
  let name=name.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
  let mut data=vec![0u16;16384];let mut bytes=(data.len()*2) as u32;
  // HKEY_CURRENT_USER (sign-extended predefined handle), REG_SZ only.
  let code=unsafe{RegGetValueW(0x80000001u32 as i32 as isize,key.as_ptr(),name.as_ptr(),2,std::ptr::null_mut(),data.as_mut_ptr().cast(),&mut bytes)};
  if code!=0{return Err(std::io::Error::from_raw_os_error(code).into())}
  data.truncate((bytes as usize/2).min(data.len()));while data.last()==Some(&0){data.pop();}Ok(data)
 }
 if String::from_utf16(&value("DisplayName")?)?!="Venbu Launcher"{return Err("Registered installation is not Venbu".into())}
 let dir=PathBuf::from(std::ffi::OsString::from_wide(&value("InstallLocation")?));
 if !dir.is_absolute()||!plain_meta(&dir)?.is_dir(){return Err("Invalid registered Venbu installation".into())}
 let has_uninstaller=fs::read_dir(&dir)?.flatten().any(|e|{let n=e.file_name().to_string_lossy().to_ascii_lowercase();n.starts_with("unins")&&n.ends_with(".exe")&&plain_meta(&e.path()).is_ok_and(|m|m.is_file())});
 if !has_uninstaller{return Err("Registered Venbu uninstaller missing".into())}
 anchor_for(&dir.join("venbu-launcher.exe"))
}
#[cfg(not(windows))]fn registered_install_anchor()->R<InstallAnchor>{Err("Windows installation required".into())}
fn candidate_directory(root:&Path,exe:&Path)->R<PathBuf>{
 let dir=root.join("launcher-versions").join(concat!("v",env!("CARGO_PKG_VERSION")));
 if !plain_meta(&dir)?.is_dir(){return Err("Invalid prepared update directory".into())}
 let expected=dir.join("venbu-launcher.exe").canonicalize()?;
 if exe.canonicalize()?!=expected{return Err("Not the verified update child".into())}Ok(dir)
}
pub fn capture_install_anchor()->R<InstallAnchor>{
 let root=crate::base();candidate_directory(&root,&std::env::current_exe()?)?;
 let parent=parent_executable()?;let anchor=anchor_for(&parent)?;
 let versions=root.join("launcher-versions").canonicalize()?;
 if anchor.path.starts_with(&versions){
  // Old side-by-side installations may not have a durable receipt yet.
  // Never guess or overwrite an unrelated executable: use installer repair.
  read_anchor(&root).or_else(|_|registered_install_anchor())
 }else{Ok(anchor)}
}
fn check_core_tree(source:&Path,dest:&Path)->R<()>{
 if !plain_meta(source)?.is_dir()||!plain_meta(dest)?.is_dir(){return Err("Invalid Core directory".into())}
 for mc in CORE_TARGETS{let name=format!("venbu-core-{mc}.jar");let a=source.join(&name);let b=dest.join(&name);
  if !plain_meta(&a)?.is_file()||!plain_meta(&b)?.is_file()||fs::metadata(&a)?.len()>32*1024*1024||fs::metadata(&a)?.len()!=fs::metadata(&b)?.len()||fs::read(a)?!=fs::read(b)?{return Err("Versioned Core copy differs from update".into())}
 }
 if fs::read_dir(dest)?.count()!=CORE_TARGETS.len(){return Err("Unexpected file in versioned Core directory".into())}
 Ok(())
}
fn stage_core_tree(source:&Path,parent:&Path,tag:&str)->R<()>{
 let target=parent.join(format!("core-versions-{tag}"));
 if target.exists(){return check_core_tree(source,&target)}
 let tmp=tempfile::Builder::new().prefix(".venbu-core-").tempdir_in(parent)?;
 for mc in CORE_TARGETS{let name=format!("venbu-core-{mc}.jar");let src=source.join(&name);
  if !plain_meta(&src)?.is_file()||fs::metadata(&src)?.len()>32*1024*1024{return Err("Invalid update Core".into())}
  let mut out=fs::File::create(tmp.path().join(name))?;std::io::copy(&mut fs::File::open(src)?,&mut out)?;out.sync_all()?;
 }
 check_core_tree(source,tmp.path())?;fs::rename(tmp.path(),&target)?;Ok(())
}
fn commit_anchor(source:&Path,anchor:&InstallAnchor,tag:&str,wait:Duration,validate:impl FnOnce(&Path)->R<()>)->R<InstallAnchor>{
 if version(tag).is_none()||!tag.starts_with('v'){return Err("Invalid update version".into())}
 let src=source.join("venbu-launcher.exe");let digest=exe_digest(&src)?;
 let current=anchor_for(&anchor.path)?;
 if current.digest!=anchor.digest&&current.digest!=digest{return Err("Installed launcher was changed; refusing to overwrite".into())}
 let parent=current.path.parent().ok_or("Missing installation directory")?;
 stage_core_tree(&source.join("core-versions"),parent,tag)?;
 if current.digest==digest{validate(&current.path)?;return Ok(current)}
 let mut backup=tempfile::Builder::new().prefix(".venbu-previous-exe-").tempfile_in(parent)?;std::io::copy(&mut fs::File::open(&current.path)?,&mut backup)?;backup.as_file().sync_all()?;if exe_digest(backup.path())?!=anchor.digest{return Err("Previous executable checksum mismatch".into())}

 let mut replacement=tempfile::Builder::new().prefix(".venbu-update-exe-").tempfile_in(parent)?;
 std::io::copy(&mut fs::File::open(&src)?,&mut replacement)?;replacement.as_file().sync_all()?;
 if exe_digest(replacement.path())?!=digest{return Err("Staged executable checksum mismatch".into())}
 let deadline=std::time::Instant::now()+wait;
 loop{
  if exe_digest(&current.path)?!=anchor.digest{return Err("Installed launcher changed during update".into())}
  match replacement.persist(&current.path){
   Ok(_)=>break,
   Err(e)=>{if std::time::Instant::now()>=deadline{return Err(format!("Nie udało się podmienić zainstalowanego EXE: {}",e.error).into())}replacement=e.file;std::thread::sleep(Duration::from_millis(250));}
  }
 }
 let result=(||->R<InstallAnchor>{let updated=anchor_for(&current.path)?;if updated.digest!=digest{return Err("Installed executable checksum mismatch".into())}validate(&updated.path)?;retain_previous(parent,backup.path(),&anchor.digest,&digest)?;Ok(updated)})();
 match result{Ok(a)=>Ok(a),Err(e)=>{match backup.persist(&current.path){Ok(_)=>Err(format!("Test po instalacji nieudany; przywrócono poprzedni EXE: {e}").into()),Err(p)=>{let(_,saved)=p.file.keep()?;Err(format!("Test po instalacji nieudany; kopia poprzedniego EXE: {}",saved.display()).into())}}}}
}
pub fn commit_installed_update(anchor:InstallAnchor)->R<String>{
 let root=crate::base();let dir=candidate_directory(&root,&std::env::current_exe()?)?;
 let tag=concat!("v",env!("CARGO_PKG_VERSION"));
 let archive=root.join("updates").join(format!("venbu-{tag}-windows-x64.zip"));
 // Legacy supervisors already checked the release digest and self-tested this
 // child. Revalidate every staged file against the same cached archive.
 if !plain_meta(&archive)?.is_file()||fs::metadata(&archive)?.len()>LIMIT{return Err("Invalid cached update archive".into())}
 verify_prepared(fs::File::open(archive)?,&dir)?;
 let updated=commit_anchor(&dir,&anchor,tag,Duration::from_secs(20),self_test_prepared)?;
 write_anchor(&root,&updated)?;
 Ok(format!("Aktualizacja {} zainstalowana trwale. Dotychczasowy skrót uruchomi tę wersję.",env!("CARGO_PKG_VERSION")))
}
// Packaging CI executes the real installed binary after replacing an isolated
// old installation. No production settings, account files or shortcuts touched.
pub fn persistence_self_test()->R<()>{
 let exe=std::env::current_exe()?;let source=exe.parent().ok_or("Missing package")?;
 let d=tempfile::tempdir()?;let parent=d.path().join("installed");fs::create_dir(&parent)?;
 let old=parent.join("venbu-launcher.exe");fs::write(&old,b"MZold-test-installation")?;
 let settings=d.path().join("settings.json");fs::write(&settings,b"unchanged")?;
 #[cfg(windows)]let account={let a=crate::engine::Account{name:"Test".into(),uuid:"a".repeat(32),token:"dummy-test-session".into(),expires:std::time::Instant::now()+Duration::from_secs(120),refresh_token:Some("dummy-test-refresh".into())};crate::account_vault::save(d.path(),"test-client",&[a.clone()])?;a};
 let a=anchor_for(&old)?;let updated=commit_anchor(source,&a,concat!("v",env!("CARGO_PKG_VERSION")),Duration::ZERO,self_test_prepared)?;
 if updated.digest!=exe_digest(&exe)?||fs::read(&settings)?!=b"unchanged"{return Err("Persistence self-test failed".into())}
 let saved=previous_release(&updated)?;if fs::read(&saved)?!=b"MZold-test-installation"{return Err("Previous version was not retained".into())}
 fs::write(&saved,b"MZtampered")?;if previous_release(&updated).is_ok(){return Err("Tampered rollback copy was accepted".into())}
 self_test_prepared(&old)?;self_test_prepared(&old)?;
 #[cfg(windows)]{let accounts=crate::account_vault::load(d.path(),"test-client")?;if accounts.len()!=1||accounts[0].uuid!=account.uuid||accounts[0].token!=account.token||accounts[0].refresh_token!=account.refresh_token{return Err("Encrypted session not preserved".into())}}
 Ok(())
}
#[cfg(test)]mod durable_install_tests{
 use super::*;
 fn fixture(d:&Path)->(PathBuf,PathBuf){let source=d.join("candidate");let installed=d.join("installed");fs::create_dir_all(source.join("core-versions")).unwrap();fs::create_dir(&installed).unwrap();fs::write(source.join("venbu-launcher.exe"),b"MZnew").unwrap();fs::write(installed.join("venbu-launcher.exe"),b"MZold").unwrap();for mc in CORE_TARGETS{fs::write(source.join("core-versions").join(format!("venbu-core-{mc}.jar")),mc).unwrap();} (source,installed)}
 #[test]fn stable_exe_survives_reopen_and_preserves_old_core(){let d=tempfile::tempdir().unwrap();let(s,i)=fixture(d.path());fs::create_dir(i.join("core-versions")).unwrap();fs::write(i.join("core-versions/old.jar"),b"old").unwrap();let a=anchor_for(&i.join("venbu-launcher.exe")).unwrap();let b=commit_anchor(&s,&a,"v2.7.3",Duration::ZERO,|_|Ok(())).unwrap();assert_eq!(fs::read(&a.path).unwrap(),b"MZnew");assert_eq!(fs::read(i.join("core-versions/old.jar")).unwrap(),b"old");assert_eq!(fs::read(i.join("core-versions-v2.7.3/venbu-core-1.21.4.jar")).unwrap(),b"1.21.4");write_anchor(d.path(),&b).unwrap();assert_eq!(read_anchor(d.path()).unwrap().digest,b.digest);assert_eq!(commit_anchor(&s,&b,"v2.7.3",Duration::ZERO,|_|Ok(())).unwrap().digest,b.digest);}
 #[test]fn invalid_candidate_preserves_installed_exe(){let d=tempfile::tempdir().unwrap();let(s,i)=fixture(d.path());let a=anchor_for(&i.join("venbu-launcher.exe")).unwrap();fs::remove_file(s.join("core-versions/venbu-core-1.21.4.jar")).unwrap();assert!(commit_anchor(&s,&a,"v2.7.3",Duration::ZERO,|_|Ok(())).is_err());assert_eq!(fs::read(&a.path).unwrap(),b"MZold");}
 #[test]fn refuses_changed_anchor(){let d=tempfile::tempdir().unwrap();let(s,i)=fixture(d.path());let a=anchor_for(&i.join("venbu-launcher.exe")).unwrap();fs::write(&a.path,b"MZchanged").unwrap();assert!(commit_anchor(&s,&a,"v2.7.3",Duration::ZERO,|_|Ok(())).is_err());assert_eq!(fs::read(&a.path).unwrap(),b"MZchanged");}
}

#[cfg(test)]mod durable_rollback_tests{use super::*;#[test]fn restores_old_exe_when_installed_selftest_fails(){let d=tempfile::tempdir().unwrap();let s=d.path().join("source");let p=d.path().join("installed");fs::create_dir_all(s.join("core-versions")).unwrap();fs::create_dir(&p).unwrap();fs::write(s.join("venbu-launcher.exe"),b"MZnew").unwrap();for mc in CORE_TARGETS{fs::write(s.join("core-versions").join(format!("venbu-core-{mc}.jar")),mc).unwrap();}let target=p.join("venbu-launcher.exe");fs::write(&target,b"MZold").unwrap();let a=anchor_for(&target).unwrap();assert!(commit_anchor(&s,&a,"v2.7.3",Duration::ZERO,|_|Err("test failure".into())).is_err());assert_eq!(fs::read(target).unwrap(),b"MZold");}}

#[derive(serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviousRelease{old:String,new:String}
fn valid_digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())}
fn retain_previous(parent:&Path,source:&Path,old:&str,new:&str)->R<()>{
 if !valid_digest(old)||!valid_digest(new)||exe_digest(source)?!=old{return Err("Invalid previous release".into())}
 let dir=parent.join("venbu-rollback");fs::create_dir_all(&dir)?;
 if !plain_meta(&dir)?.is_dir(){return Err("Invalid rollback directory".into())}
 let path=dir.join(format!("{old}.exe"));
 if path.exists(){if exe_digest(&path)?!=old{return Err("Invalid existing rollback copy".into())}}
 else{let mut tmp=tempfile::NamedTempFile::new_in(&dir)?;std::io::copy(&mut fs::File::open(source)?,&mut tmp)?;tmp.as_file().sync_all()?;tmp.persist_noclobber(&path)?;}
 let mut tmp=tempfile::NamedTempFile::new_in(&dir)?;serde_json::to_writer(&mut tmp,&PreviousRelease{old:old.into(),new:new.into()})?;tmp.as_file().sync_all()?;tmp.persist(dir.join("previous.json"))?;Ok(())
}
fn previous_release(anchor:&InstallAnchor)->R<PathBuf>{
 let dir=anchor.path.parent().ok_or("Missing installation")?.join("venbu-rollback");
 if !plain_meta(&dir)?.is_dir(){return Err("No previous release retained".into())}
 let receipt=dir.join("previous.json");if !plain_meta(&receipt)?.is_file(){return Err("Invalid rollback receipt".into())}
 if plain_meta(&receipt)?.len()>4096{return Err("Rollback receipt too large".into())}
 let prev:PreviousRelease=serde_json::from_reader(fs::File::open(receipt)?.take(4096))?;
 if !valid_digest(&prev.old)||!valid_digest(&prev.new)||prev.new!=anchor.digest||prev.old==prev.new{return Err("Previous release does not match the current installation".into())}
 let file=dir.join(format!("{}.exe",prev.old));if exe_digest(&file)?!=prev.old{return Err("Rollback copy checksum mismatch".into())}Ok(file)
}
pub fn start_manual_rollback()->R<()>{
 if crate::distribution::store_managed(){return Err("Microsoft Store manages this installation".into())}
 let root=crate::base();let anchor=read_anchor(&root).or_else(|_|registered_install_anchor())?;
 if exe_digest(&std::env::current_exe()?)?!=anchor.digest{return Err("Run the installed launcher before rollback".into())}
 previous_release(&anchor)?;
 let dir=tempfile::Builder::new().prefix("rollback-helper-").tempdir_in(&root)?.keep();
 let helper=dir.join("venbu-launcher.exe");fs::copy(&anchor.path,&helper)?;
 if exe_digest(&helper)?!=anchor.digest{return Err("Rollback helper checksum mismatch".into())}
 std::process::Command::new(helper).arg("--manual-rollback").spawn()?;Ok(())
}
pub fn manual_rollback()->R<()>{
 if crate::distribution::store_managed(){return Err("Store-managed installation".into())}
 let root=crate::base();let guard=crate::singleton::acquire_for_handover().ok_or("Launcher is still running")?;
 let anchor=read_anchor(&root).or_else(|_|registered_install_anchor())?;
 if exe_digest(&std::env::current_exe()?)?!=anchor.digest{return Err("Unexpected rollback helper".into())}
 let previous=previous_release(&anchor)?;let old_digest=exe_digest(&previous)?;
 let parent=anchor.path.parent().ok_or("Missing installation")?;
 let mut restore=tempfile::NamedTempFile::new_in(parent)?;std::io::copy(&mut fs::File::open(&previous)?,&mut restore)?;restore.as_file().sync_all()?;
 let mut current=tempfile::NamedTempFile::new_in(parent)?;std::io::copy(&mut fs::File::open(&anchor.path)?,&mut current)?;current.as_file().sync_all()?;
 if exe_digest(current.path())?!=anchor.digest||exe_digest(restore.path())?!=old_digest{return Err("Rollback staging checksum mismatch".into())}
 restore.persist(&anchor.path)?;
 let result=(||->R<InstallAnchor>{let installed=anchor_for(&anchor.path)?;if installed.digest!=old_digest{return Err("Restored executable checksum mismatch".into())}self_test_prepared(&installed.path)?;write_anchor(&root,&installed)?;Ok(installed)})();
 let restored=match result{Ok(a)=>a,Err(e)=>{current.persist(&anchor.path)?;drop(guard);let _=std::process::Command::new(&anchor.path).spawn();return Err(e)}};
 drop(guard);std::process::Command::new(&restored.path).arg("--rollback-return").current_dir(parent).spawn()?;Ok(())
}
#[cfg(test)]mod retained_rollback_tests{use super::*;#[test]fn checksum_and_target_bound(){let d=tempfile::tempdir().unwrap();let p=d.path().join("venbu-launcher.exe");fs::write(&p,b"MZold").unwrap();let old=exe_digest(&p).unwrap();let q=d.path().join("new.exe");fs::write(&q,b"MZnew").unwrap();let new=exe_digest(&q).unwrap();retain_previous(d.path(),&p,&old,&new).unwrap();assert!(previous_release(&anchor_for(&p).unwrap()).is_err());fs::copy(&q,&p).unwrap();let a=anchor_for(&p).unwrap();let copy=previous_release(&a).unwrap();assert_eq!(fs::read(&copy).unwrap(),b"MZold");fs::write(copy,b"MZtampered").unwrap();assert!(previous_release(&a).is_err());}}

#[cfg(test)]mod rollback_receipt_tests{use super::*;#[test]fn rejects_unknown_fields_and_oversized_receipt(){let d=tempfile::tempdir().unwrap();let target=d.path().join("venbu-launcher.exe");let old=d.path().join("old.exe");fs::write(&target,b"MZnew").unwrap();fs::write(&old,b"MZold").unwrap();let a=anchor_for(&target).unwrap();retain_previous(d.path(),&old,&exe_digest(&old).unwrap(),&a.digest).unwrap();assert!(previous_release(&a).is_ok());let receipt=d.path().join("venbu-rollback/previous.json");let raw=fs::read_to_string(&receipt).unwrap();fs::write(&receipt,format!("{}{}",raw," ".repeat(4096))).unwrap();assert!(previous_release(&a).is_err());let mut value:serde_json::Value=serde_json::from_str(&raw).unwrap();value["unexpected"]=true.into();fs::write(receipt,serde_json::to_vec(&value).unwrap()).unwrap();assert!(previous_release(&a).is_err());}}

#[cfg(test)]mod handover_regressions{use super::*;#[test]fn rejects_bad_ready_receipts(){let d=tempfile::tempdir().unwrap();let p=d.path().join("ready");fs::create_dir(&p).unwrap();assert!(!ready(d.path()));fs::remove_dir(&p).unwrap();for bytes in [b"ready-v0".as_slice(),b"ready-v1\n".as_slice(),b"".as_slice()]{fs::write(&p,bytes).unwrap();assert!(!ready(d.path()));}fs::write(&p,b"ready-v1").unwrap();assert!(ready(d.path()));}}

#[cfg(test)]mod final_release_metadata_tests{use super::*;#[test]fn rejects_pending_or_duplicate_assets(){let mut v=serde_json::json!({"tag_name":"v3.0.0","draft":false,"prerelease":false,"assets":[{"name":ASSET,"state":"uploaded","browser_download_url":format!("{DOWNLOAD_ROOT}v3.0.0/{ASSET}"),"digest":format!("sha256:{}","a".repeat(64)),"size":42}]});assert!(parse_release(&v,"2.9.22").unwrap().is_some());v["assets"][0]["state"]="new".into();assert!(parse_release(&v,"2.9.22").is_err());v["assets"][0]["state"]="uploaded".into();let duplicate=v["assets"][0].clone();v["assets"].as_array_mut().unwrap().push(duplicate);assert!(parse_release(&v,"2.9.22").is_err());}}

#[cfg(test)]mod preview_channel_tests{use super::*;#[test]fn opt_in_only(){let v=serde_json::json!({"tag_name":"v3.0.1","draft":false,"prerelease":true,"assets":[{"name":ASSET,"state":"uploaded","browser_download_url":format!("{DOWNLOAD_ROOT}v3.0.1/{ASSET}"),"digest":format!("sha256:{}","a".repeat(64)),"size":42}]});assert!(parse_release(&v,"3.0.0").is_err());assert!(parse_release_channel(&v,"3.0.0",true).unwrap().is_some());assert!(parse_release_channel(&v,"3.0.2",true).unwrap().is_none());}}

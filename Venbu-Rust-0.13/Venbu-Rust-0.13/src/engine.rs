use serde_json::Value;
use std::{fs,path::{Path,PathBuf},process::{Command,Stdio},collections::HashMap,io::Read};
use sha1::{Sha1,Digest};
pub(crate) fn file_hash(p:&Path)->R<String>{let mut buf=[0u8;65536];file_hash_buffer(p,&mut buf)}
fn file_hash_buffer(p:&Path,buf:&mut [u8])->R<String>{if buf.is_empty(){return Err("Empty hash buffer".into())}if !plain_meta(p)?.is_file(){return Err("Hash requires a regular file".into())}let mut f=fs::File::open(p)?;let mut h=Sha1::new();loop{let n=f.read(buf)?;if n==0{break}h.update(&buf[..n]);}Ok(format!("{:x}",h.finalize()))}
type R<T> = Result<T,Box<dyn std::error::Error>>;
pub fn versions()->R<Vec<(String,String)>> {let c=client()?;let m=json(&c,"https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")?;Ok(m["versions"].as_array().ok_or("Missing versions")?.iter().filter_map(|v|Some((v["id"].as_str()?.to_owned(),v["type"].as_str()?.to_owned()))).collect())}
fn client()->R<reqwest::blocking::Client>{
 // Share transport and idle connections only. Tokens remain on individual
 // requests. OAuth uses its own client with separate redirect rules.
 static POOL:std::sync::Mutex<Option<reqwest::blocking::Client>>=std::sync::Mutex::new(None);
 let mut pool=POOL.lock().unwrap_or_else(|e|e.into_inner());
 if let Some(client)=pool.as_ref(){return Ok(client.clone())}
 let client=reqwest::blocking::Client::builder()
  .user_agent(concat!("VenbuLauncher/",env!("CARGO_PKG_VERSION")))
  .connect_timeout(std::time::Duration::from_secs(15))
  .timeout(std::time::Duration::from_secs(180))
  .pool_idle_timeout(std::time::Duration::from_secs(60))
  .pool_max_idle_per_host(4).build()?;
 *pool=Some(client.clone());
 Ok(client)
}
fn json(c:&reqwest::blocking::Client,url:&str)->R<Value>{Ok(c.get(url).send()?.error_for_status()?.json()?)}
const MANIFEST_LIMIT:u64=8*1024*1024;
fn read_limited_json(input:impl Read,limit:u64)->R<Value>{
 let mut bytes=Vec::new();
 input.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
 if bytes.len() as u64>limit{return Err("JSON exceeds size limit".into())}
 Ok(serde_json::from_slice(&bytes)?)
}
fn manifest_has_version(v:&Value,mc:&str)->bool{
 v["versions"].as_array().is_some_and(|a|a.iter().any(|e|e["id"].as_str()==Some(mc)&&e["sha1"].as_str().is_some_and(|h|h.len()==40&&h.bytes().all(|b|b.is_ascii_hexdigit()))))
}
// Keep only the selected entry while preparing the rest of the game.
fn selected_version(mut manifest:Value,mc:&str)->R<Value>{
 let entry=manifest["versions"].as_array_mut()
  .and_then(|versions|versions.iter_mut().find(|row|row["id"]==mc))
  .ok_or("Version missing")?;
 Ok(entry.take())
}
fn launch_manifest(c:&reqwest::blocking::Client,root:&Path,mc:&str)->R<Value>{
 let dir=root.join("metadata");fs::create_dir_all(&dir)?;
 if !plain_meta(&dir)?.is_dir(){return Err("Invalid metadata directory".into())}
 let path=dir.join("version-manifest-v2.json");
 if let Ok(meta)=plain_meta(&path){
  if meta.is_file()&&meta.len()<=MANIFEST_LIMIT&&meta.modified().ok().and_then(|t|t.elapsed().ok()).is_some_and(|age|age<std::time::Duration::from_secs(900)){
   if let Ok(file)=fs::File::open(&path){if let Ok(v)=read_limited_json(file,MANIFEST_LIMIT){if manifest_has_version(&v,mc){return selected_version(v,mc)}}}
  }
 }
 let mut bytes=Vec::new();c.get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json").send()?.error_for_status()?.take(MANIFEST_LIMIT+1).read_to_end(&mut bytes)?;
 if bytes.len() as u64>MANIFEST_LIMIT{return Err("Version manifest exceeds size limit".into())}
 let v:Value=serde_json::from_slice(&bytes)?;
 if !manifest_has_version(&v,mc){return Err("Version missing from official manifest".into())}
 use std::io::Write;
 let mut tmp=tempfile::NamedTempFile::new_in(&dir)?;tmp.write_all(&bytes)?;tmp.as_file().sync_all()?;
 if fs::symlink_metadata(&path).is_ok()&&!plain_meta(&path)?.is_file(){return Err("Invalid manifest cache".into())}
 tmp.persist(&path)?;
 selected_version(v,mc)
}
fn s(v:&Value)->R<&str>{v.as_str().ok_or_else(||"Missing metadata field".into())}
fn replace_verified(tmp:&Path,dest:&Path)->R<()>{
 let meta=match fs::symlink_metadata(dest){Ok(_)=>plain_meta(dest)?,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{fs::rename(tmp,dest)?;return Ok(())},Err(e)=>return Err(e.into())};
 if !meta.is_file(){return Err("Destination is not a regular file".into())}
 atomic_replace(tmp,dest)?;
 Ok(())
}
fn download(c:&reqwest::blocking::Client,url:&str,p:&Path,hash:&str)->R<()>{download_lazy(c,||url,p,hash)}
fn download_lazy<U:AsRef<str>>(c:&reqwest::blocking::Client,url:impl FnOnce()->U,p:&Path,hash:&str)->R<()>{let mut buffer=[0u8;65536];download_buffered(c,url,p,hash,None,&mut buffer)}
// A partial response may be resumed only with a known SHA-1 and exact size.
fn range_matches(value:Option<&str>,offset:u64,total:u64)->bool{
 if offset>=total{return false}
 value.is_some_and(|s|s==format!("bytes {offset}-{}/{total}",total-1))
}
pub(crate) fn download_buffered<U:AsRef<str>>(c:&reqwest::blocking::Client,url:impl FnOnce()->U,p:&Path,hash:&str,size:Option<u64>,buf:&mut [u8])->R<()>{
 if !hash.is_empty()&&(hash.len()!=40||!hash.bytes().all(|b|b.is_ascii_hexdigit())){return Err("Invalid SHA1 metadata".into())}
 if plain_meta(p).is_ok_and(|m|m.is_file()&&size.is_none_or(|n|n==m.len()))&&!hash.is_empty()&&file_hash_buffer(p,buf)?.eq_ignore_ascii_case(hash){return Ok(())}
 if let Some(parent)=p.parent(){fs::create_dir_all(parent)?}
 let tmp=p.with_extension(format!("venbu-part-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()));
 let url=url();let mut attempt=0u64;let mut total=size;let mut owns_temp=false;
 loop{
 let result=(||->R<()>{
  let offset=if owns_temp&&!hash.is_empty(){plain_meta(&tmp).ok().filter(|m|m.is_file()).map(|m|m.len()).filter(|n|*n>0&&total.is_some_and(|t|*n<t)).unwrap_or(0)}else{0};
  let mut request=c.get(url.as_ref()).header(reqwest::header::ACCEPT_ENCODING,"identity");
  if offset>0{request=request.header(reqwest::header::RANGE,format!("bytes={offset}-"));}
  let mut response=request.send()?;
  if offset>0&&response.status().as_u16()==416{total=size;if owns_temp{fs::remove_file(&tmp)?;owns_temp=false;}return Err("Incomplete download".into())}
  response=response.error_for_status()?;
  let resume=response.status().as_u16()==206;
  if resume&&!(offset>0&&total.is_some_and(|t|range_matches(response.headers().get(reqwest::header::CONTENT_RANGE).and_then(|v|v.to_str().ok()),offset,t))){
   if owns_temp{fs::remove_file(&tmp)?;owns_temp=false;}total=size;return Err("Incomplete download".into())
  }
  if !resume&&response.status().as_u16()!=200{return Err("Unexpected download response".into())}
  let expected=response.content_length();if !resume{total=size.or(expected);}
  if total.is_some_and(|n|n>2*1024*1024*1024){return Err("Download exceeds size limit".into())}
  let mut output=if owns_temp{fs::OpenOptions::new().write(true).append(resume).truncate(!resume).open(&tmp)?}else{let f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;owns_temp=true;f};
  use std::io::Write;
  let mut bytes=if resume{offset}else{0};let before=bytes;
  // Hash bytes as they arrive. A resumed transfer still verifies the complete
  // assembled file; no checksum or size check is skipped.
  let mut hasher=(!resume&&!hash.is_empty()).then(Sha1::new);
  loop{let n=response.read(buf).map_err(|_|"Incomplete download")?;if n==0{break}bytes+=n as u64;if bytes>2*1024*1024*1024||total.is_some_and(|t|bytes>t){return Err("Download exceeds size limit".into())}output.write_all(&buf[..n])?;if let Some(h)=&mut hasher{h.update(&buf[..n]);}}
  if expected.is_some_and(|n|n!=bytes-before)||total.is_some_and(|n|n!=bytes){return Err("Incomplete download".into())}
  output.sync_all()?;drop(output);
  if !hash.is_empty(){
   let actual=match hasher{Some(h)=>format!("{:x}",h.finalize()),None=>file_hash_buffer(&tmp,buf)?};
   if !actual.eq_ignore_ascii_case(hash){fs::remove_file(&tmp)?;owns_temp=false;total=size;return Err("SHA1 mismatch".into())}
  }
  replace_verified(&tmp,p)?;owns_temp=false;Ok(())
 })();
 match result{
  Err(err) if attempt<2&&retryable_transfer(err.as_ref())=>{
   if owns_temp&&(hash.is_empty()||total.is_none()){let _=fs::remove_file(&tmp);owns_temp=false;}
   attempt+=1;std::thread::sleep(std::time::Duration::from_millis(1000*attempt));
  },
  other=>{if owns_temp{let _=fs::remove_file(&tmp);}return other},
 }
 }
}
#[cfg(test)]mod resume_range_tests{use super::*;#[test]fn exact_ranges_only(){assert!(range_matches(Some("bytes 5-9/10"),5,10));for s in ["bytes 4-9/10","bytes 5-8/10","bytes 5-9/11","bytes 5-9/*"]{assert!(!range_matches(Some(s),5,10));}assert!(!range_matches(None,5,10));assert!(!range_matches(Some("bytes 10-9/10"),10,10));}}
pub(crate) fn retryable_transfer(err:&(dyn std::error::Error+'static))->bool{
 if let Some(e)=err.downcast_ref::<reqwest::Error>(){return e.is_timeout()||e.is_connect()||e.is_body()||e.status().is_some_and(|s|matches!(s.as_u16(),408|429|500|502|503|504))}
 if let Some(e)=err.downcast_ref::<std::io::Error>(){return matches!(e.kind(),std::io::ErrorKind::ConnectionReset|std::io::ErrorKind::ConnectionAborted|std::io::ErrorKind::TimedOut|std::io::ErrorKind::UnexpectedEof)}
 matches!(err.to_string().as_str(),"Incomplete download"|"SHA1 mismatch"|"Weryfikacja pakietu nie powiodła się")
}
#[cfg(test)]mod transfer_retry_tests{use super::*;#[test]fn no_retry_for_local_errors(){assert!(retryable_transfer(&std::io::Error::from(std::io::ErrorKind::ConnectionReset)));assert!(!retryable_transfer(&std::io::Error::from(std::io::ErrorKind::PermissionDenied)));assert!(!retryable_transfer(&std::io::Error::from(std::io::ErrorKind::InvalidInput)));}}
#[cfg(test)]mod replacement_tests{use super::*;#[test]fn replace_and_rollback(){let d=std::env::temp_dir().join(format!("venbu-replace-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&d).unwrap();let dest=d.join("game.jar");let tmp=d.join("new.part");fs::write(&dest,b"old").unwrap();assert!(replace_verified(&tmp,&dest).is_err());assert_eq!(fs::read(&dest).unwrap(),b"old");fs::write(&tmp,b"new").unwrap();replace_verified(&tmp,&dest).unwrap();assert_eq!(fs::read(&dest).unwrap(),b"new");fs::remove_dir_all(d).unwrap();}}
fn allowed(v:&Value)->bool{let Some(rules)=v.get("rules").and_then(Value::as_array) else{return true};let mut yes=false;for r in rules{if r.get("features").is_some(){continue}if let Some(os)=r.get("os"){if os.get("name").is_some()&&os["name"]!="windows"{continue}if os.get("arch").is_some()&&os["arch"]!="x86_64"{continue}if os.get("version").is_some(){continue}}yes=r["action"]=="allow";}yes}
fn args(v:&Value)->Vec<String>{let mut out=vec![];if let Some(a)=v.as_array(){for x in a{if let Some(t)=x.as_str(){out.push(t.into())}else if allowed(x){if let Some(t)=x["value"].as_str(){out.push(t.into())}else if let Some(a)=x["value"].as_array(){out.extend(a.iter().filter_map(Value::as_str).map(str::to_owned));}}}}out}
fn maven(name:&str)->R<String>{let (coord,ext)=name.split_once('@').unwrap_or((name,"jar"));let p:Vec<_>=coord.split(':').collect();if p.len()<3||p.len()>4||p.iter().any(|x|x.is_empty()||x.contains('/')||x.contains('\\')||*x=="..")||!ext.bytes().all(|b|b.is_ascii_alphanumeric()){return Err("Invalid Maven coordinate".into())}Ok(format!("{}/{}/{}/{}-{}{}.{}",p[0].replace('.',"/"),p[1],p[2],p[1],p[2],if p.len()==4{format!("-{}",p[3])}else{String::new()},ext))}
fn library_key(v:&Value)->String{
 let name=v["name"].as_str().unwrap_or("");
 let (coordinate,extension)=name.split_once('@').unwrap_or((name,"jar"));
 let parts:Vec<_>=coordinate.split(':').collect();
 if parts.len()<3{return name.to_owned()}
 format!("{}:{}:{}@{}",parts[0],parts[1],parts.get(3).unwrap_or(&""),extension)
}
fn merged_libraries<'a>(base:&'a Value,child:&'a Value)->Vec<&'a Value>{
 let count=base.as_array().map_or(0,Vec::len)+child.as_array().map_or(0,Vec::len);
 let mut out=Vec::with_capacity(count);let mut positions:HashMap<String,usize>=HashMap::with_capacity(count);
 for lib in base.as_array().into_iter().flatten().chain(child.as_array().into_iter().flatten()){
  let key=library_key(lib);if let Some(&i)=positions.get(&key){out[i]=lib}else{positions.insert(key,out.len());out.push(lib)}
 }out
}
// Fast Launch: bounded parallel verification/download of independent libraries.
// Preserve classpath ordering and extract native archives sequentially, since
// different archives may contain the same destination filename.
#[derive(Clone,Debug,PartialEq,Eq)]
enum LibrarySource {
 Verified {url:String,sha1:String,size:Option<u64>},
 Maven {url:String},
 Local,
}
#[derive(Clone,Debug)]
struct LibraryJob {path:PathBuf,source:LibrarySource}
fn push_library_job(jobs:&mut Vec<LibraryJob>,positions:&mut HashMap<String,usize>,path:PathBuf,source:LibrarySource)->R<()>{
 let key=path.to_string_lossy().to_ascii_lowercase();
 if let Some(&i)=positions.get(&key){
  if jobs[i].source!=source{return Err(format!("Sprzeczne metadane biblioteki: {}",path.display()).into())}
  return Ok(())
 }
 if jobs.len()>=4096{return Err("Za dużo bibliotek".into())}
 positions.insert(key,jobs.len());jobs.push(LibraryJob{path,source});Ok(())
}
fn artifact_job(libs:&Path,artifact:&Value)->R<(PathBuf,LibrarySource)>{
 let path=libs.join(safe_relative(s(&artifact["path"])?)?);
 let source=if let Some(url)=artifact["url"].as_str().filter(|u|!u.is_empty()){
  LibrarySource::Verified{url:url.to_owned(),sha1:artifact["sha1"].as_str().unwrap_or("").to_owned(),size:artifact["size"].as_u64()}
 }else{LibrarySource::Local};
 Ok((path,source))
}
fn library_plan(libs:&Path,base:&Value,child:&Value)->R<(Vec<LibraryJob>,Vec<PathBuf>,Vec<PathBuf>)>{
 let mut jobs=Vec::new();let mut positions=HashMap::new();let mut cp=Vec::new();let mut natives=Vec::new();let mut seen_cp=std::collections::HashSet::new();let mut seen_natives=std::collections::HashSet::new();
 for lib in merged_libraries(base,child){
  if !allowed(lib){continue}
  if let Some(artifact)=lib["downloads"].get("artifact"){
   let(p,source)=artifact_job(libs,artifact)?;
   push_library_job(&mut jobs,&mut positions,p.clone(),source)?;
   if p.file_name().and_then(|x|x.to_str()).unwrap_or("").contains("natives-windows")&&seen_natives.insert(p.clone()){natives.push(p.clone());}
   if seen_cp.insert(p.clone()){cp.push(p);}
  }else if lib.get("name").is_some()&&lib.get("natives").is_none()&&lib.get("downloads").is_none(){
   let rel=maven(s(&lib["name"])?)?;let p=libs.join(safe_relative(&rel)?);
   let url=format!("{}/{}",lib["url"].as_str().unwrap_or("https://libraries.minecraft.net/").trim_end_matches('/'),rel);
   push_library_job(&mut jobs,&mut positions,p.clone(),LibrarySource::Maven{url})?;
   if seen_cp.insert(p.clone()){cp.push(p);}
  }
  if let Some(classifier)=lib["natives"]["windows"].as_str(){
   let key=classifier.replace("${arch}","64");let d=&lib["downloads"]["classifiers"][key];
   let(p,source)=artifact_job(libs,d)?;
   push_library_job(&mut jobs,&mut positions,p.clone(),source)?;
   if seen_natives.insert(p.clone()){natives.push(p);}
  }
 }
 Ok((jobs,cp,natives))
}
fn verify_library(c:&reqwest::blocking::Client,job:&LibraryJob,buffer:&mut [u8])->R<()>{
 let p=&job.path;
 match &job.source{
  LibrarySource::Local=>{if !plain_meta(p).is_ok_and(|m|m.is_file()){return Err("Brak lokalnej biblioteki wygenerowanej przez modloader".into())}Ok(())},
  LibrarySource::Verified{url,sha1,size}=>download_buffered(c,||url,p,sha1,*size,buffer),
  LibrarySource::Maven{url}=>{
   let checksum=p.with_extension("jar.venbu-sha1");
   let stored=if plain_meta(&checksum).is_ok_and(|m|m.is_file()&&m.len()<=256){fs::read_to_string(&checksum).ok()}else{None};
   let hash=if let Some(h)=stored.as_deref().map(str::trim).filter(|h|h.len()==40&&h.bytes().all(|b|b.is_ascii_hexdigit())){h.to_owned()}else{
    let mut raw=String::new();c.get(format!("{url}.sha1")).send()?.error_for_status()?.take(257).read_to_string(&mut raw)?;
    if raw.len()>256{return Err("Za duża odpowiedź SHA-1".into())}
    raw.split_whitespace().next().ok_or("Missing checksum")?.to_owned()
   };
   download_buffered(c,||url,p,&hash,None,buffer)?;
   if stored.as_deref().map(str::trim)!=Some(hash.as_str()){
    if fs::symlink_metadata(&checksum).is_ok()&&!plain_meta(&checksum)?.is_file(){return Err("Nieprawidłowy plik sumy kontrolnej".into())}
    use std::io::Write;
    let mut tmp=tempfile::NamedTempFile::new_in(p.parent().ok_or("Library parent")?)?;tmp.write_all(hash.as_bytes())?;tmp.as_file().sync_all()?;tmp.persist(checksum)?;
   }
   Ok(())
  }
 }
}
fn verify_libraries(c:&reqwest::blocking::Client,jobs:&[LibraryJob],active_sessions:usize)->R<()>{
 use std::sync::atomic::{AtomicUsize,AtomicBool,Ordering};
 let next=AtomicUsize::new(0);let stop=AtomicBool::new(false);
 std::thread::scope(|scope|->R<()>{
  let workers=crate::performance::session_workers(crate::performance::logical_cpus(),jobs.len(),crate::performance::memory().1,active_sessions).min(8).min(jobs.len());
  let mut handles=Vec::new();
  for _ in 0..workers{
   let next=&next;let stop=&stop;
   handles.push(scope.spawn(move||->Result<(),String>{
    let mut buffer=vec![0u8;65536];
    while !stop.load(Ordering::Relaxed){
     let Some(job)=jobs.get(next.fetch_add(1,Ordering::Relaxed))else{break};
     if let Err(e)=verify_library(c,job,&mut buffer){
      stop.store(true,Ordering::Relaxed);return Err(format!("Biblioteka {}: {e}",job.path.display()));
     }
    }
    Ok(())
   }));
  }
  let mut error=None;
  for h in handles{match h.join(){Ok(Ok(()))=>{},Ok(Err(e))=>{error.get_or_insert(e);},Err(_)=>{stop.store(true,Ordering::Relaxed);error.get_or_insert("Błąd workera bibliotek".into());}}}
  if let Some(e)=error{Err(e.into())}else{Ok(())}
 })
}
#[cfg(test)]mod fast_library_tests{
 use super::*;
 #[test]fn stable_classpath_and_duplicate_job_dedup(){
  let base=serde_json::json!([{"name":"a:b:1","downloads":{"artifact":{"path":"a/b/1/b-1.jar","url":"https://example.com/a","sha1":"0000000000000000000000000000000000000000"}}},{"name":"c:d:1","downloads":{"artifact":{"path":"c/d/1/d-1.jar","url":"https://example.com/b","sha1":"1111111111111111111111111111111111111111"}}}]);
  let child=serde_json::json!([{"name":"a:b:2","downloads":{"artifact":{"path":"a/b/2/b-2.jar","url":"https://example.com/c","sha1":"2222222222222222222222222222222222222222"}}}]);
  let (jobs,cp,natives)=library_plan(Path::new("libraries"),&base,&child).unwrap();
  assert_eq!(jobs.len(),2);assert!(cp[0].ends_with("a/b/2/b-2.jar"));assert!(cp[1].ends_with("c/d/1/d-1.jar"));assert!(natives.is_empty());
 }
 #[test]fn rejects_conflicting_destinations_before_workers(){
  let mut jobs=vec![];let mut pos=HashMap::new();let p=PathBuf::from("a.jar");
  push_library_job(&mut jobs,&mut pos,p.clone(),LibrarySource::Local).unwrap();
  push_library_job(&mut jobs,&mut pos,p.clone(),LibrarySource::Local).unwrap();
  assert_eq!(jobs.len(),1);assert!(push_library_job(&mut jobs,&mut pos,p,LibrarySource::Maven{url:"other".into()}).is_err());
 }
 #[test]fn local_missing_library_reports_filename(){
  let d=tempfile::tempdir().unwrap();
  let jobs=[LibraryJob{path:d.path().join("missing.jar"),source:LibrarySource::Local}];
  let err=verify_libraries(&client().unwrap(),&jobs,0).unwrap_err().to_string();
  assert!(err.contains("missing.jar"));
 }
}
fn asset_jobs(objects:&serde_json::Map<String,Value>)->R<Vec<(String,Option<u64>)>>{
 let mut hashes=std::collections::BTreeMap::<&str,Option<u64>>::new();
 for obj in objects.values(){
  let h=s(&obj["hash"])?;if h.len()!=40||!h.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid asset hash".into())}
  let size=obj["size"].as_u64();if size.is_some_and(|n|n>2*1024*1024*1024){return Err("Asset exceeds size limit".into())}
  let old=hashes.entry(h).or_insert(size);
  if let (Some(a),Some(b))=(*old,size){if a!=b{return Err("Conflicting asset sizes".into())}}
  if old.is_none(){*old=size;}
 }
 Ok(hashes.into_iter().map(|(h,n)|(h.to_owned(),n)).collect())
}
#[cfg(test)]
fn asset_hashes(objects:&serde_json::Map<String,Value>)->R<Vec<String>>{
 let mut hashes=std::collections::HashSet::new();
 for obj in objects.values(){let h=s(&obj["hash"])?;if h.len()!=40||!h.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid asset hash".into())}hashes.insert(h);}
 let mut hashes:Vec<_>=hashes.into_iter().collect();hashes.sort_unstable();Ok(hashes.into_iter().map(str::to_owned).collect())
}
#[cfg(test)]mod asset_validation_tests{use super::*;
 #[test]fn rejects_missing_or_invalid_hashes_and_deduplicates(){
  let valid="0123456789012345678901234567890123456789";let good=serde_json::json!({"a":{"hash":valid},"b":{"hash":valid}});
  assert_eq!(asset_hashes(good.as_object().unwrap()).unwrap(),vec![valid.to_owned()]);
  for bad in [serde_json::json!({"a":{}}),serde_json::json!({"a":{"hash":"bad"}})]{assert!(asset_hashes(bad.as_object().unwrap()).is_err());}
 }
}
fn legacy_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut argument = String::new();
    let mut quoted = false;
    let mut started = false;

    for ch in input.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            ch if ch.is_whitespace() && !quoted => {
                if started {
                    args.push(std::mem::take(&mut argument));
                    started = false;
                }
            }
            _ => {
                argument.push(ch);
                started = true;
            }
        }
    }
    if started {
        args.push(argument);
    }
    args
}
const ARCHIVE_MAX:u64=1024*1024*1024;
fn plain_meta(path:&Path)->R<fs::Metadata>{
 let m=fs::symlink_metadata(path)?;
 if m.file_type().is_symlink(){return Err("Archive destination is a symbolic link".into())}
 #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err("Archive destination is a reparse point".into())}}
 Ok(m)
}
fn archive_parent(root:&Path,rel:&Path)->R<PathBuf>{
 if !plain_meta(root)?.is_dir(){return Err("Invalid extraction directory".into())}
 let mut dir=root.to_owned();
 for part in rel.parent().unwrap_or_else(||Path::new("")).components(){
  if let std::path::Component::Normal(n)=part{dir.push(n);if !dir.exists(){fs::create_dir(&dir)?;}if !plain_meta(&dir)?.is_dir(){return Err("Invalid extraction parent".into())}}
  else{return Err("Invalid archive parent".into())}
 }
 Ok(dir)
}
// Compare the exact uncompressed bytes before deciding to rewrite an existing
// native library. Size alone is not sufficient to trust a cached file.
fn entry_matches(source:&mut impl Read,path:&Path,size:u64)->R<bool>{
 let mut existing=fs::File::open(path)?;
 let mut expected=[0u8;65536];let mut actual=[0u8;65536];let mut remaining=size;
 while remaining>0{
  let n=remaining.min(expected.len() as u64) as usize;
  source.read_exact(&mut expected[..n])?;
  match existing.read_exact(&mut actual[..n]){
   Ok(())=>{},Err(e) if e.kind()==std::io::ErrorKind::UnexpectedEof=>return Ok(false),Err(e)=>return Err(e.into())
  }
  if expected[..n]!=actual[..n]{return Ok(false)}
  remaining-=n as u64;
 }
 // Read to EOF to allow the ZIP reader to check the entry checksum.
 Ok(source.read(&mut expected[..1])?==0&&existing.read(&mut actual[..1])?==0)
}
fn unpack(p:&Path,dst:&Path)->R<()>{
 use std::io::Write;
 let mut z=zip::ZipArchive::new(fs::File::open(p)?)?;
 if z.len()>50_000{return Err("Archive has too many entries".into())}
 let mut seen=std::collections::HashSet::new();let mut total=0u64;
 for i in 0..z.len(){
  let mut f=z.by_index(i)?;let name=f.name()?.trim_end_matches('/').to_owned();
  let rel=safe_relative(&name)?;
  if f.unix_mode().is_some_and(|m|m&0o170000==0o120000){return Err("Archive contains symbolic link".into())}
  if name=="META-INF"||name.starts_with("META-INF/")||f.is_dir(){continue}
  if !seen.insert(name.to_ascii_lowercase()){return Err("Duplicate archive entry".into())}
  total=total.checked_add(f.size()).ok_or("Archive size overflow")?;if total>ARCHIVE_MAX{return Err("Archive exceeds extraction limit".into())}
  let parent=archive_parent(dst,rel)?;let out=dst.join(rel);
  match fs::symlink_metadata(&out){
   Ok(_)=>{
    let existing=plain_meta(&out)?;
    if !existing.is_file(){return Err("Invalid existing archive file".into())}
    if existing.len()==f.size(){
     let size=f.size();
     if entry_matches(&mut f,&out,size)?{continue}
     // A comparison consumed some of the entry. Reopen it before extraction.
     drop(f);f=z.by_index(i)?;
    }
   },
   Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
   Err(e)=>return Err(e.into())
  }
  let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
  let tmp=parent.join(format!(".venbu-unpack-{}-{stamp}.part",std::process::id()));
  let result=(||->R<()>{let mut target=fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;let limit=f.size();let n=std::io::copy(&mut (&mut f).take(limit+1),&mut target)?;if n!=limit{return Err("Archive entry size mismatch".into())}target.flush()?;drop(target);replace_verified(&tmp,&out)?;Ok(())})();
  if result.is_err(){let _=fs::remove_file(&tmp);}result?;
 }Ok(())
}
#[cfg(test)]mod extraction_tests{
 use super::*;
 #[test]fn existing_native_is_reused_and_corruption_repaired(){use std::io::Write;let d=tempfile::tempdir().unwrap();let out=d.path().join("out");fs::create_dir(&out).unwrap();let p=d.path().join("a.zip");let mut z=zip::ZipWriter::new(fs::File::create(&p).unwrap());z.start_file("test.dll",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(b"native").unwrap();z.finish().unwrap();unpack(&p,&out).unwrap();let native=out.join("test.dll");let before=fs::metadata(&native).unwrap().modified().unwrap();unpack(&p,&out).unwrap();assert_eq!(fs::metadata(&native).unwrap().modified().unwrap(),before);fs::write(&native,b"broken").unwrap();unpack(&p,&out).unwrap();assert_eq!(fs::read(&native).unwrap(),b"native");}
 #[test]fn safe_archive(){use std::io::Write;let d=std::env::temp_dir().join(format!("venbu-unpack-test-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(d.join("out")).unwrap();let p=d.join("a.zip");let mut z=zip::ZipWriter::new(fs::File::create(&p).unwrap());z.start_file("bin/test.dll",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(b"test").unwrap();z.finish().unwrap();unpack(&p,&d.join("out")).unwrap();assert_eq!(fs::read(d.join("out/bin/test.dll")).unwrap(),b"test");fs::remove_dir_all(d).unwrap();}
}
fn java(c:&reqwest::blocking::Client,root:&Path,major:u64)->R<PathBuf>{
 let dir=root.join(format!("java{major}"));
 fn find(p:&Path)->Option<PathBuf>{fn walk(p:&Path,depth:u8)->Option<PathBuf>{if depth>5||!plain_meta(p).ok()?.is_dir(){return None}let exe=p.join("bin").join("java.exe");if plain_meta(&exe).is_ok_and(|m|m.is_file())&&plain_meta(&p.join("bin")).is_ok_and(|m|m.is_dir()){return Some(exe)}for e in fs::read_dir(p).ok()?.flatten(){if let Some(x)=walk(&e.path(),depth+1){return Some(x)}}None}walk(p,0)}
 if let Some(p)=find(&dir){return Ok(p)}
 let a=json(c,&format!("https://api.adoptium.net/v3/assets/latest/{major}/hotspot?architecture=x64&image_type=jre&os=windows&vendor=eclipse"))?;
 let pkg=&a[0]["binary"]["package"];let checksum=s(&pkg["checksum"])?;
 if checksum.len()!=64||!checksum.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid Java checksum".into())}
 let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
 let stage=root.join(format!(".java-{major}-{stamp}"));let archive=root.join(format!(".java-{major}-{stamp}.zip"));
 let result=(||->R<PathBuf>{
  use sha2::Sha256;use std::io::Write;
  let mut response=c.get(s(&pkg["link"])?).send()?.error_for_status()?;
  let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&archive)?;
  let mut hasher=Sha256::new();let mut buf=[0u8;65536];
  let mut bytes=0u64;loop{let n=response.read(&mut buf)?;if n==0{break}bytes+=n as u64;if bytes>512*1024*1024{return Err("Java archive exceeds download limit".into())}hasher.update(&buf[..n]);file.write_all(&buf[..n])?;}
  drop(file);
  if !format!("{:x}",hasher.finalize()).eq_ignore_ascii_case(checksum){return Err("Java checksum mismatch".into())}
  fs::create_dir(&stage)?;unpack(&archive,&stage)?;
  let binary=find(&stage).ok_or("Java not found in archive")?;let rel=binary.strip_prefix(&stage)?.to_owned();
  if dir.exists(){if let Some(p)=find(&dir){return Ok(p)}return Err("Incomplete Java directory; rename it before retrying".into())}
  fs::rename(&stage,&dir)?;Ok(dir.join(rel))
 })();
 let _=fs::remove_file(archive);let _=fs::remove_dir_all(stage);result
}
#[derive(Clone)]
pub struct Account{pub name:String,pub uuid:String,pub token:String,pub(crate) expires:std::time::Instant,pub(crate) refresh_token:Option<String>}
impl Account{pub fn expired(&self)->bool{std::time::Instant::now()>=self.expires}pub fn renewable(&self)->bool{self.refresh_token.is_some()}pub fn needs_refresh(&self)->bool{self.renewable()&&self.expires.saturating_duration_since(std::time::Instant::now())<=std::time::Duration::from_secs(300)}}
fn valid_client_id(s:&str)->bool{
 s.len()==36&&s.bytes().enumerate().all(|(i,b)|if matches!(i,8|13|18|23){b==b'-'}else{b.is_ascii_hexdigit()})
}
fn auth_status(response:reqwest::blocking::Response,stage:&str)->R<reqwest::blocking::Response>{
 let code=response.status();
 if !code.is_success(){
  let help=match code.as_u16(){401=>" Uwierzytelnienie odrzucone; zaloguj się ponownie.",403=>" Brak uprawnienia; sprawdź status aplikacji i ustawienia konta.",404=>" Profil Minecraft Java może nie istnieć.",429=>" Limit zapytań; spróbuj później.",_=>""};
  return Err(format!("{stage}: HTTP {}.{help}",code.as_u16()).into())
 }
 Ok(response)
}
#[derive(Clone)]
pub struct BrowserLogin{pub url:String}
pub enum RefreshFailure{Reauthenticate,Temporary}
fn auth_client()->R<reqwest::blocking::Client>{
 Ok(reqwest::blocking::Client::builder().user_agent(concat!("VenbuLauncher/",env!("CARGO_PKG_VERSION"))).connect_timeout(std::time::Duration::from_secs(10)).timeout(std::time::Duration::from_secs(30)).redirect(reqwest::redirect::Policy::none()).build()?)
}
pub fn login(id:&str,remember:bool,notify:impl Fn(String),browser:impl Fn(BrowserLogin),cancel:&std::sync::atomic::AtomicBool)->R<Account>{
 let id=id.trim();if !valid_client_id(id){return Err("Nieprawidłowy Microsoft OAuth Client ID".into())}
 let c=auth_client()?;
 let tokens=crate::oauth_browser::authorize(&c,id,remember,|url|browser(BrowserLogin{url}),cancel)?;
 minecraft_session(&c,&tokens.access,tokens.refresh,notify,cancel)
}
pub fn refresh_account(id:&str,old:&Account)->Result<Account,RefreshFailure>{
 let Some(token)=old.refresh_token.as_deref()else{return Err(RefreshFailure::Reauthenticate)};
 if !valid_client_id(id){return Err(RefreshFailure::Reauthenticate)}
 let c=auth_client().map_err(|_|RefreshFailure::Temporary)?;
 let tokens=crate::oauth_browser::renew(&c,id,token).map_err(|e|if e==crate::oauth_browser::RenewFailure::Reauthenticate{RefreshFailure::Reauthenticate}else{RefreshFailure::Temporary})?;
 let cancel=std::sync::atomic::AtomicBool::new(false);
 let account=minecraft_session(&c,&tokens.access,tokens.refresh.or_else(||Some(token.to_owned())),|_|{},&cancel).map_err(|_|RefreshFailure::Temporary)?;
 if !account.uuid.eq_ignore_ascii_case(&old.uuid){return Err(RefreshFailure::Reauthenticate)}
 Ok(account)
}
fn minecraft_session(c:&reqwest::blocking::Client,ms:&str,refresh_token:Option<String>,notify:impl Fn(String),cancel:&std::sync::atomic::AtomicBool)->R<Account>{
 let cancelled=||cancel.load(std::sync::atomic::Ordering::Relaxed);
 if cancelled(){return Err("Logowanie anulowane".into())}
 notify("Weryfikacja Xbox Live…".into());
 let x:Value=auth_status(c.post("https://user.auth.xboxlive.com/user/authenticate").json(&serde_json::json!({"Properties":{"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket":format!("d={ms}")},"RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"})).send()?,"Xbox Live")?.json()?;
 let t:Value=auth_status(c.post("https://xsts.auth.xboxlive.com/xsts/authorize").json(&serde_json::json!({"Properties":{"SandboxId":"RETAIL","UserTokens":[s(&x["Token"])?]},"RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"})).send()?,"Xbox XSTS")?.json()?;
 if cancelled(){return Err("Logowanie anulowane".into())}
 notify("Weryfikacja Minecraft Services…".into());
 let m:Value=auth_status(c.post("https://api.minecraftservices.com/authentication/login_with_xbox").json(&serde_json::json!({"identityToken":format!("XBL3.0 x={};{}",s(&t["DisplayClaims"]["xui"][0]["uhs"])?,s(&t["Token"])?) })).send()?,"Minecraft Services")?.json()?;
 let token=s(&m["access_token"])?.to_owned();
 let lifetime=m["expires_in"].as_u64().filter(|n|*n>60).ok_or("Brak prawidłowej ważności sesji")?.min(86400);
 let expires=std::time::Instant::now()+std::time::Duration::from_secs(lifetime-60);
 let p:Value=auth_status(c.get("https://api.minecraftservices.com/minecraft/profile").bearer_auth(&token).send()?,"Minecraft Java profile")?.json()?;
 let name=s(&p["name"])?;let uuid=s(&p["id"])?;
 if name.is_empty()||name.len()>16||!name.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_')||uuid.len()!=32||!uuid.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Nieprawidłowy profil Minecraft".into())}
 if cancelled(){return Err("Logowanie anulowane".into())}
 Ok(Account{name:name.into(),uuid:uuid.into(),token,expires,refresh_token})
}
#[cfg(test)]mod auth_tests{use super::*;#[test]fn client_id_format(){assert!(valid_client_id("01234567-89ab-cdef-0123-456789abcdef"));assert!(!valid_client_id("not-an-id"));assert!(!valid_client_id("01234567-89ab-cdef-0123-456789abcdeg"));}}
pub(crate) fn write_options(dir:&Path,bytes:&[u8])->R<()>{
 use std::io::Write;
 let dest=dir.join("options.txt");
 match fs::symlink_metadata(&dest){
  Ok(_)=>{let meta=plain_meta(&dest)?;if !meta.is_file(){return Err("Invalid options file".into())}if meta.len()==bytes.len() as u64&&bytes.len()<=2*1024*1024&&fs::read(&dest)?==bytes{return Ok(())}},
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(e.into())
 }
 let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();let tmp=dir.join(format!(".options-{stamp}.part"));
 let r=(||->R<()>{let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&tmp)?;f.write_all(bytes)?;f.sync_all()?;drop(f);replace_verified(&tmp,&dest)})();
 if r.is_err(){let _=fs::remove_file(tmp);}r
}
pub(crate) fn read_options(path:&Path)->R<String>{
 if !plain_meta(path)?.is_file(){return Err("Invalid options file".into())}
 let mut data=Vec::new();fs::File::open(path)?.take(2*1024*1024+1).read_to_end(&mut data)?;if data.len()>2*1024*1024{return Err("Options file too large".into())}Ok(String::from_utf8(data)?)
}
pub fn restore_options(dir:&Path)->R<()>{
 let path=dir.join("options.venbu-backup.txt");let contents=read_options(&path)?;write_options(dir,contents.as_bytes())
}
pub fn optimize(dir:&Path,profile:usize)->R<()>{
 if profile>=3{return Ok(())}
 fs::create_dir_all(dir)?;let p=dir.join("options.txt");
 let old=if p.exists(){read_options(&p)?}else{String::new()};
 let backup=dir.join("options.venbu-backup.txt");
 if p.exists()&&!backup.exists(){use std::io::Write;let mut f=fs::OpenOptions::new().create_new(true).write(true).open(backup)?;f.write_all(old.as_bytes())?;f.sync_all()?;}
 // Never override frame cap, VSync or simulation distance.
 let settings=match profile{
  0=>vec![("renderDistance","8"),("entityDistanceScaling","0.85"),("particles","1"),("graphicsMode","0"),("biomeBlendRadius","0"),("entityShadows","false")],
  1=>vec![("renderDistance","12"),("graphicsMode","0"),("biomeBlendRadius","0")],
  _=>vec![("renderDistance","12"),("graphicsMode","1")]
 };
 let mut lines:Vec<String>=old.lines().filter(|l|!settings.iter().any(|(k,_)|l.split_once(':').map(|(a,_)|a==*k).unwrap_or(false))).map(str::to_owned).collect();lines.extend(settings.iter().map(|(k,v)|format!("{k}:{v}")));write_options(dir,(lines.join("\n")+"\n").as_bytes())
}
#[cfg(test)]mod profile_tests{use super::*;#[test]fn custom_and_restore(){let d=std::env::temp_dir().join(format!("venbu-profile-test-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&d).unwrap();let orig="maxFps:180\nenableVsync:true\nsimulationDistance:12\nrenderDistance:16\n";fs::write(d.join("options.txt"),orig).unwrap();optimize(&d,3).unwrap();assert_eq!(fs::read_to_string(d.join("options.txt")).unwrap(),orig);optimize(&d,0).unwrap();let changed=fs::read_to_string(d.join("options.txt")).unwrap();assert!(changed.contains("maxFps:180")&&changed.contains("enableVsync:true")&&changed.contains("simulationDistance:12")&&changed.contains("renderDistance:8"));restore_options(&d).unwrap();assert_eq!(fs::read_to_string(d.join("options.txt")).unwrap(),orig);fs::remove_dir_all(d).unwrap();}}
// Modrinth metadata is resolved before any file is installed. No modifications to an existing modpack.
fn compatible(v:&Value,mc:&str,loader:&str)->bool{
 v["game_versions"].as_array().is_some_and(|a|a.iter().any(|x|x==mc)) &&
 v["loaders"].as_array().is_some_and(|a|a.iter().any(|x|x==loader))
}
fn project_versions(c:&reqwest::blocking::Client,project:&str,mc:&str,loader:&str)->R<Vec<Value>>{
 let mut url=reqwest::Url::parse("https://api.modrinth.com/v2/project/")?;
 url.path_segments_mut().map_err(|_|"Invalid project URL")?.pop_if_empty().push(project).push("version");
 url.query_pairs_mut().append_pair("loaders",&serde_json::json!([loader]).to_string()).append_pair("game_versions",&serde_json::json!([mc]).to_string());
 let Value::Array(mut versions)=json(c,url.as_str())? else{return Err("Invalid Modrinth response".into())};
 versions.retain(|v|compatible(v,mc,loader)&&v["version_type"]=="release");
 Ok(versions)
}
#[derive(Default)]
struct DependencyCache{exact:HashMap<String,Value>,latest:HashMap<String,Value>}
impl DependencyCache{
 fn get(&mut self,c:&reqwest::blocking::Client,requested:Option<&str>,project:Option<&str>,mc:&str,loader:&str)->R<Value>{
  if let Some(id)=requested{
   if let Some(v)=self.exact.get(id){return Ok(v.clone())}
   let mut url=reqwest::Url::parse("https://api.modrinth.com/v2/version/")?;
   url.path_segments_mut().map_err(|_|"Invalid dependency URL")?.pop_if_empty().push(id);
   let v=json(c,url.as_str())?;
   if v["id"].as_str()!=Some(id){return Err("Dependency version mismatch".into())}
   if self.exact.len()<128{self.exact.insert(id.to_owned(),v.clone());}Ok(v)
  }else if let Some(p)=project{
   if let Some(v)=self.latest.get(p){return Ok(v.clone())}
   let v=project_versions(c,p,mc,loader)?.into_iter().next().ok_or_else(||format!("No compatible release for dependency {p}"))?;
   if v["project_id"].as_str()!=Some(p){return Err("Dependency project mismatch".into())}
   if self.latest.len()<128{self.latest.insert(p.to_owned(),v.clone());}Ok(v)
  }else{Err("Required dependency has no Modrinth ID".into())}
 }
}
fn resolve_version(c:&reqwest::blocking::Client,v:Value,mc:&str,loader:&str,selected:&mut std::collections::BTreeMap<String,Value>,cache:&mut DependencyCache)->R<()>{
 if !compatible(&v,mc,loader){return Err("Required mod does not support selected Minecraft/loader".into())}
 let project=s(&v["project_id"])?.to_owned(); let id=s(&v["id"])?.to_owned();
 if let Some(old)=selected.get(&project){if old["id"]==id{return Ok(())}return Err(format!("Conflicting required versions for project {project}").into())}
 if selected.len()>=64{return Err("Dependency limit exceeded".into())}
 selected.insert(project,v.clone());
 for dep in v["dependencies"].as_array().into_iter().flatten(){
  if dep["dependency_type"]!="required"{continue}
  let requested=dep["version_id"].as_str();
  let project=dep["project_id"].as_str();
  if let Some(old)=project.and_then(|p|selected.get(p)){
   if compatible(old,mc,loader)&&(requested.is_none()||old["id"].as_str()==requested){continue}return Err("Zainstalowana zależność ma niezgodną wersję".into())
  }
  let next=cache.get(c,requested,project,mc,loader)?;
  if project.is_some()&&next["project_id"].as_str()!=project{return Err("Dependency project mismatch".into())}
  resolve_version(c,next,mc,loader,selected,cache)?;
 }
 Ok(())
}
fn validate_conflicts(selected:&std::collections::BTreeMap<String,Value>)->R<()>{
 let ids:std::collections::HashSet<&str>=selected.values().filter_map(|v|v["id"].as_str()).collect();
 for v in selected.values(){
  for dep in v["dependencies"].as_array().into_iter().flatten(){
   if dep["dependency_type"]!="incompatible"{continue}
   let conflicts=if let Some(id)=dep["version_id"].as_str(){ids.contains(id)}
   else if let Some(p)=dep["project_id"].as_str(){selected.contains_key(p)}else{false};
   if conflicts{return Err(format!("Known mod conflict in project {}",v["project_id"]).into())}
  }
 }
 Ok(())
}
// Match installed JARs by SHA-1 against Modrinth's version metadata. No file contents or names are uploaded.
fn installed_versions(c:&reqwest::blocking::Client,rows:&[crate::mod_library::ModFile])->R<std::collections::BTreeMap<String,Value>>{
 let hashes=rows.iter().filter(|m|m.enabled&&m.error.is_none()&&!m.ids.contains("venbu_core")).map(|m|file_hash(&m.path)).collect::<R<Vec<_>>>()?;
 installed_versions_by_hash(c,&hashes)
}
fn installed_versions_by_hash(c:&reqwest::blocking::Client,hashes:&[String])->R<std::collections::BTreeMap<String,Value>>{
 let mut known=std::collections::BTreeMap::new();
 for batch in hashes.chunks(100){
  let response:Value=c.post("https://api.modrinth.com/v2/version_files").json(&serde_json::json!({"hashes":batch,"algorithm":"sha1"})).send()?.error_for_status()?.json()?;
  for (hash,v) in response.as_object().ok_or("Invalid installed version response")?{if !batch.contains(hash)||!v["files"].as_array().is_some_and(|fs|fs.iter().any(|f|f["hashes"]["sha1"].as_str()==Some(hash.as_str()))){continue}
   let project=s(&v["project_id"])?.to_owned();if known.insert(project,v.clone()).is_some(){return Err("Duplikat projektu Modrinth w aktywnych modach".into())}
  }
 }
 Ok(known)
}
pub(crate) fn safe_mod_filename(name:&str)->R<()>{
 let stem=name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();let reserved=matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL")||((stem.starts_with("COM")||stem.starts_with("LPT"))&&stem.len()==4&&matches!(stem.as_bytes()[3],b'1'..=b'9'));
 if reserved||name.len()>240||name.is_empty()||name.ends_with('.')||name.ends_with(' ')||name.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|':'|'*'|'?'|'"'|'<'|'>'|'|'))||Path::new(name).file_name().and_then(|s|s.to_str())!=Some(name){return Err("Nieprawidłowa nazwa pliku moda".into())}Ok(())
}
// Stable candidates only; the resolver chooses compatible releases and dependencies.
// Keep 3.3.5's on-disk fingerprint format across unrelated launcher
// updates. Bump when pack resolution policy changes. Projects, Minecraft,
// loader and local file contents are still part of the key.
const FPS_CACHE_SCHEMA:&str="3.3.5";
const FPS_PROJECTS:&[&str]=&["sodium","embeddium","lithium","ferrite-core","immediatelyfast","entityculling","modernfix","badoptimizations","moreculling","dynamic-fps","ebe","particle-core","scalablelux","noisium","threadtweak"];
fn fps_fingerprint(dir:&Path,mc:&str,loader:&str)->R<String>{fps_fingerprint_rows(mc,loader,&crate::mod_library::scan(dir)?)}
fn fps_parts(rows:&[crate::mod_library::ModFile],offset:usize,stride:usize)->Result<Vec<Vec<u8>>,String>{
 let mut buffer=vec![0u8;128*1024];
 let mut parts=Vec::with_capacity(rows.len()/stride+1);
 for m in rows.iter().skip(offset).step_by(stride){
  if m.ids.contains("venbu_core"){parts.push(Vec::new());continue}
  let meta=plain_meta(&m.path).map_err(|e|e.to_string())?;
  let mut part=Vec::with_capacity(m.name.len()+128);
  part.extend_from_slice(m.name.as_bytes());part.push(0);part.extend_from_slice(&meta.len().to_le_bytes());
  part.extend_from_slice(format!("{:?}",meta.modified().ok()).as_bytes());part.push(0);
  if m.enabled||crate::mod_library::managed_fps(m){
   let digest=file_hash_buffer(&m.path,&mut buffer).map_err(|e|e.to_string())?;
   let after=plain_meta(&m.path).map_err(|e|e.to_string())?;
   if !after.is_file()||after.len()!=meta.len()||after.modified().ok()!=meta.modified().ok(){
    return Err(format!("Plik zmienił się podczas weryfikacji: {}",m.name))
   }
   part.extend_from_slice(digest.as_bytes());part.push(0);
  }
  parts.push(part);
 }
 Ok(parts)
}
fn fps_fingerprint_rows(mc:&str,loader:&str,rows:&[crate::mod_library::ModFile])->R<String>{
 let parallel=rows.len()>=12&&crate::performance::logical_cpus()>=4&&crate::performance::memory().1>=6;
 fingerprint_ordered(mc,loader,rows,parallel)
}
fn fingerprint_ordered(mc:&str,loader:&str,rows:&[crate::mod_library::ModFile],parallel:bool)->R<String>{
 let mut h=sha2::Sha256::new();
 h.update(format!("{}|{mc}|{loader}|{:?}",FPS_CACHE_SCHEMA,FPS_PROJECTS));
 if parallel{
  let (even,odd)=std::thread::scope(|scope|->R<_>{
   let worker=scope.spawn(||fps_parts(rows,1,2));
   let even=fps_parts(rows,0,2);
   let odd=worker.join().map_err(|_|"FPS Pack worker stopped")??;
   Ok((even?,odd))
  })?;
  for (i,part) in even.iter().enumerate(){h.update(part);if let Some(other)=odd.get(i){h.update(other);}}
 }else{for part in fps_parts(rows,0,1)?{h.update(part);}}
 Ok(format!("{:x}",h.finalize()))
}
#[cfg(test)]
fn reference_fingerprint(mc:&str,loader:&str,rows:&[crate::mod_library::ModFile])->R<String>{
 let mut h=sha2::Sha256::new();
 h.update(format!("{}|{mc}|{loader}|{:?}","3.3.5",FPS_PROJECTS));
 for m in rows{
  if m.ids.contains("venbu_core"){continue}
  let meta=plain_meta(&m.path)?;
  h.update(m.name.as_bytes());h.update([0]);h.update(meta.len().to_le_bytes());
  h.update(format!("{:?}",meta.modified().ok()).as_bytes());h.update([0]);
  if m.enabled||crate::mod_library::managed_fps(&m){h.update(file_hash(&m.path)?.as_bytes());h.update([0]);}
 }
 Ok(format!("{:x}",h.finalize()))
}

#[test]fn parallel_fingerprint_preserves_original_order(){
 let dir=tempfile::tempdir().unwrap();let mods=dir.path().join("mods");fs::create_dir(&mods).unwrap();
 for i in 0..15{fs::write(mods.join(format!("{i}.jar")),vec![i as u8;1024+i]).unwrap();}
 let rows=crate::mod_library::scan(dir.path()).unwrap();
 assert_eq!(rows.len(),15);
 for n in [0,1,2,14,15]{let rows=&rows[..n];
  let reference=reference_fingerprint("1.21.4","fabric",rows).unwrap();
  for parallel in [false,true]{assert_eq!(fingerprint_ordered("1.21.4","fabric",rows,parallel).unwrap(),reference);}
 }
}
// Query candidate metadata concurrently, while preserving deterministic installation order.
fn pack_catalog(c:&reqwest::blocking::Client,projects:&[&str],mc:&str,loader:&str)->R<HashMap<String,Result<Vec<Value>,String>>>{
 collect_catalog(projects,|slug|project_versions(c,slug,mc,loader).map_err(|e|e.to_string()))
}
fn collect_catalog(projects:&[&str],fetch:impl Fn(&str)->Result<Vec<Value>,String>+Sync)->R<HashMap<String,Result<Vec<Value>,String>>>{
 use std::sync::atomic::{AtomicUsize,Ordering};
 let next=AtomicUsize::new(0);
 let mut results=HashMap::with_capacity(projects.len());
 std::thread::scope(|scope|->R<()>{
  let mut handles=Vec::new();
  for _ in 0..projects.len().min(4){
   handles.push(scope.spawn(||{
    let mut batch=Vec::new();
    while let Some(&slug)=projects.get(next.fetch_add(1,Ordering::Relaxed)){
     batch.push((slug.to_owned(),fetch(slug)));
    }
    batch
   }));
  }
  for h in handles{results.extend(h.join().map_err(|_|"FPS catalog worker panic")?);}
  Ok(())
 })?;
 Ok(results)
}
fn recent_fps_key(path:&Path)->Option<String>{
 let meta=plain_meta(path).ok()?;
 if !meta.is_file()||meta.len()!=64||meta.modified().ok()?.elapsed().ok()? >= std::time::Duration::from_secs(86400){return None}
 let mut bytes=[0u8;64];
 fs::File::open(path).ok()?.read_exact(&mut bytes).ok()?;
 if !bytes.iter().all(u8::is_ascii_hexdigit){return None}
 String::from_utf8(bytes.to_vec()).ok()
}
fn restore_fps_mods(dir:&Path,mc:&str,loader:&str)->R<()>{
 use crate::mod_library as lib;
 let rows=lib::scan(dir)?;
 let mut occupied:std::collections::BTreeSet<String>=rows.iter().filter(|m|m.enabled).flat_map(|m|m.ids.iter().cloned()).collect();
 for m in rows.iter().filter(|m|!m.enabled&&lib::managed_fps(m)&&m.error.is_none()&&lib::supports(m,loader)&&lib::version_compatibility(m,mc)==Some(true)){
  if m.ids.iter().any(|id|occupied.contains(id)){continue}
  if (m.ids.contains("sodium")&&occupied.contains("embeddium"))||(m.ids.contains("embeddium")&&occupied.contains("sodium")){continue}
  crate::instances::restore_fps_mod(dir,&m.path)?;occupied.extend(m.ids.iter().cloned());
 }
 Ok(())
}
pub fn mods(dir:&Path,mc:&str,loader:&str)->R<String>{mods_with_rows(dir,mc,loader,None,&mut |_|{})}
fn mods_with_rows(dir:&Path,mc:&str,loader:&str,rows:Option<&[crate::mod_library::ModFile]>,progress:&mut dyn FnMut(&str))->R<String>{
 if loader=="vanilla"{return Ok("Vanilla: brak zgodnego modloadera dla paczki FPS".into())}
 if rows.is_none(){prepare_mod_sets(dir,mc)?;}

 let cache=dir.join("venbu-fps-pack.state");
 if let Some(expected)=recent_fps_key(&cache){
 let key=match rows{Some(previous)=>fps_fingerprint_rows(mc,loader,&crate::mod_library::scan_root_cached(dir,previous)?)?,None=>fps_fingerprint(dir,mc,loader)?};
 if expected==key{return Ok("Venbu FPS Pack: aktualna konfiguracja zweryfikowana".into())}
 }
 progress("Odświeżanie paczki FPS z Modrinth");
 restore_fps_mods(dir,mc,loader)?;
 let mut latest=HashMap::new();
 let result=install_projects_collect(dir,mc,loader,FPS_PROJECTS,true,&mut latest)?;
 let updates=auto_update_pack(dir,mc,loader,&latest)?;
 let result=format!("{result}\n{updates}");
 let key=fps_fingerprint(dir,mc,loader)?;
 if fs::symlink_metadata(&cache).is_ok()&&!plain_meta(&cache)?.is_file(){return Err("Nieprawidłowy cache paczki FPS".into())}
 use std::io::Write;
 let mut f=tempfile::NamedTempFile::new_in(dir)?;f.write_all(key.as_bytes())?;f.as_file().sync_all()?;f.persist(&cache)?;
 Ok(result)
}
pub fn install_project(dir:&Path,mc:&str,loader:&str,project:&str)->R<String>{
 if project.is_empty()||project.len()>80||!project.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'){return Err("Invalid Modrinth project".into())}
 crate::guardian::ensure_game_stopped(dir)?;
 install_projects(dir,mc,loader,&[project],false)
}
fn install_projects(dir:&Path,mc:&str,loader:&str,projects:&[&str],managed_pack:bool)->R<String>{
 install_projects_collect(dir,mc,loader,projects,managed_pack,&mut HashMap::new())
}
// Keep only the first compatible release per project for this one launch.
fn remember_latest(latest:&mut HashMap<String,Value>,versions:&[Value]){
 if let Some(first)=versions.first(){
  if let Some(id)=first["project_id"].as_str().filter(|s|!s.is_empty()){
   latest.insert(id.to_owned(),first.clone());
  }
 }
}
fn install_projects_collect(dir:&Path,mc:&str,loader:&str,projects:&[&str],managed_pack:bool,latest:&mut HashMap<String,Value>)->R<String>{
 if loader=="vanilla"{return Err("Select a mod loader first".into())}
 prepare_mod_sets(dir,mc)?;

 use crate::mod_library as lib;
 let c=client()?;let dst=dir.join("mods");fs::create_dir_all(&dst)?;
 let rows=lib::scan(dir)?;
 let known=installed_versions(&c,&rows)?;
 let mut selected=known.clone();let mut dependencies=DependencyCache::default();
 let mut occupied=std::collections::BTreeSet::new();let mut names=std::collections::BTreeSet::new();
 for m in &rows{names.insert(m.name.to_ascii_lowercase());if m.enabled{occupied.extend(m.ids.iter().cloned());}}
 let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();let stage=dir.join(format!(".venbu-mods-{stamp}"));fs::create_dir(&stage)?;
 let result=(||->R<String>{
  let mut files=Vec::new();let mut skipped=Vec::new();let mut existing=0;
  let candidates=projects.iter().copied().filter(|p|!(*p=="embeddium"&&matches!(loader,"fabric"|"quilt"))).collect::<Vec<_>>();
  let mut catalog=if managed_pack{pack_catalog(&c,&candidates,mc,loader)?}else{HashMap::new()};
  for &slug in projects{
   if managed_pack&&((slug=="sodium"&&occupied.contains("embeddium"))||(slug=="embeddium"&&(occupied.contains("sodium")||matches!(loader,"fabric"|"quilt")))){continue}
   let lookup=if managed_pack{catalog.remove(slug).unwrap_or_else(||Err("Brak metadanych projektu".into()))}else{project_versions(&c,slug,mc,loader).map_err(|e|e.to_string())};
   let mut versions=match lookup{Ok(v)=>v,Err(e)=>{if managed_pack{return Err(format!("Nie można zweryfikować projektu FPS {slug}: {e}").into())}skipped.push(format!("{slug}: {e}"));continue}};
   if managed_pack{remember_latest(latest,&versions);}
   let mut reconcile_existing=None;
   if let Some(old)=versions.first().and_then(|v|v["project_id"].as_str()).and_then(|p|selected.get(p)){
    if !compatible(old,mc,loader){skipped.push(format!("{slug}: niezgodna wersja obecnego moda"));continue}
    existing+=1;
    if !managed_pack{continue}
    reconcile_existing=old["project_id"].as_str().map(str::to_owned);
    versions=vec![old.clone()];
   }
   let mut installed=false;let mut reason=String::from("brak zgodnego wydania");
   for v in versions.into_iter().take(5){
    let mut trial=selected.clone();if let Some(p)=&reconcile_existing{trial.remove(p);}
    if let Err(err)=resolve_version(&c,v,mc,loader,&mut trial,&mut dependencies).and_then(|_|validate_conflicts(&trial)){reason=err.to_string();continue}
    let mut new_ids=occupied.clone();let mut new_names=names.clone();let mut pending=Vec::new();
    let attempt=(||->R<()>{
     for (project,v) in &trial{if selected.contains_key(project){continue}
      let f=v["files"].as_array().and_then(|a|a.iter().find(|f|f["primary"]==true).or_else(||a.first())).ok_or("Brak pliku moda")?;
      let original=s(&f["filename"])?;safe_mod_filename(original)?;let owned_name=if managed_pack{format!("venbu-fps-{original}")}else{original.to_owned()};let name=owned_name.as_str();let hash=s(&f["hashes"]["sha1"])?;safe_mod_filename(name)?;
      if !lib::active_name(name)||!new_names.insert(name.to_ascii_lowercase()){return Err("Konflikt nazwy moda".into())}
      if hash.len()!=40||!hash.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Nieprawidłowa suma moda".into())}
      let url=reqwest::Url::parse(s(&f["url"])?)?;if !valid_icon_url(url.as_str()){return Err("Nieprawidłowy adres pliku Modrinth".into())}
      let target=stage.join(name);download(&c,url.as_str(),&target,hash)?;
      let raw=lib::describe(&target)?;
      if raw.ids.contains("venbu_core"){return Err("External Venbu Core packages are not permitted".into())}
      let m=lib::for_loader(&raw,loader);
      if m.error.is_some()||!lib::supports(&m,loader)||!lib::preflight_rows(std::slice::from_ref(&raw),mc,loader).is_empty()||m.ids.iter().any(|id|new_ids.contains(id)){return Err("Konflikt identyfikatora lub niezgodny modloader".into())}
      // Respect mods intentionally disabled by the user, including a different version.
      if rows.iter().filter(|r|!r.enabled&&(!managed_pack||!lib::managed_fps(r))).any(|r|!r.ids.is_disjoint(&m.ids)||lib::disabled_base(&r.name).is_some_and(|n|n.eq_ignore_ascii_case(name))){return Err("Mod jest celowo wyłączony".into())}
      new_ids.extend(m.ids);pending.push(target);
     }Ok(())
    })();
    match attempt{Ok(())=>{selected=trial;occupied=new_ids;names=new_names;files.extend(pending);installed=true;break;},Err(err)=>reason=err.to_string()}
   }
   if !installed{skipped.push(format!("{slug}: {reason}"));}
  }
  // Reject changes to the mods directory while resolving and downloading.
  let now=lib::scan(dir)?;
  let snapshot=|list:&[lib::ModFile]|list.iter().map(|m|(m.name.clone(),m.ids.clone(),m.enabled)).collect::<Vec<_>>();
  if snapshot(&rows)!=snapshot(&now){return Err("Folder modów zmienił się podczas instalacji; spróbuj ponownie".into())}
  let n=lib::install_new(&stage,&dst,&files)?;
  if !managed_pack&&n==0&&existing==0{return Err(format!("No mods installed. {}",skipped.join("; ")).into())}
  Ok(format!("Installed {n} mods (including dependencies); {existing} projects already present. Skipped: {}. Existing mods were preserved.",if skipped.is_empty(){"brak".into()}else{skipped.join(", ")}))
 })();let _=fs::remove_dir_all(&stage);result
}
#[cfg(test)] mod resolver_tests{use super::*;#[test]fn dependency_cache_reuses_metadata(){let c=client().unwrap();let mut cache=DependencyCache::default();let v=serde_json::json!({"id":"v1","project_id":"p1"});cache.exact.insert("v1".into(),v.clone());cache.latest.insert("p1".into(),v.clone());assert_eq!(cache.get(&c,Some("v1"),Some("p1"),"1.21.4","fabric").unwrap(),v);assert_eq!(cache.get(&c,None,Some("p1"),"1.21.4","fabric").unwrap(),v);assert!(cache.get(&c,None,None,"1.21.4","fabric").is_err());}#[test]fn checks_loader_and_version(){let v=serde_json::json!({"game_versions":["1.21.4"],"loaders":["fabric"]});assert!(compatible(&v,"1.21.4","fabric"));assert!(!compatible(&v,"1.21.4","forge"));assert!(!compatible(&v,"1.20.1","fabric"));}#[test]fn detects_conflict(){let mut m=std::collections::BTreeMap::new();m.insert("a".into(),serde_json::json!({"id":"v1","project_id":"a","dependencies":[{"dependency_type":"incompatible","project_id":"b"}]}));assert!(validate_conflicts(&m).is_ok());m.insert("b".into(),serde_json::json!({"id":"v2","project_id":"b"}));assert!(validate_conflicts(&m).is_err());}}
fn native_path(root:&Path,dir:&Path,mc:&str,parallel:bool)->R<PathBuf>{
 safe_component(mc)?;
 if !parallel{return Ok(root.join("natives").join(mc))}
 let id=dir.file_name().and_then(|n|n.to_str()).ok_or("Missing session name")?;safe_component(id)?;
 if !id.starts_with("session-"){return Err("Invalid parallel session name".into())}
 Ok(root.join("session-natives").join(id).join(mc))
}
fn launch_natives(root:&Path,dir:&Path,mc:&str,parallel:bool)->R<PathBuf>{
 let path=native_path(root,dir,mc,parallel)?;
 let rel=path.strip_prefix(root)?;let mut current=root.to_owned();
 for part in rel.components(){current.push(part.as_os_str());match fs::symlink_metadata(&current){Ok(_)=>{},Err(e) if e.kind()==std::io::ErrorKind::NotFound=>fs::create_dir(&current)?,Err(e)=>return Err(e.into())};if !plain_meta(&current)?.is_dir(){return Err("Invalid native directory".into())}}
 Ok(path)
}
#[cfg(test)]mod native_session_tests{use super::*;#[test]fn ordinary_uses_previous_cache_and_parallel_is_separate(){let d=tempfile::tempdir().unwrap();let r=d.path().join("runtime");fs::create_dir(&r).unwrap();let a=d.path().join("session-first");let b=d.path().join("session-second");let primary=launch_natives(&r,&a,"1.21.4",false).unwrap();let x=launch_natives(&r,&a,"1.21.4",true).unwrap();let y=launch_natives(&r,&b,"1.21.4",true).unwrap();assert_eq!(primary,r.join("natives/1.21.4"));assert_ne!(primary,x);assert_ne!(x,y);fs::write(x.join("native.dll"),b"a").unwrap();assert!(!primary.join("native.dll").exists());assert!(!y.join("native.dll").exists());assert!(native_path(&r,&a,"../bad",true).is_err());assert!(native_path(&r,&d.path().join("other"),"1.21.4",true).is_err());}}
pub fn launch(root:&Path,dir:&Path,ram:u32,smart_ram:bool,zgc:bool,profile:usize,apply_profile:bool,requested_core:crate::performance::CoreSettings,a:Option<&Account>,mc:&str,use_fabric:bool,use_quilt:bool,forge:bool,neo:bool,progress:impl FnMut(&str))->R<Option<std::sync::mpsc::Receiver<crate::guardian::GameExit>>> {launch_with_server(root,dir,ram,smart_ram,zgc,profile,apply_profile,requested_core,a,mc,use_fabric,use_quilt,forge,neo,0,0,None,None,None,progress)}
pub fn launch_with_server(root:&Path,dir:&Path,ram:u32,smart_ram:bool,zgc:bool,profile:usize,apply_profile:bool,requested_core:crate::performance::CoreSettings,a:Option<&Account>,mc:&str,use_fabric:bool,use_quilt:bool,forge:bool,neo:bool,active_sessions:usize,background_fps:u32,server:Option<&str>,session_source:Option<&Path>,nested:Option<crate::instances::NestedStage>,mut progress:impl FnMut(&str))->R<Option<std::sync::mpsc::Receiver<crate::guardian::GameExit>>> {let parallel_copy=active_sessions>0;let preparation_started=std::time::Instant::now();if [use_fabric,use_quilt,forge,neo].into_iter().filter(|v|*v).count()>1{return Err("Wybierz tylko jeden modloader".into())}safe_component(mc)?;let mut core=crate::performance::CoreSettings::managed();let recovery_mode=requested_core.safe_mode;core.safe_mode=recovery_mode;core.target_fps=crate::performance::normalize_target(requested_core.target_fps);let core_available=crate::performance::core_supported(mc,use_fabric);if !core_available{core.safe_mode=true;}if a.is_some_and(Account::expired){return Err("Sesja Minecraft wygasła; zaloguj się ponownie".into())}progress("Sprawdzanie konta Minecraft");let c=client()?;if let Some(account)=a{let response=auth_status(c.get("https://api.minecraftservices.com/minecraft/profile").bearer_auth(&account.token).send()?,"Minecraft Java profile")?;let profile:Value=response.json()?;if profile["id"].as_str()!=Some(account.uuid.as_str()){return Err("Minecraft session no longer matches the selected profile. Sign in again.".into())}}progress("Katalog wersji i metadane");fs::create_dir_all(root)?;fs::create_dir_all(dir)?;
 crate::guardian::preflight(root,dir,a.is_some())?;crate::guardian::ensure_game_stopped(dir)?;
 // Public loader metadata is independent of the version JSON and Java.
 // Only start after authentication and preflight. No files are changed by this task.
 let fabric_request=if use_fabric{
  let http=c.clone();let version=mc.to_owned();
  std::thread::Builder::new().name("venbu-fabric".into()).spawn(move||
   cached_fabric_profile(&http,&version).map_err(|e|e.to_string())).ok()
 }else{None};
 let entry=launch_manifest(&c,root,mc)?;let metadata_hash=s(&entry["sha1"])?;if metadata_hash.len()!=40||!metadata_hash.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid version metadata hash".into())}let metadata_file=root.join("metadata").join(format!("{metadata_hash}.json"));let meta:Value=serde_json::from_slice(&launch_json_bytes(&c,s(&entry["url"])?,&metadata_file,metadata_hash)?)?;let major=meta["javaVersion"]["majorVersion"].as_u64().unwrap_or(8);progress("Sprawdzanie Java");let runtime=java(&c,root,major)?;progress("Przygotowanie modloadera");let fabric=if forge||neo { install_forge(&c,root,mc,&runtime,neo,&meta)? }else if use_quilt {let mut url=reqwest::Url::parse("https://meta.quiltmc.org/v3/versions/loader/")?;url.path_segments_mut().map_err(|_|"Invalid Quilt URL")?.pop_if_empty().push(mc);let loaders=json(&c,url.as_str())?;let list=loaders.as_array().ok_or("Quilt unavailable")?;let version=list.iter().filter_map(|v|v["loader"]["version"].as_str()).filter(|v|!v.contains("beta")&&!v.contains("alpha")&&!v.contains("rc")).max_by_key(|v|v.split('.').take(3).map(|n|n.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>()).or_else(||list.first().and_then(|v|v["loader"]["version"].as_str())).ok_or("No Quilt loader")?;url.path_segments_mut().map_err(|_|"Invalid Quilt URL")?.push(version).push("profile").push("json");json(&c,url.as_str())?}else if use_fabric {
  match fabric_request{
   Some(task)=>task.join().map_err(|_|"Fabric profile worker stopped")??,
   None=>cached_fabric_profile(&c,mc)?
  }
 }else{serde_json::json!({"libraries":[],"arguments":{"jvm":[],"game":[]},"mainClass":meta["mainClass"]})};// Fail before expensive downloads on a known mod mismatch; repair mode remains read-only.
 if a.is_some(){
  progress("Sprawdzanie zgodności modów");
  prepare_mod_sets(dir,mc)?;

  let mut rows=if parallel_copy||recovery_mode{crate::mod_library::scan_active_root(dir)?}else{crate::mod_library::scan(dir)?};
  let foreign=rows.iter().filter(|m|m.enabled&&crate::mod_library::foreign_launcher(m)).map(|m|m.path.clone()).collect::<Vec<_>>();
  if !foreign.is_empty(){
   if !crate::mod_sets::owned_instance(dir,&crate::base()){return Err(crate::mod_library::foreign_launcher_help(dir,&foreign).into())}
   crate::guardian::ensure_game_stopped(dir)?;
   let disabled=crate::mod_library::disable_foreign_launcher(dir)?;
   progress(&format!("Wyłączono mody poprzedniego launchera (pliki zachowano): {}",disabled.join(", ")));
   rows=crate::mod_library::scan_root_cached(dir,&rows)?;
  }
  let loader=if neo{"neoforge"}else if forge{"forge"}else if use_quilt{"quilt"}else if use_fabric{"fabric"}else{"vanilla"};
  if loader!="vanilla"{let broken=crate::mod_library::unverified_active_for(&rows,loader);if !broken.is_empty(){return Err(format!("Nie można zweryfikować aktywnych modów:\n\n{}\n\nPliki zachowano. Otwórz Mody i wyłącz problematyczny JAR (ON → OFF) lub zastąp go zgodną, nieuszkodzoną kopią.",broken.join("\n\n")).into())}}
  let issues=crate::mod_library::preflight_rows(&rows,mc,loader);
  if !issues.is_empty(){return Err(format!("Konflikty aktywnych modów:\n{}",issues.join("\n")).into())}
  if loader!="vanilla"&&!recovery_mode&&!parallel_copy{progress("Automatyczna weryfikacja Venbu FPS Pack (Modrinth, sumy SHA-1)");let report=mods_with_rows(dir,mc,loader,Some(&rows),&mut progress)?;progress(&report);let updated=crate::mod_library::scan_root_cached(dir,&rows)?;let issues=crate::mod_library::preflight_rows(&updated,mc,loader);if !issues.is_empty(){return Err(format!("Konflikty paczki FPS:\n{}",issues.join("\n")).into())}}else if recovery_mode{progress("Tryb awaryjny: pominięto zmiany paczki FPS");}
 }
 progress("Fast Launch: równoległa weryfikacja bibliotek");let libs=root.join("libraries");let natives=launch_natives(root,dir,mc,parallel_copy)?;
 let (library_jobs,mut cp,native_jobs)=library_plan(&libs,&meta["libraries"],&fabric["libraries"])?;
 let jar=root.join("versions").join(mc).join(format!("{mc}.jar"));
 let game_url=s(&meta["downloads"]["client"]["url"])?;
 let game_hash=s(&meta["downloads"]["client"]["sha1"])?;
 let assets=root.join("assets");
 let index=&meta["assetIndex"];
 let id=index["id"].as_str().unwrap_or("legacy");
 safe_component(id)?;
 let ip=assets.join("indexes").join(format!("{id}.json"));
 let reuse=a.is_some()&&!recovery_mode;
 let plan_data=std::thread::scope(|scope|->R<std::sync::Arc<AssetPlan>>{
  // Use the existing JAR worker, keeping the library worker budget unchanged.
  let game=scope.spawn(||->Result<_,String>{
   download(&c,game_url,&jar,game_hash).map_err(|e|e.to_string())?;
   prepare_asset_index(&c,index,&ip,reuse).map_err(|e|format!("Indeks zasobów: {e}"))
  });
  let libraries=verify_libraries(&c,&library_jobs,active_sessions);
  let result=game.join().map_err(|_|"Game verification worker stopped")?;
  libraries?;
  Ok(result?)
 })?;
 progress("Weryfikacja bibliotek natywnych");for p in native_jobs{unpack(&p,&natives)?;}
 if !forge&&!neo || fabric["jar"].as_str().unwrap_or(mc)==mc {cp.push(jar);}
 progress("Weryfikacja i pobieranie zasobów");
 let idx=&plan_data.index;
 let jobs=&plan_data.jobs;
 static VERIFIED:std::sync::Mutex<Option<(PathBuf,std::time::Instant,HashMap<String,AssetStamp>)>>=std::sync::Mutex::new(None);
 let known=VERIFIED.lock().ok().and_then(|mut slot|slot.take())
  .filter(|(root,t,_)|root==&assets && t.elapsed().as_secs()<300 && a.is_some() && !recovery_mode);
 let since=known.as_ref().map(|x|x.1).unwrap_or_else(std::time::Instant::now);
 let mut stamps=known.map(|v|v.2).unwrap_or_else(||HashMap::with_capacity(jobs.len().min(100_000)));
 let object_root=assets.join("objects");
 let lanes=asset_scan_lanes(jobs.len(),active_sessions);
 let observed=observe_assets(&object_root,jobs,lanes)?;
 let (required,pending)=pending_assets(jobs,observed,&mut stamps);
 crate::guardian::require_download_space(&assets,required)?;
 if !pending.is_empty(){
 let completed=std::sync::atomic::AtomicUsize::new(0);let next=std::sync::atomic::AtomicUsize::new(0);let stop=std::sync::atomic::AtomicBool::new(false);
std::thread::scope(|scope|->R<()>{
 let workers=crate::performance::session_workers(crate::performance::logical_cpus(),pending.len(),crate::performance::memory().1,active_sessions);
 let mut handles=vec![];
 let (notify,finished)=std::sync::mpsc::channel::<()>();
 for _ in 0..workers{
  let signal=notify.clone();
  let c=&c;let object_root=&object_root;let pending=&pending;let next=&next;let stop=&stop;let completed=&completed;
  handles.push(scope.spawn(move||->Result<(),String>{let _signal=signal;let mut buffer=vec![0u8;65536];let mut path=PathBuf::new();loop{
   if stop.load(std::sync::atomic::Ordering::Relaxed){break}
   let i=next.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
   let Some(&index)=pending.get(i)else{break};
   let (h,size)=&jobs[index];
   set_asset_path(&mut path,object_root,h);
   if let Err(e)=download_buffered(c,||format!("https://resources.download.minecraft.net/{}/{}",&h[..2],h),&path,h,*size,&mut buffer){stop.store(true,std::sync::atomic::Ordering::Relaxed);return Err(e.to_string())}
   completed.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
  }Ok(())}));
 }
 drop(notify);
 let mut last=usize::MAX;
 while handles.iter().any(|h|!h.is_finished()){
  let done=completed.load(std::sync::atomic::Ordering::Relaxed);if done!=last{progress(&format!("VENBU_ASSETS {done}/{}",pending.len()));last=done;}
  if let Err(std::sync::mpsc::RecvTimeoutError::Disconnected)=finished.recv_timeout(std::time::Duration::from_millis(100)){break}
 }
 let mut error=None;for h in handles{match h.join(){Ok(Ok(()))=>{},Ok(Err(e))=>{error.get_or_insert(e);},Err(_)=>{stop.store(true,std::sync::atomic::Ordering::Relaxed);error.get_or_insert("Asset worker panic".into());}}}if let Some(e)=error{return Err(e.into())}progress(&format!("VENBU_ASSETS {}/{}",completed.load(std::sync::atomic::Ordering::Relaxed),pending.len()));Ok(())
})?;
 }
 if stamps.len()<=100_000 && !stamps.is_empty(){
  if let Ok(mut slot)=VERIFIED.lock(){*slot=Some((assets.clone(),since,stamps));}
 }

if idx["virtual"]==true||idx["map_to_resources"]==true {for (name,obj) in idx["objects"].as_object().ok_or("Assets missing")? {let rel=Path::new(name);if rel.components().any(|c|!matches!(c,std::path::Component::Normal(_))){return Err("Invalid asset path".into())}let h=s(&obj["hash"])?;let from=assets.join("objects").join(&h[..2]).join(h);for folder in [if idx["virtual"]==true{Some(assets.join("virtual").join(id))}else{None},if idx["map_to_resources"]==true{Some(dir.join("resources"))}else{None}].into_iter().flatten(){let to=folder.join(rel);if !to.exists(){fs::create_dir_all(to.parent().ok_or("asset parent")?)?;fs::copy(&from,to)?;}}}}// Repair validates/downloads official files without launching or touching game options/mods.
 let Some(a)=a else{progress("Sprawdzanie plików zakończone");return Ok(None)};
 if a.expired(){return Err("Sesja Minecraft wygasła; zaloguj się ponownie".into())}
 progress("Przygotowanie instancji i ustawień");let java=runtime;if core_available {progress("Weryfikacja obowiązkowego Venbu Core");install_core(dir,mc)?;}else if use_fabric||use_quilt||forge||neo{retire_other_core(dir,None)?;}let mut video_guard=None;if apply_profile&&!recovery_mode&&["1.20.6","1.21","1.21.1","1.21.2","1.21.3","1.21.4"].contains(&mc){
 let before=read_options(&dir.join("options.txt")).ok();
 optimize(dir,profile)?;
 if let Some(before)=before{video_guard=VideoGuard::capture(dir,before,profile);}
 }let classpath=std::env::join_paths(cp)?.to_string_lossy().into_owned();let vars:HashMap<&str,String>=HashMap::from([("natives_directory",natives.display().to_string()),("launcher_name","Venbu Launcher".into()),("launcher_version",env!("CARGO_PKG_VERSION").into()),("classpath",classpath),("auth_player_name",a.name.clone()),("version_name",fabric["id"].as_str().unwrap_or(mc).into()),("game_directory",dir.display().to_string()),("assets_root",assets.display().to_string()),("assets_index_name",id.into()),("auth_uuid",a.uuid.clone()),("auth_access_token",a.token.clone()),("clientid",String::new()),("auth_xuid",String::new()),("user_type","msa".into()),("version_type",entry["type"].as_str().unwrap_or("release").into()),("auth_session",format!("token:{}:{}",a.token,a.uuid)),("user_properties","{}".into()),("game_assets",if idx["virtual"]==true{assets.join("virtual").join(id).display().to_string()}else{assets.display().to_string()}),("library_directory",libs.display().to_string()),("classpath_separator",";".into())]);let expand=|x:String|expand_argument(&x,&vars);let(total,available)=crate::performance::memory();if available<4{return Err("Za mało dostępnej pamięci RAM (minimum 4 GB przed startem)".into())}let limit=crate::performance::live_limit(total,available,ram,smart_ram,active_sessions);let context_files=context_mods(dir);let plan=crate::performance::configured_plan(total,available,context_files.len(),limit,smart_ram,zgc);let learning_key=core_context(dir,context_files,mc,&fabric,profile,plan.ram,major,core);
 let use_zgc=!recovery_mode&&(zgc||crate::benchmark::gc_recommendation(&dir.join("venbu-game.log"),&learning_key,major,plan.ram,core.smart_gc&&!core.safe_mode&&core_available));
 let preferred=if core.learn_modules&&!core.safe_mode&&core_available{crate::performance::consensus_from_log(&dir.join("venbu-game.log"),&learning_key)&core.modules}else{0};
 let bg=if core_available&&!core.safe_mode&&matches!(background_fps,15|30|60){background_fps}else{0};
 let mut cap=if core_available&&!core.safe_mode{crate::guardian::CapFile::create(dir,bg).ok()}else{None};
 let mut cmd=Command::new(java);cmd.args(core.flags(profile)).arg(format!("-Dvenbu.preferred={preferred}")).arg(format!("-Dvenbu.backgroundFps={bg}")).arg("-Dvenbu.launcher=true").arg(format!("-Dvenbu.gameVersion={mc}")).arg(format!("-Dvenbu.targetFps={}",core.target_fps));if let Some(file)=&cap{cmd.arg(format!("-Dvenbu.sessionCap={}",file.name()));}
 let universal_arg=if !recovery_mode&&crate::performance::core_tier(mc,use_fabric,major)==crate::performance::CoreTier::Universal{let agent=std::path::absolute(universal_agent(root)?)?;let mut arg=std::ffi::OsString::from("-javaagent:");arg.push(agent);Some(arg)}else{None};cmd.args(universal_arg.iter());
 if smart_ram&&!recovery_mode&&!use_zgc{
  if let Some(workers)=crate::performance::concurrent_gc_workers(major,crate::performance::logical_cpus(),plan.ram,active_sessions){
   cmd.arg(format!("-XX:ParallelGCThreads={workers}"));
  }
 }
 cmd.current_dir(dir).arg(format!("-Xms{}G",plan.initial)).arg(format!("-Xmx{}G",plan.ram));cmd.args(crate::performance::jvm_flags(major,use_zgc,plan.ram));if meta["arguments"]["jvm"].is_null(){cmd.arg(format!("-Djava.library.path={}",natives.display())).arg("-cp").arg(vars["classpath"].clone());}for x in args(&meta["arguments"]["jvm"]).into_iter().chain(args(&fabric["arguments"]["jvm"])){let arg=expand(x);if !heap_size_arg(&arg){cmd.arg(arg);}}if let Some(log)=meta["logging"]["client"]["file"].as_object(){let id=log.get("id").and_then(Value::as_str).ok_or("Logging id missing")?;safe_component(id)?;let path=root.join("assets").join("log_configs").join(id);download(&c,s(&meta["logging"]["client"]["file"]["url"])?,&path,meta["logging"]["client"]["file"]["sha1"].as_str().unwrap_or(""))?;if let Some(arg)=meta["logging"]["client"]["argument"].as_str(){cmd.arg(arg.replace("${path}",&path.display().to_string()));}}cmd.arg(s(&fabric["mainClass"])?);let game_args=merged_game_args(&meta,&fabric);for x in game_args{cmd.arg(expand(x));}if let Some(address)=server{crate::servers::parse_address(address)?;if !crate::servers::supports_quickplay(mc){return Err("Quick Play wymaga Minecraft 1.20 lub nowszego".into())}cmd.arg("--quickPlayMultiplayer").arg(address);}if a.expired(){return Err("Minecraft session expired during preparation. Sign in again; downloaded files are preserved.".into())}
 let client_key=if use_fabric&&!recovery_mode{
  crate::instances::FabricClient::key(session_source.unwrap_or(dir),mc,&fabric,game_hash)
 }else{None};
 if parallel_copy&&client_key.is_some(){
  progress("GRAJ+ · sprawdzanie klienta Fabric");
  if let Some(src)=session_source{
   if client_key.as_ref().and_then(|k|k.install(dir)).is_some(){
    progress("GRAJ+ · klient Fabric z potwierdzonej sesji");
    if let Some(stage)=nested{
     if let Some(count)=stage.install(src,dir,mc){
      progress(&format!("VENBU_NESTED {count}"));
     }
    }
   }
  }
 }
 progress("Uruchamianie procesu Minecraft");let log_path=dir.join("venbu-game.log");if log_path.is_file(){rotate_game_log(&log_path,&dir.join("venbu-game.previous.log"))?;}let log=fs::File::create(&log_path)?;
 let mut log=log;use std::io::Write;writeln!(log,"VENBU_CONTEXT {learning_key}")?;
writeln!(log,"VENBU_GC {}",if use_zgc&&major>=21&&plan.ram>=4{"ZGC"}else{"G1"})?;writeln!(log,"VENBU_STARTUP_SAFE_MODE {recovery_mode}")?;writeln!(log,"VENBU_PREPARATION_MS {}",preparation_started.elapsed().as_millis())?;writeln!(log,"VENBU_HEAP_MIB initial={} max={} smart={smart_ram}",plan.initial*1024,plan.ram*1024)?;log.flush()?;
 quiet_game_command(&mut cmd);
 cmd.stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log));
 let recovery=cmd.get_args().any(|a|a.to_string_lossy().starts_with("-XX:ParallelGCThreads="))||universal_arg.is_some()||(core_available&&core.recover_start&&!core.safe_mode&&(core.metrics||(profile==0&&core.modules!=0)));
 let mut child=cmd.spawn()?;if let Err(e)=crate::guardian::record_game_process(&child,dir){let _=child.kill();let _=child.wait();return Err(e)}progress("Sprawdzanie startu procesu gry");
 match wait_for_game_window(&mut child,&log_path,&mut progress).unwrap_or(GameStartup::Pending){
  GameStartup::Ready=>{if let Some(g)=video_guard.as_mut(){g.armed=false;}if !parallel_copy{if let Some(key)=client_key{key.confirm();}}},
  GameStartup::Pending=>{if let Some(g)=video_guard.as_mut(){g.armed=false;}progress("Proces Minecraft nadal działa; nie potwierdzono responsywnego okna. Sesja pozostaje monitorowana.");return Ok(Some(crate::guardian::monitor_with_heap(child,dir.to_owned(),cap,plan.ram)))},
  GameStartup::Exited(exit)=>{
  if let Some(mut g)=video_guard.take(){g.restore()?;}
  if exit.success()||!recovery||crate::diagnostics::known_loader_resolution_failure(&log_path){return Err(format!("Minecraft zakończył proces podczas startu ({exit}). {} Log: {}",crate::diagnostics::inspect(dir).unwrap_or_default(),log_path.display()).into())}
  let mut safe=core;safe.safe_mode=true;
  cap=None;let mut retry=Command::new(cmd.get_program());retry.current_dir(dir).args(safe.flags(profile)).arg("-Dvenbu.preferred=0");
  retry.args(crate::performance::jvm_flags(major,false,plan.ram));retry.args(cmd.get_args().skip(core.flags(profile).len()+1).filter(|arg|!arg.to_string_lossy().starts_with("-XX:ParallelGCThreads=")&&!arg.to_string_lossy().starts_with("-Dvenbu.sessionCap=")&&!arg.to_string_lossy().starts_with("-Dvenbu.backgroundFps=")&&!matches!(arg.to_str(),Some("-XX:+UseZGC"|"-XX:+ZGenerational"|"-XX:+UseG1GC"))&&universal_arg.as_ref().is_none_or(|owned|*arg!=owned.as_os_str())));drop(cmd);
  let first_diagnostic=crate::diagnostics::inspect(dir).unwrap_or_default();
  let failed=dir.join(format!("venbu-game.failed-start-{}.log",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()));
  fs::rename(&log_path,&failed)?;
  let mut log=fs::File::create(&log_path)?;writeln!(log,"VENBU_SAFE_RETRY early_exit={exit}")?;
  writeln!(log,"VENBU_STARTUP_SAFE_MODE true")?;
  quiet_game_command(&mut retry);
  retry.stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log));
  progress("Ponowny start z wyłączonymi optymalizacjami Core (jedna próba)");
  child=retry.spawn()?;if let Err(e)=crate::guardian::record_game_process(&child,dir){let _=child.kill();let _=child.wait();return Err(e)}
  match wait_for_game_window(&mut child,&log_path,&mut progress).unwrap_or(GameStartup::Pending){
   GameStartup::Ready=>{},
   GameStartup::Exited(exit)=>return Err(format!("Start w trybie awaryjnym też zakończony ({exit}).\nPierwsza próba: {first_diagnostic}\nPonowna próba: {}\nLogi: {} oraz {}",crate::diagnostics::inspect(dir).unwrap_or_default(),failed.display(),log_path.display()).into()),
   GameStartup::Pending=>{progress("Tryb awaryjny: proces nadal działa; nie potwierdzono responsywnego okna.");return Ok(Some(crate::guardian::monitor_with_heap(child,dir.to_owned(),cap,plan.ram)))}
  }
 }
 }
 Ok(Some(crate::guardian::monitor_with_heap(child,dir.to_owned(),cap,plan.ram)))
}
fn quiet_game_command(cmd:&mut Command){
 cmd.stdin(Stdio::null());
 #[cfg(windows)]{use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
}
enum GameStartup{Ready,Exited(std::process::ExitStatus),Pending}
fn wait_for_game_window(child:&mut std::process::Child,log_path:&Path,progress:&mut impl FnMut(&str))->R<GameStartup>{
 use std::time::{Duration,Instant};
 let start=Instant::now();let mut last_report=0;let mut consecutive=0;let mut last_log_check=Instant::now();let mut startup_buffer=Vec::new();let mut seen=0u8;
 loop{
  if let Some(exit)=child.try_wait()?{return Ok(GameStartup::Exited(exit))}
  consecutive=if crate::guardian::game_window_ready(child.id()){consecutive+1}else{0};
  if consecutive>=3{
   let _=startup_fatal_log(log_path,&mut startup_buffer,&mut seen,progress);
   return Ok(GameStartup::Ready)
  }
  if last_log_check.elapsed()>=Duration::from_millis(500){last_log_check=Instant::now();if startup_fatal_log(log_path,&mut startup_buffer,&mut seen,progress){
   progress("Krytyczna awaria wątku gry przed otwarciem okna; zachowywanie logu");
   // Only the freshly spawned child, before a responsive game window exists.
   if let Some(exit)=child.try_wait()?{return Ok(GameStartup::Exited(exit))}
   if child.kill().is_ok(){return Ok(GameStartup::Exited(child.wait()?))}
   if let Some(exit)=child.try_wait()?{return Ok(GameStartup::Exited(exit))}
   return Ok(GameStartup::Pending)
  }}
  let elapsed=start.elapsed().as_secs();
  if elapsed>=120{
   // Include the last second of log output without inferring readiness from it.
   let _=startup_fatal_log(log_path,&mut startup_buffer,&mut seen,progress);
   if let Some(exit)=child.try_wait()?{return Ok(GameStartup::Exited(exit))}
   return Ok(GameStartup::Pending)
  }
  if elapsed>=last_report+5{last_report=elapsed;progress(&format!("Oczekiwanie na okno Minecraft ({elapsed}/120 s)…"));}
  std::thread::sleep(Duration::from_millis(250));
 }
}
fn fatal_startup_text(log:&str)->bool{
 // Do not mistake ordinary compatibility warnings or a worker error for a
 // fatal exception in Minecraft's main/render thread.
 for line in log.lines(){
  if line.contains("Uncaught exception in thread \"Render thread\"")||line.contains("Uncaught exception in thread \"main\""){return true}
  if line.trim_start().starts_with("Exception in thread \"main\"")||line.trim_start().starts_with("Exception in thread \"Render thread\""){return true}
 }
 false
}
// Emit only indexed milestones, never chat, identity, raw log text or file paths.
pub const GAME_MARKERS:[(&str,&str,&str);6]=[
 ("Loading Minecraft ","Start Fabric","Fabric started"),
 (" mods:","Lista modów","Mod list"),
 ("SpongePowered MIXIN Subsystem","Start Mixin","Mixin started"),
 ("Vanilla bootstrap took ","Inicjalizacja Minecraft zakończona","Vanilla bootstrap finished"),
 ("Backend library: LWJGL","Start grafiki LWJGL","LWJGL started"),
 ("Reloading ResourceManager","Ładowanie zasobów","Resource loading")
];
fn game_markers(log:&str,seen:&mut u8,progress:&mut impl FnMut(&str)){
 for (i,(needle,_,_)) in GAME_MARKERS.iter().enumerate(){
  if *seen&(1<<i)!=0{continue}
  if log.lines().any(|line|line.contains(*needle)&&(i!=1||line.contains("Loading "))){
   *seen|=1<<i;
   progress(&format!("VENBU_MARK {i}"));
  }
 }
}
fn startup_fatal_log(path:&Path,b:&mut Vec<u8>,seen:&mut u8,progress:&mut impl FnMut(&str))->bool{
 use std::io::{Read,Seek,SeekFrom};
 let Ok(mut f)=fs::File::open(path)else{return false};let Ok(meta)=f.metadata()else{return false};
 if f.seek(SeekFrom::Start(meta.len().saturating_sub(256*1024))).is_err(){return false}
 b.clear();if f.take(256*1024).read_to_end(b).is_err(){return false}
 let text=String::from_utf8_lossy(b);
 game_markers(&text,seen,progress);
 fatal_startup_text(&text)
}
#[cfg(test)]mod startup_fatal_tests{use super::*;#[test]fn render_failure_distinct_from_warnings(){assert!(fatal_startup_text("  <log4j:Message><![CDATA[Uncaught exception in thread \"Render thread\"]]></log4j:Message>"));assert!(fatal_startup_text("Exception in thread \"main\" java.lang.RuntimeException"));assert!(!fatal_startup_text("WARN @Redirect conflict; ClassNotFoundException"));assert!(!fatal_startup_text("Uncaught exception in thread \"Worker-1\""));}}
fn context_mods(dir:&Path)->Vec<String>{
 let mut mods=Vec::new();
 if let Ok(entries)=fs::read_dir(dir.join("mods")){for e in entries.flatten(){if crate::mod_library::active_name(&e.file_name().to_string_lossy()){if let Ok(m)=plain_meta(&e.path()){if m.is_file(){mods.push(format!("{}:{}:{:?}",e.file_name().to_string_lossy(),m.len(),m.modified().ok()));}}}}}
 mods.sort_unstable();mods
}
fn core_context(dir:&Path,mods:Vec<String>,mc:&str,loader:&Value,profile:usize,ram:u32,major:u64,core:crate::performance::CoreSettings)->String{
 let mut h=Sha1::new();
 let cpu=std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default();
 let total=crate::performance::memory().0;
 h.update(format!("{}|{mc}|{}|{profile}|{ram}|{major}|{cpu}|{total}|{}|{:?}|{}",env!("CARGO_PKG_VERSION"),loader["id"],crate::performance::logical_cpus(),core.flags(profile),core.target_fps));
for m in mods{h.update(m.as_bytes());h.update([0]);}for name in ["options.txt","optionsof.txt","config/sodium-options.json","optionsshaders.txt"]{let path=dir.join(name);if plain_meta(&path).is_ok_and(|m|m.is_file()&&m.len()<=2*1024*1024){if let Ok(hash)=file_hash(&path){h.update(name.as_bytes());h.update(hash.as_bytes());}}}format!("{:x}",h.finalize())
}

fn universal_agent(root:&Path)->R<PathBuf>{
 let bytes=include_bytes!("../core/build/libs/venbu-universal-agent.jar");
 let dir=root.join("venbu-universal");fs::create_dir_all(&dir)?;
 if !plain_meta(&dir)?.is_dir(){return Err("Invalid universal Core directory".into())}
 let path=dir.join(format!("agent-{}.jar",core_digest(bytes)));
 if plain_meta(&path).is_ok_and(|m|m.is_file()&&m.len()==bytes.len() as u64)&&fs::read(&path).is_ok_and(|data|data.as_slice()==bytes){return Ok(path)}
 use std::io::Write;
 let mut tmp=tempfile::NamedTempFile::new_in(&dir)?;tmp.write_all(bytes)?;tmp.as_file().sync_all()?;
 if fs::symlink_metadata(&path).is_ok()&&!plain_meta(&path)?.is_file(){return Err("Invalid universal Core file".into())}
 tmp.persist(&path)?;Ok(path)
}
fn install_core(dir:&Path,mc:&str)->R<()> {
 safe_component(mc)?;
 if mc=="1.21.4"{
  return install_core_bytes(dir,mc,include_bytes!("../core/build/libs/venbu-core-1.5.8.jar"),"venbu-core-0.3.0.jar")
 }
 let exe=std::env::current_exe()?;let core_dir=crate::updater::core_directory(&exe)?;
 let name=format!("venbu-core-{mc}.jar");
 let path=core_dir.join(&name);
 if !path.is_file(){return Err(format!("Brakuje obowiązkowego Core dla {mc}. Napraw instalację Venbu.").into())}
 if !plain_meta(&path)?.is_file()||fs::metadata(&path)?.len()>32*1024*1024{return Err("Venbu Core JAR too large".into())}
 install_core_bytes(dir,mc,&fs::read(path)?,&name)
}
fn core_metadata(bytes:&[u8])->R<Value>{
 let mut archive=zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
 let entry=archive.by_name("fabric.mod.json")?;
 let metadata=read_limited_json(entry,1048576)?;
 Ok(metadata)
}
fn core_digest(bytes:&[u8])->String{format!("{:x}",sha2::Sha256::digest(bytes))}
fn core_receipt(dir:&Path,bytes:&[u8])->PathBuf{dir.join(format!("{}.receipt",core_digest(bytes)))}
fn write_core_receipt(dir:&Path,bytes:&[u8],name:&str)->R<()>{
 use std::io::Write;
 let p=core_receipt(dir,bytes);
 if p.exists(){if fs::read_to_string(&p)?!=name{return Err("Core receipt mismatch".into())}return Ok(())}
 let mut f=fs::OpenOptions::new().create_new(true).write(true).open(p)?;f.write_all(name.as_bytes())?;f.sync_all()?;Ok(())
}
// Only retire previously managed copies, never arbitrary imported mods. Keep the old bytes for rollback.
fn retire_other_core(dir:&Path,expected:Option<&str>)->R<()>{
 let managed=dir.join("venbu-core-managed");
 let rows=crate::mod_library::scan_active_root(dir)?;
 let mut retire=Vec::new();
 for row in rows.iter().filter(|r|r.enabled&&r.ids.contains("venbu_core")&&Some(r.name.as_str())!=expected){
  if !plain_meta(&row.path)?.is_file()||fs::metadata(&row.path)?.len()>32*1024*1024{return Err("Invalid installed Core file".into())}
  let bytes=fs::read(&row.path)?;
  let receipt=core_receipt(&managed,&bytes);
  if !plain_meta(&managed).is_ok_and(|m|m.is_dir())||!plain_meta(&receipt).is_ok_and(|m|m.is_file()&&m.len()<=256)||fs::read_to_string(&receipt).ok().as_deref()!=Some(row.name.as_str()){
   return Err(format!("Znaleziono niezależny Venbu Core: {}. Przenieś ten plik poza mods; Venbu nie zmieni go automatycznie.",row.name).into())
  }
  retire.push(row.path.clone());
 }
 if retire.is_empty(){return Ok(())}
 let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
 let backup=managed.join(format!("retired-{stamp}"));fs::create_dir(&backup)?;
 let mut moved=Vec::new();
 for src in retire{
  let dst=backup.join(src.file_name().ok_or("Invalid Core name")?);
  if let Err(e)=fs::rename(&src,&dst){
   for (old,new) in moved.into_iter().rev(){let _=fs::rename(new,old);}
   return Err(e.into())
  }
  moved.push((src,dst));
 }
 Ok(())
}
fn install_core_bytes(dir:&Path,mc:&str,bytes:&[u8],name:&str)->R<()>{
 use std::io::Write;
 safe_component(name)?;
 let meta=core_metadata(bytes)?;
 if meta["id"]!="venbu_core"||meta["depends"]["minecraft"]!=mc{return Err("Niekompatybilny Venbu Core".into())}
 let mods=dir.join("mods");let managed=dir.join("venbu-core-managed");fs::create_dir_all(&mods)?;fs::create_dir_all(&managed)?;if !plain_meta(&mods)?.is_dir()||!plain_meta(&managed)?.is_dir(){return Err("Nieprawidłowy katalog Core".into())}
 let dest=mods.join(name);
 retire_other_core(dir,Some(name))?;
 let old=if dest.exists(){
  if !plain_meta(&dest)?.is_file()||fs::metadata(&dest)?.len()>32*1024*1024{return Err("Invalid installed Core file".into())}
  let old=fs::read(&dest)?;
  if old==bytes{write_core_receipt(&managed,bytes,name)?;return Ok(())}
  if fs::read_to_string(core_receipt(&managed,&old)).ok().as_deref()!=Some(name){return Err("Istniejący Venbu Core nie jest zarządzany przez tę wersję. Przenieś go poza mods, aby zachować kopię.".into())}
  Some(old)
 }else{None};
 let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
 let stage=managed.join(format!(".core-{}-{stamp}.part",std::process::id()));
 let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&stage)?;
 if let Err(err)=f.write_all(bytes).and_then(|_|f.sync_all()){drop(f);let _=fs::remove_file(stage);return Err(err.into())}drop(f);
 let backup=managed.join(format!("backup-{stamp}-{name}"));
 let result=(||->R<()>{
  write_core_receipt(&managed,bytes,name)?;
  if old.is_some(){fs::rename(&dest,&backup)?;}
  if let Err(err)=fs::rename(&stage,&dest){if old.is_some(){let _=fs::rename(&backup,&dest);}return Err(err.into())}
  Ok(())
 })();if result.is_err(){let _=fs::remove_file(&stage);}result
}
#[cfg(test)]mod core_install_tests{
 use super::*;
 fn jar(mc:&str,version:&str)->Vec<u8>{
  use std::io::Write;
  let mut z=zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
  z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();
  z.write_all(&serde_json::to_vec(&serde_json::json!({"id":"venbu_core","version":version,"depends":{"minecraft":mc}})).unwrap()).unwrap();
  z.finish().unwrap().into_inner()
 }
 #[test]fn managed_core_switch_preserves_previous(){
  let d=tempfile::tempdir().unwrap();
  let first=jar("1.21.4","1");let second=jar("1.21.3","2");
  install_core_bytes(d.path(),"1.21.4",&first,"venbu-core-0.3.0.jar").unwrap();
  install_core_bytes(d.path(),"1.21.3",&second,"venbu-core-1.21.3.jar").unwrap();
  assert!(!d.path().join("mods/venbu-core-0.3.0.jar").exists());
  assert_eq!(fs::read(d.path().join("mods/venbu-core-1.21.3.jar")).unwrap(),second);
  let retired=fs::read_dir(d.path().join("venbu-core-managed")).unwrap().flatten().find(|e|e.file_name().to_string_lossy().starts_with("retired-")).unwrap();
  assert_eq!(fs::read(retired.path().join("venbu-core-0.3.0.jar")).unwrap(),first);
  retire_other_core(d.path(),None).unwrap();
  assert!(!d.path().join("mods/venbu-core-1.21.3.jar").exists());
 }
 #[test]fn never_retire_unmanaged_core(){
  let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();
  let bytes=jar("1.21.4","1");let external=mods.join("external.jar");fs::write(&external,&bytes).unwrap();
  assert!(retire_other_core(d.path(),None).is_err());assert_eq!(fs::read(external).unwrap(),bytes);
 }
 #[test]fn managed_update_and_version_check(){
  let dir=std::env::temp_dir().join(format!("venbu-core-test-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  fs::create_dir_all(&dir).unwrap();
  let a=jar("1.21.4","1");let b=jar("1.21.4","2");
  assert!(install_core_bytes(&dir,"1.21.3",&a,"venbu-core-0.3.0.jar").is_err());
  install_core_bytes(&dir,"1.21.4",&a,"venbu-core-0.3.0.jar").unwrap();
  install_core_bytes(&dir,"1.21.4",&b,"venbu-core-0.3.0.jar").unwrap();
  assert_eq!(fs::read(dir.join("mods/venbu-core-0.3.0.jar")).unwrap(),b);
  assert!(fs::read_dir(dir.join("venbu-core-managed")).unwrap().flatten().any(|e|e.file_name().to_string_lossy().starts_with("backup-")));
  fs::remove_dir_all(dir).unwrap();
 }
}
// Official installer UI fallback supports installers without a headless client flag.
fn install_forge(c:&reqwest::blocking::Client,root:&Path,mc:&str,java:&Path,neo:bool,meta:&Value)->R<Value>{
 let (base,artifact,version)=if neo && mc!="1.20.1" {
  let nums:Vec<_>=mc.split('.').collect();if nums.len()<2||nums[0]!="1"||nums.iter().any(|n|n.parse::<u32>().is_err()){return Err("NeoForge: unsupported version numbering".into())}
  let prefix=format!("{}.{}.",nums[1],nums.get(2).unwrap_or(&"0"));
  let xml=c.get("https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml").send()?.error_for_status()?.text()?;
  let ver=xml.split("<version>").skip(1).filter_map(|v|v.split("</version>").next()).filter(|v|v.starts_with(&prefix)&&!v.contains('-')).last().ok_or("No stable NeoForge for this version")?.to_owned();
  ("https://maven.neoforged.net/releases/net/neoforged/neoforge","neoforge",ver)
 }else if neo { ("https://maven.neoforged.net/releases/net/neoforged/forge","forge","1.20.1-47.1.106".to_owned()) }else{
 let promos=json(c,"https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")?;let v=promos["promos"][format!("{mc}-recommended")].as_str().or_else(||promos["promos"][format!("{mc}-latest")].as_str()).ok_or("Forge unavailable")?;
 ("https://maven.minecraftforge.net/net/minecraftforge/forge","forge",format!("{mc}-{v}"))};
 let url=format!("{base}/{version}/{artifact}-{version}-installer.jar");let installer=root.join("installers").join(format!("{artifact}-{version}-installer.jar"));let hash=c.get(format!("{url}.sha1")).send()?.error_for_status()?.text()?;download(c,&url,&installer,hash.trim())?;
 let (id,profile)={let mut z=zip::ZipArchive::new(fs::File::open(&installer)?)?;let p:Value=serde_json::from_reader(std::io::BufReader::new(z.by_name("install_profile.json")?))?;let v:Value=if p.get("versionInfo").is_some(){p["versionInfo"].clone()}else{serde_json::from_reader(std::io::BufReader::new(z.by_name("version.json")?))?};(s(&v["id"])?.to_owned(),v)};
 safe_component(&id)?;
 let target=root.join("versions").join(&id).join(format!("{id}.json"));if target.is_file(){let installed:Value=serde_json::from_slice(&fs::read(&target)?)?;if installed["id"]==profile["id"]{return Ok(installed)}}
 let vanilla=root.join("versions").join(mc);fs::create_dir_all(&vanilla)?;fs::write(vanilla.join(format!("{mc}.json")),serde_json::to_vec(meta)?)?;download(c,s(&meta["downloads"]["client"]["url"])?,&vanilla.join(format!("{mc}.jar")),s(&meta["downloads"]["client"]["sha1"])?)?;
 let profiles=root.join("launcher_profiles.json");if !profiles.exists(){fs::write(profiles,b"{\"profiles\":{}}")?;}
 let status=Command::new(java).arg("-jar").arg(&installer).arg("--installClient").arg(root).status()?;
 if !status.success()||!target.is_file(){let _=Command::new(java).arg("-jar").arg(&installer).status()?;}if !target.is_file(){return Err(format!("Installer did not finish. Open {} and select Install client, directory: {}",installer.display(),root.display()).into())}
 let installed:Value=serde_json::from_slice(&fs::read(target)?)?;if installed["id"]!=profile["id"]{return Err("Unexpected installed profile".into())}Ok(installed)
}

#[cfg(test)] mod compatibility_tests {use super::*;#[test]fn maven_classifier_extension(){assert_eq!(maven("a.b:c:1:win@zip").unwrap(),"a/b/c/1/c-1-win.zip");}#[test]fn legacy_quoted(){assert_eq!(legacy_args("--name \"two words\" --demo"),vec!["--name","two words","--demo"]);}#[test]fn loader_overrides(){let a=serde_json::json!([{"name":"a:b:1"},{"name":"a:b:1:natives"}]);let b=serde_json::json!([{"name":"a:b:2"}]);let v=merged_libraries(&a,&b);assert_eq!(v.len(),2);assert_eq!(v[0]["name"],"a:b:2");}}

fn safe_component(s:&str)->R<()> {
 let stem=s.split('.').next().unwrap_or("").to_ascii_uppercase();
 let reserved=matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL")||((stem.starts_with("COM")||stem.starts_with("LPT"))&&stem.len()==4&&matches!(stem.as_bytes()[3],b'1'..=b'9'));
 if reserved||s.len()>255||s.is_empty()||s=="."||s==".."||s.ends_with('.')||!s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'.'|b'_'|b'-'|b'+')) {return Err("Invalid path component".into())}
 Ok(())
}
fn safe_relative(s:&str)->R<&Path>{
 if s.is_empty()||s.split('/').any(|p|safe_component(p).is_err()){return Err("Invalid library path".into())}
 let p=Path::new(s);if p.components().any(|c|!matches!(c,std::path::Component::Normal(_))){return Err("Invalid library path".into())}Ok(p)
}
// Expand placeholders in one pass. Inserted values must never be treated as
// more placeholders (e.g. a folder name containing literal ${auth_uuid}).
fn heap_size_arg(arg:&str)->bool{["-Xmx","-Xms","-XX:MaxHeapSize=","-XX:InitialHeapSize=","-XX:MinHeapSize=","-XX:SoftMaxHeapSize="].iter().any(|prefix|arg.starts_with(prefix))}
#[cfg(test)]mod heap_argument_tests{use super::*;#[test]fn metadata_cannot_override_heap_limit(){for a in ["-Xmx7G","-Xms4G","-XX:MaxHeapSize=7000000000","-XX:InitialHeapSize=1G","-XX:MinHeapSize=1G","-XX:SoftMaxHeapSize=2G"]{assert!(heap_size_arg(a));}assert!(!heap_size_arg("-XX:+UseG1GC"));assert!(!heap_size_arg("-Dfoo=-Xmx7G"));}}
fn expand_argument(input:&str,vars:&HashMap<&str,String>)->String{
 let Some(_)=input.find("${")else{return input.to_owned()};
 let mut out=String::with_capacity(input.len());let mut rest=input;
 while let Some(start)=rest.find("${"){
  out.push_str(&rest[..start]);
  let field=&rest[start+2..];
  let Some(end)=field.find('}')else{out.push_str(&rest[start..]);return out};
  if let Some(value)=vars.get(&field[..end]){out.push_str(value)}else{out.push_str(&rest[start..start+end+3]);}
  rest=&field[end+1..];
 }
 out.push_str(rest);out
}
// A legacy loader's complete argument string supersedes the vanilla legacy string.
fn merged_game_args(meta:&Value,loader:&Value)->Vec<String>{
 if let Some(old)=loader["minecraftArguments"].as_str(){return legacy_args(old)}
 let mut a=if let Some(old)=meta["minecraftArguments"].as_str(){legacy_args(old)}else{args(&meta["arguments"]["game"])};
 a.extend(args(&loader["arguments"]["game"]));a
}
#[cfg(test)]mod launch_compat_tests{
 use super::*;
 #[test]fn reserved_devices(){for name in ["CON","nul.jar","COM1.txt","LPT9","aux.zip"]{assert!(safe_component(name).is_err());}assert!(safe_component("com10.jar").is_ok());}
 #[test]fn safe_paths(){assert!(safe_relative("org/example/1.0/example-1.0.jar").is_ok());for x in ["../bad.jar","C:/bad.jar","/bad.jar","a\\b.jar","a//b.jar","a/../b.jar","a./b.jar"]{assert!(safe_relative(x).is_err(),"{x}");}}
 #[test]fn loader_legacy_replaces(){let m=serde_json::json!({"minecraftArguments":"--username vanilla"});let l=serde_json::json!({"minecraftArguments":"--username loader","arguments":{"game":["--extra"]}});assert_eq!(merged_game_args(&m,&l),vec!["--username","loader"]);}
 #[test]
 fn legacy_empty_arguments_reach_the_game() {
     let args = serde_json::json!({"minecraftArguments": r#""""#});
     assert_eq!(merged_game_args(&args, &Value::Null), [""]);
     let loader = serde_json::json!({"minecraftArguments": r#"--name ""  "" --dir "C:\Game Files" pre" two"post "" "#});
     assert_eq!(merged_game_args(&args, &loader), ["--name", "", "", "--dir", r"C:\Game Files", "pre twopost", ""]);
     assert!(legacy_args("  \t\n").is_empty());
 }
 #[test]fn placeholders_are_expanded_once(){
  let vars=HashMap::from([("game_directory","C:/games/${auth_uuid}".to_owned()),("auth_uuid","123".to_owned())]);
  assert_eq!(expand_argument("${game_directory} ${auth_uuid} ${unknown}",&vars),"C:/games/${auth_uuid} 123 ${unknown}");
  assert_eq!(expand_argument("unclosed ${abc",&vars),"unclosed ${abc");
 }
 #[test]fn distinct_library_extensions_are_preserved(){
  let a=serde_json::json!([{"name":"a:b:1"},{"name":"a:b:1@zip"}]);
  let b=serde_json::json!([{"name":"a:b:2@jar"}]);
  let result=merged_libraries(&a,&b);assert_eq!(result.len(),2);assert_eq!(result[0]["name"],"a:b:2@jar");assert_eq!(result[1]["name"],"a:b:1@zip");
 }
 #[test]fn modern_appends(){let m=serde_json::json!({"arguments":{"game":["--a","1"]}});let l=serde_json::json!({"arguments":{"game":["--b","2"]}});assert_eq!(merged_game_args(&m,&l),vec!["--a","1","--b","2"]);}
}

fn prepare_mod_sets(dir:&Path,mc:&str)->R<()>{
 let sets=crate::mod_sets::folders(dir)?;if sets.is_empty(){return Ok(())}
 let imports=crate::base().join("imports");
 if crate::mod_sets::owned_import(dir,&imports){if let Some(chosen)=crate::mod_sets::auto_choice(dir,mc)?{crate::mod_sets::activate(dir,&chosen,&imports)?;return Ok(())}}
 Err("Znaleziono zestawy modów w podfolderach. Otwórz MODY i wybierz właściwy zestaw przed uruchomieniem gry lub instalacją paczki FPS.".into())
}

fn rotate_game_log(current:&Path,previous:&Path)->R<()>{
 if !plain_meta(current)?.is_file(){return Err("Nieprawidłowy log gry".into())}
 if previous.exists(){if !plain_meta(previous)?.is_file(){return Err("Nieprawidłowy poprzedni log gry".into())}fs::remove_file(previous)?;}
 fs::rename(current,previous)?;Ok(())
}
#[cfg(test)]mod fast_asset_tests{use super::*;
 #[test]fn size_conflicts_and_deduplication(){let h="0123456789012345678901234567890123456789";let good=serde_json::json!({"a":{"hash":h},"b":{"hash":h,"size":42}});assert_eq!(asset_jobs(good.as_object().unwrap()).unwrap(),vec![(h.to_owned(),Some(42))]);let bad=serde_json::json!({"a":{"hash":h,"size":1},"b":{"hash":h,"size":2}});assert!(asset_jobs(bad.as_object().unwrap()).is_err());}
 #[test]fn log_rotation_preserves_bytes(){let d=tempfile::tempdir().unwrap();let now=d.path().join("current");let old=d.path().join("old");fs::write(&now,b"new").unwrap();fs::write(&old,b"old").unwrap();rotate_game_log(&now,&old).unwrap();assert!(!now.exists());assert_eq!(fs::read(old).unwrap(),b"new");}
}

#[cfg(test)]mod account_session_tests{use super::*;
 #[test]fn renewal_threshold_requires_refresh_credential(){
  let mut a=Account{name:"Test".into(),uuid:"a".repeat(32),token:"dummy".into(),expires:std::time::Instant::now()+std::time::Duration::from_secs(3600),refresh_token:Some("dummy-renew".into())};
  assert!(a.renewable()&&!a.needs_refresh()&&!a.expired());
  a.expires=std::time::Instant::now()+std::time::Duration::from_secs(60);
  assert!(a.needs_refresh()&&!a.expired());
  a.expires=std::time::Instant::now();
  assert!(a.needs_refresh()&&a.expired());
  a.refresh_token=None;
  assert!(!a.renewable()&&!a.needs_refresh());
 }
}

#[derive(Clone,Debug)]
pub struct ModSearchHit{pub project:String,pub title:String,pub author:String,pub description:String,pub downloads:u64, pub icon_url:Option<String>, pub icon_rgba:Option<Vec<u8>>}
pub fn search_mods(query:&str,mc:&str,loader:&str,offset:usize)->R<Vec<ModSearchHit>>{
 if loader=="vanilla"{return Err("Select a mod loader first".into())}
 if query.len()>256||offset>1000{return Err("Search limit exceeded".into())}
 let c=client()?;let mut url=reqwest::Url::parse("https://api.modrinth.com/v2/search")?;
 let facets=serde_json::json!([["project_type:mod"],[format!("versions:{mc}")],[format!("categories:{loader}")]]).to_string();
 url.query_pairs_mut().append_pair("query",query).append_pair("facets",&facets).append_pair("limit","12").append_pair("offset",&offset.to_string());
 let mut bytes=Vec::new();c.get(url).send()?.error_for_status()?.take(2*1024*1024+1).read_to_end(&mut bytes)?;if bytes.len()>2*1024*1024{return Err("Search response too large".into())}
 let v:Value=serde_json::from_slice(&bytes)?;
 let mut hits=parse_search_hits(&v)?;
 // Optional icons: use only the Modrinth CDN, no redirects, short timeouts.
 let icons=reqwest::blocking::Client::builder().user_agent(concat!("VenbuLauncher/",env!("CARGO_PKG_VERSION"))).connect_timeout(std::time::Duration::from_secs(2)).timeout(std::time::Duration::from_secs(4)).redirect(reqwest::redirect::Policy::none()).build()?;
 std::thread::scope(|scope|{
  for batch in hits.chunks_mut(4){
   let mut tasks=Vec::new();for hit in batch{let icons=&icons;tasks.push(scope.spawn(move||{hit.icon_rgba=hit.icon_url.as_deref().and_then(|u|thumbnail(icons,u).ok());}));}
   for task in tasks{let _=task.join();}
  }
 });
 Ok(hits)
}
fn parse_search_hits(v:&Value)->R<Vec<ModSearchHit>>{
 let mut hits=Vec::new();
 for h in v["hits"].as_array().ok_or("Invalid Modrinth search response")?.iter().take(12){
  let project=s(&h["project_id"])?;if project.is_empty()||project.len()>80||!project.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'){continue}
  let bounded=|k:&str,n:usize|h[k].as_str().unwrap_or("").chars().filter(|c|!c.is_control()).take(n).collect::<String>();
  hits.push(ModSearchHit{project:project.into(),title:bounded("title",100),author:bounded("author",60),description:bounded("description",240),downloads:h["downloads"].as_u64().unwrap_or(0),icon_url:h["icon_url"].as_str().filter(|u|valid_icon_url(u)).map(str::to_owned),icon_rgba:None});
 }Ok(hits)
}
#[cfg(test)]mod search_tests{use super::*;#[test]fn safe_search_results(){let v=serde_json::json!({"hits":[{"project_id":"Abc123","title":"Sodium","description":"Example"},{"project_id":"../bad","title":"Bad"}]});let hits=parse_search_hits(&v).unwrap();assert_eq!(hits.len(),1);assert_eq!(hits[0].title,"Sodium");}}

pub fn check_mod_updates(dir:&Path,mc:&str,loader:&str)->R<String>{
 let c=client()?;let rows=crate::mod_library::scan(dir)?;
 let known=installed_versions(&c,&rows)?;
 let mut found=Vec::new();
 for (project,old) in known.iter().take(100){
  if let Some(new)=project_versions(&c,project,mc,loader)?.first(){
   if new["id"]!=old["id"]&&new["date_published"].as_str().zip(old["date_published"].as_str()).is_some_and(|(a,b)|a>b){
    found.push(format!("{}: {} -> {}",project,old["version_number"].as_str().unwrap_or("?"),new["version_number"].as_str().unwrap_or("?")));
   }
  }
 }
 if found.is_empty(){Ok(format!("No newer compatible releases found for {} identified projects. Unrecognized mods were not checked.",known.len().min(100)))}
 else{Ok(format!("Updates available ({}). Existing files unchanged.\n{}",found.len(),found.join("\n")))}
}

fn reverse_update_compatible(known:&std::collections::BTreeMap<String,Value>,project:&str,old:&Value,new:&Value)->bool{
 for (other,v) in known{if other==project{continue}
  for dep in v["dependencies"].as_array().into_iter().flatten(){
   if dep["dependency_type"]!="required"{continue}
   if let Some(exact)=dep["version_id"].as_str(){
    if (dep["project_id"].as_str()==Some(project)||old["id"].as_str()==Some(exact))&&new["id"].as_str()!=Some(exact){return false}
   }
  }
 }
 true
}
fn auto_update_pack(dir:&Path,mc:&str,loader:&str,latest:&HashMap<String,Value>)->R<String>{
 use crate::mod_library as lib;
 let c=client()?;let rows=lib::scan(dir)?;
 let known=installed_versions(&c,&rows)?;
 let mut updated=0;let mut deferred=0;
 for row in rows.iter().filter(|m|m.enabled&&m.error.is_none()&&m.name.starts_with("venbu-fps-")&&lib::managed_fps(m)){
  if updated>=4{break}
  let hash=file_hash(&row.path)?;
  let Some((project,old))=known.iter().find(|(_,v)|v["files"].as_array().is_some_and(|fs|fs.iter().any(|f|f["hashes"]["sha1"].as_str()==Some(hash.as_str()))))else{continue};
  let fetched;
  let new=if let Some(cached)=latest.get(project){cached}else{
   fetched=match project_versions(&c,project,mc,loader){Ok(v)=>v,Err(_)=>{deferred+=1;continue}};
   let Some(first)=fetched.first()else{continue};
   first
  };
  if new["id"]==old["id"]||!new["date_published"].as_str().zip(old["date_published"].as_str()).is_some_and(|(a,b)|a>b){continue}
  match update_project_impl(dir,mc,loader,project,true){
   Ok(_)=>updated+=1,
   Err(e)=>{if !plain_meta(&row.path).is_ok_and(|m|m.is_file())||file_hash(&row.path)?!=hash{return Err(format!("Aktualizacja paczki wymaga naprawy: {e}").into())}deferred+=1;}
  }
 }
 Ok(format!("FPS Pack: {updated} bezpiecznych aktualizacji, {deferred} odłożonych; limit 4 na cykl."))
}
// Opt-in bounded update cycle; revalidates the full dependency graph before each replacement.
pub fn update_ordinary_mods(dir:&Path,mc:&str,loader:&str)->R<String>{let mut receipts=Vec::new();update_ordinary_mods_recorded(dir,mc,loader,&mut receipts)}
pub fn update_ordinary_mods_recorded(dir:&Path,mc:&str,loader:&str,receipts:&mut Vec<PathBuf>)->R<String>{
 use crate::mod_library as lib;
 crate::guardian::ensure_game_stopped(dir)?;
 if !crate::mod_sets::owned_instance(dir,&crate::base()){return Err("Automatic updates are limited to Venbu-owned instances.".into())}
 if loader=="vanilla"{return Ok("No mod loader selected.".into())}
 let c=client()?;let rows=lib::scan(dir)?;
 let mut hashes=Vec::new();
 let mut ordinary=Vec::new();
 let mut buffer=vec![0u8;128*1024];
 for row in rows.iter().filter(|m|m.enabled&&m.error.is_none()&&!m.ids.contains("venbu_core")){
  let hash=file_hash_buffer(&row.path,&mut buffer)?;
  if !lib::managed_component(row){ordinary.push(hashes.len());}
  hashes.push(hash);
 }
 if ordinary.is_empty(){return Ok("Auto Mod Update: no ordinary mods.".into())}
 let known=installed_versions_by_hash(&c,&hashes)?;
 let mut candidates=std::collections::BTreeSet::new();
 let projects=ordinary.into_iter().filter_map(|i|{
  known.iter().find(|(_,v)|v["files"].as_array().is_some_and(|fs|fs.iter().any(|f|f["hashes"]["sha1"].as_str()==Some(hashes[i].as_str()))))
   .map(|(id,_)|id.as_str())
 }).collect::<Vec<_>>();
 // Fetch in bounded groups, keeping selection and installation deterministic.
 'checks: for batch in projects.chunks(4){
  let catalog=pack_catalog(&c,batch,mc,loader)?;
  for &project in batch{
   let old=&known[project];
   let versions=catalog.get(project).ok_or("Missing project lookup")?.as_ref().map_err(|e|e.clone())?;
   if let Some(new)=versions.first(){
    if new["id"]!=old["id"]&&new["date_published"].as_str().zip(old["date_published"].as_str()).is_some_and(|(a,b)|a>b)&&reverse_update_compatible(&known,project,old,new){candidates.insert(project.to_owned());}
   }
   if candidates.len()>=3{break 'checks}
  }
 }
 let mut count=0;
 for project in candidates{update_project_recorded(dir,mc,loader,&project,false,receipts)?;count+=1;}
 Ok(format!("Auto Mod Update: {count} compatible ordinary projects processed (maximum 3 per cycle)."))
}
pub fn update_project(dir:&Path,mc:&str,loader:&str,project:&str)->R<String>{update_project_impl(dir,mc,loader,project,false)}
fn update_project_impl(dir:&Path,mc:&str,loader:&str,project:&str,managed:bool)->R<String>{let mut receipts=Vec::new();update_project_recorded(dir,mc,loader,project,managed,&mut receipts)}
fn update_project_recorded(dir:&Path,mc:&str,loader:&str,project:&str,managed:bool,receipts:&mut Vec<PathBuf>)->R<String>{
 crate::guardian::ensure_game_stopped(dir)?;
 use crate::mod_library as lib;
 let c=client()?;let rows=lib::scan(dir)?;
 let known=installed_versions(&c,&rows)?;
 let old=known.get(project).ok_or("Project not identified among active mods")?;
 let new=project_versions(&c,project,mc,loader)?.into_iter().next().ok_or("No compatible stable release")?;
 if new["project_id"].as_str()!=Some(project){return Err("Project mismatch".into())}
 if new["id"]==old["id"]{return Ok("This project is already up to date.".into())}
 if !new["date_published"].as_str().zip(old["date_published"].as_str()).is_some_and(|(a,b)|a>b){return Err("Refusing to downgrade the installed mod".into())}
 let old_hashes:std::collections::BTreeSet<&str>=old["files"].as_array().into_iter().flatten().filter_map(|f|f["hashes"]["sha1"].as_str()).collect();
 let mut matches=Vec::new();
 for row in rows.iter().filter(|m|m.enabled&&m.error.is_none()&&!m.ids.contains("venbu_core")){let hash=file_hash(&row.path)?;if old_hashes.contains(hash.as_str()){matches.push((row,hash));}}
 let [(previous,previous_hash)]=matches.as_slice()else{return Err("Expected exactly one installed project JAR".into())};
 if managed{if !previous.name.starts_with("venbu-fps-")||!lib::managed_fps(previous)||previous.ids.contains("venbu_core"){return Err("Not a launcher-managed FPS JAR".into())}}
 else if lib::managed_component(previous){return Err("Ten komponent aktualizuje Venbu FPS Pack".into())}
 if !reverse_update_compatible(&known,project,old,&new){return Err("Existing mod requires the installed version".into())}
 let mut trial=known.clone();trial.remove(project);
 let mut cache=DependencyCache::default();resolve_version(&c,new.clone(),mc,loader,&mut trial,&mut cache)?;validate_conflicts(&trial)?;
 if trial.keys().any(|key|!known.contains_key(key)){return Err("Update requires additional mods. Install the required dependencies first.".into())}
 let f=new["files"].as_array().and_then(|a|a.iter().find(|f|f["primary"]==true).or_else(||a.first())).ok_or("No mod file")?;
 let original=s(&f["filename"])?;safe_mod_filename(original)?;let owned=if managed{format!("venbu-fps-{original}")}else{original.to_owned()};let name=owned.as_str();let hash=s(&f["hashes"]["sha1"])?;safe_mod_filename(name)?;
 if !lib::active_name(name)||hash.len()!=40||!hash.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid mod file metadata".into())}
 let url=reqwest::Url::parse(s(&f["url"])?)?;if url.scheme()!="https"||url.host_str()!=Some("cdn.modrinth.com"){return Err("Invalid Modrinth file URL".into())}
 let stage=tempfile::Builder::new().prefix(".venbu-update-mod-").tempdir_in(dir)?;
 let target=stage.path().join(name);download(&c,url.as_str(),&target,hash)?;
 let described=lib::describe(&target)?;
 if described.error.is_some()||!lib::supports(&described,loader)||described.ids.is_disjoint(&previous.ids)||lib::version_compatibility(&described,mc)==Some(false){return Err("Updated JAR does not match installed mod or game version".into())}
 let now=lib::scan(dir)?;
 let snapshot=|list:&[lib::ModFile]|list.iter().map(|m|(m.name.clone(),m.ids.clone(),m.enabled)).collect::<Vec<_>>();
 if snapshot(&rows)!=snapshot(&now)||file_hash(&previous.path)?!=*previous_hash{return Err("Mods changed during update; retry".into())}
 if now.iter().filter(|m|m.path!=previous.path).any(|m|!m.ids.is_disjoint(&described.ids)||m.name.eq_ignore_ascii_case(name)||lib::disabled_base(&m.name).is_some_and(|n|n.eq_ignore_ascii_case(name))){return Err("New mod conflicts with an existing or disabled mod".into())}
 let backup_root=dir.join("venbu-mod-update-backups");fs::create_dir_all(&backup_root)?;if !lib::plain(&backup_root)?.is_dir(){return Err("Invalid backup directory".into())}
 let backup=tempfile::Builder::new().prefix("previous-").tempdir_in(&backup_root)?.keep();
 let old_path=backup.join(&previous.name);
 let receipt=serde_json::json!({"project":project,"old":previous.name,"new":name,"old_sha1":previous_hash,"new_sha1":hash,"mc":mc,"loader":loader,"managed":managed});
 fs::write(backup.join("rollback.json"),serde_json::to_vec(&receipt)?)?;
 fs::rename(&previous.path,&old_path)?;
 if let Err(err)=lib::install_new(stage.path(),&dir.join("mods"),&[target]){
  if fs::rename(&old_path,&previous.path).is_err(){return Err(format!("Update failed. Original preserved at {}",old_path.display()).into())}return Err(err)
 }
 receipts.push(backup);
 Ok(format!("Updated project {project}. Old JAR saved at {}",old_path.display()))
}

fn valid_icon_url(raw:&str)->bool{
 if raw.len()>2048{return false}
 reqwest::Url::parse(raw).is_ok_and(|u|u.scheme()=="https"&&u.host_str()==Some("cdn.modrinth.com")&&u.username().is_empty()&&u.password().is_none()&&u.port().is_none())
}
fn thumbnail(c:&reqwest::blocking::Client,url:&str)->R<Vec<u8>>{
 if !valid_icon_url(url){return Err("Invalid icon URL".into())}
 let mut bytes=Vec::new();c.get(url).send()?.error_for_status()?.take(512*1024+1).read_to_end(&mut bytes)?;
 if bytes.len()>512*1024{return Err("Icon too large".into())}
 // Read PNG dimensions before decoding to bound memory, including malformed files.
 if bytes.len()<24||&bytes[..8]!=b"\x89PNG\r\n\x1a\n"||&bytes[12..16]!=b"IHDR"{return Err("Unsupported icon format".into())}
 let w=u32::from_be_bytes(bytes[16..20].try_into()?);let h=u32::from_be_bytes(bytes[20..24].try_into()?);
 if w==0||h==0||w>1024||h>1024{return Err("Icon dimensions exceed limit".into())}
 let decoded=image::load_from_memory_with_format(&bytes,image::ImageFormat::Png)?;
 Ok(decoded.resize_exact(48,48,image::imageops::FilterType::Triangle).into_rgba8().into_raw())
}
#[cfg(test)]mod icon_tests{use super::*;#[test]fn cdn_only(){assert!(valid_icon_url("https://cdn.modrinth.com/data/a/icon.png"));for u in ["http://cdn.modrinth.com/a","https://cdn.modrinth.com.evil.example/a","https://cdn.modrinth.com@evil.example/a","file:///tmp/icon.png"]{assert!(!valid_icon_url(u))}}}

// Same-volume atomic replacement avoids a crash window with no destination file.
#[cfg(windows)]fn atomic_replace(src:&Path,dst:&Path)->R<()>{
 use std::os::windows::ffi::OsStrExt;
 #[link(name="kernel32")]extern "system"{fn MoveFileExW(existing:*const u16,new:*const u16,flags:u32)->i32;}
 let a:Vec<u16>=src.as_os_str().encode_wide().chain(Some(0)).collect();let b:Vec<u16>=dst.as_os_str().encode_wide().chain(Some(0)).collect();
 if unsafe{MoveFileExW(a.as_ptr(),b.as_ptr(),1|8)}==0{return Err(std::io::Error::last_os_error().into())}Ok(())
}
#[cfg(not(windows))]fn atomic_replace(src:&Path,dst:&Path)->R<()>{fs::rename(src,dst)?;Ok(())}

#[cfg(test)]mod interrupted_download_tests{use super::*;#[test]fn corrupt_transfer_preserves_existing_file(){let d=tempfile::tempdir().unwrap();let target=d.path().join("game.jar");fs::write(&target,b"old").unwrap();let client=reqwest::blocking::Client::builder().no_proxy().timeout(std::time::Duration::from_secs(3)).build().unwrap();let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();listener.set_nonblocking(true).unwrap();let server=std::thread::spawn(move||{use std::io::{BufRead,Write};let deadline=std::time::Instant::now()+std::time::Duration::from_secs(20);let mut served=0;while served<3&&std::time::Instant::now()<deadline{match listener.accept(){Ok((mut socket,_))=>{socket.set_nonblocking(false).unwrap();socket.set_read_timeout(Some(std::time::Duration::from_secs(1))).unwrap();let mut reader=std::io::BufReader::new(&mut socket);loop{let mut line=String::new();if reader.read_line(&mut line).unwrap_or(0)==0||line=="\r\n"{break}}socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad").unwrap();served+=1;},Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>std::thread::sleep(std::time::Duration::from_millis(10)),Err(_)=>break}}served});let expected=format!("{:x}",Sha1::digest(b"good"));let result=download(&client,&format!("http://{addr}/game.jar"),&target,&expected);assert_eq!(server.join().unwrap(),3,"download result: {result:?}");assert!(result.is_err());assert_eq!(fs::read(&target).unwrap(),b"old");assert_eq!(fs::read_dir(d.path()).unwrap().count(),1);}}

#[cfg(test)]mod fps_pack_tests{use super::*;#[test]fn mandatory_pack_cache_changes_when_managed_file_changes(){let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();let empty=fps_fingerprint(d.path(),"1.21.4","fabric").unwrap();let p=mods.join("venbu-fps-test.jar");fs::write(&p,b"first").unwrap();let added=fps_fingerprint(d.path(),"1.21.4","fabric").unwrap();assert_ne!(empty,added);fs::write(&p,b"other").unwrap();assert_ne!(added,fps_fingerprint(d.path(),"1.21.4","fabric").unwrap());fs::remove_file(p).unwrap();assert_eq!(empty,fps_fingerprint(d.path(),"1.21.4","fabric").unwrap());assert_ne!(empty,fps_fingerprint(d.path(),"1.21.3","fabric").unwrap());}}

#[cfg(test)]mod smart_pack_v2_tests{use super::*;#[test]fn reverse_exact_requirements_are_protected(){let old=serde_json::json!({"id":"old"});let new=serde_json::json!({"id":"new"});let mut known=std::collections::BTreeMap::new();known.insert("other".to_owned(),serde_json::json!({"dependencies":[{"dependency_type":"required","project_id":"pack","version_id":"old"}]}));assert!(!reverse_update_compatible(&known,"pack",&old,&new));assert!(reverse_update_compatible(&known,"pack",&old,&old));known.insert("other".to_owned(),serde_json::json!({"dependencies":[{"dependency_type":"required","project_id":"pack"}]}));assert!(reverse_update_compatible(&known,"pack",&old,&new));}#[test]fn manifest_has_valid_checksum(){let good=serde_json::json!({"versions":[{"id":"1.21.4","sha1":"0123456789012345678901234567890123456789"}]});assert!(manifest_has_version(&good,"1.21.4"));assert!(!manifest_has_version(&good,"1.21.3"));assert!(!manifest_has_version(&serde_json::json!({"versions":[{"id":"1.21.4","sha1":"bad"}]}),"1.21.4"));}}

#[cfg(test)]mod resume_integration_tests{use super::*;#[test]fn resumes_partial_body_with_matching_range(){use std::io::{BufRead,Write};let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();let address=listener.local_addr().unwrap();listener.set_nonblocking(true).unwrap();let server=std::thread::spawn(move||{let deadline=std::time::Instant::now()+std::time::Duration::from_secs(8);let mut requests=0;let mut resumed=false;while requests<3&&std::time::Instant::now()<deadline{match listener.accept(){Ok((mut socket,_))=>{socket.set_read_timeout(Some(std::time::Duration::from_secs(1))).unwrap();let mut reader=std::io::BufReader::new(&mut socket);let mut request=String::new();loop{let mut line=String::new();if reader.read_line(&mut line).unwrap_or(0)==0||line=="\r\n"{break}request.push_str(&line);}requests+=1;if requests==1{socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nabcde").unwrap();}else if request.to_ascii_lowercase().contains("range: bytes=5-"){resumed=true;socket.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 5-9/10\r\nContent-Length: 5\r\nConnection: close\r\n\r\nfghij").unwrap();break}else{socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nabcdefghij").unwrap();break}},Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>std::thread::sleep(std::time::Duration::from_millis(10)),Err(_)=>break}}resumed});let d=tempfile::tempdir().unwrap();let p=d.path().join("asset");let client=reqwest::blocking::Client::builder().no_proxy().timeout(std::time::Duration::from_secs(3)).build().unwrap();let hash=format!("{:x}",Sha1::digest(b"abcdefghij"));let mut buffer=[0u8;2];let result=download_buffered(&client,||format!("http://{address}/asset"),&p,&hash,Some(10),&mut buffer);assert!(server.join().unwrap(),"expected HTTP Range");result.unwrap();assert_eq!(fs::read(p).unwrap(),b"abcdefghij");}}

pub fn rollback_recent_updates(dir:&Path,mc:&str,loader:&str,receipts:&[PathBuf])->String{
 let mut messages=Vec::new();for backup in receipts.iter().rev(){match rollback_mod(dir,backup,mc,loader){Ok(s)=>messages.push(s),Err(e)=>{messages.push(format!("Rollback stopped; original JARs remain in backups: {e}"));break}}}messages.join("\n")
}
pub fn rollback_mod(dir:&Path,backup:&Path,mc:&str,loader:&str)->R<String>{
 use crate::mod_library as lib;
 crate::guardian::ensure_game_stopped(dir)?;
 let root=dir.join("venbu-mod-update-backups");
 if !lib::plain(&root)?.is_dir()||!lib::plain(backup)?.is_dir(){return Err("Nieprawidłowy folder kopii".into())}
 let root=root.canonicalize()?;let backup=backup.canonicalize()?;
 if backup.parent()!=Some(root.as_path()){return Err("Wybierz kopię należącą do aktywnej instancji".into())}
 let receipt_path=backup.join("rollback.json");
 if !lib::plain(&receipt_path)?.is_file()||fs::metadata(&receipt_path)?.len()>65536{return Err("Brak prawidłowego manifestu cofnięcia".into())}
 let receipt:Value=serde_json::from_slice(&fs::read(receipt_path)?)?;
 if receipt["mc"].as_str()!=Some(mc)||receipt["loader"].as_str()!=Some(loader)||receipt["managed"]!=false{return Err("Inna wersja gry/loadera lub zarządzany FPS Pack".into())}
 let old=s(&receipt["old"])?;let new=s(&receipt["new"])?;safe_mod_filename(old)?;safe_mod_filename(new)?;
 if !lib::active_name(old)||!lib::active_name(new){return Err("Nieprawidłowa nazwa JAR".into())}
 let old_path=backup.join(old);let mods=dir.join("mods");let current=mods.join(new);
 if !lib::plain(&mods)?.is_dir()||!lib::plain(&old_path)?.is_file()||!lib::plain(&current)?.is_file(){return Err("Brak poprzedniego lub obecnego JAR".into())}
 if !file_hash(&old_path)?.eq_ignore_ascii_case(s(&receipt["old_sha1"])?)||!file_hash(&current)?.eq_ignore_ascii_case(s(&receipt["new_sha1"])?) {return Err("JAR zmieniono po aktualizacji; cofnięcie przerwane".into())}
 let before=lib::describe(&old_path)?;let after=lib::describe(&current)?;
 if before.error.is_some()||after.error.is_some()||lib::managed_component(&before)||lib::managed_component(&after)||before.ids.is_disjoint(&after.ids)||!lib::supports(&before,loader)||lib::version_compatibility(&before,mc)==Some(false){return Err("Poprzedni JAR niezgodny".into())}
 let rows=lib::scan(dir)?;
 if rows.iter().filter(|m|m.path!=current).any(|m|m.name.eq_ignore_ascii_case(old)||!m.ids.is_disjoint(&before.ids)){return Err("Konflikt z innym modem".into())}
 let mut trial=rows.into_iter().filter(|m|m.path!=current).collect::<Vec<_>>();trial.push(before);
 let issues=lib::preflight_rows(&trial,mc,loader);if !issues.is_empty(){return Err(issues.join("\n").into())}
 let provided=trial.iter().filter(|m|m.enabled).flat_map(|m|m.ids.iter().cloned()).collect::<std::collections::BTreeSet<_>>();
 let previous=trial.last().ok_or("Brak poprzedniego moda")?;
 if previous.required.iter().any(|id|!provided.contains(id)&&!matches!(id.as_str(),"minecraft"|"java"|"fabricloader"|"quilt_loader"|"forge"|"neoforge")){return Err("Brak wymaganej zależności poprzedniego moda (sprawdź też zależności wbudowane)".into())}
 let recovery=tempfile::Builder::new().prefix("reverted-").tempdir_in(&root)?.keep();
 let saved=recovery.join(new);
 fs::rename(&current,&saved)?;
 if let Err(e)=lib::install_new(&backup,&mods,&[old_path]){
  if fs::rename(&saved,&current).is_err(){return Err(format!("Nie udało się cofnąć. Obecny JAR zachowany: {}",saved.display()).into())}return Err(e)
 }
 Ok(format!("Przywrócono {old}. Nowszy JAR zachowano: {}",saved.display()))
}

#[cfg(test)]mod rollback_regression_tests{use super::*;
 fn jar(path:&Path,id:&str,version:&str){use std::io::Write;let mut z=zip::ZipWriter::new(fs::File::create(path).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":id,"version":version})).unwrap()).unwrap();z.finish().unwrap();}
 #[test]fn rollback_restores_old_and_preserves_new(){
  let d=tempfile::tempdir().unwrap();let game=d.path().join("game");let mods=game.join("mods");let backup=game.join("venbu-mod-update-backups/previous-test");fs::create_dir_all(&mods).unwrap();fs::create_dir_all(&backup).unwrap();
  let old=backup.join("example-old.jar");let new=mods.join("example-new.jar");jar(&old,"example","1");jar(&new,"example","2");
  let hash=file_hash(&old).unwrap();let newer=file_hash(&new).unwrap();
  fs::write(backup.join("rollback.json"),serde_json::to_vec(&serde_json::json!({"project":"example","old":"example-old.jar","new":"example-new.jar","old_sha1":hash,"new_sha1":newer,"mc":"1.21.4","loader":"fabric","managed":false})).unwrap()).unwrap();
  assert!(rollback_mod(&game,&backup,"1.21.3","fabric").is_err());assert!(new.is_file());
  rollback_mod(&game,&backup,"1.21.4","fabric").unwrap();assert!(!new.exists());assert_eq!(file_hash(&mods.join("example-old.jar")).unwrap(),hash);assert!(old.is_file());
  assert!(fs::read_dir(game.join("venbu-mod-update-backups")).unwrap().flatten().any(|e|e.path().join("example-new.jar").is_file()));
 }
}


pub(crate) fn share_mod_manifest(dir:&Path,mc:&str,loader:&str)->R<crate::share_mods::Manifest>{
 use crate::share_mods::{Manifest,LockedMod};
 let c=client()?;let rows=crate::mod_library::scan(dir)?;let ordinary=rows.into_iter().filter(|m|m.enabled&&crate::mod_library::is_root_mod(dir,m)&&m.error.is_none()&&!crate::mod_library::managed_component(m)).collect::<Vec<_>>();
 let hashes=ordinary.iter().map(|m|file_hash(&m.path)).collect::<R<Vec<_>>>()?;let known=installed_versions_by_hash(&c,&hashes)?;let hashes=hashes.into_iter().collect::<std::collections::BTreeSet<_>>();
 let mut locked=Vec::new();
 for (project,v) in known.iter().filter(|(_,v)|compatible(v,mc,loader)){
  let hash=v["files"].as_array().into_iter().flatten().filter_map(|f|f["hashes"]["sha1"].as_str()).find(|h|hashes.contains(*h)).ok_or("Installed file hash not found")?;
  locked.push(LockedMod{project:project.clone(),version:s(&v["id"])?.into(),sha1:hash.into()});
 }
 let projects=locked.iter().map(|m|m.project.clone()).collect::<Vec<_>>();let unrecognized=ordinary.len().saturating_sub(projects.len());Ok(Manifest{schema:2,mc:mc.into(),loader:loader.into(),projects,unrecognized,locked})
}
pub(crate) fn import_mod_manifest(dir:&Path,m:&crate::share_mods::Manifest)->R<String>{
 m.validate()?;crate::guardian::ensure_game_stopped(dir)?;if !crate::mod_sets::owned_instance(dir,&crate::base()){return Err("Mod manifest import requires a Venbu-owned instance".into())}
 if m.projects.is_empty(){return Ok("No recognized projects to install.".into())}
 if m.schema==1{let projects=m.projects.iter().map(String::as_str).collect::<Vec<_>>();return install_projects(dir,&m.mc,&m.loader,&projects,false)}
 use crate::mod_library as lib;
 let c=client()?;let rows=lib::scan(dir)?;let known=installed_versions(&c,&rows)?;
 let mut selected=known.clone();let mut cache=DependencyCache::default();
 let hashes=rows.iter().filter(|r|r.enabled).map(|r|file_hash(&r.path)).collect::<R<std::collections::BTreeSet<_>>>()?;
 // Resolve all locked versions first so unpinned dependencies cannot override explicit locks.
 for lock in &m.locked{
  let v=cache.get(&c,Some(&lock.version),Some(&lock.project),&m.mc,&m.loader)?;
  if v["project_id"].as_str()!=Some(lock.project.as_str())||!compatible(&v,&m.mc,&m.loader)||!v["files"].as_array().is_some_and(|fs|fs.iter().any(|f|f["hashes"]["sha1"].as_str()==Some(lock.sha1.as_str()))){return Err("Exact mod version or checksum unavailable".into())}
  if let Some(old)=known.get(&lock.project){if old["id"]!=v["id"]||!hashes.contains(&lock.sha1){return Err("Installed version differs from manifest; no files changed".into())}}
  selected.insert(lock.project.clone(),v);
 }
 let mut deps=selected.clone();
 for v in selected.values(){for dep in v["dependencies"].as_array().into_iter().flatten(){if dep["dependency_type"]!="required"{continue}let project=dep["project_id"].as_str();let version=dep["version_id"].as_str();
  if let Some(old)=project.and_then(|id|deps.get(id)){if !compatible(old,&m.mc,&m.loader)||(version.is_some()&&old["id"].as_str()!=version){return Err("Required dependency conflicts with exact profile".into())}continue}
  let next=cache.get(&c,version,project,&m.mc,&m.loader)?;if project.is_some()&&next["project_id"].as_str()!=project{return Err("Dependency project mismatch".into())}resolve_version(&c,next,&m.mc,&m.loader,&mut deps,&mut cache)?;
 }}
 validate_conflicts(&deps)?;if deps.len()>64{return Err("Dependency limit exceeded".into())}
 let dst=dir.join("mods");fs::create_dir_all(&dst)?;if !lib::plain(&dst)?.is_dir(){return Err("Invalid mods folder".into())}
 let stage=tempfile::tempdir_in(dir)?;let mut pending=Vec::new();let mut ids:std::collections::BTreeSet<_>=rows.iter().flat_map(|r|r.ids.iter().cloned()).collect();let mut names:std::collections::BTreeSet<_>=rows.iter().flat_map(|r|std::iter::once(r.name.to_ascii_lowercase()).chain(lib::disabled_base(&r.name).map(str::to_ascii_lowercase))).collect();
 for (project,v) in &deps{if known.contains_key(project){continue}
  let files=v["files"].as_array().ok_or("Missing files")?;
  let f=if let Some(lock)=m.locked.iter().find(|l|&l.project==project){files.iter().find(|f|f["hashes"]["sha1"].as_str()==Some(lock.sha1.as_str()))}else{files.iter().find(|f|f["primary"]==true).or_else(||files.first())}.ok_or("Required file unavailable")?;
  let name=s(&f["filename"])?;safe_mod_filename(name)?;let hash=s(&f["hashes"]["sha1"])?;if !lib::active_name(name)||!names.insert(name.to_ascii_lowercase())||hash.len()!=40||!hash.bytes().all(|b|b.is_ascii_hexdigit()){return Err("File collision or invalid mod metadata".into())}
  let url=reqwest::Url::parse(s(&f["url"])?)?;if url.scheme()!="https"||url.host_str()!=Some("cdn.modrinth.com")||!url.username().is_empty()||url.password().is_some()||url.port().is_some(){return Err("Invalid Modrinth download URL".into())}
  let target=stage.path().join(name);download(&c,url.as_str(),&target,hash)?;let row=lib::describe(&target)?;if row.error.is_some()||!lib::supports(&row,&m.loader)||lib::version_compatibility(&row,&m.mc)==Some(false)||!ids.is_disjoint(&row.ids)||lib::managed_component(&row){return Err("Incompatible or duplicate mod; existing files preserved".into())}ids.extend(row.ids);pending.push(target);
 }
 let now=lib::scan(dir)?;let snapshot=|rs:&[lib::ModFile]|rs.iter().map(|r|(r.name.clone(),r.ids.clone(),r.enabled)).collect::<Vec<_>>();if snapshot(&rows)!=snapshot(&now){return Err("Mods changed during import".into())}
 let count=lib::install_new(stage.path(),&dst,&pending)?;Ok(format!("Exact profile imported: {count} JARs installed, matching existing versions preserved. {} unrecognized mods were not included.",m.unrecognized))
}

fn cached_fabric_profile(c:&reqwest::blocking::Client,mc:&str)->R<Value>{
 use std::sync::Mutex;
 static PROFILE:Mutex<Option<(String,std::time::Instant,Value)>>=Mutex::new(None);
 // A simultaneous warm-up and PLAY for the same version share the result.
 static IN_FLIGHT:Mutex<Option<(String,std::sync::Arc<Mutex<()>>)>>=Mutex::new(None);
 let gate={
  let mut active=IN_FLIGHT.lock().unwrap_or_else(|e|e.into_inner());
  if let Some((_,gate))=active.as_ref().filter(|(version,_)|version==mc){gate.clone()}
  else{let gate=std::sync::Arc::new(Mutex::new(()));*active=Some((mc.to_owned(),gate.clone()));gate}
 };
 let _loading=gate.lock().unwrap_or_else(|e|e.into_inner());
 if let Ok(cache)=PROFILE.lock(){
  if let Some((version,time,data))=cache.as_ref(){
   if version==mc && time.elapsed().as_secs()<300{return Ok(data.clone())}
  }
 }
 let loaders=json(c,&format!("https://meta.fabricmc.net/v2/versions/loader/{mc}"))?;let loader=loaders.as_array().and_then(|a|a.iter().find(|v|v["loader"]["stable"]==true).or_else(||a.first())).ok_or("Fabric unavailable")?;let data=json(c,&format!("https://meta.fabricmc.net/v2/versions/loader/{mc}/{}/profile/json",s(&loader["loader"]["version"]) ?))?;
 if data["libraries"].is_array() && data["mainClass"].is_string(){
  if let Ok(mut cache)=PROFILE.lock(){*cache=Some((mc.into(),std::time::Instant::now(),data.clone()));}
 }
 Ok(data)
}

// Only immutable, content-addressed game assets. Never skip checks for executable files.
type AssetStamp=(u64,std::time::SystemTime);
fn set_asset_path(path:&mut PathBuf,root:&Path,hash:&str){
 // asset_jobs validates every key before the plan is shared.
 path.clear();
 path.push(root);
 path.push(&hash[..2]);
 path.push(hash);
}
fn asset_scan_lanes(count:usize,active:usize)->usize{
 if count<512{return 1}
 let free=crate::performance::memory().1;
 if free<6{return 1}
 crate::performance::session_workers(crate::performance::logical_cpus(),count,free,active)
  .clamp(1,if active>0{2}else{4}).min(count/256)
}
fn observe_assets(root:&Path,jobs:&[(String,Option<u64>)],lanes:usize)->R<Vec<Option<AssetStamp>>>{
 let mut observed=vec![None;jobs.len()];
 if jobs.is_empty(){return Ok(observed)}
 // Sorted hashes keep adjacent directory reads together. Workers own
 // disjoint ranges and each reuses its path allocation.
 let width=jobs.len().div_ceil(lanes.clamp(1,4));
 std::thread::scope(|scope|->R<()>{
  let mut handles=Vec::new();
  let (first,rest)=observed.split_at_mut(width);
  let read=move |chunk:&[(String,Option<u64>)],slots:&mut [Option<AssetStamp>]|{
   let mut path=PathBuf::new();
   for ((hash,_),slot) in chunk.iter().zip(slots){
    set_asset_path(&mut path,root,hash);
    *slot=asset_stamp(&path);
   }
  };
  for (chunk,slots) in jobs[width..].chunks(width).zip(rest.chunks_mut(width)){
   handles.push(scope.spawn(move||read(chunk,slots)));
  }
  read(&jobs[..width],first);
  for h in handles{h.join().map_err(|_|"Asset scan interrupted")?;}
  Ok(())
 })?;
 Ok(observed)
}
fn pending_assets(jobs:&[(String,Option<u64>)],observed:Vec<Option<AssetStamp>>,stamps:&mut HashMap<String,AssetStamp>)->(u64,Vec<usize>){
 assert_eq!(jobs.len(),observed.len());
 let mut required=0u64;
 let mut pending=Vec::new();
 for (i,((hash,size),stamp)) in jobs.iter().zip(observed).enumerate(){
  if let Some(st)=stamp.filter(|st|size.is_none_or(|n|n==st.0)){
   if stamps.get(hash)==Some(&st){continue}
   stamps.insert(hash.clone(),st);
  }else{
   stamps.remove(hash);
   required=required.saturating_add(size.unwrap_or(0));
  }
  pending.push(i);
 }
 (required,pending)
}
fn asset_stamp(path:&Path)->Option<AssetStamp>{
 let m=plain_meta(path).ok()?;
 if !m.is_file(){return None}
 Some((m.len(),m.modified().ok()?))
}
#[test]
fn asset_stamp_detects_removal_and_resize(){
 let temp=tempfile::tempdir().unwrap();
 let p=temp.path().join("object");
 std::fs::write(&p,b"abc").unwrap();
 let before=asset_stamp(&p).unwrap();
 std::fs::write(&p,b"abcd").unwrap();
 assert_ne!(Some(before),asset_stamp(&p));
 std::fs::remove_file(p.clone()).unwrap();
 assert_eq!(None,asset_stamp(&p));
}

pub fn warm_fabric(mc:String){
 static BUSY:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
 use std::sync::atomic::Ordering;
 if safe_component(&mc).is_err()||BUSY.swap(true,Ordering::AcqRel){return}
 std::thread::spawn(move||{
  let _=warm_local_index(&crate::base().join("runtime"),&mc);
  if let Ok(c)=client(){let _=cached_fabric_profile(&c,&mc);}
  BUSY.store(false,Ordering::Release);
 });
}

// Fast path for normal, already installed indexes. Oversized files use
// the existing streaming verifier. A hash is never inferred from a timestamp.
const JSON_FAST_LIMIT:u64=8*1024*1024;
fn verified_json_cache(path:&Path,hash:&str)->Option<Vec<u8>>{
 if hash.len()!=40||!hash.bytes().all(|c|c.is_ascii_hexdigit()){return None}
 let meta=plain_meta(path).ok()?;
 if !meta.is_file()||meta.len()>JSON_FAST_LIMIT{return None}
 let mut bytes=Vec::with_capacity(meta.len() as usize+1);
 fs::File::open(path).ok()?.take(meta.len()+1).read_to_end(&mut bytes).ok()?;
 if bytes.len() as u64!=meta.len(){return None}
 if !format!("{:x}",Sha1::digest(&bytes)).eq_ignore_ascii_case(hash){return None}
 Some(bytes)
}
fn launch_json_bytes(c:&reqwest::blocking::Client,url:&str,path:&Path,hash:&str)->R<Vec<u8>>{
 if let Some(bytes)=verified_json_cache(path,hash){return Ok(bytes)}
 download(c,url,path,hash)?;
 if !plain_meta(path)?.is_file(){return Err("Expected a JSON file".into())}
 let bytes=fs::read(path)?;
 if !hash.is_empty()&&!format!("{:x}",Sha1::digest(&bytes)).eq_ignore_ascii_case(hash){
  return Err("JSON changed after download".into())
 }
 Ok(bytes)
}
fn prepare_asset_index(c:&reqwest::blocking::Client,index:&Value,path:&Path,reuse:bool)->R<std::sync::Arc<AssetPlan>>{
 if let Some(url)=index["url"].as_str(){
  let bytes=launch_json_bytes(c,url,path,index["sha1"].as_str().unwrap_or(""))?;
  parsed_assets(bytes,reuse)
 }else{parsed_assets(br#"{"objects":{}}"#.to_vec(),false)}
}
struct AssetPlan{index:Value,jobs:Vec<(String,Option<u64>)>}
fn parsed_assets(raw:Vec<u8>,reuse:bool)->R<std::sync::Arc<AssetPlan>>{
 use std::sync::{Arc,Mutex};
 static LAST:Mutex<Option<(Vec<u8>,Arc<AssetPlan>)>>=Mutex::new(None);
 let eligible=reuse&&raw.len()<=4*1024*1024;
 if eligible{
  if let Ok(cache)=LAST.lock(){
   if let Some((bytes,plan))=cache.as_ref(){
    if bytes==&raw{return Ok(Arc::clone(plan))}
   }
  }
 }
 let mut index:Value=serde_json::from_slice(&raw)?;
 let jobs=asset_jobs(index["objects"].as_object().ok_or("Assets missing")?)?;
 let legacy=index["virtual"]==true||index["map_to_resources"]==true;
 if !legacy{index=serde_json::json!({});}
 let plan=Arc::new(AssetPlan{index,jobs});
 if eligible&&!legacy&&plan.jobs.len()<=50000{
  if let Ok(mut cache)=LAST.lock(){*cache=Some((raw,Arc::clone(&plan)));}
 }
 Ok(plan)
}
#[test]
fn changed_asset_index_never_borrows_a_stale_plan(){
 let mut index=serde_json::json!({"objects":{"a":{"hash":"a".repeat(40),"size":7}}});
 let parse=|v:&Value|parsed_assets(serde_json::to_vec(v).unwrap(),true).unwrap();
 let first=parse(&index);assert_eq!(first.jobs[0].1,Some(7));
 assert_eq!(parse(&index).jobs,first.jobs);
 index["objects"]["a"]["size"]=8.into();
 assert_eq!(parse(&index).jobs[0].1,Some(8));
 index["virtual"]=true.into();
 assert!(parse(&index).index["objects"]["a"].is_object());
 assert!(parsed_assets(b"bad".to_vec(),true).is_err());
}

#[test]
fn parallel_asset_scan_preserves_order_and_invalidates_changed_objects(){
 let tmp=tempfile::tempdir().unwrap();
 let root=tmp.path();
 let jobs=(0..17).map(|i|(format!("{i:02x}{i:038x}"),Some(3u64))).collect::<Vec<_>>();
 for (hash,_) in &jobs{
  let dir=root.join(&hash[..2]);fs::create_dir(&dir).unwrap();
  fs::write(dir.join(hash),b"abc").unwrap();
 }
 let mut known=HashMap::new();
 let serial=observe_assets(root,&jobs,1).unwrap();
 for n in [0,1,2,7,17]{
  for lanes in [1,2,3,4]{assert_eq!(observe_assets(root,&jobs[..n],lanes).unwrap(),serial[..n]);}
 }
 assert_eq!(pending_assets(&jobs,serial.clone(),&mut known),(0,(0..17).collect::<Vec<usize>>()));
 assert_eq!(pending_assets(&jobs,serial,&mut known),(0,vec![]));
 let path=|i:usize|root.join(&jobs[i].0[..2]).join(&jobs[i].0);
 fs::remove_file(path(1)).unwrap();
 fs::write(path(7),b"longer").unwrap();
 fs::remove_file(path(16)).unwrap();
 let fresh=observe_assets(root,&jobs,4).unwrap();
 assert_eq!(pending_assets(&jobs,fresh,&mut known),(9,vec![1,7,16]));
 assert_eq!(known.len(),14);
}

#[test]
fn bounded_manifest_read_batches_io(){
 struct Counted<'a>{data:&'a [u8],calls:usize}
 impl Read for Counted<'_>{
  fn read(&mut self,out:&mut [u8])->std::io::Result<usize>{self.calls+=1;self.data.read(out)}
 }
 let mut payload=br#"{"versions":[{"id":"1.21.4","sha1":"0123456789012345678901234567890123456789"}]}"#.to_vec();
 payload.resize(256*1024,b' ');
 let limit=payload.len() as u64;
 let mut reader=Counted{data:&payload,calls:0};
 let parsed=read_limited_json(&mut reader,limit).unwrap();
 assert!(manifest_has_version(&parsed,"1.21.4"));
 assert!(reader.calls<256,"unexpected read calls: {}",reader.calls);
 assert!(read_limited_json(payload.as_slice(),limit-1).is_err());
 assert!(read_limited_json(&b"{broken"[..],limit).is_err());
}

#[test]
fn cached_launch_json_checks_the_exact_bytes_parsed(){
 let d=tempfile::tempdir().unwrap();
 let p=d.path().join("metadata.json");
 let original=br#"{"v":1}"#;
 let hash=format!("{:x}",Sha1::digest(original));
 fs::write(&p,original).unwrap();
 assert_eq!(verified_json_cache(&p,&hash.to_uppercase()).unwrap(),original);
 assert!(verified_json_cache(&p,"").is_none());
 assert!(verified_json_cache(&p,"invalid").is_none());
 fs::write(&p,br#"{"v":2}"#).unwrap();
 assert!(verified_json_cache(&p,&hash).is_none());
 fs::remove_file(&p).unwrap();
 assert!(verified_json_cache(&p,&hash).is_none());
}
#[test]
fn cached_asset_plan_works_without_a_request(){
 let d=tempfile::tempdir().unwrap();let path=d.path().join("index.json");
 let raw=br#"{"objects":{"a":{"hash":"0123456789012345678901234567890123456789","size":12}}}"#;
 fs::write(&path,raw).unwrap();
 let index=serde_json::json!({"url":"invalid-url","sha1":format!("{:x}",Sha1::digest(raw))});
 let c=client().unwrap();
 let plan=prepare_asset_index(&c,&index,&path,false).unwrap();
 assert_eq!(plan.jobs.len(),1);
 assert_eq!(plan.jobs[0].1,Some(12));
 assert!(prepare_asset_index(&c,&Value::Null,&path,false).unwrap().jobs.is_empty());
}
#[test]
fn cached_manifest_returns_only_selected_entry(){
 let d=tempfile::tempdir().unwrap();
 let dir=d.path().join("metadata");fs::create_dir(&dir).unwrap();
 let wanted=serde_json::json!({"id":"1.21.4","type":"release","sha1":"0123456789012345678901234567890123456789","url":"https://example.invalid"});
 let data=serde_json::json!({"versions":[{"id":"other"},wanted.clone()]});
 fs::write(dir.join("version-manifest-v2.json"),serde_json::to_vec(&data).unwrap()).unwrap();
 assert_eq!(launch_manifest(&client().unwrap(),d.path(),"1.21.4").unwrap(),wanted);
 assert!(selected_version(data,"absent").is_err());
}

#[cfg(test)]
mod normal_play_tests{
 use super::*;
 #[test]
 fn patch_update_reuses_only_verified_fps_state(){
  let d=tempfile::tempdir().unwrap();
  let dir=d.path();
  let cache=dir.join("venbu-fps-pack.state");
  let previous=reference_fingerprint("1.21.4","fabric",&[]).unwrap();
  fs::write(&cache,&previous).unwrap();
  let mut network=false;
  let msg=mods_with_rows(dir,"1.21.4","fabric",Some(&[]),&mut |_|network=true).unwrap();
  assert!(msg.contains("zweryfikowana"));
  assert!(!network);
  assert_ne!(previous,fps_fingerprint_rows("1.21.4","quilt",&[]).unwrap());
  fs::write(&cache,"z".repeat(64)).unwrap();
  assert!(recent_fps_key(&cache).is_none());
  fs::write(&cache,&previous).unwrap();
  fs::OpenOptions::new().write(true).open(&cache).unwrap()
    .set_modified(std::time::SystemTime::now()-std::time::Duration::from_secs(90000)).unwrap();
  assert!(recent_fps_key(&cache).is_none());
 }
 #[test]
 fn catalog_requests_once_and_keeps_failures_with_their_project(){
  let ids=["one","two","three","four","five","six","seven","eight","nine"];
  let calls=std::sync::atomic::AtomicUsize::new(0);
  let result=collect_catalog(&ids,|slug|{
   calls.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
   if slug=="four"{return Err("offline".to_owned())}
   Ok(vec![serde_json::json!({"project_id":slug,"id":"new"}),serde_json::json!({"id":"old"})])
  }).unwrap();
  assert_eq!(calls.load(std::sync::atomic::Ordering::Relaxed),ids.len());
  let mut latest=HashMap::new();
  for id in ids{
   if id=="four"{assert!(result[id].is_err());continue}
   remember_latest(&mut latest,result[id].as_ref().unwrap());
   assert_eq!(latest[id]["id"],"new");
  }
  assert_eq!(latest.len(),8);
 }
}

#[test]
fn game_markers_are_private_and_not_repeated(){
 let mut seen=0;
 let mut events=Vec::new();
 for _ in 0..2{
  game_markers("Loading 233 mods:\nSpongePowered MIXIN Subsystem\nSetting user: private\nBackend library: LWJGL",&mut seen,&mut |m|events.push(m.to_owned()));
 }
 assert_eq!(events,vec!["VENBU_MARK 1","VENBU_MARK 2","VENBU_MARK 4"]);
}

fn warm_local_index(root:&Path,mc:&str)->Option<()>{
 let path=root.join("metadata/version-manifest-v2.json");
 let meta=plain_meta(&path).ok()?;
 if !meta.is_file()||meta.len()>MANIFEST_LIMIT as u64{return None}
 let entry=selected_version(read_limited_json(fs::File::open(path).ok()?,MANIFEST_LIMIT).ok()?,mc).ok()?;
 let hash=entry["sha1"].as_str()?;
 if hash.len()!=40||!hash.bytes().all(|b|b.is_ascii_hexdigit()){return None}
 let json=verified_json_cache(&root.join("metadata").join(format!("{hash}.json")),hash)?;
 let version:Value=serde_json::from_slice(&json).ok()?;
 let index=&version["assetIndex"];
 let id=index["id"].as_str()?;safe_component(id).ok()?;
 let bytes=verified_json_cache(&root.join("assets/indexes").join(format!("{id}.json")),index["sha1"].as_str()?)?;
 parsed_assets(bytes,true).ok()?;
 Some(())
}

// Only launcher-managed keys are eligible for recovery. No complete game
// config, secrets, key mappings or server information are saved here.
const VIDEO_KEYS:[&str;6]=["renderDistance","entityDistanceScaling","particles","graphicsMode","biomeBlendRadius","entityShadows"];
type VideoValues=std::collections::BTreeMap<String,String>;
static LAST_VIDEO:std::sync::Mutex<Option<(PathBuf,VideoValues)>>=std::sync::Mutex::new(None);
fn video_values(text:&str)->VideoValues{
 text.lines().filter_map(|line|line.split_once(':')).filter(|(k,_)|VIDEO_KEYS.contains(k))
  .map(|(k,v)|(k.to_owned(),v.to_owned())).collect()
}
pub fn remember_clean_video(dir:&Path){
 if let (Ok(path),Ok(text))=(dir.canonicalize(),read_options(&dir.join("options.txt"))){
  if let Ok(mut slot)=LAST_VIDEO.lock(){*slot=Some((path,video_values(&text)));}
 }
}
struct VideoGuard{dir:PathBuf,old:VideoValues,applied:VideoValues,armed:bool}
impl VideoGuard{
 fn capture(dir:&Path,before:String,profile:usize)->Option<Self>{
  if profile>=3{return None}
  let path=dir.canonicalize().ok()?;
  let applied=video_values(&read_options(&path.join("options.txt")).ok()?);
  let mut old=video_values(&before);
  if let Ok(slot)=LAST_VIDEO.lock(){
   if let Some((_,clean))=slot.as_ref().filter(|(d,_)|d==&path){
    for k in VIDEO_KEYS{
     let managed=profile==0||matches!(k,"renderDistance"|"graphicsMode")||(profile==1&&k=="biomeBlendRadius");
     if managed&&applied.contains_key(k)&&(old.get(k)==applied.get(k)||!old.contains_key(k)){
      if let Some(value)=clean.get(k){old.insert(k.into(),value.clone());}
     }
    }
   }
  }
  (old!=applied).then_some(Self{dir:path,old,applied,armed:true})
 }
 fn restore(&mut self)->R<()>{
  self.armed=false;
  let text=read_options(&self.dir.join("options.txt"))?;
  let current=video_values(&text);
  let restore=VIDEO_KEYS.into_iter().filter(|k|self.old.get(*k)!=self.applied.get(*k)&&current.get(*k)==self.applied.get(*k)).collect::<Vec<_>>();
  if restore.is_empty(){return Ok(())}
  let mut lines=text.lines().filter(|line|!line.split_once(':').is_some_and(|(k,_)|restore.contains(&k))).map(str::to_owned).collect::<Vec<_>>();
  for key in restore{if let Some(value)=self.old.get(key){lines.push(format!("{key}:{value}"));}}
  write_options(&self.dir,(lines.join("\n")+"\n").as_bytes())
 }
}
impl Drop for VideoGuard{fn drop(&mut self){if self.armed{let _=self.restore();}}}
#[test]
fn failed_profile_preserves_manual_changes(){
 let t=tempfile::tempdir().unwrap();let d=t.path();
 write_options(d,b"graphicsMode:1\nrenderDistance:16\nkey_key.jump:32\n").unwrap();
 remember_clean_video(d);
 let before="renderDistance:16\nkey_key.jump:32\n".to_string();
 write_options(d,b"graphicsMode:0\nrenderDistance:8\nkey_key.jump:32\n").unwrap();
 let mut guard=VideoGuard::capture(d,before,0).unwrap();
 write_options(d,b"graphicsMode:0\nrenderDistance:20\nkey_key.jump:55\n").unwrap();
 guard.restore().unwrap();
 let restored=read_options(&d.join("options.txt")).unwrap();
 assert!(restored.contains("graphicsMode:1")&&restored.contains("renderDistance:20")&&restored.contains("key_key.jump:55"));
}

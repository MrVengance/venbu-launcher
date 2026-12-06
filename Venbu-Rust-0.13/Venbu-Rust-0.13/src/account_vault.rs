//! Opt-in DPAPI-protected Minecraft sessions and Microsoft refresh tokens; never passwords.
use std::{path::Path,io::{self,Read,Write},time::{SystemTime,UNIX_EPOCH,Instant,Duration}};
use crate::engine::Account;
#[derive(serde::Serialize,serde::Deserialize)]
struct Stored{client_id:String,accounts:Vec<Record>}
#[derive(serde::Serialize,serde::Deserialize)]
struct Record{name:String,uuid:String,token:String,expires:u64,#[serde(default,skip_serializing_if="Option::is_none")]refresh_token:Option<String>}
fn epoch()->u64{SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()}
const LIMIT:usize=1024*1024;
#[cfg(windows)]
fn crypt(input:&[u8],encrypt:bool)->io::Result<Vec<u8>>{
 use std::ffi::c_void;
 #[repr(C)]struct Blob{len:u32,data:*mut u8}
 #[link(name="crypt32")]extern "system"{
  fn CryptProtectData(input:*const Blob,description:*const u16,entropy:*const Blob,reserved:*mut c_void,prompt:*mut c_void,flags:u32,out:*mut Blob)->i32;
  fn CryptUnprotectData(input:*const Blob,description:*mut *mut u16,entropy:*const Blob,reserved:*mut c_void,prompt:*mut c_void,flags:u32,out:*mut Blob)->i32;
 }
 #[link(name="kernel32")]extern "system"{fn LocalFree(mem:*mut c_void)->*mut c_void;}
 let in_blob=Blob{len:input.len().try_into().map_err(|_|io::ErrorKind::InvalidData)?,data:input.as_ptr() as *mut u8};
 let mut out=Blob{len:0,data:std::ptr::null_mut()};
 let ok=unsafe{if encrypt{CryptProtectData(&in_blob,std::ptr::null(),std::ptr::null(),std::ptr::null_mut(),std::ptr::null_mut(),1,&mut out)}else{CryptUnprotectData(&in_blob,std::ptr::null_mut(),std::ptr::null(),std::ptr::null_mut(),std::ptr::null_mut(),1,&mut out)}};
 if ok==0{return Err(io::Error::last_os_error())}
 if out.data.is_null(){return Err(io::ErrorKind::InvalidData.into())}
 let result=if out.len as usize<=LIMIT{Ok(unsafe{std::slice::from_raw_parts(out.data,out.len as usize)}.to_vec())}else{Err(io::ErrorKind::InvalidData.into())};
 unsafe{LocalFree(out.data.cast());}result
}
#[cfg(not(windows))]
fn crypt(_: &[u8],_:bool)->io::Result<Vec<u8>>{Err(io::ErrorKind::Unsupported.into())}
pub fn clear(root:&Path)->io::Result<()>{match std::fs::remove_file(root.join("sessions.dpapi")){Ok(())=>Ok(()),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e)}}
pub fn save(root:&Path,client_id:&str,accounts:&[Account])->io::Result<()>{
 let records=accounts.iter().filter(|a|!a.expired()||a.renewable()).take(8).map(|a|Record{name:a.name.clone(),uuid:a.uuid.clone(),token:a.token.clone(),expires:epoch().saturating_add(a.expires.saturating_duration_since(Instant::now()).as_secs().min(86400)),refresh_token:a.refresh_token.clone()}).collect::<Vec<_>>();
 if records.is_empty(){return clear(root)}
 let plain=serde_json::to_vec(&Stored{client_id:client_id.into(),accounts:records})?;if plain.len()>LIMIT{return Err(io::ErrorKind::InvalidData.into())}
 let encrypted=crypt(&plain,true)?;std::fs::create_dir_all(root)?;
 let mut tmp=tempfile::NamedTempFile::new_in(root)?;tmp.write_all(&encrypted)?;tmp.as_file().sync_all()?;tmp.persist(root.join("sessions.dpapi"))?;Ok(())
}
pub fn load(root:&Path,client_id:&str)->io::Result<Vec<Account>>{
 let mut bytes=Vec::new();match std::fs::File::open(root.join("sessions.dpapi")){Ok(f)=>{f.take((LIMIT+1) as u64).read_to_end(&mut bytes)?;},Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(vec![]),Err(e)=>return Err(e)}
 if bytes.len()>LIMIT{return Err(io::ErrorKind::InvalidData.into())}
 let stored:Stored=serde_json::from_slice(&crypt(&bytes,false)?)?;if stored.client_id!=client_id{return Ok(vec![])}
 Ok(restore_records(stored.accounts,epoch()))

}
fn restore_records(records:Vec<Record>,now:u64)->Vec<Account>{
 records.into_iter().take(8).filter_map(|mut r|{
  if r.uuid.len()!=32||!r.uuid.bytes().all(|b|b.is_ascii_hexdigit())||r.name.is_empty()||r.name.len()>16||!r.name.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_')||r.token.is_empty()||r.token.len()>32768{return None}
  r.refresh_token=r.refresh_token.filter(|s|!s.is_empty()&&s.len()<=32768);
  let ttl=if r.expires>now&&r.expires-now<=86400{r.expires-now}else{0};
  if ttl==0&&r.refresh_token.is_none(){return None}
  Some(Account{name:r.name,uuid:r.uuid,token:r.token,expires:Instant::now()+Duration::from_secs(ttl),refresh_token:r.refresh_token})
 }).collect()
}
#[cfg(test)]mod migration_tests{use super::*;
 #[test]fn legacy_records_without_refresh_are_compatible(){let r:Record=serde_json::from_str(&format!(r#"{{"name":"Test","uuid":"{}","token":"dummy","expires":200}}"#,"a".repeat(32))).unwrap();assert_eq!(restore_records(vec![r],100).len(),1);}
 #[test]fn expired_records_survive_only_with_refresh(){let make=|refresh_token|Record{name:"Test".into(),uuid:"a".repeat(32),token:"dummy".into(),expires:10,refresh_token};assert!(restore_records(vec![make(None)],100).is_empty());let accounts=restore_records(vec![make(Some("test-refresh".into()))],100);assert!(accounts[0].expired()&&accounts[0].renewable());}
}
#[cfg(all(test,windows))]mod tests{use super::*;#[test]fn encrypted_roundtrip(){let d=tempfile::tempdir().unwrap();let a=Account{name:"Test".into(),uuid:"a".repeat(32),token:"dummy-test-token".into(),expires:Instant::now()+Duration::from_secs(60),refresh_token:Some("dummy-refresh-secret".into())};save(d.path(),"app",&[a]).unwrap();let bytes=std::fs::read(d.path().join("sessions.dpapi")).unwrap();assert!(!bytes.windows(b"dummy-test-token".len()).any(|x|x==b"dummy-test-token"));assert!(!bytes.windows(b"dummy-refresh-secret".len()).any(|x|x==b"dummy-refresh-secret"));assert_eq!(load(d.path(),"app").unwrap()[0].refresh_token.as_deref(),Some("dummy-refresh-secret"));assert!(load(d.path(),"other").unwrap().is_empty());clear(d.path()).unwrap();assert!(load(d.path(),"app").unwrap().is_empty());}}

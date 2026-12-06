//! Native public-client OAuth: system browser + PKCE, loopback-only callback.
// Never include response bodies, redirect targets, tokens or passwords in diagnostics.
use std::{io::{Read,Write},net::{TcpListener,TcpStream},sync::atomic::{AtomicBool,Ordering},time::{Duration,Instant}};
use base64::{Engine as _,engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest,Sha256};
use reqwest::{blocking::Client,Url};
type R<T>=Result<T,Box<dyn std::error::Error>>;
const AUTH:&str="https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const TOKEN:&str="https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE:&str="XboxLive.signin";
const REMEMBER_SCOPE:&str="XboxLive.signin offline_access";
pub struct Tokens{pub access:String,pub refresh:Option<String>}
#[derive(PartialEq,Eq)]
pub enum RenewFailure{Reauthenticate,Temporary}
fn random_secret()->R<String>{
 let mut bytes=[0u8;32];
 #[cfg(windows)]{
  #[link(name="bcrypt")]extern "system"{fn BCryptGenRandom(algorithm:*mut std::ffi::c_void,buffer:*mut u8,len:u32,flags:u32)->i32;}
  if unsafe{BCryptGenRandom(std::ptr::null_mut(),bytes.as_mut_ptr(),32,2)}!=0{return Err("Cannot generate OAuth secret".into())}
 }
 #[cfg(not(windows))]{std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;}
 Ok(URL_SAFE_NO_PAD.encode(bytes))
}
fn challenge(verifier:&str)->String{URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))}
fn authorization_url(id:&str,redirect:&str,state:&str,verifier:&str,remember:bool)->R<Url>{
 let mut url=Url::parse(AUTH)?;
 url.query_pairs_mut().append_pair("client_id",id).append_pair("response_type","code").append_pair("response_mode","query").append_pair("redirect_uri",redirect).append_pair("scope",if remember{REMEMBER_SCOPE}else{SCOPE}).append_pair("state",state).append_pair("code_challenge",&challenge(verifier)).append_pair("code_challenge_method","S256").append_pair("prompt","select_account");
 Ok(url)
}
enum Callback{Code(String),Denied,Ignore}
fn callback(target:&str,redirect:&Url,expected:&str)->Callback{
 if !target.starts_with("/?")||target.len()>8192||target.contains('#'){return Callback::Ignore}
 let Ok(url)=redirect.join(target)else{return Callback::Ignore};
 if url.origin()!=redirect.origin()||url.path()!="/"||url.fragment().is_some(){return Callback::Ignore}
 let mut state=None;let mut code=None;let mut error=None;
 for (k,v) in url.query_pairs(){
  let slot=match k.as_ref(){"state"=>&mut state,"code"=>&mut code,"error"=>&mut error,_=>continue};
  if slot.is_some(){return Callback::Ignore}*slot=Some(v.into_owned());
 }
 if state.as_deref()!=Some(expected){return Callback::Ignore}
 match (code,error){(Some(code),None) if !code.is_empty()&&code.len()<=4096=>Callback::Code(code),(None,Some(_))=>Callback::Denied,_=>Callback::Ignore}
}
fn read_callback(stream:&mut TcpStream,redirect:&Url,state:&str,cancel:&AtomicBool)->Callback{
 let _=stream.set_read_timeout(Some(Duration::from_millis(250)));
 let _=stream.set_write_timeout(Some(Duration::from_secs(1)));
 let until=Instant::now()+Duration::from_secs(2);
 let mut bytes=Vec::new();let mut buf=[0u8;1024];
 while bytes.len()<8192&&Instant::now()<until&&!cancel.load(Ordering::Relaxed){
  match stream.read(&mut buf){
   Ok(0)=>break,Ok(n)=>{bytes.extend_from_slice(&buf[..n]);if bytes.windows(4).any(|b|b==b"\r\n\r\n"){break}},
   Err(e) if matches!(e.kind(),std::io::ErrorKind::TimedOut|std::io::ErrorKind::WouldBlock)=>continue,Err(_)=>break
  }
 }
 if bytes.len()>8192{return Callback::Ignore}
 let Ok(raw)=std::str::from_utf8(&bytes)else{return Callback::Ignore};
 if !raw.contains("\r\n\r\n"){return Callback::Ignore}
 let mut lines=raw.split("\r\n");let Some(first)=lines.next()else{return Callback::Ignore};
 let mut parts=first.split_ascii_whitespace();
 let (Some("GET"),Some(target),Some(version),None)=(parts.next(),parts.next(),parts.next(),parts.next())else{return Callback::Ignore};
 if !matches!(version,"HTTP/1.1"|"HTTP/1.0"){return Callback::Ignore}
 let host=format!("localhost:{}",redirect.port().unwrap_or(80));
 let hosts=lines.take_while(|l|!l.is_empty()).filter_map(|l|l.split_once(':')).filter(|(k,_)|k.eq_ignore_ascii_case("host")).map(|(_,v)|v.trim()).collect::<Vec<_>>();
 if hosts.len()!=1||!hosts[0].eq_ignore_ascii_case(&host){return Callback::Ignore}
 let result=callback(target,redirect,state);
 let (status,body)=match &result{Callback::Code(_)=>("200 OK","Sign-in response received. Return to Venbu to finish authentication."),Callback::Denied=>("200 OK","Sign-in was not completed. Return to Venbu."),Callback::Ignore=>("400 Bad Request","Invalid sign-in callback.")};
 let _=write!(stream,"HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{body}",body.len());
 result
}
fn wait_code(listener:TcpListener,redirect:&Url,state:&str,cancel:&AtomicBool)->R<String>{
 listener.set_nonblocking(true)?;
 let until=Instant::now()+Duration::from_secs(300);
 while Instant::now()<until{
  if cancel.load(Ordering::Relaxed){return Err("Logowanie anulowane".into())}
  match listener.accept(){
   Ok((mut stream,peer)) if peer.ip().is_loopback()=>match read_callback(&mut stream,redirect,state,cancel){Callback::Code(code)=>return Ok(code),Callback::Denied=>return Err("Microsoft odrzucił lub anulował logowanie.".into()),Callback::Ignore=>{}},
   Ok(_)=>{},Err(e) if e.kind()==std::io::ErrorKind::WouldBlock=>std::thread::sleep(Duration::from_millis(50)),Err(_)=>return Err("Nie można odebrać odpowiedzi logowania.".into())
  }
 }
 Err("Upłynął czas logowania. Sprawdź rejestrację przekierowania http://localhost aplikacji Microsoft.".into())
}
fn token_response(response:reqwest::blocking::Response)->Result<Tokens,RenewFailure>{
 let status=response.status();let mut bytes=Vec::new();
 if response.take(256*1024+1).read_to_end(&mut bytes).is_err()||bytes.len()>256*1024{return Err(RenewFailure::Temporary)}
 let value:serde_json::Value=serde_json::from_slice(&bytes).map_err(|_|RenewFailure::Temporary)?;
 if !status.is_success(){return Err(if matches!(value["error"].as_str(),Some("invalid_grant"|"interaction_required"|"consent_required"|"login_required")){RenewFailure::Reauthenticate}else{RenewFailure::Temporary})}
 let access=value["access_token"].as_str().filter(|s|!s.is_empty()&&s.len()<=32768).ok_or(RenewFailure::Temporary)?.to_owned();
 let refresh=value["refresh_token"].as_str().filter(|s|!s.is_empty()&&s.len()<=32768).map(str::to_owned);
 Ok(Tokens{access,refresh})
}
pub fn authorize(c:&Client,id:&str,remember:bool,open:impl Fn(String),cancel:&AtomicBool)->R<Tokens>{
 let listener=TcpListener::bind(("127.0.0.1",0))?;
 let redirect=Url::parse(&format!("http://localhost:{}/",listener.local_addr()?.port()))?;
 let state=random_secret()?;let verifier=random_secret()?;
 let url=authorization_url(id,redirect.as_str(),&state,&verifier,remember)?;
 if cancel.load(Ordering::Relaxed){return Err("Logowanie anulowane".into())}
 open(url.to_string());
 let code=wait_code(listener,&redirect,&state,cancel)?;
 if cancel.load(Ordering::Relaxed){return Err("Logowanie anulowane".into())}
 let response=c.post(TOKEN).form(&[("client_id",id),("grant_type","authorization_code"),("code",code.as_str()),("redirect_uri",redirect.as_str()),("code_verifier",verifier.as_str()),("scope",if remember{REMEMBER_SCOPE}else{SCOPE})]).send().map_err(|_|"Nie można połączyć się z Microsoft.")?;
 let mut tokens=token_response(response).map_err(|_|"Microsoft nie zatwierdził sesji. Sprawdź rejestrację aplikacji i ponów logowanie.")?;
 if !remember{tokens.refresh=None}
 Ok(tokens)
}
pub fn renew(c:&Client,id:&str,refresh:&str)->Result<Tokens,RenewFailure>{
 let response=c.post(TOKEN).form(&[("client_id",id),("grant_type","refresh_token"),("refresh_token",refresh),("scope",REMEMBER_SCOPE)]).send().map_err(|_|RenewFailure::Temporary)?;
 token_response(response)
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn pkce_known_vector(){assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),"E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");}
 #[test]fn authorization_is_official_and_opt_in(){let url=authorization_url("test","http://localhost:45678/","state","verifier",false).unwrap();assert_eq!(url.host_str(),Some("login.microsoftonline.com"));assert!(url.query_pairs().any(|(k,v)|k=="scope"&&v==SCOPE));let url=authorization_url("test","http://localhost:45678/","state","verifier",true).unwrap();assert!(url.query_pairs().any(|(k,v)|k=="scope"&&v==REMEMBER_SCOPE));assert!(!url.query_pairs().any(|(k,_)|k=="code_verifier"||k=="client_secret"));}
 #[test]fn rejects_stale_duplicate_or_malformed_callbacks(){let url=Url::parse("http://localhost:45678/").unwrap();assert!(matches!(callback("/?state=expected&code=ok",&url,"expected"),Callback::Code(ref s) if s=="ok"));for s in ["/?state=bad&code=x","/?code=x","/?state=expected&state=expected&code=x","/?state=expected&code=x&code=y","/?state=expected&code=x&error=denied","/other?state=expected&code=x","//evil.example/?state=expected&code=x"]{assert!(matches!(callback(s,&url,"expected"),Callback::Ignore));}assert!(matches!(callback("/?state=expected&error=access_denied",&url,"expected"),Callback::Denied));}
 #[test]fn secrets_are_unique(){let a=random_secret().unwrap();let b=random_secret().unwrap();assert_eq!(a.len(),43);assert_ne!(a,b);}
}

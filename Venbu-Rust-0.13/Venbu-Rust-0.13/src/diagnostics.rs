use std::{fs,io::{Read,Seek,SeekFrom},path::Path};
fn classify(log:&str)->Vec<&'static str>{
 let whole=log.to_ascii_lowercase();let mut findings=Vec::new();
 let l=if let Some((_,tail))=whole.rsplit_once("---- minecraft crash report ----"){tail.split("-- system details --").next().unwrap_or(tail)}else{whole.as_str()};
 if l.contains("illegalclassloaderror")&&l.contains("pl.venbu.core")&&l.contains("venbu.mixins.json"){return vec!["Błąd pakietu Mixin Venbu Core; zaktualizuj launcher. Nie usuwaj pozostałych modów."];}
 for (patterns,msg) in [
  (&["stacktraceelement.getfilename()\" is null"][..],"Wtórna awaria raportu Minecraft; pierwotny wyjątek może być ukryty."),
  (&["redirect conflict. skipping vanillafix.crashui.mixins.json"][..],"Konflikt VanillaFix i NotEnoughCrashes; przetestuj bez obu modów obsługi awarii."),
  (&["gc overhead limit exceeded","to-space exhausted"][..],"JVM nie odzyskuje dość pamięci. Sprawdź trend heap w analizie sesji oraz liczbę aktywnych gier."),
  (&["unable to create native thread","native memory allocation (malloc) failed","the paging file is too small"][..],"Brakuje pamięci systemowej poza stertą Javy. Zamknij zbędne sesje i sprawdź pamięć wirtualną Windows."),
  (&["leak: release() was not called","leak: bytebuf.release() was not called"][..],"Możliwy wyciek buforów sieciowych. Porównaj zachowanie po rozłączeniu z serwerem."),
  (&["injectionerror: critical injection failure","invalidinjectionexception"][..],"Nie udało się zastosować wstrzyknięcia Mixin. Sprawdź mody ingerujące w tę samą funkcję gry."),
  (&["outofmemoryerror","could not reserve enough space"][..],"Problem z pamięcią JVM; sprawdź plan RAM."),
  (&["unsupportedclassversionerror"][..],"Niezgodna wersja Javy lub moda."),
  (&["mixinapplyerror","invalidmixinexception","mixin transformation"][..],"Możliwy konflikt Mixin; sprawdź zgodność modów."),
  (&["unsatisfiedlinkerror","failed to load native library"][..],"Problem z biblioteką natywną."),
  (&["glfw error","opengl error"][..],"Problem z OpenGL lub sterownikiem graficznym."),
  (&["modresolutionexception","incompatible mod set","incompatible mods found"][..],"Niezgodny zestaw modów lub brak zależności."),
  (&["could not find or load main class","classnotfoundexception"][..],"Brak klasy lub biblioteki gry. Narzędzia → Napraw pliki gry; jeśli błąd wróci, sprawdź zależności modów."),
  (&["nosuchmethoderror","nosuchfielderror"][..],"Niezgodne API moda: sprawdź wersję Minecraft, modloadera i zależności; wymień niezgodny JAR."),
  (&["duplicate mods","duplicate mod","duplicate fabric"][..],"Duplikat ID moda. Mody → Sprawdź zależności; pozostaw tylko jedną zgodną kopię."),
  (&["accessdeniedexception","permission denied"][..],"Brak dostępu do pliku. Zamknij Minecraft i poprzedni launcher, sprawdź uprawnienia folderu instancji."),
  (&["zip exception","zipexception","invalid loc header"][..],"Uszkodzony ZIP/JAR. Napraw pliki gry albo ponownie zainstaluj problematyczny mod."),
  (&["java.net.unknownhostexception","unknownhostexception","temporary failure in name resolution"][..],"Nie udało się rozwiązać adresu sieciowego. Sprawdź połączenie i DNS; nie reinstaluj gry bez potrzeby."),
  (&["no space left on device","not enough space on the disk","disk full"][..],"Brak miejsca na dysku. Zwolnij miejsce, nie usuwając światów ani kopii zapasowych."),
  (&["unrecognized vm option","unrecognized option: -xx:","could not create the java virtual machine"][..],"JVM odrzuciła parametry startowe. Sprawdź wersję Javy i użyj trybu awaryjnego Core."),
  (&["pkix path building failed","sslhandshakeexception","certificate_unknown"][..],"Problem z certyfikatem TLS. Sprawdź datę systemu, aktualizacje Javy i Windows; nie wyłączaj weryfikacji certyfikatów."),
  (&["connection timed out","connectexception","sockettimeoutexception"][..],"Połączenie sieciowe przekroczyło limit czasu. Sprawdź dostępność usług i spróbuj ponownie."),
  (&["exception_access_violation","fatal error has been detected"][..],"Awaria natywna JVM. Sprawdź sterowniki, wersję Javy i stabilność sprzętu.")
 ]{if patterns.iter().any(|p|l.contains(p)){findings.push(msg);}}
 findings
}
fn loader_resolution_failure(log:&str)->bool{
 log.lines().any(|line|{let l=line.to_ascii_lowercase();let fatal=l.contains("exception")||l.contains("[error]")||l.contains("/error]")||l.contains("level=\"error\"")||l.trim_start().starts_with("incompatible mods found");fatal&&(l.contains("modresolutionexception")||l.contains("incompatible mods found")||l.contains("incompatible mod set"))})
}
pub fn known_loader_resolution_failure(path:&Path)->bool{
 if !crate::mod_library::plain(path).is_ok_and(|m|m.is_file()){return false}
 let Ok(mut f)=fs::File::open(path)else{return false};let Ok(meta)=f.metadata()else{return false};if f.seek(SeekFrom::Start(meta.len().saturating_sub(1024*1024))).is_err(){return false}let mut b=Vec::new();if f.take(1024*1024).read_to_end(&mut b).is_err(){return false}loader_resolution_failure(&String::from_utf8_lossy(&b))
}
fn universal_summary(log:&str)->Option<String>{
 for l in log.lines().rev(){
  let Some(fields)=l.strip_prefix("VENBU_UNIVERSAL ")else{continue};
  let val=|name:&str|fields.split_ascii_whitespace().find_map(|field|{let(k,v)=field.split_once('=')?;if k==name{v.parse::<u64>().ok()}else{None}});
  let (Some(heap),Some(max),Some(gc),Some(window))=(val("heap_mib"),val("max_mib"),val("gc_ms"),val("window_ms"))else{continue};
  if max==0||heap>max||max>1048576||window>120000||gc>window{continue}
  return Some(format!("Universal Core (JVM): heap {heap}/{max} MiB, GC {gc} ms / {window} ms; bez pomiarów FPS."))
 }
 None
}
pub fn inspect(dir:&Path)->Result<String,String>{
 let p=dir.join("venbu-game.log");
 if !crate::mod_library::plain(&p).is_ok_and(|m|m.is_file()){return Err("Brak dostępnego zwykłego pliku logu gry.".into())}
 let mut f=fs::File::open(&p).map_err(|e|format!("Brak dostępnego logu gry: {e}"))?;
 let size=f.metadata().map_err(|e|e.to_string())?.len();let start=size.saturating_sub(1024*1024);
 f.seek(SeekFrom::Start(start)).map_err(|e|e.to_string())?;
 let mut bytes=Vec::new();f.take(1024*1024).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
 let log=String::from_utf8_lossy(&bytes);let findings=classify(&log);
 // Do not display raw log lines, credentials, usernames or server addresses.
 let mut report=if findings.is_empty(){format!("Nie rozpoznano typowych błędów w końcowych {} KB logu. To nie wyklucza awarii.",bytes.len()/1024)}else{format!("Rozpoznane kategorie: {}\n{}",findings.len(),findings.join("\n"))};for id in mixin_candidates(&log){report.push_str(&format!("\nŚlad Mixin · {id} — sprawdź zgodność tego moda i jego zależności. To wskazówka, nie potwierdzenie przyczyny."));}
 if let Some(s)=universal_summary(&log){report.push_str("\n");report.push_str(&s);}Ok(report)
}
#[cfg(test)]mod tests{use super::*;#[test]fn known_errors(){assert_eq!(classify("java.lang.OutOfMemoryError: Java heap space").len(),1);assert_eq!(classify("MixinApplyError and UnsupportedClassVersionError").len(),2);}#[test]fn no_raw_data(){assert!(classify("access_token=secret test name").is_empty());}}

pub fn support_report(dir:&Path,root:&Path)->Result<String,String>{
 use std::io::Write;
 std::fs::create_dir_all(root).map_err(|e|e.to_string())?;
 let mut report=tempfile::Builder::new().prefix("venbu-support-").suffix(".txt").tempfile_in(root).map_err(|e|e.to_string())?;
 let mut findings=Vec::new();
 for name in ["venbu-game.log","venbu-game.previous.log"]{
  let path=dir.join(name);if !crate::mod_library::plain(&path).is_ok_and(|m|m.is_file()){continue}
  let Ok(mut f)=fs::File::open(path)else{continue};let Ok(meta)=f.metadata()else{continue};
  if f.seek(SeekFrom::Start(meta.len().saturating_sub(1024*1024))).is_err(){continue}
  let mut bytes=Vec::new();if f.take(1024*1024).read_to_end(&mut bytes).is_err(){continue}
  for label in classify(&String::from_utf8_lossy(&bytes)){if !findings.contains(&label){findings.push(label)}}
 }
 writeln!(report,"Venbu {} — diagnostic classifications only",env!("CARGO_PKG_VERSION")).map_err(|e|e.to_string())?;
 if findings.is_empty(){writeln!(report,"No recognized error categories.").map_err(|e|e.to_string())?;}else{for finding in findings{writeln!(report,"{finding}").map_err(|e|e.to_string())?;}}
 report.as_file().sync_all().map_err(|e|e.to_string())?;
 let(_,path)=report.keep().map_err(|e|e.to_string())?;Ok(format!("Local support report: {}",path.display()))
}
#[cfg(test)]mod support_tests{use super::*;#[test]fn never_exports_raw_log(){let d=tempfile::tempdir().unwrap();let g=d.path().join("game");let r=d.path().join("report");fs::create_dir(&g).unwrap();fs::write(g.join("venbu-game.log"),b"OutOfMemoryError access_token=PRIVATE server=example.com").unwrap();support_report(&g,&r).unwrap();let p=fs::read_dir(r).unwrap().next().unwrap().unwrap().path();let text=fs::read_to_string(p).unwrap();assert!(text.contains("JVM"));assert!(!text.contains("PRIVATE"));assert!(!text.contains("example.com"));}}

#[cfg(test)]mod universal_tests{use super::*;#[test]fn bounded_numeric_only(){assert!(universal_summary("VENBU_UNIVERSAL heap_mib=300 max_mib=1024 gc_ms=2 window_ms=20000").unwrap().contains("300/1024"));assert!(universal_summary("VENBU_UNIVERSAL heap_mib=900 max_mib=100 gc_ms=2 window_ms=20000").is_none());assert!(universal_summary("VENBU_UNIVERSAL access_token=PRIVATE").is_none());}}

#[cfg(test)]mod crash_diagnostics_tests{use super::*;#[test]fn secondary_crash_is_not_original_cause(){let report=classify("Cannot invoke String.equals because the return value of \"java.lang.StackTraceElement.getFileName()\" is null");assert!(report.iter().any(|r|r.contains("Wtórna awaria")));assert!(classify("@Redirect conflict. Skipping vanillafix.crashui.mixins.json").iter().any(|r|r.contains("NotEnoughCrashes")));}}

#[cfg(test)]mod recovery_hint_tests{use super::*;#[test]fn actionable_startup_errors(){for (log,expected) in [("UnknownHostException","DNS"),("No space left on device","dysku"),("Unrecognized VM option","trybu awaryjnego")]{assert!(classify(log).iter().any(|s|s.contains(expected)));}}}

#[cfg(test)]mod core_package_diagnostics{use super::*;#[test]fn core_package_error_takes_priority_over_warnings(){let r=classify("ClassNotFoundException\nMixin transformation failed\nIllegalClassLoadError: pl.venbu.core.VenbuModManagerScreen is in a defined mixin package pl.venbu.core.* owned by venbu.mixins.json");assert_eq!(r.len(),1);assert!(r[0].contains("Venbu Core"));}}

#[cfg(test)]mod final_crash_tests{use super::*;#[test]fn report_excludes_previous_warnings(){let r=classify("WARN ClassNotFoundException\n---- Minecraft Crash Report ----\njava.lang.OutOfMemoryError\n-- System Details --\nClassNotFoundException");assert_eq!(r.len(),1);assert!(r[0].contains("pamięcią"));}#[test]fn skip_pointless_retry(){assert!(loader_resolution_failure("net.fabricmc.loader.impl.FormattedException: Incompatible mods found!"));assert!(!loader_resolution_failure("[main/WARN]: optional mod incompatibility"));}}

pub fn storage_report(dir:&Path)->Result<String,String>{
 fn walk(p:&Path,depth:u8,left:&mut usize)->Result<(u64,u64),String>{if depth>32||*left==0{return Err("Limit analizy folderu; wynik niepełny".into())}*left-=1;let m=crate::mod_library::plain(p).map_err(|e|e.to_string())?;if m.is_file(){return Ok((1,m.len()))}if !m.is_dir(){return Ok((0,0))}let(mut files,mut bytes)=(0u64,0u64);for entry in fs::read_dir(p).map_err(|e|e.to_string())?{let entry=entry.map_err(|e|e.to_string())?;let(f,b)=walk(&entry.path(),depth+1,left)?;files=files.saturating_add(f);bytes=bytes.saturating_add(b);}Ok((files,bytes))}
 let mut report=String::from("SMART STORAGE · read-only\n");let mut left=100000usize;for folder in ["mods","resourcepacks","shaderpacks","saves","logs","crash-reports","venbu-mod-update-backups"]{let path=dir.join(folder);if !path.exists(){continue}match walk(&path,0,&mut left){Ok((f,b))=>report.push_str(&format!("{folder}: {f} files · {:.1} MiB\n",b as f64/1048576.)),Err(e)=>report.push_str(&format!("{folder}: {e}\n"))}}
 report.push_str("No files deleted. Review old logs and backups manually; keep worlds and active mods.");Ok(report)
}
#[cfg(test)]mod storage_tests{use super::*;#[test]fn report_preserves_files(){let d=tempfile::tempdir().unwrap();let p=d.path().join("mods");fs::create_dir(&p).unwrap();fs::write(p.join("a.jar"),b"data").unwrap();assert!(storage_report(d.path()).unwrap().contains("mods: 1 files"));assert_eq!(fs::read(p.join("a.jar")).unwrap(),b"data");}}

pub fn guardian_report(dir:&Path,mc:&str,loader:&str)->Result<String,String>{
 use std::io::BufRead;
 let read_key=|path:&Path,prefix:&str|->Option<String>{
  if !crate::mod_library::plain(path).is_ok_and(|m|m.is_file()){return None}
  let f=fs::File::open(path).ok()?;let mut line=String::new();std::io::BufReader::new(f.take(256)).read_line(&mut line).ok()?;
  let key=line.trim_end().strip_prefix(prefix)?;if key.len()!=40||!key.bytes().all(|b|b.is_ascii_hexdigit()){return None}Some(key.to_owned())
 };
 let clean=read_key(&dir.join("venbu-last-clean-context.txt"),"");
 let current=read_key(&dir.join("venbu-game.log"),"VENBU_CONTEXT ");
 let state=match(clean,current){(Some(a),Some(b)) if a==b=>"Last logged context matches the last normal clean exit.",(Some(_),Some(_))=>"Last logged context differs from the last normal clean exit.",_=>"No verified clean context available."};
 let mut out=format!("Smart Guardian\nMinecraft {mc} · {loader}\n{state}\nContext marker is advisory, not a restorable backup.\n\n");
 out.push_str(&inspect(dir).unwrap_or_else(|e|e));out.push_str("\n\n");
 out.push_str(&crate::mod_library::dependency_report(dir,mc,loader).unwrap_or_else(|e|format!("Mod diagnostics: {e}")));
 Ok(out)
}
#[cfg(test)]mod guardian_report_tests{use super::*;#[test]fn compares_context_without_exporting_it(){let d=tempfile::tempdir().unwrap();fs::create_dir(d.path().join("mods")).unwrap();let key="0123456789012345678901234567890123456789";fs::write(d.path().join("venbu-last-clean-context.txt"),key).unwrap();fs::write(d.path().join("venbu-game.log"),format!("VENBU_CONTEXT {key}\nOutOfMemoryError PRIVATE_TOKEN")).unwrap();let r=guardian_report(d.path(),"1.21.4","fabric").unwrap();assert!(r.contains("matches"));assert!(!r.contains(key));assert!(!r.contains("PRIVATE_TOKEN"));}}

fn mixin_candidates(log:&str)->std::collections::BTreeSet<String>{
 let mut ids=std::collections::BTreeSet::new();
 for line in log.lines().rev(){
  if !line.contains("Mixin")&&!line.contains("mixin"){continue}
  let Some((_,tail))=line.split_once("from mod ") else{continue};
  let id=tail.split_ascii_whitespace().next().unwrap_or("").trim_matches(|c|matches!(c,':'|','|')'));
  if (2..=64).contains(&id.len())&&id.as_bytes()[0].is_ascii_lowercase()&&id.bytes().all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||c==b'_'||c==b'-'){ids.insert(id.to_owned());}
  if ids.len()==4{break}
 }
 ids
}
#[test]fn mixin_report_only_extracts_ids(){
 let ids=mixin_candidates("Mixin error from mod sodium: failed\nMixin from mod ../path\nMixin from mod user@example.com");
 assert_eq!(ids.len(),1);assert!(ids.contains("sodium"));
}

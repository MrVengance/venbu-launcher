//! Local summaries of sampled Core metrics, not continuous per-frame benchmarks.
use std::{fs,io::{Read,Seek,SeekFrom,Write},path::{Path,PathBuf}};
type R<T>=Result<T,Box<dyn std::error::Error>>;
const MAX_LOG:u64=8*1024*1024;
const MAX_SAMPLES:usize=2000;
#[derive(Clone,Debug)]pub struct Report{pub current:Vec<(f64,f64)>,pub previous:Vec<(f64,f64)>,pub summary:String}
#[derive(Clone,Copy,Debug)]struct Sample{fps:f64,p95:f64,low:f64,low01:f64,heap:f64,gc:f64,target:f64,level:f64,modules:Option<u8>,stutters:Option<u64>,max_frame:Option<f64>,render_wall:Option<f64>,frames:Option<f64>,nanos:Option<f64>,client_cpu:Option<f64>,gpu_ms:Option<f64>,bottleneck:Option<u8>,vram_total:Option<f64>,vram_free:Option<f64>,occlusion_owners:Option<u8>}
fn sample(line:&str)->Option<Sample>{
 let (_,fields)=line.split_once("VENBU_METRICS ")?;
 let mut v=[None;20];
 for field in fields.split_ascii_whitespace(){let Some((k,x))=field.split_once('=')else{continue};let(i,max)=match k{"fps"=>(0,100000.),"p95_ms"=>(1,2000.),"low1_fps"=>(2,100000.),"low01_fps"=>(3,100000.),"heap_mib"=>(4,1048576.),"gc_ms"=>(5,3600000.),"target"=>(6,360.),"level"=>(7,2.),"modules"=>(8,15.),"stutters"=>(9,10000000.),"max_frame_ms"=>(10,2000.),"render_wall_ms"=>(11,2000.),"frames"=>(12,100000000.),"window_ns"=>(13,100000000000.),"client_cpu_pct"=>(14,100.),"gpu_sample_ms"=>(15,2000.),"bottleneck"=>(16,4.),"vram_total_mib"=>(17,1048576.),"vram_free_mib"=>(18,1048576.),"occlusion_owners"=>(19,31.),_=>continue};
 let n:f64=x.parse().ok()?;if (i==14||i==15||i==17||i==18)&&n == -1.{continue}if !n.is_finite()||n<0.||n>max||v[i].is_some(){return None}v[i]=Some(n);}
 Some(Sample{fps:v[0]?,p95:v[1]?,low:v[2]?,low01:v[3]?,heap:v[4]?,gc:v[5]?,target:v[6]?,level:v[7]?,modules:v[8].filter(|n|n.fract()==0.).map(|n|n as u8),stutters:v[9].filter(|n|n.fract()==0.).map(|n|n as u64),max_frame:v[10],render_wall:v[11],frames:v[12].filter(|n|*n>0.&&n.fract()==0.),nanos:v[13].filter(|n|*n>0.),client_cpu:v[14],gpu_ms:v[15],bottleneck:v[16].filter(|n|n.fract()==0.).map(|n|n as u8),vram_total:v[17],vram_free:v[18],occlusion_owners:v[19].filter(|n|n.fract()==0.).map(|n|n as u8)})
}
fn load(path:&Path)->R<Vec<Sample>>{
 if !crate::mod_library::plain(path).is_ok_and(|m|m.is_file()){return Err("Brak dostępnego zwykłego pliku pomiarów Core.".into())}
 let mut f=fs::File::open(path)?;let len=f.metadata()?.len();f.seek(SeekFrom::Start(len.saturating_sub(MAX_LOG)))?;
 let mut b=Vec::new();f.take(MAX_LOG).read_to_end(&mut b)?;
 let text=String::from_utf8_lossy(&b);let mut data=text.lines().rev().filter_map(sample).take(MAX_SAMPLES).collect::<Vec<_>>();data.reverse();
 if data.is_empty(){return Err("Brak pomiarów Core. Uruchom obsługiwaną wersję Fabric i zagraj przed analizą.".into())}Ok(data)
}
fn mean(data:&[Sample],f:impl Fn(&Sample)->f64)->f64{data.iter().map(f).sum::<f64>()/data.len() as f64}
fn session_fps(data:&[Sample])->f64{
 if data.iter().all(|s|s.frames.is_some()&&s.nanos.is_some()){
  let frames=data.iter().filter_map(|s|s.frames).sum::<f64>();let time=data.iter().filter_map(|s|s.nanos).sum::<f64>();if time>0.{return frames*1e9/time;}
 }mean(data,|s|s.fps)
}
fn context(path:&Path)->Option<String>{
 use std::io::BufRead;
 if !crate::mod_library::plain(path).is_ok_and(|m|m.is_file()){return None}
 let f=fs::File::open(path).ok()?;let mut s=String::new();std::io::BufReader::new(f.take(256)).read_line(&mut s).ok()?;
 let key=s.trim_end().strip_prefix("VENBU_CONTEXT ")?;
 (key.len()==40&&key.bytes().all(|b|b.is_ascii_hexdigit())).then(||key.to_owned())
}
pub fn report(dir:&Path)->Result<Report,String>{
 let data=load(&dir.join("venbu-game.log")).map_err(|e|e.to_string())?;
 let previous=load(&dir.join("venbu-game.previous.log")).unwrap_or_default();
 let summarize=|d:&[Sample]|format!("{} próbek · {:.1} FPS · 1% low {:.1} · p95 {:.2} ms · heap {:.0} MiB · adaptacja {:.0}%",d.len(),session_fps(d),mean(d,|s|s.low),mean(d,|s|s.p95),mean(d,|s|s.heap),100.*mean(d,|s|if s.level>0.{1.}else{0.}));
 let mut summary=format!("Bieżąca sesja: {}",summarize(&data));
 let mut lows=data.iter().map(|s|s.low).collect::<Vec<_>>();lows.sort_by(f64::total_cmp);
 let peak=data.iter().map(|s|s.heap).fold(0.,f64::max);
 summary.push_str(&format!("\n1% low · mediana okien {:.1} FPS · najsłabsze okno {:.1} FPS · szczyt heap {:.0} MiB",lows[lows.len()/2],lows[0],peak));
 if let Some(delta)=heap_trend(&data){summary.push_str(&format!("\nMożliwy wyciek pamięci · minima użycia heap w oknach z GC wzrosły o {delta:.0} MiB. Powtórz pomiar w tej samej lokalizacji po załadowaniu świata."));}
 if let Some(ms)=preparation_ms(&dir.join("venbu-game.log")){summary.push_str(&format!("\nLauncher preparation (before JVM start): {:.2} s",ms as f64/1000.));}
 if let Some(max)=data.iter().filter_map(|s|s.max_frame).reduce(f64::max){let stutters:u64=data.iter().filter_map(|s|s.stutters).sum();summary.push_str(&format!("\nSkoki > 2× budżet: {stutters} · najdłuższa klatka: {max:.2} ms (z zachowanych okien)"));}
 if let Some(last)=data.iter().rev().find_map(|s|s.modules){let names=[(1,"cząsteczki"),(2,"cienie"),(4,"chunki"),(8,"encje")].into_iter().filter(|(bit,_)|last&bit!=0).map(|(_,name)|name).collect::<Vec<_>>();summary.push_str(&format!("\nOstatnie aktywne moduły: {}",if names.is_empty(){"brak".into()}else{names.join(", ")}));}
 if !previous.is_empty(){let old=session_fps(&previous);let new=session_fps(&data);summary.push_str(&format!("\nPoprzednia sesja: {}",summarize(&previous)));let current_context=context(&dir.join("venbu-game.log"));let comparable=current_context.is_some()&&current_context==context(&dir.join("venbu-game.previous.log"));if old>0.&&comparable{summary.push_str(&format!("\nRóżnica FPS (ten sam kontekst; nie kontrolowany benchmark): {:+.1}%",100.*(new/old-1.)));let p=mean(&previous,|s|s.p95);let q=mean(&data,|s|s.p95);let l=mean(&previous,|s|s.low);let k=mean(&data,|s|s.low);if p>0.&&q>0.{summary.push_str(&format!("\nZmiana średniego p95 okien: {:+.1}% (mniej = lepiej)",100.*(q/p-1.)));}if l>0.&&k>0.{summary.push_str(&format!("\nZmiana średniego 1% low okien: {:+.1}% (więcej = lepiej)",100.*(k/l-1.)));}}else{summary.push_str("\nInny lub nieznany kontekst sesji — pominięto procentową ocenę przyrostu FPS.");}}
 if let Some(cpu)=data.iter().rev().find_map(|s|s.client_cpu){summary.push_str(&format!("\nClient thread CPU time: {cpu:.1}% of wall time (not GPU load)."));}
 if let Some(gpu)=data.iter().rev().find_map(|s|s.gpu_ms){summary.push_str(&format!("\nSampled GPU command interval: {gpu:.3} ms (not GPU utilization)."));}
 if let Some((total,free))=data.iter().rev().find_map(|s|s.vram_total.zip(s.vram_free).filter(|(t,f)|*t>0.&&*f<=*t)){summary.push_str(&format!("\nVRAM (NVX, szacunek sterownika): {:.0}/{:.0} MiB dostępne.",free,total));}
 if let Some(mask)=data.iter().rev().find_map(|s|s.occlusion_owners){let owners=[(1,"renderer"),(2,"entity culling"),(4,"surface culling"),(8,"particle"),(16,"atlas")];let names=owners.iter().filter(|(bit,_)|mask&*bit!=0).map(|(_,name)|*name).collect::<Vec<_>>();summary.push_str(&format!("\nOcclusion Manager — detected providers: {}",if names.is_empty(){"none".to_owned()}else{names.join(", ")}));}
 let mut counts=[0usize;5];for s in &data{if let Some(v)=s.bottleneck{counts[v as usize]+=1;}}
 if counts.iter().sum::<usize>()>0{let labels=["nieokreślone","CPU (wątek klienta)","GPU (szacunek)","pamięć/GC","frametime"];let parts=counts.iter().enumerate().filter(|(_,n)|**n>0).map(|(i,n)|format!("{}: {}",labels[i],n)).collect::<Vec<_>>();summary.push_str(&format!("\nSzacowane ograniczenia w oknach: {}",parts.join(", ")));}
 summary.push_str("\nPorównuj te same ustawienia, trasę i wersję gry; to próbki okien, nie kontrolowany benchmark.");
 let series=|d:&[Sample]|d.iter().map(|s|(s.fps,s.p95)).collect::<Vec<_>>();
 Ok(Report{current:series(&data),previous:series(&previous),summary})
}
pub fn analyze(dir:&Path,report_root:&Path)->R<String>{
 let data=load(&dir.join("venbu-game.log"))?;
 fs::create_dir_all(report_root)?;let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
 let path:PathBuf=report_root.join(format!("venbu-benchmark-{}-{stamp}.csv",std::process::id()));
 let mut out=fs::OpenOptions::new().create_new(true).write(true).open(&path)?;
 writeln!(out,"sample,fps,p95_ms,low1_fps,low01_fps,heap_mib,gc_ms,target,adaptive_level,modules,stutters,max_frame_ms,render_wall_ms,client_cpu_pct,gpu_sample_ms,bottleneck,vram_total_mib,vram_free_mib,occlusion_owners")?;
 for(i,s)in data.iter().enumerate(){writeln!(out,"{},{:.2},{:.2},{:.2},{:.2},{:.0},{:.0},{:.0},{:.0},{},{},{},{},{},{},{},{},{},{}",i+1,s.fps,s.p95,s.low,s.low01,s.heap,s.gc,s.target,s.level,s.modules.map(|v|v.to_string()).unwrap_or_default(),s.stutters.map(|v|v.to_string()).unwrap_or_default(),s.max_frame.map(|v|format!("{v:.2}")).unwrap_or_default(),s.render_wall.map(|v|format!("{v:.3}")).unwrap_or_default(),s.client_cpu.map(|v|format!("{v:.2}")).unwrap_or_default(),s.gpu_ms.map(|v|format!("{v:.3}")).unwrap_or_default(),s.bottleneck.map(|v|v.to_string()).unwrap_or_default(),s.vram_total.map(|v|format!("{v:.0}")).unwrap_or_default(),s.vram_free.map(|v|format!("{v:.0}")).unwrap_or_default(),s.occlusion_owners.map(|v|v.to_string()).unwrap_or_default())?;}
 out.sync_all()?;
 Ok(format!("Próbki: {} | Średnie z okien: {:.1} FPS, 1% low {:.1}, 0.1% low {:.1}, p95 {:.2} ms, heap {:.0} MiB. To średnie okresowych pomiarów, nie globalne percentyle. CSV: {}",data.len(),session_fps(&data),mean(&data,|s|s.low),mean(&data,|s|s.low01),mean(&data,|s|s.p95),mean(&data,|s|s.heap),path.display()))
}
#[cfg(test)]mod tests{use super::*;const LINE:&str="VENBU_METRICS fps=180.0 p95_ms=6.0 low1_fps=160.0 low01_fps=140.0 heap_mib=2048 gc_ms=20 memory_pressure=false gc_pressure=0 target=180 level=0";#[test]fn parses_only_finite_metrics(){let s=sample(LINE).unwrap();assert_eq!(s.fps,180.);assert_eq!(s.heap,2048.);assert!(sample(&LINE.replace("fps=180.0","fps=NaN")).is_none());assert!(sample("random game log").is_none());assert!(sample(&LINE.replace("target=180","target=9999")).is_none());}#[test]fn average(){let a=sample(LINE).unwrap();let b=Sample{fps:120.,..a};assert_eq!(mean(&[a,b],|s|s.fps),150.);}}

#[cfg(test)]mod extended_tests{use super::*;#[test]fn extended_and_legacy(){let line="VENBU_METRICS fps=180 p95_ms=6 low1_fps=160 low01_fps=140 heap_mib=2048 gc_ms=20 target=180 level=0";assert!(sample(line).unwrap().modules.is_none());let s=sample(&format!("{line} modules=5 stutters=8 max_frame_ms=40 render_wall_ms=3.1")).unwrap();assert_eq!(s.modules,Some(5));assert_eq!(s.stutters,Some(8));assert_eq!(s.max_frame,Some(40.));assert_eq!(s.render_wall,Some(3.1));assert!(sample(&format!("{line} modules=16")).is_none());}}

#[cfg(test)]mod weighted_tests{use super::*;#[test]fn actual_duration_weight(){let line="VENBU_METRICS fps=100 p95_ms=10 low1_fps=100 low01_fps=100 heap_mib=100 gc_ms=0 target=100 level=0";let a=sample(&format!("{line} frames=300 window_ns=3000000000")).unwrap();let b=sample(&format!("{} frames=200 window_ns=1000000000",line.replace("fps=100","fps=200"))).unwrap();assert_eq!(session_fps(&[a,b]),125.);}}

pub fn gc_recommendation(path:&Path,key:&str,major:u64,ram:u32,enabled:bool)->bool{
 if !enabled||!crate::mod_library::plain(path).is_ok_and(|m|m.is_file()){return false}
 use std::io::BufRead;
 let Ok(mut f)=fs::File::open(path)else{return false};let mut first=String::new();
 if std::io::BufReader::new((&mut f).take(256)).read_line(&mut first).is_err()||first.trim_end()!=format!("VENBU_CONTEXT {key}"){return false}
 let mut second=String::new();let Ok(file)=fs::File::open(path)else{return false};let mut reader=std::io::BufReader::new(file.take(512));let mut ignored=String::new();if reader.read_line(&mut ignored).is_err()||reader.read_line(&mut second).is_err(){return false}
 let Ok(data)=load(path)else{return false};
 // The adaptive collector must not learn from a mixture of legacy and timed
 // windows; a partial denominator would exaggerate garbage-collection pressure.
 if !data.iter().all(|s|s.frames.is_some()&&s.nanos.is_some_and(|ns|ns>=1_000_000.&&s.gc*1e6<=ns)){return false}
 let frames=data.iter().filter_map(|s|s.frames).sum::<f64>() as u64;
 let elapsed=(data.iter().filter_map(|s|s.nanos).sum::<f64>()/1e6) as u64;
 let gc=data.iter().map(|s|s.gc).sum::<f64>() as u64;
 if second.trim_end()=="VENBU_GC ZGC"&&major>=21&&ram>=6&&crate::performance::logical_cpus()>=8&&frames>=1000&&elapsed>=30000&&gc<=elapsed{return true}
 crate::performance::recommend_zgc(major,ram,crate::performance::logical_cpus(),enabled,true,frames,elapsed,gc,mean(&data,|s|s.p95))
}

#[cfg(test)]mod bottleneck_tests{use super::*;#[test]fn optional_and_bounded(){let l="VENBU_METRICS fps=100 p95_ms=10 low1_fps=100 low01_fps=100 heap_mib=100 gc_ms=0 target=100 level=0";assert_eq!(sample(l).unwrap().bottleneck,None);assert_eq!(sample(&format!("{l} bottleneck=2")).unwrap().bottleneck,Some(2));assert!(sample(&format!("{l} bottleneck=5")).is_none());}}

#[cfg(test)]mod vram_tests{use super::*;#[test]fn optional_counters(){let l="VENBU_METRICS fps=100 p95_ms=10 low1_fps=100 low01_fps=100 heap_mib=100 gc_ms=0 target=100 level=0";assert_eq!(sample(&format!("{l} vram_total_mib=-1 vram_free_mib=-1")).unwrap().vram_total,None);assert_eq!(sample(&format!("{l} vram_total_mib=12288 vram_free_mib=2048")).unwrap().vram_free,Some(2048.));}}

#[cfg(test)]mod occlusion_tests{use super::*;#[test]fn optional_owner_mask(){let l="VENBU_METRICS fps=100 p95_ms=10 low1_fps=100 low01_fps=100 heap_mib=100 gc_ms=0 target=100 level=0";assert_eq!(sample(l).unwrap().occlusion_owners,None);assert_eq!(sample(&format!("{l} occlusion_owners=31")).unwrap().occlusion_owners,Some(31));assert!(sample(&format!("{l} occlusion_owners=32")).is_none());}}

#[cfg(test)]mod context_tests{use super::*;#[test]fn bounded_context(){let d=tempfile::tempdir().unwrap();let p=d.path().join("log");fs::write(&p,"VENBU_CONTEXT 0123456789012345678901234567890123456789\n").unwrap();assert!(context(&p).is_some());fs::write(&p,"VENBU_SAFE_RETRY early_exit=1\n").unwrap();assert!(context(&p).is_none());}}

#[cfg(test)]mod collector_window_tests{use super::*;#[test]fn partial_or_inconsistent_windows_do_not_trigger_gc_learning(){let d=tempfile::tempdir().unwrap();let p=d.path().join("log");let key="test";let line="VENBU_METRICS fps=100 p95_ms=20 low1_fps=50 low01_fps=30 heap_mib=3000 gc_ms=3000 target=100 level=0";fs::write(&p,format!("VENBU_CONTEXT {key}\nVENBU_GC ZGC\n{line} frames=4000 window_ns=40000000000\n{line}\n")).unwrap();assert!(!gc_recommendation(&p,key,21,8,true));fs::write(&p,format!("VENBU_CONTEXT {key}\nVENBU_GC ZGC\n{line} frames=4000 window_ns=1000000\n")).unwrap();assert!(!gc_recommendation(&p,key,21,8,true));}}

#[derive(Clone,Debug,serde::Serialize,serde::Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SessionRecord{pub schema:u8,pub captured:u64,pub context:String,pub digest:String,pub samples:usize,pub seconds:f64,pub fps:f64,pub low1:f64,pub low01:f64,pub p95:f64,pub heap:f64}
impl SessionRecord{
 fn valid(&self)->bool{self.schema==1&&self.context.len()==40&&self.context.bytes().all(|b|b.is_ascii_hexdigit())&&self.digest.len()==64&&self.digest.bytes().all(|b|b.is_ascii_hexdigit())&&(1..=MAX_SAMPLES).contains(&self.samples)&&[(self.seconds,200000.),(self.fps,100000.),(self.low1,100000.),(self.low01,100000.),(self.p95,2000.),(self.heap,1048576.)].into_iter().all(|(v,max)|v.is_finite()&&v>=0.&&v<=max)&&self.seconds>0.&&self.fps>0.&&self.p95>0.}
}
fn session_record(path:&Path)->R<SessionRecord>{
 use sha2::{Digest,Sha256};
 let key=context(path).ok_or("Unknown measurement context")?;
 let data=load(path)?;
 if !data.iter().all(|s|s.frames.is_some()&&s.nanos.is_some()){return Err("Session lacks complete timed windows".into())}
 let seconds=data.iter().filter_map(|s|s.nanos).sum::<f64>()/1e9;
 if seconds<30.{return Err("Record at least 30 seconds of gameplay".into())}
 let mut hasher=Sha256::new();hasher.update(key.as_bytes());
 for s in &data{for n in [s.fps,s.p95,s.low,s.low01,s.heap,s.gc,s.target,s.level,s.frames.unwrap_or(0.),s.nanos.unwrap_or(0.)]{hasher.update(n.to_le_bytes());}}
 let record=SessionRecord{schema:1,captured:std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs(),context:key,digest:format!("{:x}",hasher.finalize()),samples:data.len(),seconds,fps:session_fps(&data),low1:mean(&data,|s|s.low),low01:mean(&data,|s|s.low01),p95:mean(&data,|s|s.p95),heap:mean(&data,|s|s.heap)};
 if !record.valid(){return Err("Invalid measurement record".into())}Ok(record)
}
pub fn archive(dir:&Path,root:&Path)->R<String>{
 crate::guardian::ensure_game_stopped(dir)?;
 let r=session_record(&dir.join("venbu-game.log"))?;
 fs::create_dir_all(root)?;if !crate::mod_library::plain(root)?.is_dir(){return Err("Invalid history folder".into())}
 let path=root.join(format!("{}.json",r.digest));
 if path.exists(){return Ok("This measurement is already archived.".into())}
 let mut tmp=tempfile::NamedTempFile::new_in(root)?;serde_json::to_writer(&mut tmp,&r)?;tmp.flush()?;tmp.as_file().sync_all()?;tmp.persist_noclobber(path)?;
 Ok(format!("Archived {:.0} seconds · {:.1} FPS · {:.2} ms p95.",r.seconds,r.fps,r.p95))
}
pub fn history(root:&Path,key:Option<&str>)->Vec<SessionRecord>{
 let Some(key)=key else{return vec![]};if !crate::mod_library::plain(root).is_ok_and(|m|m.is_dir()){return vec![]}
 let Ok(entries)=fs::read_dir(root)else{return vec![]};let mut rows=Vec::new();
 for entry in entries.take(4096).flatten(){let p=entry.path();if p.extension().and_then(|x|x.to_str())!=Some("json")||!crate::mod_library::plain(&p).is_ok_and(|m|m.is_file()&&m.len()<=4096){continue}
  let Ok(f)=fs::File::open(&p)else{continue};let mut b=Vec::new();if f.take(4097).read_to_end(&mut b).is_err()||b.len()>4096{continue}
  let Ok(r)=serde_json::from_slice::<SessionRecord>(&b)else{continue};if r.valid()&&r.context==key&&p.file_stem().and_then(|x|x.to_str())==Some(r.digest.as_str()){rows.push(r);}
 }
 rows.sort_by(|a,b|b.captured.cmp(&a.captured).then_with(||a.digest.cmp(&b.digest)));rows.truncate(20);rows
}
pub fn history_for(dir:&Path,root:&Path)->Vec<SessionRecord>{let key=context(&dir.join("venbu-game.log"));history(root,key.as_deref())}
#[cfg(test)]mod history_tests{use super::*;#[test]fn captures_only_numeric_context_and_deduplicates(){let d=tempfile::tempdir().unwrap();let game=d.path().join("game");let root=d.path().join("history");fs::create_dir(&game).unwrap();let key="0123456789012345678901234567890123456789";let line="VENBU_METRICS fps=100 p95_ms=10 low1_fps=90 low01_fps=80 heap_mib=1000 gc_ms=0 target=100 level=0 frames=300 window_ns=3000000000";fs::write(game.join("venbu-game.log"),format!("VENBU_CONTEXT {key}\nPRIVATE_TOKEN_MARKER\n{}",format!("{line}\n").repeat(10))).unwrap();archive(&game,&root).unwrap();archive(&game,&root).unwrap();let rows=history_for(&game,&root);assert_eq!(rows.len(),1);assert_eq!(rows[0].seconds,30.);assert_eq!(rows[0].fps,100.);assert!(history(&root,Some("other")).is_empty());let raw=fs::read_to_string(fs::read_dir(&root).unwrap().next().unwrap().unwrap().path()).unwrap();assert!(!raw.contains("PRIVATE"));}}

fn preparation_ms(path:&Path)->Option<u64>{
 use std::io::BufRead;
 if !crate::mod_library::plain(path).is_ok_and(|m|m.is_file()){return None}
 let f=fs::File::open(path).ok()?;let mut lines=std::io::BufReader::new(f.take(1024)).lines();
 let first=lines.next()?.ok()?;if !first.strip_prefix("VENBU_CONTEXT ").is_some_and(|s|s.len()==40&&s.bytes().all(|b|b.is_ascii_hexdigit())){return None}
 let second=lines.next()?.ok()?;if !matches!(second.as_str(),"VENBU_GC G1"|"VENBU_GC ZGC"){return None}
 let third=lines.next()?.ok()?;if third!="VENBU_STARTUP_SAFE_MODE false"{return None}
 let fourth=lines.next()?.ok()?;let n=fourth.strip_prefix("VENBU_PREPARATION_MS ")?.parse::<u64>().ok()?;(n<=3_600_000).then_some(n)
}
#[cfg(test)]mod startup_tests{use super::*;#[test]fn only_normal_header_is_accepted(){let d=tempfile::tempdir().unwrap();let p=d.path().join("log");let h="VENBU_CONTEXT 0123456789012345678901234567890123456789\nVENBU_GC G1\nVENBU_STARTUP_SAFE_MODE false\nVENBU_PREPARATION_MS 1234\n";fs::write(&p,h).unwrap();assert_eq!(preparation_ms(&p),Some(1234));fs::write(&p,h.replace("false","true")).unwrap();assert_eq!(preparation_ms(&p),None);fs::write(&p,h.replace("1234","999999999")).unwrap();assert_eq!(preparation_ms(&p),None);}}

#[derive(Default)]
pub struct SampleTail{
 cursor:u64,observed:u64,bytes:Vec<u8>,last:Option<(u64,f64,f64)>
}
impl SampleTail{
 pub fn update(&mut self,path:&Path)->Option<(f64,f64)>{
  let meta=crate::mod_library::plain(path).ok()?;
  if !meta.is_file(){return None}
  let end=meta.len();
  if end<self.observed{self.cursor=0;self.last=None;}
  let start=self.cursor.max(end.saturating_sub(65536));
  let mut file=fs::File::open(path).ok()?;
  file.seek(SeekFrom::Start(start)).ok()?;
  self.bytes.clear();
  file.take(end-start).read_to_end(&mut self.bytes).ok()?;
  self.observed=end;
  // Leave incomplete lines for the next poll, including a split UTF-8 character.
  let complete=self.bytes.iter().rposition(|b|*b==b'\n').map_or(0,|i|i+1);
  self.cursor=start+complete as u64;
  let mut pos=self.cursor;
  for line in self.bytes[..complete].split_inclusive(|b|*b==b'\n').rev(){
   if let Some(s)=std::str::from_utf8(line).ok().and_then(sample){
    self.last=Some((pos,s.fps,s.heap));break
   }
   pos=pos.saturating_sub(line.len() as u64);
  }
  self.last.filter(|(at,_,_)|end.saturating_sub(*at)<=65536).map(|(_,fps,heap)|(fps,heap))
 }
}
#[test]
fn incremental_metrics_handle_partial_lines_and_truncation(){
 let d=tempfile::tempdir().unwrap();let path=d.path().join("game.log");
 let mut tail=SampleTail::default();
 let line="VENBU_METRICS fps=180 p95_ms=6 low1_fps=160 low01_fps=140 heap_mib=100 gc_ms=0 target=100 level=0";
 fs::write(&path,line).unwrap();assert_eq!(tail.update(&path),None);
 fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"\n").unwrap();
 assert_eq!(tail.update(&path),Some((180.,100.)));
 fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"tick\n").unwrap();
 assert_eq!(tail.update(&path),Some((180.,100.)));assert_eq!(tail.bytes.len(),5);
 fs::write(&path,b"new\n").unwrap();assert_eq!(tail.update(&path),None);
}

// Compare low water marks across sustained windows with observed GC activity.
fn heap_trend(data:&[Sample])->Option<f64>{
 let rows=&data[data.len().saturating_sub(240)..];
 if rows.len()<48||rows.iter().filter_map(|s|s.nanos).sum::<f64>()<180e9{return None}
 let mut floors=Vec::new();
 for i in 0..4{
  let block=&rows[i*rows.len()/4..(i+1)*rows.len()/4];
  let values=block.iter().filter(|s|s.gc>0.).map(|s|s.heap).collect::<Vec<_>>();
  if values.len()<3{return None}
  floors.push(values.into_iter().reduce(f64::min)?);
 }
 let delta=floors[3]-floors[0];
 (delta>=512.&&delta>=floors[0]*0.35&&floors.windows(2).all(|p|p[1]-p[0]>=64.)).then_some(delta)
}
pub fn startup_mods(dir:&Path)->Vec<(String,u32,u32)>{
 let path=dir.join("venbu-game.log");
 if !crate::mod_library::plain(&path).is_ok_and(|m|m.is_file()){return vec![]}
 let mut data=Vec::new();
 if fs::File::open(path).and_then(|f|f.take(4*1024*1024).read_to_end(&mut data)).is_err(){return vec![]}
 startup_rows(&String::from_utf8_lossy(&data))
}
fn startup_rows(log:&str)->Vec<(String,u32,u32)>{
 let mut out:Vec<_>=log.lines().filter_map(|line|{
  let mut fields=line.strip_prefix("VENBU_START_MOD ")?.split_ascii_whitespace();
  let name=fields.next()?;
  if !(2..=64).contains(&name.len())||!name.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'-')){return None}
  let count=fields.next()?.parse::<u32>().ok()?;let total=fields.next()?.parse::<u32>().ok()?;
  (fields.next().is_none()&&count>=2&&count<=total&&total<=300).then(||(name.to_owned(),count,total))
 }).take(64).collect();
 out.sort_by_key(|r|std::cmp::Reverse(r.1));out.truncate(5);out
}
#[test]
fn startup_fields_and_memory_signal(){
 assert_eq!(startup_rows("VENBU_START_MOD good_mod 5 20\nVENBU_START_MOD bad/path 3 4\nVENBU_START_MOD invalid 5 1"),vec![("good_mod".to_owned(),5,20)]);
 let s=sample("VENBU_METRICS fps=100 p95_ms=10 low1_fps=90 low01_fps=70 heap_mib=650 gc_ms=4 target=100 level=0 window_ns=4000000000").unwrap();
 let mut rows=vec![s;60];assert!(heap_trend(&rows).is_none());
 for(i,s)in rows.iter_mut().enumerate(){s.heap+=i as f64*15.;}
 assert!(heap_trend(&rows).is_some());
 for s in &mut rows{s.gc=0.;}
 assert!(heap_trend(&rows).is_none());
}

use std::{fs,path::Path,collections::BTreeMap};
#[derive(Debug,Clone)]
pub struct Plan {pub ram:u32,pub initial:u32,pub collector:&'static str}
pub fn plan(total:u32,available:u32,mods:usize,manual:Option<u32>,zgc:bool)->Plan {
 let target=match mods {0..=40=>2,41..=80=>3,81..=160=>4,161..=300=>6,_=>8};
 let available=available.min(total);
 // Protect OS headroom on larger machines as well, without overallocating heap.
 let reserve=(total/8).clamp(2,8).max(if available<8{3}else{2});
 let cap=(total/2).min(available.saturating_sub(reserve)).clamp(2,16);
 let auto_target=if available<=4{2}else if available<=6{target.min(3)}else{target};
 let ram=manual.unwrap_or(auto_target).clamp(2,cap);
 Plan{ram,initial:if ram>=12&&available>=24&&mods>=300{3}else if ram>=6&&available>=12{2}else{1},collector:if zgc&&ram>=4{"ZGC"}else{"G1"}}
}
// The configured RAM is an upper bound even when automatic sizing is enabled.
pub fn configured_plan(total:u32,available:u32,mods:usize,limit:u32,smart:bool,zgc:bool)->Plan{
 if !smart{return plan(total,available,mods,Some(limit),zgc)}
 let target=plan(total,available,mods,None,zgc).ram.min(limit.clamp(2,16));
 let mut p=plan(total,available,mods,Some(target),zgc);
 p.initial=1;
 p
}
#[cfg(test)]mod configured_memory_tests{use super::*;#[test]fn smart_respects_user_limit_and_avoids_large_heap_for_light_clients(){assert_eq!(configured_plan(32,24,20,4,true,false).ram,2);assert_eq!(configured_plan(32,24,120,2,true,false).ram,2);assert_eq!(configured_plan(32,24,120,4,true,false).ram,4);assert_eq!(configured_plan(32,24,350,4,true,false).ram,4);assert_eq!(configured_plan(32,24,350,8,true,false).initial,1);assert_eq!(configured_plan(32,24,20,7,false,false).ram,7);assert_eq!(configured_plan(32,5,350,16,true,false).ram,2);}}
pub fn memory()->(u32,u32){
 #[cfg(windows)] {use std::mem::size_of; #[repr(C)] struct Status{length:u32,load:u32,total:u64,available:u64,page_total:u64,page_available:u64,virtual_total:u64,virtual_available:u64,extended:u64}
 #[link(name="kernel32")] extern "system" {fn GlobalMemoryStatusEx(s:*mut Status)->i32;}
 let mut s=Status{length:size_of::<Status>() as u32,load:0,total:0,available:0,page_total:0,page_available:0,virtual_total:0,virtual_available:0,extended:0};
 if unsafe{GlobalMemoryStatusEx(&mut s)}!=0{return ((s.total>>30) as u32,(s.available>>30) as u32)} }
 #[cfg(target_os="linux")]
 if let Ok(raw)=fs::read_to_string("/proc/meminfo"){if let Some(pair)=parse_meminfo(&raw){return pair}}
 (8,4)
}
#[cfg(any(target_os="linux",test))]
fn parse_meminfo(raw:&str)->Option<(u32,u32)>{
 let mut total=None;let mut available=None;
 for line in raw.lines(){let Some((key,value))=line.split_once(':')else{continue};let mut fields=value.split_whitespace();let Some(n)=fields.next().and_then(|v|v.parse::<u64>().ok())else{continue};if fields.next()!=Some("kB"){continue}match key{"MemTotal"=>total=Some(n),"MemAvailable"=>available=Some(n),_=>{}}}
 let t=total?;let a=available?.min(t);if t==0{return None}
 Some(((t/1_048_576).min(u32::MAX as u64) as u32,(a/1_048_576).min(u32::MAX as u64) as u32))
}
#[cfg(test)]mod memory_read_tests{use super::*;#[test]fn parse_linux_memory(){assert_eq!(parse_meminfo("MemTotal: 33554432 kB\nMemAvailable: 18874368 kB\n"),Some((32,18)));assert_eq!(parse_meminfo("MemTotal: 8388608 kB\nMemAvailable: 10000000 kB"),Some((8,8)));assert!(parse_meminfo("MemTotal: 8 kB").is_none());}}
pub fn mod_count(dir:&Path)->usize{fs::read_dir(dir.join("mods")).map(|r|r.flatten().filter(|e|crate::mod_library::active_name(&e.file_name().to_string_lossy())&&crate::mod_library::plain(&e.path()).is_ok_and(|m|m.is_file())).count()).unwrap_or(0)}
pub fn audit(dir:&Path)->Vec<String>{
 let rows=match crate::mod_library::scan(dir){Ok(rows)=>rows,Err(e)=>return vec![format!("Nie można odczytać folderu mods: {e}")]};
 let mut ids:BTreeMap<String,Vec<String>>=BTreeMap::new();let mut issues=vec![];
 for m in rows.into_iter().filter(|m|m.enabled&&crate::mod_library::is_root_mod(dir,m)){
  if let Some(e)=m.error{issues.push(format!("{}: {e}",m.name));}
  for id in m.ids{ids.entry(id).or_default().push(m.name.clone());}
 }
 for(id,files)in ids{if files.len()>1{issues.push(format!("Duplikat {id}: {}",files.join(", ")))}}issues
}
#[cfg(test)] mod tests{use super::*;#[test]fn typical(){assert_eq!(plan(32,24,20,None,false).ram,2);assert_eq!(plan(32,24,180,None,false).ram,6);}#[test]fn cap(){assert_eq!(plan(8,4,300,Some(16),false).ram,2);}}

pub fn logical_cpus()->usize{std::thread::available_parallelism().map(|n|n.get()).unwrap_or(4)}
// Network and disk contention limit: no more than 12 concurrent downloads.
pub fn asset_workers(cpus:usize,jobs:usize)->usize{cpus.saturating_div(2).clamp(1,12).min(jobs.max(1))}
pub fn launch_workers(cpus:usize,jobs:usize,available_gib:u32)->usize{asset_workers(cpus,jobs).min(if available_gib<=2{1}else if available_gib<=4{2}else if available_gib<=8{4}else if available_gib<=12{8}else{12})}
#[cfg(test)] mod worker_tests{use super::*;#[test]fn bounded(){assert_eq!(asset_workers(28,500),12);assert_eq!(asset_workers(2,500),1);assert_eq!(asset_workers(32,3),3);assert_eq!(asset_workers(0,0),1);}}

pub fn jvm_flags(major:u64,zgc:bool,ram:u32)->Vec<&'static str>{
 if zgc && major>=21 && ram>=4 {
  if major<=22 {vec!["-XX:+UseZGC","-XX:+ZGenerational"]}else{vec!["-XX:+UseZGC"]}
 }else if major>=8 {vec!["-XX:+UseG1GC"]}else{vec![]}
}
pub fn hardware_summary()->String{
 let cpu=std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_|"CPU model unknown".into());
 #[cfg(windows)]
 {
  use std::os::windows::process::CommandExt;
  let script="Get-CimInstance Win32_Processor | ForEach-Object {$_.Name}; Get-CimInstance Win32_VideoController | ForEach-Object {$_.Name}";
  if let Ok(o)=std::process::Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",script]).creation_flags(0x08000000).output(){
   if o.status.success(){let s=String::from_utf8_lossy(&o.stdout);let names=s.lines().map(str::trim).filter(|x|!x.is_empty()).collect::<Vec<_>>().join(" · ");if !names.is_empty(){return names;}}
  }
 }
 cpu
}
#[cfg(test)]mod jvm_tests{use super::*;#[test]fn version_and_heap(){assert_eq!(jvm_flags(8,true,8),vec!["-XX:+UseG1GC"]);assert_eq!(jvm_flags(21,true,3),vec!["-XX:+UseG1GC"]);assert_eq!(jvm_flags(21,true,8),vec!["-XX:+UseZGC","-XX:+ZGenerational"]);assert_eq!(jvm_flags(25,true,8),vec!["-XX:+UseZGC"]);assert!(jvm_flags(7,false,2).is_empty());}}

#[cfg(test)]mod polish_tests{use super::*;#[test]fn cap_handles_inconsistent_memory_reading(){assert_eq!(plan(8,99,300,None,false).ram,4);assert_eq!(plan(32,5,300,None,false).ram,2);}}

#[cfg(test)]mod collector_plan_tests{use super::*;#[test]fn low_heap_uses_g1(){assert_eq!(plan(8,4,0,None,true).collector,"G1");assert_eq!(plan(32,24,0,None,true).collector,"G1");assert_eq!(plan(32,24,100,None,true).collector,"ZGC");}}

#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(default)]
pub struct CoreSettings{pub target_fps:u16,pub modules:u8,pub safe_mode:bool,pub metrics:bool,pub profile_render:bool,pub smart_chunks:bool,pub learn_modules:bool,pub recover_start:bool,pub smart_gc:bool,pub gpu_timing:bool}
impl Default for CoreSettings{fn default()->Self{Self{target_fps:0,modules:15,safe_mode:false,metrics:true,profile_render:false,smart_chunks:true,learn_modules:true,recover_start:true,smart_gc:true,gpu_timing:true}}}
pub const CORE_TARGETS:&[&str]=&["1.20.6","1.21","1.21.1","1.21.2","1.21.3","1.21.4"];
pub fn core_supported(mc:&str,fabric:bool)->bool{fabric&&CORE_TARGETS.contains(&mc)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CoreTier{Mapped,Universal,Legacy}
pub fn core_tier(mc:&str,fabric:bool,java:u64)->CoreTier{
 if java>=21&&core_supported(mc,fabric){CoreTier::Mapped}
 else if java>=8{CoreTier::Universal}else{CoreTier::Legacy}
}
pub fn poll_interval(focused:bool)->std::time::Duration{std::time::Duration::from_millis(if focused{150}else{1250})}
#[cfg(test)]mod universal_tier_tests{use super::*;#[test]fn no_mapping_guess(){assert_eq!(core_tier("1.21.4",true,21),CoreTier::Mapped);assert_eq!(core_tier("1.21.5",true,21),CoreTier::Universal);assert_eq!(core_tier("1.8.9",false,8),CoreTier::Universal);assert_eq!(core_tier("1.21.4",false,21),CoreTier::Universal);assert_eq!(core_tier("old",false,7),CoreTier::Legacy);}#[test]fn background_polling(){assert!(poll_interval(false)>poll_interval(true));}}
impl CoreSettings{
 // Persisted settings from previous versions cannot disable managed Core modules.
 pub fn managed()->Self{Self::default()}
 pub fn flags(self,profile:usize)->[String;8]{
  [format!("-Dvenbu.metrics={}",self.metrics&&!self.safe_mode),
   format!("-Dvenbu.adaptive={}",profile==0&&!self.safe_mode&&(self.modules&15)!=0),
   format!("-Dvenbu.modules={}",self.modules&15),
   format!("-Dvenbu.profileRender={}",self.profile_render&&self.metrics&&!self.safe_mode),
   format!("-Dvenbu.smartChunks={}",self.smart_chunks&&profile==0&&!self.safe_mode&&(self.modules&4)!=0),
   format!("-Dvenbu.gpuTiming={}",self.gpu_timing&&self.metrics&&!self.safe_mode),
   format!("-Dvenbu.experimentalHudCache={}",profile==0&&!self.safe_mode&&(self.modules&15)!=0),format!("-Dvenbu.safeMode={}",self.safe_mode)]
 }
}
#[cfg(test)]mod core_config_tests{use super::*;#[test]fn safe_mode_disables_runtime_hooks(){let mut c=CoreSettings::default();c.safe_mode=true;c.profile_render=true;assert_eq!(c.flags(0),["-Dvenbu.metrics=false","-Dvenbu.adaptive=false","-Dvenbu.modules=15","-Dvenbu.profileRender=false","-Dvenbu.smartChunks=false","-Dvenbu.gpuTiming=false","-Dvenbu.experimentalHudCache=false","-Dvenbu.safeMode=true"]);}#[test]fn modules_and_profile(){let mut c=CoreSettings::default();c.modules=0xff;assert_eq!(c.flags(0)[2],"-Dvenbu.modules=15");assert_eq!(c.flags(1)[1],"-Dvenbu.adaptive=false");c.modules=0;assert_eq!(c.flags(0)[1],"-Dvenbu.adaptive=false");}#[test]fn legacy_config_defaults(){let c:CoreSettings=serde_json::from_str("{}").unwrap();assert_eq!(c,CoreSettings::default());}}

pub fn preferred_from_log(path:&Path,key:&str)->u8{
 if !crate::mod_library::plain(path).is_ok_and(|m|m.is_file()){return 0}
 use std::io::{BufRead,Read,Seek,SeekFrom};
 let Ok(mut f)=fs::File::open(path)else{return 0};
 let mut first=String::new();
 if std::io::BufReader::new((&mut f).take(256)).read_line(&mut first).is_err()||first.trim_end()!=format!("VENBU_CONTEXT {key}"){return 0}
 let Ok(meta)=f.metadata()else{return 0};
 let start=meta.len().saturating_sub(2*1024*1024);
 if f.seek(SeekFrom::Start(start)).is_err(){return 0}
 let mut bytes=Vec::new();if f.take(2*1024*1024).read_to_end(&mut bytes).is_err(){return 0}
 String::from_utf8_lossy(&bytes).lines().rev().filter(|l|l.starts_with("VENBU_METRICS ")).find_map(|line|
  line.split_ascii_whitespace().find_map(|field|field.strip_prefix("learned=")?.parse::<u8>().ok().filter(|v|*v<=15))).unwrap_or(0)
}
#[cfg(test)]mod learning_tests{use super::*;#[test]fn context_and_latest(){let d=tempfile::tempdir().unwrap();let p=d.path().join("log");fs::write(&p,"VENBU_CONTEXT abc\nVENBU_METRICS learned=4\nVENBU_METRICS learned=8\n").unwrap();assert_eq!(preferred_from_log(&p,"abc"),8);assert_eq!(preferred_from_log(&p,"xyz"),0);fs::write(&p,"VENBU_CONTEXT abc\nVENBU_METRICS learned=0\n").unwrap();assert_eq!(preferred_from_log(&p,"abc"),0);}}

pub fn recommend_zgc(major:u64,ram:u32,cpus:usize,enabled:bool,matched:bool,frames:u64,elapsed_ms:u64,gc_ms:u64,p95:f64)->bool{
 enabled&&matched&&major>=21&&ram>=6&&cpus>=8&&frames>=1000&&elapsed_ms>=30000&&gc_ms<=elapsed_ms&&gc_ms as f64/elapsed_ms as f64>=0.05&&p95.is_finite()&&p95>=12.
}
#[cfg(test)]mod smart_gc_tests{use super::*;#[test]fn conservative_gc_policy(){assert!(recommend_zgc(21,8,12,true,true,2000,60000,3600,20.));assert!(!recommend_zgc(17,8,12,true,true,2000,60000,3600,20.));assert!(!recommend_zgc(21,8,12,true,false,2000,60000,3600,20.));assert!(!recommend_zgc(21,8,12,true,true,2000,60000,90000,20.));assert!(!recommend_zgc(21,8,12,true,true,2000,60000,500,20.));}}

#[cfg(test)]mod mandatory_core_tests{use super::*;#[test]fn mandatory_policy(){let old:CoreSettings=serde_json::from_str(r#"{"modules":0,"metrics":false,"safe_mode":true,"recover_start":false,"learn_modules":false}"#).unwrap();assert_ne!(old,CoreSettings::managed());let c=CoreSettings::managed();assert_eq!(c.modules,15);assert!(c.metrics&&c.learn_modules&&c.recover_start&&c.smart_gc&&!c.safe_mode);assert!(core_supported("1.21.4",true));assert!(!core_supported("1.21.5",true));assert!(!core_supported("1.21.4",false));}}

#[cfg(test)]mod confirmed_core_features_tests{use super::*;#[test]fn managed_features_are_automatic_and_recovery_safe(){let c=CoreSettings::managed();let flags=c.flags(0);assert_eq!(flags[4],"-Dvenbu.smartChunks=true");assert_eq!(flags[5],"-Dvenbu.gpuTiming=true");assert_eq!(flags[6],"-Dvenbu.experimentalHudCache=true");let balanced=c.flags(2);assert_eq!(balanced[4],"-Dvenbu.smartChunks=false");assert_eq!(balanced[6],"-Dvenbu.experimentalHudCache=false");let mut safe=c;safe.safe_mode=true;let flags=safe.flags(0);for i in [0,1,3,4,5,6]{assert!(flags[i].ends_with("=false"));}}}

// Require recent repeated acceptance. The newest window can revoke a previous preference.
pub fn consensus_from_log(path:&Path,key:&str)->u8{
 if !crate::mod_library::plain(path).is_ok_and(|m|m.is_file()){return 0}
 use std::io::{BufRead,Read,Seek,SeekFrom};
 let Ok(mut f)=fs::File::open(path)else{return 0};let mut first=String::new();
 if std::io::BufReader::new((&mut f).take(256)).read_line(&mut first).is_err()||first.trim_end()!=format!("VENBU_CONTEXT {key}"){return 0}
 let Ok(meta)=f.metadata()else{return 0};if f.seek(SeekFrom::Start(meta.len().saturating_sub(2*1024*1024))).is_err(){return 0}
 let mut bytes=Vec::new();if f.take(2*1024*1024).read_to_end(&mut bytes).is_err(){return 0}
 let text=String::from_utf8_lossy(&bytes);let mut masks=text.lines().rev().filter_map(|l|l.split_once("VENBU_METRICS ").map(|(_,fields)|fields.split("]]>").next().unwrap_or(fields))).filter_map(|line|line.split_ascii_whitespace().find_map(|field|field.strip_prefix("learned=")?.parse::<u8>().ok().filter(|n|*n<=15))).take(8);
 let Some(latest)=masks.next()else{return 0};
 // A revocation breaks the streak; older acceptance cannot revive it.
 let mut streak=latest;for _ in 0..2{let Some(mask)=masks.next()else{return 0};streak&=mask;}
 streak
}
#[cfg(test)]mod consensus_tests{use super::*;#[test]fn repeated_evidence_and_revocation(){let d=tempfile::tempdir().unwrap();let p=d.path().join("log");fs::write(&p,"VENBU_CONTEXT abc\nVENBU_METRICS learned=4\nVENBU_METRICS learned=4\nVENBU_METRICS learned=12\n").unwrap();assert_eq!(consensus_from_log(&p,"abc"),4);assert_eq!(consensus_from_log(&p,"wrong"),0);fs::write(&p,"VENBU_CONTEXT abc\nVENBU_METRICS learned=4\nVENBU_METRICS learned=4\nVENBU_METRICS learned=0\n").unwrap();assert_eq!(consensus_from_log(&p,"abc"),0);}#[test]fn headroom(){assert_eq!(plan(64,12,400,None,false).ram,4);assert_eq!(plan(32,24,180,Some(6),false).ram,6);}}

#[cfg(test)]mod heap_start_tests{use super::*;#[test]fn initial_heap_is_bounded_and_headroom_aware(){assert_eq!(plan(64,48,350,Some(12),false).initial,3);assert_eq!(plan(64,12,350,Some(12),false).initial,1);assert_eq!(plan(32,24,20,None,false).initial,1);}}

pub fn normalize_target(target:u16)->u16{if target==0{0}else{target.clamp(30,360)}}
#[cfg(test)]mod fps_target_tests{use super::*;#[test]fn target_is_auto_or_bounded(){assert_eq!(normalize_target(0),0);assert_eq!(normalize_target(1),30);assert_eq!(normalize_target(999),360);assert_eq!(normalize_target(180),180);}}

#[cfg(test)]mod pressure_launch_tests{use super::*;#[test]fn pressure_bounds_workers(){assert_eq!(launch_workers(28,500,4),2);assert_eq!(launch_workers(28,500,8),4);assert_eq!(launch_workers(28,500,24),12);assert_eq!(launch_workers(2,0,24),1);assert!(plan(32,6,400,None,false).ram<=3);}}

#[cfg(test)]mod compatibility_matrix_tests{use super::*;#[test]fn mapped_core_and_jvm_matrix(){for mc in CORE_TARGETS{assert_eq!(core_tier(mc,true,21),CoreTier::Mapped);assert_eq!(core_tier(mc,false,21),CoreTier::Universal);assert_eq!(core_tier(mc,true,17),CoreTier::Universal);}for mc in ["1.8.9","1.12.2","1.16.5","1.18.2","1.20.1","1.21.5"]{assert_eq!(core_tier(mc,true,21),CoreTier::Universal);assert_eq!(core_tier(mc,false,8),CoreTier::Universal);}for major in [8,17,21,25]{for ram in [2,4,8,16]{let flags=jvm_flags(major,true,ram);assert!(flags.len()<=2);assert_eq!(flags.contains(&"-XX:+UseZGC"),major>=21&&ram>=4);assert_eq!(flags.contains(&"-XX:+ZGenerational"),major==21&&ram>=4);}}}}

#[cfg(test)]mod final_resource_tests{use super::*;#[test]fn resource_bounds(){for total in 1..=128{for available in 0..=total{for mods in [0,25,26,81,161,301,10000]{let p=plan(total,available,mods,None,false);assert!((2..=16).contains(&p.ram));assert!(p.initial<=p.ram);assert!(p.ram<=((total/2).max(2)));}}}assert_eq!(launch_workers(32,100,2),1);assert_eq!(launch_workers(32,100,4),2);assert_eq!(launch_workers(32,100,8),4);}}

#[cfg(test)]mod final_memory_bounds{use super::*;#[test]fn every_plan_is_bounded(){for total in [4,8,16,32,64,128]{for available in 0..=total+2{for mods in [0,25,81,180,301,10000]{for manual in [None,Some(0),Some(8),Some(u32::MAX)]{let p=plan(total,available,mods,manual,false);assert!(p.initial>=1&&p.initial<=p.ram&&p.ram>=2&&p.ram<=16);if available>=4{assert!(p.ram<=available-2);}}}}}}}

#[cfg(test)]mod final_worker_tests{use super::*;#[test]fn pressure_and_job_limits(){assert_eq!(launch_workers(28,100,10),8);assert_eq!(launch_workers(28,100,7),4);assert_eq!(launch_workers(28,100,20),12);assert_eq!(launch_workers(2,100,20),1);assert_eq!(launch_workers(28,2,20),2);}}

#[cfg(test)]mod wrapped_learning_tests{use super::*;#[test]fn learns_from_log4j_and_revokes(){let d=tempfile::tempdir().unwrap();let p=d.path().join("log");fs::write(&p,"VENBU_CONTEXT abc\n<log4j:Message><![CDATA[VENBU_METRICS learned=4]]></log4j:Message>\nVENBU_METRICS learned=4\nVENBU_METRICS learned=4\n").unwrap();assert_eq!(consensus_from_log(&p,"abc"),4);fs::write(&p,"VENBU_CONTEXT abc\nVENBU_METRICS learned=4\nVENBU_METRICS learned=4\nVENBU_METRICS learned=0\n").unwrap();assert_eq!(consensus_from_log(&p,"abc"),0);}}

#[cfg(test)]mod recent_learning_tests{use super::*;#[test]fn revocation_requires_fresh_consensus(){let d=tempfile::tempdir().unwrap();let p=d.path().join("log");fs::write(&p,"VENBU_CONTEXT abc\nVENBU_METRICS learned=4\nVENBU_METRICS learned=4\nVENBU_METRICS learned=0\nVENBU_METRICS learned=4\n").unwrap();assert_eq!(consensus_from_log(&p,"abc"),0);fs::write(&p,"VENBU_CONTEXT abc\nVENBU_METRICS learned=0\nVENBU_METRICS learned=4\nVENBU_METRICS learned=4\nVENBU_METRICS learned=4\n").unwrap();assert_eq!(consensus_from_log(&p,"abc"),4);}}

pub fn session_limit(total:u32,available:u32,limit:u32,smart:bool,active:usize)->u32{
 if !smart||active==0{return limit}
 let slots=(active.min(32) as u32)+1;
 let reserve=(total/8).clamp(3,8);
 let fair=total.saturating_sub(reserve)/slots;
 let free=available.saturating_sub(reserve).saturating_sub(slots-1);
 limit.min(fair).min(free).max(2)
}
#[test]
fn session_heap_budget(){
 assert_eq!(session_limit(32,24,16,true,0),16);
 assert_eq!(session_limit(32,24,16,true,3),7);
 assert_eq!(session_limit(32,8,16,true,2),2);
 assert_eq!(session_limit(32,24,4,true,2),4);
 assert_eq!(session_limit(32,24,16,false,3),16);
}

pub fn session_workers(cpus:usize,jobs:usize,free:u32,active:usize)->usize{
 let base=launch_workers(cpus,jobs,free);
 if active==0{return base}
 let share=cpus.saturating_sub(2)/(active.min(32)+1);
 base.min(share.clamp(1,6))
}
#[test]fn active_games_keep_cpu_headroom(){
 assert_eq!(session_workers(4,100,16,2),1);
 assert!(session_workers(24,100,20,1)<=6);
 assert_eq!(session_workers(12,100,8,0),launch_workers(12,100,8));
}

pub fn concurrent_gc_workers(major:u64,cpus:usize,ram:u32,active:usize)->Option<usize>{
 if major<21||active==0||cpus<8{return None}
 let fair=cpus/(1+active.min(7));
 Some(fair.clamp(2,(ram as usize*2).clamp(4,12)))
}
pub fn renderer_overlaps(rows:&[crate::mod_library::ModFile],dir:&Path)->Vec<String>{
 let ids=rows.iter().filter(|r|r.enabled&&crate::mod_library::is_root_mod(dir,r))
  .flat_map(|r|r.ids.iter().map(String::as_str)).collect::<std::collections::BTreeSet<_>>();
 overlaps(&ids)
}
fn overlaps(ids:&std::collections::BTreeSet<&str>)->Vec<String>{
 let mut out=Vec::new();
 for family in [&["sodium","embeddium","rubidium","optifine","optifabric"][..],&["iris","oculus"][..],&["lithium","radium"][..]]{
  let present=family.iter().copied().filter(|id|ids.contains(id)).collect::<Vec<_>>();
  if present.len()>1&&present!=["optifine","optifabric"]{out.push(present.join(" + "));}
 }
 out
}
#[test]
fn parallel_budget_and_overlapping_renderers(){
 assert_eq!(concurrent_gc_workers(21,28,4,1),Some(8));
 assert_eq!(concurrent_gc_workers(21,28,4,4),Some(5));
 assert_eq!(concurrent_gc_workers(21,28,4,0),None);
 assert_eq!(concurrent_gc_workers(17,16,6,1),None);
 assert!(overlaps(&["iris","sodium","lithium"].into_iter().collect()).is_empty());
 assert_eq!(overlaps(&["embeddium","sodium"].into_iter().collect()),["sodium + embeddium"]);
}

pub fn live_limit(total:u32,available:u32,limit:u32,smart:bool,active:usize)->u32{
 let base=session_limit(total,available,limit,smart,active);
 if !smart||active==0{return base}
 let reserved=crate::guardian::live().iter().fold(0u32,|n,v|n.saturating_add(v.heap_gib));
 remaining_heap(total,base,reserved)
}
fn remaining_heap(total:u32,limit:u32,reserved:u32)->u32{
 limit.min(total.saturating_sub((total/8).clamp(3,8)).saturating_sub(reserved).max(2))
}
#[test]fn honors_existing_heap_budgets(){
 assert_eq!(remaining_heap(32,12,20),8);
 assert_eq!(remaining_heap(16,6,6),6);
 assert_eq!(remaining_heap(8,4,8),2);
}

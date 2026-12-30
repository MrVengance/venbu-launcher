use crate::performance::{configured_plan, logical_cpus, Plan};
use std::process::Command;

pub fn plan(total:u32, free:u32, mods:usize, limit:u32, smart:bool, java:u64, zgc:bool)
    -> Result<Plan,Box<dyn std::error::Error>> {
    // The launcher already applied live session reservations to limit.
    let path=std::env::current_exe()?.with_file_name("VenbuBlood.exe");
    type Key=([u64;10],u64,std::time::SystemTime);
    static CACHE:std::sync::Mutex<Vec<(Key,Plan)>>=std::sync::Mutex::new(Vec::new());
    let args=[total as u64,free.min(total) as u64,mods as u64,limit as u64,
        smart as u64,java,zgc as u64,0,0,logical_cpus() as u64];
    let meta=std::fs::symlink_metadata(&path)?;
    if !meta.is_file(){return Err("Missing Blood executable".into())}
    let key=(args,meta.len(),meta.modified()?);
    if let Ok(cache)=CACHE.lock(){
        if let Some((_,plan))=cache.iter().rev().find(|(k,_)|*k==key){return Ok(plan.clone())}
    }
    let mut cmd=Command::new(path);
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out=cmd.args(args.map(|v|v.to_string())).output()?;
    if !out.status.success(){return Err("Błąd modułu Venbu Blood".into())}
    let line=std::str::from_utf8(&out.stdout)?.lines().nth(1).ok_or("Brak planu JVM")?;
    let mut parts=line.split_ascii_whitespace();
    let mut parse=|prefix:&str| parts.next()?.strip_prefix(prefix)?.strip_suffix('G')?.parse::<u32>().ok();
    let initial=parse("-Xms").ok_or("Xms")?;
    let ram=parse("-Xmx").ok_or("Xmx")?;
    let reference=configured_plan(total,free,mods,limit,smart,zgc);
    if (initial,ram)!=(reference.initial,reference.ram){return Err("Niezgodny plan RAM".into())}
    if let Ok(mut cache)=CACHE.lock(){
        if cache.len()>=32 {cache.remove(0);}
        cache.push((key,reference.clone()));
    }
    Ok(Plan{initial,ram,collector:reference.collector})
}

pub fn smoke()->bool {
    [(120,8,true,4),(20,7,false,7),(350,4,true,4)].iter().all(|&(mods,limit,smart,expected)|
        plan(32,24,mods,limit,smart,21,true).is_ok_and(|p|p.ram==expected))
}

"""Apply to a disposable checkout of 3.4.0 before building the Blood edition."""
from pathlib import Path
src = Path(__file__).resolve().parents[1]/'Venbu-Rust-0.13'/'Venbu-Rust-0.13'/'src'
def edit(name, *pairs):
    p=src/(name+'.rs')
    s=p.read_text(encoding="utf-8")
    for before, after in pairs:
        assert before in s, (name,before)
        s=s.replace(before,after)
    p.write_text(s,encoding="utf-8")
edit('singleton', ('VenbuLauncher-', 'VenbuBlood-'), ('Venbu Launcher','Venbu Blood'))
edit('guardian', ('"Venbu Launcher"', '"Venbu Blood"'))
edit('ui_shell', ('new("VENBU").size(23.)','new("VENBU BLOOD").size(17.)'))
edit('main', ('.join("Venbu")','.join("VenbuBlood")'), ('run_native("Venbu Launcher"', 'run_native("Venbu Blood"'),
 ('fn main()->eframe::Result {','''mod blood;
fn main()->eframe::Result {
 if std::env::args_os().any(|a|a=="--blood-test"){
    std::process::exit(if blood::smoke() && selftest::run().is_ok(){0}else{1});
 }
 if std::env::args_os().any(|a|matches!(a.to_str(), Some("--manual-rollback"|"--update-supervisor"|"--update-child"|"--update-persistence-self-test"))){std::process::exit(2)}
'''),
 ('fn check_updates(&mut self,ctx:&egui::Context){','''fn check_updates(&mut self,ctx:&egui::Context){
 if cfg!(windows){ self.update_notice="Venbu Blood · aktualizacje ręczne".into(); return }
'''))
edit('engine',('let plan=crate::performance::configured_plan(total,available,context_files.len(),limit,smart_ram,zgc);',
'''let plan=crate::blood::plan(total,available,context_files.len(),limit,smart_ram,major,zgc)?;'''))
(src/'blood.rs').write_bytes(Path(__file__).with_name('bridge.rs').read_bytes())
edit('engine',('fn observe_assets(','''#[cfg(windows)]
include!("blood_fast.rs");
fn observe_assets('''),
('   let mut path=PathBuf::new();\n   for ((hash,_),slot) in chunk.iter().zip(slots){','''   #[cfg(windows)]
   {observe_chunk(root,chunk,slots);}
   #[cfg(not(windows))]
   let mut path=PathBuf::new();
   #[cfg(not(windows))]
   for ((hash,_),slot) in chunk.iter().zip(slots){'''))
(src/'blood_fast.rs').write_bytes(Path(__file__).with_name('fast.rs').read_bytes())
edit('mod_library',('let meta=match plain(&path){Ok(m)=>m,Err(_)=>continue};','''let Ok(meta)=e.metadata() else {continue};
  if meta.file_type().is_symlink(){continue}
  #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{continue}}'''),
('if recursive{rows.push(read_mod_row(path));}else{pending.push(path);}', 'pending.push(path);'))
# Copy independent mods while the previous session's pack worker finishes.
p=src/'instances.rs'
s=p.read_text(encoding="utf-8")
a=s.index(' if !light{',s.index('completed("GRAJ+ · ustawienia")'))
b=s.index(' let mods=source.join("mods");',a)
c=s.index(' let managed=source.join("venbu-core-managed");',b)
packs=s[a:b].replace('rx.recv_timeout(std::time::Duration::from_secs(8))','rx.recv_timeout(std::time::Duration::from_secs(8).saturating_sub(pack_wait.elapsed()))')
s=s[:a]+' let pack_wait=std::time::Instant::now();\n'+s[b:c]+packs+s[c:]
p.write_text(s,encoding="utf-8")
edit('instances',('let m=safe(&entry.path())?;', '''let m=entry.metadata()?;
  if m.file_type().is_symlink(){return Err(invalid("Symbolic link"))}
  #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err(invalid("Reparse point"))}}'''),
('let mut buffer=vec![0u8;256*1024];','let mut buffer=vec![0u8;batch.iter().map(|j|j.size).max().unwrap_or(1).clamp(1,256*1024) as usize];'))
edit('engine',('let mut hashes=std::collections::BTreeMap::<&str,Option<u64>>::new();','let mut hashes=std::collections::HashMap::<&str,Option<u64>>::with_capacity(objects.len());'),
('Ok(hashes.into_iter().map(|(h,n)|(h.to_owned(),n)).collect())','''let mut sorted=hashes.into_iter().collect::<Vec<_>>();
 sorted.sort_unstable_by_key(|x|x.0);
 Ok(sorted.into_iter().map(|(h,n)|(h.to_owned(),n)).collect())'''))
# 0.3.0
(src/'blood_launch.rs').write_bytes(Path(__file__).with_name('launch.rs').read_bytes())
edit('engine',('pub fn versions()->R<Vec<(String,String)>> {let c=client()?;let m=json(&c,"https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")?;', '''include!("blood_launch.rs");
pub fn versions()->R<Vec<(String,String)>> {let c=client()?;let bytes=fetch_manifest(&c)?;
 let m:Value=serde_json::from_slice(&bytes)?;
 if m["versions"].is_array(){if let Ok(mut slot)=CATALOG_BYTES.lock(){*slot=Some((std::time::Instant::now(),bytes.into()));}}
 '''),
('''let mut bytes=Vec::new();c.get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json").send()?.error_for_status()?.take(MANIFEST_LIMIT+1).read_to_end(&mut bytes)?;
 if bytes.len() as u64>MANIFEST_LIMIT{return Err("Version manifest exceeds size limit".into())}
 let v:Value=serde_json::from_slice(&bytes)?;''','''let (bytes,v)=if let Some(hit)=catalog_match(mc){hit}else{
  let raw=fetch_manifest(c)?;
  let v:Value=serde_json::from_slice(&raw)?;
  (std::sync::Arc::<[u8]>::from(raw),v)
 };'''),
('''let mut index:Value=serde_json::from_slice(&raw)?;
 let jobs=asset_jobs(index["objects"].as_object().ok_or("Assets missing")?)?;''','''let AssetPlan{mut index,jobs}=decode_index(&raw)?;'''))
edit('engine',('''  // Use the existing JAR worker, keeping the library worker budget unchanged.
  let game=scope.spawn(||->Result<_,String>{
   download(&c,game_url,&jar,game_hash).map_err(|e|e.to_string())?;
   prepare_asset_index(&c,index,&ip,reuse).map_err(|e|format!("Indeks zasobów: {e}"))
  });
  let libraries=verify_libraries(&c,&library_jobs,active_sessions);
  let result=game.join().map_err(|_|"Game verification worker stopped")?;
  libraries?;
  Ok(result?)''','''  let read_index=||prepare_asset_index(&c,index,&ip,reuse).map_err(|e|format!("Indeks zasobów: {e}"));
  let parallel=active_sessions==0 && crate::performance::logical_cpus()>=6 && crate::performance::memory().1>=6;
  let index_worker=if parallel {std::thread::Builder::new().name("blood-index".into()).spawn_scoped(scope,read_index).ok()}else{None};
  let client_ref=&c;let jar_ref=&jar;
  let game=scope.spawn(move||->Result<_,String>{
   download(client_ref,game_url,jar_ref,game_hash).map_err(|e|e.to_string())?;
   match index_worker {
    Some(worker)=>worker.join().map_err(|_|"Asset index worker stopped".to_string())?,
    None=>read_index()
   }
  });
  let libraries=verify_libraries(&c,&library_jobs,active_sessions);
  let result=game.join().map_err(|_|"Game verification worker stopped")?;
  libraries?;
  Ok(result?)'''))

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

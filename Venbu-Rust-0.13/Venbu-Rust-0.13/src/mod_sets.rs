// Version-scoped mod folders copied from other launchers. Never alter the original launcher.
use std::{fs,path::{Path,PathBuf},collections::BTreeSet};
use crate::mod_library as lib;
type R<T>=Result<T,Box<dyn std::error::Error>>;
fn mod_name(name:&str)->bool{lib::active_name(name)||lib::disabled_base(name).is_some()}
fn collect(root:&Path,depth:u8,out:&mut Vec<PathBuf>,budget:&mut usize)->R<()>{
 if depth>64{return Err("Przekroczono limit 64 poziomów folderów modów".into())}if !lib::plain(root)?.is_dir(){return Ok(())}
 let mut has=false;let mut sub=Vec::new();
 for entry in fs::read_dir(root)?{let e=entry?;if *budget==0{return Err("Za dużo plików w podfolderach modów".into())}*budget-=1;
 let name=e.file_name().to_string_lossy().into_owned();let p=e.path();let Ok(meta)=lib::plain(&p)else{continue};if meta.is_file()&&mod_name(&name){has=true;}else if meta.is_dir(){sub.push(p);}
 }
 if has{out.push(root.to_path_buf());}for p in sub{collect(&p,depth+1,out,budget)?;}Ok(())
}
pub fn folders(dir:&Path)->R<Vec<PathBuf>>{
 let root=dir.join("mods");if !root.exists(){return Ok(vec![])}
 let mut out=Vec::new();let mut budget=500000;collect(&root,0,&mut out,&mut budget)?;
 out.retain(|p|p!=&root);out.sort();Ok(out)
}
// The read-only library already scanned every eligible JAR. Derive the
// visible set folders from that same snapshot instead of walking the disk twice.
pub fn folders_from_rows(dir:&Path,rows:&[lib::ModFile])->Vec<PathBuf>{
 let root=dir.join("mods");
 rows.iter().filter_map(|m|m.path.parent()).filter(|p|*p!=root.as_path()&&p.starts_with(&root)).map(Path::to_path_buf).collect::<BTreeSet<_>>().into_iter().collect()
}
pub fn matches_version(path:&Path,root:&Path,mc:&str)->bool{
 // Token boundaries prevent 1.21.4 from matching 1.21.40 or 1.21.4.1.
 path.strip_prefix(root).ok().is_some_and(|p|p.components().any(|c|c.as_os_str().to_string_lossy().split(|ch:char|!ch.is_ascii_digit()&&ch!='.').any(|token|token==mc)))
}
pub fn auto_choice(dir:&Path,mc:&str)->R<Option<PathBuf>>{
 let root=dir.join("mods");let choices=folders(dir)?;let mut groups=BTreeSet::new();
 for p in choices.into_iter().filter(|p|matches_version(p,&root,mc)){
  if let Ok(rel)=p.strip_prefix(&root){let mut group=root.clone();for comp in rel.components(){group.push(comp.as_os_str());if matches_version(&group,&root,mc){groups.insert(group.clone());break}}}
 }
 Ok(if groups.len()==1{groups.into_iter().next()}else{None})
}
pub fn owned_import(dir:&Path,imports:&Path)->bool{
 if !lib::plain(dir).is_ok_and(|m|m.is_dir()){return false}
 let (Ok(d),Ok(r))=(dir.canonicalize(),imports.canonicalize())else{return false};
 d.parent()==Some(r.as_path())&&d.file_name().is_some_and(|n|n.to_string_lossy().starts_with("import-"))
}
// Auto-repair is permitted only for instances inside Venbu's own roots.
// Canonical paths and regular directory checks prevent changing external installs
// through junctions or symlinks. External/shared instances retain explicit consent.
pub fn owned_instance(dir:&Path,base:&Path)->bool{
 if owned_import(dir,&base.join("imports")){return true}
 let sessions=base.join("sessions");if lib::plain(&sessions).is_ok_and(|m|m.is_dir())&&lib::plain(dir).is_ok_and(|m|m.is_dir())&&dir.canonicalize().ok().zip(sessions.canonicalize().ok()).is_some_and(|(d,r)|d.parent()==Some(r.as_path())&&d.file_name().is_some_and(|n|n.to_string_lossy().starts_with("session-")))&&lib::plain(&dir.join("venbu-session.txt")).is_ok_and(|m|m.is_file()){return true}
 let default=base.join("instance");
 if lib::plain(&default).is_ok_and(|m|m.is_dir())&&lib::plain(dir).is_ok_and(|m|m.is_dir())&&dir.canonicalize().ok().zip(default.canonicalize().ok()).is_some_and(|(d,r)|d==r){return true}
 let root=base.join("instances");
 if !lib::plain(&root).is_ok_and(|m|m.is_dir())||!lib::plain(dir).is_ok_and(|m|m.is_dir()){return false}
 let (Ok(d),Ok(r))=(dir.canonicalize(),root.canonicalize())else{return false};
 d.parent()==Some(r.as_path())
}
#[cfg(test)]mod ownership_tests{
 use super::*;
 #[test]fn only_owned_imports_and_direct_instances(){
  let d=tempfile::tempdir().unwrap();let base=d.path().join("Venbu");let imported=base.join("imports/import-test");let instance=base.join("instances/profile");let external=d.path().join("other/profile");let root=base.join("instances");
  for p in [&imported,&instance,&external]{fs::create_dir_all(p).unwrap();}
  assert!(owned_instance(&imported,&base));assert!(owned_instance(&instance,&base));assert!(!owned_instance(&external,&base));assert!(!owned_instance(&root,&base));
 }
}
pub fn activate(dir:&Path,chosen:&Path,imports:&Path)->R<String>{
 if !owned_import(dir,imports){return Err("Najpierw zaimportuj folder do Venbu. Oryginalny launcher nie zostanie zmieniony.".into())}
 let root=dir.join("mods");let sets=folders(dir)?;
 let chosen_sets=sets.iter().filter(|p|p.starts_with(chosen)).cloned().collect::<Vec<_>>();
 if chosen==root||!chosen.starts_with(&root)||chosen_sets.is_empty()||!lib::plain(chosen)?.is_dir(){return Err("Nie znaleziono wybranego zestawu".into())}
 let existing=lib::scan(dir)?;
 let mut ids:BTreeSet<String>=existing.iter().flat_map(|m|m.ids.iter().cloned()).collect();
 let mut names:BTreeSet<String>=existing.iter().map(|m|lib::disabled_base(&m.name).unwrap_or(&m.name).to_ascii_lowercase()).collect();
 let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
 let archive=dir.join(format!("venbu-mod-sets-{stamp}"));let stage=dir.join(format!(".venbu-set-stage-{stamp}"));fs::create_dir(&stage)?;
 let mut pending=Vec::new();let mut skipped=Vec::new();let mut total=0u64;
 let prepared=(||->R<()>{
  for folder in &chosen_sets{for e in fs::read_dir(folder)?{let e=e?;let p=e.path();let name=e.file_name().to_string_lossy().into_owned();
   if !mod_name(&name){continue}
   let meta=lib::plain(&p)?;if !meta.is_file(){continue}
   let m=lib::describe(&p).ok();
   let key=lib::disabled_base(&name).unwrap_or(&name).to_ascii_lowercase();
   if names.contains(&key)||m.as_ref().is_some_and(|m|!m.ids.is_disjoint(&ids)){skipped.push(name);continue}
   total=total.checked_add(meta.len()).ok_or("Za duży zestaw")?;if total>16*1024*1024*1024||pending.len()>=2000{return Err("Za duży zestaw modów".into())}
   let staged_name=if lib::active_name(&name)&&m.as_ref().is_some_and(lib::foreign_launcher){format!("{name}.disabled")}else{name.clone()};
   let dst=stage.join(&staged_name);let mut output=fs::OpenOptions::new().write(true).create_new(true).open(&dst)?;
   let mut input=fs::File::open(&p)?;let copied=std::io::copy(&mut std::io::Read::take(&mut input,meta.len()+1),&mut output)?;
   if copied!=meta.len(){return Err("Plik moda zmienił się podczas kopiowania".into())}output.sync_all()?;
   names.insert(key);if let Some(m)=m{ids.extend(m.ids);}pending.push(dst);
  }}Ok(())
 })();
 if let Err(e)=prepared{let _=fs::remove_dir_all(&stage);return Err(e)}
 // Preserve every version folder outside the game loader's active mods directory.
 let top:BTreeSet<PathBuf>=sets.iter().filter_map(|p|p.strip_prefix(&root).ok()?.components().next().map(|c|root.join(c.as_os_str()))).collect();
 if let Err(e)=fs::create_dir(&archive){let _=fs::remove_dir_all(&stage);return Err(e.into())}
 let mut moved=Vec::new();
 let result=(||->R<usize>{
  for src in top{let dest=archive.join(src.file_name().ok_or("Nieprawidłowy folder")?);fs::rename(&src,&dest)?;moved.push((src,dest));}
  lib::install_new(&stage,&root,&pending)
 })();
 let _=fs::remove_dir_all(&stage);
 match result{Ok(n)=>Ok(format!("Odzyskano {n} modów z podfolderu. Pominięto {} duplikatów. Oryginalne zestawy zachowano: {}",skipped.len(),archive.display())),
 Err(e)=>{let mut restored=true;for(src,dest)in moved.into_iter().rev(){if fs::rename(&dest,&src).is_err(){restored=false;}}if restored{let _=fs::remove_dir(&archive);Err(e)}else{Err(format!("{e}; zachowane pliki: {}",archive.display()).into())}}}
}
#[cfg(test)]mod tests{
 use super::*;use std::io::Write;
 fn jar(p:&Path,id:&str){let mut z=zip::ZipWriter::new(fs::File::create(p).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":id,"version":"1"})).unwrap()).unwrap();z.finish().unwrap();}
 #[test]fn ogulniega_version_folder_and_fps_merge(){
 let temp=std::env::temp_dir().join(format!("venbu-mod-sets-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));let source=temp.join("ogulniega");let imports=temp.join("imports");let a=source.join("mods/1.21.4 sodium");let b=source.join("mods/1.21.40 sodium");fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();
 jar(&a.join("imported.jar"),"imported");jar(&a.join("off.jar.disabled"),"off");jar(&b.join("wrong.jar"),"wrong");let (_,direct)=crate::migration::import(&a,&imports).unwrap();assert_eq!(lib::scan(&direct).unwrap().len(),2);assert!(folders(&direct).unwrap().is_empty());let (_,dir)=crate::migration::import(&source,&imports).unwrap();assert_eq!(folders_from_rows(&dir,&lib::scan_all(&dir).unwrap()),folders(&dir).unwrap());let chosen=auto_choice(&dir,"1.21.4").unwrap().unwrap();assert_eq!(chosen.file_name().unwrap(),"1.21.4 sodium");
 jar(&dir.join("mods/fps.jar"),"fps");activate(&dir,&chosen,&imports).unwrap();let rows=lib::scan(&dir).unwrap();assert_eq!(rows.len(),3);assert!(rows.iter().any(|r|r.name=="imported.jar"&&r.enabled));assert!(rows.iter().any(|r|r.name=="off.jar.disabled"&&!r.enabled));assert!(!rows.iter().any(|r|r.name=="wrong.jar"));assert!(folders(&dir).unwrap().is_empty());assert!(a.join("imported.jar").exists());assert!(b.join("wrong.jar").exists());assert!(fs::read_dir(&dir).unwrap().flatten().any(|e|e.file_name().to_string_lossy().starts_with("venbu-mod-sets-")));fs::remove_dir_all(temp).unwrap();
 }
 #[test]fn ambiguous_versions_require_selection(){let temp=std::env::temp_dir().join(format!("venbu-ambiguous-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));for name in ["1.21.4 sodium","1.21.4 fabric"]{let p=temp.join("mods").join(name);fs::create_dir_all(&p).unwrap();jar(&p.join("a.jar"),"a");}assert!(auto_choice(&temp,"1.21.4").unwrap().is_none());fs::remove_dir_all(temp).unwrap();}
}

#[cfg(test)]mod nested_version_tests{use super::*;
 #[test]fn one_version_group_multiple_nested_folders(){let d=tempfile::tempdir().unwrap();let game=d.path().join("game");let a=game.join("mods/1.21.4/graphics");let b=game.join("mods/1.21.4/other");let wrong=game.join("mods/1.21.3");for p in [&a,&b,&wrong]{fs::create_dir_all(p).unwrap();fs::write(p.join("x.jar"),"test").unwrap();}assert_eq!(auto_choice(&game,"1.21.4").unwrap(),Some(game.join("mods/1.21.4")));assert_eq!(auto_choice(&game,"1.21.3").unwrap(),Some(wrong));}
}

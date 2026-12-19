use std::{fs,io::{Read,Write},path::{Path,PathBuf},collections::{BTreeSet,BTreeMap,HashMap}};
type R<T>=Result<T,Box<dyn std::error::Error>>;
#[derive(Debug,Clone,Default)]
struct LoaderMetadata{ids:BTreeSet<String>,mc_rules:Vec<String>,required:BTreeSet<String>}
#[derive(Debug,Clone)]
pub struct ModFile{pub path:PathBuf,pub name:String,pub enabled:bool,pub ids:BTreeSet<String>,pub loaders:BTreeSet<String>,pub mc_rules:Vec<String>,pub required: BTreeSet<String>,pub error:Option<String>,by_loader:BTreeMap<String,LoaderMetadata>,loader_errors:BTreeMap<String,String>,stamp:Option<(u64,std::time::SystemTime)>}
pub fn disabled_base(name:&str)->Option<&str>{
 for suffix in [".disabled",".off",".disable",".inactive"]{
  if let Some(pos)=name.len().checked_sub(suffix.len()){
   if name.as_bytes()[pos..].eq_ignore_ascii_case(suffix.as_bytes())&&active_name(&name[..pos]){return Some(&name[..pos])}
  }
 }
 None
}
pub fn active_name(name:&str)->bool{name.as_bytes().last_chunk::<4>().is_some_and(|ext|ext.eq_ignore_ascii_case(b".jar"))}
// Reserved pack mod identities and the namespace for downloaded pack dependencies.
pub fn managed_fps(m:&ModFile)->bool{m.name.to_ascii_lowercase().starts_with("venbu-fps-")||m.ids.iter().any(|id|matches!(id.to_ascii_lowercase().as_str(),"sodium"|"lithium"|"ferritecore"|"ferrite-core"|"immediatelyfast"|"entityculling"|"modernfix"|"badoptimizations"|"moreculling"|"dynamic_fps"|"dynamic-fps"|"enhancedblockentities"|"ebe"|"particle_core"|"particle-core"|"scalablelux"|"noisium"|"threadtweak"|"embeddium"))}
// Do not modify or relabel third-party launcher code. Identify only known
// launcher-specific mod IDs; filenames alone are not proof of identity.
pub fn foreign_launcher(m:&ModFile)->bool{m.ids.iter().any(|id|matches!(id.to_ascii_lowercase().as_str(),"ogulniega-mod"|"ogulniega_mod"))}


pub const FOREIGN_LAUNCHER_MESSAGE:&str="Wykryto integrację poprzedniego launchera";
pub fn foreign_launcher_paths(dir:&Path)->R<Vec<PathBuf>>{
 Ok(scan(dir)?.into_iter().filter(|m|m.enabled&&foreign_launcher(m)).map(|m|m.path).collect())
}
pub fn foreign_launcher_help(dir:&Path,paths:&[PathBuf])->String{
 let mut message=format!("{FOREIGN_LAUNCHER_MESSAGE} — Minecraft nie został uruchomiony.\n\nFolder mods: {}\n\nWyłącz następujące pliki:",dir.join("mods").display());
 for path in paths{message.push_str(&format!("\n• {}",path.file_name().unwrap_or_default().to_string_lossy()));}
 message.push_str("\n\n1. Zamknij Minecraft i poprzedni launcher.\n2. Kliknij „Wyłącz wykryte mody” lub „Otwórz folder mods”.\n3. Przy ręcznej naprawie dopisz .disabled do pełnej nazwy każdego wymienionego pliku .jar (np. mod.jar.disabled).\n4. Kliknij GRAJ ponownie.\n\nNie usuwaj pozostałych modów. Wyłączenie zachowuje pliki i zmienia wyłącznie ich nazwy. Jeśli folder jest współdzielony z innym launcherem, użyj importu do nowej instancji Venbu, aby pozostawić oryginał bez zmian.");
 message
}
#[cfg(test)]mod foreign_help_tests{
 use super::*;
 #[test]fn disables_known_integration_without_touching_other_mods(){
  let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();
  for (name,id) in [("renamed.jar","ogulniega-mod"),("ogulniega-looking.jar","ordinary_mod"),("sodium.jar","sodium"),("venbu.jar","venbu_core")]{
   let mut z=zip::ZipWriter::new(fs::File::create(mods.join(name)).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":id,"version":"1"})).unwrap()).unwrap();z.finish().unwrap();
  }
  assert_eq!(disable_foreign_launcher(d.path()).unwrap(),vec!["renamed.jar".to_owned()]);
  assert!(mods.join("renamed.jar.disabled").is_file());assert!(!mods.join("renamed.jar").exists());
  for name in ["ogulniega-looking.jar","sodium.jar","venbu.jar"]{assert!(mods.join(name).is_file());}
  assert!(disable_foreign_launcher(d.path()).unwrap().is_empty());
 }
 #[test]fn help_contains_exact_filename_and_folder(){
  let d=tempfile::tempdir().unwrap();let path=d.path().join("mods/actual-integration-1.2.jar");
  let help=foreign_launcher_help(d.path(),&[path]);
  assert!(help.contains("actual-integration-1.2.jar"));
  assert!(help.contains(d.path().join("mods").to_string_lossy().as_ref()));
  assert!(help.contains("mod.jar.disabled"));
  assert!(help.contains("GRAJ"));
 }
}
pub fn disable_foreign_launcher(dir:&Path)->R<Vec<String>>{
 let rows=scan(dir)?;let mut disabled=Vec::new();
 for m in rows.iter().filter(|m|m.enabled&&foreign_launcher(m)){
  if m.ids.contains("venbu_core"){return Err("Mod ma jednocześnie identyfikator Venbu i innego launchera. Sprawdź jego pochodzenie.".into())}
  crate::instances::toggle_mod(dir,&m.path)?;disabled.push(m.name.clone());
 }
 Ok(disabled)
}
pub fn managed_component(m:&ModFile)->bool{m.ids.contains("venbu_core")||managed_fps(m)}
pub fn plain(p:&Path)->R<fs::Metadata>{
 let m=fs::symlink_metadata(p)?;
 if m.file_type().is_symlink(){return Err("Dowiązanie symboliczne w folderze modów".into())}
 #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err("Reparse point w folderze modów".into())}}
 Ok(m)
}
fn entry<Rd:Read+std::io::Seek>(z:&mut zip::ZipArchive<Rd>,name:&str)->R<Option<String>>{
 match z.by_name(name){Ok(f)=>{let mut b=String::new();f.take(1024*1024+1).read_to_string(&mut b)?;if b.len()>1024*1024{return Err("Za duże metadane moda".into())}Ok(Some(b))},Err(zip::result::ZipError::FileNotFound)=>Ok(None),Err(e)=>Err(e.into())}
}
fn file_stamp(meta:&fs::Metadata)->Option<(u64,std::time::SystemTime)>{Some((meta.len(),meta.modified().ok()?))}
pub fn describe(path:&Path)->R<ModFile>{
 let name=path.file_name().and_then(|n|n.to_str()).ok_or("Nieprawidłowa nazwa moda")?.to_owned();
 let meta=plain(path)?;if !meta.is_file(){return Err("Mod nie jest zwykłym plikiem".into())}let before=file_stamp(&meta);
 let mut z=zip::ZipArchive::new(std::io::BufReader::with_capacity(65536,fs::File::open(path)?))?;
 let mut ids=BTreeSet::new();let mut loaders=BTreeSet::new();let mut mc_rules=Vec::new();let mut required=BTreeSet::new();
 let mut by_loader=BTreeMap::new();let mut loader_errors=BTreeMap::new();
 for (file,loader) in [("fabric.mod.json","fabric"),("quilt.mod.json","quilt"),("META-INF/mods.toml","forge"),("META-INF/neoforge.mods.toml","neoforge")]{
  let result=(||->R<Option<LoaderMetadata>>{
   let Some(raw)=entry(&mut z,file)? else{return Ok(None)};
   let mut m=LoaderMetadata::default();
   match loader{
    "fabric"=>{let v:serde_json::Value=serde_json::from_str(&raw)?;let id=v["id"].as_str().filter(|s|!s.is_empty()).ok_or("Missing Fabric mod ID")?;m.ids.insert(id.to_owned());read_mc_rules(&v["depends"]["minecraft"],&mut m.mc_rules);if let Some(deps)=v["depends"].as_object(){m.required.extend(deps.keys().filter(|k|k.len()<=128).cloned());}for p in v["provides"].as_array().into_iter().flatten(){if let Some(id)=p.as_str(){m.ids.insert(id.to_owned());}}}
    "quilt"=>{let v:serde_json::Value=serde_json::from_str(&raw)?;let id=v["quilt_loader"]["id"].as_str().filter(|s|!s.is_empty()).ok_or("Missing Quilt mod ID")?;m.ids.insert(id.to_owned());for dep in v["quilt_loader"]["depends"].as_array().into_iter().flatten(){if dep["id"]=="minecraft"{read_mc_rules(&dep["versions"],&mut m.mc_rules);}else if dep["optional"]!=true{if let Some(id)=dep["id"].as_str(){m.required.insert(id.to_owned());}}}}
    _=>{let v:toml::Value=toml::from_str(&raw)?;if let Some(mods)=v.get("mods").and_then(|x|x.as_array()){for item in mods{if let Some(id)=item.get("modId").and_then(|x|x.as_str()){if !id.is_empty(){m.ids.insert(id.to_owned());}}}}if m.ids.is_empty(){return Err("Missing Forge/NeoForge mod ID".into())}if let Some(deps)=v.get("dependencies").and_then(|x|x.as_table()){for (owner,list) in deps{if !m.ids.contains(owner){continue}if let Some(list)=list.as_array(){for dep in list{if dep.get("mandatory").and_then(|x|x.as_bool())==Some(true)||dep.get("type").and_then(|x|x.as_str())==Some("required"){if let Some(id)=dep.get("modId").and_then(|x|x.as_str()){m.required.insert(id.to_owned());if id=="minecraft"{if let Some(range)=dep.get("versionRange").and_then(|x|x.as_str()){m.mc_rules.push(range.to_owned());}}}}}}}}}
   }
   Ok(Some(m))
  })();
  match result{Ok(Some(m))=>{ids.extend(m.ids.iter().cloned());loaders.insert(loader.to_owned());mc_rules.extend(m.mc_rules.iter().cloned());required.extend(m.required.iter().cloned());by_loader.insert(loader.to_owned(),m);},Ok(None)=>{},Err(e)=>{loader_errors.insert(loader.to_owned(),format!("{file}: {e}"));}}
 }
 let error=if ids.is_empty(){Some(if loader_errors.is_empty(){"Nieznany modloader lub brak metadanych".into()}else{loader_errors.values().cloned().collect::<Vec<_>>().join("\n")})}else{None};
 let after=plain(path).ok().filter(|m|m.is_file()).and_then(|m|file_stamp(&m));let stamp=before.filter(|s|Some(*s)==after);
 Ok(ModFile{path:path.to_owned(),name:name.clone(),enabled:active_name(&name),error,ids,loaders,mc_rules,required,by_loader,loader_errors,stamp})
}
// Resolve only the selected loader's metadata. A malformed descriptor for another
// loader must not reject a valid Fabric JAR, but a malformed selected descriptor must.
pub(crate) fn for_loader(m:&ModFile,loader:&str)->ModFile{
 let mut row=m.clone();
 let key=if loader=="quilt"&&!m.by_loader.contains_key("quilt")&&!m.loader_errors.contains_key("quilt"){"fabric"}else{loader};
 if let Some(meta)=m.by_loader.get(key){row.ids=meta.ids.clone();row.mc_rules=meta.mc_rules.clone();row.required=meta.required.clone();row.error=None;}
 else if let Some(error)=m.loader_errors.get(key){row.ids.clear();row.mc_rules.clear();row.required.clear();row.error=Some(error.clone());}
 else if !m.by_loader.is_empty(){row.ids.clear();row.mc_rules.clear();row.required.clear();}
 row
}
// describe() aggregates all loaders. Borrow a single matching descriptor
// only if it has exactly the same fields as the selected projection.
fn selected_row<'a>(m:&'a ModFile,loader:&str)->std::borrow::Cow<'a,ModFile>{
 let key=if loader=="quilt"&&!m.by_loader.contains_key("quilt")&&!m.loader_errors.contains_key("quilt"){"fabric"}else{loader};
 if m.error.is_none()&&m.by_loader.get(key).is_some_and(|meta|
  meta.ids==m.ids&&meta.mc_rules==m.mc_rules&&meta.required==m.required){
  return std::borrow::Cow::Borrowed(m)
 }
 std::borrow::Cow::Owned(for_loader(m,loader))
}
pub fn unverified_active_for(rows:&[ModFile],loader:&str)->Vec<String>{
 rows.iter().filter(|m|m.enabled).filter_map(|m|{
  let selected=selected_row(m,loader);
  if !blocking_metadata(&selected){return None}
  Some(format!("{}\n  {}",selected.name,selected.error.as_deref().unwrap_or("Unknown metadata error")))
 }).take(20).collect()
}
// Separate runtime files from the complete, recursive library.
pub fn is_root_mod(dir:&Path,m:&ModFile)->bool{m.path.parent()==Some(dir.join("mods").as_path())}
// Show unreadable active runtime files even if no Minecraft version can be inferred.
fn blocking_metadata(m:&ModFile)->bool{m.enabled&&m.error.is_some()&&!m.ids.contains("venbu_core")}
pub fn unverified_active(rows:&[ModFile])->Vec<String>{rows.iter().filter(|m|blocking_metadata(m)).take(20).map(|m|format!("{}\n  {}",m.name,m.error.as_deref().unwrap_or("Unknown metadata error"))).collect()}
fn read_mod_row(path:PathBuf)->ModFile{
 match describe(&path){
  Ok(row)=>row,
  Err(e)=>{
   let name=path.file_name().unwrap_or_default().to_string_lossy().into_owned();
   ModFile{path,enabled:active_name(&name),name,ids:BTreeSet::new(),loaders:BTreeSet::new(),
    mc_rules:Vec::new(),required:BTreeSet::new(),error:Some(e.to_string()),
    by_loader:BTreeMap::new(),loader_errors:BTreeMap::new(),stamp:None}
  }
 }
}
fn read_root_batch(mut paths:Vec<PathBuf>,parallel:bool)->R<Vec<ModFile>>{
 let read=|batch:Vec<PathBuf>|batch.into_iter().map(read_mod_row).collect::<Vec<_>>();
 if !parallel||paths.len()<2{return Ok(read(paths))}
 let right=paths.split_off(paths.len().div_ceil(2));
 std::thread::scope(|scope|->R<Vec<ModFile>>{
  let worker=scope.spawn(move||read(right));
  let mut rows=read(paths);
  rows.extend(worker.join().map_err(|_|"Przerwano odczyt metadanych modów")?);
  Ok(rows)
 })
}
fn walk<'a>(root:&Path,recursive:bool,active_only:bool,depth:usize,budget:&mut usize,rows:&mut Vec<ModFile>,previous:&HashMap<&Path,&'a ModFile>,hits:&mut Vec<&'a ModFile>)->R<()>{
 if depth>64{return Err("Przekroczono limit 64 poziomów folderów modów".into())}
 if !plain(root)?.is_dir(){return Err("Nieprawidłowy folder mods".into())}
 let mut skipped=0usize;
 let mut pending=Vec::new();
 for e in fs::read_dir(root)?{let e=e?;if *budget==0{return Err("Przekroczono limit 500 000 wpisów w folderze mods".into())}*budget-=1;
  let path=e.path();
  let meta=match plain(&path){Ok(m)=>m,Err(_)=>continue};
  if meta.is_dir(){if recursive{walk(&path,true,active_only,depth+1,budget,rows,previous,hits)?;}continue}
  let filename=e.file_name();
  let name=filename.to_string_lossy();
  let enabled=active_name(&name);
  if !meta.is_file()||(!enabled&&disabled_base(&name).is_none()){continue}
  if rows.len()+hits.len()+pending.len()+skipped>=10000{return Err("Przekroczono limit 10 000 plików modów".into())}
  if active_only&&!enabled{skipped+=1;continue}
  if let Some(old)=previous.get(path.as_path()){
   if old.stamp.is_some()&&old.stamp==file_stamp(&meta)&&old.error.is_none(){hits.push(*old);continue}
  }
  if recursive{rows.push(read_mod_row(path));}else{pending.push(path);}
 }
 if !pending.is_empty(){
  let parallel=pending.len()>=12&&crate::performance::logical_cpus()>=4&&crate::performance::memory().1>=6;
  rows.extend(read_root_batch(pending,parallel)?);
 }
 Ok(())

}
fn scan_impl(dir:&Path,recursive:bool,include_archives:bool,previous:&[ModFile])->R<Vec<ModFile>>{
 Ok(scan_refresh(dir,recursive,include_archives,previous,false)?.unwrap_or_default())
}
// None means every previous path was found with an unchanged stamp.
// Retain references until traversal finishes so an unchanged refresh needs
// no ModFile clones, sorting, group rebuild or new UI snapshot.
fn scan_refresh(dir:&Path,recursive:bool,include_archives:bool,previous:&[ModFile],reuse:bool)->R<Option<Vec<ModFile>>>{
 let root=dir.join("mods");
 let mut hits=Vec::with_capacity(previous.len());
 let old_count=previous.len();
 let previous:HashMap<&Path,&ModFile>=previous.iter().map(|m|(m.path.as_path(),m)).collect();
 let mut rows=Vec::new();let mut budget=500000;
 match fs::symlink_metadata(&root){Ok(_)=>walk(&root,recursive,false,0,&mut budget,&mut rows,&previous,&mut hits)?,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(e.into())}
 if recursive&&include_archives&&dir.is_dir(){
  // Retain visibility of archived version sets after activation; these are not runtime mods.
  for e in fs::read_dir(dir)?{let e=e?;let name=e.file_name().to_string_lossy().into_owned();let p=e.path();
   if (name.starts_with("venbu-mod-sets-")||name=="venbu-imported-mod-sets")&&plain(&p).is_ok_and(|m|m.is_dir()){walk(&p,true,false,0,&mut budget,&mut rows,&previous,&mut hits)?;}
  }
 }
 if reuse&&rows.is_empty()&&hits.len()==old_count&&previous.len()==old_count{return Ok(None)}
 rows.extend(hits.into_iter().cloned());
 rows.sort_by_cached_key(|m|(m.path.to_string_lossy().to_ascii_lowercase(),m.path.clone()));Ok(Some(rows))
}
pub fn scan_active_root(dir:&Path)->R<Vec<ModFile>>{
 let root=dir.join("mods");
 match fs::symlink_metadata(&root){
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(Vec::new()),
  Err(e)=>return Err(e.into()),Ok(_)=>{}
 }
 let mut rows=Vec::new();let mut budget=500000;
 walk(&root,false,true,0,&mut budget,&mut rows,&HashMap::new(),&mut Vec::new())?;
 rows.sort_by_cached_key(|m|(m.path.to_string_lossy().to_ascii_lowercase(),m.path.clone()));
 Ok(rows)
}
pub fn scan(dir:&Path)->R<Vec<ModFile>>{scan_impl(dir,false,false,&[])}
// Only reuse successful metadata during the same preparation operation. Changed
// or newly added JARs are always described again. No persistent trust cache.
pub fn scan_root_cached(dir:&Path,previous:&[ModFile])->R<Vec<ModFile>>{scan_impl(dir,false,false,previous)}
pub fn scan_all(dir:&Path)->R<Vec<ModFile>>{scan_impl(dir,true,true,&[])}
// Reuse only successful metadata reads for unchanged paths on passive refresh.
// Explicit refresh and operations that modify files always perform fresh reads.
pub fn scan_all_cached(dir:&Path,previous:&[ModFile])->R<Vec<ModFile>>{if previous.is_empty(){scan_all(dir)}else{scan_impl(dir,true,true,previous)}}
// The interactive mod manager must not traverse backup/archived sets.
pub fn refresh_live(dir:&Path,previous:Option<&[ModFile]>)->R<Option<Vec<ModFile>>>{
 scan_refresh(dir,true,false,previous.unwrap_or_default(),previous.is_some())
}
pub fn scan_live_cached(dir:&Path,previous:&[ModFile])->R<Vec<ModFile>>{scan_impl(dir,true,false,previous)}
// Cached presentation data: rebuilding is necessary only when the scan
// snapshot or the user's filter changes, never on every GUI frame.
pub struct LibraryView{
 pub rows:std::sync::Arc<Vec<ModFile>>,
 root:PathBuf,
 query:String,
 filter:usize,
 scope:Option<String>,
 current:String,
 pub groups:std::sync::Arc<Vec<(String,usize)>>,
 pub visible:Vec<usize>,
 pub on:usize,
 pub off:usize,
 pub loader:Option<&'static str>,
}
impl LibraryView{
 pub fn new(rows:std::sync::Arc<Vec<ModFile>>,dir:&Path,query:&str,filter:usize)->Self{
  Self::scoped(rows,dir,query,filter,None,"")
 }
 pub fn scoped(rows:std::sync::Arc<Vec<ModFile>>,dir:&Path,query:&str,filter:usize,scope:Option<&str>,current:&str)->Self{
  let groups=std::sync::Arc::new(if current.is_empty(){vec![]}else{version_folders(dir,&rows,current)});
  Self::scoped_cached(rows,dir,query,filter,scope,current,groups)
 }
 // The live launcher always uses the game version; do not generate other folder tabs.
 pub fn current_only(rows:std::sync::Arc<Vec<ModFile>>,dir:&Path,query:&str,filter:usize,current:&str,_groups:Option<std::sync::Arc<Vec<(String,usize)>>>) -> Self{
  let root=dir.join("mods");
  let mut candidates=rows.iter().enumerate().filter(|(_,m)|m.path.starts_with(&root)&&!managed_component(m)&&(version_matches(dir,m,current)||(is_root_mod(dir,m)&&blocking_metadata(m)))).map(|(i,_)|i).collect::<Vec<_>>();
  // Runtime copies take priority; archived sets never appear. Stable ordering
  // ensures searching or changing filters cannot select another copy of a mod.
  candidates.sort_by_key(|&i|{let m=&rows[i];(if is_root_mod(dir,m){if m.enabled{0}else{1}}else if m.enabled{2}else{3},i)});
  let mut seen=BTreeSet::new();let mut names=BTreeSet::new();let mut chosen=Vec::new();
  for i in candidates{let m=&rows[i];
   if m.ids.is_empty(){let name=disabled_base(&m.name).unwrap_or(&m.name).to_ascii_lowercase();if !names.insert(name){continue}}
   else{if m.ids.iter().any(|id|seen.contains(&id.to_ascii_lowercase()))&&!(is_root_mod(dir,m)&&m.enabled){continue}seen.extend(m.ids.iter().map(|id|id.to_ascii_lowercase()));}
   chosen.push(i);
  }
  chosen.sort_unstable_by_key(|&i|(if is_root_mod(dir,&rows[i])&&blocking_metadata(&rows[i]){0}else{1},i));
  let groups=std::sync::Arc::new(vec![(current.to_owned(),chosen.len())]);
  let mut on=0;let mut off=0;let mut visible=Vec::new();
  for &i in &chosen{let m=&rows[i];let direct=is_root_mod(dir,m);
   if direct{if m.enabled{on+=1}else{off+=1}}
   let matches_filter=match filter{0=>true,1=>direct&&m.enabled,2=>direct&&!m.enabled,3=>!direct,4=>m.error.is_some()||foreign_launcher(m),_=>false};
   if matches_filter&&mod_query_matches(m,&root,query){visible.push(i);}
  }
  let loader=detected_loader(chosen.iter().map(|&i|&rows[i]).filter(|m|is_root_mod(dir,m)));
  Self{rows,root,query:query.to_owned(),filter,scope:Some(current.to_owned()),current:current.to_owned(),groups,visible,on,off,loader}
 }
 pub fn scoped_cached(rows:std::sync::Arc<Vec<ModFile>>,dir:&Path,query:&str,filter:usize,scope:Option<&str>,current:&str,groups:std::sync::Arc<Vec<(String,usize)>>)->Self{
  let root=dir.join("mods");
  let mut on=0;let mut off=0;let mut visible=Vec::with_capacity(rows.len());
  for (index,m) in rows.iter().enumerate(){
   if managed_component(m)||scope.is_some_and(|v|!in_version_folder(dir,m,v,&groups)){continue}
   let direct=m.path.parent()==Some(root.as_path());
   if direct{if m.enabled{on+=1}else{off+=1}}
   let matches_filter=match filter{0=>true,1=>direct&&m.enabled,2=>direct&&!m.enabled,3=>!direct,_=>false};
   if matches_filter&&mod_query_matches(m,&root,query){visible.push(index);}
  }
  let loader=detected_loader(rows.iter().filter(|m|m.path.parent()==Some(root.as_path())&&scope.is_none_or(|v|in_version_folder(dir,m,v,&groups))));
  Self{rows,root,query:query.to_owned(),filter,scope:scope.map(str::to_owned),current:current.to_owned(),groups,visible,on,off,loader}
 }
 pub fn matches(&self,rows:&std::sync::Arc<Vec<ModFile>>,dir:&Path,query:&str,filter:usize)->bool{
  self.matches_scoped(rows,dir,query,filter,None,"")
 }
 pub fn reusable_groups(&self,rows:&std::sync::Arc<Vec<ModFile>>,dir:&Path,current:&str)->Option<std::sync::Arc<Vec<(String,usize)>>>{
  (std::sync::Arc::ptr_eq(&self.rows,rows)&&self.root==dir.join("mods")&&self.current==current).then(||self.groups.clone())
 }
 pub fn matches_scoped(&self,rows:&std::sync::Arc<Vec<ModFile>>,dir:&Path,query:&str,filter:usize,scope:Option<&str>,current:&str)->bool{
  std::sync::Arc::ptr_eq(&self.rows,rows)&&self.root==dir.join("mods")&&self.query==query&&self.filter==filter&&self.scope.as_deref()==scope&&self.current==current
 }
}
fn mod_query_matches(m:&ModFile,root:&Path,query:&str)->bool{
 if query.is_empty(){return true}
 let path=m.path.strip_prefix(root).unwrap_or(&m.path).to_string_lossy().to_lowercase();
 let ids=m.ids.iter().map(|id|id.to_lowercase()).collect::<Vec<_>>();
 query.split_whitespace().all(|word|path.contains(word)||ids.iter().any(|id|id.contains(word)))
}
// Conservative local compatibility; unsupported syntax is unknown, not compatible.
pub const UNKNOWN_VERSION:&str="Nieustalona wersja";
fn read_mc_rules(v:&serde_json::Value,out:&mut Vec<String>){
 if let Some(s)=v.as_str(){if s.len()<=256{out.push(s.to_owned());}}
 else if let Some(a)=v.as_array(){for s in a.iter().take(32).filter_map(|v|v.as_str()){if s.len()<=256{out.push(s.to_owned());}}}
}
fn numeric_version(s:&str)->Option<[u32;3]>{
 let mut result=[0;3];let mut n=0;
 for x in s.split('.') {if n>=3||x.is_empty()||!x.bytes().all(|b|b.is_ascii_digit()){return None}result[n]=x.parse().ok()?;n+=1;}
 if n<2||result[0]!=1{return None}Some(result)
}
fn exact_version(s:&str)->bool{numeric_version(s).is_some()}
fn version_rule(rule:&str,mc:&str)->Option<bool>{
 let rule=rule.trim();
 if rule==mc||rule.strip_prefix("=")==Some(mc){return Some(true)}
 let mcnum=numeric_version(mc)?;
 if rule=="*"{return Some(true)}
 if rule.starts_with('[')||rule.starts_with('('){
  if !(rule.ends_with(']')||rule.ends_with(')')){return None}
  let body=&rule[1..rule.len()-1];
  if let Some((lo,hi))=body.split_once(','){
   if hi.contains(','){return None}
   let low=if lo.trim().is_empty(){true}else{let v=numeric_version(lo.trim())?;if rule.starts_with('['){mcnum>=v}else{mcnum>v}};
   let high=if hi.trim().is_empty(){true}else{let v=numeric_version(hi.trim())?;if rule.ends_with(']'){mcnum<=v}else{mcnum<v}};
   return Some(low&&high)
  }
  return if rule.starts_with('[')&&rule.ends_with(']'){Some(mcnum==numeric_version(body)?)}else{None}
 }
 if rule.contains("||"){let mut known=false;let mut unknown=false;for r in rule.split("||"){match version_rule(r,mc){Some(true)=>return Some(true),Some(false)=>known=true,None=>unknown=true}}return if known&&!unknown{Some(false)}else{None}}
 let mut any=false;let mut passed=true;
 for t in rule.split_ascii_whitespace(){
  any=true;
  let (op,raw)=[">=","<=",">","<","=","~","^"].into_iter().find_map(|op|t.strip_prefix(op).map(|s|(op,s))).unwrap_or(("=",t));
  if raw.ends_with(".x")||raw.ends_with(".*"){let prefix=raw.rsplit_once('.')?.0;passed&=mc==prefix||mc.strip_prefix(prefix).is_some_and(|s|s.starts_with('.'));continue}
  let v=numeric_version(raw)?;
  passed&=match op{">="=>mcnum>=v,"<="=>mcnum<=v,">"=>mcnum>v,"<"=>mcnum<v,"~"=>mcnum>=v&&mcnum[..2]==v[..2],"^"=>mcnum>=v&&mcnum[0]==v[0],_=>mcnum==v};
 }
 any.then_some(passed)
}
pub fn version_compatibility(m:&ModFile,mc:&str)->Option<bool>{
 if m.mc_rules.is_empty(){return None}
 let mut unknown=false;
 for rule in &m.mc_rules{match version_rule(rule,mc){Some(true)=>return Some(true),Some(false)=>{},None=>unknown=true}}
 if unknown{None}else{Some(false)}
}
fn version_tokens(s:&str)->impl Iterator<Item=&str>{s.split(|c:char|!c.is_ascii_digit()&&c!='.').map(|s|s.trim_matches('.')).filter(|s|exact_version(s))}
fn path_version(dir:&Path,m:&ModFile)->Option<String>{
 let rel=m.path.strip_prefix(dir).ok()?;
 // Ignore the filename and archive timestamp: only version directory labels count.
 for c in rel.parent()?.components().skip(1){let name=c.as_os_str().to_string_lossy();if let Some(v)=version_tokens(&name).next(){return Some(v.to_owned());};}
 None
}
pub fn version_matches(dir:&Path,m:&ModFile,mc:&str)->bool{
 if let Some(v)=path_version(dir,m){return v==mc&&version_compatibility(m,mc)!=Some(false)}
 version_compatibility(m,mc)==Some(true)
}
pub fn version_folders(dir:&Path,rows:&[ModFile],current:&str)->Vec<(String,usize)>{
 let mut versions=BTreeSet::from([current.to_owned()]);
 for m in rows.iter().filter(|m|!managed_component(m)){
  if let Some(v)=path_version(dir,m){versions.insert(v);}
  for rule in &m.mc_rules{let rule=rule.trim();let exact=rule.trim_start_matches('=').trim_start_matches('[').trim_end_matches(']');if exact_version(exact){versions.insert(exact.to_owned());}}
 }
 let mut groups=Vec::new();let mut matched=vec![false;rows.len()];
 for version in versions.into_iter().rev(){let mut n=0;for (i,m) in rows.iter().enumerate(){if managed_component(m){matched[i]=true;continue}if version_matches(dir,m,&version){n+=1;matched[i]=true;}}if n>0||version==current{groups.push((version,n));}}
 let n=matched.iter().filter(|v|!**v).count();if n>0{groups.push((UNKNOWN_VERSION.into(),n));}groups
}
pub fn in_version_folder(dir:&Path,m:&ModFile,version:&str,groups:&[(String,usize)])->bool{
 if version==UNKNOWN_VERSION{!groups.iter().filter(|(v,_)|v!=UNKNOWN_VERSION).any(|(v,_)|version_matches(dir,m,v))}
 else{version_matches(dir,m,version)}
}
#[cfg(test)]mod version_tests{use super::*;
 #[test]fn ranges(){assert_eq!(version_rule(">=1.21.2 <1.21.5","1.21.4"),Some(true));assert_eq!(version_rule("1.21.1","1.21.4"),Some(false));assert_eq!(version_rule("[1.21.2,1.21.5)","1.21.5"),Some(false));assert_eq!(version_rule("1.21.x","1.21.4"),Some(true));assert_eq!(version_rule("something","1.21.4"),None);}
 #[test]fn folders_are_isolated(){let d=tempfile::tempdir().unwrap();let game=d.path();let mut rows=Vec::new();for (p,rule) in [("mods/1.21.4/a.jar","1.21.4"),("mods/1.20.6/b.jar","1.20.6"),("mods/c.jar","1.21.4"),("mods/d.jar","unknown")]{let path=game.join(p);fs::create_dir_all(path.parent().unwrap()).unwrap();let mut z=zip::ZipWriter::new(fs::File::create(&path).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":"example","depends":{"minecraft":rule}})).unwrap()).unwrap();z.finish().unwrap();rows.push(describe(&path).unwrap());}
 let groups=version_folders(game,&rows,"1.21.4");assert_eq!(groups.iter().find(|(v,_)|v=="1.21.4").unwrap().1,2);assert_eq!(groups.iter().find(|(v,_)|v=="1.20.6").unwrap().1,1);assert_eq!(groups.iter().find(|(v,_)|v==UNKNOWN_VERSION).unwrap().1,1);assert!(!in_version_folder(game,&rows[1],"1.21.4",&groups));}
}
pub fn supports(m:&ModFile,loader:&str)->bool{m.loaders.contains(loader)||(loader=="quilt"&&m.loaders.contains("fabric"))}
pub fn detected_loader<'a,I>(rows:I)->Option<&'static str> where I:IntoIterator<Item=&'a ModFile>,I::IntoIter:Clone{
 let rows=rows.into_iter();
 let mut possibilities:BTreeSet<&str>=["fabric","quilt","forge","neoforge"].into_iter().collect();let mut known=0;
 let active_known=rows.clone().any(|m|m.enabled&&!m.loaders.is_empty());
 for m in rows.filter(|m|(!active_known||m.enabled)&&!m.loaders.is_empty()){known+=1;possibilities.retain(|l|supports(m,l));}
 if known==0{return None}
 if possibilities.len()==1{return possibilities.into_iter().next()}
 if possibilities.len()==2&&possibilities.contains("fabric")&&possibilities.contains("quilt"){return Some("fabric")}
 None
}
pub fn enable_compatible(dir:&Path,loader:&str)->R<String>{enable_matching(dir,loader,None)}
pub fn enable_compatible_version(dir:&Path,loader:&str,mc:&str)->R<String>{enable_matching(dir,loader,Some(mc))}
fn enable_matching(dir:&Path,loader:&str,mc:Option<&str>)->R<String>{
 let rows=scan(dir)?;let mut occupied:BTreeSet<String>=rows.iter().filter(|m|m.enabled).flat_map(|m|m.ids.iter().cloned()).collect();let mut done=0;let mut skipped=0;
 for m in rows.iter().filter(|m|!m.enabled&&!managed_component(m)){if foreign_launcher(m)||mc.is_some_and(|v|!version_matches(dir,m,v))||m.error.is_some()||!supports(m,loader)||m.ids.iter().any(|id|occupied.contains(id)){skipped+=1;continue}
  match crate::instances::toggle_mod(dir,&m.path){Ok(_)=>{occupied.extend(m.ids.iter().cloned());done+=1},Err(_)=>skipped+=1}
 }Ok(format!("Włączono {done} modów; pominięto {skipped} (duplikaty, inny loader lub błędne metadane). Sprawdź zgodność wersji Minecraft."))
}
pub fn install_new(stage:&Path,dst:&Path,files:&[PathBuf])->R<usize>{
 if !plain(dst)?.is_dir()||!plain(stage)?.is_dir(){return Err("Nieprawidłowy folder mods lub staging".into())}
 let mut names=BTreeSet::new();
 for file in files{
  if file.parent()!=Some(stage)||!plain(file)?.is_file(){return Err("Nieprawidłowy plik staging".into())}
  let name=file.file_name().and_then(|n|n.to_str()).ok_or("Brak nazwy")?;
  if (!active_name(name)&&disabled_base(name).is_none())||!names.insert(name.to_ascii_lowercase()){return Err("Nieprawidłowa lub powielona nazwa moda".into())}
  match fs::symlink_metadata(dst.join(name)){Ok(_)=>return Err("Mod już istnieje".into()),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(e.into())}
 }
 let mut installed:Vec<PathBuf>=Vec::new();
 let r=(||->R<usize>{for file in files{
  if file.parent()!=Some(stage)||!plain(file)?.is_file(){return Err("Nieprawidłowy plik staging".into())}
  let target=dst.join(file.file_name().ok_or("Brak nazwy")?);
  let mut out=fs::OpenOptions::new().write(true).create_new(true).open(&target)?;
  installed.push(target);
  std::io::copy(&mut fs::File::open(file)?,&mut out)?;out.flush()?;out.sync_all()?;
 }Ok(installed.len())})();
 if r.is_err(){for path in installed{let _=fs::remove_file(path);}}r
}
#[cfg(test)]mod tests{
 use super::*;
 fn root()->PathBuf{let p=tempfile::Builder::new().prefix("venbu-mod-test-").tempdir().unwrap().keep();fs::create_dir(p.join("mods")).unwrap();p}
 fn jar(path:&Path,id:&str){let mut z=zip::ZipWriter::new(fs::File::create(path).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":id,"version":"1"})).unwrap()).unwrap();z.finish().unwrap();}
 #[test]fn imported_disabled_and_duplicates(){let p=root();jar(&p.join("mods/a.jar"),"a");jar(&p.join("mods/b.jar.off"),"b");jar(&p.join("mods/a-copy.jar.disabled"),"a");let rows=scan(&p).unwrap();assert_eq!(detected_loader(&rows),Some("fabric"));enable_compatible(&p,"fabric").unwrap();assert!(p.join("mods/b.jar").exists());assert!(p.join("mods/a-copy.jar.disabled").exists());fs::remove_dir_all(p).unwrap();}
 #[test]fn recursive_library_separates_active_and_nested(){
 let p=root();let a=p.join("mods/1.21.4 sodium");let b=p.join("mods/1.20.6/extra/a/b/c/d");fs::create_dir_all(&a).unwrap();fs::create_dir_all(&b).unwrap();
 jar(&p.join("mods/same.jar"),"root");jar(&a.join("same.jar"),"nested");jar(&b.join("off.jar.disabled"),"off");fs::write(b.join("broken.jar"),b"not a zip").unwrap();fs::write(b.join("readme.txt"),b"not a mod").unwrap();
 let rows=scan_all(&p).unwrap();assert_eq!(rows.len(),4);assert_eq!(scan(&p).unwrap().len(),1);assert_eq!(rows.iter().filter(|r|is_root_mod(&p,r)).count(),1);
 assert!(rows.iter().any(|r|r.name=="off.jar.disabled"&&!r.enabled));assert!(rows.iter().any(|r|r.name=="broken.jar"&&r.error.is_some()));assert!(rows.iter().any(|r|r.ids.contains("nested")));assert!(a.join("same.jar").exists());fs::remove_dir_all(p).unwrap();
 }
 #[test]fn view_filters_and_invalidates_by_snapshot(){
  let p=root();let nested=p.join("mods/nested");fs::create_dir(&nested).unwrap();
  jar(&p.join("mods/a.jar"),"alpha");jar(&p.join("mods/b.jar.disabled"),"beta");jar(&nested.join("c.jar"),"gamma");
  let rows=std::sync::Arc::new(scan_all(&p).unwrap());
  let all=LibraryView::new(rows.clone(),&p,"",0);assert_eq!((all.on,all.off,all.visible.len()),(1,1,3));assert_eq!(all.loader,Some("fabric"));
  assert!(all.matches(&rows,&p,"",0));assert!(!all.matches(&rows,&p,"alpha",0));
  let view=LibraryView::new(rows.clone(),&p,"beta",2);assert_eq!(view.visible.len(),1);assert!(rows[view.visible[0]].ids.contains("beta"));
  assert_eq!(LibraryView::new(rows.clone(),&p,"",3).visible.len(),1);
  assert!(!all.matches(&std::sync::Arc::new((*rows).clone()),&p,"",0));fs::remove_dir_all(p).unwrap();
 }
 #[test]fn parallel_descriptors_preserve_errors_and_order(){
  let p=root();
  let mut paths=Vec::new();
  for i in 0..15{
   let path=p.join("mods").join(format!("{i}.jar"));
   if i==6{fs::write(&path,b"broken").unwrap()}else{jar(&path,&format!("alpha{i}"))}
   paths.push(path);
  }
  for count in [0,1,2,12,15]{
   let serial=read_root_batch(paths[..count].to_vec(),false).unwrap();
   let parallel=read_root_batch(paths[..count].to_vec(),true).unwrap();
   assert_eq!(serial.len(),parallel.len());
   for (a,b) in serial.iter().zip(&parallel){
    assert_eq!(a.path,b.path);assert_eq!(a.ids,b.ids);assert_eq!(a.error,b.error);
   }
   assert_eq!(preflight_rows(&serial,"1.21.4","fabric"),preflight_rows(&parallel,"1.21.4","fabric"));
  }
  assert_eq!(scan_active_root(&p).unwrap().iter().filter(|m|m.error.is_some()).count(),1);
  fs::remove_dir_all(p).unwrap();
 }
 #[test]fn selected_metadata_matches_owned_projection(){
  let p=root();
  jar(&p.join("mods/a.jar"),"alpha");
  fs::write(p.join("mods/b.jar"),b"broken").unwrap();
  let rows=scan(&p).unwrap();
  assert!(matches!(selected_row(&rows[0],"fabric"),std::borrow::Cow::Borrowed(_)));
  for loader in ["fabric","quilt","forge","neoforge"]{
   let owned=rows.iter().map(|m|for_loader(m,loader)).collect::<Vec<_>>();
   assert_eq!(unverified_active_for(&rows,loader),unverified_active(&owned));
   for (raw,expected) in rows.iter().zip(&owned){
    let view=selected_row(raw,loader);
    assert_eq!(view.ids,expected.ids);
    assert_eq!(view.mc_rules,expected.mc_rules);
    assert_eq!(view.required,expected.required);
    assert_eq!(view.error,expected.error);
   }
  }
  fs::remove_dir_all(p).unwrap();
 }
 #[test]fn live_refresh_reuses_only_unchanged_views(){
  let p=root();
  let first=refresh_live(&p,None).unwrap().unwrap();
  assert!(first.is_empty());
  assert!(refresh_live(&p,Some(&first)).unwrap().is_none());
  let nested=p.join("mods/nested");fs::create_dir(&nested).unwrap();
  let a=p.join("mods/a.jar");let b=nested.join("b.jar.disabled");
  jar(&a,"alpha");jar(&b,"beta");
  let next=refresh_live(&p,Some(&first)).unwrap().unwrap();
  assert_eq!(next.len(),2);
  assert!(refresh_live(&p,Some(&next)).unwrap().is_none());
  fs::rename(&b,nested.join("b.jar")).unwrap();
  let enabled=refresh_live(&p,Some(&next)).unwrap().unwrap();
  assert!(enabled.iter().all(|m|m.enabled));
  fs::remove_file(&a).unwrap();
  let remaining=refresh_live(&p,Some(&enabled)).unwrap().unwrap();
  assert_eq!(remaining.len(),1);
  fs::write(nested.join("b.jar"),b"broken").unwrap();
  let broken=refresh_live(&p,Some(&remaining)).unwrap().unwrap();
  assert!(broken[0].error.is_some());
  assert!(refresh_live(&p,Some(&broken)).unwrap().is_some());
  fs::remove_dir_all(p).unwrap();
 }
 #[test]fn cached_refresh_tracks_changes_and_deletions(){
 let p=root();let a=p.join("mods/a.jar");let b=p.join("mods/b.jar");jar(&a,"first");jar(&b,"second");
 let old=scan_all(&p).unwrap();assert_eq!(scan_all_cached(&p,&old).unwrap().len(),2);
 std::fs::write(&a,b"broken archive").unwrap();std::fs::remove_file(&b).unwrap();
 let fresh=scan_all_cached(&p,&old).unwrap();assert_eq!(fresh.len(),1);assert!(fresh[0].error.is_some());
 jar(&a,"replacement");let fresh=scan_all_cached(&p,&fresh).unwrap();assert!(fresh[0].ids.contains("replacement"));
 std::fs::remove_dir_all(p).unwrap();
 }
 #[test]fn merging_never_overwrites(){let p=root();let d=p.join("mods");let stage=p.join("stage");fs::create_dir(&stage).unwrap();fs::write(d.join("old.jar"),b"old").unwrap();fs::write(stage.join("new.jar"),b"new").unwrap();fs::write(stage.join("old.jar"),b"bad").unwrap();assert!(install_new(&stage,&d,&[stage.join("new.jar"),stage.join("old.jar")]).is_err());assert_eq!(fs::read(d.join("old.jar")).unwrap(),b"old");assert!(!d.join("new.jar").exists());assert_eq!(install_new(&stage,&d,&[stage.join("new.jar")]).unwrap(),1);fs::remove_dir_all(p).unwrap();}
}

#[cfg(test)] mod polish_tests{use super::*;#[test]fn missing_and_invalid_mod_directory(){let p=std::env::temp_dir().join(format!("venbu-polish-scan-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&p).unwrap();assert!(scan_all(&p).unwrap().is_empty());fs::write(p.join("mods"),b"not a directory").unwrap();assert!(scan_all(&p).is_err());fs::remove_dir_all(p).unwrap();}}

#[cfg(test)]mod archived_library_tests{use super::*;#[test]fn archived_sets_visible_not_active(){let d=tempfile::tempdir().unwrap();let p=d.path().join("venbu-mod-sets-123/1.21.4");fs::create_dir_all(&p).unwrap();fs::write(p.join("old.jar"),"test").unwrap();assert_eq!(scan_all(d.path()).unwrap().len(),1);assert!(scan(d.path()).unwrap().is_empty());assert!(crate::mod_sets::folders_from_rows(d.path(),&scan_all(d.path()).unwrap()).is_empty());}}

pub fn preflight(dir:&Path,mc:&str,loader:&str)->R<Vec<String>>{
 if loader=="vanilla"{return Ok(vec![])}
 Ok(preflight_rows(&scan(dir)?,mc,loader))
}
fn hard_version_rule(rule:&str,loader:&str)->bool{
 if exact_version(rule.trim().trim_start_matches('=')){return true}
 loader=="fabric"&&!rule.trim().is_empty()&&rule.split_ascii_whitespace().all(|token|[">=","<=",">","<","="].into_iter().find_map(|op|token.strip_prefix(op)).is_some_and(exact_version))
}
pub fn preflight_rows(rows:&[ModFile],mc:&str,loader:&str)->Vec<String>{
 if loader=="vanilla"{return vec![]}
 let mut ids=std::collections::BTreeMap::<String,String>::new();
 let mut issues=Vec::new();
 for original in rows.iter().filter(|m|m.enabled){
  let selected=selected_row(original,loader);let m=selected.as_ref();
  if m.error.is_some(){issues.push(format!("Plik: {} | {}",m.name,m.error.as_deref().unwrap_or("Unknown metadata error")));continue}
  // Managed Core is checked and replaced by its own receipt-based installer.
  if m.ids.contains("venbu_core"){continue}
  if !m.loaders.is_empty()&&!supports(m,loader){issues.push(format!("Plik: {} | Problem: niewłaściwy modloader. Mod: {}; wybrano: {loader}. Rozwiązanie: pobierz wariant dla {loader} lub wyłącz ten plik.",m.name,m.loaders.iter().cloned().collect::<Vec<_>>().join(", ")));}
  // Only fully understood exact and simple Fabric numeric conjunctions are hard errors.
  if !m.mc_rules.is_empty()&&m.mc_rules.iter().all(|r|hard_version_rule(r,loader))&&version_compatibility(m,mc)==Some(false){
   issues.push(format!("Plik: {} | Problem: wymaga Minecraft {}, wybrano {mc}. Rozwiązanie: zainstaluj wersję moda dla {mc} lub wyłącz plik.",m.name,m.mc_rules.join(" lub ")));
  }
  for id in &m.ids{if let Some(old)=ids.insert(id.clone(),m.name.clone()){issues.push(format!("Duplikat ID {id}: {old} oraz {}. Rozwiązanie: zostaw tylko jeden zgodny plik JAR; nie usuwaj obu.",m.name));}}
 }
 issues
}
#[cfg(test)]mod preflight_tests{use super::*;
 #[test]fn blocks_exact_mismatch_but_not_unknown(){
 let d=tempfile::tempdir().unwrap();let p=d.path().join("mods");fs::create_dir(&p).unwrap();
 for (name,rule) in [("a","1.21.1"),("b","unknown"),("c","1.21.4")]{let mut z=zip::ZipWriter::new(fs::File::create(p.join(format!("{name}.jar"))).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":name,"depends":{"minecraft":rule}})).unwrap()).unwrap();z.finish().unwrap();}
 let issues=preflight(d.path(),"1.21.4","fabric").unwrap();assert_eq!(issues.len(),1);assert!(issues[0].contains("a.jar"));
 }
}

// Read declared Fabric Jar-in-Jar metadata in memory, never extract or run code.
// A bounded scan only adds known provided IDs; unknown nested dependencies remain advisory.
fn nested_fabric_ids<Rd:Read+std::io::Seek>(z:&mut zip::ZipArchive<Rd>,depth:usize,bytes:&mut u64,count:&mut usize,provided:&mut BTreeSet<String>){
 if depth>4||*bytes==0||*count==0{return}
 let Ok(Some(raw))=entry(z,"fabric.mod.json")else{return};
 let Ok(v)=serde_json::from_str::<serde_json::Value>(&raw)else{return};
 if depth>0{let Some(id)=v["id"].as_str().filter(|s|!s.is_empty())else{return};provided.insert(id.to_owned());for id in v["provides"].as_array().into_iter().flatten().filter_map(|x|x.as_str()){provided.insert(id.to_owned());}}
 if depth==4{return}
 for jar in v["jars"].as_array().into_iter().flatten(){
  if *count==0||*bytes==0{break}
  let Some(name)=jar["file"].as_str()else{continue};
  if name.len()>512||!name.ends_with(".jar"){continue}
  let Ok(mut f)=z.by_name(name)else{continue};let size=f.size();
  if size==0||size>16*1024*1024||size>*bytes{continue}
  *count-=1;*bytes-=size;
  let mut data=Vec::new();
  if f.by_ref().take(size+1).read_to_end(&mut data).is_err()||data.len() as u64!=size{continue}
  if let Ok(mut nested)=zip::ZipArchive::new(std::io::Cursor::new(data)){nested_fabric_ids(&mut nested,depth+1,bytes,count,provided);}
 }
}

pub fn dependency_report(dir:&Path,mc:&str,loader:&str)->R<String>{
 let raw=scan(dir)?;
 let rows=raw.iter().map(|m|for_loader(m,loader)).collect::<Vec<_>>();
 let mut provided:BTreeSet<String>=rows.iter().filter(|m|m.enabled&&m.error.is_none()&&supports(m,loader)).flat_map(|m|m.ids.iter().cloned()).collect();

 for builtin in ["minecraft","java"]{provided.insert(builtin.into());}
 // Only the selected loader is provided by the runtime. Quilt supports Fabric loader metadata.
 for builtin in match loader {"fabric"=>&["fabricloader"][..],"quilt"=>&["quilt_loader","fabricloader"][..],"forge"=>&["forge"][..],"neoforge"=>&["neoforge"][..],_=>&[][..]}{provided.insert((*builtin).into());}
 let mut missing=rows.iter().filter(|m|m.enabled&&m.error.is_none()&&supports(m,loader))
  .flat_map(|m|m.required.difference(&provided)).cloned().collect::<BTreeSet<_>>();
 if !missing.is_empty()&&matches!(loader,"fabric"|"quilt"){let mut bytes=128*1024*1024u64;let mut count=512usize;for m in rows.iter().filter(|m|m.enabled&&m.error.is_none()&&supports(m,loader)){if let Ok(f)=fs::File::open(&m.path){if let Ok(mut z)=zip::ZipArchive::new(std::io::BufReader::with_capacity(65536,f)){let before=provided.len();nested_fabric_ids(&mut z,0,&mut bytes,&mut count,&mut provided);if provided.len()!=before{missing.retain(|id|!provided.contains(id));}if missing.is_empty()||count==0||bytes==0{break}}}}}
 let mut findings=preflight_rows(&raw,mc,loader);
 if loader=="vanilla"&&rows.iter().any(|m|m.enabled&&!managed_component(m)){findings.push("Vanilla nie ładuje zwykłych modów JAR. Wybierz właściwy loader.".into());}
 for m in rows.iter().filter(|m|m.enabled&&m.error.is_none()&&supports(m,loader)){
  for id in m.required.difference(&provided){let disabled=rows.iter().find(|r|!r.enabled&&r.ids.contains(id));findings.push(if let Some(d)=disabled{format!("Plik: {} | Możliwa brakująca zależność: {id}. Znaleziono wyłączony plik {}. Sprawdź zgodność przed jego włączeniem.",m.name,d.name)}else{format!("Plik: {} | Możliwa brakująca zależność: {id}. Sprawdź wymagania autora i zainstaluj zgodną wersję; zależność może być wbudowana.",m.name)});}
 }

 if findings.is_empty(){Ok("Nie wykryto znanych konfliktów ani brakujących zależności najwyższego poziomu. Nie gwarantuje to zgodności wszystkich modów.".into())}
 else{findings.truncate(100);Ok(findings.join("\n"))}
}

#[cfg(test)]mod fps_library_tests{use super::*;#[test]fn managed_pack_hidden_from_library(){let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();for (name,id) in [("sodium.jar","sodium"),("venbu-fps-dependency.jar","dependency"),("core.jar","venbu_core"),("personal.jar","personal")]{let mut z=zip::ZipWriter::new(fs::File::create(mods.join(name)).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":id,"depends":{"minecraft":"1.21.4"}})).unwrap()).unwrap();z.finish().unwrap();}let rows=std::sync::Arc::new(scan(d.path()).unwrap());let view=LibraryView::scoped(rows.clone(),d.path(),"",0,Some("1.21.4"),"1.21.4");assert_eq!(rows.len(),4);assert_eq!(view.on,1);assert_eq!(view.visible.len(),1);assert_eq!(rows[view.visible[0]].name,"personal.jar");assert_eq!(view.groups.iter().find(|(v,_)|v=="1.21.4").unwrap().1,1);}}

#[cfg(test)]mod selected_version_tests{
 use super::*;
 #[test]fn no_other_version_even_with_shared_instance_and_cached_groups(){
  let d=tempfile::tempdir().unwrap();let game=d.path();
  for (p,id,rule) in [("mods/1.21.4/a.jar","a","1.21.4"),("mods/1.21.3/b.jar","b","1.21.3"),("mods/c.jar","c",">=1.21.3 <1.21.5"),("mods/d.jar","d","unknown"),("mods/1.21.3/wide.jar","wide","*"),("mods/e.jar.disabled","e","1.21.4"),("mods/1.21.4/incompatible.jar","wrong","1.21.3"),("mods/sodium.jar","sodium","1.21.4")]{
   let path=game.join(p);fs::create_dir_all(path.parent().unwrap()).unwrap();let mut z=zip::ZipWriter::new(fs::File::create(path).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":id,"depends":{"minecraft":rule}})).unwrap()).unwrap();z.finish().unwrap();
  }
  let rows=std::sync::Arc::new(scan_all(game).unwrap());
  let all=LibraryView::scoped(rows.clone(),game,"",0,None,"1.21.4");
  let a=LibraryView::current_only(rows.clone(),game,"",0,"1.21.4",Some(all.groups.clone()));
  assert_eq!(a.groups.as_ref(),&vec![("1.21.4".into(),3)]);
  let ids=|v:&LibraryView|v.visible.iter().flat_map(|i|rows[*i].ids.iter().cloned()).collect::<BTreeSet<_>>();
  assert_eq!(ids(&a),["a","c","e"].into_iter().map(str::to_owned).collect());
  assert_eq!((a.on,a.off),(1,1));
  assert!(!a.matches_scoped(&rows,game,"",0,Some("1.21.3"),"1.21.3"));
  let b=LibraryView::current_only(rows.clone(),game,"",0,"1.21.3",Some(a.groups.clone()));
  assert_eq!(b.groups.as_ref(),&vec![("1.21.3".into(),3)]);
  assert_eq!(ids(&b),["b","c","wide"].into_iter().map(str::to_owned).collect());
  let disabled=LibraryView::current_only(rows.clone(),game,"",2,"1.21.4",Some(a.groups.clone()));
  assert_eq!(ids(&disabled),["e"].into_iter().map(str::to_owned).collect());
  let empty=LibraryView::current_only(rows.clone(),game,"",0,"1.20.6",None);assert!(empty.visible.is_empty());assert_eq!(empty.groups.as_ref(),&vec![("1.20.6".into(),0)]);
  assert_eq!(scan_all(game).unwrap().len(),8);
 }
}

#[cfg(test)]mod live_library_regression_tests{
 use super::*;
 fn jar(p:&Path,id:&str,rule:&str){fs::create_dir_all(p.parent().unwrap()).unwrap();let mut z=zip::ZipWriter::new(fs::File::create(p).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":id,"depends":{"minecraft":rule}})).unwrap()).unwrap();z.finish().unwrap();}
 #[test]fn hundreds_of_archived_copies_never_inflate_pages(){
  let d=tempfile::tempdir().unwrap();let p=d.path();
  jar(&p.join("mods/a.jar"),"a","1.21.4");
  jar(&p.join("mods/a-copy.jar.disabled"),"a","1.21.4");
  jar(&p.join("mods/1.21.4/a-copy.jar"),"a","*");
  jar(&p.join("mods/1.21.4/b.jar"),"b","*");
  jar(&p.join("mods/1.21.3/wrong.jar"),"wrong","*");
  jar(&p.join("mods/off.jar.disabled"),"off","1.21.4");
  for n in 0..420{jar(&p.join(format!("venbu-mod-sets-{n}/1.21.4/copy.jar")), &format!("archive_{n}"),"*");}
  jar(&p.join("venbu-imported-mod-sets/1.21.4/imported-copy.jar"),"archive_import","*");
  let all=std::sync::Arc::new(scan_all(p).unwrap());assert_eq!(all.len(),427);
  let live=std::sync::Arc::new(scan_live_cached(p,&all).unwrap());assert_eq!(live.len(),6);
  for rows in [all.clone(),live.clone()]{
   let v=LibraryView::current_only(rows.clone(),p,"",0,"1.21.4",None);
   assert_eq!(v.visible.len(),3);assert_eq!((v.on,v.off),(1,1));assert_eq!(v.groups[0].1,3);
   let v=LibraryView::current_only(rows.clone(),p,"",3,"1.21.4",None);assert_eq!(v.visible.len(),1);assert!(rows[v.visible[0]].ids.contains("b"));
   let v=LibraryView::current_only(rows.clone(),p,"",2,"1.21.4",None);assert_eq!(v.visible.len(),1);assert!(rows[v.visible[0]].ids.contains("off"));
   let v=LibraryView::current_only(rows.clone(),p,"",0,"1.21.3",None);assert_eq!(v.visible.len(),1);assert!(rows[v.visible[0]].ids.contains("wrong"));
  }
  assert_eq!(scan_all(p).unwrap().len(),427);
 }
}

#[cfg(test)]mod active_duplicate_tests{use super::*;#[test]fn active_duplicates_remain_visible_for_repair(){let d=tempfile::tempdir().unwrap();for name in ["a.jar","b.jar"]{let path=d.path().join("mods").join(name);fs::create_dir_all(path.parent().unwrap()).unwrap();let mut z=zip::ZipWriter::new(fs::File::create(path).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(br#"{"id":"same","depends":{"minecraft":"1.21.4"}}"#).unwrap();z.finish().unwrap();}let rows=std::sync::Arc::new(scan_live_cached(d.path(),&[]).unwrap());let view=LibraryView::current_only(rows,d.path(),"",0,"1.21.4",None);assert_eq!(view.on,2);assert_eq!(view.visible.len(),2);}}

#[cfg(test)]mod foreign_launcher_tests{
 use super::*;
 fn jar(p:&Path,id:&str){let mut z=zip::ZipWriter::new(fs::File::create(p).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":id,"version":"1"})).unwrap()).unwrap();z.finish().unwrap();}
 #[test]fn disable_exact_id_preserve_bytes_and_skip_bulk_enable(){
  let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();let foreign=mods.join("custom.jar");jar(&foreign,"ogulniega-mod");jar(&mods.join("ogulniega-unrelated.jar"),"unrelated");let bytes=fs::read(&foreign).unwrap();
  assert_eq!(disable_foreign_launcher(d.path()).unwrap(),vec!["custom.jar".to_owned()]);assert_eq!(fs::read(mods.join("custom.jar.disabled")).unwrap(),bytes);assert!(mods.join("ogulniega-unrelated.jar").exists());assert!(disable_foreign_launcher(d.path()).unwrap().is_empty());enable_compatible(d.path(),"fabric").unwrap();assert!(!foreign.exists());
 }
}

#[cfg(test)]mod fast_scan_tests{
 use super::*;
 fn jar(path:&Path,id:&str){let mut z=zip::ZipWriter::new(fs::File::create(path).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":id,"version":"1"})).unwrap()).unwrap();z.finish().unwrap();}
 #[test]fn case_insensitive_extensions(){assert_eq!(disabled_base("żółć.JaR.OFF"),Some("żółć.JaR"));assert_eq!(disabled_base("x.jar.disabled.txt"),None);assert!(!active_name("🟢"));}
 #[test]fn play_scan_preserves_active_errors_and_excludes_disabled(){
  let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");
  assert!(scan_active_root(d.path()).unwrap().is_empty());
  fs::create_dir_all(mods.join("archive")).unwrap();
  jar(&mods.join("a.JAR"),"alpha");jar(&mods.join("archive/old.jar"),"old");
  jar(&mods.join("off.jar.disabled"),"off");
  fs::write(mods.join("broken.jar"),b"bad").unwrap();
  let active=scan_active_root(d.path()).unwrap();
  let all=scan(d.path()).unwrap();
  assert_eq!(all.len(),3);assert_eq!(active.len(),2);
  assert!(active.iter().any(|m|m.ids.contains("alpha")));
  assert!(active.iter().any(|m|m.error.is_some()));
  assert_eq!(preflight_rows(&active,"1.21.4","fabric"),preflight_rows(&all,"1.21.4","fabric"));
 }
 #[test]fn cached_scan_detects_changed_removed_and_added_jars(){
  let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();jar(&mods.join("a.jar"),"a");jar(&mods.join("b.jar"),"b");
  let previous=scan(d.path()).unwrap();
  fs::remove_file(mods.join("b.jar")).unwrap();jar(&mods.join("a.jar"),"a_longer_replacement_id");jar(&mods.join("c.jar"),"c");
  let fresh=scan_root_cached(d.path(),&previous).unwrap();
  let ids=fresh.iter().flat_map(|m|m.ids.iter().cloned()).collect::<BTreeSet<_>>();
  assert_eq!(ids,["a_longer_replacement_id","c"].into_iter().map(str::to_owned).collect());
 }
}

// Repair only objectively incompatible ordinary mods and known foreign integrations.
// No automatic guess for duplicate IDs, missing dependencies or unknown metadata.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct RepairTarget{pub path:PathBuf,pub name:String,pub reason:&'static str,digest:[u8;32]}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct RepairPlan{pub dir:PathBuf,pub mc:String,pub loader:String,pub targets:Vec<RepairTarget>}
fn repair_digest(path:&Path)->R<[u8;32]>{
 use sha2::{Digest,Sha256};
 let meta=plain(path)?;if !meta.is_file()||meta.len()>256*1024*1024{return Err("Invalid or oversized repair target".into())}
 let mut file=fs::File::open(path)?;let mut hasher=Sha256::new();let mut buf=[0u8;65536];let mut remaining=meta.len();
 while remaining>0{let n=file.read(&mut buf[..remaining.min(65536) as usize])?;if n==0{return Err("Repair target changed while reading".into())}hasher.update(&buf[..n]);remaining-=n as u64;}
 if file.read(&mut buf[..1])?!=0||file_stamp(&meta)!=file_stamp(&plain(path)?){return Err("Repair target changed while reading".into())}
 Ok(hasher.finalize().into())
}
pub fn repair_plan(dir:&Path,mc:&str,loader:&str)->R<RepairPlan>{
 let rows=scan(dir)?;let mut targets=Vec::new();
 for raw in rows.iter().filter(|m|m.enabled&&!managed_component(m)){
  if raw.name.to_ascii_lowercase().starts_with("venbu-core-"){continue}
  let m=for_loader(raw,loader);
  let reason=if foreign_launcher(raw){Some("integracja innego launchera")}else if m.error.is_some(){None}else if loader!="vanilla"&&!m.loaders.is_empty()&&!supports(&m,loader){Some("niezgodny modloader")}else if !m.mc_rules.is_empty()&&m.mc_rules.iter().all(|r|hard_version_rule(r,loader))&&version_compatibility(&m,mc)==Some(false){Some("niezgodna wersja Minecraft")}else{None};
  if let Some(reason)=reason{targets.push(RepairTarget{path:raw.path.clone(),name:raw.name.clone(),reason,digest:repair_digest(&raw.path)?});}
 }
 Ok(RepairPlan{dir:dir.to_owned(),mc:mc.to_owned(),loader:loader.to_owned(),targets})
}
pub fn apply_repair(plan:&RepairPlan)->R<String>{
 let dir=&plan.dir;
 crate::guardian::ensure_game_stopped(dir)?;
 if !crate::mod_sets::owned_instance(dir,&crate::base()){return Err("Automatyczna naprawa jest dostępna tylko dla instancji należących do Venbu. Użyj szczegółów diagnostyki dla zewnętrznego folderu.".into())}
 if &repair_plan(dir,&plan.mc,&plan.loader)?!=plan{return Err("Plan naprawy jest nieaktualny. Wykonaj ponowną analizę.".into())}
 let mut report=Vec::new();
 if !plan.targets.is_empty(){let p=crate::instances::backup(dir,&crate::base().join("backups"))?;report.push(format!("Kopia przed naprawą: {}",p.display()));}
 crate::guardian::ensure_game_stopped(dir)?;
 if &repair_plan(dir,&plan.mc,&plan.loader)?!=plan{return Err("Folder modów zmienił się po utworzeniu kopii. Wykonaj ponowną analizę.".into())}
 let mut changed=Vec::new();
 for target in &plan.targets{
  let result=(||->R<PathBuf>{if repair_digest(&target.path)?!=target.digest{return Err("Plik zmienił się po zatwierdzeniu planu".into())}Ok(crate::instances::toggle_mod(dir,&target.path)?)})();
  match result{
   Ok(path)=>{changed.push(path);report.push(format!("Wyłączono {}: {}",target.name,target.reason));},
   Err(e)=>{let mut failures=0;for path in changed.iter().rev(){if crate::instances::toggle_mod(dir,path).is_err(){failures+=1;}}
    return Err(format!("Smart Repair stopped: {e}; rollback failures: {failures}. {}",report.first().map(String::as_str).unwrap_or("")).into());}
  }
 }
 if report.is_empty(){report.push("Nie wykryto jednoznacznych konfliktów możliwych do automatycznej naprawy.".into());}
 report.push(dependency_report(dir,&plan.mc,&plan.loader).unwrap_or_else(|e|format!("Ponowna diagnostyka: {e}")));
 Ok(report.join("\n"))
}
pub fn smart_repair(dir:&Path,mc:&str,loader:&str)->R<String>{apply_repair(&repair_plan(dir,mc,loader)?)}

#[cfg(test)]mod repair_plan_tests{use super::*;
 fn jar(path:&Path,id:&str,mc:&str){let mut z=zip::ZipWriter::new(fs::File::create(path).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(&serde_json::to_vec(&serde_json::json!({"id":id,"depends":{"minecraft":mc}})).unwrap()).unwrap();z.finish().unwrap();}
 #[test]fn preview_is_read_only_and_excludes_managed_unknown_and_compatible(){let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();for (n,id,mc) in [("wrong.jar","wrong",">=1.21.1 <1.21.4"),("good.jar","good","1.21.4"),("sodium.jar","sodium","1.21.3"),("foreign.jar","ogulniega-mod","1.21.4"),("unknown.jar","unknown","unknown")]{jar(&mods.join(n),id,mc);}fs::write(mods.join("broken.jar"),b"broken").unwrap();let before=fs::read(mods.join("wrong.jar")).unwrap();let p=repair_plan(d.path(),"1.21.4","fabric").unwrap();assert_eq!(p.targets.iter().map(|t|t.name.as_str()).collect::<Vec<_>>(),vec!["foreign.jar","wrong.jar"]);assert_eq!(fs::read(mods.join("wrong.jar")).unwrap(),before);assert!(!mods.join("wrong.jar.disabled").exists());jar(&mods.join("wrong.jar"),"changed","1.21.3");assert_ne!(p,repair_plan(d.path(),"1.21.4","fabric").unwrap());}
}

#[cfg(test)]mod resolver_loader_tests{use super::*;#[test]fn foreign_loader_is_not_implicitly_provided(){let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();let mut z=zip::ZipWriter::new(fs::File::create(mods.join("test.jar")).unwrap());z.start_file("fabric.mod.json",zip::write::SimpleFileOptions::default()).unwrap();z.write_all(br#"{"id":"test","version":"1","depends":{"forge":"*","fabricloader":"*"}}"#).unwrap();z.finish().unwrap();let report=dependency_report(d.path(),"1.21.4","fabric").unwrap();assert!(report.contains("zależność: forge"));assert!(!report.contains("zależność: fabricloader"));}}

// Explicit, reversible diagnostic operation for owned instances only.
pub fn disable_ordinary_for_diagnostics(dir:&Path)->R<String>{
 crate::guardian::ensure_game_stopped(dir)?;
 if !crate::mod_sets::owned_instance(dir,&crate::base()){return Err("Safe Mode is limited to Venbu-owned instances.".into())}
 let rows=scan(dir)?;
 let targets=rows.iter().filter(|m|m.enabled&&!managed_component(m)).collect::<Vec<_>>();
 if targets.is_empty(){return Ok("No ordinary active mods to disable.".into())}
 let backup=crate::instances::backup(dir,&crate::base().join("backups"))?;
 let mut changed=Vec::new();
 for m in targets{match crate::instances::toggle_mod(dir,&m.path){
  Ok(path)=>changed.push(path),
  Err(e)=>{let mut failures=0;for p in changed.iter().rev(){if crate::instances::toggle_mod(dir,p).is_err(){failures+=1;}}
   return Err(format!("Safe Mode stopped: {e}. Rollback failures: {failures}. Backup: {}",backup.display()).into());}
 }}
 Ok(format!("Disabled {} ordinary mods for diagnostics. Core/FPS Pack are still managed. Re-enable mods from the Mods tab or restore the snapshot. Backup: {}",changed.len(),backup.display()))
}

#[cfg(test)]mod final_compatibility_tests{use super::*;#[test]fn only_unambiguous_fabric_ranges_are_blocking(){assert!(hard_version_rule(">=1.21.1 <1.21.4","fabric"));assert!(!hard_version_rule(">=1.21.1 <1.21.4","forge"));assert!(!hard_version_rule("~1.21.1","fabric"));assert!(!hard_version_rule(">=1.21.1 || 1.21.4","fabric"));assert_eq!(version_rule(">=1.21.1 <1.21.4","1.21.4"),Some(false));}}

#[cfg(test)]mod final_mod_search_tests{use super::*;#[test]fn searches_across_filename_and_id(){let root=Path::new("mods");let m=ModFile{path:root.join("Fabric-Example.jar"),name:"Fabric-Example.jar".into(),enabled:true,ids:BTreeSet::from(["example_id".into()]),loaders:BTreeSet::new(),mc_rules:vec![],required:BTreeSet::new(),error:None,by_loader:BTreeMap::new(),loader_errors:BTreeMap::new(),stamp:None};assert!(mod_query_matches(&m,root,"fabric example_id"));assert!(!mod_query_matches(&m,root,"fabric absent"));assert!(mod_query_matches(&m,root,""));}}

#[cfg(test)]mod unreadable_runtime_tests{use super::*;
 #[test]fn broken_active_jar_is_visible_and_can_be_disabled_without_deleting_it(){let d=tempfile::tempdir().unwrap();let dir=d.path();let mods=dir.join("mods");fs::create_dir(&mods).unwrap();let p=mods.join("problematic-long-mod-name.jar");fs::write(&p,b"not a zip").unwrap();let rows=std::sync::Arc::new(scan(dir).unwrap());let report=unverified_active(&rows);assert_eq!(report.len(),1);assert!(report[0].contains("problematic-long-mod-name.jar"));assert!(report[0].contains(rows[0].error.as_ref().unwrap().as_str()));let v=LibraryView::current_only(rows,dir,"",0,"1.21.4",None);assert_eq!(v.visible.len(),1);assert_eq!(v.on,1);let off=crate::instances::toggle_mod(dir,&p).unwrap();assert_eq!(fs::read(off).unwrap(),b"not a zip");assert!(!p.exists());assert!(unverified_active(&scan(dir).unwrap()).is_empty());}
}

#[cfg(test)]mod loader_metadata_regressions{use super::*;
 fn jar(path:&Path,entries:&[(&str,&[u8])]){let mut z=zip::ZipWriter::new(fs::File::create(path).unwrap());for (name,bytes) in entries{z.start_file(*name,zip::write::SimpleFileOptions::default()).unwrap();z.write_all(bytes).unwrap();}z.finish().unwrap();}
 #[test]fn valid_fabric_ignores_invalid_foreign_toml(){let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();jar(&mods.join("multi.jar"),&[("fabric.mod.json",br#"{"id":"multi","depends":{"minecraft":"1.21.4"}}"#),("META-INF/mods.toml",b"[[dependencies.${mod_id}]]")]);let rows=scan(d.path()).unwrap();assert!(rows[0].error.is_none());assert!(unverified_active_for(&rows,"fabric").is_empty());assert!(preflight_rows(&rows,"1.21.4","fabric").is_empty());assert!(!unverified_active_for(&rows,"forge").is_empty());assert!(!preflight_rows(&rows,"1.21.4","forge").is_empty());assert!(!preflight_rows(&rows,"1.21.3","fabric").is_empty());}
 #[test]fn foreign_dependencies_do_not_leak_into_fabric(){let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();jar(&mods.join("multi.jar"),&[("fabric.mod.json",br#"{"id":"multi","depends":{"minecraft":"1.21.4"}}"#),("META-INF/neoforge.mods.toml",b"[[mods]]\nmodId='multi'\n[[dependencies.multi]]\nmodId='neoforge'\ntype='required'\n")]);assert!(!dependency_report(d.path(),"1.21.4","fabric").unwrap().contains("zależność: neoforge"));assert!(dependency_report(d.path(),"1.21.4","neoforge").unwrap().contains("Nie wykryto"));}
 #[test]fn malformed_selected_fabric_still_blocks(){let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();jar(&mods.join("multi.jar"),&[("fabric.mod.json",b"{broken"),("META-INF/mods.toml",b"[[mods]]\nmodId='multi'\n")]);let rows=scan(d.path()).unwrap();assert!(!unverified_active_for(&rows,"fabric").is_empty());assert!(unverified_active_for(&rows,"forge").is_empty());}
 #[test]fn declared_nested_ids_satisfy_advisory_dependencies(){let d=tempfile::tempdir().unwrap();let mods=d.path().join("mods");fs::create_dir(&mods).unwrap();let nested=d.path().join("nested.jar");jar(&nested,&[("fabric.mod.json",br#"{"id":"fabric-key-binding-api-v1","version":"1"}"#)]);let bytes=fs::read(nested).unwrap();jar(&mods.join("api.jar"),&[("fabric.mod.json",br#"{"id":"api","jars":[{"file":"META-INF/jars/nested.jar"}]}"#),("META-INF/jars/nested.jar",&bytes)]);jar(&mods.join("consumer.jar"),&[("fabric.mod.json",br#"{"id":"consumer","depends":{"fabric-key-binding-api-v1":"*"}}"#)]);assert!(!dependency_report(d.path(),"1.21.4","fabric").unwrap().contains("zależność: fabric-key-binding-api-v1"));}
}

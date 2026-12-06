use std::{fs,io::{Read,Cursor},path::{Path,PathBuf}};
type R<T>=Result<T,Box<dyn std::error::Error>>;
const TARGETS:&[&str]=crate::performance::CORE_TARGETS;
fn check_jar(input:impl Read+std::io::Seek,version:&str)->R<()>{
 let mut z=zip::ZipArchive::new(input)?;
 let meta:serde_json::Value={let f=z.by_name("fabric.mod.json")?;serde_json::from_reader(f.take(1024*1024))?};
 if meta["id"]!="venbu_core"||meta["version"]!="1.5.8"||meta["depends"]["minecraft"]!=version{return Err("Invalid Core metadata".into())}
 let config:serde_json::Value=serde_json::from_reader(z.by_name("venbu.mixins.json")?.take(65536))?;
 if config["package"]!="pl.venbu.core.mixin"||config["plugin"]!="pl.venbu.core.CoreMixinPlugin"{return Err("Invalid Core mixin package isolation".into())}
 let list=config["client"].as_array().ok_or("Missing Core mixin list")?;
 let mixins=["CrashReportMixin","ModManagerMixin","RenderMixin","DebugHudMixin","ChunkUploadMixin","WorldRenderScopeMixin","SpriteLookupMixin","ParticleSpriteMixin"];
 if list.len()!=mixins.len()||!mixins.iter().all(|c|list.iter().any(|v|v.as_str()==Some(*c))){return Err("Invalid Core mixin list".into())}
 let prefix="pl/venbu/core/mixin/";
 for index in 0..z.len(){let file=z.by_index(index)?;let name=file.name()?;
  if !name.starts_with(prefix)||!name.ends_with(".class"){continue}
  let class=name.strip_prefix(prefix).and_then(|n|n.strip_suffix(".class")).ok_or("Invalid Core mixin name")?;
  if !mixins.contains(&class){return Err("Ordinary or unexpected class inside Mixin package".into())}
 }
 for class in mixins{let name=format!("pl/venbu/core/mixin/{class}.class");let mut f=z.by_name(&name)?;let mut magic=[0u8;4];f.read_exact(&mut magic)?;if magic!=[0xca,0xfe,0xba,0xbe]{return Err("Invalid Core mixin class".into())}}
 for class in ["AdaptivePolicy","FrameController","AdaptiveGuard","ModulePolicy","MetricsReporter","ChunkUploadBudget","CoreMixinPlugin","PerformanceCoordinator","WorkBudget","VramMonitor","LastLookup","OcclusionManager","ModManagerRuntime","VenbuModManagerScreen","PendingMods"]{
  let name=format!("pl/venbu/core/{class}.class");let mut f=z.by_name(&name)?;let mut magic=[0u8;4];f.read_exact(&mut magic)?;if magic!=[0xca,0xfe,0xba,0xbe]{return Err("Invalid Core helper class".into())}
 }
 for class in ["HudRuntime","VenbuHud","HudEditorScreen","HudSettings","HudLayout","mixin/HudMixin","mixin/CpsMixin"]{
  let path=format!("pl/venbu/core/{class}.class");
  if z.by_name(&path).is_ok(){return Err("Removed Venbu HUD class present".into())}
 }
 Ok(())
}
pub fn run()->R<()>{
 let exe=std::env::current_exe()?;
 check_jar(Cursor::new(include_bytes!("../core/build/libs/venbu-core-1.5.8.jar")),"1.21.4")?;
 let core=crate::updater::core_directory(&exe)?;
 if core.exists(){for v in TARGETS{check_jar(fs::File::open(core.join(format!("venbu-core-{v}.jar")))?,v)?;}}
 let mut agent=zip::ZipArchive::new(Cursor::new(include_bytes!("../core/build/libs/venbu-universal-agent.jar")))?;
 {let mut manifest=String::new();agent.by_name("META-INF/MANIFEST.MF")?.take(8192).read_to_string(&mut manifest)?;if !manifest.contains("Premain-Class: pl.venbu.universal.UniversalAgent"){return Err("Missing universal agent manifest".into())}}
 {let mut f=agent.by_name("pl/venbu/universal/UniversalAgent.class")?;let mut header=[0u8;8];f.read_exact(&mut header)?;if header[..4]!=[0xca,0xfe,0xba,0xbe]||u16::from_be_bytes([header[6],header[7]])!=52{return Err("Universal Core must target Java 8".into())}}
 let data=serde_json::to_vec(&crate::Config::default())?;let _:crate::Config=serde_json::from_slice(&data)?;
 if data.len()>2*1024*1024{return Err("Default settings too large".into())}
 Ok(())
}
pub fn export_notices(base:&Path)->R<PathBuf>{
 let root=base.join("licenses");fs::create_dir_all(&root)?;
 fs::write(root.join("LICENSE.txt"),include_str!("../../../LICENSE"))?;
 fs::write(root.join("THIRD_PARTY_NOTICES.md"),include_str!("../../../THIRD_PARTY_NOTICES.md"))?;
 fs::write(root.join("RESOLVED_RUST_NOTICES.txt"),include_str!("resolved_notices.txt"))?;
 Ok(root)
}

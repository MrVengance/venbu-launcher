package pl.venbu.core;
import java.util.List;
import java.util.Set;
import net.fabricmc.loader.api.FabricLoader;
import org.objectweb.asm.tree.ClassNode;
import org.spongepowered.asm.mixin.extensibility.IMixinConfigPlugin;
import org.spongepowered.asm.mixin.extensibility.IMixinInfo;

/** Skip optional transformations entirely when their feature is disabled. */
public final class CoreMixinPlugin implements IMixinConfigPlugin {
 private final boolean safe=Boolean.getBoolean("venbu.safeMode");
 private final boolean adaptive=Boolean.getBoolean("venbu.adaptive");
 private final boolean metrics=Boolean.getBoolean("venbu.metrics");
 private OcclusionManager cached;
 private static volatile boolean firstFrame;
 public static void rendered(){firstFrame=true;}
 public void onLoad(String mixinPackage){
  if(safe||!metrics||!Boolean.getBoolean("venbu.launcher"))return;
  try{
   Thread main=Thread.currentThread();
   Thread probe=new Thread(()->sampleStartup(main),"Venbu startup samples");
   probe.setDaemon(true);probe.setPriority(Thread.MIN_PRIORITY);probe.start();
  }catch(RuntimeException ignored){}
 }
 private static void sampleStartup(Thread main){
  try{
   var hits=new java.util.HashMap<String,Integer>();
   int samples=0;
   for(int i=0;i<300&&!firstFrame&&main.isAlive();i++){
    Thread.sleep(100);
    if(firstFrame)break;
    samples++;
    for(StackTraceElement frame:main.getStackTrace()){
     String n=frame.getClassName();
     if(n.startsWith("java.")||n.startsWith("jdk.")||n.startsWith("sun.")||n.startsWith("net.minecraft.")||
       n.startsWith("net.fabricmc.loader.")||n.startsWith("org.spongepowered.")||n.startsWith("org.objectweb.")||
       n.startsWith("pl.venbu.")||n.startsWith("com.mojang.")||n.startsWith("org.lwjgl."))continue;
     if(n.length()<240&&n.indexOf('/')<0&&n.indexOf('.')>0)hits.merge(n,1,Integer::sum);
     break;
    }
   }
   if(!firstFrame||samples<3)return;
   // Resolve classes only after startup. Do not initialize classes or log paths.
   var mods=FabricLoader.getInstance().getAllMods();
   var totals=new java.util.HashMap<String,Integer>();
   for(var e:hits.entrySet().stream().filter(e->e.getValue()>=2)
        .sorted(java.util.Map.Entry.<String,Integer>comparingByValue().reversed()).limit(12).toList()){
    String path=e.getKey().replace('.','/')+".class";
    String owner=null;
    for(var mod:mods){
     if(mod.findPath(path).isEmpty())continue;
     if(owner!=null){owner=null;break;}
     owner=mod.getMetadata().getId();
    }
    if(owner!=null&&owner.matches("[a-z][a-z0-9_-]{1,63}"))totals.merge(owner,e.getValue(),Integer::sum);
   }
   for(var e:totals.entrySet())System.out.println("VENBU_START_MOD "+e.getKey()+" "+e.getValue()+" "+samples);
  }catch(InterruptedException ex){Thread.currentThread().interrupt();}
   catch(RuntimeException|LinkageError ignored){}
 }
 public String getRefMapperConfig(){return null;}
 public boolean shouldApplyMixin(String target,String mixin){
  if(safe)return false;
  if(mixin.endsWith(".CrashReportMixin")||mixin.endsWith(".ModManagerMixin"))return true;

  if(mixin.endsWith(".RenderMixin"))return adaptive||metrics;
  if(!adaptive)return false;
  if(cached==null)cached=new OcclusionManager(FabricLoader.getInstance()::isModLoaded);
  var policy=cached;
  if(mixin.endsWith(".SpriteLookupMixin"))return adaptive&&policy.allowAtlasCache();
  if(mixin.endsWith(".ParticleSpriteMixin"))return adaptive&&policy.allowParticleCache();
  if(mixin.endsWith(".DebugHudMixin"))return adaptive&&Boolean.getBoolean("venbu.experimentalHudCache");
  if(mixin.endsWith(".ChunkUploadMixin")||mixin.endsWith(".WorldRenderScopeMixin")){
   return adaptive&&Boolean.getBoolean("venbu.smartChunks")&&(Integer.getInteger("venbu.modules",15)&4)!=0
    &&policy.allowChunkHooks();
  }
  return false;
 }
 public void acceptTargets(Set<String> mine,Set<String> others){}
 public List<String> getMixins(){return null;}
 public void preApply(String target,ClassNode node,String mixin,IMixinInfo info){}
 public void postApply(String target,ClassNode node,String mixin,IMixinInfo info){}
}

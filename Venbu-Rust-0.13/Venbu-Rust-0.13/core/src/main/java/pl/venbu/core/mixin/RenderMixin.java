package pl.venbu.core.mixin;
import pl.venbu.core.*;
import net.minecraft.client.MinecraftClient;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.particle.ParticlesMode;
import net.minecraft.client.render.ChunkBuilderMode;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(MinecraftClient.class)
public abstract class RenderMixin {
 @Unique private final SessionCap venbu$cap=new SessionCap();
 @Unique private long venbu$lastBackground;
 @Unique private boolean venbu$startupComplete;
 @Unique private final boolean venbu$metrics=Boolean.getBoolean("venbu.metrics");
 @Unique private final boolean venbu$adaptive=Boolean.getBoolean("venbu.adaptive");
 @Unique private final boolean venbu$profile=venbu$metrics&&Boolean.getBoolean("venbu.profileRender");
 @Unique private final OcclusionManager venbu$occlusion=new OcclusionManager(FabricLoader.getInstance()::isModLoaded);
 @Unique private final boolean venbu$alternateRenderer=venbu$occlusion.alternateRenderer();
 @Unique private final int venbu$allowed=venbu$occlusion.allowedModules(Integer.getInteger("venbu.modules",ModulePolicy.ALL));
 @Unique private final ModulePolicy venbu$policy=new ModulePolicy(venbu$allowed,Integer.getInteger("venbu.preferred",0));
 @Unique private final PerformanceCoordinator venbu$coordinator=new PerformanceCoordinator();
 @Unique private final FrameController venbu$controller=new FrameController(venbu$metrics);
 @Unique private final OptionOverride<ParticlesMode> venbu$particles=new OptionOverride<>();
 @Unique private final OptionOverride<Boolean> venbu$shadows=new OptionOverride<>();
 @Unique private final OptionOverride<Double> venbu$entities=new OptionOverride<>();
 @Unique private final OptionOverride<ChunkBuilderMode> venbu$chunks=new OptionOverride<>();
 @Unique private MemoryMonitor venbu$memory;
 @Unique private MetricsReporter venbu$reporter;
 @Unique private VramMonitor venbu$vram;
 @Unique private final int venbu$target=Integer.getInteger("venbu.targetFps",0);
 @Unique private long venbu$lastOptions,venbu$targetPoll,venbu$baseline,venbu$seenWindow;
 @Unique private final boolean venbu$smartChunks=venbu$adaptive&&!venbu$alternateRenderer&&Boolean.getBoolean("venbu.smartChunks")&&(venbu$allowed&ModulePolicy.CHUNKS)!=0;
 @Unique private long venbu$renderStart,venbu$renderTotal,venbu$renderCount;
 @Unique private java.lang.management.ThreadMXBean venbu$threadCpu;
 @Unique private long venbu$lastCpu=-1;
 @Unique private final boolean venbu$gpuEnabled=venbu$metrics&&Boolean.getBoolean("venbu.gpuTiming");
 @Unique private GpuTimer venbu$gpu;
 @Unique private boolean venbu$timing,venbu$wasActive,venbu$chunkArmed,venbu$hadBudget;
 @Unique private java.lang.ref.WeakReference<Object> venbu$lastWorld=new java.lang.ref.WeakReference<>(null);
 @Unique private int venbu$effectiveTarget=120,venbu$lastMask=-1,venbu$actualMask;

 @Inject(method="getWindowTitle",at=@At("RETURN"),cancellable=true)
 private void venbu$brandWindow(CallbackInfoReturnable<String> cir){
  if(!Boolean.getBoolean("venbu.launcher"))return;
  String title=cir.getReturnValue();
  if(title!=null&&title.startsWith("Venbu Launcher | Minecraft"))return;
  String game=title!=null&&title.startsWith("Minecraft")?title:("Minecraft "+System.getProperty("venbu.gameVersion","")).trim();
  cir.setReturnValue("Venbu Launcher | "+game);
 }

 @Inject(method="render",at=@At("HEAD"))
 private void venbu$render(boolean tick,CallbackInfo ci){
  MinecraftClient mc=(MinecraftClient)(Object)this;
  if(!venbu$startupComplete){venbu$startupComplete=true;CoreMixinPlugin.rendered();}
  int venbu$backgroundFps=venbu$cap.limit();
  if(venbu$backgroundFps>=15 && venbu$backgroundFps<=60 && !mc.isWindowFocused() && (mc.world!=null || (mc.currentScreen!=null && mc.getOverlay()==null))){
   long now=System.nanoTime();
   long period=1_000_000_000L/venbu$backgroundFps;
   long elapsed=now-venbu$lastBackground;
   if(venbu$lastBackground!=0 && elapsed>=0 && elapsed<period)
    java.util.concurrent.locks.LockSupport.parkNanos(period-elapsed);
   venbu$lastBackground=System.nanoTime();
  }else venbu$lastBackground=0;
  if(!venbu$adaptive&&!venbu$metrics)return;
  boolean active=mc.world!=null&&mc.currentScreen==null&&mc.isWindowFocused();
  boolean worldChanged=venbu$lastWorld.get()!=mc.world;
  if(!active&&!worldChanged&&!venbu$wasActive&&(!venbu$adaptive||venbu$lastMask==0)&&(venbu$gpu==null||!venbu$gpu.needsIdlePoll()))return;
  long now=System.nanoTime();
  if(active&&venbu$metrics&&venbu$memory==null){venbu$memory=new MemoryMonitor();venbu$reporter=new MetricsReporter();venbu$threadCpu=java.lang.management.ManagementFactory.getThreadMXBean();venbu$vram=new VramMonitor();}
  if(active&&venbu$gpuEnabled&&venbu$gpu==null)venbu$gpu=new GpuTimer();
  if(worldChanged||active!=venbu$wasActive){
   if(venbu$gpu!=null)venbu$gpu.clearLatest();
   venbu$controller.reset();if(worldChanged)venbu$lastWorld=new java.lang.ref.WeakReference<>(mc.world);venbu$wasActive=active;
   venbu$seenWindow=0;venbu$policy.reset();venbu$coordinator.reset();if(venbu$smartChunks)ChunkUploadBudget.reset();venbu$targetPoll=0;venbu$baseline=now;
   venbu$renderTotal=venbu$renderCount=0;
   if(venbu$metrics&&active){venbu$memory.gcMillis();venbu$lastCpu=venbu$cpuTime();}
  }
  // In menus and unfocused windows, perform the transition cleanup once, not every frame.
  if(!active&&!worldChanged&&(!venbu$adaptive||venbu$lastMask==0)&&(venbu$gpu==null||!venbu$gpu.needsIdlePoll()))return;
  if(active&&(now-venbu$targetPoll>=1_000_000_000L||venbu$targetPoll==0)){
   venbu$targetPoll=now;venbu$effectiveTarget=AdaptivePolicy.effectiveTarget(venbu$target,mc.options.getMaxFps().getValue(),mc.getWindow().getRefreshRate(),mc.options.getEnableVsync().getValue());
  }
  long epoch=venbu$controller.resetEpoch();
  int level=venbu$controller.sample(now,active,venbu$effectiveTarget);
  // Reset even before the first completed window. A target change or suspend
  // must not mix CPU/GC/GPU measurements from the previous timing epoch.
  if(venbu$controller.resetEpoch()!=epoch){
   if(venbu$gpu!=null)venbu$gpu.clearLatest();
   venbu$seenWindow=0;venbu$policy.reset();venbu$coordinator.reset();if(venbu$smartChunks)ChunkUploadBudget.reset();venbu$baseline=now;
   venbu$renderTotal=venbu$renderCount=0;
   if(venbu$metrics&&active){venbu$memory.gcMillis();venbu$lastCpu=venbu$cpuTime();}
  }
  boolean fresh=venbu$controller.ready&&venbu$controller.completedWindows!=venbu$seenWindow;
  int measuredMask=venbu$actualMask,measuredTrial=venbu$policy.trial();
  if(fresh)venbu$seenWindow=venbu$controller.completedWindows;
  int mask=0;
  if(venbu$adaptive&&active&&venbu$controller.ready){
   mask=fresh?venbu$policy.update(level,measuredMask,venbu$controller.fps,venbu$controller.p95,venbu$controller.windowFrames==0?0:(double)venbu$controller.windowStutters/venbu$controller.windowFrames):venbu$policy.chosen();
  }
  if(venbu$adaptive&&(mask!=venbu$lastMask||(mask!=0&&now-venbu$lastOptions>=250_000_000L))){
   venbu$lastMask=mask;venbu$lastOptions=now;
   var particles=mc.options.getParticles();var particleValue=particles.getValue();
   venbu$particles.apply(particles,(mask&ModulePolicy.PARTICLES)!=0,particleValue==ParticlesMode.ALL?ParticlesMode.DECREASED:particleValue);
   venbu$shadows.apply(mc.options.getEntityShadows(),(mask&ModulePolicy.SHADOWS)!=0,false);
   var chunks=mc.options.getChunkBuilderMode();var chunkValue=chunks.getValue();
   venbu$chunks.apply(chunks,(mask&ModulePolicy.CHUNKS)!=0,chunkValue==ChunkBuilderMode.NEARBY?ChunkBuilderMode.PLAYER_AFFECTED:chunkValue);
   var entities=mc.options.getEntityDistanceScaling();
   venbu$entities.apply(entities,(mask&ModulePolicy.ENTITIES)!=0,AdaptivePolicy.entityScale(entities.getValue(),2));
   venbu$actualMask=(venbu$particles.engaged()?ModulePolicy.PARTICLES:0)|(venbu$shadows.engaged()?ModulePolicy.SHADOWS:0)|(venbu$chunks.engaged()?ModulePolicy.CHUNKS:0)|(venbu$entities.engaged()?ModulePolicy.ENTITIES:0);
  }
  if(active&&fresh&&venbu$metrics){
   long elapsed=(now-venbu$baseline)/1_000_000L;venbu$baseline=now;
   Runtime r=Runtime.getRuntime();long gc=venbu$memory.gcMillis();long used=r.totalMemory()-r.freeMemory(),max=r.maxMemory();
   double renderMs=venbu$renderCount==0?0:venbu$renderTotal/(1e6*venbu$renderCount);
   long cpu=venbu$cpuTime();double cpuBusy=cpu>=0&&venbu$lastCpu>=0&&cpu>=venbu$lastCpu&&elapsed>0?Math.min(100.0,(cpu-venbu$lastCpu)/(elapsed*10000.0)):-1;venbu$lastCpu=cpu;
   double gpuMs=venbu$gpu==null?-1:venbu$gpu.consume();
   venbu$vram.sample(now);
   double stutterRate=venbu$controller.windowFrames==0?0:(double)venbu$controller.windowStutters/venbu$controller.windowFrames;
   int bottleneck=venbu$coordinator.update(venbu$controller.fps,venbu$controller.p95,cpuBusy,gpuMs,stutterRate,gc,elapsed,used,max,venbu$effectiveTarget);
   venbu$policy.prioritize(venbu$coordinator.priorityMask(venbu$alternateRenderer));
   venbu$reporter.publish(new MetricsReporter.Sample(venbu$controller.fps,venbu$controller.p95,venbu$controller.low,venbu$controller.low01,used/1048576,gc,AdaptivePolicy.memoryPressure(used,max),AdaptivePolicy.pressureLevel(used,max,gc,elapsed),venbu$effectiveTarget,measuredMask==0?0:(measuredMask&(ModulePolicy.CHUNKS|ModulePolicy.ENTITIES))!=0?2:1,venbu$controller.windowFrames,venbu$controller.windowNanos,venbu$controller.retainedSamples,elapsed,measuredMask,venbu$policy.rejected(),measuredTrial,venbu$controller.windowStutters,venbu$controller.maxFrameMs,venbu$alternateRenderer,renderMs,venbu$policy.learned(),cpuBusy,gpuMs,bottleneck,venbu$vram.totalMiB(),venbu$vram.freeMiB(),venbu$occlusion.owners()));
   venbu$renderTotal=venbu$renderCount=0;
  }
  // Budgeting is part of the measured CHUNKS trial, not an independent
  // hidden throttle. Never constrain uploads on multiplayer or Sodium.
  if(venbu$smartChunks&&active&&(venbu$actualMask&ModulePolicy.CHUNKS)!=0&&mc.isInSingleplayer()){
   ChunkUploadBudget.arm(venbu$effectiveTarget,venbu$controller.p95,venbu$coordinator.kind()==PerformanceCoordinator.CPU);
   venbu$chunkArmed=true;venbu$hadBudget=true;
  }else if(venbu$hadBudget){ChunkUploadBudget.disarm();venbu$hadBudget=false;}
  if(venbu$gpu!=null)venbu$gpu.begin(active,now);
  venbu$timing=venbu$profile&&active;
  if(venbu$timing)venbu$renderStart=System.nanoTime();
 }
 @Unique private long venbu$cpuTime(){if(venbu$threadCpu==null||!venbu$threadCpu.isCurrentThreadCpuTimeSupported()||!venbu$threadCpu.isThreadCpuTimeEnabled())return -1;return venbu$threadCpu.getCurrentThreadCpuTime();}
 @Inject(method="render",at=@At("RETURN"))
 private void venbu$renderEnd(boolean tick,CallbackInfo ci){
  if(venbu$chunkArmed){ChunkUploadBudget.finishFrame();venbu$chunkArmed=false;}
  if(venbu$gpu!=null)venbu$gpu.end();
  if(venbu$timing){venbu$timing=false;long dt=System.nanoTime()-venbu$renderStart;if(dt>0&&dt<=2_000_000_000L){venbu$renderTotal+=dt;venbu$renderCount++;}}
 }
}

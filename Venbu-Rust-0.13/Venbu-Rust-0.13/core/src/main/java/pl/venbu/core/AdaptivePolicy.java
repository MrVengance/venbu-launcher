package pl.venbu.core;
/** Pure policy, independent of Minecraft mappings. Never changes simulation distance. */
public final class AdaptivePolicy {
 public static double entityScale(double current,int level){return level>=2?Math.min(current,0.85):current;}
 public static boolean reduceParticles(int level){return level>=1;}
 public static boolean reduceShadows(int level){return level>=1;}
 public static boolean memoryPressure(long used,long max){return max>0 && (double)used/max>=0.85;}
 public static int target(int requested){return Math.max(30,Math.min(360,requested));}
 public static int effectiveTarget(int requested,int maxFps,int refresh,boolean vsync){
  int target=requested>0?target(requested):target(refresh>0?refresh:120);
  if(maxFps>0)target=Math.min(target,maxFps);
  if(vsync&&refresh>0)target=Math.min(target,refresh);
  return Math.max(10,target);
 }
 public static boolean deferChunks(int level){return level>=2;}
 public static boolean hudCacheFresh(long now,long saved){return now>=saved&&now-saved<100_000_000L;}
 public static int pressureLevel(long used,long max,long gcMillis,long elapsedMillis){
  if(elapsedMillis<=0||max<=0)return 0;
  return memoryPressure(used,max)&&gcMillis>elapsedMillis/10?1:0;
 }
 public static boolean allowRuntimeTrials(boolean experimental,boolean active,boolean singleplayer){return experimental&&active&&singleplayer;}
 private AdaptivePolicy(){}
}

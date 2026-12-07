package pl.venbu.core;

/** Independent, reversible rendering-option trials; no gameplay or input changes. */
public final class ModulePolicy {
 public static final int PARTICLES=1,SHADOWS=2,CHUNKS=4,ENTITIES=8,ALL=15;
 private final int allowed;
 private int preferred,contextPriority;
 public void prioritize(int mask){contextPriority=mask&allowed;}
 private int learned;
 private int chosen,rejected,trial,age;
 private int lastWanted;
 private boolean settling;
 private double baselineFps,baselineP95,trialFps,trialP95,baselineStutter,trialStutter;
 public ModulePolicy(int allowed){this(allowed,0);}
 public ModulePolicy(int allowed,int preferred){this.allowed=allowed&ALL;this.preferred=preferred&this.allowed;}
 public int learned(){return learned;}
 public static int desired(int level){return level>=2?ALL:level>=1?PARTICLES|SHADOWS:0;}
 public int allowed(){return allowed;}
 public int chosen(){return chosen;}
 public int rejected(){return rejected;}
 public int trial(){return trial;}
 public int update(int level,int actual,double fps,double p95){return update(level,actual,fps,p95,0);}
 public int update(int level,int actual,double fps,double p95,double stutterRate){
  int wanted=desired(level)&allowed;
  if(wanted==0){reset();return 0;}
  // A changed module set invalidates trial comparisons across different workloads.
  if(lastWanted!=0&&lastWanted!=wanted){chosen&=~trial;trial=age=0;settling=true;}
  lastWanted=wanted;chosen&=wanted;rejected&=wanted;
  // Do not attribute changes that were rejected or overridden by the user.
  int lost=chosen&~actual;
  rejected|=lost;chosen&=actual;learned&=~lost;preferred&=~lost;
  if((trial&chosen)==0){trial=0;age=0;}
  if(!Double.isFinite(fps)||!Double.isFinite(p95)||!Double.isFinite(stutterRate)||fps<=0||p95<=0||stutterRate<0||stutterRate>1){if(trial!=0){age=0;trialFps=trialP95=trialStutter=0;}return chosen;}
  if(settling){settling=false;return chosen;}
  if(trial!=0){
   if(++age==1){trialFps=trialP95=trialStutter=0;return chosen;}
   trialFps+=fps;trialP95+=p95;trialStutter+=stutterRate;
   if(age<3)return chosen;
   double meanFps=trialFps/2,meanP95=trialP95/2,meanStutter=trialStutter/2;
   boolean improved=(meanFps>=baselineFps*1.04&&meanP95<=baselineP95*1.05)
      ||(meanP95<=baselineP95*.90&&meanFps>=baselineFps*.95)
      ||(baselineStutter>=.02&&meanStutter<=baselineStutter*.7&&meanFps>=baselineFps*.95&&meanP95<=baselineP95*1.05);
   if(!improved){chosen&=~trial;rejected|=trial;learned&=~trial;preferred&=~trial;settling=true;}else{learned|=trial;}
   trial=age=0;
   return chosen;
  }
  int remaining=wanted&~(chosen|rejected);
  if(remaining!=0){
   int prioritized=remaining&(learned|preferred);
   if(prioritized==0)prioritized=remaining&contextPriority;
   trial=Integer.lowestOneBit(prioritized!=0?prioritized:remaining);
   chosen|=trial;baselineFps=fps;baselineP95=p95;baselineStutter=stutterRate;age=0;
  }
  return chosen;
 }
 public void reset(){chosen=rejected=trial=age=lastWanted=contextPriority=0;settling=false;baselineFps=baselineP95=baselineStutter=trialFps=trialP95=trialStutter=0;}
}

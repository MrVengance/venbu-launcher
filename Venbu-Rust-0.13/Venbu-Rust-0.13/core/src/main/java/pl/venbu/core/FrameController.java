package pl.venbu.core;

import java.util.Arrays;

/** Bounded, allocation-free frame sampling. Selection runs only at window boundaries. */
public final class FrameController {
 private long[] samples; // allocated on first active frame, reused across worlds
 private final boolean detailedMetrics;
 private int count,cursor,bad,good,level,lastTarget;
 private long last,window,frames,total,stutters,severeStutters,maxFrame,stutterThreshold;
 private boolean started;
 private long resetEpoch,slowFrames,slowThreshold;
 public long resetEpoch(){return resetEpoch;}
 public double fps,p95,low,low01;
 public boolean ready;
 public long completedWindows,windowFrames,windowNanos;
 public int retainedSamples;
 public long windowStutters;
 public double maxFrameMs;

 public FrameController(){this(true);}
 public FrameController(boolean detailedMetrics){this.detailedMetrics=detailedMetrics;}

 public int sample(long now,boolean active,int target){
  if(!active||target<=0){if(started||ready)reset();return 0;}
  if(lastTarget!=target){reset();lastTarget=target;stutterThreshold=2_000_000_000L/Math.max(10,target);slowThreshold=1_750_000_000L/Math.max(10,target);}
  if(!started){start(now);return level;}
  long dt=now-last;
  if(dt<0){reset();lastTarget=target;stutterThreshold=2_000_000_000L/Math.max(10,target);slowThreshold=1_750_000_000L/Math.max(10,target);start(now);return 0;}
  if(dt==0)return level;
  last=now;
  // Suspend/resume, debugger pauses and long focus stalls are not gameplay samples.
  if(dt>2_000_000_000L){reset();lastTarget=target;stutterThreshold=2_000_000_000L/Math.max(10,target);slowThreshold=1_750_000_000L/Math.max(10,target);start(now);return 0;}
  frames++;total+=dt;
  if(dt>slowThreshold)slowFrames++;
  if(dt>stutterThreshold)stutters++;
  if(dt>stutterThreshold*2 && dt>=30_000_000L)severeStutters++;
  if(dt>maxFrame)maxFrame=dt;
  samples[cursor]=dt;cursor=(cursor+1)&(samples.length-1);
  if(count<samples.length)count++;
  if(now-window<3_000_000_000L)return level;

  int percentile=(int)((count-1)*.95);
  int partitionEnd=select(samples,0,count-1,percentile);
  fps=1e9*frames/total;
  p95=samples[percentile]/1e6;
  if(detailedMetrics){
   // Partition only the slow tail at the two requested ranks. No full tail sort.
   int lowCount=Math.max(1,(int)Math.ceil(count*.01));
   int low01Count=Math.max(1,(int)Math.ceil(count*.001));
   int lowRank=count-lowCount,low01Rank=count-low01Count;
   if(lowRank>partitionEnd)partitionEnd=select(samples,partitionEnd+1,count-1,lowRank);
   low=tailFps(lowCount);
   if(low01Rank>partitionEnd)select(samples,partitionEnd+1,count-1,low01Rank);
   low01=lowCount==low01Count?low:tailFps(low01Count);
  }
  windowFrames=frames;windowNanos=total;retainedSamples=count;completedWindows++;
  windowStutters=stutters;maxFrameMs=maxFrame/1e6;
  ready=true;
  double budget=1000.0/Math.max(10,target);
  // Detect a recurring slow tail even when average FPS is high.
  boolean tailPressure=slowFrames>=4 && slowFrames*100>=frames;
  boolean sustainedStutter=tailPressure||(stutters>=3&&stutters*100>=frames*2)||severeStutters>=3;
  if((p95>budget*1.25&&fps<target*.95)||sustainedStutter){bad=Math.min(2,bad+1);good=0;}
  else if(!sustainedStutter&&fps>=target*.96&&p95<=budget*1.10){good=Math.min(5,good+1);bad=0;}
  else{bad=good=0;}
  if(bad>=2){level=Math.min(2,level+1);bad=0;}
  if(good>=5){level=Math.max(0,level-1);good=0;}
  count=cursor=0;frames=total=slowFrames=stutters=severeStutters=maxFrame=0;window=now;
  return level;
 }

 private void start(long now){if(samples==null)samples=new long[4096];started=true;last=window=now;}

 // Three-way partition handles identical frame times efficiently.
 // The iteration cap prevents pathological distributions from causing quadratic work.
 private static int select(long[] a,int lo,int hi,int k){
  int remaining=24;
  while(lo<hi){
   if(remaining--==0){Arrays.sort(a,lo,hi+1);return k;}
   long pivot=a[lo+((hi-lo)>>>1)];
   int lt=lo,i=lo,gt=hi;
   while(i<=gt){
    long v=a[i];
    if(v<pivot){a[i++]=a[lt];a[lt++]=v;}
    else if(v>pivot){a[i]=a[gt];a[gt--]=v;}
    else i++;
   }
   if(k<lt)hi=lt-1;
   else if(k>gt)lo=gt+1;
   else return gt;
  }
  return k;
 }

 private double tailFps(int n){
  long sum=0;
  for(int i=count-n;i<count;i++)sum+=samples[i];
  return 1e9*n/sum;
 }

 public void reset(){
  resetEpoch++;
  started=false;last=window=frames=total=0;
  count=cursor=bad=good=level=lastTarget=0;
  ready=false;fps=p95=low=low01=0;
  completedWindows=windowFrames=windowNanos=windowStutters=0;retainedSamples=0;
  slowFrames=stutters=severeStutters=maxFrame=stutterThreshold=0;maxFrameMs=0;
 }
}

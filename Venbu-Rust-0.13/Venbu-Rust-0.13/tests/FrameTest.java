import pl.venbu.core.FrameController;
public class FrameTest {public static void main(String[] args){var c=new FrameController();long t=1;for(int i=0;i<400;i++){c.sample(t,true,180);t+=10_000_000;}if(!c.ready||Math.abs(c.fps-100)>0.01||Math.abs(c.low-100)>0.01)throw new AssertionError();for(int i=0;i<400;i++){c.sample(t,true,180);t+=10_000_000;}if(c.sample(t,true,180)<1)throw new AssertionError();if(c.sample(t,true,60)!=0||c.ready)throw new AssertionError("target change must reset history");c.sample(t+1,false,60);if(c.ready)throw new AssertionError();var recover=new FrameController();long n=1;int level=0;for(int i=0;i<800;i++){level=recover.sample(n,true,180);n+=10_000_000;}if(level<1)throw new AssertionError("degrade");for(int i=0;i<6500;i++){level=recover.sample(n,true,180);n+=5_555_556;}if(level!=0)throw new AssertionError("recover at capped FPS");recover.sample(n+3_000_000_000L,true,180);if(recover.ready||recover.fps!=0)throw new AssertionError("stall reset");var spikes=new FrameController();long time=1;spikes.sample(time,true,100);for(int j=0;j<280;j++){time+=10_000_000;spikes.sample(time,true,100);}for(int j=0;j<10;j++){time+=20_000_000;spikes.sample(time,true,100);}if(!spikes.ready||Math.abs(spikes.low-50)>0.01||Math.abs(spikes.low01-50)>0.01)throw new AssertionError("slow tail");tailPressureTest();stutterRegression();sustainedSpikes();rareSevereSpikes();selectionRegression();invalidTarget();clockRegression();epochRegression();System.out.println("PASS");}
 private static void epochRegression(){
  var c=new FrameController();long now=1;
  c.sample(now,true,120);long initial=c.resetEpoch();
  c.sample(now+=10_000_000L,true,120);
  if(c.resetEpoch()!=initial)throw new AssertionError("ordinary frame resets epoch");
  c.sample(now+=10_000_000L,true,180);
  if(c.resetEpoch()==initial||c.ready)throw new AssertionError("target change before first window");
  long changed=c.resetEpoch();
  c.sample(now+=3_000_000_000L,true,180);
  if(c.resetEpoch()==changed||c.ready)throw new AssertionError("suspend before first window");
  long resumed=c.resetEpoch();
  c.sample(now+=1,true,180);
  if(c.resetEpoch()!=resumed)throw new AssertionError("ordinary frame after resume");
  c.sample(now+=1,false,180);
  if(c.resetEpoch()==resumed)throw new AssertionError("focus reset");
 }
 private static void clockRegression(){
  var c=new FrameController();long n=10_000_000_000L;
  c.sample(n,true,100);for(int j=0;j<310;j++){n+=10_000_000L;c.sample(n,true,100);}
  if(!c.ready)throw new AssertionError("initial frame window");
  c.sample(1,true,100);
  if(c.ready||c.fps!=0)throw new AssertionError("time discontinuity must reset metrics");
 }
 private static void invalidTarget(){var c=new FrameController();c.sample(0,true,180);if(c.sample(10_000_000L,true,0)!=0||c.ready)throw new AssertionError("invalid target");c.sample(20_000_000L,true,180);if(c.ready)throw new AssertionError("fresh window");}
 private static void rareSevereSpikes(){
  var c=new FrameController();long t=0;c.sample(t,true,180);int level=0;
  for(int i=1;i<=2000;i++){t+=i%120==0?45_000_000:3_000_000;level=c.sample(t,true,180);}
  if(level<1)throw new AssertionError("repeated severe hitches at high FPS");
 }
 private static void sustainedSpikes(){
  var c=new FrameController();long t=0;c.sample(t,true,100);int level=0;
  for(int i=1;i<=1200;i++){t+=i%25==0?30_000_000:8_000_000;level=c.sample(t,true,100);}
  if(level<1)throw new AssertionError("sustained microstutters should trigger pressure even at high mean FPS");
 }
 private static void tailPressureTest(){
  for(int interval:new int[]{50,250}){
   FrameController c=new FrameController(false);
   long now=0;int level=c.sample(now,true,180);
   for(int i=1;i<=1800;i++){
    now+=i%interval==0?10_000_000L:4_000_000L;
    level=c.sample(now,true,180);
   }
   if((level>0)!=(interval==50))throw new AssertionError("slow frame frequency");
  }
 }
 private static void stutterRegression(){
  var c=new FrameController();long t=0;c.sample(t,true,100);
  for(int i=0;i<290;i++){t+=10_000_000;c.sample(t,true,100);}
  for(int i=0;i<4;i++){t+=25_000_000;c.sample(t,true,100);}
  if(!c.ready||c.windowStutters!=4||c.maxFrameMs!=25)throw new AssertionError("stutters");
  c.reset();if(c.windowStutters!=0||c.maxFrameMs!=0)throw new AssertionError("reset stutters");
 }
 private static void selectionRegression(){
  var rng=new java.util.Random(81721);
  for(int trial=0;trial<80;trial++){
   var c=new FrameController();
   var basic=new FrameController(false);
   long now=0,total=0;
   long[] values=new long[4096];
   int frames=0;
   c.sample(now,true,180);basic.sample(now,true,180);
   while(total<3_000_000_000L){
    long dt=trial%3==0?8_000_000L:(trial%3==1?1_000_000L+rng.nextInt(20_000_000):500_000L+rng.nextInt(500_000));
    now+=dt;total+=dt;
    values[frames%values.length]=dt;frames++;
    c.sample(now,true,180);basic.sample(now,true,180);
   }
   int count=Math.min(frames,values.length);
   java.util.Arrays.sort(values,0,count);
   double expected=values[(int)((count-1)*.95)]/1e6;
   if(c.completedWindows!=1||c.windowFrames!=frames||c.windowNanos!=total||c.retainedSamples!=count)throw new AssertionError("window metadata");
   if(!c.ready||!basic.ready||Math.abs(c.p95-expected)>1e-10||c.p95!=basic.p95)throw new AssertionError("percentile");
   if(Math.abs(c.fps-1e9*frames/total)>1e-8||basic.fps!=c.fps)throw new AssertionError("fps");
   for(double fraction:new double[]{.01,.001}){
    int n=Math.max(1,(int)Math.ceil(count*fraction));long sum=0;
    for(int i=count-n;i<count;i++)sum+=values[i];
    double actual=fraction==.01?c.low:c.low01;
    if(Math.abs(actual-1e9*n/sum)>1e-8)throw new AssertionError("slow tail");
   }
   if(basic.low!=0||basic.low01!=0)throw new AssertionError("disabled detailed metrics");
  }
 }
}


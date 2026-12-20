package pl.venbu.core;

/** Bounded budget for existing FIFO work; does not change task order or OS scheduling. */
public final class WorkBudget {
 public static long nanos(int target,double p95,int backlog,boolean cpuPressure){
  long frame=1_000_000_000L/Math.max(10,target);
  // Gradual adjustment avoids a twofold jump near the p95 threshold.
  double pressure=Double.isFinite(p95)?Math.max(0,Math.min(1,(p95*1e6/frame-1.05)/.30)):0;
  double ratio=.20-.10*pressure;
  if(cpuPressure)ratio*=.8;
  // Avoid spending extra time catching up when frame times are already high.
  int queued=Math.max(0,Math.min(12,backlog));
  double headroom=1.0-pressure;
  double bonus=queued*(.006+.014*headroom);
  if(cpuPressure)bonus*=.65;
  if(queued>0&&!cpuPressure&&p95>0&&p95*1e6<frame*.8)bonus+=.025;
  ratio=Math.min(.40,ratio+bonus);
  return Math.max(250_000L,Math.min(3_000_000L,(long)(frame*ratio)));
 }
 private WorkBudget(){}
}

package pl.venbu.core;

/** Opt-in singleplayer FIFO admission control. No queue traversal, dropping,
 * reordering or worker changes. Bounded catch-up instead of an unlimited
 * periodic drain. Individual upload calls are not preemptible. */
public final class ChunkUploadBudget {
 private static final ThreadLocal<ChunkUploadBudget> LOCAL=ThreadLocal.withInitial(ChunkUploadBudget::new);
 private boolean active,armed,delayed,cpuPressure;
 private int target,served,consecutiveLimited;
 private double p95;
 private long deadline;
 private ChunkUploadBudget(){}
 public static void arm(int target,double p95){arm(target,p95,false);}
 public static void arm(int target,double p95,boolean cpuPressure){var b=LOCAL.get();b.rendered=false;b.armed=true;b.target=target;b.p95=p95;b.cpuPressure=cpuPressure;}
 public static void beginWorldRender(){var b=LOCAL.get();if(b.armed&&!b.active)enter(b.target,b.p95);}
 public static void reset(){var b=LOCAL.get();b.rendered=b.active=b.armed=b.delayed=b.cpuPressure=false;b.target=b.served=b.consecutiveLimited=0;b.p95=0;b.deadline=0;}
 // Preserve backlog only after a completed world render in the same trial.
 public static void finishFrame(){
  var b=LOCAL.get();
  if(b.active||!b.rendered)b.consecutiveLimited=0;
  b.rendered=b.armed=b.active=b.delayed=b.cpuPressure=false;
  b.served=0;b.deadline=0;
 }
 private boolean rendered;
 public static void disarm(){var b=LOCAL.get();b.rendered=b.armed=b.active=b.delayed=b.cpuPressure=false;b.served=b.consecutiveLimited=0;b.deadline=0;}
 public static void enter(int target,double p95){
  var b=LOCAL.get();b.active=true;b.served=0;b.delayed=false;
  b.deadline=System.nanoTime()+WorkBudget.nanos(target,p95,b.consecutiveLimited,b.cpuPressure);
 }
 public static void exit(){
  var b=LOCAL.get();if(!b.active)return;
  b.rendered=true;b.consecutiveLimited=b.delayed?Math.min(64,b.consecutiveLimited+1):0;b.active=false;
 }
 public static boolean permits(){
  var b=LOCAL.get();if(!b.active)return true;
  int floor=b.consecutiveLimited>=12?8:b.consecutiveLimited>=4?4:2;
  boolean permit=b.served<floor||(b.served<64&&System.nanoTime()-b.deadline<0);
  if(!permit)b.delayed=true;
  return permit;
 }
 public static void served(){var b=LOCAL.get();if(b.active)b.served++;}
}

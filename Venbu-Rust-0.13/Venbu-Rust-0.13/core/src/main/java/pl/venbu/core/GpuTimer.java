package pl.venbu.core;
import org.lwjgl.opengl.GL;
import org.lwjgl.opengl.GL15;
import org.lwjgl.opengl.GL33;

/** Opt-in low-frequency timestamp sample. Never waits for a query result.
 * GL timestamps bracket submitted render commands; this is not GPU utilization.
 * The tiny pair of query objects lives with the Minecraft GL context. */
public final class GpuTimer {
 private int start,end;
 private long nextSample,nextPoll;
 private boolean disabled,pending,recording,validSample;
 private double latest=-1;
 public void begin(boolean active){begin(active,System.nanoTime());}
 public void begin(boolean active,long now){
  if(disabled)return;
  try{
   if(start==0){
    if(!active)return;
    if(!GL.getCapabilities().OpenGL33){disabled=true;return;}
    start=GL15.glGenQueries();end=GL15.glGenQueries();
    if(start==0||end==0){disabled=true;return;}
   }
   if(pending&&(nextPoll==0||now-nextPoll>=0)){nextPoll=now+20_000_000L;
   if(GL15.glGetQueryObjecti(end,GL15.GL_QUERY_RESULT_AVAILABLE)!=0&&GL15.glGetQueryObjecti(start,GL15.GL_QUERY_RESULT_AVAILABLE)!=0){
    long a=GL33.glGetQueryObjectui64(start,GL15.GL_QUERY_RESULT);
    long b=GL33.glGetQueryObjectui64(end,GL15.GL_QUERY_RESULT);
    double ms=(b-a)/1e6;
    if(active&&validSample&&Double.isFinite(ms)&&ms>0&&ms<=2000)latest=ms;
    pending=false;
   }}
   if(!active){clearLatest();return;}
   if(!pending&&(nextSample==0||now-nextSample>=0)){nextSample=now+500_000_000L;GL33.glQueryCounter(start,GL33.GL_TIMESTAMP);recording=true;validSample=true;}
  }catch(RuntimeException|LinkageError e){disabled=true;recording=false;pending=false;latest=-1;}
 }
 public void end(){
  if(!recording||disabled)return;
  recording=false;
  try{GL33.glQueryCounter(end,GL33.GL_TIMESTAMP);pending=true;}
  catch(RuntimeException|LinkageError e){disabled=true;pending=false;latest=-1;}
 }
 public boolean needsIdlePoll(){return !disabled&&(pending||recording);}
 // Outstanding queries are drained without blocking, but their values must
 // never cross a world, focus or frame-controller epoch boundary.
 public void clearLatest(){latest=-1;validSample=false;}
 public double consume(){double value=latest;latest=-1;return value;}
}

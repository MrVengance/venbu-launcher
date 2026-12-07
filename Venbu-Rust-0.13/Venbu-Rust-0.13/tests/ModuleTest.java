import pl.venbu.core.ModulePolicy;
public class ModuleTest {
 public static void main(String[] args){
  var p=new ModulePolicy(ModulePolicy.ALL&~ModulePolicy.CHUNKS);
  int m=p.update(2,0,100,15);
  if(m!=1||p.trial()!=1)throw new AssertionError("first trial");
  if(p.update(2,m,100,15)!=1)throw new AssertionError("settle");
  p.update(2,m,100,15);if(p.update(2,m,100,15)!=0||p.rejected()!=1)throw new AssertionError("rollback");
  if(p.update(2,0,100,15)!=0)throw new AssertionError("restore baseline before next trial");
  m=p.update(2,0,100,15);if(m!=2)throw new AssertionError("independent next");
  p.update(2,m,110,14);p.update(2,m,110,14);if(p.update(2,m,110,14)!=2||p.trial()!=0)throw new AssertionError("accept");
  m=p.update(2,2,110,14);if(m!=10||p.trial()!=8)throw new AssertionError("skip chunks");
  if(p.update(2,2,110,14)!=2||p.rejected()!=9)throw new AssertionError("user override");
  if(p.update(0,2,180,5)!=0||p.rejected()!=0)throw new AssertionError("restore");
  if(new ModulePolicy(0).update(2,0,100,15)!=0)throw new AssertionError("safe mode");
  var learned=new ModulePolicy(15,8);
  if(learned.update(2,0,100,15)!=8)throw new AssertionError("preferred order");
  learned.update(2,8,110,14);learned.update(2,8,110,14);learned.update(2,8,110,14);
  if(learned.learned()!=8)throw new AssertionError("accepted evidence");
  learned.reset();if(learned.learned()!=8||learned.chosen()!=0)throw new AssertionError("prior not forced");
  if(learned.update(2,0,100,15)!=8)throw new AssertionError("retest");
  learned.update(2,8,100,15);learned.update(2,8,100,15);learned.update(2,8,100,15);
  if(learned.learned()!=0)throw new AssertionError("failed evidence");
  var spikes=new ModulePolicy(1);
  spikes.update(1,0,110,10,.05);spikes.update(1,1,110,10,.02);spikes.update(1,1,110,10,.02);spikes.update(1,1,110,10,.02);
  if(spikes.learned()!=1)throw new AssertionError("stutter improvements");
  var transition=new ModulePolicy(15);
  transition.update(1,0,100,15);
  if(transition.update(2,1,110,14)!=0||transition.trial()!=0)throw new AssertionError("cancel mixed trial");
  if(transition.update(2,0,110,14)==0)throw new AssertionError("resume trial");
  var invalid=new ModulePolicy(1);invalid.update(1,0,100,15);invalid.update(1,1,120,10);invalid.update(1,1,120,10);invalid.update(1,1,Double.NaN,10);invalid.update(1,1,120,10);if(invalid.learned()!=0)throw new AssertionError("invalid window breaks trial");invalid.update(1,1,120,10);invalid.update(1,1,120,10);if(invalid.learned()!=1)throw new AssertionError("fresh complete trial");
  System.out.println("Module PASS");
 }
}

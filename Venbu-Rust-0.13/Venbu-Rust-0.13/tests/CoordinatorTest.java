import pl.venbu.core.PerformanceCoordinator;
import pl.venbu.core.ModulePolicy;
public class CoordinatorTest {
 private static void expect(boolean v){if(!v)throw new AssertionError();}
 public static void main(String[] args){
  long fast=pl.venbu.core.WorkBudget.nanos(180,4,8,false);
  long slow=pl.venbu.core.WorkBudget.nanos(180,16,8,false);
  expect(fast>slow&&slow>pl.venbu.core.WorkBudget.nanos(180,16,8,true));
  expect(pl.venbu.core.WorkBudget.nanos(360,100,12,true)>=250000);
  var c=new PerformanceCoordinator();
  for(int i=0;i<3;i++)c.update(70,20,90,3,.01,0,3000,100,1000,120);
  expect(c.kind()==PerformanceCoordinator.CPU);
  expect((c.priorityMask(false)&ModulePolicy.ENTITIES)!=0);
  c.reset();
  for(int i=0;i<3;i++)c.update(70,20,40,15,.01,0,3000,100,1000,120);
  expect(c.kind()==PerformanceCoordinator.GPU);
  c.reset();
  for(int i=0;i<3;i++)c.update(70,20,90,3,.05,200,3000,900,1000,120);
  expect(c.kind()==PerformanceCoordinator.MEMORY);
  c.reset();
  for(int i=0;i<3;i++)c.update(70,20,-1,-1,.05,0,3000,100,1000,120);
  expect(c.kind()==PerformanceCoordinator.FRAME_PACING);
  expect((c.priorityMask(true)&ModulePolicy.CHUNKS)==0);
  c.reset();
  for(int i=0;i<3;i++)c.update(120,8,90,15,0,0,3000,100,1000,120);
  expect(c.kind()==PerformanceCoordinator.UNKNOWN);
  c.reset();
  for(int i=0;i<3;i++)c.update(70,20,90,3,.01,0,3000,100,1000,120);
  expect(c.kind()==PerformanceCoordinator.CPU);
  for(int i=0;i<3;i++)c.update(Double.NaN,20,90,3,0,0,3000,100,1000,120);
  expect(c.kind()==PerformanceCoordinator.UNKNOWN);
  for(int i=0;i<3;i++)c.update(70,20,40,15,0,0,3000,100,1000,120);
  expect(c.kind()==PerformanceCoordinator.GPU);
  c.update(70,20,40,15,0,0,3000,100,1000,60);
  expect(c.kind()==PerformanceCoordinator.UNKNOWN);
  c.reset();for(int i=0;i<3;i++)c.update(70,20,-1,15,0,-1,3000,900,1000,120);expect(c.kind()==PerformanceCoordinator.UNKNOWN);
  System.out.println("Coordinator PASS");
 }
}

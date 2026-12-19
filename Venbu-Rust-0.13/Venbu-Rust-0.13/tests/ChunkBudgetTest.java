import pl.venbu.core.ChunkUploadBudget;
public class ChunkBudgetTest{
 public static void main(String[] args)throws Exception{
  if(!ChunkUploadBudget.permits())throw new AssertionError("outside render");
  for(int frame=0;frame<16;frame++){
   ChunkUploadBudget.enter(360,30);Thread.sleep(5);
   int floor=frame>=12?8:frame>=4?4:2;
   for(int i=0;i<floor;i++){if(!ChunkUploadBudget.permits())throw new AssertionError("minimum progress "+frame);ChunkUploadBudget.served();}
   if(ChunkUploadBudget.permits())throw new AssertionError("bounded catchup "+frame);
   ChunkUploadBudget.exit();
  }
  if(!ChunkUploadBudget.permits())throw new AssertionError("outside scope");
  ChunkUploadBudget.enter(360,30);ChunkUploadBudget.exit(); // no backlog
  ChunkUploadBudget.arm(360,30);ChunkUploadBudget.beginWorldRender();
  for(int i=0;i<2;i++)ChunkUploadBudget.served();
  Thread.sleep(5);if(ChunkUploadBudget.permits())throw new AssertionError("reset after drain");
  ChunkUploadBudget.disarm();if(!ChunkUploadBudget.permits())throw new AssertionError("scope exit");
  ChunkUploadBudget.enter(360,30);Thread.sleep(5);for(int i=0;i<2;i++)ChunkUploadBudget.served();if(ChunkUploadBudget.permits())throw new AssertionError("disarm clears backlog");ChunkUploadBudget.exit();
  ChunkUploadBudget.reset();if(!ChunkUploadBudget.permits())throw new AssertionError("world reset");
  for(int frame=0;frame<14;frame++){
   ChunkUploadBudget.arm(360,30);ChunkUploadBudget.beginWorldRender();
   Thread.sleep(6);
   int expected=frame>=12?8:frame>=4?4:2;
   for(int i=0;i<expected;i++){
    if(!ChunkUploadBudget.permits())throw new AssertionError("frame backlog "+frame);
    ChunkUploadBudget.served();
   }
   if(ChunkUploadBudget.permits())throw new AssertionError("floor exceeded");
   ChunkUploadBudget.exit();ChunkUploadBudget.finishFrame();
   if(!ChunkUploadBudget.permits())throw new AssertionError("leaked frame restriction");
  }
  ChunkUploadBudget.disarm();
  ChunkUploadBudget.arm(360,30);ChunkUploadBudget.beginWorldRender();Thread.sleep(6);
  ChunkUploadBudget.served();ChunkUploadBudget.served();
  if(ChunkUploadBudget.permits())throw new AssertionError("trial reset");
  ChunkUploadBudget.exit();ChunkUploadBudget.finishFrame();
  long previous=Long.MAX_VALUE;
  for(int i=0;i<80;i++){
   long budget=pl.venbu.core.WorkBudget.nanos(100,9+i*.1,0,false);
   if(budget>previous||budget<250000||budget>3000000)throw new AssertionError("budget bounds");
   previous=budget;
  }
  System.out.println("Chunk budget PASS");
 }
}

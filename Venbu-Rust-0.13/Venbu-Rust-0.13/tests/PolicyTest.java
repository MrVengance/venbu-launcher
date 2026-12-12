import pl.venbu.core.AdaptivePolicy;
public class PolicyTest {public static void main(String[] args){
 if(AdaptivePolicy.entityScale(.5,2)!=.5 || AdaptivePolicy.entityScale(1,2)!=.85 || AdaptivePolicy.entityScale(1,0)!=1)throw new AssertionError();
 if(AdaptivePolicy.reduceParticles(0)||!AdaptivePolicy.reduceShadows(1))throw new AssertionError();
 if(!AdaptivePolicy.memoryPressure(85,100)||AdaptivePolicy.memoryPressure(84,100)||AdaptivePolicy.memoryPressure(1,0))throw new AssertionError();
 if(AdaptivePolicy.target(0)!=30||AdaptivePolicy.target(999)!=360)throw new AssertionError();
 if(AdaptivePolicy.effectiveTarget(180,60,144,true)!=60||AdaptivePolicy.effectiveTarget(0,260,165,false)!=165)throw new AssertionError();
 if(AdaptivePolicy.deferChunks(1)||!AdaptivePolicy.deferChunks(2))throw new AssertionError();
 if(!AdaptivePolicy.hudCacheFresh(100,50)||AdaptivePolicy.hudCacheFresh(100_000_001,1))throw new AssertionError();
 if(AdaptivePolicy.pressureLevel(90,100,200,1000)!=1||AdaptivePolicy.pressureLevel(50,100,200,1000)!=0)throw new AssertionError();
 if(!AdaptivePolicy.allowRuntimeTrials(true,true,true)||AdaptivePolicy.allowRuntimeTrials(true,true,false)||AdaptivePolicy.allowRuntimeTrials(false,true,true)||AdaptivePolicy.allowRuntimeTrials(true,false,true))throw new AssertionError("runtime trial scope");
 System.out.println("Policy PASS");}}

package pl.venbu.core;

import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;

/** One read-only byte per game. No disk polling or render-thread file writes. */
public final class SessionCap {
 private final ByteBuffer view;
 private final int fallback;
 public SessionCap(){
  this(System.getProperty("venbu.sessionCap",""),Integer.getInteger("venbu.backgroundFps",0));
 }
 SessionCap(String name,int initial){
  fallback=valid(initial)?initial:0;
  ByteBuffer mapped=null;
  if(name.matches("venbu-fps-[A-Za-z0-9_-]+[.]bin")){
   try(FileChannel input=FileChannel.open(Path.of(name),StandardOpenOption.READ,LinkOption.NOFOLLOW_LINKS)){
    if(input.size()==1)mapped=input.map(FileChannel.MapMode.READ_ONLY,0,1);
   }catch(java.io.IOException|RuntimeException ignored){}
  }
  view=mapped;
 }
 private static boolean valid(int value){return value==0||value==15||value==30||value==60;}
 public int limit(){
  if(view==null)return fallback;
  int value=view.get(0)&255;
  return valid(value)?value:fallback;
 }
}

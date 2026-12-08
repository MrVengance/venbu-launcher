//! Original Venbu artwork, rasterized once at app initialization. No animated image or remote source.
use super::egui;
use image::{Rgb,RgbImage};
const W:u32=1000;const H:u32=500;
type C=[u8;3];type P=(f32,f32);
fn mix(a:C,b:C,t:f32)->C{let t=t.clamp(0.,1.);std::array::from_fn(|i|(a[i] as f32+(b[i] as f32-a[i] as f32)*t).round() as u8)}
fn hash(x:u32,y:u32)->u32{let mut n=x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));n=(n^(n>>13)).wrapping_mul(1274126177);n^(n>>16)}
fn poly(img:&mut RgbImage,points:&[P],color:C){
 if points.len()<3{return}
 let ymin=points.iter().map(|p|p.1).fold(f32::INFINITY,f32::min).floor().max(0.) as u32;
 let ymax=points.iter().map(|p|p.1).fold(f32::NEG_INFINITY,f32::max).ceil().max(0.).min(H as f32) as u32;
 for y in ymin.min(H)..ymax{let scan=y as f32+0.5;let mut xs=Vec::with_capacity(points.len());
  for i in 0..points.len(){let(a,b)=(points[i],points[(i+1)%points.len()]);if (a.1<=scan&&scan<b.1)||(b.1<=scan&&scan<a.1){xs.push(a.0+(scan-a.1)*(b.0-a.0)/(b.1-a.1));}}
  xs.sort_by(f32::total_cmp);for pair in xs.chunks_exact(2){let lo=pair[0].ceil().max(0.).min(W as f32) as u32;let hi=pair[1].ceil().max(0.).min(W as f32) as u32;for x in lo..hi{img.put_pixel(x,y,Rgb(color));}}
 }
}
fn block(img:&mut RgbImage,x:f32,y:f32,w:f32,h:f32,depth:f32,top:C,left:C,right:C){
 let a=(x,y-depth);let b=(x+w,y);let c=(x,y+depth);let d=(x-w,y);
 poly(img,&[d,c,(c.0,c.1+h),(d.0,d.1+h)],left);
 poly(img,&[c,b,(b.0,b.1+h),(c.0,c.1+h)],right);
 poly(img,&[a,b,c,d],top);
}
fn render()->RgbImage{
 let mut img=RgbImage::new(W,H);
 // Cinematic dusk: charcoal-blue atmosphere, amber horizon and quiet stars.
 for y in 0..H{for x in 0..W{
  let u=x as f32/W as f32;let v=y as f32/H as f32;
  let d=((u-0.68).powi(2)*2.5+(v-0.35).powi(2)*1.7).sqrt();
  let halo=(1.-d).clamp(0.,1.).powi(4);
  let base=mix([12,19,33],[46,65,84],v);
  let mut c=mix(base,[220,137,69],halo*0.68);
  let grain=((hash(x,y)&7) as i16)-3;
  for channel in &mut c{*channel=(i16::from(*channel)+grain).clamp(0,255) as u8;}
  img.put_pixel(x,y,Rgb(c));
 }}
 // Angular glowing sun, deliberately off-center.
 let mut disk=Vec::new();for i in 0..40{let angle=i as f32*std::f32::consts::TAU/40.;disk.push((690.+76.*angle.cos(),150.+76.*angle.sin()));}poly(&mut img,&disk,[238,184,110]);
 // Distant terraces and silhouettes.
 for (k,c) in [[72,75,92],[51,62,79],[34,49,64],[22,36,49]].into_iter().enumerate(){
  let mut pts=vec![(0.,H as f32)];let y=236.+k as f32*43.;
  for j in 0..=20{let x=j as f32*50.;let n=(hash(j,k as u32+88)%72) as f32;let level=y-n;pts.push((x,level));pts.push(((x+50.).min(W as f32),level));}
  pts.push((W as f32,H as f32));poly(&mut img,&pts,c);
 }
 // Main floating terrain, stepped basalt underside; isometric, back-to-front.
 let center=(585.,285.);let step=32.;let dy=17.;
 let mut cells=Vec::new();
 for i in -5i32..=5{for j in -5i32..=5{
  let r=i.abs()+j.abs();if r>7||(r>5&&hash((i+10)as u32,(j+10)as u32)%4==0){continue}
  let noise=hash((i+20)as u32,(j+20)as u32);let elevation=if r<=2{2}else if r<=4{1}else{0};
  cells.push((i+j,i,j,elevation,noise,r));
 }}
 cells.sort_by_key(|&(sum,i,_,_,_,_)|(sum,i));
 for &(_,i,j,elevation,noise,r) in &cells{
  let x=center.0+(i-j) as f32*step;let y=center.1+(i+j)as f32*dy-elevation as f32*20.;
  let depth=28.+(7-r).max(0) as f32*11.+(noise%13) as f32;
  let lit=(noise%19) as f32/100.;
  block(&mut img,x,y,step,depth,dy,mix([74,105,82],[157,177,106],lit),mix([53,58,66],[95,80,61],lit),mix([31,43,53],[70,72,76],lit));
  if r<=5{let top=mix([82,119,84],[161,173,100],lit*1.6);block(&mut img,x,y-6.,step,6.,dy,top,[85,79,56],[48,75,55]);}
 }
 // Mineral seams and small floating rocks add depth without busy motion.
 for (x,y,w,h) in [(380.,374.,18.,30.),(813.,296.,19.,23.),(780.,419.,13.,17.),(465.,436.,10.,14.),(877.,218.,12.,16.)]{block(&mut img,x,y,w,h,w*0.52,[109,126,107],[62,70,73],[38,50,59]);}
 // Central monumental golden-lit stone spire, the Venbu visual focal point.
 for (x,y,w,h) in [(585.,252.,56.,29.),(585.,226.,43.,32.),(585.,195.,33.,36.),(585.,158.,23.,33.)]{
  block(&mut img,x,y,w,h,w*0.5,[188,162,100],[117,107,79],[74,87,83]);
 }
 block(&mut img,585.,117.,19.,34.,10.,[250,207,110],[185,134,60],[111,111,85]);
 // Thin decorative highlights and subdued stars.
 for i in 0..85u32{let n=hash(i,812);let x=n%W;let y=(n>>12)%160;if x>150&&((x as i32-690).pow(2)+(y as i32-150).pow(2)>90*90){let c=img.get_pixel_mut(x,y);c.0=mix(c.0,[255,224,175],if i%9==0{0.65}else{0.2});}}
 img
}
pub fn texture(ctx:&egui::Context)->egui::TextureHandle{
 let rgb=render();
 ctx.load_texture("venbu-hero-31",egui::ColorImage::from_rgb([W as usize,H as usize],rgb.as_raw()),egui::TextureOptions::LINEAR)
}
#[cfg(test)]mod tests{use super::*;#[test]fn deterministic_bounded_artwork(){let a=render();let b=render();assert_eq!(a.dimensions(),(W,H));assert_eq!(a.as_raw(),b.as_raw());assert_ne!(a.get_pixel(10,10),a.get_pixel(690,150));}}

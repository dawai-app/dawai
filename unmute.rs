use engine::*; use kit::describe::find; use nodes as _; use time::*;
mod kick { use kit::*;
 node!{ id:"demo_kick", name:"Kick", about:"A kick.", takes:[], gives:Sound, settings:{ hit: Switch = false, "Each change is a hit."; } }
 pub struct State<const V: usize>{rate:f32,age:f32,turn:f32,was:bool}
 impl<const V: usize> Node<V> for State<V>{ type Settings<'a>=Settings<'a,V>;
  fn new(r:SampleRate)->Self{State{rate:r.0,age:9.0,turn:0.0,was:false}}
  fn run(&mut self,set:&Settings<V>,io:&mut Io<V>){ for i in 0..BLOCK {
   if set.hit.at(i)!=self.was {(self.was,self.age,self.turn)=(set.hit.at(i),0.0,0.0);}
   let hz=46.0+130.0*(-self.age*38.0).exp()+600.0*(-self.age*400.0).exp();
   self.turn=(self.turn+hz/self.rate).fract();
   let loud=(-self.age*7.5).exp()*(self.age*2500.0).min(1.0);
   io.sound[i]=Stereo::both(Wide::all(((self.turn*TAU).sin()*1.5).tanh()*loud)); self.age+=1.0/self.rate; } } } }
fn main(){
 let make=|muted:bool|{ let h=|p:Vec<(i64,f32)>|Set::Curve(Curve{points:p.into_iter().map(|(a,value)|Point{at:Ticks(a),value,then:Then::Hold}).collect()});
  let n=|id,is|plan::Node::new(NodeId(id),find(is).unwrap());
  let mut k=n(1,"demo_kick"); k.set=vec![("hit",h((0..12).map(|b|(b*960,((b+1)%2) as f32)).collect()))];
  let mut m=n(2,"mute"); if muted {m.set=vec![("mute",h(vec![(0,1.0),(3840,0.0),(7680,1.0)]))];}
  let plan=Plan{time:TimeMap::new(&[SignatureChange{at:Ticks(0),top:4,bottom:4}],&[TempoChange{at:Ticks(0),bpm:123.0,glides:false}]).unwrap(),
   tracks:vec![Track{nodes:vec![k,m]}],cables:vec![Cable{id:CableId(1),from:NodeId(1),to:NodeId(2),into:Goes::Sound}],heard:NodeId(2)};
  let mut s:Vec<[f32;2]>=vec![]; render(Ready::new(plan,48000).unwrap(),Start::at(Ticks(0)),(12.0*60.0/123.0*48000.0) as usize,|p|s.extend_from_slice(p)).unwrap(); s};
 let (a,b)=(make(false),make(true));
 for beat in [4,5,6,8] { let f=(beat as f64*60.0/123.0*48000.0).round() as usize;
  let e=|s:&[[f32;2]],ms:usize|10.0*(s[f..f+ms*48].iter().map(|x|(x[0]*x[0]) as f64).sum::<f64>()/(ms*48) as f64+1e-20).log10();
  println!("beat {beat}: {}",[2,5,10].map(|ms|format!("{ms} ms: {:.1} dB, without mute {:.1}",e(&b,ms),e(&a,ms))).join("; ")); }
 let mut w:Vec<u8>=vec![]; let n=b.len() as u32*4; w.extend(b"RIFF");w.extend((36+n).to_le_bytes());w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");w.extend(48000u32.to_le_bytes());w.extend((48000u32*4).to_le_bytes());w.extend(b"\x04\0\x10\0data");w.extend(n.to_le_bytes());
 for x in b.iter().flatten(){w.extend(((x.clamp(-1.0,1.0)*32767.0) as i16).to_le_bytes());} std::fs::write(std::env::args().nth(1).unwrap(),w).unwrap();
}

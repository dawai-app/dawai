// Throwaway: cost of a synth voice as (a) hand-written code, (b) a graph of small nodes, one voice at a time,
// (c) the same graph and the same node source with 4/8/16 voices per lane group.
// Voice: 2 band-limited saws, mix, 24 dB lowpass (2 SVF), drive, amp; 2 envelopes + LFO + macro move
// pitch, cutoff, resonance, drive, amp through generic "parameter = rest + sum(depth*signal), then unit map".
use std::time::Instant; use std::hint::black_box;
const SR: f32 = 48000.0;
type V<const L: usize> = [f32; L];
#[inline(always)] fn exp2f(x: f32) -> f32 { let i = x.floor(); let f = x - i;
  let p = 1.0 + f*(0.69314718+f*(0.24022651+f*(0.05550411+f*(0.00961813+f*0.0013333558))));
  f32::from_bits((((i as i32)+127) << 23) as u32) * p }
#[inline(always)] fn tanpi(x: f32) -> f32 { let y = x*std::f32::consts::PI; let y2=y*y; y*(1.0+y2*(0.33333+y2*(0.13333+y2*(0.05397+y2*0.0219)))) }
#[inline(always)] fn sat(x: f32) -> f32 { let c = x.clamp(-3.0,3.0); c*(27.0+c*c)/(27.0+9.0*c*c) }
#[inline(always)] fn blep(t: f32, dt: f32) -> f32 { let a = t/dt; let b=(t-1.0)/dt;
  let l = a+a-a*a-1.0; let r = b*b+b+b+1.0; (if t<dt {l} else {0.0}) + (if t>1.0-dt {r} else {0.0}) }

struct Param<const L: usize> { rest: f32, wires: Vec<(usize,f32)>, lo: f32, hi: f32, exp: bool, prev: V<L> }
impl<const L: usize> Param<L> {
  fn new(rest:f32,lo:f32,hi:f32,exp:bool,wires:&[(usize,f32)])->Self{Param{rest,wires:wires.to_vec(),lo,hi,exp,prev:[0.0;L]}}
  // returns start and per-sample step in real units
  #[inline(always)] fn eval<const B:usize>(&mut self, sig:&[V<L>]) -> (V<L>,V<L>) {
    let mut n=[self.rest;L]; for &(s,d) in &self.wires { for l in 0..L { n[l]+=d*sig[s][l]; } }
    for l in 0..L { let c=n[l].clamp(0.0,1.0); n[l]= if self.exp { self.lo*exp2f(c*(self.hi/self.lo).log2()) } else { self.lo+(self.hi-self.lo)*c }; }
    let mut st=[0.0;L]; let p=self.prev; for l in 0..L { st[l]=(n[l]-p[l])*(1.0/B as f32); } self.prev=n; (p,st) } }

trait Node<const L: usize, const B: usize> { fn run(&mut self, a:&mut [[V<L>;B]], sig:&mut [V<L>]); }
struct Saw<const L:usize>{ph:V<L>,freq:Param<L>,out:usize}
impl<const L:usize,const B:usize> Node<L,B> for Saw<L>{ fn run(&mut self,a:&mut[[V<L>;B]],sig:&mut[V<L>]){ let(mut f,s)=self.freq.eval::<B>(sig); let o=&mut a[self.out]; let mut ph=self.ph;
  for i in 0..B { for l in 0..L { f[l]+=s[l]; let dt=f[l]*(1.0/SR); let mut p=ph[l]+dt; p-= if p>=1.0 {1.0}else{0.0}; ph[l]=p; o[i][l]=2.0*p-1.0-blep(p,dt);} } self.ph=ph; } }
struct Mix{a:usize,b:usize,out:usize}
impl<const L:usize,const B:usize> Node<L,B> for Mix{ fn run(&mut self,a:&mut[[V<L>;B]],_:&mut[V<L>]){ for i in 0..B{ let x=a[self.a][i]; let y=a[self.b][i]; for l in 0..L{ a[self.out][i][l]=0.5*(x[l]+y[l]); } } } }
struct Svf<const L:usize>{z1:V<L>,z2:V<L>,cut:Param<L>,res:Param<L>,inp:usize,out:usize}
impl<const L:usize,const B:usize> Node<L,B> for Svf<L>{ fn run(&mut self,a:&mut[[V<L>;B]],sig:&mut[V<L>]){ let(c0,cs)=self.cut.eval::<B>(sig); let(r0,_)=self.res.eval::<B>(sig);
  let mut g=[0.0;L]; let mut gs=[0.0;L]; let mut k=[0.0;L]; for l in 0..L{ g[l]=tanpi(c0[l]/SR); let e=tanpi((c0[l]+cs[l]*B as f32)/SR); gs[l]=(e-g[l])/B as f32; k[l]=2.0-1.9*r0[l]; }
  let(mut z1,mut z2)=(self.z1,self.z2);
  for i in 0..B{ let x=a[self.inp][i]; let mut y=[0.0;L]; for l in 0..L{ g[l]+=gs[l]; let a1=1.0/(1.0+g[l]*(g[l]+k[l])); let v3=x[l]-z2[l]; let v1=a1*(z1[l]+g[l]*v3); let v2=z2[l]+g[l]*v1; z1[l]=2.0*v1-z1[l]; z2[l]=2.0*v2-z2[l]; y[l]=v2; } a[self.out][i]=y; }
  self.z1=z1; self.z2=z2; } }
struct Drive<const L:usize>{amt:Param<L>,inp:usize,out:usize}
impl<const L:usize,const B:usize> Node<L,B> for Drive<L>{ fn run(&mut self,a:&mut[[V<L>;B]],sig:&mut[V<L>]){ let(mut d,s)=self.amt.eval::<B>(sig); for i in 0..B{ let x=a[self.inp][i]; let mut y=[0.0;L]; for l in 0..L{ d[l]+=s[l]; y[l]=sat(x[l]*d[l]); } a[self.out][i]=y; } } }
struct Amp<const L:usize>{gain:Param<L>,inp:usize,out:usize}
impl<const L:usize,const B:usize> Node<L,B> for Amp<L>{ fn run(&mut self,a:&mut[[V<L>;B]],sig:&mut[V<L>]){ let(mut d,s)=self.gain.eval::<B>(sig); for i in 0..B{ let x=a[self.inp][i]; let mut y=[0.0;L]; for l in 0..L{ d[l]+=s[l]; y[l]=x[l]*d[l]; } a[self.out][i]=y; } } }
struct Env<const L:usize>{v:V<L>,rate:Param<L>,sus:f32,t:f32,out:usize}
impl<const L:usize,const B:usize> Node<L,B> for Env<L>{ fn run(&mut self,_:&mut[[V<L>;B]],sig:&mut[V<L>]){ let(r,_)=self.rate.eval::<B>(sig); self.t+=B as f32/SR; let tgt=if self.t%0.5<0.02{1.0}else{self.sus}; for l in 0..L{ self.v[l]+=(tgt-self.v[l])*r[l]; } sig[self.out]=self.v; } }
struct Lfo<const L:usize>{ph:V<L>,rate:Param<L>,out:usize}
impl<const L:usize,const B:usize> Node<L,B> for Lfo<L>{ fn run(&mut self,_:&mut[[V<L>;B]],sig:&mut[V<L>]){ let(r,_)=self.rate.eval::<B>(sig); let mut o=[0.0;L]; for l in 0..L{ let mut p=self.ph[l]+r[l]*B as f32/SR; p-=p.floor(); self.ph[l]=p; o[l]=1.0-4.0*(p-0.5).abs(); } sig[self.out]=o; } }
struct Macro<const L:usize>{v:Param<L>,out:usize}
impl<const L:usize,const B:usize> Node<L,B> for Macro<L>{ fn run(&mut self,_:&mut[[V<L>;B]],sig:&mut[V<L>]){ let(v,_)=self.v.eval::<B>(sig); sig[self.out]=v; } }

fn voice<const L:usize,const B:usize>(seed:usize)->Vec<Box<dyn Node<L,B>+Send>>{ let mut ph=[0.0;L]; for l in 0..L{ph[l]=((seed*L+l) as f32*0.137)%1.0;} let r=0.35+(seed%7) as f32*0.02;
  // signals: 0 lfo,1 macroA,2 macroB (driven by macroA: macro on macro),3 ampenv,4 filtenv
  vec![Box::new(Macro{v:Param::new(0.3,0.0,1.0,false,&[]),out:1}),Box::new(Macro{v:Param::new(0.2,0.0,1.0,false,&[(1,0.5)]),out:2}),
  Box::new(Lfo{ph,rate:Param::new(0.4,0.05,20.0,true,&[(2,0.1)]),out:0}),
  Box::new(Env{v:[0.0;L],rate:Param::new(0.1,0.001,1.0,false,&[]),sus:0.6,t:0.0,out:3}),Box::new(Env{v:[0.0;L],rate:Param::new(0.05,0.001,1.0,false,&[(1,0.05)]),sus:0.3,t:0.0,out:4}),
  Box::new(Saw{ph,freq:Param::new(r,20.0,5000.0,true,&[(0,0.002)]),out:0}),Box::new(Saw{ph,freq:Param::new(r+0.001,20.0,5000.0,true,&[(0,0.002),(2,0.01)]),out:1}),
  Box::new(Mix{a:0,b:1,out:2}),
  Box::new(Svf{z1:[0.0;L],z2:[0.0;L],cut:Param::new(0.4,20.0,16000.0,true,&[(4,0.4),(0,0.05),(2,0.1)]),res:Param::new(0.3,0.0,1.0,false,&[(1,0.2)]),inp:2,out:3}),
  Box::new(Svf{z1:[0.0;L],z2:[0.0;L],cut:Param::new(0.4,20.0,16000.0,true,&[(4,0.4),(0,0.05),(2,0.1)]),res:Param::new(0.3,0.0,1.0,false,&[(1,0.2)]),inp:3,out:4}),
  Box::new(Drive{amt:Param::new(0.2,1.0,10.0,false,&[(1,0.3)]),inp:4,out:5}),Box::new(Amp{gain:Param::new(0.0,0.0,1.0,false,&[(3,1.0)]),inp:5,out:6})] }

fn graph<const L:usize,const B:usize>(voices:usize,secs:f32)->(f64,f32){ let g=voices/L; let mut vs:Vec<_>=(0..g).map(voice::<L,B>).collect(); let mut a=vec![[[0.0f32;L];B];8]; let mut sigs=vec![[[0.0f32;L];5];g];
  let blocks=(secs*SR) as usize/B; let mut acc=0.0; let t=Instant::now(); for _ in 0..blocks{ let mut out=[0.0f32;B]; for(v,s) in vs.iter_mut().zip(sigs.iter_mut()){ for n in v.iter_mut(){n.run(&mut a,s);} for i in 0..B{ let mut m=0.0; for l in 0..L{m+=a[6][i][l];} out[i]+=m; } } acc+=out[0]; } black_box(acc); let e=t.elapsed().as_secs_f64(); (e, acc) }

// Hand-written voice: everything inlined, parameters updated every 32 samples, same maths.
#[derive(Clone)] struct H{p1:f32,p2:f32,z:[f32;4],e1:f32,e2:f32,lp:f32,cut:f32,amp:f32,t:f32,r:f32}
fn hand(voices:usize,secs:f32)->f64{ const B:usize=32; let mut vs:Vec<H>=(0..voices).map(|i|H{p1:(i as f32*0.137)%1.0,p2:0.0,z:[0.0;4],e1:0.0,e2:0.0,lp:0.0,cut:20.0,amp:0.0,t:0.0,r:0.35+(i%7) as f32*0.02}).collect(); let blocks=(secs*SR) as usize/B; let mut acc=0.0; let t0=Instant::now();
  for _ in 0..blocks{ let mut out=[0.0f32;B]; for v in vs.iter_mut(){ let mb=0.35; v.lp+=0.5*B as f32/SR; v.lp-=v.lp.floor(); let lfo=1.0-4.0*(v.lp-0.5).abs(); v.t+=B as f32/SR; let hot=v.t%0.5<0.02; v.e1+=((if hot{1.0}else{0.6})-v.e1)*0.1; v.e2+=((if hot{1.0}else{0.3})-v.e2)*0.06;
    let f1=20.0*exp2f((v.r+0.002*lfo)*7.9658)/SR; let f2=20.0*exp2f((v.r+0.001+0.002*lfo+0.01*mb)*7.9658)/SR; let c=20.0*exp2f((0.4+0.4*v.e2+0.05*lfo+0.1*mb).clamp(0.0,1.0)*9.6439); let mut g=tanpi(v.cut/SR); let gs=(tanpi(c/SR)-g)/B as f32; v.cut=c; let k=2.0-1.9*0.36; let mut am=v.amp; let ams=(v.e1-am)/B as f32; v.amp=v.e1;
    for i in 0..B{ v.p1+=f1; if v.p1>=1.0{v.p1-=1.0} v.p2+=f2; if v.p2>=1.0{v.p2-=1.0} let mut x=0.5*(2.0*v.p1-1.0-blep(v.p1,f1)+2.0*v.p2-1.0-blep(v.p2,f2)); g+=gs; let a1=1.0/(1.0+g*(g+k)); for s in 0..2{ let v3=x-v.z[s*2+1]; let v1=a1*(v.z[s*2]+g*v3); let v2=v.z[s*2+1]+g*v1; v.z[s*2]=2.0*v1-v.z[s*2]; v.z[s*2+1]=2.0*v2-v.z[s*2+1]; x=v2; } am+=ams; out[i]+=sat(x*3.6)*am; } } acc+=out[0]; } black_box(acc); t0.elapsed().as_secs_f64() }

fn rep(name:&str,voices:usize,secs:f32,f:impl Fn()->f64){ let mut b=f64::MAX; for _ in 0..5{b=b.min(f());} println!("{name:42} {:7.2} ns/voice-sample  {:7.0} voices on one core at 48 kHz", b*1e9/(voices as f64*secs as f64*SR as f64), voices as f64*secs as f64/b); }
fn paced(voices:usize){ const L:usize=8; const B:usize=32; let g=voices/L; let mut vs:Vec<_>=(0..g).map(voice::<L,B>).collect(); let mut a=vec![[[0.0f32;L];B];8]; let mut sigs=vec![[[0.0f32;L];5];g]; let mut ts=vec![]; let mut pk=0.0f32; let mut e=0.0f64; let mut bad=0; let per=std::time::Duration::from_nanos(2_666_667); let mut next=Instant::now();
 for _ in 0..1500{ next+=per; let n=Instant::now(); if next>n{std::thread::sleep(next-n);} let t=Instant::now(); for _ in 0..4{ let mut out=[0.0f32;B]; for(v,s) in vs.iter_mut().zip(sigs.iter_mut()){ for n in v.iter_mut(){n.run(&mut a,s);} for i in 0..B{ for l in 0..L{out[i]+=a[6][i][l];} } } for o in out{ if !o.is_finite(){bad+=1} pk=pk.max(o.abs()); e+=(o*o) as f64; } } ts.push(t.elapsed().as_secs_f64()*1e6); }
 ts.sort_by(|a,b|a.partial_cmp(b).unwrap()); println!("paced 128-frame callbacks, {voices} voices: median {:.0} us, p99 {:.0} us, max {:.0} us of 2667 us; peak {:.2} rms {:.3} non-finite {bad}", ts[750],ts[1485],ts[1499],pk,(e/(1500.0*128.0)).sqrt()); }
fn main(){ for n in [64,256,1024]{paced(n);} let(v,s)=(64,4.0);
 rep("hand-written, scalar",v,s,||hand(v,s));
 rep("nodes, 1 voice at a time, block 32",v,s,||graph::<1,32>(v,s).0);
 rep("nodes, 4 per lane, block 32",v,s,||graph::<4,32>(v,s).0);
 rep("nodes, 8 per lane, block 32",v,s,||graph::<8,32>(v,s).0);
 rep("nodes, 16 per lane, block 32",v,s,||graph::<16,32>(v,s).0);
 rep("nodes, 8 per lane, block 16",v,s,||graph::<8,16>(v,s).0);
 rep("nodes, 8 per lane, block 64",v,s,||graph::<8,64>(v,s).0);
 rep("nodes, 8 per lane, block 128",v,s,||graph::<8,128>(v,s).0);
 for th in [2,4,8]{ let t=Instant::now(); std::thread::scope(|sc|{ for _ in 0..th{ sc.spawn(||{ for _ in 0..5{ black_box(graph::<8,32>(64,4.0)); } }); } }); let e=t.elapsed().as_secs_f64(); println!("{th} threads, 8 per lane: {:.0} voices", th as f64*5.0*64.0*4.0/e); }
}

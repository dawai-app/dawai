// The made-up sounds of crates/measure/tests/hits.rs, and low saws. Scratch.
'use strict';
const {TAU}=require('./find.js');
class Dice{constructor(s){this.s=s>>>0}roll(){this.s=(Math.imul(this.s,1664525)+1013904223)>>>0;return this.s/2**32}}
class Made{constructor(rate,sec){this.rate=rate;const n=Math.round(sec*rate);this.L=new Float32Array(n);this.R=new Float32Array(n);this.begins=[]}
  add(start,long,[l,r],v){const a=Math.max(0,Math.ceil(start*this.rate)),b=Math.min(this.L.length,Math.floor((start+long)*this.rate));for(let i=a;i<b;i++){const x=v(i/this.rate-start);this.L[i]+=l*x;this.R[i]+=r*x}return this}
  copy(){const m=new Made(this.rate,this.L.length/this.rate);m.L.set(this.L);m.R.set(this.R);m.begins=this.begins.slice();return m}
  compare(hits,ms=25){const ex=hits.map(h=>h.frame/this.rate),late=[],missed=[];for(const b of this.begins){let k=-1;ex.forEach((x,i)=>{if(k<0||Math.abs(x-b)<Math.abs(ex[k]-b))k=i});if(k>=0&&Math.abs(ex[k]-b)<ms/1000)late.push((ex.splice(k,1)[0]-b)*1000);else missed.push(b)}return{late,missed,extra:ex}}}
const fall=(t,r)=>10**(-t/r);
const hiss=(from,to,seed)=>{const d=new Dice(seed),T=[];for(let i=0;i<60;i++)T.push([from+(to-from)*d.roll(),d.roll()]);return t=>{let s=0;for(const[h,a]of T)s+=Math.sin(TAU*(h*t+a));return s/Math.sqrt(60)}};
const kick=t=>.8*Math.sin(TAU*(50*t+3*(1-Math.exp(-40*t))))*fall(t,.25);
const clap=()=>{const h=hiss(900,5700,70);return t=>{let b=0;for(const s of[0,.01,.02])if(t>=s)b=Math.max(b,fall(t-s,.008));const tail=t>=.02?.7*fall(t-.02,.12):0;return .25*h(t)*Math.max(b,tail)}};
const drums=(rate,bpm,start)=>{const st=15/bpm,m=new Made(rate,start+64*st),c=clap(),H=[0,1,2,3].map(i=>hiss(6000,15000,11+i));for(let i=0;i<64;i++){const at=start+i*st,[lv,r]=[[.12,.05],[.072,.05],[.102,.12],[.072,.05]][i%4];m.add(at,3*r,[1,.7],t=>lv*H[i%4](t)*fall(t,r));if(i%4===0)m.add(at,.6,[1,1],kick);if(i%8===4)m.add(at,.35,[.8,1],c);m.begins.push(at)}return m};
const hz=n=>440*2**((n-69)/12);
const over=(turn,lv)=>{const f=Math.sin(TAU*turn),w=2*Math.cos(TAU*turn);let b=0,n=f,s=0;for(const l of lv){s+=l*n;const x=w*n-b;b=n;n=x}return s};
const bass=(m,start,held,note)=>{const h=hz(note),lv=[];for(let n=1;n<=Math.floor(4000/h);n++)lv.push(.3/n/(1+(n*h/300)**2));m.add(start,held+.02,[1,1],t=>over(h*t,lv)*Math.min(1,t/.002)*Math.min(1,(held+.02-t)/.02))};
const chordFrom=(low,m,start,held,level,rise,seed)=>{const d=new Dice(seed);for(const up of[0,3,7,10])for(const[o,s]of[[-.07,[1,.2]],[.07,[.2,1]]]){const h=hz(low+up+o),ph=d.roll(),lv=[];for(let n=1;n<=Math.floor(9000/h);n++)lv.push(1/n);m.add(start,held,s,t=>level*Math.min(1,t/rise)*Math.min(1,(held-t)/.02)*over(h*t+ph,lv))}return m};
const chord=(m,s,h,l,r,seed)=>chordFrom(57,m,s,h,l,r,seed);
const mix=(rate,bpm,seed)=>{const m=drums(rate,bpm,.1),b=60/bpm;for(let bar=0;bar<4;bar++)for(const[at,n]of[[.5,33],[.75,33],[1.5,33],[2.75,36],[3.5,31]])bass(m,.1+(4*bar+at)*b,.2,n);chord(m,.1,16*b-.01,.03,.005,seed);return m};
// Bare saws: each [Hz, turn it begins at, level left, level right]. In over `rise` s, out over 20 ms, overtones up to `top` Hz.
const saws=(m,start,held,rise,list,top=9000)=>{for(const[h,ph,l,r]of list){const lv=[];for(let n=1;n<=Math.floor(top/h);n++)lv.push(1/n);m.add(start,held,[l,r],t=>Math.min(1,t/rise)*Math.min(1,(held-t)/.02)*over(h*t+ph,lv))}return m};
module.exports={Dice,Made,fall,hiss,kick,clap,drums,hz,over,bass,chord,chordFrom,mix,saws};

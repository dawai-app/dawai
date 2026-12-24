const {RATE,load}=require('./lib.js');const N={new:require('./p2.js').note,old:require('./p2old.js').note};
const hz=n=>440*2**((n-69)/12),S=x=>Math.sin(2*Math.PI*x);
const mk=(sec,f)=>{const n=sec*RATE|0,L=new Float64Array(n);for(let i=0;i<n;i++){const t=i/RATE;L[i]=Math.min(t/.005,(sec-t)/.02,1)*f(t);}return L;};
const vib=(n,st,r)=>{let ph=0;return t=>{ph+=hz(n)*2**(st*S(r*t)/12)/RATE;return .3*S(ph);};};
for(const k in N){const f=N[k];const names={A2:45,A4:69,A5:81,C6:84,G6:91,C7:96,E7:100,G7:103};console.log(k,...[[0,1],[.02,11],[.1,3],[.1,11],[.25,11]].map(([s,r])=>`\n  ${s}st ${r}/s: `+Object.entries(names).map(([n,m])=>{const x=mk(2,vib(m,s,r)),g=f(x,x);return n+(g==null?' none':` ${(100*(g-m)).toFixed(0)}c`);}).join(', ')));
let ph=0;const sweep=(a,b,d)=>{ph=0;return t=>{ph+=a*(b/a)**Math.min(1,t/d)/RATE;return .3*S(ph);};};
console.log(' slides:',[[2000,500,.5],[3000,2800,.5],[2000,4000,1],[4000,200,.1]].map(a=>{const x=mk(.6,sweep(...a)),g=f(x,x);return a+' -> '+(g==null?'none':g.toFixed(1));}).join('; '));
const x=mk(1,t=>.2*S(2000*t)+.2*S(2000*2**(2/12)*t));let s=1;const rnd=()=>{s=(s*1103515245+12345)&0x7fffffff;return s/0x3fffffff-1;};
const y=mk(1,t=>.3*S(2500*t+.6*S(1400*t)*1));console.log(' FM bell',f(y,y)?.toFixed(1),' ring mod',(z=>f(z,z))(mk(1,t=>.3*S(1500*t)*S(400*t))));
const v2=vib(96,.1,11),w=mk(1,t=>v2(t)+.03*rnd());console.log(' vibrato in hiss -23 dB',f(w,w)?.toFixed(2));}

// sounds with known hits, at any rate. add(out,[t0..],voice)
const TAU=2*Math.PI,ex=(t,r)=>10**(-t/r),fr=x=>x-Math.floor(x),S=x=>Math.sin(TAU*x);
const rnd=seed=>()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed/2**32};
function blank(R,sec){const n=Math.round(R*sec);const s=[new Float32Array(n),new Float32Array(n)];s.R=R;return s}
function put(s,t0,len,v,l=1,r=1){const R=s.R;for(let i=Math.max(0,Math.ceil(t0*R));i<Math.min(s[0].length,(t0+len)*R);i++){const x=v(i/R-t0);s[0][i]+=l*x;s[1][i]+=r*x}}
const hiss=(lo,step,n,seed)=>{const q=rnd(1+Math.round(seed*1e6)),a=[...Array(n)].map(()=>lo+step*n*q()),p=a.map(()=>q());return t=>{let x=0;for(let k=0;k<n;k++)x+=S(a[k]*t+p[k]);return x/Math.sqrt(n)}};
const v={
 kick:(lv=.8,hz=50,ring=.25)=>[ring*2.5,t=>lv*S(hz*t+3*(1-Math.exp(-40*t)))*ex(t,ring)],
 hat:(lv=.12,ring=.05,seed=.3)=>{const h=hiss(6000,150,60,seed);return[ring*3,t=>lv*h(t)*ex(t,ring)]},
 clap:(lv=.25,seed=.7,gap=.01)=>{const h=hiss(900,60,80,seed);return[.35,t=>{let e=0;for(let k=0;k<3;k++)if(t>=k*gap)e=Math.max(e,ex(t-k*gap,.008));if(t>=2*gap)e=Math.max(e,.7*ex(t-2*gap,.12));return lv*h(t)*e}]},
 bass:(hz,held=.2,lv=.3,cut=300)=>[held+.03,t=>{let x=0;for(let n=1;n*hz<4000;n++)x+=S(n*hz*t)/n/(1+(n*hz/cut)**2);return lv*x*Math.min(1,t/.002)*Math.min(1,Math.max(0,(held+.02-t)/.02))}],
};
function saw(s,t0,held,hz,lv,att,l,r,ph,cut=1e9){const R=s.R,a=Math.ceil(t0*R),b=Math.min(s[0].length,Math.ceil((t0+held)*R));
 const buf=new Float64Array(b-a);for(let n=1;n*hz<9000;n++){const w=TAU*n*hz/R,c=2*Math.cos(w);let p=(a/R-t0)*hz*n+ph*n,y1=Math.sin(TAU*p-w),y2=Math.sin(TAU*p-2*w);const g=1/n/(1+(n*hz/cut)**2);for(let i=0;i<b-a;i++){const y=c*y1-y2;y2=y1;y1=y;buf[i]+=g*y}}
 for(let i=0;i<b-a;i++){const t=(a+i)/R-t0,e=lv*Math.min(1,t/att)*Math.min(1,(held-t)/.02);s[0][a+i]+=l*buf[i]*e;s[1][a+i]+=r*buf[i]*e}}
function chord(s,t0,held,o={}){const {root=57,up=[0,3,7,10],det=.07,att=.005,lv=.06,seed=1,cut=1e9}=o,q=rnd(seed);for(const u of up)for(const [d,l,r] of [[-det,1,.2],[det,.2,1]])saw(s,t0,held,440*2**((root+u+d-69)/12),lv,att,l,r,q(),cut)}
const noise=(R,sec,lv=.2,seed=5)=>{const s=blank(R,sec),q=rnd(seed);for(const c of s)for(let i=0;i<c.length;i++)c[i]=lv*(2*q()-1);return s};
module.exports={blank,put,v,chord,saw,noise,rnd,fr};

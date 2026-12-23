// best.js, but it only throws a hit out when the wave goes on as before: the lows after it match those one wave earlier.
'use strict';
const F=require('./find.js'),base=require('./best.js');const C=+process.env.C||.9,ANY=process.env.ANY;
const goesOn=(b,r,L,R)=>{const D=Math.round(r/6000),f=Math.floor(b.frame/D),n=k=>Math.round(k*r/D/1000),a=f-n(75),z=f+n(35);if(a<0||z*D>=L.length)return 1;
  const lp=1-Math.exp(-F.TAU*400*D/r),x=[];let u=0,v=0;for(let i=a;i<z;i++){let s=0;for(let k=0;k<D;k++)s+=L[i*D+k]+R[i*D+k];u+=lp*(s/D-u);v+=lp*(u-v);x.push(v)}
  const c=(lo,hi,T)=>{let p=0,q=0,w=0;for(let i=lo;i<hi;i++){p+=x[i]*x[i-T];q+=x[i]*x[i];w+=x[i-T]*x[i-T]}return p/Math.sqrt(q*w+1e-30)};
  const m=n(75);let best=-1,T=0;for(let t=n(9);t<=n(33);t++){const k=c(m-n(38),m-n(3),t);if(k>best){best=k;T=t}}
  // A chord never repeats that soon, so there it can't tell, and the first rule stands.
  if(best<.9)return ANY?0:1;let g=1;for(const at of[0,10])g=Math.min(g,c(m+n(at),m+n(at+22),T));return g};
module.exports={...base,veto:(b,w,r,L,R,l)=>base.veto(b,w,r,L,R,l)&&goesOn(b,r,L,R)>=C};

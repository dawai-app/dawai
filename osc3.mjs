const fr=x=>x-Math.floor(x), P=(x,n)=>x>0?x**n:0;
const fall=d=>(P(2-d,4)-4*P(1-d,4))/24, bend=d=>(P(2-d,5)-4*P(1-d,5))/120;
const B=1/6;
function osc(kind,rate,{images=true}={}){let turn=0,lastA=null,lastW=null,m=[0,0];
 return (hz,a=0,w=.5)=>{const st=Math.min(.5,Math.max(1e-7,hz/rate));turn=fr(turn+st);
  const da=lastA===null?0:a-lastA,dw=lastW===null?0:w-lastW;lastA=a;lastW=w;
  const s=Math.min(.5,Math.max(1e-7,Math.abs(st+da))),n=1/s,p=fr(turn+a),fits=Math.min(1,(.5-st)*32);
  const saw=(p,n)=>2*p-1+2*(fall(p*n)-fall((1-p)*n));
  let x;
  if(kind=='sine')return Math.sin(2*Math.PI*p)*fits;
  if(kind=='saw')x=saw(p,n);
  if(kind=='square'){const s2=Math.min(.5,Math.max(1e-7,Math.abs(st+da-dw)));x=saw(fr(p-w),1/s2)-saw(p,n);}
  if(kind=='tri'){const q=Math.abs(fr(p+.25)-.5),n2=n;let c=bend(q*n)-bend((.5-q)*n);if(images)c+=bend((1-q)*n)-bend((.5+q)*n);x=1-4*q;x=(4*q-1);x=-x; x=-( -x); // q=0 at p=.25
    x=1-4*q-8*s*c;}
  x*=fits;const [b,mid]=m;m=[mid,x];return mid*(1+2*B)-(b+x)*B;};}
const run=(o,rate,f)=>{const y=[];for(let i=0;i<8;i++)o(...f(i));for(let i=0;i<rate;i++)y.push(o(...f(i+8)));return y};
const str=(y,hz)=>{let a=0,b=0;for(let i=0;i<y.length;i++){const t=2*Math.PI*((i*hz/y.length)%1);a+=y[i]*Math.sin(t);b+=y[i]*Math.cos(t)}return Math.hypot(a,b)*2/y.length};
const db=x=>20*Math.log10(x+1e-12);
for(const im of [true,false])for(const hz of [13001,17003,21001]){const y=run(osc('tri',48000,{images:im}),48000,()=>[hz,0,.5]);let rest=0;const f=str(y,hz);let e=y.reduce((a,b)=>a+b*b,0)/48000*2;console.log(im,hz,f.toFixed(3),'rest',db(Math.sqrt(Math.max(1e-12,e-f*f))/f).toFixed(1))}
// width swept hard: largest step of 2nd difference vs still; pm average pitch and alias
for(const kind of ['square','tri','saw','sine']){const r=48000,hz=220;const y=run(osc(kind,r),r,i=>[hz,4*Math.sin(2*Math.PI*110*i/r),.5]);let inb=0,tot=0;const mean=y.reduce((a,b)=>a+b)/r;for(const v of y)tot+=v*v;for(let k=0;k<=24000;k+=110)inb+=str(y,k)**2/2;console.log(kind,'pm mean',mean.toFixed(4),'power',(tot/r).toFixed(3),'off-grid',db(Math.sqrt(Math.max(1e-12,1-inb/(tot/r)))).toFixed(1))}
{const r=48000,hz=261;const y=run(osc('square',r),r,i=>[hz,0,.5+.45*Math.sin(2*Math.PI*37*i/r)]);let m=0,mx=0;for(let i=1;i<r;i++){m=Math.max(m,Math.abs(y[i]-y[i-1]));mx=Math.max(mx,Math.abs(y[i]))}console.log('width moving: largest step',m.toFixed(3),'max',mx.toFixed(3));const z=run(osc('square',r),r,()=>[hz,0,.5]);m=0;for(let i=1;i<r;i++)m=Math.max(m,Math.abs(z[i]-z[i-1]));console.log('still',m.toFixed(3));for(const w of [.01,.05,.1,.5,.9]){const q=run(osc('square',r),r,()=>[hz,0,w]);console.log(w,Math.max(...q).toFixed(3),Math.min(...q).toFixed(3),(q.reduce((a,b)=>a+b)/r).toExponential(1))}}

import {ring,decay,fft} from './room.mjs';
const LENS=[61.3,68.9,76.1,84.7,93.7,103.9,113.3,127.1],SM=.2,SP=[3.3,5.3,8.3,12.7],DG=.6;
const had=x=>{for(let h=1;h<8;h*=2)for(let i=0;i<8;i+=2*h)for(let j=i;j<i+h;j++){const a=x[j],b=x[j+h];x[j]=a+b;x[j+h]=a-b}for(let i=0;i<8;i++)x[i]*=Math.SQRT1_2/2};
export function room(set,secs,input,rate=48000,sway=.333){const N=1<<15,M=N-1,L=LENS.map(()=>[new Float32Array(N),new Float32Array(N)]),lo=LENS.map(()=>[0,0]),dd=SP.map(m=>Math.round(m*rate/1000)),D=dd.map(()=>[new Float32Array(4096),new Float32Array(4096)]);
 const n=Math.floor(secs*rate/32)*32,out=[new Float32Array(n),new Float32Array(n)],x=[new Float64Array(8),new Float64Array(8)];let k=null,was=null,t=0;
 const work=b=>{const s=set(b*32/rate),want=SM**(1-s.size),lim=32*.02/(LENS[7]*rate/1000);k=k===null?want:k+Math.max(-lim,Math.min(lim,want-k));t+=32/rate;
  const d=LENS.map((m,j)=>(m*k+sway*Math.sin(2*Math.PI*(t*.7*(1+.13*j)+j*.377)))*rate/1000),g=LENS.map(m=>10**(-3*m*k/1000/s.T)),gh=g.map(v=>v**(s.n||4));return {d,g,gh,inn:Math.sqrt(1-g.reduce((a,b)=>a+b*b,0)/8)*1.5,kf:1-Math.exp(-2*Math.PI*s.tone/rate)}};
 for(let b=0;b<n/32;b++){const now=work(b);was??=now;for(let q=0;q<32;q++){const i=b*32+q,p=(q+1)/32,mx=(a,c)=>a+(c-a)*p;let [l,r]=input(i);
  for(let j=0;j<4;j++){const a=D[j],w=i&4095,o=(i-dd[j])&4095;for(const c of [0,1]){const sg=c&&j%2?-DG:DG,v=c?r:l,old=a[c][o],u=v+old*sg;a[c][w]=u;const y=old-u*sg;c?r=y:l=y}}
  const kf=mx(was.kf,now.kf),inn=mx(was.inn,now.inn);
  for(let j=0;j<8;j++){const e=mx(was.d[j],now.d[j]),w=Math.floor(e),f=e-w,g=mx(was.g[j],now.g[j]),gh=mx(was.gh[j],now.gh[j]);for(const c of [0,1]){const B=L[j][c],a=B[(i-w+1)&M],bb=B[(i-w)&M],cc=B[(i-w-1)&M],ee=B[(i-w-2)&M],v=bb+.5*f*(cc-a+f*(2*a-5*bb+4*cc-ee+f*(3*(bb-cc)+ee-a)));lo[j][c]+=kf*(v-lo[j][c]);x[c][j]=gh*v+(g-gh)*lo[j][c]}}
  let ol=0,or=0;for(let j=0;j<8;j++){ol+=x[0][j]*(j&1?-1:1);or+=x[1][j]*(j&2?-1:1)}out[0][i]=ol/2;out[1][i]=or/2;had(x[0]);had(x[1]);
  for(let j=0;j<8;j++){const a=x[0][j],bb=x[1][j],w=i&M,c=Math.SQRT1_2;L[j][0][w]=c*(a+bb)+inn*l*(j&1?-1:1);L[j][1][w]=c*(bb-a)+inn*r*(j&4?-1:1)}}was=now}
 return out}
const rms=(y,a,b)=>{let s=0;for(let i=a;i<b;i++)s+=y[i]**2;return Math.sqrt(s/(b-a))},db=x=>(20*Math.log10(x)).toFixed(1),hit=i=>i?[0,0]:[1,1];
// a band around 500 Hz
const band=(y,f=500,rate=48000)=>{const w=2*Math.PI*f/rate,al=Math.sin(w)/2,a0=1+al,o=new Float32Array(y.length);let x1=0,x2=0,y1=0,y2=0;for(let i=0;i<y.length;i++){const v=(al*y[i]-al*x2+2*Math.cos(w)*y1-(1-al)*y2)/a0;x2=x1;x1=y[i];y2=y1;y1=v;o[i]=v}return o};
let s=1;const rnd=()=>{s=(Math.imul(s,1664525)+1013904223)>>>0;return s/2**32*2-1},nz=[...Array(48000*4)].map(rnd);

const ST=[311,353,401,449,499,557,613];const burst=i=>{const t=i/48000;let v=0;if(t<.1)for(const f of ST)v+=Math.sin(2*Math.PI*f*t)*.14;return [v,v]};
for(const size of [0,1])for(const T of [.3,2,20]){const far=T>5?T/3:T/2,w=Math.max(.06,T*.1),a=.2;const y=room(()=>({size,T,tone:20000}),a+far+w+.01,burst);const lv=t=>Math.hypot(rms(y[0],Math.round(t*48000),Math.round((t+w)*48000)),rms(y[1],Math.round(t*48000),Math.round((t+w)*48000)));console.log('decay',size,T,(60*far/(20*Math.log10(lv(a)/lv(a+far)))).toFixed(3))}
const pk=(y,T,from)=>{const n=48000,s0=from*48000,p=[];for(let f=200;f<1200;f++){const c=2*Math.cos(2*Math.PI*f/n);let a=0,b=0;for(let i=0;i<n;i++){const v=y[s0+i]*(.5-.5*Math.cos(2*Math.PI*i/n))*10**(3*i/(T*n))+c*a-b;b=a;a=v}p.push(a*a+b*b-c*a*b)}const av=p.reduce((a,b)=>a+b)/1000;return 10*Math.log10(Math.max(...p)/av)};
{const o=[];for(let q=0;q<6;q++){const y=[...Array(48000)].map(rnd);o.push(pk(y,1e9,0).toFixed(1))}console.log('noise',o.join(' '))}
for(const sway of [.333,0])for(const [size,T] of [[0,1.5],[.5,1.8],[.5,8],[1,6]]){const y=room(()=>({size,T,tone:20000}),3.1,hit,48000,sway);console.log('sway',sway,'size',size,'T',T,[0,1].map(c=>[1,2].map(f=>pk(y[c],T,f).toFixed(1)).join(' ')).join(' | '))}

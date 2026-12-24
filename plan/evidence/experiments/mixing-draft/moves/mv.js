const {fft,load,RATE}=require('./lib.js');
const B=[[20,60],[60,250],[250,500],[500,2000],[2000,6000],[6000,24000]],NAMES=['20-60','60-250','250-500','500-2k','2k-6k','6k+'];
const WL=(process.env.WL||"8192,8192,4096,4096,4096,4096").split(",").map(Number);
// energy of each band per window, hop W/4; returns [band]->{e:[],hop,W}
function bands(L,R,from,to){const out=B.map((_,b)=>({e:[],W:WL[b],hop:WL[b]/4}));const all={};
for(const W of new Set(WL)){const w=new Float64Array(W);for(let i=0;i<W;i++)w[i]=.5-.5*Math.cos(2*Math.PI*i/W);const hop=W/4;all[W]=[];
for(let a=from;a+W<=to;a+=hop){const re=new Float64Array(W),im=new Float64Array(W);for(let i=0;i<W;i++){re[i]=L[a+i]*w[i];im[i]=R[a+i]*w[i];}fft(re,im);
const s=B.map(()=>0);for(let k=1;k<W/2;k++){const j=W-k,hz=k*RATE/W;const b=B.findIndex(([x,y])=>hz>=x&&hz<y);if(b>=0)s[b]+=(re[k]**2+im[k]**2+re[j]**2+im[j]**2)/2/W/(W*.375);}
B.forEach((_,b)=>{if(WL[b]==W)out[b].e.push(s[b]);});}}
return out;}
const db=x=>10*Math.log10(x+1e-14);
// depth under the lower of the loudest before and after
function dips(e){const n=e.length,x=e.map(db),d=new Float64Array(n),h=new Float64Array(n);let m=-1e9;for(let i=0;i<n;i++){m=Math.max(m,x[i]);h[i]=m;}m=-1e9;for(let i=n-1;i>=0;i--){m=Math.max(m,x[i]);h[i]=Math.min(h[i],m);d[i]=h[i]-x[i];}return{d,h,x};}
function turns(x,D){// up-down rounds with hysteresis D/2 : returns times (index) of bottoms
let hi=x[0],lo=x[0],dir=0,at=0,b=[];for(let i=1;i<x.length;i++){if(dir>=0){if(x[i]>hi)hi=x[i];if(x[i]<hi-D){dir=-1;lo=x[i];at=i;}}if(dir<=0){if(x[i]<lo){lo=x[i];at=i;}if(x[i]>lo+D){if(dir<0)b.push(at);dir=1;hi=x[i];}}}return b;}
function measure(L,R,segs,opt={}){const P=opt.pct??.95,QUIET=opt.quiet??25;const per=B.map(()=>({d:[],e:0,n:0,len:0,gaps:[],turns:0}));let whole=0;
for(let[f,t]of segs){f+=+(process.env.SKIP||0);const bs=bands(L,R,Math.round(f*RATE),Math.round(t*RATE));bs.forEach((b,k)=>{if(b.e.length<3)return;const mx=Math.max(...b.e);const{d,h,x}=dips(b.e);const keep=[];for(let i=0;i<d.length;i++)if(h[i]>db(mx)-QUIET)keep.push(i);const p=per[k];for(const i of keep)p.d.push(d[i]);p.segs=(p.segs||[]).concat([{x:Array.from(x).slice(0,keep.length?keep[keep.length-1]+1:0),hop:b.hop}]);p.e+=b.e.reduce((a,c)=>a+c,0)*b.hop;});}
const tot=per.reduce((a,p)=>a+p.e,0);return per.map((p,k)=>{if(!p.d.length)return null;const s=p.d.slice().sort((a,b)=>a-b);const D=s[Math.min(s.length-1,Math.floor(P*s.length))];const max=s[s.length-1];let n=0,g=[];if(D>=1)for(const q of p.segs){const b=turns(q.x,D/2);n+=b.length;for(let i=1;i<b.length;i++)g.push((b[i]-b[i-1])*q.hop/RATE);}g.sort((a,b)=>a-b);const mean=g.reduce((a,c)=>a+c,0)/g.length;const cv=Math.sqrt(g.reduce((a,c)=>a+(c-mean)**2,0)/g.length)/mean;return{band:NAMES[k],rel:db(p.e/tot),D,max,n,mean,cv};});}
function show(name,r){console.log(name.padEnd(30)+r.map(b=>!b||b.rel<-30?'    -     ':`${b.D.toFixed(1)}(${b.max.toFixed(0)})${b.D>=1&&b.n?`${b.n}x${b.n>1?b.mean.toFixed(2)+'s~'+b.cv.toFixed(1):''}`:''}[${b.rel.toFixed(0)}]`.padEnd(22)).join(' '));}
module.exports={measure,show,bands,dips,turns,NAMES};

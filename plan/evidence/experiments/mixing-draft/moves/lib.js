const fs=require('fs');
function fft(re,im){const n=re.length;for(let i=1,j=0;i<n;i++){let b=n>>1;for(;j&b;b>>=1)j^=b;j^=b;if(i<j){[re[i],re[j]]=[re[j],re[i]];[im[i],im[j]]=[im[j],im[i]];}}
for(let L=2;L<=n;L<<=1){const h=L>>1;let t=tw[L];if(!t){t=tw[L]=[new Float64Array(h),new Float64Array(h)];for(let k=0;k<h;k++){t[0][k]=Math.cos(-2*Math.PI*k/L);t[1][k]=Math.sin(-2*Math.PI*k/L);}}
for(let i=0;i<n;i+=L)for(let k=0;k<h;k++){const a=i+k,b=a+h,c=t[0][k],s=t[1][k],x=re[b]*c-im[b]*s,y=re[b]*s+im[b]*c;re[b]=re[a]-x;im[b]=im[a]-y;re[a]+=x;im[a]+=y;}}}
const tw={};
function load(p){const d=fs.readFileSync(p);let at=12,bits=24,fmt=1;while(d.toString('latin1',at,at+4)!='data'){if(d.toString('latin1',at,at+4)=='fmt '){bits=d.readUInt16LE(at+22);fmt=d.readUInt16LE(at+8);if(fmt==0xfffe)fmt=d.readUInt16LE(at+32);}const s=d.readUInt32LE(at+4);at+=8+s+s%2;}
at+=8;const B=bits/8,N=Math.floor((d.length-at)/(2*B)),L=new Float64Array(N),R=new Float64Array(N);for(let i=0;i<N;i++)for(let s=0;s<2;s++){const o=at+(2*i+s)*B;(s?R:L)[i]=fmt==3?d.readFloatLE(o):B==3?d.readIntLE(o,3)/8388608:d.readInt16LE(o)/32768;}return [L,R];}
// note.rs, Repeats
const RATE=48000,LOWEST=24,HIGHEST=5000,CLEAR=.9,NEARLY=.93,PLAIN=.7,FAINT=.001;
function top(al,from,to){let at=from;for(let i=from;i<to;i++)if(al[i]>=al[at])at=i;if(at==0||at+1>=al.length)return null;const b=al[at-1],t=al[at],a=al[at+1],bend=b-2*t+a;if(b>t||a>t||bend>=0)return null;const as=.5*(b-a)/bend;return[at+as,t-.25*(b-a)*as];}
function repeats(l,r){const W=l.length,m=a=>a.reduce((x,y)=>x+y,0)/W;const ml=m(l),mr=m(r),lev=[Float64Array.from(l,v=>v-ml),Float64Array.from(r,v=>v-mr)];const pw=i=>lev[0][i]**2+lev[1][i]**2;let E=0;for(let i=0;i<W;i++)E+=pw(i);if(E==0)return{E:0};
let n=1;while(n<W*1.5)n*=2;const sum=new Float64Array(n);for(const s of lev){const re=new Float64Array(n),im=new Float64Array(n);re.set(s);fft(re,im);for(let i=0;i<n;i++)sum[i]+=re[i]**2+im[i]**2;}const im=new Float64Array(n);fft(sum,im);
const al=new Float64Array(W>>1);let both=2*E;for(let k=0;k<al.length;k++){if(k>0)both-=pw(k-1)+pw(W-k);al[k]=both>E*1e-9?2*sum[k]/n/both:0;}
const tops=[];let at=al.findIndex(x=>x<0);if(at<0)return{E,why:'never below 0'};for(;;){let f=at;while(f<al.length&&!(al[f]>0))f++;if(f>=al.length)break;let t=f;while(t<al.length&&al[t]>0)t++;const x=top(al,f,t);if(x)tops.push(x);at=t;}
const best=Math.max(0,...tops.map(t=>t[1]));const fi=tops.find(t=>t[1]>=NEARLY*best);if(!fi)return{E,why:'no top'};const[first,alike]=fi;if(alike<CLEAR)return{E,why:'not alike '+alike.toFixed(2)};if(first<RATE/HIGHEST||first>RATE/LOWEST)return{E,why:'range'};
let p=first;for(let t=2;;t++){const near=t*p,f=Math.floor(near-first/4),to=Math.floor(near+first/4)+1;if(to>=al.length)break;const x=top(al,f,to);if(x&&x[1]>=CLEAR)p=x[0]/t;else break;}
const sh=share(lev,p,1),h=[2,3,4,5].map(k=>share(lev,p,k));const ok=sh>=PLAIN||(sh>=FAINT?h.some(x=>x>=FAINT):h.every(x=>x>=FAINT));
return{E,p,lev,alike,share1:sh,h,pitch:69+12*Math.log2(RATE/p/440),ok,why:ok?'':'share '+sh.toFixed(2)};}
function share(lev,p,k){const long=Math.floor(lev[0].length/p)*p,n=Math.floor(long);let w=0,s=[0,0,0,0];for(let i=0;i<n;i++){const f=.5-.5*Math.cos(2*Math.PI*i/long),c=f*Math.cos(2*Math.PI*k*i/p),d=f*Math.sin(2*Math.PI*k*i/p);w+=f*f*(lev[0][i]**2+lev[1][i]**2);s[0]+=c*lev[0][i];s[1]+=d*lev[0][i];s[2]+=c*lev[1][i];s[3]+=d*lev[1][i];}return s.reduce((a,x)=>a+x*x,0)*3/(long*w);}
function sines(sec,f){const N=Math.floor(sec*RATE),L=new Float64Array(N);let ph=0;for(let i=0;i<N;i++){const t=i/RATE;L[i]=f(t);}return[L,L];}
module.exports={fft,load,repeats,share,RATE,sines,CLEAR};

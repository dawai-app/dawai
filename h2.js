const {wav}=require('./hits.js');
function fftn(n){ // Bluestein-free: zero-pad to pow2 is a different grid, so use a direct mixed radix recursion
 const cs=[...Array(n)].map((_,i)=>Math.cos(2*Math.PI*i/n)),sn=[...Array(n)].map((_,i)=>-Math.sin(2*Math.PI*i/n));
 const f=[];let m=n;for(const p of [4,2,3,5,7])while(m%p==0){f.push(p);m/=p}while(m>1){let p=11;while(m%p)p++;f.push(p);m/=p}
 function rec(re,im,off,st,len,or,oi,oo,d){if(len==1){or[oo]=re[off];oi[oo]=im[off];return}const p=f[d],L=len/p;for(let k=0;k<p;k++)rec(re,im,off+k*st,st*p,L,or,oi,oo+k*L,d+1);
  const tr=new Float64Array(p),ti=new Float64Array(p),sc=n/len;for(let j=0;j<L;j++){for(let k=0;k<p;k++){const w=(j*k*sc)%n,a=or[oo+k*L+j],b=oi[oo+k*L+j];tr[k]=a*cs[w]-b*sn[w];ti[k]=a*sn[w]+b*cs[w]}
   for(let q=0;q<p;q++){let a=0,b=0;for(let k=0;k<p;k++){const w=(k*q*(n/p))%n;a+=tr[k]*cs[w]-ti[k]*sn[w];b+=tr[k]*sn[w]+ti[k]*cs[w]}or[oo+q*L+j]=a;oi[oo+q*L+j]=b}}}
 return(re,im,or,oi)=>rec(re,im,0,1,n,or,oi,0,0)}
const cache={};
const W=+(process.env.W||1),EDGE=[];for(let f=1;f<400;f=Math.max(f+W,Math.round(f*2**(1/3))))EDGE.push(f);// in 50 Hz steps; low ones are 1 step wide
const D={need:1.0,ceil:.06,ahead:10,cap:12,slack:1.5,back:4,med:1.5};
function levels(s){const R=s.R,n=s[0].length,W=2*Math.round(R/100),fft=cache[W]??=fftn(W);
 const T=Math.ceil(n/R*200)+4,E=[],re=new Float64Array(W),im=new Float64Array(W),or=new Float64Array(W),oi=new Float64Array(W);
 const win=[...Array(W)].map((_,i)=>.5-.5*Math.cos(2*Math.PI*i/W)),bw=R/W;
 for(let t=0;t<T;t++){const e=new Float64Array(EDGE.length-1),end=Math.round((t+1)*R/200);
  for(let i=0;i<W;i++){const j=end-W+i;re[i]=(s[0][j]||0)*win[i];im[i]=(s[1][j]||0)*win[i]}
  fft(re,im,or,oi);// both sides at once here: energy L+R from the pair k and W-k
  for(let b=0;b<e.length;b++)for(let k=EDGE[b];k<EDGE[b+1]&&k<W/2;k++)e[b]+=(or[k]**2+oi[k]**2+or[W-k]**2+oi[W-k]**2)/2;
  E.push(e)}
 return E}
function novelty(E,o){const T=E.length,B=E[0].length;let top=0;for(const e of E){top=Math.max(top,e.reduce((a,b)=>a+b))}
 const fl=new Float64Array(T);
 for(let b=0;b<B;b++)for(let t=0;t<T;t++){let c=0;for(let k=0;k<=o.ahead&&t+k<T;k++)c=Math.max(c,E[t+k][b]);
  const f=top*1e-6+c*o.ceil,L=x=>10*Math.log10(x+f);let was=0;for(let k=1;k<=o.back;k++)if(t-k>=0)was=Math.max(was,E[t-k][b]);
  fl[t]+=Math.min(o.cap,Math.max(0,L(E[t][b])-L(was)-o.slack))/B}
 return fl}
function tops(fl,o){const out=[],T=fl.length;for(let t=0;t<T;t++){let mx=0,loc=[];for(let k=-5;k<=5;k++){const x=fl[t+k]||0;if(k<0?x>=fl[t]:x>fl[t])mx=1}if(mx||fl[t]<o.need)continue;for(let k=-30;k<=30;k++)if(fl[t+k]!=null)loc.push(fl[t+k]);loc.sort((a,b)=>a-b);if(fl[t]<o.need+o.med*loc[loc.length>>1])continue;out.push(t)}return out}
module.exports={levels,novelty,tops,D,EDGE,wav};

// crates/measure/src/hits.rs at b49ce92, in plain JavaScript, with places to try changes (`O`). Scratch.
'use strict';
const TAU=2*Math.PI,db=x=>10*Math.log10(x),FLOOR=1e-6,CLEAR=.25,SILENT=.001;
const APART=30;
function fft(n){ // any length of small primes; complex in, power out of both sides together
  const fac=[];let m=n;for(const p of [4,2,3,5,7,11,13])while(m%p===0){fac.push(p);m/=p}if(m>1)fac.push(m);
  const cs=new Float64Array(n),sn=new Float64Array(n);for(let i=0;i<n;i++){cs[i]=Math.cos(TAU*i/n);sn[i]=-Math.sin(TAU*i/n)}
  const tr=new Float64Array(64),ti=new Float64Array(64);
  const go=(ir,ii,io,is,or,oi,oo,n1,f)=>{
    if(n1===1){or[oo]=ir[io];oi[oo]=ii[io];return}
    const p=fac[f],q=n1/p;for(let r=0;r<p;r++)go(ir,ii,io+r*is,is*p,or,oi,oo+r*q,q,f+1);
    const st=n/n1;for(let k=0;k<q;k++){
      for(let r=0;r<p;r++){const a=or[oo+r*q+k],b=oi[oo+r*q+k],w=(r*k*st)%n;tr[r]=a*cs[w]-b*sn[w];ti[r]=a*sn[w]+b*cs[w]}
      for(let j=0;j<p;j++){let a=0,b=0;for(let r=0;r<p;r++){const w=(j*r*q*st)%n;a+=tr[r]*cs[w]-ti[r]*sn[w];b+=tr[r]*sn[w]+ti[r]*cs[w]}or[oo+j*q+k]=a;oi[oo+j*q+k]=b}}};
  const or=new Float64Array(n),oi=new Float64Array(n);
  return (re,im)=>{go(re,im,0,1,or,oi,0,n,0);return[or,oi]};
}
const mean=(a)=>{let s=0;for(const x of a)s+=x;return s/Math.max(a.length,1)};
const max0=(a,f=0)=>{for(const x of a)if(x>f)f=x;return f};
const frameOf=(p,r)=>Math.floor(p*r/2000),pieceFrom=(f,r)=>Math.ceil(f*2000/r);
function already(rate,L,R){const e=p=>{const n=Math.min(frameOf(p,rate),L.length);let s=0;for(let i=0;i<n;i++)s+=L[i]*L[i]+R[i]*R[i];return s/Math.max(2*n,1)};return e(4)>.08*e(40)}
function pieces(rate,L,R,a,b,hz){const f=1-Math.exp(-TAU*hz/rate),n=L.length,st=Math.min(frameOf(a,rate),n),out=[];
  let sl=st<n?L[st]:0,sr=st<n?R[st]:0,tl=0,tr=0;
  for(let p=a;p<b;p++){const i0=frameOf(p,rate),i1=Math.min(frameOf(p+1,rate),n);if(i0>=i1)break;let s=0;
    for(let i=i0;i<i1;i++){sl+=f*(L[i]-sl);let h=L[i]-sl;tl+=f*(h-tl);s+=(h-tl)**2;sr+=f*(R[i]-sr);h=R[i]-sr;tr+=f*(h-tr);s+=(h-tr)**2}
    out.push(s/(i1-i0))}return out}
const AFTER=4,BEFORE=16,BACK=44,LEAST=5,NEARLY=.7;
function begins(rate,L,R,f0,f1,loud,looks){
  const n0=pieceFrom(f0,rate),n1=pieceFrom(f1,rate),first=Math.max(0,n0-BACK-16),early=n0<BACK;
  let last=n1+AFTER;if(early)last=Math.max(last,200);
  const floor=loud*loud*FLOOR,on=early&&already(rate,L,R);let best=null;
  for(const hz of looks){const e=pieces(rate,L,R,first,last,hz);let settled=0;
    if(on){const from=Math.min(100,Math.floor(e.length*3/4));settled=mean(e.slice(from,Math.min(e.length,200)))}
    const at=p=>{const i=p-first;return floor+(i>=0&&i<e.length?e[i]:p<0?settled:0)};
    const after=p=>{let s=0;for(let i=0;i<AFTER;i++)s+=at(p+i);return s/AFTER},before=p=>{let s=0;for(let i=1;i<=BEFORE;i++)s+=at(p-i);return s/BEFORE};
    const rises=[];for(let p=n0;p<n1;p++)rises.push(db(after(p)/before(p)));
    const most=max0(rises);if(most<LEAST)continue;
    let top=0;while(top<rises.length&&rises[top]<NEARLY*most)top++;while(top+1<rises.length&&rises[top+1]>rises[top])top++;
    const s=n0+top,low=before(s),high=after(s);let p=Math.max(s-AFTER,0);while(p<s&&at(p)<low+.15*(high-low))p++;
    let rec=0;for(let i=6;i<=BACK;i++)rec=Math.max(rec,after(s-i));
    const b={frame:frameOf(p,rate),out:db(high/rec),rise:most,hz};
    const better=!best||(b.frame<best[1].frame?most>best[0]*NEARLY:most*NEARLY>best[0]);
    if(better)best=[most,b]}
  return best&&best[1]}
const STEP=10,WB=8,WA=14,SOON=.06,CF=1.5,CT=12,ARR=6.3,GROWS=1.6,NEAR=5;
function bandsOf(len){const b=[];let from=1;for(;;){const to=Math.max(from+2,Math.round(from*2**(1/3)));if(to>Math.min(len/2,400))return b;b.push([from,to]);from=to}}
class Windows{constructor(rate,L,R){this.rate=rate;const len=2*Math.ceil(rate/100),bands=this.bands=bandsOf(len),F=fft(len);
    const fade=Float64Array.from({length:len},(_,i)=>.5-.5*Math.cos(TAU*i/len)),re=new Float64Array(len),im=new Float64Array(len);this.e=[];
    for(;;){const end=frameOf((this.e.length+1)*STEP,rate);if(end>L.length)break;for(let i=0;i<len;i++){const j=end-len+i;re[i]=j<0?0:L[j]*fade[i];im[i]=j<0?0:R[j]*fade[i]}
      const [a,b]=F(re,im);const pw=k=>{const m=(len-k)%len;return a[k]*a[k]+b[k]*b[k]+a[m]*a[m]+b[m]*b[m]};
      this.e.push(Float64Array.from(bands,([x,y])=>{let s=0;for(let k=x;k<y;k++)s+=pw(k);return s}))}
    this.earlier=new Float64Array(bands.length);
    if(this.e.length&&already(rate,L,R)){const s=this.e.slice(Math.min(12,this.e.length-1),Math.min(20,this.e.length));for(let b=0;b<bands.length;b++)this.earlier[b]=mean(s.map(w=>w[b]))}
    this.all=this.e.map(w=>w.reduce((a,b)=>a+b,0));this.fl=max0(this.all)*FLOOR}
  before(w,b){let m=w<WB?this.earlier[b]:0;for(let i=Math.max(0,w-WB);i<w;i++)m=Math.max(m,this.e[i][b]);return m}
  jumps(){const n=this.e.length,B=this.bands.length,f=this.fl;return this.e.map((_,at)=>{if(!(f>0))return 0;let s=0;for(let b=0;b<B;b++){let soon=0;for(let i=at;i<Math.min(n,at+WA+1);i++)soon=Math.max(soon,this.e[i][b]);const q=f+SOON*soon;s+=Math.min(CT,Math.max(0,db((this.e[at][b]+q)/(this.before(at,b)+q))-CF))}return s/B})}
  steps(f){return Math.floor(f*200/this.rate)} nearest(f){return Math.ceil(Math.floor(f*400/this.rate)/2)}
  noSwells(bs,sw){const kept=[],A=this.all;for(const b of bs.slice().reverse()){const first=Math.min(this.nearest(b.frame)+3,A.length-1),k=kept[kept.length-1],next=k?Math.max(0,this.steps(k.frame)-1):A.length,until=Math.min(next,first+16,A.length-1);
      const most=max0(A.slice(first,until+1),A[first]);const rec=A.slice(Math.max(0,first-24),Math.max(0,first+1-7));
      if(rec.some(a=>a>A[first])||(b.out>=db(most/A[first])&&!(sw&&sw(b,k?Math.floor(k.frame*2000/this.rate):1e9))))kept.push(b)}return kept.reverse()}
  loudestAfter(w){const a=this.all.slice(w,w+7),m=max0(a);let h=0;while(h<a.length&&a[h]<.5*m)h++;const end=(w+h+1)*STEP;return[frameOf(Math.max(0,end-40),this.rate),frameOf(end,this.rate)]}
  arrives(f){const A=this.all,first=Math.min(this.nearest(f)+4,A.length-1),b=max0(A.slice(Math.max(0,first-12),Math.max(0,first-4)),this.fl),a=max0(A.slice(first,first+17),this.fl);return A[first]>ARR*b&&a<GROWS*A[first]}}
// `O.veto(begin, windows, rate, L, R)`: true for one that isn't a hit after all.
function hits(rate,L,R,O={}){let loud=0;for(let i=0;i<L.length;i++)loud=Math.max(loud,Math.abs(L[i]),Math.abs(R[i]));if(loud<=SILENT)return[];
  const w=new Windows(rate,L,R),j=w.jumps(),tops=[];
  for(let at=0;at<j.length;at++){if(!(j[at]>0&&j[at]>=CLEAR))continue;let ok=true;for(let i=Math.max(0,at-NEAR);i<at;i++)if(!(j[i]<j[at]))ok=false;for(let i=at+1;i<=Math.min(j.length-1,at+NEAR);i++)if(!(j[i]<=j[at]))ok=false;if(ok)tops.push(at)}
  const veto=b=>O.veto&&O.veto(b,w,rate,L,R,loud);
  let bs=[];for(const t of tops){const end=(t+1)*STEP,b=begins(rate,L,R,frameOf(Math.max(0,end-60),rate),frameOf(end+2,rate),loud,[800,5000]);if(b){b.jump=j[t];b.top=t;if(!veto(b))bs.push(b)}}
  bs.sort((a,b)=>a.frame-b.frame);const dd=[];for(const b of bs)if(!dd.length||(b.frame-dd[dd.length-1].frame)*1000>=APART*rate)dd.push(b);
  let kept=w.noSwells(dd,O.swells&&((b,n)=>O.swells(b,n,rate,L,R)));const close=Math.floor(APART*rate/1000);
  for(const t of tops){const [a,b]=w.loudestAfter(t),f=begins(rate,L,R,a,b,loud,[100]);if(f&&w.arrives(f.frame)&&!veto(Object.assign(f,{low:true,jump:j[t],top:t}))&&kept.every(k=>Math.abs(k.frame-f.frame)>=close))kept.push(f)}
  return kept.sort((a,b)=>a.frame-b.frame)}
module.exports={hits,Windows,begins,pieces,frameOf,db,max0,mean,TAU};

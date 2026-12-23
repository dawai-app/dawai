const {levels,EDGE}=require('./h2.js');
const D={need:.25,ceil:.06,ahead:10,cap:12,slack:1.5,back:8,med:1.5,hz:800};
function loudAtOnce(s){const P=Math.round(s.R/500),pw=(a,b)=>{let p=0;for(const c of s)for(let i=a;i<b;i++)p+=(c[i]||0)**2;return p/(b-a)};return pw(0,P)>.08*pw(0,10*P)}
function past(s,E,o){const B=E[0].length,r=new Float64Array(B);if(loudAtOnce(s)){let n=0;for(let t=12;t<20&&t<E.length;t++,n++)for(let b=0;b<B;b++)r[b]+=E[t][b];for(let b=0;b<B;b++)r[b]/=n||1}return r}
function novelty(s,E,o){const T=E.length,B=E[0].length;let top=0;for(const e of E)top=Math.max(top,e.reduce((a,b)=>a+b));const p=past(s,E,o);
 const fl=new Float64Array(T);if(!top)return fl;
 for(let b=0;b<B;b++)for(let t=0;t<T;t++){let c=0;for(let k=0;k<=o.ahead&&t+k<T;k++)c=Math.max(c,E[t+k][b]);
  const f=top*1e-6+c*o.ceil,L=x=>10*Math.log10(x+f);let was=0;for(let k=1;k<=o.back;k++)was=Math.max(was,t-k>=0?E[t-k][b]:p[b]);
  fl[t]+=Math.min(o.cap,Math.max(0,L(E[t][b])-L(was)-o.slack))/B}
 return fl}
function pieces(s,o){const R=s.R,n=s[0].length,P=R/2000,q=new Float64Array(Math.ceil(n/P)+1),a=1-Math.exp(-2*Math.PI*o.hz/R);
 for(const c of s){let lp=c[0];for(let i=0;i<n;i++){lp+=a*(c[i]-lp);q[Math.floor(i/P)]+=(c[i]-lp)**2/P}}return q}
function find(s,o={},E=levels(s)){o={...D,...o};if(o.end)E=E.slice(0,Math.floor(s[0].length/s.R*200));const fl=novelty(s,E,o),T=Math.min(fl.length,o.end?Math.floor(s[0].length/s.R*200):1e9),q=pieces(s,o);let top=0;for(const x of q)top=Math.max(top,x);const out=[];
 for(let t=0;t<T;t++){let no=fl[t]<o.need;for(let k=1;k<=5&&!no;k++)no=(fl[t-k]||0)>=fl[t]||(fl[t+k]||0)>fl[t];if(no)continue;
  if(o.med){const loc=[...fl.slice(Math.max(0,t-30),t+31)].sort((a,b)=>a-b);if(fl[t]<o.need+o.med*loc[loc.length>>1])continue}
  const end=(t+1)*10,at=(o.place||place)(q,end-(o.from??46),end+(o.to??2),top,o);if(at!=null)out.push({at:(at.i??at)/2000,s:fl[t],stands:at.g})}
 out.sort((a,b)=>a.at-b.at);let r=[];for(const h of out)if(!r.length||h.at-r[r.length-1].at>=.03)r.push(h);
 if(o.grow!=null){const sum=E.map(e=>e.reduce((a,b)=>a+b));const keep=[];for(let j=r.length-1;j>=0;j--){const h=r[j],nx=keep.length?Math.floor(keep[0].at*200)-1:1e9,t=Math.min(sum.length-1,Math.round(h.at*200)+3),to=Math.min(t+(o.growms||16),nx,sum.length-1);let m=0;for(let k=t;k<=to;k++)m=Math.max(m,sum[k]);h.g=m?10*Math.log10(m/(sum[t]+1e-30)):0;let was=0;for(let k=t-24;k<=t-7;k++)was=Math.max(was,sum[k]||0);if(h.stands-h.g>=o.grow||was>sum[t]*(o.wasx||1))keep.unshift(h);else if(o.drop)o.drop.push(h)}r=keep}
 return r}
function place(q,from,to,top,o){let best=0,bi=null;const Q=i=>(i<0?0:q[i]||0)+top*1e-6;for(let i=Math.max(0,from);i<to;i++){let a=0,b=0;for(let k=0;k<4;k++){a+=Q(i-1-k);b+=Q(i+k)}const r=Math.log(b/a)*Math.sqrt(b);if(r>best){best=r;bi=i}}return bi}
function score(s,h){const used=new Set(),off=[],miss=[];for(const t of s.truth){let bi=-1,bd=.025;h.forEach((x,i)=>{const d=Math.abs(x.at-t);if(d<bd&&!used.has(i)){bd=d;bi=i}});if(bi<0)miss.push(t);else{used.add(bi);off.push([(h[bi].at-t)*1000,t])}}
 const e=h.filter((_,i)=>!used.has(i));off.sort((a,b)=>a[0]-b[0]);const st=s.step?t=>((t-(s.t0??(s.truth[0]||0)))/s.step/4).toFixed(2):t=>t.toFixed(3);
 return {n:s.truth.length,right:off.length,extra:e.map(x=>st(x.at)+'('+x.s.toFixed(2)+')'),off:off.map(x=>x[0]),bad:off.filter(x=>Math.abs(x[0])>1.5).map(x=>x[0].toFixed(1)+'@'+st(x[1])),miss:miss.map(st)}}
module.exports={loudAtOnce,find,score,novelty,pieces,place,D,levels};
if(require.main===module){const L=require('./nov.js');const g=60/126;
 for(const a of (process.argv.slice(2).length?process.argv.slice(2):['{}'])){console.log(a);for(const [n,s,E] of L){const r=score(s,find(s,eval('('+a+')'),E));console.log(n.padEnd(13),`${r.right}/${r.n} extra ${r.extra.length} ${r.extra.slice(0,5).join(' ')} | off ${r.off.length?[r.off[0],r.off[r.off.length>>1],r.off[r.off.length-1]].map(x=>x.toFixed(1)).join('/'):''} | bad ${r.bad.slice(0,14).join(' ')} | missed ${r.miss.slice(0,9).join(' ')}`)}}}

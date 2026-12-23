const fs=require('fs'),R=48000,N=1024,H=240;
function wav(f){const d=fs.readFileSync(f),bits=d.readUInt16LE(34),by=bits/8,b=d.subarray(44),n=Math.floor(b.length/by/2),o=[new Float32Array(n),new Float32Array(n)];for(let i=0;i<n;i++)for(let c=0;c<2;c++)o[c][i]=b.readIntLE((i*2+c)*by,by)/2**(bits-1);return o}
function fft(re,im){const n=re.length;for(let i=1,j=0;i<n;i++){let b=n>>1;for(;j&b;b>>=1)j^=b;j^=b;if(i<j){[re[i],re[j]]=[re[j],re[i]];[im[i],im[j]]=[im[j],im[i]]}}for(let l=2;l<=n;l<<=1){const a=-2*Math.PI/l;for(let k=0;k<l/2;k++){const c=Math.cos(a*k),s=Math.sin(a*k);for(let i=k;i<n;i+=l){const j=i+l/2,x=re[j]*c-im[j]*s,y=re[j]*s+im[j]*c;re[j]=re[i]-x;im[j]=im[i]-y;re[i]+=x;im[i]+=y}}}}
const win=Float64Array.from({length:N},(_,i)=>.5-.5*Math.cos(2*Math.PI*(i+.5)/N));
const edges=[];for(let f=60;f<19000;f*=2**(1/3))edges.push(Math.max(1,Math.round(f*N/R)));const bands=[...new Set(edges)];
function find(s,o={}){const need=o.need??.9;const n=s[0].length;let top=0;for(const c of s)for(const x of c)top=Math.max(top,Math.abs(x));if(top<.001)return[];
 const frames=Math.ceil(n/H)+4,B=bands.length-1,L=[];
 for(let t=0;t<frames;t++){const e=new Float64Array(B);for(const c of s){const re=new Float64Array(N),im=new Float64Array(N);for(let i=0;i<N;i++)re[i]=(c[t*H-N+i+H]||0)*win[i]/top;fft(re,im);for(let b=0;b<B;b++)for(let k=bands[b];k<Math.max(bands[b]+1,bands[b+1]);k++)e[b]+=re[k]**2+im[k]**2}L.push(e.map(x=>10*Math.log10(x/N+1e-6)))}
 // how many bands jump, by how much: dB over the last 20 ms, each band counts for at most 12
 const fl=L.map((e,t)=>{let sum=0;for(let b=0;b<B;b++){let was=-60;for(let k=1;k<=4;k++)was=Math.max(was,t-k>=0?L[t-k][b]:-60);sum+=Math.min(12,Math.max(0,e[b]-was-1.5))}return sum/B});
 const out=[];for(let t=0;t<frames;t++){let mx=0,loc=[];for(let k=-6;k<=6;k++)mx=Math.max(mx,fl[t+k]||0);if(fl[t]<mx||fl[t]<need)continue;for(let k=-30;k<=30;k++)if(fl[t+k]!=null)loc.push(fl[t+k]);loc.sort((a,b)=>a-b);if(fl[t]<need+loc[loc.length>>1]*1.5)continue;
  // the exact place: 1 ms pieces of the differenced sound, where the steepest rise begins
  const end=t*H+H,from=Math.max(0,end-N-240),P=24,q=[];for(let i=from;i<Math.min(n,end+480);i+=P){let p=0;for(const c of s)for(let k=0;k<P;k++){const x=(c[i+k]||0)-.9*(c[i+k-1]||0);p+=x*x}q.push(p/P/top/top+1e-9)}
  let best=0,bi=0;for(let i=4;i<q.length;i++){let a=0,b=0;for(let k=0;k<4;k++){a+=q[i-1-k];b+=q[i+k]||0}const r=Math.log(b/a)*Math.sqrt(b);if(r>best){best=r;bi=i}}
  let i=bi;out.push({at:from+i*P,s:fl[t]})}
 const r=[];for(const h of out)if(!r.length||h.at-r[r.length-1].at>.03*R)r.push(h);return r}
module.exports={find,wav,R};
if(require.main===module){const g=R*60/126;const beat=(from,to,l)=>{const r=[];for(let b=from;b<to;b+=4)for(const x of l)r.push((b+x)*g);return r};
 const six=[...Array(16).keys()].map(i=>i/4);const part=(s,a,b)=>s.map(c=>c.slice(Math.round(a*g),Math.round(b*g)));
 const test=(name,s,truth,o)=>{const t0=Date.now(),h=find(s,o);let used=new Set(),off=[],miss=[];for(const t of truth){let bi=-1,bd=.025*R;h.forEach((x,i)=>{const d=Math.abs(x.at-t);if(d<bd&&!used.has(i)){bd=d;bi=i}});if(bi<0)miss.push((t/g).toFixed(2));else{used.add(bi);off.push((h[bi].at-t)/48)}}off.sort((a,b)=>a-b);console.log(name.padEnd(34),`true ${truth.length} found ${h.length} right ${off.length} extra ${h.length-off.length}`,off.length?`off ms: ${off[0].toFixed(1)} / ${off[off.length>>1].toFixed(1)} / ${off[off.length-1].toFixed(1)}`:'',miss.length?'missed '+miss.slice(0,8).join(' '):'',Date.now()-t0+'ms')};
 const old=wav('first-song.wav');
 test('the drums alone, model',part(wav('old-Drums.wav'),8,24),beat(0,16,six).slice(0));
 test('kick alone, model',part(wav('old-Kick.wav'),0,16),beat(0,16,[0,1,2,3]));
 test('whole mix as heard, 8-24',part(old,8,24),beat(0,16,six));
 test('whole mix as heard, 32-48',part(old,32,48),beat(0,16,six));
 test('kick and bass only, 0-8',part(old,0,8),[...beat(0,8,[0,1,2,3]),...[.5,.75,1.5,2.75,3.5,4.5,4.75,5.5,6.75,7.5].map(b=>b*g)]);
 const chord=(att,det)=>{const n=4*R,o=[new Float32Array(n),new Float32Array(n)];for(const p of [57,60,64,67])for(const [c,d] of [[0,-det],[1,det]]){let t=Math.random();const hz=440*2**((p+d-69)/12);for(let i=0;i<n;i++){t=(t+hz/R)%1;const e=Math.min(1,i/R/att);o[c][i]+=(t*2-1)*.1*e}}return o};
 test('held chord, 5 ms start',chord(.005,.07),[0]);test('held chord, slow 400 ms',chord(.4,.07),[]);
 const q=part(old,8,24).map(c=>c.map(x=>x*.05));test('the mix, 26 dB down',q,beat(0,16,six));
}

// An echo that counts its distance in beats, in blocks of 32 as the engine runs it. Two ways: Slide and Fade.
const R=48000,B=32,PI2=Math.PI*2;
const bpmAt=(b,g)=>b<=g.at?g.from:b>=g.at+g.long?g.to:g.from+(g.to-g.from)*(b-g.at)/g.long; // straight against beats
// the song's beat at each block, exactly enough: small steps
function clock(sec,g){const n=Math.ceil(sec*R/B),beat=new Float64Array(n+1);for(let k=0;k<n;k++){let b=beat[k];for(let j=0;j<4;j++)b+=bpmAt(b+bpmAt(b,g)/60*B/R/8,g)/60*B/R/4;beat[k+1]=b}return beat}
const smooth=(a,b,c,d,t)=>{const p=(c-a)/2,q=(d-b)/2;return ((2*b-2*c+p+q)*t+(-3*b+3*c-2*p-q))*t*t+p*t+b};
// opt: way slide|fade|jump|now (jump: distance simply set, now: time/tempo right now), time(beat)->beats, back 0..1, cap beats a beat, wait, fadeMs
function echo(x,beat,o){const n=x.length,wet=new Float64Array(n),L=new Float64Array(n),dist=new Float64Array(n);let T=o.time(0),ptr=0,cur=null,next=null,f=0,since=1e9,fades=0;const cap=o.cap??.5,fl=Math.round((o.fadeMs??40)*R/1000);
 const read=(i,d)=>{const at=i-d,w=Math.floor(at),t=at-w;return at<1?0:smooth(L[w-1]||0,L[w]||0,L[w+1]||0,L[w+2]||0,t)};
 for(let i=0;i<n;i++){const k=i>>5,each=(beat[k+1]-beat[k])/B,now=beat[k]+each*(i-k*B),want=o.time(now);
  if(o.way==='slide'){const step=Math.max(-cap,Math.min(cap,(want-T)*(o.soft??8)))*each;T+=step}else T=want;
  const goal=now-T;let d;if(goal<=0)d=T/(beat[1]/B);else{while(beat[ptr+1]<goal)ptr++;while(ptr>0&&beat[ptr]>goal)ptr--;d=i-(ptr*B+(goal-beat[ptr])/(beat[ptr+1]-beat[ptr])*B)}
  if(o.way==='now')d=T/each;let y;
  if(o.way==='fade'){if(cur===null)cur=d;since++;if(next===null&&Math.abs(d-cur)>(o.off??.0005)*R&&since>(o.wait??.5)*Math.min(T,1)/each){next=d;f=0;fades++;since=0}
   if(next!==null){f+=1/fl;const g=.5-.5*Math.cos(Math.PI*Math.min(1,f));y=read(i,cur)*(1-g)+read(i,next)*g;if(f>=1){cur=next;next=null}}else y=read(i,cur);dist[i]=next??cur}else{y=read(i,d);dist[i]=d}
  L[i]=x[i]+y*o.back;wet[i]=y}
 return {wet,dist,fades}}
// what a click has and a low tone hasn't: the loudest 2 ms above 5 kHz, in dB against the tone's own top
function click(y,a,b){const w=PI2*5000/R,c=Math.cos(w),al=Math.sin(w)/2/.7071,n0=1+al,b0=(1+c)/2/n0,b1=-(1+c)/n0,a1=-2*c/n0,a2=(1-al)/n0;let s=y;for(let p=0;p<2;p++){const o=new Float64Array(s.length);let x1=0,x2=0,y1=0,y2=0;for(let i=0;i<s.length;i++){const v=b0*s[i]+b1*x1+b0*x2-a1*y1-a2*y2;x2=x1;x1=s[i];y2=y1;y1=v;o[i]=v}s=o}let m=0;for(let i=a;i+96<b;i+=48){let e=0;for(let k=0;k<96;k++)e+=s[i+k]**2;m=Math.max(m,e/96)}return 10*Math.log10(m+1e-14)}
module.exports={R,B,clock,echo,click,bpmAt};
if(require.main===module){
 console.log('— How far one repeat bends, 0.75 beats, 126 to 96, cents (first / middle / last moment of the glide), and by the 5th repeat');
 for(const bars of [1,4,8]){const g={at:0,long:bars*4,from:126,to:96},r=(b,n)=>1200*Math.log2(bpmAt(b,g)/bpmAt(b-.75*n,g));const L=bars*4;console.log(`${bars} bars, ${(()=>{let t=0;for(let b=0;b<L;b+=.001)t+=.001*60/bpmAt(b,g);return t.toFixed(1)})()} s: 1st ${[.75,L/2,L].map(b=>r(b,1).toFixed(0)).join(' / ')}   5th ${[Math.min(L,3.75),L].map(b=>r(b,5).toFixed(0)).join(' / ')}`)}
 console.log('most of all, a sound from before the glide still ringing after it:',(1200*Math.log2(96/126)).toFixed(0));
 const tone=n=>Float64Array.from({length:n},(_,i)=>.5*Math.sin(PI2*97*i/R)*Math.min(1,i/9600));
 const glides=[['126 to 96 over 1 bar',{at:8,long:4,from:126,to:96}],['126 to 96 over 8 bars',{at:8,long:32,from:126,to:96}],['96 to 126 over 1 bar',{at:8,long:4,from:96,to:126}],['126 to 96 at once',{at:8,long:.001,from:126,to:96}]];
 const still={at:0,long:1,from:126,to:126};
 console.log('\n— Clicks: the loudest 2 ms above 5 kHz (dB). Steady tone of 97 Hz, repeats 60 %');
 const T=()=>.75;for(const [n,g] of [['no change',still],...glides]){const beat=clock(24,g),x=tone(24*R);console.log(n.padEnd(24),['slide','fade','now'].map(w=>{const e=echo(x,beat,{way:w,time:T,back:.6});return w+' '+click(e.wet,3*R,23*R).toFixed(0)+(w==='fade'?` (${e.fades} fades)`:'')}).join('   '))}
 for(const [n,a,b] of [['time 0.25 to 1',.25,1],['time 1 to 0.25',1,.25],['time 0.75 to 0.5',.75,.5]]){const beat=clock(24,still),x=tone(24*R);const time=q=>q<16?a:q<16.042?a*(b/a)**((q-16)/.042):b;const at=16/2.1*R;console.log(n.padEnd(24),['slide','fade','jump'].map(w=>{const e=echo(x,beat,{way:w,time,back:.6});let t=0;for(let i=at|0;i<e.dist.length;i++)if(Math.abs(e.dist[i]/R*2.1-b)>.01)t=i;let lo=0,hi=0;for(let i=(at|0)+480;i<Math.min(e.dist.length,t+4800);i++){const c=1200*Math.log2(Math.max(.01,1-(e.dist[i]-e.dist[i-1])));lo=Math.min(lo,c);hi=Math.max(hi,c)}return `${w} ${click(e.wet,3*R,23*R).toFixed(0)}`+(w==='slide'?` (there in ${((t-at)/R*2.1).toFixed(1)} beats, bends ${lo.toFixed(0)} to +${hi.toFixed(0)} cents)`:'')}).join('   '))}
}

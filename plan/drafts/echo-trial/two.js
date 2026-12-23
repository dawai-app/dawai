// The chief architect's distance (time / tempo, a straight line between the ends of blocks) beside counting beats.
const {R,B,clock,click,bpmAt}=require('./echo.js');
const smooth=(a,b,c,d,t)=>{const p=(c-a)/2,q=(d-b)/2;return ((2*b-2*c+p+q)*t+(-3*b+3*c-2*p-q))*t*t+p*t+b};
// way: line (T/each, straight between blocks), count. onStep: bend | fade (a step of over 1 % in one block)
function run(x,beat,{way,onStep='bend',motion='slide',time=()=>.75,back=.6,cap=1/3,fadeMs=40,limit=1/3}){const n=x.length,L=new Float64Array(n),wet=new Float64Array(n),D=new Float64Array(n);let T=time(0),Tnew=null,f=0,since=1e9,ptr=0,d0=null,stepK=-1,held=null,fades=0,was=null;const fl=fadeMs*R/1000;
 const read=(i,d)=>{const at=i-Math.max(1,d),w=Math.floor(at);return at<1?0:smooth(L[w-1]||0,L[w]||0,L[w+1]||0,L[w+2]||0,at-w)};
 for(let k=0;k<n>>5;k++){const each=(beat[k+1]-beat[k])/B,want=time(beat[k+1]);const stepped=was!==null&&Math.abs(each/was-1)>.01;
  if(stepped&&onStep==='fade'){if(held===null){held=D[k*B-1];f=0;fades++}stepK=k;Tnew=null;since=0}
  let end=T/each;if(d0===null)d0=end;
  for(let j=0;j<B;j++){const i=k*B+j,now=beat[k]+each*j;
   if(motion==='slide')T+=Math.max(-cap,Math.min(cap,(want-T)*8))*each;
   else{since++;if(Tnew===null&&held===null&&Math.abs(want-T)>1e-4&&since*each>Math.min(T,1)){Tnew=want;f=0;fades++;since=0}}
   const dist=T=>{if(way==='line'){const e=T/each;return d0+(e-d0)*(j+1)/B}const goal=now-T;if(stepK>=0&&goal<beat[stepK])return i-stepK*B+(beat[stepK]-goal)/each;if(goal<=0)return T/each;let p=ptr;while(beat[p+1]<goal)p++;while(p>0&&beat[p]>goal)p--;ptr=p;return i-(p*B+(goal-beat[p])/(beat[p+1]-beat[p])*B)};
   let d=dist(T),y=read(i,d);
   if(held!==null){f+=1/fl;const g=.5-.5*Math.cos(Math.PI*Math.min(1,f));y=read(i,held)*(1-g)+y*g;if(f>=1)held=null}
   else if(Tnew!==null){f+=1/fl;const g=.5-.5*Math.cos(Math.PI*Math.min(1,f));const d2=dist(Tnew);y=y*(1-g)+read(i,d2)*g;if(f>=1){T=Tnew;Tnew=null}}
   D[i]=d;L[i]=x[i]+y*back;wet[i]=y}
  d0=T/each;was=each}
 return {wet,D,fades}}
module.exports={run};
if(require.main===module){
const at=(beat,i)=>{const k=i>>5;return beat[k]+(beat[k+1]-beat[k])*(i/B-k)};
const G=[['still',{at:0,long:1,from:126,to:126}],['1 bar down',{at:8,long:4,from:126,to:96}],['4 bars down',{at:8,long:16,from:126,to:96}],['8 bars down',{at:8,long:32,from:126,to:96}],['1 bar up',{at:8,long:4,from:96,to:126}],['step down',{at:8,long:1e-4,from:126,to:96}],['step up 30',{at:8,long:1e-4,from:96,to:126}]];
const tone=Float64Array.from({length:24*R},(_,i)=>.5*Math.sin(2*Math.PI*97*i/R)*Math.min(1,i/9600));
const W=[['line',{way:'line'}],['count',{way:'count'}],['count, fade on a step',{way:'count',onStep:'fade',motion:'fade'}]];
for(const[n,g]of G){const beat=clock(25,g);const x=new Float64Array(24*R),tk=[];let b=2;for(let i=1;i<x.length-4;i++)if(at(beat,i)>=b){x[i]=1;tk.push(i);b+=1.3}
 console.log(n.padEnd(12),W.map(([w,o])=>{const e=run(x,beat,{...o,back:0});let worst=0,late=0;tk.forEach(i=>{const wt=at(beat,i)+.75;let j=i;while(j<x.length&&at(beat,j)<wt)j++;if(j>x.length-9000)return;let m=0,p=j;for(let k=j-5500;k<j+5500;k++)if(Math.abs(e.wet[k])>m){m=Math.abs(e.wet[k]);p=k}const o=(p-j)/48;if(Math.abs(o)>Math.abs(worst))worst=o});return `${w}: off by ${worst.toFixed(1)} ms, >5k ${click(run(tone,beat,o).wet,3*R,23*R).toFixed(0)}`}).join(' | '))}
const still=clock(25,G[0][1]);const lfo=q=>.75*2**(.5*Math.sin(2*Math.PI*q/2));
console.log('\ntime turned, at a steady tempo');for(const[n,t]of[['.25 to 1',q=>q<12?.25:1],['1 to .25',q=>q<12?1:.25],['dragged up and down',q=>q<12?.75:lfo(q)]])console.log(n.padEnd(22),['slide','fade'].map(m=>{const r=run(tone,still,{way:'count',motion:m,time:t});return m+' '+click(r.wet,3*R,23*R).toFixed(0)+(r.fades?` (${r.fades} fades)`:'')}).join('  '));
const c=(T,a,b,N)=>[T,N/2,N].map(q=>{const g={at:0,long:N,from:a,to:b};return (1200*Math.log2(bpmAt(q,g)/bpmAt(q-T,g))).toFixed(0)}).join(' / ');
console.log('\none beat, 120 to 90, cents: 1 bar',c(1,120,90,4),' 4 bars',c(1,120,90,16),' 8 bars',c(1,120,90,32))}

// Slices of a real drum loop and of a held chord. Three ways to end a slice: as now (stops dead), a 2 ms fade inside its
// end, and an overlap (2 ms past the end fading out, the next one fading in over the same 2 ms).
const {find,wav,R}=require('./hits.js');const M=2;
const F=n=>Array.from({length:n},(_,k)=>.5-.5*Math.cos(Math.PI*(k+1)/(n+1)));
const f2=F(96);
function chord(){const n=2*R,o=[new Float32Array(n),new Float32Array(n)];for(const p of [45,52,57,60])for(let i=0;i<n;i++){const hz=440*2**((p-69)/12);const x=((i*hz/R)%1*2-1)*.12;o[0][i]+=x;o[1][i]+=x}return o}
const g=R*60/126;const drums=wav('old-Drums.wav').map(c=>c.slice(8*g|0,16*g|0));const mix=wav('first-song.wav').map(c=>c.slice(8*g|0,16*g|0));
const slice=(x,a,b,way)=>{const n=x.length,past=way==='overlap'&&b<n?96:0,s=Array.from(x.slice(a,b+past));if(way==='inside'||(way==='overlap'&&b===n))for(let k=0;k<96;k++)s[s.length-96+k]*=1-f2[k];if(way==='overlap'){if(a>0)for(let k=0;k<96;k++)s[k]*=f2[k];if(past)for(let k=0;k<96;k++)s[b-a+k]*=1-f2[k]}return s};
const top=x=>x.reduce((m,v)=>Math.max(m,Math.abs(v)),0);
// a click: energy above 6 kHz in the 4 ms round the end, against the same just before it
const hp=(s,i)=>{let e=0;const y=s;for(let k=i-96;k<i+96;k++){const v=(y[k]||0)-2*(y[k-1]||0)+(y[k-2]||0);e+=v*v}return e/192};
for(const [name,s] of [['drums',drums],['whole mix',mix],['held chord',chord()]]){const x=s[0],n=x.length;
 for(const how of ['equal','hits']){let cuts=how==='equal'?[...Array(8).keys()].map(i=>Math.round(n*i/8)):find(s).map(h=>Math.max(0,h.at-96)).filter((v,i,a)=>!i||v>a[i-1]);if(!cuts.length||cuts[0]>0)cuts=[0,...cuts];if(cuts.length<2)continue;
  for(const way of ['now','inside','overlap']){const y=new Float64Array(n+200);let worst=0;cuts.forEach((a,i)=>{const b=cuts[i+1]??n;const sl=slice(x,a,b,way);sl.forEach((v,k)=>y[a+k]+=v);const alone=[...sl,...Array(300).fill(0)];const e=sl.length;worst=Math.max(worst,Math.abs(alone[e-1]))});
   let diff=0;for(let i=0;i<n-96;i++)diff=Math.max(diff,Math.abs(y[i]-x[i]));
   // Mono: the old one also fades over 5 ms once the next starts
   let mono=0;if(way==='overlap')for(const a of cuts.slice(1))for(let k=0;k<96;k++){const v=x[a+k]*(f2[k]+(1-f2[k])*(1-k/240));mono=Math.max(mono,Math.abs(v-x[a+k]))}
   // how much of a hit is lost in the first 2 ms of its slice, when the cut is 2 ms before it
   console.log(name.padEnd(11),how.padEnd(6),String(cuts.length).padStart(2),'slices',way.padEnd(8),'alone, step at the end',(worst/top(x)*100).toFixed(1).padStart(5)+'% of the loudest','| in a row, furthest from the original',(diff/top(x)*100).toFixed(2)+'%',way==='overlap'?'| the same in Mono '+(mono/top(x)*100).toFixed(2)+'%':'')}}}

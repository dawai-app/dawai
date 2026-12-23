// Slices through what a Notes box does: attack a straight 1 ms line, a stolen voice fades in 5 ms (Mono), release 20 ms.
// now = as in main; mine = 2 ms past the end fading out and the slice itself fading in; chief = 1 ms past the end, straight, no fade in.
const {find,wav,R}=require('./hits.js');const FALLS=+process.env.FALLS||6.9;
const S=n=>Array.from({length:n},(_,k)=>.5-.5*Math.cos(Math.PI*(k+1)/(n+1))),L=n=>Array.from({length:n},(_,k)=>(k+1)/n);
const g=R*60/126,cut=(f,a,b)=>wav(f).map(c=>c.slice(a*g|0,b*g|0));
function chord(){const n=2*R,o=new Float32Array(n);for(const p of [45,52,57,60])for(let i=0;i<n;i++){const hz=440*2**((p-69)/12);o[i]+=((i*hz/R)%1*2-1)*.12}return [o,o]}
const ways={now:{out:0,inn:null},mine:{out:96,inn:S(96),fo:S(96)},chief:{out:48,inn:null,fo:L(48)}};
function piece(x,a,b,w){const n=x.length,last=b>=n,p=last?0:w.out,s=Array.from(x.slice(a,b+p));if(w.inn&&a>0)w.inn.forEach((f,k)=>s[k]*=f);if(w.fo){const m=w.fo.length;for(let k=0;k<m;k++){const i=(last?b-a-m:b-a)+k;s[i]*=1-w.fo[k]}}return s}
const db=v=>(20*Math.log10(v)).toFixed(2);
const rms=(a,i,n)=>{let e=0;for(let k=0;k<n;k++)e+=(a[i+k]||0)**2;return Math.sqrt(e/n)};
for(const atk of [1,.1]){const rise=k=>Math.min(1,(k+1)/(atk*48));console.log('\nattack',atk,'ms');
for(const [name,s] of [['drums',cut('old-Drums.wav',8,16)],['whole mix',cut('first-song.wav',8,16)],['chord',chord()]]){const x=s[0],n=x.length;let top=0;for(const v of x)top=Math.max(top,Math.abs(v));
 for(const how of ['equal','hits']){const hits=find(s).map(h=>h.at);let cuts=how==='equal'?[...Array(8).keys()].map(i=>Math.round(n*i/8)):hits.map(h=>Math.max(0,h-96)).filter((v,i,a)=>!i||v>a[i-1]);if(!cuts.length||cuts[0]>0)cuts=[0,...cuts];
  for(const [wn,w] of Object.entries(ways)){const ps=cuts.map((a,i)=>piece(x,a,cuts[i+1]??n,w));
   let step=0;ps.forEach(p=>{const z=[...p,0,0];for(let k=p.length-1;k<=p.length;k++)step=Math.max(step,Math.abs(z[k]-z[k-1]))});
   const row=(mono,letgo)=>{const y=new Float64Array(n+300);cuts.forEach((a,i)=>{const len=(cuts[i+1]??n)-a;ps[i].forEach((v,k)=>{let e=rise(k);if(k>=len){if(mono)e*=Math.max(0,1-(k-len+1)/240);if(letgo)e*=Math.exp(-(k-len+1)/48*FALLS/20)}y[a+k]+=v*e})});let d=0,lo=9,hi=0;for(const a of cuts.slice(1)){for(let k=0;k<144;k++)d=Math.max(d,Math.abs(y[a+k]-x[a+k]));const r=rms(y,a,144)/Math.max(1e-6,rms(x,a,144));if(rms(x,a,144)>.02*top){lo=Math.min(lo,r);hi=Math.max(hi,r)}}return (d/top*100).toFixed(1)+'% ('+db(lo)+' to '+db(hi)+' dB over 3 ms)'};
   let worst=0;if(how==='hits')cuts.forEach((a,i)=>{const h=hits.find(h=>h>=a);const p=ps[i];if(h==null||a===0)return;const o=[];for(let k=0;k<h-a+240;k++)o.push((p[k]||0)*rise(k));const r=rms(o,h-a,240)/Math.max(1e-6,rms(x,h,240));if(rms(x,h,240)>.02*top)worst=Math.min(worst,20*Math.log10(r))});
   console.log(name.padEnd(10),how.padEnd(6),wn.padEnd(6),'step alone at the end',(step/top*100).toFixed(1).padStart(5)+'%','| row Poly',row(0,0),'| Mono',row(1,0),how==='hits'?'| first 5 ms of a hit: '+worst.toFixed(2)+' dB at worst':'')}}}}
// a cut right on the hit, as someone may drag it
console.log('\nA cut right on the hit (attack 1 ms): first 5 ms of each drum against the original, worst');{const s=cut('old-Drums.wav',8,16),x=s[0];for(const [wn,w] of Object.entries(ways)){let worst=0,sum=0,c=0;for(const {at} of find(s)){if(at<96)continue;const o=[];for(let k=0;k<240;k++)o.push(x[at+k]*(w.inn?w.inn[k]??1:1)*Math.min(1,(k+1)/48));const r=20*Math.log10(rms(o,0,240)/Math.max(1e-6,rms(x,at,240)));worst=Math.min(worst,r);sum+=r;c++}console.log(' ',wn,worst.toFixed(2),'dB, on average',(sum/c).toFixed(2))}}

// The longer look, only where a wave rose nearly as much shortly before; and what goes on growing in the same highs isn't a hit.
'use strict';
const F=require('./find.js');const T=+process.env.T||5,S=+process.env.S||.4,GR=+process.env.GR||3,LOG=process.env.LOG;
exports.quick=true;
exports.veto=(b,w,r,L,R,loud)=>{if(b.low)return false;
  const p=Math.round(b.frame*2000/r),a=Math.max(0,p-90),fl=loud*loud*1e-6;let best=-99,wavy=0,seen=[];
  for(const hz of[800,5000]){const e=F.pieces(r,L,R,a,p+12,hz),i=p-a,at=k=>fl+(k>=0&&k<e.length?e[k]:0);
    const W=s=>(at(s)+at(s+1)+at(s+2)+at(s+3))/4,B=s=>{let t=0;for(let k=1;k<=16;k++)t+=at(s-k);return t/16};
    let top=0,rise=0,rb=0,mx=fl;for(let s=i-2;s<=i+6;s++){top=Math.max(top,W(s));rise=Math.max(rise,F.db(W(s)/B(s)))}
    for(let s=i-70;s<=i-6;s++)if(s>=0){mx=Math.max(mx,W(s));if(s>=16&&s<=i-10)rb=Math.max(rb,F.db(W(s)/B(s)))}
    best=Math.max(best,F.db(top/mx));if(rise>=5)wavy=Math.max(wavy,rb/rise);seen.push([+b.jump.toFixed(2),hz,rise.toFixed(1),rb.toFixed(1),F.db(top/mx).toFixed(1)])}
  if(p>=44&&wavy>=S&&best<T&&!(b.jump>=(+process.env.J||9))){if(LOG)console.log('not louder',(b.frame/r).toFixed(3),JSON.stringify(seen));return true}return false};
// Whether it goes on growing: the loudest 25 ms from 60 to 120 ms after it, against those of its first 55.
exports.swells=(b,next,r,L,R)=>{if(GR>50)return false;const p=Math.round(b.frame*2000/r);if(next-p<240||F.frameOf(p+240,r)>L.length)return false;
  const hz=b.hz||800,e=F.pieces(r,L,R,Math.max(0,p-16),p+240,hz).slice(p-Math.max(0,p-16)),m=(lo,hi)=>{let m=1e-20;for(let s=lo;s+60<=hi;s+=5)m=Math.max(m,F.mean(e.slice(s,s+60)));return m};
  const g=F.db(m(120,240)/m(0,110));if(g>GR&&LOG)console.log('swells',(b.frame/r).toFixed(3),g.toFixed(1));return g>GR};

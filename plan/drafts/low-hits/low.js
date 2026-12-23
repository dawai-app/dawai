// Low, bare saws: how many tries have a wrong number of hits. `node low.js [change] [tries]`
'use strict';
const F=require('./find.js'),M=require('./made.js');const O=process.argv[2]&&process.argv[2]!=='-'?require('./'+process.argv[2]):{};const N=+process.argv[3]||30;
const kinds=[];const add=(name,make,want)=>kinds.push([name,make,want]);
const nt=h=>69+12*Math.log2(h/440),R=48000;
const pair=(h,ph1,ph2,l=.25)=>[[h*2**(-.07/12),ph1,l,l],[h*2**(.07/12),ph2,l,l]];
for(const h of[41,55,82,110])for(const rise of[.005,.2,.4])add(`chord ${h} Hz ${rise<.1?'held':'swell '+rise}`,s=>M.chordFrom(nt(h),new M.Made(R,1.2),.1,1.1,.06,rise,s),rise<.1);
for(const h of[41,55,62,82,110])for(const rise of[.005,.4])add(`pair ${h} Hz ${rise<.1?'held':'swell '+rise}`,s=>{const d=new M.Dice(s*77);return M.saws(new M.Made(R,1.2),.1,1.1,rise,pair(h,d.roll(),d.roll()))},rise<.1);
for(const h of[33,41,55,62,82])for(const rise of[.005,.4])add(`one saw ${h} Hz ${rise<.1?'held':'swell '+rise}`,s=>{const d=new M.Dice(s*77);d.roll();return M.saws(new M.Made(R,1.2),.1,1.1,rise,[[h,d.roll(),.4,.4]])},rise<.1);
// A line of eight notes with little or no gap, as a bass plays it. Every note is a hit.
const line=(s,gap,two,hold)=>{const d=new M.Dice(s*31),m=new M.Made(R,2.6);const ns=[33,33,45,33,36,31,28,40];ns.forEach((n,i)=>{const at=.1+i*.25+d.roll()*.004,h=M.hz(n),len=.25-gap;M.saws(m,at,len,.002,two?pair(h,d.roll(),d.roll()):[[h,d.roll(),.4,.4]]);m.begins.push(at)});return m};
add('line, one saw, gaps',s=>line(s,.08,0));add('line, two saws, gaps',s=>line(s,.08,1));add('line, one saw, no gaps',s=>line(s,.004,0));add('line, two saws, no gaps',s=>line(s,.004,1));
const [part,of]=(process.env.PART||'0/1').split('/').map(Number);let tot=0,all=0;
for(const[name,make,want]of kinds.filter((_,i)=>i%of===part)){let wrong=0,extra=0,missed=0,ex=[];for(let s=1;s<=N;s++){const m=make(s);const h=F.hits(R,m.L,m.R,O);if(m.begins.length){const c=m.compare(h,30);extra+=c.extra.length;missed+=c.missed.length;if(c.extra.length||c.missed.length)wrong++}else{const w=want?1:0;if(want)m.begins=[.1];const c=m.compare(h,30);extra+=c.extra.length;missed+=c.missed.length;if(h.length!==w||c.missed.length)wrong++}}tot+=wrong;all+=N;console.log(name.padEnd(28),`wrong ${String(wrong).padStart(2)} of ${N}, extra ${extra}, missed ${missed}`)}
console.log('all',tot,'of',all);

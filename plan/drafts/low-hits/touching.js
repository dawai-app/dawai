// Notes that touch, in bare saws: how many are found, and how many would be by luck (the same hits against places 125 ms off).
'use strict';const F=require('./find.js'),M=require('./made.js');const O=process.argv[2]?require('./'+process.argv[2]):{},R=48000;
for(const two of[0,1]){let r={};for(const ms of[10,30])r[ms]=[0,0];let n=0,h=0,same=0;for(let s=1;s<=20;s++){const d=new M.Dice(s*31),m=new M.Made(R,2.6);[33,33,45,33,36,31,28,40].forEach((k,i)=>{const at=.1+i*.25+d.roll()*.004,z=M.hz(k);M.saws(m,at,.246,.002,two?[[z*.996,d.roll(),.25,.25],[z*1.004,d.roll(),.25,.25]]:[[z,d.roll(),.4,.4]]);if(i)m.begins.push(at)});
 const hs=F.hits(R,m.L,m.R,O).filter(x=>x.frame>R*.2);n+=7;h+=hs.length;for(const ms of[10,30]){r[ms][0]+=m.compare(hs,ms).late.length;const o=m.copy();o.begins=m.begins.map(b=>b+.125);r[ms][1]+=o.compare(hs,ms).late.length}}
 console.log(two?'two saws':'one saw ',`${n} notes, ${h} hits;`,[10,30].map(ms=>`within ${ms} ms ${r[ms][0]}, by luck ${r[ms][1]}`).join('; '))}

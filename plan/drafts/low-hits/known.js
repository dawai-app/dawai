// What #465 already finds. Every change has to give this again. `node known.js [change]`
'use strict';
const F=require('./find.js'),M=require('./made.js'),fs=require('fs');const O=process.argv[2]?require('./'+process.argv[2]):{};
const H=m=>F.hits(m.rate,m.L,m.R,O);const say=(n,m,ms)=>{const c=m.compare(H(m),ms),l=c.late.map(Math.abs).sort((a,b)=>a-b);console.log(n.padEnd(34),`${c.late.length} of ${m.begins.length}, extra ${c.extra.length}, ms off middle ${(l[l.length>>1]||0).toFixed(2)} most ${(l[l.length-1]||0).toFixed(1)}`)};
for(const b of[90,122,140])say('drums '+b,M.drums(48000,b,.1));
for(const[b,s]of[[100,2],[122,1],[140,3],[170,6]])say('full mix '+b,M.mix(48000,b,s));
{const m=new M.Made(48000,6.6);let at=.2;[33,33,36,31,40,33,45,28,33,38].forEach((n,i)=>{M.bass(m,at,.3,n);m.begins.push(at);at+=.5+.13*(i%3)});say('bass line',m)}
let bad=0;for(let s=1;s<=6;s++){let m=new M.Made(48000,3.3);M.chord(m,.1,3,.06,.005,s);m.begins=[.1];let c=m.compare(H(m));if(c.late.length!==1||c.extra.length)bad++;m=new M.Made(48000,3.3);M.chord(m,.1,3,.06,.4,s);if(H(m).length)bad++;m=new M.Made(48000,3.3);M.chordFrom(45,m,.1,3,.06,.4,s);if(H(m).length)bad++}
for(const[low,rise,seed,w]of[[45,.2,15,0],[33,.005,7,1]]){const m=new M.Made(48000,1.2);M.chordFrom(low,m,.1,1.1,.06,rise,seed);if(H(m).length!==w)bad++}
console.log('chords, held and swelling: wrong',bad,'of 20');
{let wrong=0,n=0;const hat=M.hiss(6000,15000,5);for(const lv of[0,.01,.03,.06]){const pad=new M.Made(48000,1);M.chord(pad,-1,3,lv,.005,4);for(const hl of[.03,.06,.12])for(const ms of[0,5,10,15,20,25,28])for(const sh of[0,.0013,.0031]){const m=pad.copy(),at=.5+sh;m.add(at,.15,[1,1],t=>hl*hat(t)*M.fall(t,.05));m.add(at+ms/1000,.4,[1,1],M.kick);n++;if(H(m).filter(h=>Math.abs(h.frame/48000-at)<.04).length!==1)wrong++}}console.log(`reviewer-95's trial: wrong ${wrong} of ${n}`)}
const wav='/work/try/first-song.wav';if(fs.existsSync(wav)){const d=fs.readFileSync(wav),n=(d.length-44)/6|0,L=new Float32Array(n),R=new Float32Array(n);for(let i=0;i<n;i++){L[i]=d.readIntLE(44+i*6,3)/8388608;R[i]=d.readIntLE(47+i*6,3)/8388608}
  const g=48000*60/126,at=b=>Math.round(b*g);let least=999;const ex=[];for(let k=0;k<24;k+=O.quick?8:4){const f=at(8)+k*10;let c=0;for(const h of F.hits(48000,L.subarray(f,at(64)),R.subarray(f,at(64)),O)){const b=(h.frame+f)/g*4;if(Math.abs((b-Math.round(b))/4*g/48)<1)c++;else ex.push((b/4).toFixed(2))}least=Math.min(least,c)}
  console.log(`First song: at least ${least} of 224 within 1 ms, others ${ex.join(' ')||'none'}; beats 0-8: ${F.hits(48000,L.subarray(0,at(8)),R.subarray(0,at(8)),O).length} of 18`)}

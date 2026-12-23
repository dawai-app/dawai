// What sets a true hit apart from a false one in a low saw? Scratch. `node features.js true|false`
'use strict';
const F=require('./find.js'),M=require('./made.js'),fs=require('fs');const R=48000,which=process.argv[2];
const feats=(b,w,r,L,Rr,loud)=>{const p0=Math.round(b.frame*2000/r),a=Math.max(0,p0-200),o={};
  for(const hz of[100,800,5000]){const e=F.pieces(r,L,Rr,a,p0+80,hz),i=p0-a,fl=loud*loud*1e-6,W=(s,n)=>{let t=0;for(let k=s;k<s+n;k++)t+=fl+(e[k]||0);return t/n};
    const mx=(lo,hi,n)=>{let m=fl;for(let s=i-hi;s<=i-lo-n+1;s++)if(s>=0)m=Math.max(m,W(s,n));return m};
    let top=0;for(let s=i-2;s<=i+6;s++)top=Math.max(top,W(s,4));
    o['pk'+hz]=F.db(top/mx(3,70,4)); // its loudest 2 ms against the loudest 2 ms of the 35 ms before
    o['en'+hz]=F.db(W(i,60)/mx(1,100,60)); // 30 ms from it against the loudest 30 ms of the 50 before
  }return o};
const rows=[];const take=(name,m,istrue)=>{const L=m.L,Rr=m.R;let loud=0;for(const x of L)loud=Math.max(loud,Math.abs(x));for(const x of Rr)loud=Math.max(loud,Math.abs(x));const h=F.hits(R,L,Rr,{veto:b=>{b.f=feats(b,null,R,L,Rr,loud);return false}});for(const b of h)if(istrue(b.frame/R))rows.push([name,b])};
if(which==='true'){for(const[b,s]of[[122,1],[140,3],[170,6]]){take('mix'+b,M.mix(R,b,s),()=>true)}take('drums',M.drums(R,122,.1),()=>true);
  const m=new M.Made(R,6.6);let at=.2;[33,33,36,31,40,33,45,28,33,38].forEach((n,i)=>{M.bass(m,at,.3,n);at+=.5+.13*(i%3)});take('bass',m,()=>true);
  const d=fs.readFileSync('/work/try/first-song.wav'),n=48000*30,s=new M.Made(R,30);for(let i=0;i<n;i++){s.L[i]=d.readIntLE(44+i*6,3)/8388608;s.R[i]=d.readIntLE(47+i*6,3)/8388608}take('song',s,()=>true)}
else for(let s=1;s<=12;s++)for(const h of[41,55,62,82]){const dice=new M.Dice(s*77),nt=69+12*Math.log2(h/440);
  for(const rise of[.005,.4]){take('chord',M.chordFrom(nt,new M.Made(R,1.2),.1,1.1,.06,rise,s),t=>rise>.1||Math.abs(t-.1)>.03);
  take('pair',M.saws(new M.Made(R,1.2),.1,1.1,rise,[[h*.996,dice.roll(),.25,.25],[h*1.004,dice.roll(),.25,.25]]),t=>rise>.1||Math.abs(t-.1)>.03);
  take('one',M.saws(new M.Made(R,1.2),.1,1.1,rise,[[h,dice.roll(),.4,.4]]),t=>rise>.1||Math.abs(t-.1)>.03)}}
const q=(a,p)=>a[Math.min(a.length-1,Math.floor(p*a.length))];
for(const name of[...new Set(rows.map(r=>r[0]))]){const rs=rows.filter(r=>r[0]===name).map(r=>r[1]);console.log(name,rs.length);for(const k of['out','rise','jump','pk100','pk800','pk5000','en100','en800','en5000']){const v=rs.map(b=>k in b?b[k]:b.f[k]).sort((a,b)=>a-b);console.log('  '+k.padEnd(7),[0,.05,.25,.5,.75,.95,1].map(p=>q(v,p).toFixed(1).padStart(6)).join(''))}
  const v=rs.map(b=>Math.max(b.f.pk800,b.f.pk5000)).sort((a,b)=>a-b);console.log('  pkbest ',[0,.05,.25,.5,.75,.95,1].map(p=>q(v,p).toFixed(1).padStart(6)).join(''));const u=rs.map(b=>Math.max(b.f.en100,b.f.en800,b.f.en5000)).sort((a,b)=>a-b);console.log('  enbest ',[0,.05,.25,.5,.75,.95,1].map(p=>q(u,p).toFixed(1).padStart(6)).join(''))}

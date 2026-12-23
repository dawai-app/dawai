// More mixes and other rates, before and after. `node mixes.js [change]`
'use strict';const F=require('./find.js'),M=require('./made.js');const O=process.argv[2]?require('./'+process.argv[2]):{};
let f=0,n=0,ex=0;for(const s of[1,2,3,4,5,6]){const m=M.mix(48000,170,s),c=m.compare(F.hits(48000,m.L,m.R,O));f+=c.late.length;n+=64;ex+=c.extra.length}console.log(`mixes at 170: ${f} of ${n}, extra ${ex}`);
for(const r of[44100,96000]){let a=0,b=0,e=0;for(const m of[M.drums(r,122,.1),M.mix(r,122,1)]){const c=m.compare(F.hits(r,m.L,m.R,O));a+=c.late.length;b+=64;e+=c.extra.length}
 let wrong=0,k=0;for(let s=1;s<=6;s++)for(const h of[41,55,82])for(const rise of[.005,.4]){const d=new M.Dice(s*77),m=M.saws(new M.Made(r,1.2),.1,1.1,rise,[[h*.996,d.roll(),.25,.25],[h*1.004,d.roll(),.25,.25]]);k++;if(F.hits(r,m.L,m.R,O).length!==(rise<.1?1:0))wrong++}
 console.log(`at ${r}: drums and mix ${a} of ${b}, extra ${e}; saw pairs wrong ${wrong} of ${k}`)}

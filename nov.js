const {levels,novelty,tops,D}=require('./h2.js'),C=require('./cases.js');
const g=60/126,L=[['drums',C.drums(48000)],['mix',C.mix(48000)],['mix seed3 140',C.mix(48000,{seed:3,bpm:140})],['bass',C.bass(48000)],['song8-24',C.song(8,24)],['song24-40',C.song(24,40)],['song0-8',C.song(0,8,[0,1,2,3,4,5,6,7,.5,1.5,2.75,3.5,4.5,4.75,5.5,6.75,7.5,.75].map(b=>b*g))]];
for(const sd of [1,2,3,4])L.push(['held'+sd,C.held(48000,.005,sd)],['swell'+sd,C.held(48000,.4,sd)]);
L.push(['held wide',C.held(48000,.005,1,{det:.15})],['held narrow',C.held(48000,.005,2,{det:.03})],['held dark',C.held(48000,.005,2,{cut:400})]);
for(const sd of [1,2,3])L.push(['noise'+sd,C.noise(48000,sd)]);
for(const l of L)l[2]=levels(l[1]);
module.exports=L;
if(require.main===module){const vars=process.argv.slice(2).map(a=>({...D,...eval('('+a+')')}));if(!vars.length)vars.push(D);
for(const o of vars){console.log(JSON.stringify(o));for(const [n,s,E] of L){const fl=novelty(E,o);
 // strength at truth vs strongest elsewhere (more than 40 ms from any)
 const near=s.truth.map(t=>{let m=0;for(let k=Math.floor(t*200)-1;k<=t*200+6;k++)m=Math.max(m,fl[k]||0);return m}).sort((a,b)=>a-b);let far=0,fa=0;fl.forEach((x,k)=>{if(x>far&&!s.truth.some(t=>k/200>t-.01&&k/200<t+.045)){far=x;fa=k/200}});
 console.log(n.padEnd(14),'hits weakest',near.slice(0,6).map(x=>x.toFixed(2)).join(' '),'| elsewhere',far.toFixed(2),'at',fa)}}}

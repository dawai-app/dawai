const S=require('./sounds.js'),{wav}=require('./hits.js');
function drums(R,o={}){const {bpm=122,beats=16,t0=.1,lv=1,quiet=1}=o,b=60/bpm,s=S.blank(R,t0+beats*b),truth=[];
 const hats=[0,1,2,3].map(k=>S.v.hat(.12*lv*[1,.6*quiet,.85,.6*quiet][k],k==2?.12:.05,.1+.2*k)),k=S.v.kick(.8*lv),c=S.v.clap(.25*lv);
 for(let q=0;q<beats*4;q++){const t=t0+q*b/4;truth.push(t);S.put(s,t,...hats[q%4],1,.7);if(q%4==0)S.put(s,t,...k);if(q%8==4)S.put(s,t,...c,.8,1)}
 s.truth=truth;s.step=b/4;return s}
function mix(R,o={}){const s=drums(R,o),t0=.1,b=60/(o.bpm||122);
 for(let bar=0;bar<4;bar++)for(const [at,p] of [[.5,33],[.75,33],[1.5,33],[2.75,36],[3.5,31]])S.put(s,t0+(bar*4+at)*b,...S.v.bass(440*2**((p-69)/12)));
 S.chord(s,t0,16*b-.01,{lv:.03,seed:o.seed||1});return s}
function bass(R){const s=S.blank(R,8);s.truth=[];let t=.2,k=0;for(const p of [33,33,36,31,40,33,45,28,33,38]){S.put(s,t,...S.v.bass(440*2**((p-69)/12),.3));s.truth.push(t);t+=.5+.13*(k++%3)}return s}
function held(R,att,seed=1,o={}){const s=S.blank(R,4.2);S.chord(s,.1,4,{att,seed,...o});s.truth=att<.05?[.1]:[];return s}
const song=(a,b,tr)=>{const w=wav('first-song.wav'),g=48000*60/126,s=w.map(c=>c.slice(Math.round(a*g),Math.round(b*g)));s.R=48000;s.step=g/48000/4;s.truth=tr??[...Array((b-a)*4).keys()].map(q=>q*g/4/48000);return s};
module.exports={drums,mix,bass,held,song,noise:(R,seed,sec=4)=>Object.assign(S.noise(R,sec,.2,seed),{truth:[],R}),S};

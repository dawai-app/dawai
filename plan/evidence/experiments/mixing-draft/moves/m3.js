const {RATE}=require('./lib.js'),{measure,show}=require('./mv.js'),{S,st,saw,mk,rnd,svf}=require('./lib2.js');
const go=(n,x)=>show(n,measure(x[0],x[1],[[0,x[0].length/RATE]]));
const w=process.argv[2];
if(w=='a')for(const s of[2,4,8,16]){go('white '+s,mk(s,()=>.2*rnd()));let z=0;go('brown '+s,mk(s,()=>{z=z*.999+rnd()*.02;return z;}));}
if(w=='b'){for(const [f,q] of[[200,3],[1000,3],[3000,10]]){const a=svf('low',()=>f,q);go(`resonant noise ${f}`,mk(8,t=>a(.2*rnd(),t)));}
const A=saw(110),f=svf('low',()=>1200);go('saw with hiss -20',mk(8,t=>.5*A(t)+.03*rnd()));go('stereo saws 3 voices',mk(8,(()=>{const v=[-.1,0,.1].map(x=>saw(110*st(x)));return t=>v[0](t)+v[1](t)*.7;})(),(()=>{const v=[-.1,0,.1].map(x=>saw(110*st(x)));return t=>v[2](t)+v[1](t)*.7;})()));}
if(w=='c'){// phrase: eighths and quarters with changing notes, plain saw and an LFO'd one
const notes=[[0,45,1.5],[1.5,52,.5],[2,57,1],[3.5,55,.5],[4,60,1.5],[6,59,.5],[6.5,55,1],[8,41,4],[12,45,4]];
const mkp=lfo=>{const N=8*RATE,L=new Float64Array(N);const f=svf('low',t=>lfo?700*st(12*S(t/4)):700);const vs=notes.map(([a,p,l])=>[a/2,l/2,saw(440*st(p-69))]);for(let i=0;i<N;i++){const t=i/RATE;let x=0;for(const[a,l,v]of vs)if(t>=a&&t<a+l+.1)x+=v(t-a)*Math.min(1,(t-a)/.005)*(t>a+l?Math.max(0,1-(t-a-l)/.1):1);L[i]=f(x,t);}return[L,L];};
const segs=notes.map((n,i)=>[n[0]/2,(notes[i+1]?.[0]??16)/2]).filter(s=>s[1]-s[0]>=1);
for(const l of[0,1]){const x=mkp(l);show('phrase, long notes, lfo '+l,measure(...x,segs));}}

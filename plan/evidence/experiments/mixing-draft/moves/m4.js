const {load,RATE}=require('./lib.js'),{measure,show}=require('./mv.js'),{S,st,saw,mk,reese,rnd}=require('./lib2.js');
const go=(n,x,a=0)=>show(n,measure(x[0],x[1],[[a,x[0].length/RATE]]));
if(process.argv[2]=='a')for(const p of[0,.45,.75])go('reese F1 8 beats, pan '+p,reese(p,4));
if(process.argv[2]=='b'){const F=43.65,a=saw(F*st(-.16)),b=saw(F*st(.16));go('2 saws 4 s',mk(4,t=>a(t)+b(t)));go('2 saws + sine .3, 4 s',mk(4,t=>a(t)+b(t)+.3*S(F*t)));go('sine alone',mk(4,t=>.3*S(F*t)));go('gate 4/s',mk(4,t=>.3*S(440*t)*(t*4%1<.5?1:0)));go('vibrato B1',mk(4,(()=>{let p=0;return t=>{p+=61.7*st(.3*S(5*t))/RATE;return .4*S(p);};})()));}
if(process.argv[2]=='c'){let w=load('wav/3bell.wav');for(const[a,z]of[[0,2],[0,10],[8,10]])show(`bell3 ${a}-${z}`,measure(...w,[[a,Math.min(z,w[0].length/RATE)]]));w=load('wav/3pad.wav');show('pad3 chords',measure(...w,[[0,4],[4,8],[8,12],[12,16],[16,20],[20,24]]));}

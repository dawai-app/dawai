const {load,RATE}=require('./lib.js'),{measure,show,NAMES}=require('./mv.js'),{S,st,saw,mk,rnd,svf,reese}=require('./lib2.js');
const go=(n,x,t)=>show(n,measure(x[0],x[1],[[0,t||x[0].length/RATE]]));
console.log(' '.repeat(30)+NAMES.map(x=>x.padEnd(22)).join(' '));
const one=saw(43.65),A2=saw(110);
go('saw F1 4 s',mk(4,one));for(const h of[32.7,38.9,55,73.4])go('saw '+h,mk(4,saw(h)));
for(const p of[0,.45,.75])go('reese pan '+p,reese(p));
go('white noise 8 s',mk(8,()=>.2*rnd()));{let z=0;go('brown noise 8 s',mk(8,()=>{z=z*.999+rnd()*.02;return z;}));}{let z=0,y=0;go('noise lp 1k',mk(8,()=>{z+=.12*(rnd()-z);y+=.12*(z-y);return y;}));}
const lp=(per,d)=>{const f=[svf('low',t=>700*st(d*S(t/per))),svf('low',t=>700*st(d*S(t/per)))];return t=>f[1](f[0](A2(t),t),t);};
go('A2 LFO 4 s 12 st, 8 s',mk(8,lp(4,12)));go('LFO 5/s 7 st',mk(4,lp(.2,7)));go('LFO 8/s',mk(4,lp(.125,7)));
go('bell D5',mk(6,t=>Math.exp(-t/2)*(.2*S(587.3*st(-.02)*t)+.14*S(587.3*st(.02)*t)+.1*S(293*t)+.05*S(720*t))));
for(const r of[3,5,8,11])go('tremolo 6 dB '+r+'/s 440',mk(4,t=>.3*S(440*t)*(.75+.25*S(r*t))));
go('pluck',mk(3,t=>A2(t)*Math.exp(-t*2)));go('sine 440',mk(2,t=>.3*S(440*t)));go('chord',mk(4,t=>A2(t)+saw(130.8)(t)+saw(164.8)(t)));
const w=load('wav/3reese.wav'),b=l=>l.map(([x,y])=>[x/2,y/2]);show('reese3 phrase',measure(...w,b([[0,3.5],[4,7],[8,11.75],[12,14.75]])));show('reese2 first',measure(...load('wav/2reese.wav'),[[0,1.6]]));

// The made-up song and everything that "runs". No sound, nothing saved.
const SVGNS='http://www.w3.org/2000/svg';
function put(e,a,k){for(const n in a){const v=a[n];if(v==null||v===false)continue;if(n==='class')e.setAttribute('class',v);else if(n==='style')e.style.cssText=v;else if(n.startsWith('on'))e.addEventListener(n.slice(2),v);else e.setAttribute(n,v===true?'':v)}k.flat(3).forEach(c=>c!=null&&c!==false&&e.append(c));return e}
const $=(t,a={},...k)=>put(document.createElement(t),a,k);
const sv=(t,a={},...k)=>put(document.createElementNS(SVGNS,t),a,k);
const clamp=(v,a=0,b=1)=>Math.max(a,Math.min(b,v));
const frames=[];const onFrame=(el,fn)=>frames.push([el,fn]);
let seed=7;const rnd=()=>(seed=(seed*16807)%2147483647)/2147483647;
const PAL=window.PALETTE;

const SONG=64, SECTIONS=[['Intro',0,8],['Build',8,8],['Drop',16,16],['Break',32,8],['Drop 2',40,16],['Outro',56,8]];
const hz=v=>{const f=40*Math.pow(400,v);return f>999?(f/1000).toFixed(1)+' kHz':Math.round(f)+' Hz'},pc=v=>Math.round(v*100)+'%',ms=v=>Math.round(5+v*v*2000)+' ms',beatsF=v=>['1/16','1/8','1/4','1/2','1 bar','2 bars','4 bars'][Math.round(v*6)],db=v=>v<.01?'off':(v*36-30).toFixed(1)+' dB',st=v=>Math.round(v*24-12)+' st';
const P=(n,v,f=pc)=>({n,v,f,mods:[]});
const N=(t,...p)=>({t,p});
const mk=(name,kind,rows,clips,chain,mods,o={})=>({name,kind,rows,clips,chain,mods,vol:.72,mute:false,play:0,queued:null,...o});
const steps=(...r)=>r.flatMap((s,p)=>[...s].map((c,i)=>c==='.'?null:{s:i/4,p,l:.22,v:c==='x'?.95:.5}).filter(Boolean));
const mel=str=>str.trim().split(/\s+/).map(q=>{const[s,p,l]=q.split(',').map(Number);return{s,p,l,v:.6+rnd()*.35}});
const C=(name,len,notes)=>({name,len,notes});
const T=[
 mk('Kick','steps',['Kick','Rim'],[C('Four floor',4,steps('x...x...x...x...','............o...')),C('Broken',4,steps('x.....x...x.....','....o.......o...')),C('Half time',4,steps('x.......x.......','........o.......'))],[N('Kick drum',P('Tune',.3,hz),P('Punch',.6),P('Tail',.35,ms)),N('Clipper',P('Drive',.3,db))],[],{vol:.82}),
 mk('Hats','steps',['Closed','Open'],[C('Offbeat',4,steps('o.o.o.o.o.o.o.o.','..x...x...x...x.')),C('Sixteens',4,steps('xoooxoooxoooxooo','......x.......x.')),C('Sparse',4,steps('....o.......o...','..............x.'))],[N('Metal noise',P('Tone',.75,hz),P('Decay',.2,ms)),N('Filter',P('Cutoff',.7,hz))],[],{vol:.55}),
 mk('Perc','steps',['Clap','Tom','Shaker'],[C('Backbeat',4,steps('....x.......x...','..........o..o..','o.oo.ooo.oo.ooo.')),C('Toms',4,steps('....x.......x...','..x..x....x..x.x','................')),C('Shaker only',4,steps('................','................','oxooxoxooxooxoxo'))],[N('Sampler',P('Start',0),P('Pitch',.5,st)),N('Room',P('Size',.4),P('Mix',.25))],[],{vol:.58}),
 mk('Bass','keys',24,[C('Answer',16,mel('.5,3,.4 1.5,3,.4 2.75,6,.6 4.5,3,.4 5.5,3,.9 7.25,1,.5 8.5,3,.4 9.5,3,.4 10.75,8,.6 12.5,6,.4 13.5,3,.9 15.25,1,.5')),C('Rolling',16,mel(Array.from({length:32},(_,i)=>i%4?`${i/2},${i%8===6?6:3},.4`:'').join(' '))),C('Long notes',16,mel('0,3,3.5 4,1,3.5 8,6,3.5 12,8,3.5'))],[N('Saw',P('Shape',.6),P('Width',.35)),N('Filter',P('Cutoff',.34,hz),P('Reso',.45)),N('Drive',P('Amount',.3,db)),N('Phaser',P('Centre',.5,hz),P('Depth',.6),P('Feedback',.3)),N('Compressor',P('Threshold',.4,db),P('Ratio',.5,v=>(1+v*9).toFixed(1)+':1'))],[{t:'Envelope',to:[1,0],p:[P('Attack',.05,ms),P('Decay',.4,ms)]},{t:'LFO',to:[3,0],p:[P('Speed',.6,beatsF),P('Depth',.4)]}],{vol:.74,trig:0}),
 mk('Chords','keys',24,[C('Four chords',16,mel('0,8,3.4 0,11,3.4 0,15,3.4 4,6,3.4 4,10,3.4 4,13,3.4 8,3,3.4 8,8,3.4 8,11,3.4 12,5,3.4 12,8,3.4 12,13,3.4')),C('Stabs',16,mel('.75,8,.3 .75,11,.3 .75,15,.3 3.5,8,.3 3.5,11,.3 4.75,6,.3 4.75,10,.3 4.75,13,.3 8.75,3,.3 8.75,8,.3 8.75,11,.3 11.5,8,.3 12.75,5,.3 12.75,8,.3 12.75,13,.3')),C('One pad',16,mel('0,8,15.5 0,11,15.5 0,15,15.5 0,18,15.5'))],[N('Two oscillators',P('Detune',.2),P('Blend',.5)),N('Filter',P('Cutoff',.5,hz),P('Reso',.2)),N('Chorus',P('Speed',.3,beatsF),P('Mix',.4)),N('Compressor',P('Threshold',.4,db),P('Ratio',.5,v=>(1+v*9).toFixed(1)+':1'))],[{t:'Envelope',to:[1,0],p:[P('Attack',.3,ms),P('Release',.6,ms)]}],{vol:.6,trig:0}),
 mk('Lead','keys',24,[C('Bell line',16,mel('0,20,.5 1.5,18,.5 3,15,1 6,18,.5 7.5,20,1.5 10,23,.5 11.5,20,.5 13,18,2')),C('Reply',16,mel('2,15,.5 2.5,18,.5 3,20,.5 10,15,.5 10.5,18,.5 11,23,1.5')),C('Held',16,mel('0,20,7.5 8,18,7.5'))],[N('FM pair',P('Ratio',.4),P('Bite',.35)),N('Echo',P('Time',.4,beatsF),P('Repeats',.45),P('Mix',.3))],[],{vol:.5}),
 mk('Dust','keys',24,[C('Rain on tin',16,mel('0,10,7.8 8,12,7.8')),C('Tape breath',16,mel('0,5,3 6,7,3 12,5,3')),C('Frozen',16,mel('0,14,15.8'))],[N('Grains',P('Position',.3),P('Size',.35,ms),P('Density',.6),P('Spread',.5)),N('Filter',P('Cutoff',.6,hz)),N('Room',P('Size',.8),P('Mix',.5))],[{t:'LFO',to:[0,0],p:[P('Speed',.9,beatsF),P('Depth',.3)]}],{vol:.45}),
 mk('Voice','keys',24,[C('Chop',16,mel('1,12,.5 1.75,12,.25 5,12,.5 5.5,14,.5 9,12,.5 9.75,12,.25 13,10,1.5')),C('Whole phrase',16,mel('0,12,6 8,12,6')),C('Breath',16,mel('3.5,12,.5 7.5,12,.5 11.5,12,.5 15.5,12,.5'))],[N('Sampler',P('Start',.12),P('Pitch',.5,st),P('Stretch',.5)),N('Stutter',P('Hold',0),P('Slice',.3,beatsF)),N('Echo',P('Time',.5,beatsF),P('Mix',.25))],[],{vol:.6})
];
// As in Ableton: a clip on the timeline is its own copy.
const copyClip=c=>({name:c.name,len:c.len,notes:c.notes.map(n=>({...n}))});
const ARR=[[[8,24,0],[40,20,0],[60,4,2]],[[4,12,2],[16,16,1],[40,16,1],[56,6,2]],[[12,20,0],[36,4,1],[40,18,0]],[[8,8,2],[16,16,0],[40,16,1]],[[0,16,2],[16,16,1],[32,8,2],[40,16,0],[56,8,2]],[[20,12,0],[32,8,2],[44,12,1]],[[0,12,0],[30,12,2],[54,10,1]],[[14,2,2],[24,8,0],[38,2,2],[48,8,0]]];
T.forEach((t,i)=>{t.i=i;t.c=PAL[i];t.arr=ARR[i].map(([s,n,k])=>({s,n,clip:copyClip(t.clips[k]),k}))});
const S={abs:20*4,play:true,bpm:122,sel:3,rec:false};
const barNow=()=>Math.floor(S.abs/4),songBeat=()=>S.abs%(SONG*4);
const fromSong=t=>!t.over&&t.seg;
const clipOf=t=>fromSong(t)?t.seg.clip:t.clips[t.play];
const clipPos=t=>fromSong(t)?(songBeat()-t.seg.s*4)%clipOf(t).len:S.abs%clipOf(t).len;
let editing=t=>clipOf(t);

// Macros on macros: Energy moves Dirt; Dirt moves the bass cutoff, its drive and its LFO's speed.
const M={Energy:P('Energy',.35),Dirt:P('Dirt',.2),Space:P('Space',.3)};
// A track plays the song unless a clip was launched over it.
const sounding=t=>!t.stopped&&(t.over||!!t.seg);
const eff=p=>clamp(p.v+p.mods.reduce((a,f)=>a+f(),0));
M.Dirt.mods.push(()=>.45*eff(M.Energy));M.Dirt.by='Energy';
const LINKS=[];
const link=(m,ti,ci,pi,d)=>{const p=T[ti].chain[ci].p[pi];p.mods.push(()=>d*eff(M[m]));p.by=m;LINKS.push([m,ti,ci])};
link('Dirt',3,1,0,.4);link('Dirt',3,2,0,.4);link('Energy',1,1,0,.25);link('Energy',4,1,0,.3);link('Space',2,1,1,.5);link('Space',5,1,2,.5);link('Space',6,2,1,.4);
{const s=T[3].mods[1].p[0];s.mods.push(()=>-.4*eff(M.Dirt));s.by='Dirt'}
T.forEach(t=>t.mods.forEach(m=>t.chain[m.to[0]].p[m.to[1]].mods.push(()=>m.t==='LFO'?m.p[1].v*.4*Math.sin(S.abs*Math.PI/2/(.5+m.p[0].v*6)):.25*hit(t))));
function hit(t){if(t.mute||!S.play||!sounding(t))return 0;const c=clipOf(t),b=clipPos(t);let e=0;for(const n of c.notes){let d=b-n.s;if(d<0)d+=c.len;if(d<n.l)e=Math.max(e,n.v*(t.kind==='steps'?1-d/n.l*.6:1));else if(d<n.l+.5)e=Math.max(e,n.v*.4*(1-(d-n.l)/.5))}return e}
// Sidechain: the compressor turns its track down when the trigger track is loud.
const level=t=>hit(t)*t.vol*(t.trig>=0?1-.75*hit(T[t.trig]):1);

const WHO={You:'#f2efe6',Moss:'#8fce7a',Pico:'#f0b64f'};
let pend=[],log=[],ramp=null,idea=0;
const players=[{n:'Hat variations',who:'Pico',on:'Hats',d:'a new pattern every 4 bars',go:true},{n:'Drifting grains',who:'Moss',on:'Dust',d:'moves the position each loop',go:true}];
const subs=[];const changed=()=>subs.forEach(f=>f());
const watch=(el,f)=>{const g=()=>el.replaceChildren(...[f()].flat());subs.push(g);g();return el};
// Undo is for edits to the song. Performing (launches, stops, ramps) is only listed.
const say=(who,what,edit=true)=>{log.unshift({who,what,edit,bar:barNow()%SONG+1});log=log.slice(0,40);changed()},did=(who,what)=>say(who,what,false);
[['Moss','built Dust from your rain recording'],['You','turned the bass cutoff down'],['Pico','wrote “Offbeat” for Hats'],['Moss','made the bass answer the kick'],['You','launched the first row']].forEach(([w,x],i)=>log.unshift({who:w,what:x,edit:!/^launched/.test(x),bar:6+i*3}));
const IDEAS=[['Moss','Bass: swap to “Rolling”',3,1],['Pico','Hats: open the filter a little',1],['Moss','Chords: thin out the low notes',4],['Pico','Perc: bring in the toms',2,1],['Moss','Dust: longer grains',6],['Moss','Bass: back to “Answer”',3,0],['Pico','Perc: back to the backbeat',2,0]];
const addPend=d=>{const[w,x,ti,k]=IDEAS[idea++%IDEAS.length];pend.push({who:w,what:x,ti,k,at:barNow()+d});pend.sort((a,b)=>a.at-b.at)};addPend(2);addPend(4);addPend(7);
function launch(t,k){t.queued={k,at:barNow()+1};changed()}
function stopAgents(){const n=pend.length+players.filter(p=>p.go).length;pend=[];players.forEach(p=>p.go=false);S.quiet=true;did('You','stopped everything agents had running');toast(n+' things stopped. Your own clips keep playing.')}
function startRamp(m,to,bars){touch(M[m]);ramp={m,from:M[m].v,to,a:S.abs,n:bars*4}}
let last=performance.now(),lastBar=barNow();
function tick(now){const dt=Math.min(.1,Math.max(0,now-last)/1000);last=now;if(S.play)S.abs+=dt*S.bpm/60;if(LOOP.on&&!inLoop())goRound();
 const b=barNow();if(b!==lastBar){lastBar=b;let ch=false;
  T.forEach(t=>{if(t.queued&&b>=t.queued.at){if(t.queued.k<0)t.stopped=true;else{t.play=t.queued.k;t.stopped=false}t.over=true;t.queued=null;ch=true}});
  pend.filter(p=>p.at<=b).forEach(p=>{if(p.k!=null)Object.assign(T[p.ti],{play:p.k,over:true,stopped:false});log.unshift({who:p.who,what:p.what,edit:p.k==null,bar:b%SONG+1});ch=true});
  pend=pend.filter(p=>p.at>b);if(!S.quiet&&pend.length<3){addPend(5+b%3);ch=true}if(ch)changed()}
 if(ramp){const k=clamp((S.abs-ramp.a)/ramp.n);M[ramp.m].v=ramp.from+(ramp.to-ramp.from)*k;if(k>=1){const m=ramp.m;ramp=null;did('You','finished the ramp on '+m)}}
 for(const[el,f]of frames)if(el.isConnected&&el.getClientRects().length)f();
 requestAnimationFrame(tick)}
requestAnimationFrame(tick);
// Jump to a place in the song, keeping waiting changes the same distance away.
function seek(b){const d=Math.floor(b/4)*4-Math.floor(songBeat()/4)*4;S.abs+=d;pend.forEach(p=>p.at+=d/4);T.forEach(t=>{if(t.queued)t.queued.at+=d/4});lastBar=barNow();if(LOOP.on&&!inLoop())setLoop(false)}
// Bars that go round. a is the first bar and b the one after the last, both counted from 0. It's how you listen: the song itself doesn't change.
const LOOP={a:0,b:0,on:false},inLoop=()=>songBeat()>=LOOP.a*4&&songBeat()<LOOP.b*4,loopBars=()=>LOOP.b-LOOP.a>1?`${LOOP.a+1}–${LOOP.b}`:`${LOOP.b}`;
function goRound(){const n=LOOP.b-LOOP.a;S.abs-=n*4;pend.forEach(p=>p.at-=n);T.forEach(t=>{if(t.queued)t.queued.at-=n});if(ramp)ramp.a-=n*4;lastBar=-1}
function setLoop(on,a=LOOP.a,b=LOOP.b){if(b<=a)return;Object.assign(LOOP,{a,b,on});if(on&&!inLoop())seek(a*4);changed()}
// The bar of the song you'll hear at bar b, which counts on without going round.
const heardBar=b=>LOOP.on?LOOP.a+(b-barNow()+barNow()%SONG-LOOP.a)%(LOOP.b-LOOP.a):b%SONG;
let tt;function toast(m){document.querySelector('.toast')?.remove();const t=$('div',{class:'toast',role:'status'},m);document.body.append(t);clearTimeout(tt);tt=setTimeout(()=>t.remove(),4200)}

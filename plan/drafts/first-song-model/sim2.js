const fs=require('fs'),RATE=48000,B=32;const song=require(process.argv[2]||'./song.js');const out=process.argv[3]||'mix.wav';
const over={};for(const a of process.argv.slice(4)){const[k,v]=a.split('=');over[k]=+v}
const {pow,sin,cos,tan,PI,abs,max,min,exp,floor,random}=Math;const db=x=>pow(10,x/20),lev=x=>x<=-60?0:db(x),glide=ms=>1-exp(-1000/(ms*RATE)),hz=p=>440*pow(2,(p-69)/12);
let seed=7;const rnd=()=>{seed=(seed*1103515245+12345)&0x7fffffff;return seed/0x7fffffff};
const start={saw:{tune:0,level:-6},filter:{kind:'Low',cutoff:1000,resonance:10},envelope:{attack:5,decay:300,sustain:0,release:200,depth:100},lfo:{cycle:4,start:0,depth:100},
compressor:{threshold:-18,ratio:4,attack:10,release:120,makeup:0},level:{level:0,pan:0},macro:{value:0},stutter:{hold:false,slice:.25,fade:0},kick:{tune:50,punch:30,tail:500,level:-6},limiter:{push:0,ceiling:-1,release:80},
noise:{kind:'White',level:-12},sampler:{level:0},feed:{level:0},notes:{voices:16,play:'Poly',glide:.1,lowest:0,highest:127,until:'Let go',velocity:100,attack:1,decay:300,sustain:100,release:20}};
const nodes={},trackOf={};
for(const m of song.macros)nodes[m.id]=m;
for(const t of song.tracks)for(const x of t.nodes){nodes[x.id]=x;for(const y of x.inside||[]){nodes[y.id]=y;y.box=x.id}}
for(const x of Object.values(nodes)){for(const k in x.set)if(!(k in start[x.is]))throw x.id+' has no '+k;x.v={...start[x.is],...x.set};for(const k in x.v)if(over[x.id+'.'+k]!=null)x.v[k]=over[x.id+'.'+k];x.ctl=0;x.out=null;x.in=[];x.mv=[]}
for(const t of song.tracks){nodes[t.name+' raw']={in:[],mv:[]};nodes[t.name+' level']={in:[],mv:[]}}
for(const[f,t,into,amt]of song.cables){if(!nodes[f])throw f;if(t.endsWith(' mute')||into=='out'){(nodes[t]||(nodes[t]={in:[],mv:[]})).in.push([f,into]);continue}
 if(!nodes[t])throw t;if(into=='sound'||into=='trigger')nodes[t].in.push([f,into]);else{if(!(into in nodes[t].v))throw t+into;nodes[t].mv.push([f,into,['decay','release','attack','tail','ratio'].includes(into)?Math.log2(amt):amt])}}
const curves={};for(const c of song.curves)(curves[c.node]||(curves[c.node]={}))[c.setting]=c.points;
const logset=new Set(['cutoff','tune@kick']);
function curveAt(p,b,set){let i=-1;while(i+1<p.length&&p[i+1][0]<=b+1e-9)i++;if(i<0)return p[0][1];if(p[i][2]=='line'&&p[i+1]){const f=(b-p[i][0])/(p[i+1][0]-p[i][0]);return set=='cutoff'?p[i][1]*pow(p[i+1][1]/p[i][1],f):p[i][1]+(p[i+1][1]-p[i][1])*f}return p[i][1]}
function val(x,set,b,ctl){let v=curves[x.id]&&curves[x.id][set]?curveAt(curves[x.id][set],b,set):x.v[set];let by=0;for(const[f,s,a]of x.mv)if(s==set)by+=(ctl&&f in ctl?ctl[f]:nodes[f].ctl)*a;
 if(by){if(set=='cutoff')v=min(20000,max(20,v*pow(2,by/12)));else if(['depth','value','sustain','fade','resonance','velocity'].includes(set))v=min(100,max(0,v+by));else if(['decay','release','attack','tail','ratio'].includes(set))v*=pow(2,by);else v+=by}return v}
const fall=s=>{const p=x=>{x=max(x,0);return x*x*x*x};return(p(2-s)-p(1-s)*4)/24};
const smp={};{const made=(sec,at)=>{const o=new Float32Array(sec*RATE);for(let i=0;i<o.length;i++){const t=i/RATE;o[i]=at(t,random()*2-1)*min(1,(sec-t)/.01)}return o};let tu=0;
smp.kick=made(.45,t=>{tu+=(47+120*exp(-t*35)+500*exp(-t*350))/RATE;return Math.tanh(sin(tu*2*PI)*1.6)*exp(-t*8)*min(1,t*2000)});
const hiss=(s,f)=>{const l=[0,0,0];return made(s,(t,x)=>{for(let k=0;k<3;k++){l[k]+=(x-l[k])*.5;x-=l[k]}return x*exp(-t*f)})};smp.hat=hiss(.09,60);smp.open=hiss(.32,12);
let lo=0,ba=0;smp.clap=made(.3,(t,x)=>{lo+=(x-lo)*.12;ba+=(x-lo-ba)*.3;return ba*([0,.011,.022].reduce((a,h)=>a+(t<h?0:exp(-(t-h)*220)),0)+.5*exp(-t*18))});
smp.metal=made(1.2,t=>[523,1187,1733,2741,3989].reduce((a,h,i)=>a+sin(t*h*2*PI)*exp(-t*(4+3*i)),0)*.2*min(1,t*1000))}
const mk={noise:()=>({}),sampler:()=>({at:0}),saw:()=>({turn:rnd(),l0:0,l1:0}),filter:()=>({b:[0,0],l:[0,0],hz:0}),envelope:()=>({now:0,rising:true}),kick:()=>({turn:0,fall:1,done:0}),level:()=>({}),};
const run={
noise(x,s,b,L,Rr,ctx){const lv=lev(val(x,'level',b,ctx.ctl)),l0=s.lv??lv;s.lv=lv;for(let i=0;i<B;i++){const g=l0+(lv-l0)*i/B;L[i]=(random()*2-1)*g;Rr[i]=(random()*2-1)*g}},
sampler(x,s,b,L,Rr,ctx){const a=smp[x.smp],sp=pow(2,(ctx.pitch-x.root)/12),g=lev(x.v.level);for(let i=0;i<B;i++){const k=floor(s.at),f=s.at-k;L[i]=Rr[i]=((a[k]||0)*(1-f)+(a[k+1]||0)*f)*g;s.at+=sp}if(s.at>=a.length)ctx.finished=true},
feed(x,s,b,L,Rr){const g=lev(x.v.level);for(let i=0;i<B;i++){L[i]*=g;Rr[i]*=g}},
saw(x,s,b,L,Rr,ctx){const lv=lev(val(x,'level',b,ctx.ctl)),h=hz(ctx.pitch+val(x,'tune',b,ctx.ctl)),st=min(.5,h/RATE);const fits=min(1,(.5-st)*32);for(let i=0;i<B;i++){s.turn=(s.turn+st)%1;const nw=(s.turn*2-1+(fall(s.turn/st)-fall((1-s.turn)/st))*2)*fits;const o=s.l1*(1+1/3)-(s.l0+nw)/6;s.l0=s.l1;s.l1=nw;L[i]=Rr[i]=o*lv}},
filter(x,s,b,L,Rr,ctx){const c1=val(x,'cutoff',b,ctx.ctl),c0=s.hz||c1;s.hz=c1;const k=1/pow(2,val(x,'resonance',b,ctx.ctl)/20-1),kind=x.v.kind;for(let i=0;i<B;i++){const g=tan(min(.49*PI,PI*(c0+(c1-c0)*i/B)/RATE)),all=1/(1+g*(g+k));for(const[S,j]of[[L,0],[Rr,1]]){const nw=S[i]-s.l[j],band=all*(s.b[j]+g*nw),low=s.l[j]+g*band;s.b[j]=2*band-s.b[j];s.l[j]=2*low-s.l[j];S[i]=kind=='Low'?low:kind=='Band'?band*k:S[i]-k*band-low}}},
envelope(x,s,b,L,Rr,ctx){const v=x.v,held=ctx.held;for(let i=0;i<B;i++){const f=glide((held?v.decay:v.release)/3.0445),rest=held?v.sustain/100:0;if(s.rising&&held){s.now=min(1,s.now+1000/(v.attack*RATE));if(s.now>=1)s.rising=false}else s.now=max(rest,s.now+(rest-.05-s.now)*f)}ctx.ctl[x.id]=s.now*v.depth/100},
kick(x,s,b,L,Rr,ctx){const v=x.v,f=1-glide(15);for(let i=0;i<B;i++){const ring=s.done<1?(1-s.done)**2:0;s.done+=1000/(v.tail*RATE);L[i]=Rr[i]=sin(2*PI*s.turn)*ring*lev(v.level);s.turn=(s.turn+v.tune*pow(2,v.punch*s.fall/12)/RATE)%1;s.fall*=f}if(s.done>=1)ctx.finished=true},
level(x,s,b,L,Rr){const p=x.v.pan,l=lev(x.v.level),far=a=>sin((1-min(100,max(0,a))/100)*PI/2);for(let i=0;i<B;i++){L[i]*=l*far(p);Rr[i]*=l*far(-p)}},
};
const spb=60/song.bpm,sr=b=>Math.round(b*spb*RATE);
// notes for each track
const N={};for(const t of song.tracks)N[t.name]=[];
for(const c of song.clips){const ns=c.same!=null?song.clips[c.same].notes:c.notes;for(let r=0;r<c.for;r+=c.loop)for(const x of ns)if(r+x.at<c.for&&x.at<c.loop)N[c.track].push({at:c.at+r+x.at,len:min(x.len,c.for-r-x.at),p:x.p,vel:x.vel})}
const total=Math.ceil((sr(song.beats)+2*RATE)/B),master=[new Float32Array(total*B),new Float32Array(total*B)],stems={},trig={};
const st={};for(const id in nodes)st[id]={};
const boxes={};const most={};
for(const t of song.tracks){stems[t.name]=[new Float32Array(total*B),new Float32Array(total*B)];for(const x of t.nodes)if(x.is=='notes'){const ns=N[t.name].filter(q=>q.p>=x.v.lowest&&q.p<=x.v.highest).sort((a,b)=>a.at-b.at).map(q=>({...q,s:Math.round(sr(q.at)/B),e:Math.round(sr(q.at+q.len)/B)}));boxes[x.id]={ns,i:0,vs:[]};}}
const cuts={};const zero=()=>[new Float32Array(B),new Float32Array(B)];
for(let bl=0;bl<total;bl++){const b=bl*B/RATE/spb;
 for(const m of song.macros)m.ctl=val(m,'value',b)/100;
 for(const t of song.tracks){for(const x of t.nodes){const o=zero();const sum=k=>{for(const[f,into]of x.in)if(into==k){const y=nodes[f].out;for(let i=0;i<B;i++){o[0][i]+=y[0][i];o[1][i]+=y[1][i]}}};
  if(x.is=='lfo'){x.ctl=sin(2*PI*((b/x.v.cycle)%1))*val(x,'depth',b)/100;continue}
  if(x.is=='notes'){const q=boxes[x.id],v={...x.v};for(const k of['decay','release','sustain','attack'])v[k]=val(x,k,b);while(q.i<q.ns.length&&q.ns[q.i].s<=bl){const nt=q.ns[q.i++];if(x.choke)for(const o2 of t.nodes)if(o2.choke==x.choke)for(const y of boxes[o2.id].vs)if(y.nt.s<nt.s)y.cut=y.cut??1;if(v.play!='Poly')for(const y of q.vs)y.cut=y.cut??1;const s={};for(const y of x.inside)s[y.id]=mk[y.is]();q.vs.push({nt,s,ctl:{},rise:0,rising:true,left:1,from:0,now:0,let:false,loud:pow(nt.vel/127,2)*v.velocity/100+(1-v.velocity/100)})}
   most[x.id]=max(most[x.id]||0,q.vs.length);
   for(const y of q.vs){const held=v.until=='The end'?!y.fin:bl<y.nt.e;const ctx={ctl:y.ctl,held,pitch:y.nt.p};const outs={};let src=0,dn=0;for(const z of x.inside){const[L,R2]=zero();for(const[f]of z.in){const g=outs[f];for(let i=0;i<B;i++){L[i]+=g[0][i];R2[i]+=g[1][i]}}ctx.finished=false;run[z.is](z,y.s[z.id],b,L,R2,ctx);if(['kick','sampler','saw','noise'].includes(z.is)){src++;dn+=ctx.finished?1:0}outs[z.id]=[L,R2]}
    if(src&&dn==src)y.fin=true;
    if(!held&&!y.let){y.let=true;y.from=y.now;y.left=1}
    const fa=glide((y.let?v.release:v.decay)/3.0445);const fs2=x.in.filter(c=>c[1]=='out');
    for(let i=0;i<B;i++){let a;if(y.let){y.left=max(0,y.left-(y.left+.05)*fa);a=y.from*y.left}else if(y.rising){y.rise=min(1,y.rise+1000/(v.attack*RATE));if(y.rise>=1)y.rising=false;a=y.rise}else{y.left=max(0,y.left-(y.left+.05)*fa);a=y.left*(1-v.sustain/100)+v.sustain/100}
     y.now=a;if(y.cut!=null){y.cut=max(0,y.cut-1/240);a*=y.cut}a*=y.loud;for(const[f]of fs2){o[0][i]+=outs[f][0][i]*a;o[1][i]+=outs[f][1][i]*a}}
    y.dead=(y.let&&y.left==0)||y.cut===0}
   q.vs=q.vs.filter(y=>!y.dead);x.out=o;continue}
  sum('sound');
  if(x.is=='compressor'){const s=st[x.id],v={...x.v,threshold:min(0,max(-60,val(x,'threshold',b))),ratio:val(x,'ratio',b),release:val(x,'release',b)},d=glide(v.attack),u=glide(v.release);s.cut??=0;const tr=x.in.find(c=>c[1]=='trigger');const tx=tr?nodes[tr[0]].out:o;for(let i=0;i<B;i++){const h=max(abs(tx[0][i]),abs(tx[1][i])),ov=max(0,20*Math.log10(h+1e-9)-v.threshold),w=ov-ov/v.ratio;s.cut+=(w-s.cut)*(w>s.cut?d:u);const g=db(v.makeup-s.cut);o[0][i]*=g;o[1][i]*=g}s.max=max(s.max||0,s.cut);(s.log??=[]).push(s.cut)}
  else if(x.is=='stutter'){const s=st[x.id];const hold=val(x,'hold',b),slice=val(x,'slice',b);for(let i=0;i<B;i++){const bt=b+i/RATE/spb;let j=false;if(hold){if(!s.f)s.f={line:[[],[]],place:0,began:bt,slice,rep:0};const f=s.f;f.slice=slice;if(bt+1e-7-f.began>=f.slice){f.began+=f.slice;f.place=0;f.rep++;j=true}f.line[0].push(o[0][i]);f.line[1].push(o[1][i]);const q=pow(1-x.v.fade/100,f.rep);o[0][i]=f.line[0][f.place]*q;o[1][i]=f.line[1][f.place]*q;f.place++}else if(s.f){s.f=null;j=true}
    if(j){s.j=[(s.last||[0,0])[0]-o[0][i],(s.last||[0,0])[1]-o[1][i]];s.left=1}if(s.left>0){o[0][i]+=s.j[0]*s.left**2;o[1][i]+=s.j[1]*s.left**2;s.left-=1/144}s.last=[o[0][i],o[1][i]]}}
  else run[x.is](x,st[x.id].s??=mk[x.is]?.(),b,o[0],o[1],{ctl:{}});
  x.out=o}
  const g=lev(over[t.name]??t.level),far=a=>sin((1-min(100,max(0,a))/100)*PI/2),pan=t.pan||0,G=[g*far(pan),g*far(-pan)],raw=zero(),aft=zero();nodes[t.name+' raw'].out=raw;nodes[t.name+' level'].out=aft;for(const[f]of nodes[t.name+' mute'].in){const y=nodes[f].out;for(let i=0;i<B;i++)for(let c=0;c<2;c++){raw[c][i]+=y[c][i];const z=y[c][i]*G[c];aft[c][i]+=z;stems[t.name][c][bl*B+i]+=z;master[c][bl*B+i]+=z}}}}
// measuring: K-weighted loudness, bands, peaks
function biq(x,b0,b1,b2,a1,a2){const y=new Float32Array(x.length);let x1=0,x2=0,y1=0,y2=0;for(let i=0;i<x.length;i++){const o=b0*x[i]+b1*x1+b2*x2-a1*y1-a2*y2;x2=x1;x1=x[i];y2=y1;y1=o;y[i]=o}return y}
const kw=x=>biq(biq(x,1.53512485958697,-2.69169618940638,1.19839281085285,-1.69065929318241,.73248077421585),1,-2,1,-1.99004745483398,.99007225036621);
function lufs(s,a,z){let p=0;const k=s.k??=[kw(s[0]),kw(s[1])];for(const c of k)for(let i=a;i<z;i++)p+=c[i]*c[i]/(z-a);return -.691+10*Math.log10(p+1e-12)}
const peak=(s,a,z)=>{let m=0;for(const c of s.slice(0,2))for(let i=a;i<z;i++)m=max(m,abs(c[i]));return 20*Math.log10(m+1e-9)};
function bands(s,a,z){const e=[60,120,250,500,1000,2000,4000,8000,16000];let x=new Float32Array(z-a);for(let i=a;i<z;i++)x[i-a]=(s[0][i]+s[1][i])/2;return e.map(f=>{const w=2*PI*f/RATE,q=sin(w)/(2*1.2),n=1+q;const y=biq(x,q/n,0,-q/n,-2*cos(w)/n,(1-q)/n);let p=0;for(const v of y)p+=v*v/y.length;return(10*Math.log10(p+1e-12)).toFixed(0).padStart(4)}).join('')}
const sec=process.env.PARTS?[[0,16],[16,32],[32,48],[48,64],[112,128],[128,144],[144,160],[160,176],[224,240],[240,256]]:process.env.LONG?[[0,16],[32,64],[64,128],[128,144],[144,160],[160,232],[232,256]]:[[0,8],[8,16],[16,32],[32,48],[48,64]];const REF=process.env.REF;if(REF){const d=fs.readFileSync(REF).subarray(44),n=floor(d.length/6),a=[new Float32Array(n),new Float32Array(n)];for(let i=0;i<n;i++)for(let c=0;c<2;c++)a[c][i]=d.readIntLE((i*2+c)*3,3)/8388608;stems.HEARD=a}
const f1=x=>x.toFixed(1).padStart(6);
if(!process.env.SHORT)console.log('LUFS/peak by beats   ',sec.map(q=>q.join('-').padStart(13)).join(''));
if(!process.env.SHORT)for(const[k,s]of[['MIX',master],...Object.entries(stems)])console.log(k.padEnd(20),sec.map(([a,z])=>f1(lufs(s,sr(a),sr(z)))+'/'+f1(peak(s,sr(a),sr(z)))).join(''));
if(process.env.SHORT){let mx=0,o=0,gr=0;for(let i=0;i<master[0].length;i++){const m=max(abs(master[0][i]),abs(master[1][i]));mx=max(mx,m);if(m>.891)o++}console.log('=',process.argv.slice(4).join(' '),'mix by part',sec.map(([a,z])=>f1(lufs(master,sr(a),sr(z)))).join(''),' peak',(20*Math.log10(mx)).toFixed(1),'ms over',(o/48).toFixed(1),'| tracks, beats 32-48:',Object.entries(stems).map(([k,s])=>k+f1(lufs(s,sr(32),sr(48)))).join(' '),'\n   ',Object.entries(stems).filter(e=>'Bass Chord Drums'.includes(e[0])).map(([k,s])=>k+bands(s,sr(32),sr(48))).join(' | '));process.exit()}
console.log('bands 60..16k, beats 32-64');for(const[k,s]of[['MIX',master],...Object.entries(stems)])console.log(k.padEnd(8),bands(s,sr(32),sr(64)));
let ov=0,mx=0;for(let i=0;i<master[0].length;i++){const m=max(abs(master[0][i]),abs(master[1][i]));if(m>.891)ov++;mx=max(mx,m)}
console.log('peak',(20*Math.log10(mx)).toFixed(1),'samples over -1 dB',ov);
for(const id of['bduck','cduck'])if(st[id].log){const l=st[id].log;const at=b=>l[floor(sr(b)/B)].toFixed(1);console.log(id,'cut dB through the beat from beat 37:',[0,.05,.1,.2,.3,.4,.5,.6,.75,.95].map(x=>at(36+x)).join(' '))}
console.log('voices',JSON.stringify(most));
function wav(p,s,g=1){const n=s[0].length,b=Buffer.alloc(44+n*4);b.write('RIFF',0);b.writeUInt32LE(36+n*4,4);b.write('WAVEfmt ',8);b.writeUInt32LE(16,16);b.writeUInt16LE(1,20);b.writeUInt16LE(2,22);b.writeUInt32LE(RATE,24);b.writeUInt32LE(RATE*4,28);b.writeUInt16LE(4,32);b.writeUInt16LE(16,34);b.write('data',36);b.writeUInt32LE(n*4,40);for(let i=0;i<n;i++)for(let c=0;c<2;c++)b.writeInt16LE(Math.round(max(-1,min(1,s[c][i]*g))*32767),44+i*4+c*2);fs.writeFileSync(p,b)}
wav(out,master);
module.exports={stems,master};

module.exports.lufs=lufs;
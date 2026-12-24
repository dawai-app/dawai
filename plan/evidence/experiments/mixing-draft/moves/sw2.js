const {fft,load,RATE}=require('./lib.js'),{S,st,saw,svf}=require('./lib2.js');const W=4096,N=+(process.env.N||16);
function bright(L,R){const w=new Float64Array(W).map((_,i)=>.5-.5*Math.cos(2*Math.PI*i/W)),o=[];for(let a=0;a+W<=L.length;a+=W){const re=new Float64Array(W),im=new Float64Array(W);for(let i=0;i<W;i++){re[i]=L[a+i]*w[i];im[i]=R[a+i]*w[i];}fft(re,im);let e=0,c=0;for(let k=2;k<W/2;k++){const j=W-k,p=re[k]**2+im[k]**2+re[j]**2+im[j]**2;e+=p;c+=p*k*RATE/W;}o.push([e,e?c/e:0]);}return o;}
// notes: [start s, midi]; blocks: n
function sweep(L,R,notes,n=N){const LIM=+(process.env.LIM||.8);const b=bright(L,R),top=Math.max(...b.map(x=>x[0]));const T=L.length/RATE,pts=[];for(let k=0;k<n;k++){const q=b.slice(Math.floor(k*b.length/n),Math.floor((k+1)*b.length/n)).filter(x=>x[0]>top*.001).sort((a,b)=>a[1]-b[1]);if(!q.length)continue;const h=q.reduce((s,x)=>s+x[0],0)/2;let s=0;const hz=q.find(x=>(s+=x[0])>=h)[1];const a=k*T/n,z=(k+1)*T/n;let ps=notes.filter(x=>x[0]>=a-1e-6&&x[0]<z);if(!ps.length){const l=notes.filter(x=>x[0]<a);const m=Math.max(...l.map(x=>x[0]));ps=l.filter(x=>x[0]>m-.03);}pts.push([k,12*Math.log2(hz),ps.reduce((s,x)=>s+x[1],0)/ps.length,hz]);}
const m=pts.length,av=f=>pts.reduce((s,p)=>s+f(p),0)/m,cv=(f,g)=>{const a=av(f),b=av(g);return pts.reduce((s,p)=>s+(f(p)-a)*(g(p)-b),0);};
const T_=p=>p[0],Y=p=>p[1],P_=p=>p[2],tt=cv(T_,T_),pp=cv(P_,P_)+1e-9,tp=cv(T_,P_),rtp=tp/Math.sqrt(tt*pp);
let c=pp<.01?0:(cv(Y,P_)*tt-cv(Y,T_)*tp)/(tt*pp-tp*tp);c=Math.min(1,Math.max(0,c||0));const Z=p=>p[1]-c*p[2];
const by=cv(T_,Z)/tt*(n-1),r=cv(T_,Z)/Math.sqrt(tt*cv(Z,Z)+1e-12);const told=m>=.75*n&&Math.abs(rtp)<.7&&Math.abs(r)>=LIM&&Math.abs(by)>=3;const A={by,r},B={by:c,r:rtp};
return{told,raw:A.by.toFixed(1)+' r'+A.r.toFixed(2),rel:B.by.toFixed(1)+' r'+B.r.toFixed(2),hz:pts.length>8?'':pts.map(p=>p[3].toFixed(0)).join(' ')};}
module.exports={sweep};
if(require.main===module){const show=(n,r)=>console.log((r.told?'TOLD ':'     ')+n.padEnd(34),r.raw.padEnd(12),r.rel.padEnd(12),r.hz);
const P=s=>s.split(' ').map(x=>x.split(':').map(Number)).map(([b,n])=>[b/2,n]);
const syn=(notes,sec,cut,o={})=>{const N=sec*RATE,L=new Float64Array(N),f=svf('low',cut,1),vs=notes.map(([a,p],i)=>[a,(notes[i+1]?.[0]??sec),saw(440*st(p-69))]);let j=0;for(let i=0;i<N;i++){const t=i/RATE;while(j+1<vs.length&&t>=vs[j][1])j++;const[a,z,v]=vs[j];L[i]=f(v(t-a)*Math.min(1,(t-a)/.005,(z-t)/.02),t);}return[L,L];};
const A='0:45 1.5:52 2:57 3.5:55 4:60 6:59 6.5:55 8:41 9.5:48 10:53 11.5:57 12:43 13.5:50 14:59',ph=P(A),two=ph.concat(ph.map(([t,n])=>[t+8,n]));
const up=P('0:36 2:40 4:43 6:48 8:52 10:55 12:60 14:64'),one=[[0,45]],same=P('0:45 2:45 4:45 6:45 8:45 10:45 12:45 14:45');
const go=(n,no,sec,c)=>{const x=syn(no,sec,c);show(n,sweep(...x,no));};
go('phrase, still filter',ph,8,()=>800);go('phrase twice, still',two,16,()=>800);go('phrase, LFO 4 s',ph,8,t=>800*st(12*S(t/4)));go('phrase twice, LFO 8 s',two,16,t=>800*st(12*S(t/8)));go('phrase twice, LFO 16 s = all',two,16,t=>800*st(12*S(t/16)));
go('phrase twice, opens 2 oct',two,16,t=>400*st(24*t/16));go('phrase, opens 2 oct',ph,8,t=>400*st(24*t/8));go('phrase, closes 1 oct',ph,8,t=>1200*st(-12*t/8));
go('climbs 2 oct, still',up,8,()=>800);go('climbs, no filter',up,8,()=>18000);go('climbs, opens 2 oct',up,8,t=>400*st(24*t/8));go('climbs, closes 1 oct',up,8,t=>2000*st(-12*t/8));
go('held A2 opens 1 oct',one,8,t=>500*st(12*t/8));go('held A2 still',one,8,()=>500);go('same note, opens 1 oct',same,8,t=>500*st(12*t/8));go('opens in the last bar only',same,8,t=>t<6?500:500*st(12*(t-6)));
let w=load('wav/3synth.wav');show('synth3 (LFO 4 s)',sweep(...w.map(x=>x.slice(0,8*RATE)),ph));
w=load('wav/3reese.wav');show('reese3',sweep(...w.map(x=>x.slice(0,8*RATE)),P('0:29 3.5:32 4:29 7:32 8:37 11.5:39 12:36 14.5:32 15.25:31')));
w=load('wav/3pad.wav');for(const[a,b]of[[0,8],[0,16],[0,24]])show(`pad3 ${a}-${b} (as if one note)`,sweep(...w.map(x=>x.slice(a*RATE,b*RATE)),[[0,50]]));}

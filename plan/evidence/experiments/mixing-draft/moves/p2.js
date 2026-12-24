const {repeats,RATE}=require('./lib.js');
const PER=+process.argv[2]||4,AT=+process.argv[3]||.9,DIP=+process.argv[4]||2;
function steady(q){const n=Math.floor(q.lev[0].length/(PER*q.p));if(n<8)return false;let hit=0,all=0;const e=[];for(let k=0;k<n;k++){const a=Math.round(k*PER*q.p),b=Math.round((k+1)*PER*q.p);const s=[0,0,0,0];let w=0;for(let i=a;i<b;i++){const c=Math.cos(2*Math.PI*i/q.p),d=Math.sin(2*Math.PI*i/q.p);w+=q.lev[0][i]**2+q.lev[1][i]**2;s[0]+=c*q.lev[0][i];s[1]+=d*q.lev[0][i];s[2]+=c*q.lev[1][i];s[3]+=d*q.lev[1][i];}hit+=s.reduce((x,y)=>x+y*y,0)*2/(b-a);all+=w;e.push(w);}
if(hit<AT*all)return false;
// no dip: louder both before and after
let up=e.map(()=>0),m=0;for(let i=0;i<n;i++){up[i]=m;m=Math.max(m,e[i]);}m=0;for(let i=n-1;i>=0;i--){if(Math.min(up[i],m)>DIP*e[i])return false;m=Math.max(m,e[i]);}return true;}
function note(L,R){const W=4800;let P=[],all=0;for(let a=0;a<L.length;a+=1200){const l=new Float64Array(W),r=new Float64Array(W);l.set(L.subarray(a,a+W));r.set(R.subarray(a,a+W));const q=repeats(l,r);all+=q.E;if(q.p&&(q.ok||steady(q)))P.push([q.pitch,q.E]);}
P.sort((a,b)=>a[0]-b[0]);const h=P.reduce((s,x)=>s+x[1],0)/2;let s=0;const mid=P.find(x=>(s+=x[1])>=h);if(!mid)return null;let near=0,pp=0;for(const[x,e]of P)if(Math.abs(x-mid[0])<=.6){near+=e;pp+=x*e;}return near>=.5*all?pp/near:null;}
module.exports={note,steady};
if(require.main===module){
const make=(sec,f)=>{const N=sec*RATE|0,L=new Float64Array(N);for(let i=0;i<N;i++){const t=i/RATE;L[i]=Math.min(t/.005,(sec-t)/.02,1)*f(t);}return L;};
const hz=n=>440*2**((n-69)/12),S=x=>Math.sin(2*Math.PI*x);
const vib=(h,st,r)=>{let ph=0;return t=>{ph+=h*2**(st*S(r*t)/12)/RATE;return .5*S(ph);};};
let out='';for(const[st,r]of[[.1,11],[.2,6],[.5,6],[1,6],[.5,12]]){out+=`vibrato ${st} st ${r}/s: `;for(const h of[220,440,880,1500,2000,3000,4000]){const g=note(make(1,vib(h,st,r)),make(1,vib(h,st,r)));out+=g==null?`${h} none, `:`${h} off ${(100*(g-69-12*Math.log2(h/440))).toFixed(0)}c, `;}out+='\n';}console.log(out);
let bad=[],n=0;for(const root of[36,48,60,72,84,96])for(const ch of[[0,.25],[0,.5],[0,1],[0,1.5],[0,2],[0,3],[0,4],[0,5],[0,7],[0,9],[0,4,7],[0,3,7,10],[0,.5,1],[0,.3,.9,1.3]])for(const q of[1,.7,.5])for(const sec of [.3,1]){const x=make(sec,t=>ch.reduce((s,c,i)=>s+.2*(i?q:1)*S(hz(root+c)*t),0));const g=note(x,x);n++;if(g!=null)bad.push(`${root}+[${ch}] x${q} ${(hz(root+ch[1])-hz(root)).toFixed(0)}Hz`);}
console.log(n,'sine chords; with a pitch:',[...new Set(bad)].join(' | '));
let s=1;const rnd=()=>{s=(s*1103515245+12345)&0x7fffffff;return s/0x3fffffff-1;};let c=0,t=0;for(const f of[300,800,2000,4000])for(const Q of[3,10,30,100]){let a=0,b=0;const w=2*Math.PI*f/RATE,rr=1-w/2/Q;const x=make(1,()=>{const y=rnd()+2*rr*Math.cos(w)*a-rr*rr*b;b=a;a=y;return y*.001;});const g=note(x,x);t++;if(g!=null)c++,console.log('noise band',f,'Q',Q,'->',g.toFixed(1));}console.log('noise bands with a pitch',c,'of',t);
for(const [d,r] of [[.5,6],[.9,6],[.9,25]]){const x=make(1,t=>.4*S(2000*t)*(1-d/2+d/2*S(r*t)));console.log('tremolo',d,r,note(x,x));}
}

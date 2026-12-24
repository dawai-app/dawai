const {RATE}=require('./lib.js');const S=x=>Math.sin(2*Math.PI*x),st=x=>2**(x/12);
const saw=hz=>{const H=Math.min(300,Math.floor(20000/hz));return t=>{let s=0;for(let n=1;n<=H;n++)s+=S(n*hz*t)/n;return s*.3;};};
const mk=(sec,f,g)=>{const N=sec*RATE,L=new Float64Array(N),R=new Float64Array(N);for(let i=0;i<N;i++){const t=i/RATE,e=Math.min(1,t/.005);L[i]=e*f(t);R[i]=g?e*g(t):L[i];}return[L,R];};
let sd=0x2545f491;const rnd=()=>{sd^=sd<<13;sd^=sd>>>17;sd^=sd<<5;return (sd>>>0)/2147483648-1;};
// two-pole filter, cutoff as a function of time
function svf(kind,fc,q=.7){let a=0,b=0;return(x,t)=>{const g=Math.tan(Math.PI*Math.min(fc(t),20000)/RATE),k=1/q,a1=1/(1+g*(g+k)),v3=x-b,v1=a1*a+g*a1*v3,v2=b+g*v1;a=2*v1-a;b=2*v2-b;return kind=='low'?v2:x-k*v1-v2;};}
function reese(pan,sec=7.8,sine=.14){const F=43.65,a=saw(F*st(-.16)),b=saw(F*st(.16)),p=(pan+1)*Math.PI/4,gl=Math.cos(p),gr=Math.sin(p);const N=sec*RATE,out=[new Float64Array(N),new Float64Array(N)],hp=[0,1].map(()=>svf('high',()=>90)),lp=[0,1].map(()=>svf('low',t=>1000*st(9*S(t/8)),1));
for(let i=0;i<N;i++){const t=i/RATE,x=a(t),y=b(t),e=Math.min(1,t/.005),v=[x*gr+y*gl,x*gl+y*gr];for(let s=0;s<2;s++)out[s][i]=e*(lp[s](hp[s](Math.tanh(4*v[s]*.8)*.35,t),t)+sine*S(F*t));}return out;}
module.exports={S,st,saw,mk,rnd,svf,reese};

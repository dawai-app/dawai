// A square whose width moves: what lies between the multiples of the grid is wrong. Same maths as waves.rs, in 64 bits.
const fr=x=>x-Math.floor(x),P=(x,n)=>x>0?x**n:0,fall=d=>(P(2-d,4)-4*P(1-d,4))/24,cl=x=>Math.min(.5,Math.max(1e-7,Math.abs(x))),B=1/6,r=48000;
const saw=(p,s)=>2*p-1+2*(fall(p/s)-fall((1-p)/s));
function ours(hz,w){let m=[0,0];const y=[];for(let i=-8;i<r;i++){const t=fr(i*hz/r+1),st=hz/r,W=w(i),dw=W-w(i-1);const x=saw(fr(t-W),cl(st-dw))-saw(t,cl(st));const [b,mid]=m;m=[mid,x];if(i>=0)y.push(mid*(1+2*B)-(b+x)*B)}return y}
const plain=(hz,w)=>[...Array(r)].map((_,i)=>{const t=fr(i*hz/r),W=w(i);return t<W?2-2*W:-2*W});
function wrong(y,grid){let all=0,on=0;for(const v of y)all+=v*v/r;for(let k=0;k<r/2;k+=grid){const c=2*Math.cos(2*Math.PI*k/r);let a=0,b=0;for(const v of y){const x=v+c*a-b;b=a;a=x}const p=(a*a+b*b-c*a*b)/r/r;on+=k?2*p:p}return 10*Math.log10(Math.max(1e-15,all-on)/all)}
const step=y=>{let m=0;for(let i=1;i<y.length;i++)m=Math.max(m,Math.abs(y[i]-y[i-1]));return m};
for(const [hz,sw,g] of [[259,0,259],[259,37,37],[261,261,261],[261,1044,261],[1047,349,349],[1047,1047,1047]]){const w=i=>.5+.45*Math.sin(2*Math.PI*sw*i/r),a=ours(hz,w),b=plain(hz,w);console.log(hz,'Hz, width at',sw,': ours',wrong(a,g).toFixed(1),'step',step(a).toFixed(2),'| plain',wrong(b,g).toFixed(1),'step',step(b).toFixed(2))}
{const w=i=>.5+.45*Math.sin(2*Math.PI*1013*i/r),y=ours(261,w);console.log('the test: step',step(y).toFixed(4))}

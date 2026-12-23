// 1) A sine whose phase is pushed by another sine: is its pitch kept, and are there wrong notes at the top of a piano?
// 2) Two Tones on several notes: the same shape each time only if both start at 0.
const F=Math.PI*2;
function spec(x,R,f){let re=0,im=0;const N=x.length;for(let i=0;i<N;i++){const w=.5-.5*Math.cos(F*i/N);re+=x[i]*w*Math.cos(F*f*i/R);im+=x[i]*w*Math.sin(F*f*i/R)}return 4*Math.hypot(re,im)/N}
function pm(f,ratio,amt,R=48000,n=48000){const x=new Float64Array(n);for(let i=0;i<n;i++){const t=i/R;x[i]=Math.sin(F*(f*t+amt*Math.sin(F*f*ratio*t)))}return x}
const db=v=>(20*Math.log10(Math.max(v,1e-9))).toFixed(0);
for(const [f,ratio] of [[220,2],[880,2],[2093,2],[4186,2],[4186,3]])for(const amt of [.25,.5,1]){
 const x=pm(f,ratio,amt);let right=0;const wrong=[];
 // the sidebands at f + k*ratio*f. The ones above 24 kHz fold back to 48000-that
 for(let k=-14;k<=14;k++){const p=Math.abs(f+k*ratio*f);const s=p%48000,q=s>24000?48000-s:s;const v=spec(x,48000,q);if(p<24000)right=Math.max(right,v);else wrong.push([v,Math.round(q)])}
 wrong.sort((a,b)=>b[0]-a[0]);const top=wrong[0]||[0,0];
 console.log(`${f} Hz, second at x${ratio}, pushed by ${amt*100}%: strongest wrong note ${db(top[0]/right)} dB, at ${top[1]} Hz`)}

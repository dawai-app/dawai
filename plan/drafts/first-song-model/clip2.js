// Clipping by averaging the curve between neighbouring samples (its integral), at 1, 2 and 4 times the rate, then taken
// down with weights that are never negative, so it can't pass the ceiling. The input between samples is exact here.
const F=Math.PI*2,R=48000,n=48000;
const lc=x=>{x=Math.abs(x);return x+Math.log1p(Math.exp(-2*x))-Math.LN2};
const C={soft:[Math.tanh,lc],hard:[x=>Math.max(-1,Math.min(1,x)),x=>Math.abs(x)<=1?x*x/2:Math.abs(x)-.5],fold:[x=>Math.sin(x*Math.PI/2),x=>-Math.cos(x*Math.PI/2)*2/Math.PI]};
const amp=(x,f)=>{let re=0,im=0;for(let i=0;i<n;i++){const w=.5-.5*Math.cos(F*i/n);re+=x[i]*w*Math.cos(F*f*i/R);im+=x[i]*w*Math.sin(F*f*i/R)}return 4*Math.hypot(re,im)/n};
const tri=o=>{const w=[];for(let k=-(o-1);k<o;k++)w.push((o-Math.abs(k))/(o*o));return w};
for(const [name,[g,G]] of Object.entries(C))for(const push of [4,16])for(const o of [0,1,2,4]){const row=[];let peak=0;for(const f of [1047,2093,4186]){const s=i=>push*Math.sin(F*f*i/(R*(o||1)));
 const y=new Float64Array(n);const a=i=>{const p=s(i-1),q=s(i);return Math.abs(q-p)<1e-5?g((p+q)/2):(G(q)-G(p))/(q-p)};
 const w=o>1?tri(o):[1];for(let i=0;i<n;i++){if(!o)y[i]=g(s(i));else{let t=0;w.forEach((c,k)=>t+=c*a(i*o+k));y[i]=t}peak=Math.max(peak,Math.abs(y[i]))}
 const base=amp(y,f);let worst=0;for(let p=3;p<120;p+=2){let q=(p*f)%R;if(p*f<R/2)continue;if(q>R/2)q=R-q;if(q%f===0||q>20000)continue;worst=Math.max(worst,amp(y,q))}row.push((20*Math.log10(worst/base)).toFixed(0))}
 console.log(name,'pushed '+(20*Math.log10(push)).toFixed(0)+' dB',o?`averaged, x${o}`:'plain       ','wrong notes at 1047/2093/4186 Hz:',row.join(' / '),'dB  peak',peak.toFixed(3))}

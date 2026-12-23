const R=48000,had=x=>{for(let h=1;h<8;h*=2)for(let i=0;i<8;i+=2*h)for(let j=i;j<i+h;j++){const a=x[j],b=x[j+h];x[j]=a+b;x[j+h]=a-b}for(let i=0;i<8;i++)x[i]*=Math.SQRT1_2/2};
const hou=x=>{let s=0;for(const v of x)s+=v;s/=4;for(let i=0;i<8;i++)x[i]=x[i]-s};
export const MAX=[61.3,68.9,76.1,84.7,93.7,103.9,113.3,127.1]; // ms
export function room({size=.4,T=1.8,tone=.4,matrix='had',diff=4,dg=.6,small=.12,lens=MAX,cross=2500,rate=R,dl=[4.7,7.3,11.9,18.1],mod=0,modHz=.5,turn=true},secs,input=[1,1]){
 const k=small**(1-size),d=lens.map(m=>Math.round(m*k*rate/1000)),N=1<<15,L=lens.map(()=>[new Float64Array(N),new Float64Array(N)]),lo=lens.map(()=>[0,0]);
 const ks=Math.max(.35,Math.sqrt(k)),dd=dl.slice(0,diff).map(m=>Math.max(1,Math.round(m*ks*rate/1000))),D=dd.map(()=>[new Float64Array(8192),new Float64Array(8192)]);
 const g=d.map(n=>10**(-3*n/(T*rate))),Th=T*(1-.95*tone)||T,gh=d.map(n=>10**(-3*n/(Th*rate))),kf=1-Math.exp(-2*Math.PI*cross/rate);
 const mean=g.reduce((a,b)=>a+b*b,0)/8,inn=Math.sqrt(1-mean)/2;
 const n=Math.floor(secs*rate),out=[new Float32Array(n),new Float32Array(n)],x=[new Float64Array(8),new Float64Array(8)];
 for(let i=0;i<n;i++){
  const s=typeof input==='function'?input(i):i?[0,0]:input;let l=s[0],r=s[1];
  for(let j=0;j<diff;j++){const a=D[j],w=i&8191,o=(i-dd[j])&8191;for(const c of [0,1]){const v=c?r:l,old=a[c][o],p=v+old*dg*(c&&j%2?-1:1);a[c][w]=p;const y=old-p*dg*(c&&j%2?-1:1);c?r=y:l=y}}
  let ol=0,or=0;
  for(let j=0;j<8;j++)for(const c of [0,1]){let v;if(!mod)v=L[j][c][(i-d[j])&(N-1)];else{const q=d[j]-mod+mod*Math.sin(2*Math.PI*(i/rate*modHz*(1+.13*j)+j*.377)),w=Math.floor(q),p=q-w,B=L[j][c],a=B[(i-w+1)&(N-1)],b=B[(i-w)&(N-1)],cc=B[(i-w-1)&(N-1)],e=B[(i-w-2)&(N-1)];v=b+.5*p*(cc-a+p*(2*a-5*b+4*cc-e+p*(3*(b-cc)+e-a)))}lo[j][c]+=kf*(v-lo[j][c]);x[c][j]=g[j]*lo[j][c]+gh[j]*(v-lo[j][c])}
  for(let j=0;j<8;j++){ol+=x[0][j]*(j&1?-1:1);or+=x[1][j]*(j&2?-1:1)}
  out[0][i]=ol/2;out[1][i]=or/2; // power of 8 lines
  (matrix==='had'?had:hou)(x[0]);(matrix==='had'?had:hou)(x[1]);
  for(let j=0;j<8;j++){const a=x[0][j],b=x[1][j],w=i&(N-1);// a quarter turn between the sides
   const c=Math.SQRT1_2;L[j][0][w]=c*(a+b)+inn*l*(j&1?-1:1)*1;L[j][1][w]=c*(b-a)+inn*r*(j&4?-1:1)}
 }
 return out}
export function fft(re,im){const n=re.length;for(let i=1,j=0;i<n;i++){let b=n>>1;for(;j&b;b>>=1)j^=b;j^=b;if(i<j){[re[i],re[j]]=[re[j],re[i]];[im[i],im[j]]=[im[j],im[i]]}}for(let l=2;l<=n;l<<=1){const a=-2*Math.PI/l,cw=Math.cos(a),sw=Math.sin(a);for(let i=0;i<n;i+=l){let c=1,s=0;for(let k=0;k<l/2;k++){const p=i+k,q=p+l/2,x=re[q]*c-im[q]*s,y=re[q]*s+im[q]*c;re[q]=re[p]-x;im[q]=im[p]-y;re[p]+=x;im[p]+=y;const t=c*cw-s*sw;s=c*sw+s*cw;c=t}}}}
// loudest pitch above its third-octave surroundings, 100..8000 Hz, after undoing the decay, from time `from`
export function ring(y,T,from,rate=R,len=1<<16){const re=new Float64Array(len),im=new Float64Array(len),s=Math.floor(from*rate);for(let i=0;i<len;i++){const w=.5-.5*Math.cos(2*Math.PI*i/len);re[i]=(y[s+i]||0)*w*10**(3*i/(T*rate))}fft(re,im);const p=new Float64Array(len/2);for(let i=0;i<len/2;i++)p[i]=re[i]**2+im[i]**2;const c=new Float64Array(len/2+1);for(let i=0;i<len/2;i++)c[i+1]=c[i]+p[i];let w=0,at=0;for(let i=Math.round(100*len/rate);i<8000*len/rate;i++){const a=Math.floor(i/1.12),b=Math.floor(i*1.12);const v=p[i]*(b-a)/(c[b]-c[a]);if(v>w){w=v;at=i*rate/len}}return [10*Math.log10(w),at]}
export function decay(y,rate=R,a=-5,b=-35){let e=0;const n=y.length,c=new Float64Array(n);for(let i=n-1;i>=0;i--){e+=y[i]*y[i];c[i]=e}const f=l=>{for(let i=0;i<n;i++)if(10*Math.log10(c[i]/c[0])<l)return i/rate;return NaN};return (f(b)-f(a))*60/(a-b)}

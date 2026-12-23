// The same phrase four times: the tempo from 126 to 96 over 1 bar and over 8, then `time` turned with Slide and with Fade.
// Turned: 0.75 to 0.5 by hand at beat 16, a jump to 1 at beat 32, and back to 0.75 at beat 48.
const fs=require('fs');const {R,B,clock,echo,click}=require('./echo.js');const P2=Math.PI*2;
const S=30; // seconds each
const chordA=[57,60,64,67],chordG=[55,58,62,65],stabs=[[1.5,chordA],[4.75,chordA],[9.5,chordA],[12.75,chordG]];
function phrase(beat){const n=S*R,x=new Float64Array(n),at=i=>{const k=i>>5;return beat[k]+(beat[k+1]-beat[k])*(i/B-k)};const starts=[];let c=[];for(let b=0;b<200;b+=16)for(const[s,ch]of stabs)starts.push([b+s,ch]);let j=0;
 for(let i=0;i<n&&j<starts.length;i++)if(at(i)>=starts[j][0]){c.push([i,starts[j][1]]);j++}
 for(const[i0,ch]of c){let l=0,b=0;const ph=ch.flatMap(()=>[Math.random(),Math.random()]);for(let k=0;k<R*.6&&i0+k<n;k++){const t=k/R;let v=0;ch.forEach((p,q)=>[-.07,.07].forEach((d,w)=>{const h=440*2**((p+d-69)/12)/R,z=q*2+w;ph[z]=(ph[z]+h)%1;const u=ph[z];let s=u*2-1;if(u<h)s-=(u/h+u/h-u*u/h/h-1);else if(u>1-h){const r=(u-1)/h;s-=r*r+r+r+1}v+=s}));const cut=Math.min(9000,640*2**(2.5*Math.exp(-t*14))),g=Math.tan(Math.PI*cut/R),q=1/1.7,a=1/(1+g*(g+q)),nw=v-l,bd=a*(b+g*nw),lo=l+g*bd;b=2*bd-b;l=2*lo-l;const e=Math.min(1,t*1000)*(t<.17?1:Math.exp(-(t-.17)*34));x[i0+k]+=lo*e*.05}}
 // a soft kick on every beat, so the tempo is heard
 const kick=new Float64Array(n);let nb=0;for(let i=0;i<n;i++)if(at(i)>=nb){let u=0;for(let k=0;k<R*.3&&i+k<n;k++){const t=k/R;kick[i+k]+=Math.sin(P2*u)*(1-t/.3)**2*.32;u+=47*2**(38/12*Math.exp(-t/.015))/R}nb++}
 return {x,kick,at}}
const lines=[];const parts=[];
const {run}=require('./two.js');const turned=b=>b<16?.75:b<18?.75-.25*(b-16)/2:b<32?.5:b<32.04?1:b<48?1:.75;const st={at:0,long:1,from:126,to:126};
for(const[name,g,time,motion]of [['1-tempo-over-1-bar',{at:16,long:4,from:126,to:96},()=>.75,'slide'],['2-tempo-over-8-bars',{at:8,long:32,from:126,to:96},()=>.75,'slide'],['3-time-turned-slide',st,turned,'slide'],['4-time-turned-fade',st,turned,'fade']]){const beat=clock(S+1,g),{x,kick}=phrase(beat);const e=run(x,beat,{way:'count',motion,time,back:.62});const o=new Float64Array(S*R);let top=0;for(let i=0;i<o.length;i++){o[i]=(x[i]+e.wet[i]*.8+kick[i])*Math.min(1,(o.length-i)/R);top=Math.max(top,Math.abs(o[i]))}lines.push(`${name}: loudest ${(20*Math.log10(top)).toFixed(1)} dB, fades ${e.fades}`);parts.push([name,o])}
for(const[n,o]of parts){const d=Buffer.alloc(44+o.length*2);d.write('RIFF',0);d.writeUInt32LE(36+o.length*2,4);d.write('WAVEfmt ',8);d.writeUInt32LE(16,16);d.writeUInt16LE(1,20);d.writeUInt16LE(1,22);d.writeUInt32LE(R,24);d.writeUInt32LE(R*2,28);d.writeUInt16LE(2,32);d.writeUInt16LE(16,34);d.write('data',36);d.writeUInt32LE(o.length*2,40);for(let i=0;i<o.length;i++)d.writeInt16LE(Math.max(-32767,Math.min(32767,Math.round(o[i]*32767))),44+i*2);fs.writeFileSync('/work/echo/'+n+'.wav',d)}
console.log(lines.join('\n'));

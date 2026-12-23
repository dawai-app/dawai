import {room,ring,decay} from './room.mjs';
const corr=(a,b)=>{let x=0,y=0,z=0;for(let i=0;i<a.length;i++){x+=a[i]*b[i];y+=a[i]**2;z+=b[i]**2}return x/Math.sqrt(y*z)};
const noise=[];{let s=1;for(let i=0;i<4*48000;i++){s=(s*1664525+1013904223)>>>0;noise.push((s/2**32*2-1)*10**(-3*i/(1.8*48000)))}}
console.log('noise ring',ring(noise,1.8,.1).map(x=>x.toFixed(1)).join(' @ '));
for(const matrix of ['had','hou'])for(const diff of [0,4])for(const [size,T] of [[0,.4],[.4,1.8],[1,6],[0,3]]){const y=room({size,T,tone:0,matrix,diff},Math.min(6,T*1.3)+1.5);
 // echoes: share of samples beyond one deviation in 20 ms from 40 ms on, against a Gaussian's 0.317
 const dens=t=>{const a=y[0].subarray(t*48,t*48+960);let v=0;for(const q of a)v+=q*q;v=Math.sqrt(v/960);let c=0;for(const q of a)if(Math.abs(q)>v)c++;return (c/960/.3173).toFixed(2)};
 console.log(matrix,'diff',diff,'size',size,'T',T,'decay',decay(y[0]).toFixed(2),'ring',ring(y[0],T,.1).map(x=>x.toFixed(1)).join(' @ '),'late',ring(y[0],T,Math.min(3,T*.6)).map(x=>x.toFixed(1)).join(' @ '),'density 30/80/200ms',dens(30),dens(80),dens(200),'L/R',corr(...y).toFixed(2))}

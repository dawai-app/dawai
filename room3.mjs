import {room,ring,decay} from './room.mjs';
const A=[61.3,68.9,76.1,84.7,93.7,103.9,113.3,127.1],B=[41.3,48.7,55.9,63.1,71.9,80.3,91.7,103.1],C=[31.7,41.9,53.3,61.1,73.9,86.3,97.1,109.9];
const d1=[4.7,7.3,11.9,18.1],d2=[5.3,9.1,15.7,27.1],d3=[7.9,13.7,23.9,37.3];
for(const [n,lens] of [['A',A],['B',B],['C',C]])for(const [m,dl] of [['d1',d1],['d2',d2],['d3',d3]])for(const dg of [.6,.7]){const o=[];
 for(const [size,T] of [[0,.4],[0,1.5],[.5,1.8],[1,6]]){const y=room({size,T,tone:0,small:.2,lens,dl,dg,diff:4,mod:16,modHz:.7,matrix:'had'},Math.min(6,T*1.3)+1.5);
 const a=[ring(y[0],T,.1),ring(y[1],T,.1),ring(y[0],T,Math.min(3,T*.6))].map(x=>x[0]);
 const dens=t=>{const a=y[0].subarray(t*48,t*48+960);let v=0;for(const q of a)v+=q*q;v=Math.sqrt(v/960);let c=0;for(const q of a)if(Math.abs(q)>v)c++;return (c/960/.3173).toFixed(2)};
 o.push(`${size}/${T}: ${Math.max(...a).toFixed(1)} d ${dens(50)} ${dens(100)} ${dens(200)}`)}
 console.log(n,m,dg,o.join(' | '))}

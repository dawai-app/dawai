import {room,ring,decay} from './room.mjs';
const N=48000*2;
for(const small of [.12,.2])for(const [diff,mod,hz] of [[0,0,0],[0,8,.5],[0,16,.5],[0,16,1],[4,8,.5],[4,16,.7],[2,16,.7]]){
 const o=[];for(const [size,T] of [[0,.4],[0,1.5],[.4,1.8],[1,6]]){const y=room({size,T,tone:0,small,diff,mod,modHz:hz,matrix:'had'},Math.min(6,T*1.3)+1.5);
 const a=[ring(y[0],T,.1),ring(y[1],T,.1),ring(y[0],T,Math.min(3,T*.6))].map(x=>x[0]);o.push(`${size}/${T}: ${Math.max(...a).toFixed(1)} T ${decay(y[0]).toFixed(2)}`)}
 console.log('small',small,'diff',diff,'mod',mod,hz,'|',o.join(' | '))}

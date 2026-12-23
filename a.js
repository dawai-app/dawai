const {find,wav,R}=require('./hits.js');
const s=wav('first-song.wav'),g=R*60/126;
console.log('length s',s[0].length/R,'beats',s[0].length/g);
for(const [a,b] of [[0,8],[8,24],[24,40],[40,64],[8,64]]){
 const p=s.map(c=>c.slice(Math.round(a*g),Math.round(b*g)));
 const t0=Date.now(),h=find(p);const ms=Date.now()-t0;
 const truth=[];for(let q=0;q<(b-a)*4;q++)truth.push(q*g/4);
 const used=new Set(),off=[],miss=[];
 for(const t of truth){let bi=-1,bd=.025*R;h.forEach((x,i)=>{const d=Math.abs(x.at-t);if(d<bd&&!used.has(i)){bd=d;bi=i}});if(bi<0)miss.push(a+t/g);else{used.add(bi);off.push([(h[bi].at-t)/48,a+t/g])}}
 off.sort((x,y)=>x[0]-y[0]);
 console.log(a,b,'true',truth.length,'found',h.length,'right',off.length,'extra',h.length-off.length,'ms',ms);
 console.log(' worst',off.filter(o=>Math.abs(o[0])>1.5).map(o=>o[0].toFixed(1)+'@'+o[1]).join(' '));
 console.log(' missed',miss.join(' '));
 console.log(' extra at',h.filter((_,i)=>!used.has(i)).map(x=>(a+x.at/g).toFixed(2)).join(' '));
}

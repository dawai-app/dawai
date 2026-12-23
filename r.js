const X=[],H=require('./h3.js'),{placer}=require('./h4.js'),L=require('./more.js');
const o={near:.2,from:60,end:1,need:.25,rise_db:4,grow:99,slack:1.5,med:0,ahead:+process.env.AH||10};for(const [n,s,E] of L){const h=H.find(s,{...o,grow:-99,place:placer(s,{...o,full:1})},E);const r=[];for(const x of h){(s.truth.some(t=>Math.abs(t-x.at)<.025)?r:X).push([+(x.stands-x.g).toFixed(1),x.at.toFixed(3),+x.stands.toFixed(1),+x.g.toFixed(1),n])}
 r.sort((a,b)=>a[0]-b[0]);if(r.length)console.log(n.padEnd(20),r.length+'/'+s.truth.length,r.slice(0,6).map(x=>x.slice(0,4).join('/')).join('  '))}

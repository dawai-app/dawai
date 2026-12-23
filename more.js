const C=require('./cases.js'),{levels}=require('./h2.js');const S=C.S;const L=[];const fs=require('fs'),W=process.env.W||1;fs.mkdirSync('cache',{recursive:true});
const add=(n,s)=>{const f='cache/'+W+'-'+n.replace(/[^\w.-]/g,'_')+'.bin';let E;if(fs.existsSync(f)){const b=fs.readFileSync(f),a=new Float64Array(b.buffer.slice(b.byteOffset,b.byteOffset+b.length)),B=a[0];E=[];for(let i=1;i<a.length;i+=B)E.push(a.subarray(i,i+B))}else{E=levels(s);const B=E[0].length,a=new Float64Array(1+E.length*B);a[0]=B;E.forEach((e,i)=>a.set(e,1+i*B));fs.writeFileSync(f,Buffer.from(a.buffer))}L.push([n,s,E])};const g=60/126;
const quick=process.env.Q,G=process.env.G||'012';
if(G.includes('0')){
add('drums',C.drums(48000));for(const [b,sd,q] of [[122,1,1],[140,3,1],[100,2,1],[122,4,.5],[90,5,1],[170,6,1]]){add('mix'+b+'q'+q,C.mix(48000,{bpm:b,seed:sd,quiet:q}));add('drums'+b+'q'+q,C.drums(48000,{bpm:b,quiet:q}))}
add('drums@0',C.drums(48000,{t0:0}));add('drums-26',(()=>{const s=C.drums(48000);for(const c of s)for(let i=0;i<c.length;i++)c[i]*=.05;return s})());
add('bass',C.bass(48000));add('song8',C.song(8,24));add('song24',C.song(24,40));add('song40',C.song(40,56));add('song8.13',C.song(8.13,24.13,[...Array(64).keys()].map(q=>(q/4+.12)*g)));add('song0',C.song(0,8,[0,1,2,3,4,5,6,7,.5,1.5,2.75,3.5,4.5,4.75,5.5,6.75,7.5,.75].sort((a,b)=>a-b).map(b=>b*g)));
}
for(let sd=1;sd<=(quick?3:10);sd++){if(!G.includes(sd%2?'1':'2'))continue;for(const o of [{},{det:.15},{det:.03},{cut:400},{up:[0,4,7]},{root:45},{up:[0],root:33}])for(const a of [.005,.4]){const x=C.held(48000,a,sd,o);add((a>.1?'swell ':'held ')+JSON.stringify(o)+sd,x)}
 for(const lv of [.2]){add('noise'+sd,C.noise(48000,sd,8));
 const b=C.noise(48000,sd+50,8);for(const c of b){let l=0;for(let i=0;i<c.length;i++){l+=.03*(c[i]-l);c[i]=l*3}}add('dark noise'+sd,b);
 const p=S.blank(48000,4);const n=C.noise(48000,sd+90,4);for(let c=0;c<2;c++)for(let i=0;i<p[0].length;i++)p[c][i]=i<48000?0:n[c][i];p.truth=[1];add('noise starts'+sd,p)}}
module.exports=L;

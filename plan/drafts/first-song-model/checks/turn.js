// the level each quarter of a beat round bar 33, 37 and 41
const fs=require('fs'),R=48000,b=fs.readFileSync(process.argv[2]).subarray(44),g=R*60/126,o=[];const L=(a,z)=>{let e=0,m=0;for(let i=a|0;i<(z|0);i++)for(let c=0;c<2;c++){const v=b.readInt16LE((i*2+c)*2)/32768;e+=v*v;m=Math.max(m,Math.abs(v))}return (10*Math.log10(e/(z-a)/2+1e-12)).toFixed(0)};
for(const bar of [33,37,41,57,61])console.log('bar',bar,'beats -2 to +4:',Array.from({length:12},(_,k)=>L(((bar-1)*4-2+k/2)*g,((bar-1)*4-2+(k+1)/2)*g)).join(' '))

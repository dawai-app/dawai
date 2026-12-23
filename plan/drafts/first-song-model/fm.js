// two sines by hand: into tune (semitones) or into phase. How far the pitch moves, by counting cycles of the carrier
const R=48000,n=R*4,f=220,ratio=1;for(const st of [2,7,12,24]){let c=0,m=0,turns=0;for(let i=0;i<n;i++){const s=Math.sin(2*Math.PI*m);m=(m+f*ratio/R)%1;turns+=f*2**(st*s/12)/R}console.log('tune +-'+st+' st: pitch moves',(12*Math.log2(turns/(f*n/R))).toFixed(2),'st')}
console.log('phase: the turns added are never more than the amount, so the pitch moves 0');

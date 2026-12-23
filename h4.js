const H=require('./h3.js');
// split into versions of the sound; energy in 0.5 ms pieces, with n sub-pieces
function versions(s,cuts){const R=s.R,n=s[0].length,P=R/2000,K=Math.ceil(n/P)+1,out=cuts.map(()=>new Float64Array(K));
 cuts.forEach((hz,v)=>{const a=hz?1-Math.exp(-2*Math.PI*hz/R):0;for(const c of s){let l1=c[0]||0,l2=0;for(let i=0;i<n;i++){let x=c[i];if(hz){l1+=a*(x-l1);x-=l1;l2+=a*(x-l2);x-=l2}out[v][Math.floor(i/P)]+=x*x/P}}});return out}
const DP={cuts:[800,5000],near:0,before:16,after:4,rise:.15,floor:1e-6,bias:[0,0,0]};
function placer(s,o={}){o={...DP,...o};const V=versions(s,o.cuts),early=H.loudAtOnce(s);const before=V.map(q=>{let a=0,n=0;for(let i=100;i<200&&i<q.length;i++,n++)a+=q[i];return early&&n?a/n:0});const tops=V.map(q=>q.reduce((a,b)=>Math.max(a,b),0));let pk=0;for(const c of s)for(const x of c)pk=Math.max(pk,Math.abs(x));const top=o.peak?pk*pk:tops[0];
 return (q_,from,to)=>{let best=null;V.forEach((q,v)=>{const f=top*o.floor,Q=i=>(i<0?before[v]:q[i]||0)+f;
  let r=0,at=0,A,B;const rs=[];for(let i=Math.max(0,from);i<to;i++){let a=0,b=0;for(let k=1;k<=o.before;k++)a+=Q(i-k);for(let k=0;k<o.after;k++)b+=Q(i+k);const x=10*Math.log10(b/o.after/(a/o.before));rs.push([x,i,a/o.before,b/o.after]);if(x>r)r=x}
  if(r>0)for(let j=0;j<rs.length;j++)if(rs[j][0]>=r-o.near*r){while(j+1<rs.length&&rs[j+1][0]>rs[j][0])j++;[,at,A,B]=rs[j];break}
  if(r>0){let i=Math.max(0,at-(o.walk??o.after));while(i<at&&Q(i)<A+o.rise*(B-A))i++;let mx=0;for(let k=at-(o.look??44);k<=at-6;k++){let a=0;for(let z=0;z<4;z++)a+=Q(k+z);mx=Math.max(mx,a/4)}const g=10*Math.log10(B/mx);if(!best||r>best.r)best={r,i,v,g}}});if(best&&o.log)o.log.push([best.i/2000,best.r,best.v,best.g]);return best&&best.r>=(o.rise_db||0)?(o.full?{i:best.i,g:best.g}:best.i):null}}
module.exports={placer};
if(require.main===module){const L=require(process.env.L||'./nov.js');
 for(const a of process.argv.slice(2)){const o={near:.2,from:60,end:1,...eval('('+a+')')};let out=[],xn=0,xs=0,xh=0,m=0,mh=0;for(const [n,s,E] of L){const r=H.score(s,H.find(s,{...o,place:placer(s,{...o,full:1})},E));const k=r.extra.length;if(/noise/.test(n))xn+=k;else if(/swell/.test(n))xs+=k;else xh+=k;if(/0.5/.test(n))mh+=r.n-r.right;else m+=r.n-r.right;const f5=r.off.filter(x=>Math.abs(x)>5).length,f1=r.off.filter(x=>Math.abs(x)>1).length;if(k||r.right<r.n||f1)out.push(n+` ${r.right}/${r.n}`+(k?' EXTRA '+r.extra.slice(0,4).join(' '):'')+(f1?` >1:${f1} >5:${f5} ${r.bad.slice(0,6).join(' ')}`:''))}
 console.log(a,`EXTRA noise ${xn} swell ${xs} other ${xh} MISSED ${m} quiet ${mh}`);if(process.env.V)console.log('   '+out.join('\n   '))}}

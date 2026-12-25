// The pieces every view uses: knobs, notes, automation, fills, patches and levels.
const css=n=>getComputedStyle(document.documentElement).getPropertyValue(n).trim();
const INK=css('--ink'),DIM=css('--dim'),BGC=css('--bg'),ACC=css('--acc'),FONT=css('--font');
const alpha=(h,a)=>h+Math.round(clamp(a)*255).toString(16).padStart(2,'0');
function Canvas(h,draw,a={}){const c=$('canvas',a);if(h)c.style.height=h+'px';const x=c.getContext('2d');onFrame(c,()=>{const w=c.clientWidth,H=c.clientHeight,d=devicePixelRatio||1;if(c.width!==Math.round(w*d)||c.height!==Math.round(H*d)){c.width=Math.round(w*d);c.height=Math.round(H*d)}x.setTransform(d,0,0,d,0,0);x.clearRect(0,0,w,H);x.font='11px '+FONT;draw(x,w,H)});return c}
function rr(x,a,b,w,h,r){x.beginPath();x.roundRect(a,b,Math.max(1,w),Math.max(1,h),r);x.fill()}
function drag(el,start){el.addEventListener('pointerdown',e=>{const mv=start(e);if(!mv)return;e.preventDefault();el.setPointerCapture(e.pointerId);const m=q=>mv(q),u=q=>{el.removeEventListener('pointermove',m);el.removeEventListener('pointerup',u);el.removeEventListener('pointercancel',u);mv(q,true)};el.addEventListener('pointermove',m);el.addEventListener('pointerup',u);el.addEventListener('pointercancel',u)})}
const btn=(l,f,a={})=>$('button',{type:'button',onclick:f,...a},l);

/* knobs: solid arc is where you left it, faint arc is what other things add */
const arc=(m,r,a,b)=>{const p=q=>(m+r*Math.sin(q)).toFixed(2)+' '+(m-r*Math.cos(q)).toFixed(2);return`M${p(a)}A${r} ${r} 0 ${b-a>Math.PI?1:0} 1 ${p(b)}`},K0=-2.36,KR=4.72;
function Knob(p,{size=44,c='var(--acc)',note=true}={}){const m=size/2,r=m-4;const val=sv('path',{style:'stroke:'+c}),live=sv('path',{class:'kl',style:'stroke:'+c}),hand=sv('line',{class:'kh'});
 const s=sv('svg',{width:size,height:size},sv('path',{d:arc(m,r,K0,K0+KR),class:'kt'}),live,val,hand),read=$('span',{class:'kr'});
 const k=$('div',{class:'knob',tabindex:0,role:'slider','aria-label':p.n,'aria-valuemin':0,'aria-valuemax':100},s,$('span',{class:'kn'},p.n),read,note&&p.by&&$('span',{class:'kb'},'moved by '+p.by));
 let was='';onFrame(k,()=>{const e=eff(p),key=p.v.toFixed(3)+e.toFixed(3);if(key===was)return;was=key;const a=K0+KR*p.v,b=K0+KR*e;val.setAttribute('d',arc(m,r,K0,a+.001));live.setAttribute('d',Math.abs(a-b)>.01?arc(m,r,Math.min(a,b),Math.max(a,b)):'');for(const[i,q]of[[1,.25],[2,.72]]){hand.setAttribute('x'+i,m+Math.sin(b)*r*q);hand.setAttribute('y'+i,m-Math.cos(b)*r*q)}read.textContent=p.f(e);k.setAttribute('aria-valuenow',Math.round(e*100))});
 const set=v=>{p.v=clamp(v);if(S.rec)record(p);else touch(p)};
 drag(k,e=>{const y=e.clientY,v=p.v;k.focus();if(ramp&&M[ramp.m]===p)ramp=null;return(q,end)=>{set(v+(y-q.clientY)/160);if(end&&Math.abs(p.v-v)>.02)say('You',`moved ${p.n} to ${p.f(p.v)}`)}});
 k.addEventListener('keydown',e=>{const d={ArrowUp:.02,ArrowRight:.02,ArrowDown:-.02,ArrowLeft:-.02}[e.key];if(d){e.preventDefault();set(p.v+d)}});return k}

function lines(x,w,h,b0,b1){const px=w/(b1-b0),q=px>40?.25:px>12?1:px>3?4:16;for(let b=Math.ceil(b0/q)*q;b<=b1;b+=q){x.fillStyle=alpha(INK,b%16===0?.2:b%4===0?.12:b%1===0?.06:.03);x.fillRect(Math.round((b-b0)*px),0,1,h)}}
/* notes: the piano roll and the step grid are the same thing */
function Roll(t,{h=200,range=()=>[0,editing(t).len],origin=()=>0,span=null}={}){const R=()=>t.kind==='steps'?t.rows.length:t.rows,stp=t.kind==='steps';let grab=null;
 const c=Canvas(h,(x,w,H)=>{const cl=editing(t),[b0,b1]=range(),o=origin(),rh=H/R(),px=w/(b1-b0),X=b=>(b-b0)*px,e0=o,e1=span?o+span():b1;
  if(!stp)for(let r=0;r<R();r++)if([1,3,6,8,10].includes((r+5)%12)){x.fillStyle=alpha(INK,.035);x.fillRect(0,H-(r+1)*rh,w,rh)}
  if(stp&&px>16)for(let b=Math.max(e0,Math.floor(b0*4)/4);b<Math.min(b1,e1);b+=.25)for(let r=0;r<R();r++){x.fillStyle=alpha(INK,b%1<.01?.11:.05);rr(x,X(b)+1,r*rh+2,px/4-2,rh-4,3)}
  lines(x,w,H,b0,b1);
  for(let k=Math.max(0,Math.floor((b0-o)/cl.len));o+k*cl.len<Math.min(b1,e1);k++)for(const n of cl.notes){const s=o+k*cl.len+n.s;if(s+n.l<b0||s>b1||s>=e1)continue;const y=stp?n.p*rh+2:H-(n.p+1)*rh;x.fillStyle=alpha(t.c,.5+n.v*.5);rr(x,X(s)+1,y,stp?Math.max(3,px/4-2):n.l*px-1,stp?rh-4:rh-1,3);if(n===grab){x.strokeStyle=INK;x.stroke()}}
  if(stp){t.rows.forEach((r,i)=>{const tw=x.measureText(r).width;x.fillStyle=BGC;rr(x,3,i*rh+4,tw+8,16,3);x.fillStyle=INK;x.fillText(r,7,i*rh+16)})}
  const ph=view==='Song'?(clipOf(t)===cl&&sounding(t)?clipPos(t):-1):S.abs%cl.len;x.fillStyle=ACC;if(ph>=b0&&ph<=b1)x.fillRect(X(ph),0,2,H)},{class:'roll','aria-label':t.name+' notes'});
 const at=e=>{const q=c.getBoundingClientRect(),[b0,b1]=range(),L=editing(t).len,b=b0+(e.clientX-q.left)/q.width*(b1-b0)-origin(),f=clamp((e.clientY-q.top)/q.height,0,.999);return{b:((b%L)+L)%L,p:stp?Math.floor(f*R()):R()-1-Math.floor(f*R())}};
 const find=a=>editing(t).notes.find(n=>n.p===a.p&&a.b>=n.s-.01&&a.b<n.s+(stp?.25:n.l));
 drag(c,e=>{const a=at(e),L=editing(t);let n=find(a);if(stp){if(n)L.notes.splice(L.notes.indexOf(n),1);else L.notes.push({s:Math.floor(a.b*4)/4,p:a.p,l:.22,v:.9});return()=>{}}
  if(!n){n={s:Math.floor(a.b*4)/4,p:a.p,l:.5,v:.85};L.notes.push(n)}grab=n;const off=a.b-n.s;return(q,end)=>{const z=at(q);n.s=clamp(Math.round((z.b-off)*4)/4,0,L.len-.25);n.p=clamp(z.p,0,t.rows-1);if(end)grab=null}});
 c.addEventListener('dblclick',e=>{const L=editing(t);if(stp)return;const a=at(e);L.notes=L.notes.filter(n=>!(n.p===a.p&&a.b>=n.s-.3&&a.b<n.s+n.l+.3))});return c}

const page=(len=64)=>()=>{const b=Math.floor(songBeat()/len)*len;return[b,b+len]};
const AUTO=T.map((t,i)=>({p:t.chain[Math.min(1,t.chain.length-1)].p[0],n:t.chain[Math.min(1,t.chain.length-1)].p[0].n,pts:Array.from({length:17},(_,k)=>[k*16,clamp(.5+.35*Math.sin(k*.9+i)+(k%4===3?.1:0))])}));
// Settings whose automation is off, because a hand or a ramp has moved them. It stays off until someone asks for it back. Recording is asking for it.
const OFF=new Set(),touch=p=>{if(!OFF.has(p)&&AUTO.some(a=>a.p===p)){OFF.add(p);changed()}};
const offNames=()=>{const l=[...OFF].map(p=>Object.values(M).includes(p)?p.n:T[AUTO.findIndex(a=>a.p===p)].name+' '+p.n.toLowerCase());return l.length<3?l.join(' and '):`${l[0]}, ${l[1]} and ${l.length-2} more`};
function record(p){const a=AUTO[S.sel],b=songBeat();if(a.p!==p)OFF.delete(a.p);a.p=p;if(OFF.delete(p))changed();a.n=p.n;a.pts=a.pts.filter(q=>Math.abs(q[0]-b)>1.5);a.pts.push([b,p.v]);a.pts.sort((x,y)=>x[0]-y[0])}
function AutoLane(i,{h=64,range=page()}={}){const c=Canvas(h,(x,w,H)=>{const[b0,b1]=range(),X=b=>(b-b0)/(b1-b0)*w,Y=v=>6+(1-v)*(H-12),a=AUTO[i],t=T[i],off=OFF.has(a.p);lines(x,w,H,b0,b1);x.beginPath();a.pts.forEach(([b,v],k)=>k?x.lineTo(X(b),Y(v)):x.moveTo(X(b),Y(v)));x.strokeStyle=off?alpha(t.c,.35):t.c;x.lineWidth=2;x.stroke();x.lineTo(X(a.pts.at(-1)[0]),H);x.lineTo(X(a.pts[0][0]),H);x.fillStyle=alpha(t.c,off?.05:.14);x.fill();x.fillStyle=INK;a.pts.forEach(([b,v])=>{x.beginPath();x.arc(X(b),Y(v),3.5,0,7);x.fill()});x.fillText(a.n+(S.rec?' (recording your moves)':off?': automation off':''),7,15);x.fillStyle=ACC;x.fillRect(X(songBeat()),0,2,H)},{class:'lane auto','aria-label':'Automation'});
 drag(c,e=>{const q=c.getBoundingClientRect(),[b0,b1]=range(),A=AUTO[i],f=z=>[b0+clamp((z.clientX-q.left)/q.width)*(b1-b0),clamp(1-(z.clientY-q.top-6)/(q.height-12))],s=f(e);let p=A.pts.find(k=>Math.abs(k[0]-s[0])<(b1-b0)*.012);if(!p){p=s;A.pts.push(p);A.pts.sort((x,y)=>x[0]-y[0])}p[1]=s[1];return z=>{p[1]=f(z)[1]}});return c}

const FILLS=T.map((_,i)=>i===7?[[78,2,2],[94,1,3],[95,1,4],[126,2,3]]:i===1?[[94,2,3]]:i===2?[[79,1,4]]:[]),RATES=['1/4','1/8','1/16','1/32'];
function Fills(i,{h=88,range=page(16)}={}){const c=Canvas(h,(x,w,H)=>{const[b0,b1]=range(),px=w/(b1-b0),rh=H/4;RATES.forEach((r,k)=>{x.fillStyle=alpha(INK,k%2?.02:.05);x.fillRect(0,k*rh,w,rh)});lines(x,w,H,b0,b1);RATES.forEach((r,k)=>{x.fillStyle=DIM;x.fillText(r,7,k*rh+rh/2+4)});FILLS[i].forEach(([b,l,k])=>{if(b+l<b0||b>b1)return;const n=l*[1,2,4,8][k-1],s=l*px/n;for(let j=0;j<n;j++){x.fillStyle=alpha(T[i].c,1-.5*j/n);rr(x,(b-b0)*px+j*s,(k-1)*rh+3,s-1,rh-6,2)}});x.fillStyle=ACC;const p=songBeat();if(p>=b0&&p<=b1)x.fillRect((p-b0)*px,0,2,H)},{class:'lane fills','aria-label':'Stutter fills'});
 drag(c,e=>{const q=c.getBoundingClientRect(),[b0,b1]=range(),B=z=>b0+clamp((z.clientX-q.left)/q.width)*(b1-b0),k=1+clamp(Math.floor((e.clientY-q.top)/q.height*4),0,3),s=Math.floor(B(e)*2)/2,F=FILLS[i],o=F.findIndex(f=>f[2]===k&&B(e)>=f[0]&&B(e)<f[0]+f[1]);if(o>=0){F.splice(o,1);return()=>{}}const f=[s,.5,k];F.push(f);return z=>{f[1]=Math.max(.5,Math.ceil(B(z)*2)/2-s)}});return c}

/* the patch: solid lines are sound, dashed lines are controls */
function Patch(t,{h=270}={}){const svg=sv('svg',{class:'wires'}),inner=$('div',{class:'pin'},svg),box=$('div',{class:'patch',style:`height:${h}px`},inner),w=n=>Math.max(28+n.p.length*62,96);let X=16;
 const add=(n,x,y,k)=>{const e=$('div',{class:'node '+k,style:`left:${x}px;top:${y}px`},$('b',{},n.t),$('div',{class:'np'},n.p.map(p=>Knob(p,{size:34,c:k==='mod'?'var(--dim)':t.c,note:false}))),n.x);e.X=x;e.Y=y;drag(e,ev=>{if(ev.target.closest('.knob,select'))return;const a=ev.clientX-e.X,b=ev.clientY-e.Y;return q=>{e.X=clamp(q.clientX-a,0,2000);e.Y=clamp(q.clientY-b,0,h-50);e.style.left=e.X+'px';e.style.top=e.Y+'px'}});inner.append(e);return e};
 const first=add({t:'Notes',p:[]},X,30,'io');X+=94;const ch=t.chain.map(n=>{const e=add(n,X,14,'snd');X+=w(n)+30;return e});const end=add({t:'Mixer',p:[]},X,30,'io');inner.style.minWidth=X+90+'px';
 const wires=[],all=[first,...ch,end],wire=(a,b,m)=>{const p=sv('path',{class:m?'w m':'w',style:m?null:'stroke:'+t.c});svg.append(p);wires.push([p,a,b,m])};
 all.slice(1).forEach((b,i)=>wire(all[i],b,0));t.mods.forEach((m,i)=>wire(add(m,ch[m.to[0]].X-14,h-102,'mod'),ch[m.to[0]],1));
 if(t.trig>=0){const to=ch.at(-1),sel=$('select',{'aria-label':'Compressor trigger',onchange:()=>{t.trig=+sel.value;paint();changed()}},T.filter(q=>q!==t).map(q=>$('option',{value:q.i,selected:q.i===t.trig},q.name))),e=add({t:'Trigger from',p:[],x:sel},to.X+6,h-88,'mod trig');wire(e,to,1);const w=wires.at(-1)[0],paint=()=>{w.style.cssText='opacity:1;stroke-dasharray:none;stroke-width:2.5;stroke:'+T[t.trig].c};paint()}
 onFrame(box,()=>wires.forEach(([p,a,b,m])=>{const ax=a.X+(m?a.offsetWidth/2:a.offsetWidth),ay=a.Y+(m?0:18),bx=b.X+(m?b.offsetWidth/3:0),by=b.Y+(m?b.offsetHeight:18);p.setAttribute('d',m?`M${ax} ${ay}C${ax} ${(ay+by)/2} ${bx} ${(ay+by)/2} ${bx} ${by}`:`M${ax} ${ay}C${ax+22} ${ay} ${bx-22} ${by} ${bx} ${by}`)}));return box}

function Level(t,{vert=true,h=120}={}){let sm=0;const c=Canvas(h,(x,w,H)=>{sm=Math.max(level(t),sm*.9);x.fillStyle=alpha(INK,.1);x.fillRect(0,0,w,H);x.fillStyle=t.c;if(vert){x.fillRect(0,H-sm*H,w,sm*H);x.fillStyle=INK;x.fillRect(0,clamp(H-t.vol*H-1,0,H-3),w,3)}else{x.fillRect(0,0,sm*w,H);x.fillStyle=INK;x.fillRect(clamp(t.vol*w-1,0,w-3),0,3,H)}},{class:'level',role:'slider',tabindex:0,'aria-label':t.name+' level'});drag(c,e=>{const set=z=>{const q=c.getBoundingClientRect();t.vol=clamp(vert?1-(z.clientY-q.top)/q.height:(z.clientX-q.left)/q.width)};set(e);return set});return c}
const Mute=t=>{const b=btn('Mute',e=>{e.stopPropagation();t.mute=!t.mute;b.classList.toggle('on',t.mute)},{class:'tiny','aria-label':'Mute '+t.name});return b};
const Side=t=>t.trig>=0?watch($('span',{class:'side',title:'Its compressor is triggered by '+T[t.trig].name}),()=>'Trigger: '+T[t.trig].name):null;

function mini(x,w,h,t,k,a=1){const c=t.clips[k],R=t.kind==='steps'?t.rows.length:t.rows;x.fillStyle=alpha(t.c,a);for(const n of c.notes)x.fillRect(n.s/c.len*w,t.kind==='steps'?(n.p+.2)*h/R:h-(n.p+1)*h/R,Math.max(2,n.l/c.len*w-1),Math.max(2,h/R*.65))}
function drawRow(x,w,h,t,b0,b1){const px=w/(b1-b0),X=b=>(b-b0)*px,R=t.kind==='steps'?t.rows.length:t.rows,big=h>30;for(const a of t.arr){const s=X(a.s*4),e=X((a.s+a.n)*4);if(e<0||s>w)continue;const cl=a.clip,l=Math.max(0,s+4),r=Math.min(w,e)-2;x.fillStyle=alpha(t.c,.2);rr(x,s+1,2,e-s-2,h-4,4);x.fillStyle=t.c;x.fillRect(s+1,2,3,h-4);if(r<=l)continue;x.save();x.beginPath();x.rect(l,0,r-l,h);x.clip();const top=big?18:4,H=h-top-5;x.fillStyle=alpha(t.c,.9);for(let k=0;k*cl.len<a.n*4;k++){const q=a.s*4+k*cl.len;if(q>b1||q+cl.len<b0)continue;for(const n of cl.notes)x.fillRect(X(q+n.s),t.kind==='steps'?top+(n.p+.2)*H/R:top+H-(n.p+1)*H/R,Math.max(1,n.l*px-.5),Math.max(1.5,H/R*.65))}if(big){x.fillStyle=INK;x.fillText(cl.name,Math.max(9,s+10),14)}x.restore()}}
function flags(x,p,X,h){x.fillStyle=WHO[p.who];x.fillRect(X,0,2,h);x.beginPath();x.arc(X+1,5,4.5,0,7);x.fill()}

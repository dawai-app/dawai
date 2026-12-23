const {chromium}=require('/opt/aaw/node_modules/playwright');const fs=require('fs');
const D='/work/dawai/plan/design/',O='/work/shots/';
(async()=>{const br=await chromium.launch(),p=await br.newPage({viewport:{width:1440,height:900}});const errs=[];p.on('pageerror',e=>errs.push(e.message));p.on('console',m=>m.type()==='error'&&errs.push(m.text()));
const ok=(n,c,x='')=>console.log(c?'ok  ':'BAD ',n,x);
await p.goto('file://'+D+'index.html');await p.waitForTimeout(400);
const st=()=>p.evaluate(()=>({a:LOOP.a,b:LOOP.b,on:LOOP.on,beat:songBeat(),shown:getComputedStyle(loopBtn).display!=='none',txt:loopBtn.innerText.trim(),pend:pend.map(q=>q.at-barNow()),V:[V.s,V.n],drag:draft}));
const box=()=>p.locator('.ruler canvas').boundingBox();
const X=async bar=>{const r=await box(),s=await st();return r.x+((bar*4-s.V[0])/s.V[1])*r.width};
const Y=async(o=27)=>(await box()).y+o;
const drag=async(f,t,shot,oy)=>{const y=await Y(oy),x0=await X(f),x1=await X(t);await p.mouse.move(x0,y);await p.mouse.down();await p.mouse.move((x0+x1)/2,y,{steps:4});await p.mouse.move(x1,y,{steps:4});if(shot)await p.screenshot({path:O+shot,clip:{x:0,y:0,width:1440,height:260}});await p.mouse.up();await p.waitForTimeout(80)};
let s=await st();ok('no button at first',!s.shown);
await p.keyboard.press('l');s=await st();ok('L with no band does nothing',!s.shown&&!s.on);
await p.mouse.click(await X(40.5),await Y());s=await st();ok('click jumps, no band',Math.floor(s.beat/4)===40&&!s.shown,s.beat);
await drag(16.3,17.3,null,8);s=await st();ok('drag on the sections makes no band',!s.shown);
await drag(16.4,19.6,'l-draft.png');s=await st();ok('17-20 on, jumped in',s.on&&s.a===16&&s.b===20&&s.beat>=64&&s.beat<80,JSON.stringify(s));ok('text',s.txt==='Looping 17–20',s.txt);
await p.screenshot({path:O+'l-on.png'});
const run=await p.evaluate(async()=>{const seen=[],n0=pend.map(q=>q.at-S.abs/4);S.bpm=960;let out=0,flips=0,l=songBeat();const t=performance.now();while(performance.now()-t<2500){await new Promise(requestAnimationFrame);const b=songBeat();if(b<64||b>=80)out++;if(b<l)flips++;l=b;const f=heardBar(barNow()+8);if(f<16||f>19)out++}S.bpm=122;return{out,flips,landed:log.slice(0,3).map(q=>q.what+' bar '+q.bar),neg:pend.filter(q=>q.at<=barNow()).length}});ok('goes round, never outside',run.out===0&&run.flips>=1&&!run.neg,JSON.stringify(run));
await p.screenshot({path:O+'l-road.png',clip:{x:0,y:0,width:1440,height:140}});
await drag(20,24);s=await st();ok('end dragged to 24',s.on&&s.a===16&&s.b===24,JSON.stringify([s.a,s.b]));
await drag(16,18);s=await st();ok('start dragged to 19',s.a===18&&s.b===24);
await drag(24,20);await drag(18,16);s=await st();ok('back to 17-20',s.a===16&&s.b===20);
await p.mouse.click(await X(17.5),await Y());s=await st();ok('click inside keeps it on',s.on&&Math.floor(s.beat/4)===17);
await p.keyboard.press('l');s=await st();ok('L off, plays on, no jump',!s.on&&s.shown&&s.txt==='Loop 17–20'&&s.beat>=64,s.txt);
await p.screenshot({path:O+'l-off.png'});
await p.evaluate(()=>{seek(79.9)});await p.evaluate(()=>S.abs=79.5);await p.waitForTimeout(700);s=await st();ok('off: plays past bar 20',s.beat>=80,s.beat);
await p.click('.loop');s=await st();ok('one click turns it back on',s.on&&s.beat>=64&&s.beat<80);
await p.click('.loop');s=await st();ok('button turns it off',!s.on);await p.keyboard.press('l');
await p.mouse.click(await X(50.5),await Y());s=await st();ok('click outside jumps, loop off',!s.on&&Math.floor(s.beat/4)===50);
await drag(63.2,60.2);s=await st();ok('last bars backwards',s.a===60&&s.b===64&&s.on);
await p.evaluate(()=>{S.abs=255.8});await p.waitForTimeout(400);s=await st();ok('goes round at the end of the song',s.beat>=240,s.beat);
await drag(8.2,8.9);s=await st();ok('one bar',s.b-s.a===1&&s.txt==='Looping 9',s.txt);await p.screenshot({path:O+'l-one.png',clip:{x:0,y:0,width:1440,height:260}});
await drag(16.4,19.6);await p.click('.hd >> nth=3');await p.waitForTimeout(900);await p.screenshot({path:O+'l-zoom.png'});await p.click('.hd >> nth=3');await p.waitForTimeout(900);
for(const v of ['2','3','1']){await p.keyboard.press(v);await p.waitForTimeout(150);s=await st();ok('view '+v+' has the button',s.shown&&s.on);if(v==='2')await p.screenshot({path:O+'l-clips.png'})}
await p.evaluate(()=>launch(T[2],1));await p.evaluate(()=>{T[2].over=true});
for(const w of [1440,1320,1319,1280,1279,1180,1100]){await p.setViewportSize({width:w,height:800});await p.waitForTimeout(80);for(const on of [true,false]){const r=await p.evaluate(on=>{setLoop(on);const t=document.querySelector('.top');return{t:loopBtn.innerText.trim(),over:t.scrollWidth-t.clientWidth,body:Math.max(...[...t.children].map(e=>e.getBoundingClientRect().right))-innerWidth,tip:loopBtn.title,tempo:getComputedStyle(document.querySelector('.bpm')).display}},on);console.log(w,on,JSON.stringify(r))}
if(w===1440||w===1100||w===1319)await p.screenshot({path:O+'l-top-'+w+'.png',clip:{x:0,y:0,width:w,height:60}})}
await p.setViewportSize({width:1440,height:900});
const keys=await p.$$eval('.fm button',b=>b.map(e=>e.dataset.k));let bad=[];for(const k of keys){await p.evaluate(k=>{window.FOUND=null;document.querySelector(`[data-k=${k}]`).click()},k);await p.waitForFunction(()=>window.FOUND!==null,null,{timeout:3000}).catch(()=>{});if(!await p.evaluate(()=>FOUND))bad.push(k);await p.keyboard.press('Escape')}ok('all features found '+keys.length,!bad.length,bad);
ok('no page errors',!errs.length,errs.join('|'));
if(process.argv[2]==='retake'){for(const [k,f] of [['1','song'],['2','clips'],['3','sound']]){await p.goto('file://'+D+'index.html');await p.waitForTimeout(300);await p.evaluate(()=>setLoop(true,16,20));await p.keyboard.press(k);await p.waitForTimeout(700);await p.screenshot({path:D+f+'.png'})}}
await br.close()})().catch(e=>{console.error(e);process.exit(1)});

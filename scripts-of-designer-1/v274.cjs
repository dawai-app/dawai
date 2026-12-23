// One browser, one page. Drives #274 by hand-like steps, takes pictures, and says what it saw.
const {chromium}=require(process.env.PW);(async()=>{
const b=await chromium.launch(),p=await b.newPage({viewport:{width:1440,height:900}});p.setDefaultTimeout(5000);p.setDefaultNavigationTimeout(40000);
p.on('pageerror',e=>console.log('ERROR',e.message));p.on('console',m=>m.type()==='error'&&console.log('console',m.text().slice(0,200)));
const go=async q=>{await p.goto('http://localhost:5310/?view=Song&'+q);await p.locator('.ruler-strip, .blank').first().waitFor();await p.waitForTimeout(400)},shot=n=>p.screenshot({path:'v-'+n+'.png'}),
bar=async()=>p.locator('.ruler-strip').getAttribute('aria-valuetext'),whole=()=>p.getByRole('button',{name:'Whole song'}).count(),grid=()=>p.getByRole('button',{name:/^Grid/}).innerText(),names=()=>p.locator('.track-name').first().boundingBox();
const strip=async()=>p.locator('.ruler-strip').boundingBox();
const step=async(n,f)=>{try{await f()}catch(e){console.log('FAILED',n,e.message.slice(0,200))}};
await go('state=sevens');
await step('zoom',async()=>{const s=await strip(),n0=await names();console.log('start:',await bar(),'whole button',await whole(),await grid());await shot('start');
 await p.mouse.move(s.x+s.width*.5,s.y+150);await p.keyboard.down('Control');for(let i=0;i<6;i++){await p.mouse.wheel(0,-40);await p.waitForTimeout(30)}await p.keyboard.up('Control');await p.waitForTimeout(150);
 const n1=await names();console.log('pinched: whole',await whole(),await grid(),'names stayed',n0.x===n1.x&&n0.y===n1.y);await shot('pinched');
 await p.mouse.wheel(300,0);await p.waitForTimeout(150);await shot('scrolled');
 for(const k of ['+','+','+','+'])await p.keyboard.press(k);await p.waitForTimeout(150);console.log('four + keys:',await grid());await shot('close');
 await p.keyboard.press('0');await p.waitForTimeout(150);console.log('0: whole button',await whole(),await grid())});
await step('ruler',async()=>{const s=await strip();await p.mouse.click(s.x+s.width*.3,s.y+12);await p.waitForTimeout(100);console.log('ruler click:',await bar());await p.locator('.ruler-strip').focus();await p.keyboard.press('ArrowRight');await p.waitForTimeout(80);console.log('right:',await bar());await p.keyboard.press('End');await p.waitForTimeout(80);console.log('End:',await bar());await p.keyboard.press('+');await p.keyboard.press('+');await p.keyboard.press('Home');await p.waitForTimeout(150);console.log('zoomed, Home:',await bar());await shot('home');});
await step('grid',async()=>{await p.getByRole('button',{name:/^Grid/}).click();await p.getByRole('menuitemcheckbox',{name:'1/8',exact:true}).click();await p.getByRole('button',{name:/^Grid/}).click();await p.getByRole('menuitemcheckbox',{name:'Triplets'}).click();console.log('grid 1/8 + triplets:',await grid());await p.keyboard.press('2');await p.waitForTimeout(300);await shot('clips');console.log('in Clips:',await grid());await p.keyboard.press('1');await p.waitForTimeout(300);console.log('back in Song:',await grid(),'whole',await whole())});
await step('open',async()=>{await p.locator('.track-name').nth(3).click();await p.waitForTimeout(300);await shot('open');await p.getByRole('button',{name:'Whole song'}).click();await p.waitForTimeout(200);console.log('Whole song keeps the track open:',await p.locator('.song-track.open').count());await shot('open-whole')});
for(const s of (process.env.STATES||'').split(',').filter(Boolean))await step(s,async()=>{await go('state='+s);await shot('s-'+s)});
await b.close()})()

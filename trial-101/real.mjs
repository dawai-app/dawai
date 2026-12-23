import {spawn} from 'node:child_process'; import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'
const data=fs.mkdtempSync(path.join(os.tmpdir(),'look-'))
const p=spawn('/work/dawai/target/debug/dawai',['--stepped','--first-song','--data',data,'--agents-port','0','--window-port','0'],{stdio:['pipe','pipe','pipe']})
p.stderr.on('data',d=>console.log('ERR',String(d).trim()))
let buf='';const lines=[];const waits=[]
p.stdout.on('data',d=>{buf+=d;let n;while((n=buf.indexOf('\n'))>=0){const l=buf.slice(0,n);buf=buf.slice(n+1);waits.length?waits.shift()(l):lines.push(l)}})
const line=()=>lines.length?Promise.resolve(lines.shift()):new Promise(r=>waits.push(r))
const say=async o=>{p.stdin.write(JSON.stringify(o)+'\n');return line()}
setTimeout(()=>{console.log('TIMEOUT');p.kill();process.exit(1)},40000)
const ready=JSON.parse(await line());console.log(ready, fs.readdirSync(data))
const key=fs.readFileSync(path.join(data,'agents-key'),'utf8').trim().split('\n').pop().replace(/"/g,'')
const url=`http://127.0.0.1:${ready.agents_port}/mcp/${key}`
let id=0
const rpc=async(method,params)=>{const r=await fetch(url,{method:'POST',headers:{'content-type':'application/json',accept:'application/json, text/event-stream','mcp-protocol-version':'2025-06-18'},body:JSON.stringify({jsonrpc:'2.0',id:++id,method,params})});const t=await r.text();try{return JSON.parse(t.replace(/^event:.*\n/,'').replace(/^data: /,''))}catch{return {http:r.status,t}}}
console.log(JSON.stringify(await rpc('initialize',{protocolVersion:'2025-06-18',capabilities:{},clientInfo:{name:'try',version:'1'}})).slice(0,200))
const look=async a=>{const t=performance.now();const r=await rpc('tools/call',{name:'look',arguments:a});const x=r.result?.content?.[0]?.text??JSON.stringify(r);console.log(`\n>>> look ${JSON.stringify(a)}  ${(performance.now()-t).toFixed(0)} ms, ${[...x].length} characters${r.result?.isError?' REFUSED':''}`);return x}
let t=await look({});console.log(t);const me=/You are (\w+)/.exec(t)[1]
t=await look({me,at:['Bass']});console.log(t.slice(0,1500),'\n...\n',t.slice(-500))
const run=JSON.parse(fs.readFileSync(fs.readdirSync(data).map(f=>path.join(data,f)).find(f=>{try{return JSON.parse(fs.readFileSync(f)).window_secret}catch{}})))
const ws=new WebSocket(`ws://127.0.0.1:${ready.window_port}`);const got=[]
ws.onmessage=async m=>got.push(typeof m.data==='string'?m.data:Buffer.from(await m.data.arrayBuffer()).toString())
await new Promise((r,e)=>{ws.onopen=r;ws.onerror=e})
ws.send(JSON.stringify({is:'hello',version:1,secret:run.window_secret}));await new Promise(r=>setTimeout(r,1200))
ws.send(JSON.stringify({is:'edit',ask:1,steps:[{set:'n92',field:'set.cutoff',now:555},{set:'t82',field:'name',now:'Samples'}]}));await new Promise(r=>setTimeout(r,500))
console.log('window heard:',got.slice(-2).map(x=>x.slice(0,300)))
t=await look({me});console.log(t.split('\n\n').slice(0,4).join('\n\n'))
t=await look({me});console.log(t.split('\n\n').slice(0,3).join('\n\n'))
console.log(await look({me,at:['samples']}).then(x=>x.slice(0,300)))
console.log((await look({me,at:['t82']})).slice(0,300))
console.log(await look({me,at:['nothing here']}));console.log(await look({at:['bass']}).then(x=>x.slice(0,200)))
await say({do:'play'});await say({do:'go on',samples:96000});t=await look({me});console.log(t.split('\n').slice(0,6).join('\n'))
let all=await Promise.all(Array.from({length:10},()=>rpc('tools/call',{name:'look',arguments:{me}})));console.log('ten at once:',new Set(all.map(r=>r.result.isError??false)))
ws.close();p.kill('SIGTERM');await new Promise(r=>p.on('exit',(c)=>{console.log('ended',c);r()}));fs.rmSync(data,{recursive:true});process.exit(0)

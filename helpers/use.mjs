import fs from 'fs';
const key=fs.readFileSync('/work/real/data/agents-key','utf8').trim();
const url=JSON.parse(fs.readFileSync('/work/real/mcp.json')).mcpServers.dawai.url;
const hide=t=>String(t).replaceAll(key,'<KEY>').replaceAll(key.slice(1),'<PART OF KEY>');
const [kind,me]=process.argv.slice(2);
const sdk=kind==='new'?await import('@modelcontextprotocol/client'):{...(await import('@modelcontextprotocol/sdk/client/index.js')),...(await import('@modelcontextprotocol/sdk/client/streamableHttp.js'))};
const seen=[];
const spy=async(u,i)=>{const r=await fetch(u,i);const h=new Headers(i?.headers);let m='';try{m=JSON.parse(i.body).method}catch{};seen.push(`${i?.method??'GET'} ${m} v=${h.get('mcp-protocol-version')??'-'} -> ${r.status}`);return r};
const open=async(at=url,opts={})=>{const c=new sdk.Client({name:'try',version:'1'},kind==='new'?{versionNegotiation:{mode:'auto'},...opts}:opts);await c.connect(new sdk.StreamableHTTPClientTransport(new URL(at),{fetch:spy}));return c};
const say=r=>(r.isError?'[refused] ':'')+r.content[0].text.replaceAll('\n',' / ');
try{
let c=await open();
console.log('instructions:',(c.getInstructions?.()??'').slice(0,70)+'...');
console.log('tools:',(await c.listTools()).tools.map(t=>t.name));
const look=(c,a)=>c.callTool({name:'look',arguments:a}).then(say);
const first=await look(c,me?{me}:{});console.log(first);
const name=first.match(/You are ([^.,]+)/)[1];
await c.close();c=await open();
console.log('again, new connection:',await look(c,{me:name}));
console.log(await look(c,{me:name,bras:'1'}));
console.log(await look(c,{me:'The Person'}));
const ten=await Promise.all(Array.from({length:10},()=>look(c,{me:name})));console.log('ten at once:',ten.filter(t=>t.startsWith(`You are ${name}`)).length);
await c.close();
console.log([...new Set(seen)].join('\n'));
await open(url.slice(0,-1)+(url.endsWith('0')?'1':'0')).then(()=>console.log('LET IN'),e=>console.log('wrong key:',hide(e.message).slice(0,260)));
}catch(e){console.log('FAILED',hide(e.stack).slice(0,900));console.log(seen.join('\n'))}

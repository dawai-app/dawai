import json,os,re,struct,subprocess,sys,threading,time,urllib.request,shutil,wave
B='/work/dawai-h'; R='/work/real/run'; shutil.rmtree(R,True); os.makedirs(R+'/songs'); env=dict(os.environ,HOME=R)
def start(*more):
    p=subprocess.Popen([B,'--data',R+'/data','--agents-port','0','--window-port','0','--stepped',*more],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,env=env)
    return p,json.loads(p.stdout.readline())
def say(p,**d): p.stdin.write(json.dumps(d)+'\n'); p.stdin.flush(); return json.loads(p.stdout.readline())
shutil.copy('/work/real/break.wav',R+'/break.wav'); bar=round(48000*240/126)
print(subprocess.run([sys.argv[1],R+'/break.wav',R+'/Try.dawai',str(2*bar)],capture_output=True,text=True))
p,said=start('--song',R+'/Try.dawai'); port=said['agents_port']; key=open(R+'/data/agents-key').read().strip()
def tool(name,quiet=False,**f):
    b=json.dumps({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":f}}).encode()
    q=urllib.request.Request(f'http://127.0.0.1:{port}/mcp/{key}',b,{'Content-Type':'application/json','Accept':'application/json, text/event-stream'})
    t=time.time(); r=json.loads(urllib.request.urlopen(q,timeout=60).read()); x=r['result']['content'][0]['text']
    if not quiet: print(f'--- {name} {json.dumps(f)[:300]}: {time.time()-t:.2f} s\n{x[:1500]}')
    return x
try:
    me=re.match(r'You are (\w+)',tool('look')).group(1)
    tool('look',me=me,at=['break']); 
    L=lambda s,n:{"sample":s,"lowest":n,"highest":n,"follow":"off"}
    tool('edit',me=me,steps=[{"add":"track","name":"Kit"},{"add":"node","is":"notes","name":"Hits","to":"kit","inside":[{"is":"sampler"}]},{"set":{"break.slices":"hits"}}])
    tool('look',me=me,at=['break'])
    tool('edit',me=me,steps=[{"set":{"kit/sampler.samples":[L("break/3","C2"),L("break/1","D2"),L("break/2","E2")]}},{"add":"clip","to":"kit","at":"1|1","loop":"1 bar","for":"4 bars","notes":"1|1 C2 .5 v120\n1|2 D2 .5 v120\n1|3 E2 .5 v120\n1|4 D2 .5 v120"}])
    tool('hear',me=me,bars='1-2'); tool('edit',me=me,steps=[{"set":{"break.slices":"16 equal"}}])
    u=tool('edit',me=me,steps=[{"set":{"break.slices":"hits"}}]); n=re.search(r'#(\d+)',u).group(1)
    tool('undo',me=me,change=int(n)); tool('edit',me=me,steps=[{"set":{"break.slices":"hits","kit/sampler.nonsense":3}}])
finally: p.terminate(); p.wait(10)

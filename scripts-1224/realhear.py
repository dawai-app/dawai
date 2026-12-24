"""One real use: starts dawai (stepped, no sound device, a folder of its own), and hears the song through MCP as an agent does."""
import json, os, re, subprocess, tempfile, time, urllib.request
BIN='/work/hear/target/debug/dawai'
data=tempfile.mkdtemp(prefix='hear-')+'/data'
os.makedirs(data+'-songs')
env=dict(os.environ,HOME=os.path.dirname(data))
p=subprocess.Popen([BIN,'--data',data,'--agents-port','0','--window-port','0','--stepped','--songs',data+'-songs'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,env=env)
try:
    port=json.loads(p.stdout.readline())['agents_port']
    key=open(data+'/agents-key').read().strip()
    def ask(method,params):
        body=json.dumps({"jsonrpc":"2.0","id":1,"method":method,"params":params}).encode()
        r=urllib.request.Request(f'http://127.0.0.1:{port}/mcp/{key}',body,{'Content-Type':'application/json','Accept':'application/json, text/event-stream'})
        t=time.time(); out=json.loads(urllib.request.urlopen(r,timeout=60).read()); return out,time.time()-t
    def tool(name,**fields):
        out,took=ask('tools/call',{"name":name,"arguments":fields})
        text=out['result']['content'][0]['text'] if 'result' in out else str(out)
        print(f'--- {name} {json.dumps(fields)}: {took:.2f} s'); print(text[:2500]); return text
    print([t['name'] for t in ask('tools/list',{})[0]['result']['tools']])
    me=re.match(r'You are (\w+)',tool('look')).group(1)
    all_=tool('hear',me=me,bars='25-32')
    track=re.search(r'after its level:\n([^:]+):',all_).group(1)
    tool('hear',me=me,bars='25-26',what=[track])
    tool('edit',me=me,steps=[{"set":{track+'.level':'-12 dB'}}])
    tool('hear',me=me,bars='25-26',what=[track])
    tool('hear',me=me,bars='1-999')
    tool('hear',me=me,bars='1',what=['Master'])
finally:
    p.terminate(); p.wait(10)

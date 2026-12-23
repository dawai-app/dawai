import json,subprocess,tempfile,http.client,shutil
from pathlib import Path
import sys
p=Path(tempfile.mkdtemp(prefix='dawai-try-'))
d=subprocess.Popen([sys.argv[1],'--data',p/'d','--agents-port','0','--window-port','0','--stepped','--first-song'],stdin=-1,stdout=-1,stderr=open(p/'err','w'),text=True,env={'HOME':str(p)})
port=json.loads(d.stdout.readline())['agents_port'];key=(p/'d/agents-key').read_text().strip()
def call(t,**a):
    c=http.client.HTTPConnection('127.0.0.1',port,timeout=30)
    c.request('POST','/mcp/'+key,json.dumps({'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':t,'arguments':a}}),{'Content-Type':'application/json'})
    r=json.loads(c.getresponse().read());return (r.get('result',{}).get('content') or [{'text':str(r)}])[0]['text'].replace(key,'<KEY>')
try:
    call('look')
    for steps in [[{"set":{"song.signature":"4/3"}}],[{"set":{"song.signature":"4/3"}},{"set":{"bass.level":-3}}],[{"set":{"bass.level":-4}}]]:
        print(steps,'\n   ->',call('edit',me='Juniper',say='try',steps=steps)[:300])
    print(call('look',me='Juniper')[:200])
finally:
    d.kill();print((p/'err').read_text().replace(key,'<KEY>')[:600]);shutil.rmtree(p)

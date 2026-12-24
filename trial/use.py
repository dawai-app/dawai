# The real program, once: First song on a stepped clock, and an agent that changes things while it plays. No key is printed.
import json,os,subprocess,tempfile,urllib.request,re
d=tempfile.mkdtemp(); os.mkdir(d+'/songs'); exe=os.path.abspath('target/debug/dawai')
p=subprocess.Popen([exe,'--data',d+'/data','--agents-port','0','--window-port','0','--songs',d+'/songs','--first-song','--stepped'],cwd=d,env={**os.environ,'HOME':d},stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
said=json.loads(p.stdout.readline()); print('it started; it says:',sorted(said),flush=True)
port=next(v if isinstance(v,int) else int(re.search(r':(\d+)',str(v))[1]) for k,v in said.items() if 'agent' in k and re.search(r'\d{4,}',str(v)))
key=open(d+'/data/agents-key').read().strip()
def do(**a):
    p.stdin.write(json.dumps(a)+'\n'); p.stdin.flush(); return json.loads(p.stdout.readline())
def tool(name,**f):
    q=urllib.request.Request(f'http://127.0.0.1:{port}/mcp/{key}',json.dumps({'jsonrpc':'2.0','id':1,'method':'tools/call','params':{'name':name,'arguments':f}}).encode())
    r=json.load(urllib.request.urlopen(q))['result']; return r['content'][0]['text']
def show(what,x): print('--',what,'\n   ',str(x)[:700].replace(key,'<key>'),flush=True)
def place(): s=do(do="what's sounding"); return s['bar'],round(s['beat'],3)
hello=tool('look'); me=re.match(r'You are ([^.,]+)',hello)[1]; show('look',hello[:300])
do(do='play'); do(do='go on',samples=100000); show('place',place())
a=place(); show('tempo now',tool('edit',me=me,when='now',steps=[{'set':{'tempo@1.bpm':100}}])); show('place right after (it must not jump)',place())
r=do(do='go on',samples=48000); show('one second at 100 is 1.667 beats',(a,place(),r.get('loudest')))
show('tempo at the bar',tool('edit',me=me,when='bar',steps=[{'set':{'tempo@1.bpm':140}}]))
r=do(do='go on',samples=150000); show('landed',(r,place()))
for i in range(8):
    tool('edit',me=me,when='now',steps=[{'set':{'tempo@1.bpm':90+10*i}}]); do(do='go on',samples=2400)
show('after eight tempos, 50 ms apart',place())
do(do='pause'); b=place(); do(do='go on',samples=20000); show('paused: it stays',(b,place())); do(do='play'); do(do='go on',samples=4800); show('goes on from there',place())
def bar_line():
    # What the song says at each hundredth of a second around the next bar line.
    seen=[]
    for i in range(300):
        do(do='go on',samples=480); w=do(do="what's sounding"); seen.append((w['bar'],round(w['beat'],2),w.get('is_playing',w.get('playing'))))
        if len(seen)>1 and (seen[-1][0]!=seen[-2][0] or seen[-1][2] is False): break
    return seen[-3:]
show('what is sounding',do(do="what's sounding"))
show('cue: jump to 1|1 at the bar',tool('cue',me=me,do=[{'play':'1|1'}])); show('around it',bar_line()); r=do(do='go on',samples=48000); show('a second later',(place(),r.get('loudest')))
show('cue: stop at the bar',tool('cue',me=me,do=[{'stop':True}])); show('around it',bar_line()); b=place(); do(do='go on',samples=48000); show('it stays',(b,place()))
show('cue: play again',tool('cue',me=me,do=[{'play':'2|1'}])); r=do(do='go on',samples=48000); show('a second later',(place(),r.get('loudest')))
h=do(do='how are you'); show('how are you',{k:h[k] for k in ('late','cant_be_heard','switched_off','memory_reserved','saved')})
p.stdin.close(); p.terminate(); print('it ended with',p.wait(20))

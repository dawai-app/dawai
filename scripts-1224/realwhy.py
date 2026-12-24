import json,os,re,shutil,subprocess,time,urllib.request
R='/work/realw'; shutil.rmtree(R,True); os.makedirs(R+'/songs')
p=subprocess.Popen(['/work/dawai-w','--data',R+'/data','--agents-port','0','--window-port','0','--stepped','--songs',R+'/songs'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,env=dict(os.environ,HOME=R))
try:
    port=json.loads(p.stdout.readline())['agents_port']; key=open(R+'/data/agents-key').read().strip()
    def t(name,n=9,**f):
        b=json.dumps({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":f}}).encode()
        q=urllib.request.Request(f'http://127.0.0.1:{port}/mcp/{key}',b,{'Content-Type':'application/json','Accept':'application/json, text/event-stream'})
        s=time.time(); x=json.loads(urllib.request.urlopen(q,timeout=60).read())['result']['content'][0]['text']
        print(f'--- {name} {json.dumps(f)[:260]}: {time.time()-s:.2f} s'); print('\n'.join(l[:300] for l in x.split('\n')[:n])); return x
    a=re.match(r'You are (\w+)',t('look',1)).group(1); b=re.match(r'You are (\w+)',t('look',1)).group(1)
    t('hear',3,me=a,what=['Kick'],note='E5 1'); t('hear',3,me=a,what=['Drums'],note='E5 1'); t('hear',2,me=a,what=['Kick'],note='C2 .25')
    st=[{"set":{"bass/filter.cutoff":"2 kHz"}}]
    old=t('hear',7,me=a,bars='17-18',what=['Bass']); new=t('hear',7,me=a,bars='17-18',what=['Bass'],steps=st)
    t('look',3,me=b)
    t('edit',3,me=a,steps=st); real=t('hear',7,me=a,bars='17-18',what=['Bass'])
    print('SAME AS TRIED:',real.split('\n')[1:]==new.split('\n')[1:],'DIFFERS FROM OLD:',old.split('\n')[1:]!=new.split('\n')[1:])
    t('hear',4,me=a,bars='1',what=['Lead'],steps=[{"add":"track","name":"Lead"},{"add":"node","is":"notes","name":"Voice","to":"lead","inside":[{"is":"saw"},{"is":"filter","set":{"on":"off"}}]},{"add":"clip","to":"lead","at":"1|1","loop":"1 bar","for":"1 bar","notes":"1|1 C4 2"}])
    t('hear',2,me=a,bars='1',steps=[{"set":{"song.tempo":124}},{"add":"sample","name":"Chop","render":"main","bars":"1-2"}])
    e=t('edit',4,me=a,steps=[{"set":{"bass.level":"-4 dB","bass/filter.cutoff":"900 Hz"}}],say='duller'); n=int(re.search(r'#(\d+)',e).group(1))
    l=t('look',9,me=b); names=re.findall(r'(\S+): [^;]*? → ',l[l.index('Changed by'):].split('\n\n')[0]); print('NAMES',names)
    t('edit',4,me=b,steps=[{"set":{"Bass.level":"-5 dB","Bass/Filter.cutoff":"950 Hz"}}]); t('undo',5,me=b,change=n); m=t('undo',6,me=b)
    t('edit',5,me=b,steps=[{"add":"node","is":"filter","to":"bass","name":"Spare","set":{"on":"off"}}]); t('look',3,me=b,at=['bass/spare'])
finally: p.terminate(); p.wait(10)

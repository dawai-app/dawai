# Plants one fault at a time in #408 and says which tests notice. Every change is undone after.
import subprocess,re,sys,os
R='/work/dawai/';os.chdir(R)
env=dict(os.environ,CARGO_INCREMENTAL='0',CARGO_BUILD_JOBS='3')
D='crates/tools/src/door.rs';A='crates/tools/src/agents.rs';M='crates/tools/src/mcp.rs';W='crates/tools/src/words.rs';K='crates/tools/src/key.rs';P='crates/dawai/src/kept.rs';G='crates/dawai/src/agents.rs'
F=[
('origin let in',D,'if request.all("origin").next().is_some()','if false && request.all("origin").next().is_some()'),
('any host',D,'if !ours.iter().any(','if false && !ours.iter().any('),
('any key',D,'if !self.key.is(key)','if false && !self.key.is(key)'),
('key by length only',K,'all | (a ^ b)','all & (a ^ b)'),
('key printed',K,'f.write_str("Key(not shown)")','f.write_str(&self.0)'),
('no body limit',D,'Ok(length) if length <= BODY','Ok(length) if length <= BODY * 9'),
('rest of the buffer lost',D,'std::mem::replace(&mut self.read, rest)','{ drop(rest); std::mem::take(&mut self.read) }'),
('chunked ignored',D,'if self.all("transfer-encoding").next().is_some()','if false && self.all("transfer-encoding").next().is_some()'),
('no limit on connections',D,'if is_full {','if false && is_full {'),
('header twice',D,'Some(_) => Err(refused(400, "A header is there twice."))','Some(_) => Ok(first)'),
('capitals matter',A,'a.to_lowercase() == b.to_lowercase()','a == b'),
('old names forgotten',A,'is(name) || before.iter().any(|name| is(name))','{ let _ = before; is(name) }'),
('person name allowed',A,'if persons.any(|one| same(&one.name, me))','if false && persons.any(|one| same(&one.name, me))'),
('kept after failure',A,'        })?;\n        *all = new;','        }).or_else(|e| if new.len() > 0 { Ok(()) } else { Err(e) })?;\n        *all = new;'),
('takes another\'s name',A,'if !new.iter().any(is_there)','if !is_there(&new[at])'),
('own name in the song',A,'asker.name.clone_from(&song.name);','let _ = song;'),
('always here',A,'(ago < HERE).then_some(ago)','Some(ago)'),
('meta not checked',M,'if !meta[ABILITIES_KEY].is_object()','if false && !meta[ABILITIES_KEY].is_object()'),
('method header',M,'if head.method.as_deref() != Some(method)','if false && head.method.as_deref() != Some(method)'),
('refusal not an error',M,'(refusal.to_string(), true)','(refusal.to_string(), false)'),
('joins every time',M,'if in_song(who).is_none()','if true || in_song(who).is_none()'),
('unknown fields pass',W,'words["additionalProperties"] == false','words["additionalProperties"] == true'),
('null refused',W,'!value.is_null() || ','true || !value.is_null() || '),
('file for all to read',P,'.mode(ONLY_THIS_USER)','.mode(0o644)'),
('left half file',P,'match fs::remove_file(&new)','match fs::metadata(&new).map(drop)'),
('key said',G,'said.push(\n                    "the key','said.push(String::from_utf8_lossy(&kept.read().unwrap().unwrap()).into_owned());\n                said.push(\n                    "the key'),
('new key each time',G,'text.as_deref().and_then(Key::saved)','text.as_deref().and_then(Key::saved).filter(|_| false)'),
]
only=sys.argv[1:]
missed=[]
for name,p,a,b in F:
    if only and name not in only: continue
    s=open(p).read()
    if a not in s: print('NOT PLANTED',name);missed.append(name);continue
    open(p,'w').write(s.replace(a,b,1))
    try:
        cmd=['cargo','test','--no-fail-fast','-q']+(['-p','dawai','--test','agents'] if p in(P,G) else ['-p','tools','--lib','--test','door'])
        r=subprocess.run(cmd,capture_output=True,text=True,env=env,timeout=200)
        o=r.stdout+r.stderr
        t=sorted(set(re.findall(r'^    ([\w:]+)$',o,re.M)))
        k='DOES NOT BUILD '+(re.findall(r'^error.*',o,re.M) or [''])[0] if 'could not compile' in o else (', '.join(t) if r.returncode else 'NOT NOTICED')
    except subprocess.TimeoutExpired: k='noticed: hangs'
    finally: open(p,'w').write(s)
    if k.startswith(('NOT','DOES')): missed.append(name)
    print(f'{name}: {k}',flush=True)
print('to look at:',missed)

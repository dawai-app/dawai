import subprocess,re
p='crates/song/src/song.rs'; o=open(p).read(); a='&& Some(s.last) == newest'; assert o.count(a)==1
try:
    open(p,'w').write(o.replace(a,'&& newest.is_some()'))
    r=subprocess.run('cargo test --locked -p song --test sessions --test again',shell=True,capture_output=True,text=True); t=r.stdout+r.stderr
    print('quick way though someone changed something ->',sorted(set(re.findall(r'^test (\S+) .*FAILED',t,re.M))) or t[-600:])
finally: open(p,'w').write(o)

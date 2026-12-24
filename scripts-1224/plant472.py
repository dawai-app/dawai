import subprocess
p='crates/dawai/tests/agents.rs'; s=open(p).read(); a='    let again = Dawai::start(&place, "data", (port, 0));\n'; assert s.count(a)==1
for n,c in [("as it is",a),("another port",a.replace('(port, 0)','(0, 0)')),("someone takes it each time",'    let _held = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();\n'+a),("someone takes it once",'    static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);\n    let _held = ONCE.swap(false, std::sync::atomic::Ordering::Relaxed).then(|| std::net::TcpListener::bind(("127.0.0.1", port)).unwrap());\n'+a)]:
    try:
        open(p,'w').write(s.replace(a,c)); r=subprocess.run('CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 cargo test --locked -p dawai --test agents also_after_a_restart',shell=True,capture_output=True,text=True)
    finally: open(p,'w').write(s)
    o=r.stdout+r.stderr; print(n,'->',[l for l in o.splitlines() if l.startswith('test result') or "couldn't start" in l or 'left:' in l or l.startswith('error[')][:3])

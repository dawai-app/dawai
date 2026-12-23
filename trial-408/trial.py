"""Trials of #408 on the real program. python3 trial.py <dawai program> [part ...]. Own folders and free ports only."""
import json, os, random, re, shutil, signal, socket, subprocess, sys, tempfile, threading, time
BIN = os.path.abspath(sys.argv[1])
# Nobody starts dawai without --muted. Only a dawai from before #404, which has no sound at all, doesn't know the word.
MUTED = [] if os.environ.get("HAS_NO_SOUND_YET") else ["--muted"]
fails = []
def check(ok, what):
    if not ok:
        fails.append(what); print("  FAULT:", what)

class D:
    def __init__(s, home):
        s.home = home; s.data = f"{home}/data"; s.err = open(f"{home}/err", "ab")
        s.p = subprocess.Popen([BIN, "--data", s.data, "--agents-port", "0", "--window-port", "0", *MUTED],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=s.err, cwd=home, env={**os.environ, "HOME": home})
        s.said = s.p.stdout.readline().decode(); s.ready = json.loads(s.said)
        s.port = s.ready["agents_port"]
        s.key = open(f"{s.data}/agents-key").read().strip() if s.port else None
    def kill(s, sig=signal.SIGKILL):
        s.p.send_signal(sig); s.p.wait(); s.err.close()
    def raw(s, pieces, wait=20, gap=0, half_close=False):
        c = socket.create_connection(("127.0.0.1", s.port), timeout=wait); c.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        try:
            for p in pieces:
                c.sendall(p)
                if gap: time.sleep(gap)
            if half_close: c.shutdown(socket.SHUT_WR)
            got = b""
            while True:
                b = c.recv(65536)
                if not b: break
                got += b
            return got
        except (ConnectionResetError, BrokenPipeError): return b"RESET"
        finally: c.close()
    def req(s, body, more="", key=None):
        b = body if isinstance(body, bytes) else json.dumps(body).encode()
        return (f"POST /mcp/{key or s.key} HTTP/1.1\r\nHost: 127.0.0.1:{s.port}\r\nConnection: close\r\n{more}Content-Length: {len(b)}\r\n\r\n").encode() + b
    def look(s, me=None):
        a = {} if me is None else {"me": me}
        r = s.raw([s.req({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "look", "arguments": a}})])
        if not r.startswith(b"HTTP/1.1 200"): return None, r
        q = json.loads(r.split(b"\r\n\r\n", 1)[1])["result"]
        return not q["isError"], q["content"][0]["text"]
    def list(s): return json.load(open(f"{s.data}/agents.json"))["agents"]

def home(): return tempfile.mkdtemp(prefix="t408-")
def name(t): return re.match(r"You are (.+?)(\. |, as before)", t).group(1)
PING = {"jsonrpc": "2.0", "id": 1, "method": "ping"}

def cuts():
    d = D(home()); whole = d.req(PING)
    for i in range(1, len(whole)):
        r = d.raw([whole[:i], whole[i:]], gap=0.001); check(r.startswith(b"HTTP/1.1 200"), f"cut at {i}: {r[:60]}")
    r = d.raw([bytes([b]) for b in whole]); check(r.startswith(b"HTTP/1.1 200"), f"byte by byte: {r[:60]}")
    for i in range(0, len(whole), 7):   # ends early: never an answer as if it were whole
        r = d.raw([whole[:i]], half_close=True); check(b" 200 " not in r[:20], f"ended at {i}: {r[:60]}")
    d.kill(); return len(whole)

def garbage(n=3000):
    d = D(home()); rnd = random.Random(408); whole = d.req(PING); allowed = {200, 202, 400, 403, 404, 405, 408, 410, 411, 413, 431}; seen = {}
    for i in range(n):
        b = bytearray(whole)
        for _ in range(rnd.randint(1, 4)):
            at = rnd.randrange(len(b)); k = rnd.randrange(4)
            if k == 0: b[at] = rnd.randrange(256)
            elif k == 1: del b[at:at + rnd.randint(1, 9)]
            elif k == 2: b[at:at] = bytes(rnd.randrange(256) for _ in range(rnd.randint(1, 5)))
            else: b[at:at] = rnd.choice([b"\r\n", b"\r\n\r\n", b"Origin: http://x\r\n", b"\0", b"Content-Length: 5\r\n", b"Transfer-Encoding: chunked\r\n"])
        r = d.raw([bytes(b)], half_close=True)
        st = int(r[9:12]) if r.startswith(b"HTTP/1.1 ") else 0; seen[st] = seen.get(st, 0) + 1
        check(st in allowed or st == 0, f"garbage {i}: {r[:60]}"); check(d.key.encode() not in r, f"garbage {i}: THE KEY CAME BACK")
        if st in (200, 202): check(d.key.encode() in bytes(b), f"garbage {i}: LET IN WITHOUT THE KEY")
        if len(b) == 0: continue
    check(d.p.poll() is None and d.look()[0], "it no longer answers after garbage")
    check(d.key not in open(f"{d.home}/err").read() + d.said, "THE KEY IS IN WHAT IT SAID"); print("  statuses", seen); d.kill()

def keys():
    d = D(home()); k = d.key
    for bad in [k[:-1], k + "0", k.upper() if k.upper() != k else k[::-1], k[:-1] + ("1" if k[-1] == "0" else "0"), "", k + "/", k + "?a", "%" + k, "../mcp/" + k]:
        r = d.raw([d.req(PING, key=bad or " ")]); check(b" 200 " not in r[:20], f"a wrong key was let in ({len(bad)} long)")
    for o in ["http://127.0.0.1:%d" % d.port, "null", "", "file://", "vscode-webview://x"]:
        r = d.raw([d.req(PING, f"Origin: {o}\r\n")]); check(r.startswith(b"HTTP/1.1 403"), f"origin {o!r}: {r[:40]}")
    for m, want in [("HTTP/1.0", None), ("HTTP/1.1", b"200")]:
        r = d.raw([d.req(PING).replace(b"HTTP/1.1", m.encode(), 1)]); print("  ", m, r[:15])
    d.kill()

def crowd():
    """Many at once, and the disk refuses now and then: agents.json.new is a folder with something in it."""
    h = home(); d = D(h); block = f"{d.data}/agents.json.new"; stop = []; got = []; no = []; lock = threading.Lock()
    def disk():
        while not stop:
            try: os.makedirs(block + "/x")
            except OSError: pass
            time.sleep(0.01); shutil.rmtree(block, ignore_errors=True); time.sleep(0.01)
    def agent(i):
        mine = None
        for _ in range(12):
            ok, t = d.look(mine)
            if ok is None: check(False, f"crowd: {t[:80]}"); continue
            if not ok:
                with lock: no.append(t)
                check(mine is None, f"one on the list was kept out: {t}"); check("couldn't save your name" in t, t); continue
            n = name(t)
            if mine is None:
                mine = n
                with lock: got.append(n)
                check(n in [a["name"] for a in d.list()], f"{n} was told before it was on disk")
            else: check(n == mine, f"{mine} became {n}")
    t = threading.Thread(target=disk); t.start(); a = [threading.Thread(target=agent, args=(i,)) for i in range(40)]
    [x.start() for x in a]; [x.join() for x in a]; stop.append(1); t.join()
    check(len(set(got)) == len(got), "two agents got one name"); before = {x["name"]: x["id"] for x in d.list()}
    check(set(got) == set(before), f"list and agents differ: {set(got) ^ set(before)}"); check(len(set(before.values())) == len(before), "two with one id")
    print("  named", len(got), "refused", len(no)); d.kill(); d = D(h)
    for n in got: ok, t = d.look(n); check(ok and name(t) == n, f"{n} is lost after a restart")
    check({x["name"]: x["id"] for x in d.list()} == before, "ids changed"); d.kill()

def kills(n=60):
    """Killed hard while names are being given. Whoever was told a name still has it."""
    h = home(); told = {}; key = None; rnd = random.Random(1)
    for i in range(n):
        d = D(h); check(d.ready.get("no_agents") is None, f"no agents after kill {i}: {d.said}"); key = key or d.key; check(d.key == key, "the key changed")
        ids = {x["name"]: x["id"] for x in d.list()} if os.path.exists(f"{d.data}/agents.json") else {}
        for nme, idd in told.items(): check(nme in ids and (idd is None or ids[nme] == idd), f"{nme} is lost after kill {i}"); told[nme] = ids.get(nme)
        new = []
        def ask():
            while True:
                try: ok, t = d.look()
                except (OSError, ValueError, IndexError): return
                if not ok: return
                new.append(name(t))
        a = [threading.Thread(target=ask) for _ in range(6)]; [x.start() for x in a]; time.sleep(rnd.uniform(0.002, 0.06)); d.kill(); [x.join() for x in a]
        for x in new: check(x not in told, f"{x} was given twice"); told[x] = None
    check("damaged" not in open(f"{h}/err").read(), "something was damaged by a kill"); print("  kills", n, "names", len(told))

def slow():
    """Others are answered at once while some dawdle, and a full house empties."""
    d = D(home()); half = [socket.create_connection(("127.0.0.1", d.port)) for _ in range(50)]
    for i, c in enumerate(half): c.sendall(d.req(PING)[: 20 + i])
    t = time.time(); ok, _ = d.look(); took = time.time() - t; check(ok and took < 1, f"it took {took:.2f} s beside slow ones"); print(f"  {took*1000:.0f} ms beside 50 slow ones"); d.kill()

for part in sys.argv[2:] or ["cuts", "garbage", "keys", "slow", "crowd", "kills"]:
    t = time.time(); print(part); globals()[part](); print(f"  {time.time() - t:.1f} s")
print("FAULTS:", len(fails)); sys.exit(bool(fails))

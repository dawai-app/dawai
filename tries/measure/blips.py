"""Separate blips, for bubbling water: blips.py <sound.wav> <from> <to>, in seconds. `blips.py check` tries it on made-up ones.

A blip is a top with at least 10 dB of dip on both sides, no more than 25 dB below the loudest. Its length is how long it stays within
10 dB of its top. The pitch is the strongest tone from its start to its end, every 5 ms, while it's within 10 dB."""
import math, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); sys.dont_write_bytecode = True
from traits import RATE, db, sides, spectrum


def blips(l, r):
    n = RATE // 200; e = [db(sum(v * v for s in (l, r) for v in s[i : i + n]) / (2 * n)) for i in range(0, len(l) - n, n)]
    found, top, low, up = [], (-200, 0), 200, True
    for i, v in enumerate(e + [-200]):
        if up:
            if v > top[0]: top = (v, i)
            elif v < top[0] - 10: found.append(top); up, low = False, v
        elif v < low: low = v
        elif v > low + 10: up, top = True, (v, i)
    most = max(e); out = []
    for v, i in found:
        if v < most - 25: continue
        a = b = i
        while a and e[a - 1] > v - 10: a -= 1
        while b + 1 < len(e) and e[b + 1] > v - 10: b += 1
        out.append((v, i / 200, a / 200, (b + 1) / 200))
    return out


def pitches(l, r, a, b, size=1024, padded=8192):
    row = []
    for at in range(int(a * RATE), max(int(a * RATE) + 1, int(b * RATE) - size), 240):
        w = [[s[at + k] * (0.5 - 0.5 * math.cos(2 * math.pi * k / size)) if at + k < len(s) else 0 for k in range(size)] + [0] * (padded - size) for s in (l, r)]
        p = spectrum_plain(w, padded); k = max(range(17, len(p) - 1), key=p.__getitem__); row.append(k * RATE / padded)
    return row


def spectrum_plain(two, size):
    from bright import transform
    p = [0.0] * 1400
    for side in two:
        for k, v in enumerate(transform(side)[:1400]): p[k] += abs(v) ** 2
    return p


def show(l, r):
    b = blips(l, r); long = len(l) / RATE; st = lambda x, y: 12 * math.log2(y / x)
    print(f"{len(b)} blips in {long:.1f} s, {len(b) / long:.1f} a second. Longer than 300 ms: {sum(q - p >= 0.3 for _, _, p, q in b)}, the longest {max(q - p for _, _, p, q in b) * 1000:.0f} ms")
    g = sorted(y[1] - x[1] for x, y in zip(b, b[1:])); k = len(g) // 10; g = g[k : len(g) - k]
    print(f"between two tops: {g[0] * 1000:.0f} to {g[-1] * 1000:.0f} ms, without the shortest and longest tenth ({g[-1] / g[0]:.1f} times)")
    ten = sorted(b, reverse=True)[:10]; mids = []; rise = 0
    for v, t, p, q in sorted(ten, key=lambda x: x[1]):
        f = pitches(l, r, p, q); mid = sorted(f)[len(f) // 2]; mids.append(mid); good = 150 <= mid <= 3000 and st(f[0], f[-1]) >= 2; rise += good
        print(f"  {t:6.2f} s {v:6.1f} dB {(q - p) * 1000:4.0f} ms  {f[0]:5.0f} -> {f[-1]:5.0f} Hz {st(f[0], f[-1]):+5.1f} st{'  rises' if good else ''}")
    print(f"of the ten loudest {rise} rise by 2 st or more. Their pitches are spread over {st(min(mids), max(mids)):.1f} st")


if sys.argv[1:] == ["check"]:
    def one(f0, up, at, x):
        ph = 0
        for i in range(int(0.12 * RATE)):
            u = i / RATE; ph += 2 * math.pi * f0 * 2 ** (up * u / 0.12 / 12) / RATE; x[int(at * RATE) + i] += 0.3 * math.sin(ph) * math.exp(-u * 15) * min(1, u / 0.004)
    x = [0.0] * (3 * RATE)
    for k, at in enumerate((0.1, 0.3, 0.7, 0.9, 1.5, 1.8, 2.0, 2.5)): one(300 * 2 ** (k / 6), 6 if k % 2 else 0, at, x)
    print("8 blips, 200 to 600 ms apart, every second one goes up by 6 st, spread over 14 st:"); show(x, x)
else:
    l, r = sides(sys.argv[1]); a, b = (int(float(v) * RATE) for v in sys.argv[2:4]); print(sys.argv[1]); show(l[a:b], r[a:b])

"""How much a held note wobbles above 200 Hz: wobble.py <sound.wav> <from> <to>, in seconds. `wobble.py check` tries it on sounds whose answers are known.

Loudness above 200 Hz, keeping only what changes slower than 10 times a second (and 3, beside it). It gives the top against the bottom, and
the same without the highest and lowest twentieth. traits.py's rows are 170 ms long for a low note, and smooth away a wobble of 4 to 10 a second."""
import math, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); sys.dont_write_bytecode = True
from traits import RATE, sides


def above(x, hz=200):
    for q in (0.50980, 0.60134, 0.89998, 2.56292):  # Butterworth, 48 dB an octave
        w = 2 * math.pi * hz / RATE; a, c = math.sin(w) / (2 * q), math.cos(w)
        b0, b1, a1, a2 = (1 + c) / 2 / (1 + a), -(1 + c) / (1 + a), -2 * c / (1 + a), (1 - a) / (1 + a)
        p = o = u = v = 0.0; y = []
        for s in x:
            r = b0 * s + b1 * p + b0 * o - a1 * u - a2 * v
            o, p, v, u = p, s, u, r
            y.append(r)
        x = y
    return x


def slow(power, limit):
    """Power every 2 ms, without what changes `limit` times a second or faster."""
    n = int(500 / limit * 1.6); w = [(math.sin(math.pi * k * limit / 500 * 1.4) / (math.pi * k) if k else limit / 500 * 1.4) * (0.5 + 0.5 * math.cos(math.pi * k / (n + 1))) for k in range(-n, n + 1)]
    t = sum(w)
    return [max(1e-12, sum(a * b for a, b in zip(w, power[i - n : i + n + 1])) / t) for i in range(n, len(power) - n)]


def wobble(l, r):
    e = [above(l), above(r)]; step = RATE // 500; e = [[sum(v * v for v in s[i : i + step]) / step for i in range(0, len(s) - step, step)][100:] for s in e]
    for name, p in (("both", [a + b for a, b in zip(*e)]), ("left", e[0]), ("right", e[1])):
        out = []
        for limit in (3, 10):
            d = sorted(10 * math.log10(v) for v in slow(p, limit)); k = len(d) // 20
            out.append(f"under {limit} a second {d[-1] - d[0]:.1f} dB ({d[-1 - k] - d[k]:.1f})")
        print(f"  {name}: " + ", ".join(out))


if sys.argv[1:] == ["check"]:
    for hz, deep in ((0, 0), (4, 0.33), (20, 0.33), (1, 0.33)):
        x = [0.1 * math.sin(2 * math.pi * 440 * i / RATE) * (1 + deep * math.cos(2 * math.pi * hz * i / RATE)) + 0.2 * math.sin(2 * math.pi * 44 * i / RATE) for i in range(5 * RATE)]
        print(f"{hz} a second, {20 * math.log10((1 + deep) / (1 - deep)):.1f} dB, over a low tone that has to be left out:"); wobble(x, x)
else:
    a, b = (int(float(v) * RATE) for v in sys.argv[2:4]); l, r = sides(sys.argv[1]); print(sys.argv[1]); wobble(l[a:b], r[a:b])

#!/usr/bin/env python3
"""What the open requests are judged by, measured: traits.py <sound.wav> <from> <to> [milliseconds in a row, or 50] [samples looked at, or 2048]

It prints numbers and gives no verdict: the traits are in tries/README.md, and a person or agent reads them off. <from> and <to> are in
seconds. Choose one note for a plucked string, a pad or a bass, and the whole call for a bird. For a low note use 8192 samples, or its tone
is only right to within some 20 Hz. The file is 24 bits, stereo, 48,000 a second.

  traits.py check    tries it on sounds made here, whose answers are known

In each row: loudness; the pitch the power is centred on; the strongest tone; how clear it is (the share of the power in the strongest 5 % of
pitches: near 100 % is a tone, about 20 % is hiss); and how loud what's above 200 Hz is."""
import math, os, random, struct, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
from bright import transform

RATE = 48000


def sides(path):
    data = open(path, "rb").read()
    at = 12
    while data[at : at + 4] != b"data":
        assert at < len(data), f"no sound in {path}"
        if data[at : at + 4] == b"fmt ":
            count, rate = struct.unpack("<HI", data[at + 10 : at + 16])
            assert (count, rate, struct.unpack("<H", data[at + 22 : at + 24])[0]) == (2, RATE, 24), path
        size = struct.unpack("<I", data[at + 4 : at + 8])[0]
        at += 8 + size + size % 2
    data = data[at + 8 :]
    one = lambda k: int.from_bytes(data[k : k + 3], "little", signed=True) / 2**23
    whole = range(0, len(data) - 5, 6)
    return [one(k) for k in whole], [one(k + 3) for k in whole]


def db(power):
    return 10 * math.log10(power + 1e-12)


def likeness(left, right):
    """1 when left and right are the same, 0 when they have nothing in common."""
    both = math.sqrt(sum(v * v for v in left) * sum(v * v for v in right))
    return sum(a * b for a, b in zip(left, right)) / both if both else None


def loudness(left, right, ms=10):
    """Every 10 ms, from both sides, so that sides that cancel each other still count."""
    n = RATE * ms // 1000
    return [db(sum(v * v for s in (left, right) for v in s[i : i + n]) / (2 * n)) for i in range(0, len(left) - n + 1, n)]


def spectrum(left, right, size):
    power = [0.0] * (size // 2)
    for side in (left, right):
        shaped = [v * (0.5 - 0.5 * math.cos(2 * math.pi * i / size)) for i, v in enumerate(side)]
        for k, v in enumerate(transform(shaped)[: size // 2]):
            power[k] += abs(v) ** 2
    power[0] = 0
    return power


def share(power, size, low, high):
    whole = sum(power)
    return sum(p for k, p in enumerate(power) if low <= k * RATE / size < high) / whole if whole else 0


def looks(left, right, ms, size):
    """One row at a time, and the power of all rows together."""
    rows, together = [], [0.0] * (size // 2)
    for at in range(0, len(left) - size + 1, int(ms * RATE / 1000)):
        l, r = left[at : at + size], right[at : at + size]
        level = db(sum(v * v for s in (l, r) for v in s) / (2 * size))
        if level < -90:
            rows.append((at / RATE, level, 0, 0, 0, -120))
            continue
        power = spectrum(l, r, size)
        together = [a + b for a, b in zip(together, power)]
        whole, top = sum(power), max(range(len(power)), key=power.__getitem__)
        tone = float(top)
        if 0 < top < len(power) - 1 and power[top - 1] > 0 and power[top + 1] > 0:
            a, b, c = (math.log(power[top + d]) for d in (-1, 0, 1))
            if a - 2 * b + c:
                tone += (a - c) / (a - 2 * b + c) / 2
        clear = sum(sorted(power)[-len(power) // 20 :]) / whole
        centre = sum(k * p for k, p in enumerate(power)) / whole * RATE / size
        rows.append((at / RATE, level, centre, tone * RATE / size, clear, level + db(share(power, size, 200, RATE))))
    return rows, together


def facts(left, right, ms=50, size=2048):
    loud = loudness(left, right)
    top = max(range(len(loud)), key=loud.__getitem__)
    first = next(i for i, v in enumerate(loud) if v > loud[top] - 40)
    fallen = next((i for i in range(top, len(loud)) if max(loud[i : i + 10]) < loud[top] - 20), None)
    pieces, start = [], None
    for i, v in enumerate(loud + [-200] * 3):
        if v > loud[top] - 25:
            start = i if start is None else start
            last = i
        elif start is not None and i - last >= 3:
            pieces.append((start / 100, (last + 1) / 100))
            start = None
    # A jump: between one 50 ms and the next but one, at least 10 dB. One that goes on the same way counts once, however long.
    slow = [db(sum(10 ** (v / 10) for v in loud[i : i + 5]) / 5) for i in range(0, len(loud) - 4, 5)]
    jumps, way = [], 0
    for i in range(2, len(slow)):
        step = slow[i] - slow[i - 2]
        now = (step > 0) - (step < 0) if abs(step) >= 10 and max(slow[i], slow[i - 2]) > loud[top] - 40 else 0
        if now and now != way:
            jumps.append(i * 0.05)
        way = now
    rows, together = looks(left, right, ms, size)
    return {
        "loud": loud, "first": first / 100, "top": top / 100, "fallen": None if fallen is None else fallen / 100, "pieces": pieces,
        "jumps": jumps, "rows": rows, "likeness": likeness(left, right), "mid": share(together, size, 300, 5000),
        "above 200": db(share(together, size, 200, RATE)), "above 500": share(together, size, 500, RATE),
    }


def show(f):
    print("   from   loudness   centre  strongest  clear  above 200 Hz")
    for at, level, centre, tone, clear, high in f["rows"]:
        print(f"{at:6.2f} s {level:7.1f} dB {centre:6.0f} Hz {tone:7.1f} Hz {clear:5.0%} {high:7.1f} dB")
    print(f"it starts (40 dB below its loudest) at {f['first']:.2f} s and is loudest at {f['top']:.2f} s: {max(f['loud']):.1f} dB")
    print("it doesn't fall by 20 dB" if f["fallen"] is None else f"it has fallen by 20 dB at {f['fallen']:.2f} s, {f['fallen'] - f['top']:.2f} s later")
    print("left and right:", "one side is silent" if f["likeness"] is None else f"likeness {f['likeness']:.2f}")
    print(f"between 300 Hz and 5 kHz: {f['mid']:.0%}. Above 500 Hz: {f['above 500']:.0%}. Above 200 Hz: {f['above 200']:.1f} dB against the whole")
    print(f"pieces (down to 25 dB below the loudest, 30 ms apart or more): {len(f['pieces'])}:", ", ".join(f"{a:.2f}-{b:.2f}" for a, b in f["pieces"]))
    print(f"jumps of 10 dB or more: {len(f['jumps'])}:", ", ".join(f"{t:.2f}" for t in f["jumps"]))


def check():
    luck = random.Random(1)
    made = lambda seconds, one: [one(i / RATE) for i in range(int(seconds * RATE))]
    tone = lambda hz: lambda t: 0.3 * math.sin(2 * math.pi * hz * t)

    pluck = made(2, lambda t: tone(440)(t) * math.exp(-t * 5))
    f = facts(pluck, pluck)
    assert f["top"] <= 0.02 and abs(f["fallen"] - 0.46) < 0.04, (f["top"], f["fallen"])
    assert abs(f["rows"][2][3] - 440) < 3 and f["rows"][2][4] > 0.95 and f["likeness"] > 0.999, f["rows"][2]

    f = facts(made(1, lambda t: luck.uniform(-0.3, 0.3)), made(1, lambda t: luck.uniform(-0.3, 0.3)))
    assert abs(f["likeness"]) < 0.05 and f["rows"][0][4] < 0.4 and f["fallen"] is None and not f["jumps"], (f["likeness"], f["rows"][0])

    calls = made(1.5, lambda t: tone(2000)(t) if t % 0.5 < 0.2 else 0)
    f = facts(calls, calls)
    assert len(f["pieces"]) == 3 and all(abs(b - a - 0.2) < 0.02 for a, b in f["pieces"]), f["pieces"]
    assert f["above 500"] > 0.99 and f["mid"] > 0.99 and len(f["jumps"]) == 5, (f["mid"], f["jumps"])

    fade = made(2, lambda t: tone(440)(t) * (1 if t < 1 else math.exp(-(t - 1) * 30)))
    assert len(facts(fade, fade)["jumps"]) == 1, facts(fade, fade)["jumps"]

    low = made(1, lambda t: tone(55)(t) + tone(440)(t) * 0.1)
    f = facts(low, low, 100, 8192)
    assert abs(f["rows"][0][3] - 55) < 1 and abs(f["above 200"] + 20) < 0.5, (f["rows"][0], f["above 200"])
    print("as expected")


if __name__ == "__main__":
    if sys.argv[1:] == ["check"]:
        check()
    elif len(sys.argv) in (4, 5, 6):
        start, end = (int(float(v) * RATE) for v in sys.argv[2:4])
        left, right = sides(sys.argv[1])
        left, right = left[start:end], right[start:end]
        if max(map(abs, left + right), default=0) < 1e-5:
            sys.exit("It's silent there.")
        show(facts(left, right, *map(int, sys.argv[4:])))
    else:
        sys.exit(__doc__)

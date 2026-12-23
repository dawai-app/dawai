#!/usr/bin/env python3
"""How loud and how bright a sound is over time: bright.py <after.wav> <before.wav> <from> <to> [milliseconds in a row, or 100]

It takes the song before away from the song after, so what's left is only what was added. Give /dev/null for <before.wav> to measure all
of a file. "Bright" is the pitch its power is centred on, in Hz. A filter that opens makes it go up.
The last number is how loud what lies above 1 kHz is. 24 bits, stereo, 48,000 a second."""
import cmath, math, struct, sys


def load(path):
    data = open(path, "rb").read()
    if not data:
        return []
    at = 12
    while data[at : at + 4] != b"data":
        if data[at : at + 4] == b"fmt ":
            sides, rate = struct.unpack("<HI", data[at + 10 : at + 16])
            bits = struct.unpack("<H", data[at + 22 : at + 24])[0]
            assert (sides, rate, bits) == (2, 48000, 24), (path, sides, rate, bits)
        at += 8 + struct.unpack("<I", data[at + 4 : at + 8])[0]
    data = data[at + 8 :]
    one = lambda k: int.from_bytes(data[k : k + 3], "little", signed=True) / 2**23
    return [(one(k) + one(k + 3)) / 2 for k in range(0, len(data) - 5, 6)]


def transform(x):
    if len(x) == 1:
        return x
    even, odd = transform(x[::2]), transform(x[1::2])
    turned = [cmath.exp(-2j * math.pi * k / len(x)) * odd[k] for k in range(len(odd))]
    return [a + b for a, b in zip(even, turned)] + [a - b for a, b in zip(even, turned)]


def rows(after, before, start, end, ms=100):
    size = 2048
    for at in range(int(start * 48000), int(end * 48000) - size, int(ms * 48)):
        part = [after[i] - (before[i] if i < len(before) else 0) for i in range(at, min(at + size, len(after)))]
        if len(part) < size:
            return
        level = math.sqrt(sum(v * v for v in part) / size)
        power = [abs(v) ** 2 for v in transform([v * (0.5 - 0.5 * math.cos(2 * math.pi * i / size)) for i, v in enumerate(part)])[1 : size // 2]]
        centre = sum(p * (k + 1) for k, p in enumerate(power)) / sum(power) * 48000 / size if sum(power) > 1e-12 else 0
        high = sum(p for k, p in enumerate(power) if (k + 1) * 48000 / size >= 1000) / sum(power) if sum(power) > 1e-12 else 0
        yield at / 48000, 20 * math.log10(level + 1e-9), centre, 20 * math.log10(level + 1e-9) + 10 * math.log10(high + 1e-9)


if __name__ == "__main__":
    if len(sys.argv) not in (5, 6):
        sys.exit(__doc__)
    a, b = load(sys.argv[1]), load(sys.argv[2])
    for at, level, centre, high in rows(a, b, float(sys.argv[3]), float(sys.argv[4]), *map(float, sys.argv[5:])):
        print(f"{at:7.2f} s {level:7.1f} dB {centre:7.0f} Hz {high:7.1f} dB above 1 kHz")

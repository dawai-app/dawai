"""Throwaway. Reading and writing the text agents use: values, places and notes."""
import re
from fractions import Fraction
NAMES = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"]
LETTER = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


class No(Exception):
    """A refusal. It says what was wrong and how to put it right."""


def number(x):
    return f"{x:.3f}".rstrip("0").rstrip(".") if abs(x) < 1000 else f"{x:g}"


def fraction(s, what):
    try:
        return sum((Fraction(p) for p in s.split("+")), Fraction(0))
    except (ValueError, ZeroDivisionError):
        raise No(f"'{s}' isn't a number for the {what}. Write 2, 2.5 or 1/3.")


def pitch(s):
    m = re.fullmatch(r"([A-Ga-g])(#|b)?(-?\d)", s)
    if not m:
        return None
    return LETTER[m[1].upper()] + {"#": 1, "b": -1, None: 0}[m[2]] + 12 * (int(m[3]) + 1)


def pitch_name(n):
    return f"{NAMES[n % 12]}{n // 12 - 1}"


UNITS = {"Hz": {"hz": 1, "khz": 1000}, "Db": {"db": 1}, "Level": {"db": 1}, "Percent": {"%": 1}, "Ms": {"ms": 1, "s": 1000}, "Beats": {"beats": 1, "beat": 1}, "Semitones": {"st": 1, "semitones": 1}, "Ratio": {":1": 1}, "Count": {}, "Pitch": {}}
SHOWN = {"Hz": " Hz", "Db": " dB", "Level": " dB", "Percent": " %", "Ms": " ms", "Beats": " beats", "Semitones": " st", "Ratio": ":1", "Count": "", "Pitch": ""}


def value(x, unit, lo, hi, choices, name):
    if choices:
        s = {True: "on", False: "off"}.get(x, str(x))
        for c in choices:
            if c.lower() == s.lower():
                return c
        raise No(f"{name} is one of: {', '.join(choices)}. '{x}' isn't.")
    if unit == "Text":
        return str(x)
    if unit == "Sample":
        return str(x)
    if unit == "Pitch" and isinstance(x, str) and pitch(x) is not None:
        return pitch(x)
    if unit == "Level" and str(x).lower() == "off":
        return lo
    m = re.fullmatch(r"\s*([+-]?[\d.]+)\s*(.*?)\s*", str(x).replace("−", "-"))
    if isinstance(x, bool) or not m:
        raise No(f"{name} takes {spec(unit, lo, hi)}. '{x}' isn't that.")
    if m[2] and m[2].lower() not in UNITS[unit]:
        raise No(f"{name} is in {SHOWN[unit].strip() or 'plain numbers'}, not '{m[2]}'. It takes {spec(unit, lo, hi)}.")
    v = float(m[1]) * UNITS[unit].get(m[2].lower(), 1)
    if not lo <= v <= hi:
        raise No(f"{name} goes from {show(lo, unit)} to {show(hi, unit)}. {show(v, unit)} is outside.")
    return v


def show(v, unit):
    if isinstance(v, str):
        return v
    return pitch_name(int(v)) if unit == "Pitch" else number(v) + SHOWN.get(unit, "")


def spec(unit, lo, hi):
    return f"{show(lo, unit)} to {show(hi, unit)}"


def amount(x, unit, name):
    s = str(x).replace("−", "-").strip()
    times = unit in ("Ms", "Beats", "Ratio")
    want = "a number of times, such as \"x2\" or \"x0.5\"" if times else {"Hz": "semitones, such as \"+12 st\"", "Semitones": "semitones, such as \"+7 st\"", "Percent": "percent, such as \"+20 %\""}.get(unit, "dB, such as \"-6 dB\"")
    m = re.fullmatch(r"x\s*([\d.]+)" if times else r"([+-]?[\d.]+)\s*(st|semitones|%|dB|db)?", s)
    if not m or (not times and m[2] and m[2].lower() not in {"Hz": ("st", "semitones"), "Semitones": ("st", "semitones"), "Percent": ("%",)}.get(unit, ("db",))):
        raise No(f"{name} is moved by {want}. '{x}' isn't that.")
    return s if times else f"{'+' if float(m[1]) >= 0 else ''}{number(float(m[1]))}{ {'Hz': ' st', 'Semitones': ' st', 'Percent': ' %'}.get(unit, ' dB')}"


def place(s, per_bar=4):
    m = re.fullmatch(r"(\d+)\|(\S+)", str(s).strip())
    if not m:
        raise No(f"'{s}' isn't a place. Write bar|beat, such as 17|1 or 3|2.5.")
    beat = fraction(m[2], "beat")
    if int(m[1]) < 1 or not 1 <= beat < per_bar + 1:
        raise No(f"{s}: bars count from 1, and a bar here has beats 1 to {per_bar}.")
    return (int(m[1]) - 1) * per_bar + beat - 1


def at(b, per_bar=4):
    return f"{int(b // per_bar) + 1}|{number(float(b % per_bar + 1))}"


def notes(text, rows, start=0):
    """Reads notes and grids. `rows` is the names of a drum track's rows, and their pitches."""
    out = {}
    for k, line in enumerate(l.strip() for l in text.strip().splitlines()):
        if not line or line.startswith("#"):
            continue
        where = f"Note line {k + 1}, '{line}'"
        if "|" in line and re.search(r"\|[.xXo\- ]+\|", line):
            name, _, cells = line.partition("|")
            name = name.strip()
            p = rows.get(name.lower(), pitch(name))
            if p is None:
                raise No(f"{where}: there's no row called '{name}'. The rows are: {', '.join(rows) or 'none on this track. Use a pitch such as C1'}.")
            for bar, cell in enumerate(c.replace(" ", "") for c in cells.strip().strip("|").split("|")):
                if not cell or 16 % len(cell) and len(cell) not in (3, 6, 12, 24, 32):
                    raise No(f"{where}: bar {bar + 1} has {len(cell)} steps. Use 16 for sixteenths, or 8, 12, 24 or 32.")
                for i, c in enumerate(cell):
                    if c in "xXo":
                        out[(start + bar * 4 + Fraction(4 * i, len(cell)), p)] = (Fraction(4, len(cell)), {"x": 96, "X": 120, "o": 60}[c])
            continue
        part = line.split()
        named = next((q for q in sorted(rows, key=len, reverse=True) if " " in q and line.lower().split(None, 1)[-1].startswith(q + " ")), None)
        if named:
            part = [part[0], named, *line.split(None, 1)[1][len(named):].split()]
        if len(part) not in (3, 4):
            raise No(f"{where}: a note is start, pitch, length and velocity, such as '2|3.5 Ab1 .5 v96'.")
        try:
            b = place(part[0])
        except No as e:
            raise No(f"{where}: {e}")
        p = rows.get(part[1].lower(), pitch(part[1]))
        if p is None or not 0 <= p <= 127:
            raise No(f"{where}: '{part[1]}' isn't a pitch such as Ab1" + (f", or a row: {', '.join(rows)}." if rows else "."))
        v = re.fullmatch(r"v(\d+)", part[3]) if len(part) == 4 else re.fullmatch(r"v(96)", "v96")
        if not v or not 1 <= int(v[1]) <= 127:
            raise No(f"{where}: velocity is v1 to v127.")
        if (b, p) in out:
            raise No(f"{where}: that note is there twice.")
        out[(b, p)] = (fraction(part[2], "length"), int(v[1]))
    return out


def write(ns, rows):
    back = {p: r for r, p in rows.items()}
    return "\n".join(f"{at(b)} {back.get(p, pitch_name(p))} {number(float(l))} v{v}" for (b, p), (l, v) in sorted(ns.items()))


def bars(s):
    m = re.fullmatch(r"(\d+)(?:-(\d+))?", str(s))
    if not m or int(m[2] or m[1]) < int(m[1]) or int(m[1]) < 1:
        raise No(f"'{s}' isn't a stretch of bars. Write \"17-24\", or \"17\" for one.")
    return (int(m[1]) - 1) * 4, int(m[2] or m[1]) * 4


def length(s):
    m = re.fullmatch(r"([\d.]+)\s*(bars?|beats?)?", str(s))
    if not m:
        raise No(f"'{s}' isn't a length. Write \"4 bars\" or \"2 beats\".")
    return Fraction(m[1]) * (1 if (m[2] or "bars").startswith("beat") else 4)

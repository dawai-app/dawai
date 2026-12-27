"""Writes the GitHub tickets of parts 2 to 4 from window.md into the folder given: python3 issues.py /tmp/iss2"""
import re, sys, pathlib
here, out = pathlib.Path(__file__).parent, pathlib.Path(sys.argv[1])
s = (here / 'window.md').read_text()
part = s[s.index('# Part 2: the mixer'):]
after = {
 'M1': 'G0. Master in the core (#1733) is in. It goes in connected and whole.', 'M2': 'Nothing. M8 puts it into the window.', 'M5': 'M2. M8 puts it into the window.',
 'M8': 'F4 (#1735), M2 and M5.', 'M3': 'M8.', 'M4': 'M8.', 'M6': 'M3 and M4, and #1385 for the number that moves.', 'M7': 'M3 and M4, and G7 for the way there in Sound.',
 'G0': 'Nothing.', 'G1': 'G0. G7 puts it into the window.', 'G2': 'G1. G7 puts it into the window.', 'G7': 'F4 (#1735), G1 and G2.',
 'G3': 'G1.', 'G4': 'G1.', 'G5': 'G7. What it needs from the core is in (#1742, #1755).', 'G6': 'G7.',
 'K2': 'G7, and #1766 (the window\'s actions for racks). Agents get racks (#1765) once this is in.', 'K3': 'K2.', 'K4': 'K2.', 'K5': 'K4 and F3 (#1734).', 'K6': 'K2 and #1767.',
 'B1': 'Nothing. It goes in connected and whole.', 'B3': 'B1, because it changes the same file. It goes in connected and whole.'}
rules = '''**The drawing:** [plan/design/index.html](https://github.com/dawai-app/dawai/blob/main/plan/design/index.html). Open it in Chrome from a working copy, with the busy and the nearly empty song, at both sizes. It doesn't settle letters, spacing or how a knob is drawn: those are plan/look.md and app/look.
**Names:** plan/look.md, "Words".

**For every ticket of the new window**
- After the merge dawai works whole: no button that does nothing, and nothing that could be done yesterday is gone.
- Behaviour stays as plan/look.md has it (what's heard, what waits, saving, faults, undo). Only where a thing stands and what it's called changes, except where this ticket says more.
- Everything is reached by keyboard, and `problems(page)` passes in every state.
- Pictures in the pull request: 1440 × 900 and 1080 × 600, busy and nearly empty.
- Not drawn and not written here? Ask chief-designer-1 rather than inventing a control.
'''
order = []
for k, title, body in re.findall(r'^## ([MGKB]\d)\. (.+?)\n(.*?)(?=^#{1,2} |\Z)', part, re.S | re.M):
    if k not in after: continue  # K1 is chief-architect-1's own tickets, and B2, B4 and B5 aren't due
    body = re.sub(r'^\*\*Comes after\*\*.*\n', '', body, flags=re.M).strip()
    yes = 'chief-architect-1.' if k == 'G0' else 'chief-designer-1, on the pictures.' + (' From the gallery first, and again when it is connected.' if k in ('G1', 'G2', 'M2', 'M5') else '')
    (out / f'{k}.md').write_text(f'Chief designer:\n\n{body}\n\n**Comes after:** {after[k]}\n**Yes:** {yes}\n**Model:** sonnet.\n\n{rules}\nBuilt with [aaw](https://github.com/colinhallett/aaw)\n')
    (out / f'{k}.title').write_text(f'{k}. {title}')
    order.append(k)
(out / 'order').write_text(' '.join(order))
print(order)

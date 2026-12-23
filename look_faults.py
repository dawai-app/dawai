"""The 12 faults builder-37 planted in `look` for #439. Never to be merged.

Run from the repository:  python3 look_faults.py [--check]
--check only says whether each place is still there exactly once. Otherwise each fault is planted by itself, the tests of
`look` are run, the file is put back, and the tests that failed are printed. About 3 s a fault.
Don't run it under `timeout`: that would leave a fault in a file. Look at `git diff` afterwards.
"""
import re, subprocess, sys

L = 'crates/tools/src/look/'
FAULTS = [
    # (what, file, right, wrong)
    ('a word of look counts as a name', 'crates/tools/src/names.rs', 'let word = word || WORDS.contains(&name.as_str());', ''),
    ('a full bar is asked for again', L + 'page.rs', 'if !is_first || block.lines[0].rest != lines[0].rest {', 'if true {'),
    ('a first part that is too long names itself', L + 'page.rs', '                0 => {\n                    add(cut_at', '                9999 => {\n                    add(cut_at'),
    ('things with other bars in one call', L + 'page.rs', 'partition(|block| block.bars == first.bars)', 'partition(|_| true)'),
    ('the rest is asked for without its bars', L + 'page.rs', 'call(names, first.bars.clone(), 2)', 'call(names, None, 2)'),
    ('what did not fit counts as seen', L + 'page.rs', '            shows.records.extend(ids);\n        }\n', '        }\n        shows.records.extend(ids);\n'),
    ('a long title is not cut', L + 'outline.rs', 'let mut text = shortened(&text, ONE_TITLE);', 'let mut text = text;'),
    ('what is before the tracks is not cut', L + 'outline.rs', 'let room = FOR_THE_START', 'let room = 90_000 + FOR_THE_START'),
    ('quotes in a name, where tracks are left out', L + 'outline.rs', '|name| quoted(name)', '|name| format!("\\"{name}\\"")'),
    ('quotes in a name, where clips are left out', L + 'outline.rs', 'quoted(&reading.names.name(*id))', 'format!("\\"{}\\"", reading.names.name(*id))'),
    ('a node counts its sound cables as seen', L + 'full.rs', 'cables.filter(|cable| !reading.is_sound(*cable))', 'cables.filter(|_| true)'),
    ('a track does not count its sound cables', L + 'full.rs', 'own.chain([id]).chain(joins).collect()', 'own.chain([id]).collect()'),
]


def failed():
    run = subprocess.run('cargo test -p tools --lib look 2>&1', shell=True, capture_output=True, text=True).stdout
    tests = sorted(set(re.findall(r'^test (\S+) \.\.\. FAILED', run, re.M)))
    return tests or ("DIDN'T COMPILE" if 'error' in run else 'got past')


only_check = '--check' in sys.argv
if not only_check:
    first = failed()
    if first != 'got past':
        sys.exit(f'Fails before any fault is planted: {first}')
for what, path, right, wrong in FAULTS:
    text = open(path).read()
    if text.count(right) != 1:
        print(f'{what}: the place is there {text.count(right)} times, so change it here first')
        continue
    if only_check:
        print(f'{what}: there')
        continue
    try:
        open(path, 'w').write(text.replace(right, wrong))
        print(f'{what}: {failed()}', flush=True)
    finally:
        open(path, 'w').write(text)

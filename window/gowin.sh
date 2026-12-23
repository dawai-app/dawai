# The runs for the owner's window, one browser at a time. q: types and quick tests. w: the window as built. b: with the stand-in. s: every state. g: what else changed.
cd /work/dawai/app; t() { node --test --test-reporter=spec "$@" 2>&1 | grep -E "^ *✖|^ℹ (pass|fail|duration)|Error|actual|expected|^ +[+-] |test.ts:"; }
case $1 in
q) npx tsc --noEmit -p . | head -30; t 'look/*.test.ts' 'time/*.test.ts' 'link/*.test.ts';;
w) t gallery/window.test.ts;;
b) t gallery/pretend.test.ts;;
s) t gallery/states.test.ts;;
g) t gallery/gallery.test.ts gallery/notes.test.ts;;
c) t gallery/connect.test.ts;;
v) t gallery/views.test.ts;;
esac

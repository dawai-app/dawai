# The light runs for #303, in order, stopping at nothing: each says how it went. About two minutes, one browser run at a time.
cd /work/dawai/app; t() { node --test --test-reporter=spec "$@" 2>&1 | grep -E "^ *✖|^ℹ (pass|fail|duration)|Error|actual|expected|^ +[+-] |test.ts:"; }
case $1 in
q) npx tsc --noEmit -p . | head -30; t 'look/*.test.ts' 'time/*.test.ts' 'link/*.test.ts'; python3 /work/shots/faults303.py | grep -v ^noticed;;
b) t gallery/pretend.test.ts gallery/gallery.test.ts;;
s) t gallery/states.test.ts gallery/views.test.ts;;
r) t gallery/still.test.ts gallery/slots.test.ts gallery/notes.test.ts;;
esac

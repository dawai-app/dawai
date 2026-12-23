cd /work/dawai/app
t() { node --test --test-reporter=spec "$@" 2>&1 | grep -E "^ *✖|^ℹ (pass|fail|duration)|Error|actual|expected|ms of|slots.test.ts:[0-9]"; }
t gallery/slots.test.ts
[ "$1" = slots ] || { t gallery/views.test.ts gallery/states.test.ts; t gallery/speed.test.ts; }

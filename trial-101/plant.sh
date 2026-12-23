cd /work/trial421; F=crates/mac/src/callback.rs; export CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0
try() { python3 - "$F" "$2" "$3" <<'P'
import sys
f,a,b=sys.argv[1:]; s=open(f).read(); assert s.count(a)==1,(a,s.count(a)); open(f,'w').write(s.replace(a,b))
P
echo "== $1"; N=200 timeout 60 cargo test --release -p mac --test trial421 -- --nocapture 2>&1 | grep -E "went wrong|^error|^  [0-9]+:" | head -2; git checkout -q $F; }
try "silence counts too" 'x.abs() <= SILENT' 'x.abs() < 0.0'
try "a device seen again rises again" '*self = Ease {' 'let _ = 0; *self = Ease {'
try "never rises on another device" 'self.device != Some(device)' 'self.device.is_none()'
try "19 dB" 'const BELOW: f32 = 20.0' 'const BELOW: f32 = 19.0'
try "muted is written" 'if self.out.muted {' 'if self.out.muted && song < 0.9 {'
git status --short; echo P-done

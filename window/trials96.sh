# reviewer-96's trial: the built window on the real dawai. Needs target/debug/dawai from the Rust step.
cd /work/dawai/app; mkdir -p scratch /work/shots/trial96; cp /work/shots/trial-438.ts scratch/
[ ../target/debug/dawai -nt ../crates/dawai/src/main.rs ] || echo "LOOK: the program may be older than the code"
node scratch/trial-438.ts ../target/debug/dawai /work/shots/trial96 2>&1 | grep -vi "undici\|trace-warn" | tee /work/shots/trial96/out.txt
rm -f scratch/trial-438.ts; rmdir scratch

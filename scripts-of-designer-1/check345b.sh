for c in b924370 48d628a; do echo "== $c"; cd /work/dawai && git switch -q --detach $c && cd app; cp /work/shots/v345b.ts.txt try345.tmp.ts
(npx vite --config gallery/vite.config.ts > /work/shots/server.log 2>&1 &); for i in $(seq 40); do curl -sf -o /dev/null http://localhost:5310/ && break; sleep 0.5; done
timeout 50 node try345.tmp.ts 2>&1 | grep -vi "undici\|trace-w" | cut -c1-400
pkill -f "gallery/vite.config.ts"; sleep 1; rm -f try345.tmp.ts; done
cd /work/dawai && git switch -q aaw/designer-1-notes-277; echo "left: $(pgrep -af 'vite|chrom' | grep -v pgrep | wc -l)"

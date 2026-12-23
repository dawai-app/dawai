set -u; cd /work/dawai && git switch -q --detach ${1:-cd41204} && cd app; cp /work/shots/v570.ts.txt try570.tmp.ts
(npx vite --config gallery/vite.config.ts > /work/shots/server.log 2>&1 &); for i in $(seq 40); do curl -sf -o /dev/null http://localhost:5310/ && break; sleep 0.5; done
timeout 90 node try570.tmp.ts 2>&1 | grep -vi "undici\|trace-w" | cut -c1-900
pkill -f "gallery/vite.config.ts"; sleep 1; rm -f try570.tmp.ts; cd /work/dawai && git switch -q aaw/designer-1-notes-refused; echo "left: $(pgrep -af 'vite|chrom' | grep -v pgrep | wc -l)"; git status -sb | head -3

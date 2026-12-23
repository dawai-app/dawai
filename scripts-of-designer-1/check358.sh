cd /work/dawai/app; cp /work/shots/v358.ts.txt try358.tmp.ts
(npx vite --config gallery/vite.config.ts > /work/shots/server.log 2>&1 &); for i in $(seq 40); do curl -sf -o /dev/null http://localhost:5310/ && break; sleep 0.5; done
timeout 80 node try358.tmp.ts 2>&1 | grep -vi "undici\|trace-w" | cut -c1-700
pkill -f "gallery/vite.config.ts"; sleep 1; rm -f try358.tmp.ts; echo "left: $(pgrep -af 'vite|chrom' | grep -v pgrep | wc -l)"

#!/bin/sh
# Starts dawai with a folder of its own, on free ports, and writes the agents' settings for Claude Code. Never prints the key.
cd /work/real; port=$1
HOME=/work/real/home nohup /work/dawai/target/debug/dawai --data /work/real/data --agents-port $port --window-port 0 --test-song 1 >out.txt 2>err.txt </dev/null &
echo $! > pid
for i in $(seq 50); do [ -s out.txt ] && break; sleep 0.1; done
cat out.txt
python3 - <<'P'
import json,os
port=json.loads(open('/work/real/out.txt').readline())['agents_port']
key=open('/work/real/data/agents-key').read().strip()
fd=os.open('/work/real/mcp.json',os.O_WRONLY|os.O_CREAT|os.O_TRUNC,0o600)
os.write(fd,json.dumps({"mcpServers":{"dawai":{"type":"http","url":f"http://127.0.0.1:{port}/mcp/{key}"}}}).encode())
P

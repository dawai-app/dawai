#!/bin/sh
# Says whether Claude Code can connect to the dawai that start.sh started. Its settings are its own, and the key is hidden.
cd /work/real; mkdir -p cfg; (umask 077; cp mcp.json cfg/.claude.json)
CLAUDE_CONFIG_DIR=/work/real/cfg timeout 60 claude mcp list 2>&1 | python3 -c "
import sys; key = open('/work/real/data/agents-key').read().strip(); print(sys.stdin.read().replace(key, '<KEY>'))"

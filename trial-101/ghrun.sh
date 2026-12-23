#!/bin/bash
# ghrun.sh <commit>: one line on the full check GitHub ran on exactly that commit
cd /work/dawai; gh api "repos/dawai-app/dawai/actions/runs?head_sha=$1" -q '.workflow_runs[] | select(.name=="checks") | "\(.id) \(.status) \(.conclusion)"' | head -1

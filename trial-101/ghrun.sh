#!/bin/bash
# ghrun.sh <commit>: one line on the full check GitHub ran on exactly that commit
cd /work/dawai; gh api "repos/dawai-app/dawai/actions/runs?head_sha=$1" -q '.workflow_runs[] | select(.path|startswith(".github/workflows/checks.yml")) | select(.display_title=="check full" or .event=="push") | "\(.id) \(.status) \(.conclusion)"' | head -1

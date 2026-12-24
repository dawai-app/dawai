#!/bin/bash
# The same commit run twice for the same thing, not counting stopped ones.
gh api "repos/dawai-app/dawai/actions/runs?per_page=100&created=>=2026-12-24T00:44:00Z" -q '.workflow_runs[]|select(.conclusion!="cancelled")|[.head_sha[:8],.display_title]|@tsv' | grep -v "^5b3f8c3e" | sort | uniq -d

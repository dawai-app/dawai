#!/bin/bash
# runs.sh: the newest runs, their jobs and the minutes counted
gh api "repos/dawai-app/dawai/actions/runs?per_page=${1:-12}" -q '.workflow_runs[]|[.id,.head_branch,.head_sha[:8],.status,.conclusion,.created_at]|@tsv' | while read -r id rest; do echo "$id $rest"; gh api "repos/dawai-app/dawai/actions/runs/$id/jobs?per_page=60" -q '.jobs[]|["   ",.id,.name,.status,.conclusion,(if .completed_at and .conclusion!="skipped" then ((((.completed_at|fromdate)-(.started_at|fromdate))/60)|ceil|if .<1 then 1 else . end) else 0 end)]|@tsv'; done

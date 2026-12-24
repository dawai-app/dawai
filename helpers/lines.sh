#!/bin/bash
# lines.sh: every finished trial job's lines that aren't in /work/lines yet
mkdir -p /work/lines
for r in 51458740345 51465139994 51468459086 51472851428 51474162001; do gh api repos/dawai-app/dawai/actions/runs/$r/jobs -q '.jobs[]|select(.status=="completed")|[.id,.started_at,.completed_at,.conclusion]|@tsv' | while read -r id a b c; do [ -s /work/lines/$id ] && continue; echo "== $id $a $b $c"; gh api --allow-escape-sequences repos/dawai-app/dawai/actions/jobs/$id/logs | cut -c30- | grep -E "PASSED|FAILED|passed$|add up|Seconds of" | tee /work/lines/$id; done; done

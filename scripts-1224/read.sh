cd /work/join; gh run view $1 --json conclusion,startedAt,updatedAt
gh run view $1 --log 2>/dev/null | sed -E 's/^[^\t]*\t[^\t]*\t[^ ]*[0-9TZ:.-]+Z ?//' > /work/run.txt
n=$(grep -n 'else ./check "$LEVEL"; fi' /work/run.txt | tail -1 | cut -d: -f1); tail -n +$((n+5)) /work/run.txt > /work/run2.txt; wc /work/run2.txt
grep -nE "^(error|FAILED|PASSED|passed|failed)|panicked|^test .*FAILED|^not ok|✖" /work/run2.txt | head -60

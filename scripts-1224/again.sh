#!/bin/bash
# commit on the throwaway branch, push, start a first build, print its id
cd /work/join && git add -A && git commit -qm "$1

Built with aaw (https://github.com/colinhallett/aaw)"
git push -q origin project-first-build 2>&1 | grep -v remote
gh api -X POST repos/dawai-app/dawai/actions/workflows/checks.yml/dispatches -f ref=project-first-build -f 'inputs[level]=first-build'
sleep 8; gh run list --branch project-first-build -L 1 --json databaseId -q '.[0].databaseId'

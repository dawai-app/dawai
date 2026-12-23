#!/bin/bash
# Puts what's done so far on the reviewer's own branch.
exec 9>/home/agent/crash-trial/keep.lock; flock 9
cp /home/agent/crash-trial/every_byte.log /home/agent/crash-trial/branch/trial-341/ && cd /home/agent/crash-trial/branch && git add trial-341 && git commit -qm "Crash at every byte: $(grep -c ^ok trial-341/every_byte.log) of 80 pieces

Built with aaw (https://github.com/colinhallett/aaw)" && timeout 60 git push -q origin HEAD:aaw/reviewer-82-a414

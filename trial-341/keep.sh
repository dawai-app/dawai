#!/bin/bash
# Puts what's done so far on the reviewer's own branch.
exec 9>/tmp/trial/keep.lock; flock 9
cp /tmp/trial/{every_byte.log,queue.sh,pause.sh,keep.sh} /tmp/mine/trial-341/ && cd /tmp/mine && git add trial-341 && git commit -qm "Crash at every byte: $(grep -c ^ok trial-341/every_byte.log) of 80 pieces

Built with aaw (https://github.com/colinhallett/aaw)" && timeout 60 git push -q origin HEAD:aaw/reviewer-82-a414

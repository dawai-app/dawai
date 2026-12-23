#!/bin/bash
# Pushes the list within half a minute of each finished piece.
while [ ! -e /tmp/trial/stop ]; do cmp -s /tmp/trial/every_byte.log /tmp/mine/trial-341/every_byte.log || bash /tmp/trial/keep.sh > /dev/null 2>&1; sleep 20; done

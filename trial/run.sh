#!/bin/bash
# Planted faults: each has to be noticed by a test. It fails if one isn't.
set -euo pipefail
python3 trial/faults.py
git diff --exit-code

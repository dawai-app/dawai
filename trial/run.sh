#!/bin/bash
# What this trial runs. Put your own commands here. It ends at the first that fails; remove `-e` to go on.
set -euo pipefail
cargo --version
nproc

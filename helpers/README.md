# Trying #408 by hand

None of these prints the key. The paths are fixed: dawai's working copy in /work/dawai, the rest in /work/real.

    mkdir -p /work/real/sdk /work/real/home /work/faults
    cp start.sh claude.sh /work/real; cp use.mjs package.json package-lock.json /work/real/sdk; cp run.py /work/faults
    (cd /work/dawai && cargo build -p dawai)
    (cd /work/real/sdk && npm ci --ignore-scripts)

    /work/real/start.sh 0        # 0 is any free port; to start again at the same address, give that port
    /work/real/claude.sh         # should say dawai is connected
    cd /work/real/sdk
    export NO_PROXY=127.0.0.1 NODE_NO_WARNINGS=1
    node use.mjs old             # MCP with `initialize`
    node use.mjs new             # MCP 2026-07-28
    node use.mjs new Juniper     # as an agent that was here before
    kill $(cat /work/real/pid)

`use.mjs` should show a name, the same one on a new connection, two refusals (a wrong field, a person's name), ten calls at
once, and what an app says about a wrong key.

`run.py` plants 27 faults one at a time and says which test notices each: `/work/faults/run.py [name of one]`. It changes
files in /work/dawai and puts them back. It was written for fc0eebb, so a fault may not find its line any more.

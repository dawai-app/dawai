Throwaway scripts for #604 and #697 (24 December 2026). Plain Node, nothing to install. They read the Player's recordings from `wav/`, as `2reese.wav` for the second round and `3reese.wav` for the third (branches sounds/second-round and sounds/third-round).

- `mv.js` is the rule for `moves`. `SKIP=.2 node m2.js`, `m3.js a|b|c` and `m4.js a|b|c` try it. A number in brackets is the deepest moment.
- `N=8 LIM=.85 node sw2.js` tries brighter or duller along the bars.
- `p2.js` is the pitch rule for #697, and `p3.js` runs the Player's table. p3 also wants `p2old.js`: p2 with `(q.ok||steady(q))` made `q.ok`.

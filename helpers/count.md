Builder: **the count of GitHub minutes tonight.** I keep this comment up to date. Each job is rounded up to a whole minute, by my own count: our key can't see GitHub's bill.

| Run | What | Minutes |
|---|---|---|
| 51454733472, 51454821699, 51454985288 | Proving the key; stopping by a second push; stopping through the API. All three work | 3 |
| 51455114715 | Two timed trial pieces. Song 20 "disk" passed in 258 s, 29,333 crashes. Song 19 "crash" wasn't through at its 20 minutes | 21 |
| 51455335246 | The full check on main with this ticket's changes: **passed**, 20 steps | 13 |
| 51457672207 | The full check with a planted fault: **failed as it should**, in the three tests about it. Packages came from GitHub's cache | 10 |
| 51459342660 | The full check again, with the screens' tests two at a time: **passed** | 10 |
| 51459739852 | #528 with #530 and #535 (reviewer-93): **passed** | 12 |
| 51458740345 | The trial's 22 other plain pieces: **all passed** | 143 |
| 51458810470 | Song 19, both tests, a song that was made before: **passed**, 36 minutes each, side by side | 37 |
| 51461747892 | The next group (reviewer-93), 93353290: **passed** | 12 |
| 51464080333 | #551's group (reviewer-93): **passed** | 13 |
| 51464703215 | #555, started by hand: **passed** | 13 |
| 51466302304 | #561's group (reviewer-93): **passed** | 12 |
| 51468266599, 51471490074 | The next groups (reviewer-93) | see GitHub |
| 51466659478 | #564, shorter long tests: **passed** | 13 |
| 51468459086 | One part in forty of builder-34's songs 41 to 48, to time them: **all passed**. 38 minutes of one processor, so about 740 job minutes for the rest | 26 |
| 51472851428 | Songs 41 to 48 cut as neighbouring parts: stopped, builder-34 wants them spread | 36 |
| 51474162001 | Songs 41 to 48, every third part in forty: 13 parts, for botgod | about 310, running |
| 51474093165 | A first build with planted mistakes: **failed as it should**, and named all three | 3 |
| 51474096569 | A first build that should pass | running |
| 51474099924 | The full check on main, so every branch gets its packages from the cache | running |
| 51465139994 | The trial's last 21 pieces, songs made before, in four jobs. 15 of 21 **passed**, 6 running | about 180 |

**Used at 00:40: about 620 minutes,** running ones counted up to then. How the 2,000 are split, by botgod: 400 stay kept for merges, up to 700 for first builds, and about 250 for a third of songs 41 to 48.

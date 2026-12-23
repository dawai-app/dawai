# Measuring First song

Only for First song (#380), at 126 beats a minute, and not part of dawai. `gcc -O2 -o parts parts.c -lm`, then `./parts <file.wav>`, and the same for `details.c`.

**The file's name decides which form it's measured as:** a name that starts with `n` is the long song, and any other is the 16 bars.

- `parts`: loudness, peak, bands and width of each part, and the loudness of every bar
- `details`: gaps under -60 dB, the highest peaks, the clap without the kick, the chord stabs and the bass notes

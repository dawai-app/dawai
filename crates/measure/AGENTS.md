# Measuring sound

- **Made-up sounds pass what real ones don't:** test outside the range you have in mind, and compare First song with the new part on and off (`dawai render --first-song --to x.wav`).
- **For a saw in a test,** work out each harmonic from the two before it, as `saw` in `tests/swings.rs` does.
- **For a new way of measuring,** feed it two plain tones and check the words are true.
- **Left against right** flickers between unrelated sides, and really does swing with a chorus on a bass: try a new limit
  in `src/sides.rs` on real stems, not only on noise.

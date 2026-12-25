# Sound files

- **Real faults only showed in M4A files made on the Mac.** For a change to reading them, ask the Tester early.
- **No ffmpeg here:** the aarch64 wheel of `imageio-ffmpeg` on pypi.org, unzipped, has one. Make odd files with it and compare `cargo run --release -p sound-files --example look -- --raw <out> <file>` with its decode.

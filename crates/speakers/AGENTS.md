# Mac sound

- **From Docker, check Mac-only code** with `rustup target add aarch64-apple-darwin`, then `cargo clippy -p speakers --all-targets --target aarch64-apple-darwin`. It doesn't link or run.
- **Whatever newly reaches a device** is held to -1..1 before it's turned down: the engine lets a node give up to 120 dB. Test it with a node that gives 1,000. Files are another matter: 32-bit float keeps what's over 0 dB.
- **Read an outside crate's own source:** a pretend device can't show what it does by itself.
- **Try two jumps within 5 ms, asking in callbacks of 128:** they once clicked.
- **On a real Mac the slowest callbacks take about a third longer than the average,** so a limit on the average comes too late. Ask the Tester for real numbers early. `--time-for-sound` makes a Mac seem busy.

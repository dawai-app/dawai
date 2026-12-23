//! The Mac's sound device. Empty anywhere but on a Mac, so checks run in a sandbox don't look inside.
#![cfg(target_os = "macos")]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

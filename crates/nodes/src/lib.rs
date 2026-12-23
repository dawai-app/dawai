//! The nodes, one file each, in `src/all/`. A node uses only the kit. To write one, read `plan/node-files.md`.
//!
//! Nothing here is used by name: everyone finds the nodes through the kit's list. A program or a test puts them in it
//! with `use nodes as _;`.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

/// So that `Try` notices a node that reserves memory while it runs.
#[cfg(test)]
#[global_allocator]
static MEMORY: kit::CountMemory = kit::CountMemory;

// One private module for each file in src/all, from build.rs. Because they're private, the compiler notices a setting
// that its node never reads.
include!(concat!(env!("OUT_DIR"), "/all.rs"));

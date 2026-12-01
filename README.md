# fs-lib-tuf: read a file from a TUF repository, verified

`fs-lib-tuf` is a small Rust library with one function, `read_target`: it follows the signed TUF chain (root, timestamp, snapshot, targets) from one trusted `root.json` and returns a target file only after signatures, the version order of the chain and expiry are checked within that one call. It keeps no state between calls, so it does not detect a rollback across calls (the caller must).
Pattern: Adapter – the crate `tough` (not changed by us) behind one narrow read contract. Standard: TUF (The Update Framework).
Tests include the reference metadata of the TUF reference implementation (tests/reference.rs) and `tests/expiry.rs` with an unchanged copy of the test data `expired-repository` of `tough` 0.24.0 (MIT OR Apache-2.0); the tests also refuse a changed target file, damaged metadata, another root and an unlisted target.
Licence: MIT OR Apache-2.0. Claude (Anthropic) helped write this code; it is checked by tests and an independent review.
Origin: moved byte-identical out of `fs-packages` (crates/fs-packages-tuf, commit 561ebfb4888303bbb68583df8cff9ae7830eb35d).

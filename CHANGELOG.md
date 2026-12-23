# Changelog

Version = tag (number scheme 0.N.x: appending = x, a break = N). No tag is set by the work branch.

## 0.2.0

### English

- Breaking: the crate is now `fs-signing-tuf` (it was `fs-lib-tuf`); no old name is left in the crate.
- Changed: the minimum Rust version is 1.95 (it was 1.89), the line the contract crates fs-kernel-catalogs, fs-kernel-registry and fs-kernel-signing 0.8.6 declare.
- Breaking: `read_target` and `TufError` are removed, replaced by the object `Tuf` (`impl SourceTrust`, key `tuf`) of the contract `catalogs`. Nothing depended on 0.1.0.
- New: `Tuf::new(root, state, scratch)`; the trait `TufState` (typed record per source: newest root bytes and the highest root, timestamp, snapshot and targets version; forward only; a read error refuses, it is never first contact); `MemoryState`; `limits` (named size and count limits).
- The check: root present (else `NoRoot`); all proofs read into an owned map before tough starts; a transport that answers only from that map; a fresh empty datastore per check, removed afterwards; every role's expiry checked against `Fetched::now` in our code; no role below the kept version (`Rollback`); the target listed with the length and SHA-256 of the file (else `Invalid`); the contract's `freshness` over the claims with the chain's earlier expiry; the state is written only after everything passed.
- Fast-forward recovery (TUF 5.3.11): when the believed root is newer than the kept one and the keys or threshold of the timestamp role changed, the kept timestamp and snapshot versions are not compared; when the snapshot role changed, the kept snapshot version is not compared; targets stay checked. The store accepts a lower timestamp/snapshot only with a higher root.
- The number of questions of one chain is counted and refused above `MAX_QUESTIONS`.
- Test data is generated at test time (no fixed expiry date); the copied reference and expired metadata of 0.1.0 are removed.
- Not in this version: built-in root as data, `Display` for the old error type (gone with it), the standard-store implementor of `TufState`.
- Written with the help of Claude (Anthropic).

### Deutsch

- Bruchaenderung: Das Crate heisst jetzt `fs-signing-tuf` (vorher `fs-lib-tuf`); `read_target` und `TufError` entfallen und werden durch das Objekt `Tuf` (`SourceTrust`, Schluessel `tuf`) ersetzt. Pro Quelle wird der neueste Root und die hoechste Version jeder Rolle gemerkt; Rueckschritt, Ablauf und ein nicht gelistetes oder veraendertes Ziel werden abgewiesen. Geschrieben mit Hilfe von Claude (Anthropic).

## 0.1.0

### English

- First version as a library of its own and in the registry `freesynergy`: `read_target` and `TufError`, moved byte-identical (code and tests with the TUF reference metadata) out of `fs-packages` (crate `fs-packages-tuf`, commit 561ebfb4888303bbb68583df8cff9ae7830eb35d); only the crate name changed (`fs-lib-tuf`, lib `fs_lib_tuf`) and the Pattern line was added.
- `publish = ["freesynergy"]`; `LICENSE-MIT` and `LICENSE-APACHE` in the crate folder; no `Cargo.lock` committed (library); CI pins are fs-release ec349bdb.
- Test `tests/expiry.rs` refuses an expired chain; its data in `tests/data/tough-expired-repository` is an unchanged copy of `tests/data/expired-repository` of `tough` 0.24.0 (MIT OR Apache-2.0). The checks run inside one call; no state is kept between calls, so a rollback across calls is not detected (the caller keeps that).
- Written with the help of Claude (Anthropic).

### Deutsch

- Erste Fassung als eigene Bibliothek und in der Registry `freesynergy`: `read_target` und `TufError`, byte-gleich (Code und Tests mit den TUF-Referenzdaten) aus `fs-packages` (Crate `fs-packages-tuf`, Commit 561ebfb4888303bbb68583df8cff9ae7830eb35d) uebernommen; nur der Crate-Name aendert sich (`fs-lib-tuf`, Lib `fs_lib_tuf`), dazu die Pattern-Zeile. Geschrieben mit Hilfe von Claude (Anthropic).

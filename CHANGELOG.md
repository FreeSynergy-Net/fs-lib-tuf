# Changelog

Version = tag (number scheme 0.N.x: appending = x, a break = N). No tag is set by the work branch.

## 0.1.0

### English

- First version as a library of its own and in the registry `freesynergy`: `read_target` and `TufError`, moved byte-identical (code and tests with the TUF reference metadata) out of `fs-packages` (crate `fs-packages-tuf`, commit 561ebfb4888303bbb68583df8cff9ae7830eb35d); only the crate name changed (`fs-lib-tuf`, lib `fs_lib_tuf`) and the Pattern line was added.
- `publish = ["freesynergy"]`; `LICENSE-MIT` and `LICENSE-APACHE` in the crate folder; no `Cargo.lock` committed (library); CI pins are fs-release ec349bdb.
- Test `tests/expiry.rs` refuses an expired chain; its data in `tests/data/tough-expired-repository` is an unchanged copy of `tests/data/expired-repository` of `tough` 0.24.0 (MIT OR Apache-2.0). The checks run inside one call; no state is kept between calls, so a rollback across calls is not detected (the caller keeps that).
- Written with the help of Claude (Anthropic).

### Deutsch

- Erste Fassung als eigene Bibliothek und in der Registry `freesynergy`: `read_target` und `TufError`, byte-gleich (Code und Tests mit den TUF-Referenzdaten) aus `fs-packages` (Crate `fs-packages-tuf`, Commit 561ebfb4888303bbb68583df8cff9ae7830eb35d) uebernommen; nur der Crate-Name aendert sich (`fs-lib-tuf`, Lib `fs_lib_tuf`), dazu die Pattern-Zeile. Geschrieben mit Hilfe von Claude (Anthropic).

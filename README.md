# fs-signing-tuf: the TUF object `tuf` of the contract `catalogs`

`fs-signing-tuf` holds ONE object, `Tuf` (`Keyed::key() == "tuf"`, `impl SourceTrust`): it says whether a catalog file may be believed because a signed TUF chain (root steps, timestamp, snapshot, targets) lists exactly its bytes. It follows the chain from a trusted `root.json`, checks signatures, version order and the expiry of every role, compares the file with the signed length and SHA-256, and keeps per source the newest root it believed and the highest version of each role, so an older state never opens anything again (after a root step that changes the keys or threshold of the timestamp role, the kept timestamp and snapshot versions are dropped, and after a change of the snapshot role the snapshot version: TUF 5.3.11 fast-forward recovery), also when the source withholds the newer root.
Pattern: Strategy (one way of vouching) over an Adapter: the crate `tough` (foreign code, not changed by us) is used only inside this crate.

## Use
`Tuf::new(root, state, scratch)`: `root` = the bytes of the trusted `root.json` of the source (`None`: every check answers `NoRoot`); `state` = a `TufState` (what is kept per source); `scratch` = a directory under the module's data directory (never `/tmp`) in which every check makes a fresh empty directory for tough and removes it afterwards. The object asks the delivery of the source for its files (`Fetched::proofs`) by name; every question has a size limit and the number of questions is bounded (`fs_signing_tuf::limits`).

## Honest limits
- It fetches nothing. The delivery of the source answers the questions.
- It stores nothing by itself. The state sits behind the trait `TufState`; the real store is the standard store of the module (a separate step). This crate ships only `MemoryState` (gone with the process), for the kit and for tests.
- The state is a snapshot of the last accepted check. Two checks of one source at the same moment both see the same older state; a stored record only moves forward.
- More than `MAX_ROOT_STEPS` (16) new root versions since the last check lock the source: tough follows 16 steps and then refuses, so every later check refuses too. (An option for later: believe the first 16 and continue at the next check.)
- Delegated targets roles are not supported (only the top-level targets file).
- Intermediate roots are checked for signature and version, not for expiry (as TUF says); the final root and every other role are checked against `Fetched::now`.
- A built-in root of the organization is data of the source's record, not code of this crate.

## Changed in 0.2.0 (breaking)
The crate was `fs-lib-tuf` with the function `read_target`; that function is gone, replaced by the object `Tuf`. See CHANGELOG.md.

Tests make their metadata at test time (own keys, expiry relative to now); no fixed expiry dates and no copied test data.
Licence: MIT OR Apache-2.0. Claude (Anthropic) helped write this code; it is checked by tests and an independent review.

//! Pattern: Adapter – `tough` (TUF, ADR 0062) behind the contract `SourceTrust`: the object [`Tuf`] (key `tuf`)
//! says whether a catalog file may be believed because a signed TUF chain lists exactly its bytes.
//!
//! What it does: from a trusted `root.json` it follows the chain the source delivered beside the file (root steps,
//! timestamp, snapshot, targets), checks signatures, version order and the expiry of every role, compares the file
//! with the signed length and SHA-256, and remembers per source the newest root and the highest versions, so an older
//! state never opens anything again (also when the source withholds a newer root).
//!
//! Honest limits:
//! - It fetches nothing: the delivery of the source answers the questions for the files ([`fs_kernel_catalogs::Proofs`]).
//! - It stores nothing by itself: the state sits behind [`TufState`]; the module's standard store is the real implementor
//!   (this crate ships only [`MemoryState`], gone with the process).
//! - The state is a snapshot: two checks at the same time on one source see the same older state; a stored record only moves forward.
//! - Delegated targets roles are not supported; only top-level targets.
//! - Intermediate roots are checked for signatures and version, not for expiry (as TUF says); the final root and every other role are.
//! - A built-in root of the organization is data of the source's record, not code of this crate.
#![deny(missing_docs)]

mod chain;
mod gather;
pub mod limits;
mod state;
mod transport;
mod tuf;

pub use state::{MemoryState, StateFault, TufRecord, TufState};
pub use tuf::Tuf;

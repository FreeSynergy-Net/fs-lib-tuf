//! Pattern: Constants – the limits of one check, named in one place.
//!
//! Nothing here is a setting of a source: a source that delivers more is refused.

/// How many root steps (`N+1.root.json`) one check may follow. One step more is refused (tough is given one more than
/// this, because it refuses when the last step it may take is reached).
pub const MAX_ROOT_STEPS: u64 = STEPS as u64;

const STEPS: usize = 16;

/// The longest root file, in bytes (also the limit of each question for a root).
pub const MAX_ROOT_BYTES: usize = 64 * 1024;

/// The longest `timestamp.json`, in bytes.
pub const MAX_TIMESTAMP_BYTES: usize = 64 * 1024;

/// The longest snapshot file, in bytes.
pub const MAX_SNAPSHOT_BYTES: usize = 256 * 1024;

/// The longest targets file, in bytes.
pub const MAX_TARGETS_BYTES: usize = 1024 * 1024;

/// The most questions one check asks of the proofs: timestamp, snapshot in two spellings, targets in two spellings,
/// and the root steps (one more than allowed, to see that the chain is too long). Well inside the budget of a delivery.
pub const MAX_QUESTIONS: usize = 5 + STEPS + 1;

/// The fixed fake address the metadata of the chain lives under; no byte of it is ever fetched.
pub(crate) const METADATA_BASE: &str = "https://tuf.invalid/metadata/";

/// The fixed fake address of the targets; the target file is never fetched through tough (it is `Fetched::file`).
pub(crate) const TARGETS_BASE: &str = "https://tuf.invalid/targets/";

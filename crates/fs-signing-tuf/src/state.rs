//! Pattern: Repository – what a TUF object remembers of ONE source between checks: the newest root it believed (as
//! bytes) and the highest version of each role it saw. It only moves forward; a store that cannot be read is an
//! error, never "first contact" (a deleted store must not reopen an old root). The real store is the module's
//! standard store; this crate ships only the in-memory implementor, for the kit and for tests.

use std::collections::HashMap;
use std::fmt;
use std::num::NonZeroU64;
use std::sync::Mutex;

use fs_kernel_catalogs::SourceId;

/// What is kept of one source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TufRecord {
    /// The newest root file that was believed, byte for byte. The next check starts from it.
    pub root_bytes: Vec<u8>,
    /// Version of that root.
    pub root: NonZeroU64,
    /// Highest `timestamp` version seen.
    pub timestamp: NonZeroU64,
    /// Highest `snapshot` version seen.
    pub snapshot: NonZeroU64,
    /// Highest `targets` version seen.
    pub targets: NonZeroU64,
}

impl TufRecord {
    /// True when `self` may replace `old` (the forward-only rule of a store): root and targets are not below, and
    /// timestamp and snapshot are not below unless the root is higher (a rotation of their keys may have reset them,
    /// TUF 5.3.11 fast-forward recovery; the check decides that, the store only sees a higher root).
    #[must_use]
    pub fn follows(&self, old: &TufRecord) -> bool {
        self.root >= old.root
            && self.targets >= old.targets
            && (self.root > old.root
                || (self.timestamp >= old.timestamp && self.snapshot >= old.snapshot))
    }
}

/// The state could not be read or written; first error line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateFault(pub String);

impl fmt::Display for StateFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StateFault {}

/// Pattern: Repository – the kept state of the sources of one TUF object. Implementors take care of three duties:
/// - `get` answers `Ok(None)` ONLY for a source that was never stored; a store that is missing, broken or unreadable
///   answers `Err` (the check then refuses);
/// - `put` only moves forward: a record with any version below the stored one is refused;
/// - what `put` accepted is there for the next `get`, also after a restart (the in-memory implementor is the exception).
pub trait TufState: fmt::Debug + Send + Sync {
    /// The record of `source`, or `None` when nothing was ever stored for it.
    ///
    /// # Errors
    /// [`StateFault`] when the store cannot be read.
    fn get(&self, source: &SourceId) -> Result<Option<TufRecord>, StateFault>;

    /// Stores `record` for `source`.
    ///
    /// # Errors
    /// [`StateFault`] when the store cannot be written, or when `record` has a version below the stored one.
    fn put(&self, source: &SourceId, record: &TufRecord) -> Result<(), StateFault>;
}

/// The state in memory: gone with the process. For the kit and tests; a module keeps its state in its standard store.
#[derive(Debug, Default)]
pub struct MemoryState {
    records: Mutex<HashMap<SourceId, TufRecord>>,
}

impl MemoryState {
    /// An empty state (every source is at first contact).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl TufState for MemoryState {
    fn get(&self, source: &SourceId) -> Result<Option<TufRecord>, StateFault> {
        let records = self
            .records
            .lock()
            .map_err(|_| StateFault("the state is poisoned".to_owned()))?;
        Ok(records.get(source).cloned())
    }

    fn put(&self, source: &SourceId, record: &TufRecord) -> Result<(), StateFault> {
        let mut records = self
            .records
            .lock()
            .map_err(|_| StateFault("the state is poisoned".to_owned()))?;
        if records.get(source).is_some_and(|old| !record.follows(old)) {
            return Err(StateFault(
                "a record below the stored one is refused".to_owned(),
            ));
        }
        records.insert(source.clone(), record.clone());
        Ok(())
    }
}

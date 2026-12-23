//! Pattern: Adapter – tough loads and verifies the chain from the files of one check; this module hands back only
//! plain facts (versions, expiries, the entry of the wanted target). tough runs on a thread of its own with a runtime
//! of its own, so a caller inside another runtime is no problem. The datastore of tough is a FRESH empty directory per
//! call and removed afterwards: it would otherwise be a second truth about rollback.

use std::num::NonZeroU64;
use std::path::Path;

use fs_kernel_catalogs::TrustRefusal;
use tough::schema::Target;
use tough::{ExpirationEnforcement, Limits, RepositoryLoader, TargetName};
use url::Url;

use crate::limits::{
    MAX_ROOT_BYTES, MAX_ROOT_STEPS, MAX_SNAPSHOT_BYTES, MAX_TARGETS_BYTES, MAX_TIMESTAMP_BYTES,
    METADATA_BASE, TARGETS_BASE,
};
use crate::transport::{Files, MapTransport};

/// What a verified chain says.
#[derive(Debug)]
pub(crate) struct Chain {
    pub(crate) root: NonZeroU64,
    pub(crate) timestamp: NonZeroU64,
    pub(crate) snapshot: NonZeroU64,
    pub(crate) targets: NonZeroU64,
    /// The earliest `expires` of the four roles, in seconds since the epoch (negative = long ago).
    pub(crate) earliest_expiry: i64,
    /// The signed entry of the wanted target: length and SHA-256.
    pub(crate) target: Option<(u64, Vec<u8>)>,
}

/// The first line of an error.
pub(crate) fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").to_owned()
}

pub(crate) fn failed(what: &str, why: &dyn std::fmt::Display) -> TrustRefusal {
    TrustRefusal::Failed(format!("{what}: {}", first_line(&why.to_string())))
}

fn nonzero(version: u64) -> NonZeroU64 {
    NonZeroU64::new(version).unwrap_or(NonZeroU64::MIN)
}

/// Loads the chain from `root` and `files`, with the datastore in `datastore`.
///
/// # Errors
/// `Failed` with the first line of tough's error (signature, version order, missing role, too many root steps, ...).
pub(crate) fn load(
    root: &[u8],
    files: Files,
    datastore: &Path,
    target: &str,
) -> Result<Chain, TrustRefusal> {
    let urls = (Url::parse(METADATA_BASE), Url::parse(TARGETS_BASE));
    let (Ok(metadata), Ok(targets)) = urls else {
        return Err(TrustRefusal::Failed("the fixed base address".to_owned()));
    };
    let wanted = TargetName::new(target).ok();
    let limits = Limits {
        max_root_size: MAX_ROOT_BYTES as u64,
        max_targets_size: MAX_TARGETS_BYTES as u64,
        max_timestamp_size: MAX_TIMESTAMP_BYTES as u64,
        max_snapshot_size: MAX_SNAPSHOT_BYTES as u64,
        // tough refuses when the last step it may take is reached, so one more than the steps we allow.
        max_root_updates: MAX_ROOT_STEPS + 1,
    };
    let work = move || -> Result<Chain, TrustRefusal> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .map_err(|e| failed("runtime", &e))?;
        let repo = runtime
            .block_on(
                RepositoryLoader::new(&root, metadata, targets)
                    .transport(MapTransport::new(files))
                    .limits(limits)
                    .datastore(datastore)
                    .expiration_enforcement(ExpirationEnforcement::Unsafe)
                    .load(),
            )
            .map_err(|e| failed("the TUF chain", &e))?;
        let (r, t, s, g) = (
            repo.root(),
            repo.timestamp(),
            repo.snapshot(),
            repo.targets(),
        );
        let earliest_expiry = [
            r.signed.expires,
            t.signed.expires,
            s.signed.expires,
            g.signed.expires,
        ]
        .iter()
        .map(|expires| expires.as_second())
        .min()
        .unwrap_or(i64::MIN);
        let entry: Option<&Target> = wanted.as_ref().and_then(|name| g.signed.targets.get(name));
        Ok(Chain {
            root: nonzero(r.signed.version.get()),
            timestamp: nonzero(t.signed.version.get()),
            snapshot: nonzero(s.signed.version.get()),
            targets: nonzero(g.signed.version.get()),
            earliest_expiry,
            target: entry.map(|e| (e.length, e.hashes.sha256.to_vec())),
        })
    };
    std::thread::scope(|scope| {
        scope
            .spawn(work)
            .join()
            .unwrap_or_else(|_| Err(TrustRefusal::Failed("the TUF check panicked".to_owned())))
    })
}

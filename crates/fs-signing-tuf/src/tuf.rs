//! Pattern: Strategy – the TUF way of vouching for a catalog file (`tuf`): a trusted root, the signed chain, kept
//! rollback state, and the target compared with the bytes handed in. One object per source set; the state is kept
//! per source.
//!
//! The check, in this order: root present; the proofs of the chain read into an owned map; tough verifies the
//! chain from the newest root that was believed (the kept one, else the one given); no role below the kept
//! version; every role's expiry against `now`; the target listed with the length and SHA-256 of the file; the
//! contract's `freshness` over the claims with the chain's earlier expiry; only then the state is written.

use std::path::PathBuf;

use fs_kernel_catalogs::Claims;
use fs_kernel_catalogs::{Fetched, SourceTrust, TrustRefusal, Vouched, freshness};
use fs_kernel_registry::Keyed;
use fs_kernel_signing::Digest;
use sha2::{Digest as _, Sha256};
use tough::schema::{RoleType, Root, Signed};

use crate::chain::{Chain, failed, load};
use crate::gather::gather;
use crate::state::{TufRecord, TufState};

/// The key of this object in the registry of trust objects.
const KEY: &str = "tuf";

/// The TUF object. Build it once per set of sources; the root is the one of the source (data of its record).
#[derive(Debug)]
pub struct Tuf {
    root: Option<Vec<u8>>,
    state: Box<dyn TufState>,
    scratch: PathBuf,
}

impl Tuf {
    /// `root`: the bytes of the trusted `root.json` of the source (`None`: every check answers `NoRoot`). `state`:
    /// what is kept per source. `scratch`: a directory under the module's data directory (never `/tmp`) in which
    /// every check makes a fresh empty directory for tough and removes it afterwards.
    #[must_use]
    pub fn new(root: Option<Vec<u8>>, state: Box<dyn TufState>, scratch: PathBuf) -> Self {
        Self {
            root,
            state,
            scratch,
        }
    }
}

impl Keyed for Tuf {
    fn key(&self) -> &str {
        KEY
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// The version a chain role must not fall below.
fn not_below(kept: u64, got: u64) -> Result<(), TrustRefusal> {
    if got < kept {
        Err(TrustRefusal::Rollback { seen: kept, got })
    } else {
        Ok(())
    }
}

/// Keys and threshold of one role, in a fixed order.
fn role_of(root: &Root, role: RoleType) -> Option<(Vec<Vec<u8>>, u64)> {
    let keys = root.roles.get(&role)?;
    let mut ids: Vec<Vec<u8>> = keys.keyids.iter().map(|id| id.to_vec()).collect();
    ids.sort();
    Some((ids, keys.threshold.get()))
}

/// TUF 5.3.11 (fast-forward recovery): after a root step the kept timestamp version no longer counts when the
/// timestamp role changed (keys or threshold), and the kept snapshot version no longer counts when the snapshot or
/// the timestamp role changed. Returns `(timestamp reset, snapshot reset)`.
fn resets(kept_root: &[u8], believed_root: &[u8]) -> Result<(bool, bool), TrustRefusal> {
    let read = |bytes: &[u8]| {
        serde_json::from_slice::<Signed<Root>>(bytes)
            .map(|signed| signed.signed)
            .map_err(|e| failed("a root", &e))
    };
    let (old, new) = (read(kept_root)?, read(believed_root)?);
    let changed = |role| role_of(&old, role) != role_of(&new, role);
    let timestamp = changed(RoleType::Timestamp);
    Ok((timestamp, timestamp || changed(RoleType::Snapshot)))
}

impl SourceTrust for Tuf {
    fn check(&self, fetched: &Fetched<'_>) -> Result<Vouched, TrustRefusal> {
        let given = self.root.as_deref().ok_or(TrustRefusal::NoRoot)?;
        let id = &fetched.source.id;
        let kept = self
            .state
            .get(id)
            .map_err(|e| failed("the kept state", &e))?;
        let start = kept.as_ref().map_or(given, |k| k.root_bytes.as_slice());
        let start_version = serde_json::from_slice::<Signed<Root>>(start)
            .map_err(|e| failed("the trusted root", &e))?
            .signed
            .version
            .get();
        let files = gather(fetched.proofs, start_version)?;
        std::fs::create_dir_all(&self.scratch).map_err(|e| failed("the scratch directory", &e))?;
        let datastore = tempfile::Builder::new()
            .prefix("fs-tuf-")
            .tempdir_in(&self.scratch)
            .map_err(|e| failed("the scratch directory", &e))?;
        let chain = load(
            start,
            files.clone(),
            datastore.path(),
            fetched.name.as_str(),
        )?;
        drop(datastore);
        let root_bytes = if chain.root.get() > start_version {
            files
                .get(&format!("{}.root.json", chain.root))
                .cloned()
                .ok_or_else(|| {
                    TrustRefusal::Failed("the believed root is not in the proofs".to_owned())
                })?
        } else {
            start.to_vec()
        };
        if let Some(kept) = &kept {
            let (timestamp_reset, snapshot_reset) = if chain.root > kept.root {
                resets(&kept.root_bytes, &root_bytes)?
            } else {
                (false, false)
            };
            not_below(kept.root.get(), chain.root.get())?;
            if !timestamp_reset {
                not_below(kept.timestamp.get(), chain.timestamp.get())?;
            }
            if !snapshot_reset {
                not_below(kept.snapshot.get(), chain.snapshot.get())?;
            }
            not_below(kept.targets.get(), chain.targets.get())?;
        }
        let earliest = u64::try_from(chain.earliest_expiry).unwrap_or(0);
        if earliest <= fetched.now {
            return Err(TrustRefusal::Expired);
        }
        let digest = measure(fetched, &chain)?;
        let claims = Claims {
            expires: fetched.claims.expires.map(|own| own.min(earliest)),
            ..fetched.claims
        };
        freshness(claims, &digest, fetched.memory, fetched.now)?;
        let record = TufRecord {
            root_bytes,
            root: chain.root,
            timestamp: chain.timestamp,
            snapshot: chain.snapshot,
            targets: chain.targets,
        };
        self.state
            .put(id, &record)
            .map_err(|e| failed("the state could not be written", &e))?;
        Ok(Vouched::by(self, fetched.claims.serial, digest))
    }
}

/// The file measured, and compared with the signed entry of its name.
fn measure(fetched: &Fetched<'_>, chain: &Chain) -> Result<Digest, TrustRefusal> {
    let sum = Sha256::digest(fetched.file);
    let (length, signed) = chain.target.as_ref().ok_or(TrustRefusal::Invalid)?;
    if *length != fetched.file.len() as u64 || signed.as_slice() != sum.as_slice() {
        return Err(TrustRefusal::Invalid);
    }
    Digest::parse(&hex(&sum)).map_err(|e| failed("the digest", &e.0))
}

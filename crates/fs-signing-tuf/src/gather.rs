//! Pattern: Port client – reads every proof file of one check from [`Proofs`] BEFORE tough starts, into one owned map.
//! Each question has a size limit from a named constant and the number of questions is bounded.
//!
//! The version numbers read here out of the (still unvouched) metadata only choose WHICH names are asked
//! (`7.snapshot.json`); a wrong number can only make a name missing, which tough then refuses.

use std::collections::HashMap;
use std::sync::Arc;

use fs_kernel_catalogs::{FileName, ProofFault, Proofs, TrustRefusal};
use serde_json::Value;

use crate::limits::{
    MAX_ROOT_BYTES, MAX_ROOT_STEPS, MAX_SNAPSHOT_BYTES, MAX_TARGETS_BYTES, MAX_TIMESTAMP_BYTES,
};
use crate::transport::Files;

/// One question: the answer, or why there is none.
fn ask(proofs: &dyn Proofs, name: &str, limit: usize) -> Result<Option<Vec<u8>>, TrustRefusal> {
    let file_name = FileName::parse(name)
        .map_err(|why| TrustRefusal::Failed(format!("{name}: not a usable name ({why:?})")))?;
    match proofs.proof(&file_name, limit) {
        Ok(Some(bytes)) if bytes.len() > limit => Err(TrustRefusal::Failed(format!(
            "{name}: larger than {limit} bytes"
        ))),
        Ok(answer) => Ok(answer),
        Err(ProofFault::TooLarge) => Err(TrustRefusal::Failed(format!(
            "{name}: larger than {limit} bytes"
        ))),
        Err(ProofFault::Failed(line)) => Err(TrustRefusal::Failed(format!("{name}: {line}"))),
        Err(_) => Err(TrustRefusal::Failed(format!("{name}: could not be read"))),
    }
}

/// The version a metadata file lists for `file` in its `meta` (timestamp lists the snapshot, snapshot the targets).
fn listed_version(bytes: &[u8], file: &str) -> Option<u64> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    value
        .get("signed")?
        .get("meta")?
        .get(file)?
        .get("version")?
        .as_u64()
}

/// Asks for the plain name and the versioned one (`snapshot.json`, `7.snapshot.json`); a chain with consistent
/// snapshots uses the second. Returns the file that answered, for the next name.
fn ask_role(
    proofs: &dyn Proofs,
    files: &mut HashMap<String, Vec<u8>>,
    role: &str,
    version: Option<u64>,
    limit: usize,
) -> Result<Option<Vec<u8>>, TrustRefusal> {
    let plain = format!("{role}.json");
    let mut found = None;
    let mut names = vec![plain];
    if let Some(version) = version {
        names.insert(0, format!("{version}.{role}.json"));
    }
    for name in names {
        if let Some(bytes) = ask(proofs, &name, limit)? {
            files.entry(name).or_insert_with(|| bytes.clone());
            found.get_or_insert(bytes);
        }
    }
    Ok(found)
}

/// Every file the chain needs, after the root `base` (the version the check starts from).
///
/// # Errors
/// `Unsigned` when the timestamp, snapshot or targets file is missing; `Failed` when a question fails or an answer is too large.
pub(crate) fn gather(proofs: &dyn Proofs, base: u64) -> Result<Files, TrustRefusal> {
    let mut files = HashMap::new();
    let timestamp =
        ask(proofs, "timestamp.json", MAX_TIMESTAMP_BYTES)?.ok_or(TrustRefusal::Unsigned)?;
    let snapshot_version = listed_version(&timestamp, "snapshot.json");
    files.insert("timestamp.json".to_owned(), timestamp);
    let snapshot = ask_role(
        proofs,
        &mut files,
        "snapshot",
        snapshot_version,
        MAX_SNAPSHOT_BYTES,
    )?
    .ok_or(TrustRefusal::Unsigned)?;
    let targets_version = listed_version(&snapshot, "targets.json");
    ask_role(
        proofs,
        &mut files,
        "targets",
        targets_version,
        MAX_TARGETS_BYTES,
    )?
    .ok_or(TrustRefusal::Unsigned)?;
    // One name more than the steps allowed: if it exists, tough refuses the chain as too long.
    for step in 1..=MAX_ROOT_STEPS + 1 {
        let name = format!("{}.root.json", base.saturating_add(step));
        match ask(proofs, &name, MAX_ROOT_BYTES)? {
            Some(bytes) => {
                files.insert(name, bytes);
            }
            None => break,
        }
    }
    Ok(Arc::new(files))
}

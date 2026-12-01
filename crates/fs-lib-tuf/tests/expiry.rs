use std::fs;
use std::path::{Path, PathBuf};

use fs_lib_tuf::{TufError, read_target};

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/tough-expired-repository")
}

/// The signed chain is valid for its root, but its timestamp is past its expiry date: nothing may be returned.
#[test]
fn an_expired_chain_is_refused() {
    let root = fs::read(data().join("metadata/1.root.json")).unwrap();
    let r = read_target(
        &root,
        &data().join("metadata"),
        &data().join("targets"),
        "file1.txt",
    );
    assert!(
        matches!(r, Err(TufError::Metadata(ref m)) if m.to_lowercase().contains("expired")),
        "{r:?}"
    );
}

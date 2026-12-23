//! The object under test with its place to work in, and the common calls.
#![allow(dead_code)]

use std::sync::Arc;

use fs_kernel_catalogs::{
    Claims, Fetched, FileName, Memory, Source, SourceId, SourceTrust, TrustRefusal, Vouched,
};
use fs_signing_tuf::{MemoryState, StateFault, Tuf, TufRecord, TufState};

/// A state the test can look into after the object took it.
#[derive(Debug, Clone, Default)]
pub struct Shared(pub Arc<MemoryState>);

impl TufState for Shared {
    fn get(&self, source: &SourceId) -> Result<Option<TufRecord>, StateFault> {
        self.0.get(source)
    }
    fn put(&self, source: &SourceId, record: &TufRecord) -> Result<(), StateFault> {
        self.0.put(source, record)
    }
}

/// A state that cannot be read.
#[derive(Debug)]
pub struct Broken;

impl TufState for Broken {
    fn get(&self, _: &SourceId) -> Result<Option<TufRecord>, StateFault> {
        Err(StateFault("the store is gone".to_owned()))
    }
    fn put(&self, _: &SourceId, _: &TufRecord) -> Result<(), StateFault> {
        Err(StateFault("the store is gone".to_owned()))
    }
}

pub struct Rig {
    pub tuf: Tuf,
    pub state: Shared,
    pub scratch: tempfile::TempDir,
    pub source: Source,
    pub name: FileName,
}

pub fn scratch_dir() -> tempfile::TempDir {
    tempfile::tempdir_in(std::env::var("TMPDIR").unwrap_or_else(|_| ".".to_owned()))
        .expect("scratch")
}

impl Rig {
    pub fn new(root: Option<Vec<u8>>) -> Self {
        let state = Shared::default();
        let scratch = scratch_dir();
        let tuf = Tuf::new(root, Box::new(state.clone()), scratch.path().join("tuf"));
        Self::around(tuf, state, scratch)
    }

    pub fn around(tuf: Tuf, state: Shared, scratch: tempfile::TempDir) -> Self {
        let source = Source {
            id: SourceId("one".to_owned()),
            url: "https://example.invalid/".to_owned(),
            enabled: true,
            reference: false,
        };
        Self {
            tuf,
            state,
            scratch,
            source,
            name: FileName::parse("catalog.xml").expect("name"),
        }
    }

    /// A check of `file` at `now` with the claims `serial` and a far expiry.
    pub fn check(
        &self,
        delivery: &dyn fs_kernel_catalogs::Proofs,
        file: &[u8],
        now: u64,
        memory: Memory<'_>,
    ) -> Result<Vouched, TrustRefusal> {
        let claims = Claims {
            serial: 1,
            expires: Some(now + 1_000_000),
        };
        self.tuf.check(
            &Fetched::new(&self.source, &self.name, file, claims, now, memory)
                .with_proofs(delivery),
        )
    }

    pub fn leftovers(&self) -> Vec<String> {
        std::fs::read_dir(self.scratch.path().join("tuf"))
            .map(|dir| {
                dir.map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }
}

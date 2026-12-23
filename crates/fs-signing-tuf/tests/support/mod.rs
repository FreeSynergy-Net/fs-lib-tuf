//! Test equipment: TUF metadata generated AT TEST TIME (own keys, expiry relative to now, no fixed date), and a fake
//! delivery of proofs. Nothing here is a fixture file.
#![allow(dead_code)]

pub mod rig;

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::num::NonZeroU64;
use std::sync::Mutex;

use async_trait::async_trait;
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use aws_lc_rs::signature::Ed25519KeyPair;
use fs_kernel_catalogs::{FileName, ProofFault, Proofs};
use sha2::{Digest, Sha256};
use tough::editor::RepositoryEditor;
use tough::editor::signed::SignedRole;
use tough::key_source::KeySource;
use tough::schema::decoded::{Decoded, Hex};
use tough::schema::{Hashes, KeyHolder, RoleKeys, RoleType, Root, Target};
use tough::sign::Sign;

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// One signing key held in memory.
#[derive(Debug, Clone)]
pub struct MemoryKey(pub Vec<u8>);

impl MemoryKey {
    pub fn generate() -> Self {
        let document =
            Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("key generation");
        Self(document.as_ref().to_vec())
    }
    fn pair(&self) -> Ed25519KeyPair {
        Ed25519KeyPair::from_pkcs8(&self.0).expect("key")
    }
    fn id(&self) -> Decoded<Hex> {
        Sign::tuf_key(&self.pair()).key_id().expect("key id")
    }
}

#[async_trait]
impl KeySource for MemoryKey {
    async fn as_sign(&self) -> Result<Box<dyn Sign>, BoxError> {
        Ok(Box::new(self.pair()))
    }
    async fn write(&self, _: &str, _: &str) -> Result<(), BoxError> {
        Ok(())
    }
}

/// The keys of one repository; `timestamp_next` is what a root rotation switches the timestamp role to.
pub struct Keys {
    pub root: MemoryKey,
    pub timestamp: MemoryKey,
    pub timestamp_next: MemoryKey,
    pub snapshot: MemoryKey,
    pub snapshot_next: MemoryKey,
    pub targets: MemoryKey,
}

impl Keys {
    pub fn new() -> Self {
        Self {
            root: MemoryKey::generate(),
            timestamp: MemoryKey::generate(),
            timestamp_next: MemoryKey::generate(),
            snapshot: MemoryKey::generate(),
            snapshot_next: MemoryKey::generate(),
            targets: MemoryKey::generate(),
        }
    }
}

/// What one generated repository looks like.
#[derive(Clone, Copy)]
pub struct Setup {
    pub root: u64,
    /// The timestamp role is signed by `timestamp_next` (and the root lists it).
    pub rotated: bool,
    /// The snapshot role is signed by `snapshot_next` (and the root lists it).
    pub snapshot_rotated: bool,
    pub timestamp: u64,
    pub snapshot: u64,
    pub targets: u64,
    /// Every role expires this many seconds after `now`.
    pub expires_in: i64,
    pub consistent: bool,
}

impl Setup {
    pub fn first() -> Self {
        Self {
            root: 1,
            rotated: false,
            snapshot_rotated: false,
            timestamp: 1,
            snapshot: 1,
            targets: 1,
            expires_in: 10_000,
            consistent: false,
        }
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

pub fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime")
}

fn at(now: u64, offset: i64) -> jiff::Timestamp {
    jiff::Timestamp::from_second(i64::try_from(now).expect("now") + offset).expect("time")
}

/// The signed root file of `setup`.
pub fn root_file(keys: &Keys, setup: Setup, now: u64) -> Vec<u8> {
    let listed = [
        &keys.root,
        &keys.timestamp,
        &keys.timestamp_next,
        &keys.snapshot,
        &keys.snapshot_next,
        &keys.targets,
    ];
    let key_map = listed
        .iter()
        .map(|k| (k.id(), Sign::tuf_key(&k.pair())))
        .collect();
    let role = |key: &MemoryKey| RoleKeys {
        keyids: vec![key.id()],
        threshold: NonZeroU64::MIN,
        _extra: HashMap::new(),
    };
    let ts_key = if setup.rotated {
        &keys.timestamp_next
    } else {
        &keys.timestamp
    };
    let snapshot_key = if setup.snapshot_rotated {
        &keys.snapshot_next
    } else {
        &keys.snapshot
    };
    let root = Root {
        spec_version: "1.0.0".to_owned(),
        consistent_snapshot: setup.consistent,
        version: NonZeroU64::new(setup.root).expect("version"),
        expires: at(now, setup.expires_in),
        keys: key_map,
        roles: [
            (RoleType::Root, role(&keys.root)),
            (RoleType::Timestamp, role(ts_key)),
            (RoleType::Snapshot, role(snapshot_key)),
            (RoleType::Targets, role(&keys.targets)),
        ]
        .into_iter()
        .collect(),
        _extra: HashMap::new(),
    };
    let sources: Vec<Box<dyn KeySource>> = vec![Box::new(keys.root.clone())];
    let signed = runtime()
        .block_on(SignedRole::new(
            root.clone(),
            &KeyHolder::Root(root),
            &sources,
            &SystemRandom::new() as &(dyn SecureRandom + Sync),
        ))
        .expect("signed root");
    signed.buffer().clone()
}

/// One generated repository: the files by name (without roots) and the catalog file they list.
pub struct Repo {
    pub files: HashMap<String, Vec<u8>>,
    pub catalog: Vec<u8>,
}

/// The chain files (timestamp, snapshot, targets) of `setup`, listing `catalog` under `name`; `root` is the root file of the setup.
pub fn repo(keys: &Keys, setup: Setup, now: u64, name: &str, catalog: &[u8], root: &[u8]) -> Repo {
    let scratch = tempfile::tempdir_in(std::env::var("TMPDIR").unwrap_or_else(|_| ".".to_owned()))
        .expect("scratch");
    let root_path = scratch.path().join("root.json");
    fs::write(&root_path, root).expect("root file");
    let out = scratch.path().join("out");
    let ts_key = if setup.rotated {
        &keys.timestamp_next
    } else {
        &keys.timestamp
    };
    let snapshot_key = if setup.snapshot_rotated {
        &keys.snapshot_next
    } else {
        &keys.snapshot
    };
    let sources: Vec<Box<dyn KeySource>> = vec![
        Box::new(ts_key.clone()),
        Box::new(snapshot_key.clone()),
        Box::new(keys.targets.clone()),
    ];
    let target = Target {
        length: catalog.len() as u64,
        hashes: Hashes {
            sha256: Sha256::digest(catalog).to_vec().into(),
            _extra: HashMap::new(),
        },
        custom: HashMap::new(),
        _extra: HashMap::new(),
    };
    let nz = |v: u64| NonZeroU64::new(v).expect("version");
    runtime().block_on(async {
        let mut editor = RepositoryEditor::new(&root_path).await.expect("editor");
        editor.add_target(name, target).expect("target");
        editor
            .targets_version(nz(setup.targets))
            .expect("v")
            .targets_expires(at(now, setup.expires_in))
            .expect("e");
        editor
            .snapshot_version(nz(setup.snapshot))
            .snapshot_expires(at(now, setup.expires_in));
        editor
            .timestamp_version(nz(setup.timestamp))
            .timestamp_expires(at(now, setup.expires_in));
        editor
            .sign(&sources)
            .await
            .expect("sign")
            .write(&out)
            .await
            .expect("write");
    });
    let mut files = HashMap::new();
    for entry in fs::read_dir(&out).expect("dir") {
        let entry = entry.expect("entry");
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if !file_name.ends_with("root.json") {
            files.insert(file_name, fs::read(entry.path()).expect("read"));
        }
    }
    Repo {
        files,
        catalog: catalog.to_vec(),
    }
}

/// A fake delivery: answers from a map, honours the limit like a real one, counts the questions.
#[derive(Debug, Default)]
pub struct Delivery {
    pub files: BTreeMap<String, Vec<u8>>,
    pub asked: Mutex<Vec<String>>,
}

impl Delivery {
    pub fn with(files: &HashMap<String, Vec<u8>>) -> Self {
        Self {
            files: files.clone().into_iter().collect(),
            asked: Mutex::new(Vec::new()),
        }
    }
    pub fn add(&mut self, name: &str, bytes: Vec<u8>) {
        self.files.insert(name.to_owned(), bytes);
    }
    pub fn remove(&mut self, name: &str) {
        self.files.remove(name);
    }
}

impl Proofs for Delivery {
    fn proof(&self, name: &FileName, limit: usize) -> Result<Option<Vec<u8>>, ProofFault> {
        self.asked
            .lock()
            .expect("lock")
            .push(name.as_str().to_owned());
        match self.files.get(name.as_str()) {
            Some(bytes) if bytes.len() > limit => Err(ProofFault::TooLarge),
            other => Ok(other.cloned()),
        }
    }
}

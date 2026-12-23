//! TUF 5.3.11 fast-forward recovery: kept timestamp and snapshot versions survive a root rotation only for roles whose keys did not change.

mod support;
use support::rig::Rig;
use support::{Delivery, Keys, Setup, now, repo, root_file};

use fs_kernel_catalogs::{Memory, TrustRefusal};
use fs_signing_tuf::TufState;

const CATALOG: &[u8] = b"<catalog serial='1'/>";

/// The delivery of the chain of `setup`, with its root step when the root is above 1.
fn chain(keys: &Keys, setup: Setup, at: u64) -> Delivery {
    let root = root_file(keys, setup, at);
    let built = repo(keys, setup, at, "catalog.xml", CATALOG, &root);
    let mut delivery = Delivery::with(&built.files);
    if setup.root > 1 {
        delivery.add(&format!("{}.root.json", setup.root), root);
    }
    delivery
}

/// A rig that trusts root 1 and has accepted `first`.
fn after(first: Setup) -> (Keys, Rig, u64) {
    let (keys, at) = (Keys::new(), now());
    let rig = Rig::new(Some(root_file(&keys, Setup::first(), at)));
    rig.check(&chain(&keys, first, at), CATALOG, at, Memory::FirstContact)
        .expect("first");
    (keys, rig, at)
}

#[test]
fn a_rotated_timestamp_key_lets_the_version_start_again() {
    let (keys, rig, at) = after(Setup {
        timestamp: 1000,
        ..Setup::first()
    });
    let kept = rig.state.get(&rig.source.id).unwrap().expect("kept");
    assert_eq!(kept.timestamp.get(), 1000);
    let recovery = Setup {
        root: 2,
        rotated: true,
        timestamp: 2,
        ..Setup::first()
    };
    rig.check(
        &chain(&keys, recovery, at),
        CATALOG,
        at,
        Memory::FirstContact,
    )
    .expect("the recovery");
    let kept = rig.state.get(&rig.source.id).unwrap().expect("kept");
    assert_eq!((kept.root.get(), kept.timestamp.get()), (2, 2));
}

#[test]
fn the_same_low_timestamp_without_a_rotation_is_a_rollback() {
    let (keys, rig, at) = after(Setup {
        timestamp: 1000,
        ..Setup::first()
    });
    let plain = Setup {
        timestamp: 2,
        ..Setup::first()
    };
    let r = rig.check(&chain(&keys, plain, at), CATALOG, at, Memory::FirstContact);
    assert_eq!(r, Err(TrustRefusal::Rollback { seen: 1000, got: 2 }));
    // a root step that changes no key does not reset anything either
    let step = Setup {
        root: 2,
        timestamp: 2,
        ..Setup::first()
    };
    let r = rig.check(&chain(&keys, step, at), CATALOG, at, Memory::FirstContact);
    assert_eq!(r, Err(TrustRefusal::Rollback { seen: 1000, got: 2 }));
}

#[test]
fn a_rotated_snapshot_key_resets_only_the_snapshot_version() {
    let (keys, rig, at) = after(Setup {
        timestamp: 5,
        snapshot: 50,
        ..Setup::first()
    });
    // snapshot role rotated, snapshot back to 3, timestamp ahead: accepted
    let ahead = Setup {
        root: 2,
        snapshot_rotated: true,
        timestamp: 6,
        snapshot: 3,
        ..Setup::first()
    };
    rig.check(&chain(&keys, ahead, at), CATALOG, at, Memory::FirstContact)
        .expect("the snapshot recovery");
    let kept = rig.state.get(&rig.source.id).unwrap().expect("kept");
    assert_eq!((kept.timestamp.get(), kept.snapshot.get()), (6, 3));
}

#[test]
fn a_rotated_snapshot_key_does_not_excuse_a_low_timestamp() {
    let (keys, rig, at) = after(Setup {
        timestamp: 5,
        snapshot: 50,
        ..Setup::first()
    });
    let low = Setup {
        root: 2,
        snapshot_rotated: true,
        timestamp: 2,
        snapshot: 3,
        ..Setup::first()
    };
    let r = rig.check(&chain(&keys, low, at), CATALOG, at, Memory::FirstContact);
    assert_eq!(r, Err(TrustRefusal::Rollback { seen: 5, got: 2 }));
}

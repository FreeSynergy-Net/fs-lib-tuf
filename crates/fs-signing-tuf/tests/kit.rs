//! The kit rows for a trust object, run on the TUF object with metadata generated at test time.

mod support;
use support::rig::{Broken, Rig, Shared, scratch_dir};
use support::{Delivery, Keys, Setup, now, repo, root_file};

use fs_kernel_catalogs::{Memory, TrustRefusal};
use fs_kernel_registry::Keyed as _;
use fs_signing_tuf::{Tuf, TufState};

const CATALOG: &[u8] = b"<catalog serial='1'/>";

/// A rig with a generated first repository: the root it trusts and the delivery of its chain.
fn world(setup: Setup) -> (Keys, Rig, Delivery, u64) {
    let (keys, at) = (Keys::new(), now());
    let root = root_file(&keys, setup, at);
    let built = repo(&keys, setup, at, "catalog.xml", CATALOG, &root);
    (keys, Rig::new(Some(root)), Delivery::with(&built.files), at)
}

#[test]
fn a_valid_chain_is_vouched_for() {
    let (_keys, rig, delivery, at) = world(Setup::first());
    let vouched = rig
        .check(&delivery, CATALOG, at, Memory::FirstContact)
        .expect("vouched");
    assert_eq!(vouched.by_key(), "tuf");
    assert_eq!(vouched.seen().serial, 1);
    assert_eq!(rig.tuf.key(), "tuf");
    assert!(
        rig.leftovers().is_empty(),
        "the datastore of tough is removed"
    );
}

#[test]
fn a_chain_with_consistent_snapshots_is_vouched_for() {
    let (_keys, rig, delivery, at) = world(Setup {
        consistent: true,
        timestamp: 3,
        snapshot: 4,
        targets: 5,
        ..Setup::first()
    });
    assert!(delivery.files.contains_key("4.snapshot.json"));
    rig.check(&delivery, CATALOG, at, Memory::FirstContact)
        .expect("vouched");
}

#[test]
fn expired_metadata_is_refused_from_the_second_it_expires() {
    let (_keys, rig, delivery, at) = world(Setup {
        expires_in: 500,
        ..Setup::first()
    });
    rig.check(&delivery, CATALOG, at + 499, Memory::FirstContact)
        .expect("one second before");
    assert_eq!(
        rig.check(&delivery, CATALOG, at + 500, Memory::FirstContact),
        Err(TrustRefusal::Expired)
    );
    assert_eq!(
        rig.check(&delivery, CATALOG, at + 501, Memory::FirstContact),
        Err(TrustRefusal::Expired)
    );
}

#[test]
fn a_chain_that_expires_before_the_claims_wins() {
    let (_keys, rig, delivery, at) = world(Setup {
        expires_in: 500,
        ..Setup::first()
    });
    // the claims say valid for a million seconds; the chain says 500: the chain is the stricter
    assert_eq!(
        rig.check(&delivery, CATALOG, at + 600, Memory::FirstContact),
        Err(TrustRefusal::Expired)
    );
}

#[test]
fn a_timestamp_below_the_kept_one_is_refused() {
    let (keys, rig, delivery, at) = world(Setup {
        timestamp: 5,
        ..Setup::first()
    });
    rig.check(&delivery, CATALOG, at, Memory::FirstContact)
        .expect("first");
    let older = Setup {
        timestamp: 4,
        ..Setup::first()
    };
    let again = repo(
        &keys,
        older,
        at,
        "catalog.xml",
        CATALOG,
        &root_file(&keys, older, at),
    );
    let r = rig.check(
        &Delivery::with(&again.files),
        CATALOG,
        at,
        Memory::FirstContact,
    );
    assert_eq!(r, Err(TrustRefusal::Rollback { seen: 5, got: 4 }));
}

#[test]
fn a_snapshot_below_the_kept_one_is_refused() {
    let (keys, rig, delivery, at) = world(Setup {
        snapshot: 7,
        ..Setup::first()
    });
    rig.check(&delivery, CATALOG, at, Memory::FirstContact)
        .expect("first");
    let older = Setup {
        snapshot: 6,
        ..Setup::first()
    };
    let again = repo(
        &keys,
        older,
        at,
        "catalog.xml",
        CATALOG,
        &root_file(&keys, older, at),
    );
    let r = rig.check(
        &Delivery::with(&again.files),
        CATALOG,
        at,
        Memory::FirstContact,
    );
    assert_eq!(r, Err(TrustRefusal::Rollback { seen: 7, got: 6 }));
}

#[test]
fn a_targets_file_below_the_kept_one_is_refused() {
    let (keys, rig, delivery, at) = world(Setup {
        targets: 3,
        ..Setup::first()
    });
    rig.check(&delivery, CATALOG, at, Memory::FirstContact)
        .expect("first");
    let older = Setup {
        targets: 2,
        ..Setup::first()
    };
    let again = repo(
        &keys,
        older,
        at,
        "catalog.xml",
        CATALOG,
        &root_file(&keys, older, at),
    );
    let r = rig.check(
        &Delivery::with(&again.files),
        CATALOG,
        at,
        Memory::FirstContact,
    );
    assert_eq!(r, Err(TrustRefusal::Rollback { seen: 3, got: 2 }));
}

#[test]
fn a_root_below_the_kept_one_is_refused() {
    use fs_signing_tuf::TufRecord;
    let (keys, rig, delivery, at) = world(Setup::first());
    let root = root_file(&keys, Setup::first(), at);
    let one = std::num::NonZeroU64::MIN;
    let record = TufRecord {
        root_bytes: root,
        root: std::num::NonZeroU64::new(3).unwrap(),
        timestamp: one,
        snapshot: one,
        targets: one,
    };
    rig.state.put(&rig.source.id, &record).expect("put");
    let r = rig.check(&delivery, CATALOG, at, Memory::FirstContact);
    assert_eq!(r, Err(TrustRefusal::Rollback { seen: 3, got: 1 }));
}

#[test]
fn a_changed_catalog_file_is_refused() {
    let (_keys, rig, delivery, at) = world(Setup::first());
    let r = rig.check(
        &delivery,
        b"<catalog serial='2'/>",
        at,
        Memory::FirstContact,
    );
    assert_eq!(r, Err(TrustRefusal::Invalid));
    assert_eq!(
        rig.state.get(&rig.source.id),
        Ok(None),
        "nothing is kept after a refusal"
    );
}

#[test]
fn a_file_the_signed_metadata_does_not_list_is_refused() {
    let (keys, mut rig, _delivery, at) = world(Setup::first());
    let root = root_file(&keys, Setup::first(), at);
    let other = repo(&keys, Setup::first(), at, "other.xml", CATALOG, &root);
    rig.name = fs_kernel_catalogs::FileName::parse("catalog.xml").unwrap();
    assert_eq!(
        rig.check(
            &Delivery::with(&other.files),
            CATALOG,
            at,
            Memory::FirstContact
        ),
        Err(TrustRefusal::Invalid)
    );
}

#[test]
fn an_unreadable_state_refuses_and_is_never_first_contact() {
    let (keys, rig, delivery, at) = world(Setup::first());
    let broken = Tuf::new(
        Some(root_file(&keys, Setup::first(), at)),
        Box::new(Broken),
        rig.scratch.path().join("tuf"),
    );
    let rig = Rig::around(broken, Shared::default(), scratch_dir());
    let r = rig.check(&delivery, CATALOG, at, Memory::FirstContact);
    assert!(
        matches!(r, Err(TrustRefusal::Failed(ref line)) if line.contains("the store is gone")),
        "{r:?}"
    );
}

#[test]
fn an_unreadable_memory_of_the_module_refuses() {
    let (_keys, rig, delivery, at) = world(Setup::first());
    let r = rig.check(&delivery, CATALOG, at, Memory::Unreadable);
    assert!(matches!(r, Err(TrustRefusal::Failed(_))), "{r:?}");
}

#[test]
fn without_a_root_nothing_is_believed() {
    let (_keys, _rig, delivery, at) = world(Setup::first());
    let rig = Rig::new(None);
    assert_eq!(
        rig.check(&delivery, CATALOG, at, Memory::FirstContact),
        Err(TrustRefusal::NoRoot)
    );
}

#[test]
fn a_missing_chain_file_is_unsigned() {
    let (_keys, rig, mut delivery, at) = world(Setup::first());
    delivery.remove("timestamp.json");
    assert_eq!(
        rig.check(&delivery, CATALOG, at, Memory::FirstContact),
        Err(TrustRefusal::Unsigned)
    );
}

//! Root rotation, the bound on root steps, the size limits and the fresh datastore.

mod support;
use support::rig::{Rig, Shared, scratch_dir};
use support::{Delivery, Keys, Setup, now, repo, root_file};

use fs_kernel_catalogs::{Memory, TrustRefusal};
use fs_signing_tuf::limits::{
    MAX_QUESTIONS, MAX_ROOT_STEPS, MAX_TARGETS_BYTES, MAX_TIMESTAMP_BYTES,
};
use fs_signing_tuf::{Tuf, TufState};

const CATALOG: &[u8] = b"<catalog serial='1'/>";

/// The repository after a rotation (root 2, new timestamp key) and its delivery with `2.root.json`.
fn rotated(keys: &Keys, at: u64) -> Delivery {
    let setup = Setup {
        root: 2,
        rotated: true,
        timestamp: 2,
        ..Setup::first()
    };
    let root = root_file(keys, setup, at);
    let built = repo(keys, setup, at, "catalog.xml", CATALOG, &root);
    let mut delivery = Delivery::with(&built.files);
    delivery.add("2.root.json", root);
    delivery
}

fn old_chain(keys: &Keys, at: u64) -> Delivery {
    let setup = Setup::first();
    Delivery::with(
        &repo(
            keys,
            setup,
            at,
            "catalog.xml",
            CATALOG,
            &root_file(keys, setup, at),
        )
        .files,
    )
}

#[test]
fn a_rotated_root_is_accepted_once_and_the_old_root_then_opens_nothing() {
    let (keys, at) = (Keys::new(), now());
    let rig = Rig::new(Some(root_file(&keys, Setup::first(), at)));
    rig.check(&old_chain(&keys, at), CATALOG, at, Memory::FirstContact)
        .expect("the old chain before the rotation");
    rig.check(&rotated(&keys, at), CATALOG, at, Memory::FirstContact)
        .expect("the rotation");
    let kept = rig.state.get(&rig.source.id).unwrap().expect("kept");
    assert_eq!(kept.root.get(), 2);
    // the source now withholds 2.root.json and offers the old chain, signed by the old timestamp key
    let r = rig.check(&old_chain(&keys, at), CATALOG, at, Memory::FirstContact);
    assert!(
        matches!(
            r,
            Err(TrustRefusal::Failed(_) | TrustRefusal::Rollback { .. })
        ),
        "{r:?}"
    );
    // the same with a freshly built object over the same state and the OLD root as its given root
    let again = Tuf::new(
        Some(root_file(&keys, Setup::first(), at)),
        Box::new(rig.state.clone()),
        rig.scratch.path().join("tuf"),
    );
    let rig = Rig::around(again, rig.state.clone(), scratch_dir());
    let r = rig.check(&old_chain(&keys, at), CATALOG, at, Memory::FirstContact);
    assert!(r.is_err(), "{r:?}");
}

#[test]
fn a_source_that_withholds_the_new_root_does_not_reopen_the_old_one() {
    let (keys, at) = (Keys::new(), now());
    let rig = Rig::new(Some(root_file(&keys, Setup::first(), at)));
    rig.check(&rotated(&keys, at), CATALOG, at, Memory::FirstContact)
        .expect("the rotation");
    let mut withheld = rotated(&keys, at);
    withheld.remove("2.root.json");
    // the chain is the new one (signed by the new timestamp key), the root step is missing: still accepted from the KEPT root
    rig.check(&withheld, CATALOG, at, Memory::FirstContact)
        .expect("the kept root carries the chain");
    assert_eq!(
        rig.state
            .get(&rig.source.id)
            .unwrap()
            .expect("kept")
            .root
            .get(),
        2
    );
}

/// A chain of `steps` root steps (all with the same keys) from root 1.
fn long(keys: &Keys, at: u64, steps: u64) -> (Vec<u8>, Delivery) {
    let last = Setup {
        root: 1 + steps,
        ..Setup::first()
    };
    let root = root_file(keys, last, at);
    let built = repo(keys, last, at, "catalog.xml", CATALOG, &root);
    let mut delivery = Delivery::with(&built.files);
    for n in 2..=1 + steps {
        delivery.add(
            &format!("{n}.root.json"),
            root_file(
                keys,
                Setup {
                    root: n,
                    ..Setup::first()
                },
                at,
            ),
        );
    }
    (root_file(keys, Setup::first(), at), delivery)
}

#[test]
fn as_many_root_steps_as_the_limit_are_followed() {
    let (keys, at) = (Keys::new(), now());
    let (first, delivery) = long(&keys, at, MAX_ROOT_STEPS);
    let rig = Rig::new(Some(first));
    rig.check(&delivery, CATALOG, at, Memory::FirstContact)
        .expect("at the limit");
    assert_eq!(
        rig.state
            .get(&rig.source.id)
            .unwrap()
            .expect("kept")
            .root
            .get(),
        1 + MAX_ROOT_STEPS
    );
    assert!(
        delivery.asked.lock().unwrap().len() <= MAX_QUESTIONS,
        "the questions stay inside their bound"
    );
}

#[test]
fn one_root_step_more_than_the_limit_is_refused() {
    let (keys, at) = (Keys::new(), now());
    let (first, delivery) = long(&keys, at, MAX_ROOT_STEPS + 1);
    let rig = Rig::new(Some(first));
    let r = rig.check(&delivery, CATALOG, at, Memory::FirstContact);
    assert!(
        matches!(r, Err(TrustRefusal::Failed(ref line)) if line.contains("xceeded")),
        "{r:?}"
    );
    assert!(delivery.asked.lock().unwrap().len() <= MAX_QUESTIONS);
    assert_eq!(
        rig.state.get(&rig.source.id),
        Ok(None),
        "nothing is kept after a refusal"
    );
}

#[test]
fn an_oversize_targets_file_is_refused() {
    let (keys, at) = (Keys::new(), now());
    let mut delivery = old_chain(&keys, at);
    delivery.add("targets.json", vec![b' '; MAX_TARGETS_BYTES + 1]);
    let rig = Rig::new(Some(root_file(&keys, Setup::first(), at)));
    let r = rig.check(&delivery, CATALOG, at, Memory::FirstContact);
    assert!(
        matches!(r, Err(TrustRefusal::Failed(ref line)) if line.contains("targets.json")),
        "{r:?}"
    );
}

#[test]
fn an_oversize_timestamp_is_refused_also_when_the_delivery_ignores_the_limit() {
    struct Careless(Delivery);
    impl std::fmt::Debug for Careless {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("Careless")
        }
    }
    impl fs_kernel_catalogs::Proofs for Careless {
        fn proof(
            &self,
            name: &fs_kernel_catalogs::FileName,
            _: usize,
        ) -> Result<Option<Vec<u8>>, fs_kernel_catalogs::ProofFault> {
            Ok(self.0.files.get(name.as_str()).cloned())
        }
    }
    let (keys, at) = (Keys::new(), now());
    let mut delivery = old_chain(&keys, at);
    delivery.add("timestamp.json", vec![b' '; MAX_TIMESTAMP_BYTES + 1]);
    let rig = Rig::new(Some(root_file(&keys, Setup::first(), at)));
    let r = rig.check(&Careless(delivery), CATALOG, at, Memory::FirstContact);
    assert!(matches!(r, Err(TrustRefusal::Failed(_))), "{r:?}");
}

#[test]
fn a_store_directory_left_over_from_before_is_not_used() {
    let (keys, at) = (Keys::new(), now());
    let state = Shared::default();
    let scratch = scratch_dir();
    let place = scratch.path().join("tuf");
    // a leftover datastore of an earlier run with a HIGH timestamp, as tough would have written it
    std::fs::create_dir_all(place.join("fs-tuf-old")).unwrap();
    let high = Setup {
        timestamp: 9,
        ..Setup::first()
    };
    let built = repo(
        &keys,
        high,
        at,
        "catalog.xml",
        CATALOG,
        &root_file(&keys, high, at),
    );
    std::fs::write(
        place.join("fs-tuf-old").join("timestamp.json"),
        &built.files["timestamp.json"],
    )
    .unwrap();
    let tuf = Tuf::new(
        Some(root_file(&keys, Setup::first(), at)),
        Box::new(state.clone()),
        place.clone(),
    );
    let rig = Rig::around(tuf, state, scratch);
    // a LOWER timestamp is accepted: tough has no memory of its own, only the TufState is the truth
    rig.check(&old_chain(&keys, at), CATALOG, at, Memory::FirstContact)
        .expect("vouched");
    assert_eq!(
        rig.leftovers(),
        vec!["fs-tuf-old".to_owned()],
        "only the planted directory is there; the fresh one is gone"
    );
}

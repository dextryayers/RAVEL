#![allow(missing_docs)]

use release_engineering::{
    ReleaseError, SupportBundleLimits, SupportBundleManifest, SupportRecord,
};

fn record(path: &str, content: &str, sensitive: bool) -> SupportRecord {
    SupportRecord {
        path: path.into(),
        content: content.into(),
        sensitive,
    }
}

#[test]
fn support_bundle_redacts_secrets_and_discloses_truncation() {
    let bundle = SupportBundleManifest::from_records(
        vec![
            record("logs/app.log", "token=SECRET_VALUE", false),
            record("diagnostics.json", "large payload", false),
            record("private.env", "PRIVATE", true),
        ],
        &["SECRET_VALUE".into()],
        SupportBundleLimits {
            max_entries: 2,
            max_bytes: 24,
        },
        1_700_000_000,
    )
    .expect("bundle");

    assert_eq!(bundle.entries.len(), 2);
    assert!(bundle.truncated);
    assert!(bundle.disclosure.contains("truncated"));
    assert!(bundle
        .entries
        .iter()
        .all(|entry| !entry.content.contains("SECRET_VALUE")));
    assert!(bundle.verify().is_ok());
}

#[test]
fn seeded_secret_drill_no_secret_survives_anywhere() {
    // PHASE-20.01 drill: seed secrets in every field class and require the
    // serialized bundle to contain none of them.
    let tokens = vec!["SECRET_VALUE".to_string(), "hunter2".to_string()];
    let seeded = SupportBundleManifest::from_records(
        vec![
            record("logs/app.log", "token=SECRET_VALUE password=hunter2", false),
            record("notes.txt", "the hunter2 strikes back", false),
            record("private.env", "SECRET_VALUE", true),
        ],
        &tokens,
        SupportBundleLimits::default(),
        1_700_000_000,
    )
    .expect("bundle");
    let serialized = format!("{seeded:?}");
    assert!(!serialized.contains("SECRET_VALUE"), "{serialized}");
    assert!(!serialized.contains("hunter2"), "{serialized}");
    assert!(seeded.verify().is_ok());

    // A secret planted in the path label itself must fail closed.
    let path_seeded = SupportBundleManifest::from_records(
        vec![record("logs/SECRET_VALUE.log", "clean", false)],
        &tokens,
        SupportBundleLimits::default(),
        1_700_000_000,
    );
    assert!(matches!(path_seeded, Err(ReleaseError::UnsafeSupportPath)));
}

#[test]
fn support_bundle_digest_is_deterministic_and_tamper_is_rejected() {
    let first = SupportBundleManifest::from_records(
        vec![record("b.log", "B", false), record("a.log", "A", false)],
        &[],
        SupportBundleLimits::default(),
        1_700_000_000,
    )
    .expect("bundle");
    let second = SupportBundleManifest::from_records(
        vec![record("a.log", "A", false), record("b.log", "B", false)],
        &[],
        SupportBundleLimits::default(),
        1_700_000_000,
    )
    .expect("bundle");
    assert_eq!(first.digest, second.digest);

    let mut tampered = first;
    tampered.entries[0].content = "changed".into();
    assert!(matches!(tampered.verify(), Err(ReleaseError::SupportIntegrity)));
}

#[test]
fn unsafe_support_paths_are_rejected_before_manifest_creation() {
    let result = SupportBundleManifest::from_records(
        vec![record("../outside.log", "x", false)],
        &[],
        SupportBundleLimits::default(),
        1_700_000_000,
    );
    assert!(matches!(result, Err(ReleaseError::UnsafeSupportPath)));
}

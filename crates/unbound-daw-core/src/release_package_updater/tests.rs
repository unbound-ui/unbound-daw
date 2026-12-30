use std::collections::BTreeMap;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::release_package_updater::delta_patch::build_delta_patch_plan;
use crate::release_package_updater::ed25519_verify::{
    decode_signature_hex, sha512, verify_ed25519_signature, verify_manifest_signature,
};
use crate::release_package_updater::error::UpdaterError;
use crate::release_package_updater::manifest::{
    FileDigestEntry, MAX_ROLLBACK_SLOTS, PlatformTarget, RELEASE_PACKAGE_SCHEMA_KEY,
    ReleaseBundleManifest, ReleaseChannel, TrustedKeyRing, is_valid_sha256_hex,
    validate_manifest_structure, validate_relative_path,
};
use crate::release_package_updater::persistence::{
    decode_updater_snapshot_json, encode_updater_snapshot_json, load_release_package_updater,
    remove_release_package_updater, save_release_package_updater,
};
use crate::release_package_updater::state_machine::{
    UpdateState, UpdaterEvent, UpdaterStateSnapshot, advance_update_state,
};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn decode_hex_vec(hex: &str) -> Vec<u8> {
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let s = std::str::from_utf8(pair).unwrap();
        out.push(u8::from_str_radix(s, 16).unwrap());
    }
    out
}

fn decode_hex_32(hex: &str) -> [u8; 32] {
    let v = decode_hex_vec(hex);
    let mut out = [0_u8; 32];
    out.copy_from_slice(&v);
    out
}

fn decode_hex_64(hex: &str) -> [u8; 64] {
    let v = decode_hex_vec(hex);
    let mut out = [0_u8; 64];
    out.copy_from_slice(&v);
    out
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn make_digest_hex(seed: u8) -> String {
    let mut s = String::with_capacity(64);
    for i in 0..32_u8 {
        s.push_str(&format!("{:02x}", seed.wrapping_add(i)));
    }
    s
}

fn make_manifest(
    version: &str,
    target: PlatformTarget,
    file_count: usize,
    modified_indices: &[usize],
) -> ReleaseBundleManifest {
    let mut files = BTreeMap::new();
    for i in 0..file_count {
        let path = format!("bin/module_{i:03}.dll");
        let is_mod = modified_indices.contains(&i);
        let seed = if is_mod {
            (i as u8).wrapping_add(100)
        } else {
            i as u8
        };
        files.insert(
            path.clone(),
            FileDigestEntry {
                relative_path: path,
                size_bytes: 1024 * 1024,
                sha256_hex: make_digest_hex(seed),
            },
        );
    }
    ReleaseBundleManifest {
        version: version.to_owned(),
        channel: ReleaseChannel::Stable,
        target,
        published_epoch_secs: 1_750_000_000,
        min_compatible_version: "1.0.0".to_owned(),
        files,
        key_id: "release-key-2026".to_owned(),
        signature_hex: "00".repeat(64),
        changelog_zh_cn: vec!["修复稳定性问题".to_owned()],
    }
}

#[test]
fn sha512_empty_matches_fips_vector() {
    let digest = sha512(b"");
    assert_eq!(
        encode_hex(&digest),
        "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"
    );
}

#[test]
fn ed25519_rfc8032_vector_1_empty_message_passes() {
    let pk = decode_hex_32("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
    let sig = decode_hex_64(
        "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155\
         5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
    );
    assert!(verify_ed25519_signature(&pk, b"", &sig));
}

#[test]
fn ed25519_rfc8032_vector_2_one_byte_passes() {
    let pk = decode_hex_32("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c");
    let sig = decode_hex_64(
        "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da\
         085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
    );
    assert!(verify_ed25519_signature(&pk, &[0x72], &sig));
}

#[test]
fn ed25519_rfc8032_vector_3_two_bytes_passes() {
    let pk = decode_hex_32("fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025");
    let sig = decode_hex_64(
        "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac\
         18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
    );
    assert!(verify_ed25519_signature(&pk, &[0xaf, 0x82], &sig));
}

#[test]
fn ed25519_single_bit_tamper_in_signature_fails() {
    let pk = decode_hex_32("fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025");
    let mut sig = decode_hex_64(
        "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac\
         18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
    );
    sig[0] ^= 0x01;
    assert!(!verify_ed25519_signature(&pk, &[0xaf, 0x82], &sig));
}

#[test]
fn ed25519_single_bit_tamper_in_message_fails() {
    let pk = decode_hex_32("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c");
    let sig = decode_hex_64(
        "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da\
         085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
    );
    assert!(!verify_ed25519_signature(&pk, &[0x73], &sig));
}

#[test]
fn ed25519_non_canonical_scalar_rejected() {
    let pk = decode_hex_32("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
    let mut sig = decode_hex_64(
        "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155\
         5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
    );
    sig[63] = 0x20;
    assert!(!verify_ed25519_signature(&pk, b"", &sig));
}

#[test]
fn verify_manifest_rejects_unknown_key_id() {
    let manifest = make_manifest("1.1.0", PlatformTarget::LinuxX86_64, 2, &[]);
    let ring = TrustedKeyRing::new();
    let err = verify_manifest_signature(&manifest, &ring, 1_750_000_010).unwrap_err();
    assert!(matches!(err, UpdaterError::UnknownKeyId { .. }));
}

#[test]
fn verify_manifest_rejects_revoked_key_id() {
    let manifest = make_manifest("1.1.0", PlatformTarget::LinuxX86_64, 2, &[]);
    let mut ring = TrustedKeyRing::new();
    let pk = decode_hex_32("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
    ring.insert_active_key("release-key-2026", pk);
    ring.revoke_key("release-key-2026");
    let err = verify_manifest_signature(&manifest, &ring, 1_750_000_010).unwrap_err();
    assert!(matches!(err, UpdaterError::RevokedKeyId { .. }));
}

#[test]
fn verify_manifest_rejects_path_traversal() {
    let mut manifest = make_manifest("1.1.0", PlatformTarget::LinuxX86_64, 1, &[]);
    manifest.files.insert(
        "../evil.dll".to_owned(),
        FileDigestEntry {
            relative_path: "../evil.dll".to_owned(),
            size_bytes: 128,
            sha256_hex: make_digest_hex(7),
        },
    );
    let mut ring = TrustedKeyRing::new();
    ring.insert_active_key("release-key-2026", [1_u8; 32]);
    let err = verify_manifest_signature(&manifest, &ring, 1_750_000_010).unwrap_err();
    assert!(matches!(err, UpdaterError::InvalidRelativePath { .. }));
}

#[test]
fn verify_manifest_rejects_future_timestamp() {
    let manifest = make_manifest("1.1.0", PlatformTarget::LinuxX86_64, 2, &[]);
    let mut ring = TrustedKeyRing::new();
    let pk = decode_hex_32("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
    ring.insert_active_key("release-key-2026", pk);
    let err = verify_manifest_signature(&manifest, &ring, 1_749_999_999).unwrap_err();
    assert!(matches!(err, UpdaterError::ManifestFromFuture { .. }));
}

#[test]
fn verify_manifest_rejects_bad_signature_hex() {
    let mut manifest = make_manifest("1.1.0", PlatformTarget::LinuxX86_64, 2, &[]);
    manifest.signature_hex = "abcd".to_owned();
    let mut ring = TrustedKeyRing::new();
    let pk = decode_hex_32("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
    ring.insert_active_key("release-key-2026", pk);
    let err = verify_manifest_signature(&manifest, &ring, 1_750_000_010).unwrap_err();
    assert!(matches!(err, UpdaterError::InvalidSignatureFormat { .. }));
    assert!(decode_signature_hex("zz").is_err());
}

#[test]
fn verify_manifest_rejects_forged_signature() {
    let manifest = make_manifest("1.1.0", PlatformTarget::LinuxX86_64, 2, &[]);
    let mut ring = TrustedKeyRing::new();
    let pk = decode_hex_32("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
    ring.insert_active_key("release-key-2026", pk);
    let err = verify_manifest_signature(&manifest, &ring, 1_750_000_010).unwrap_err();
    assert!(matches!(err, UpdaterError::SignatureVerificationFailed));
}

#[test]
fn relative_path_validation_rules() {
    assert!(validate_relative_path("bin/unbound-daw").is_ok());
    assert!(validate_relative_path("").is_err());
    assert!(validate_relative_path("/etc/passwd").is_err());
    assert!(validate_relative_path("a\\b.dll").is_err());
    assert!(validate_relative_path("C:file.dll").is_err());
    assert!(validate_relative_path("bin/../secret").is_err());
    assert!(validate_relative_path("bin/./file").is_err());
    assert!(validate_relative_path("bin//file").is_err());
}

#[test]
fn sha256_hex_validation_rules() {
    assert!(is_valid_sha256_hex(&make_digest_hex(1)));
    assert!(!is_valid_sha256_hex("deadbeef"));
    assert!(!is_valid_sha256_hex(&"g".repeat(64)));
}

#[test]
fn manifest_structure_rejects_mismatched_key_and_path() {
    let mut manifest = make_manifest("1.1.0", PlatformTarget::WindowsX86_64, 1, &[]);
    manifest.files.insert(
        "bin/key_a.dll".to_owned(),
        FileDigestEntry {
            relative_path: "bin/key_b.dll".to_owned(),
            size_bytes: 100,
            sha256_hex: make_digest_hex(9),
        },
    );
    assert!(matches!(
        validate_manifest_structure(&manifest),
        Err(UpdaterError::InvalidManifest { .. })
    ));
}

#[test]
fn delta_patch_plan_is_deterministic_over_50_runs() {
    let current = make_manifest("1.0.0", PlatformTarget::LinuxX86_64, 200, &[]);
    let target = make_manifest(
        "1.1.0",
        PlatformTarget::LinuxX86_64,
        200,
        &[3, 17, 55, 102, 199],
    );
    let baseline = build_delta_patch_plan(&current, &target).unwrap();
    assert_eq!(baseline.ops.len(), 5);
    for _ in 0..50 {
        let next = build_delta_patch_plan(&current, &target).unwrap();
        assert_eq!(next, baseline);
    }
}

#[test]
fn delta_patch_saves_at_least_90_percent_on_5_of_200_files() {
    let current = make_manifest("1.0.0", PlatformTarget::MacOsArm64, 200, &[]);
    let target = make_manifest(
        "1.1.0",
        PlatformTarget::MacOsArm64,
        200,
        &[0, 40, 80, 120, 160],
    );
    let plan = build_delta_patch_plan(&current, &target).unwrap();
    assert!(plan.total_download_bytes < plan.full_package_bytes / 10);
    assert!(plan.saving_percent() >= 90);
}

#[test]
fn delta_patch_rejects_platform_mismatch() {
    let current = make_manifest("1.0.0", PlatformTarget::LinuxX86_64, 10, &[]);
    let target = make_manifest("1.1.0", PlatformTarget::WindowsX86_64, 10, &[]);
    let err = build_delta_patch_plan(&current, &target).unwrap_err();
    assert!(matches!(err, UpdaterError::PlatformMismatch { .. }));
}

#[test]
fn delta_patch_handles_added_file_with_empty_base_hash() {
    let current = make_manifest("1.0.0", PlatformTarget::LinuxX86_64, 2, &[]);
    let target = make_manifest("1.1.0", PlatformTarget::LinuxX86_64, 3, &[]);
    let plan = build_delta_patch_plan(&current, &target).unwrap();
    assert_eq!(plan.ops.len(), 1);
    assert_eq!(plan.ops[0].relative_path, "bin/module_002.dll");
    assert!(plan.ops[0].base_sha256_hex.is_empty());
    assert_eq!(plan.ops[0].patch_bytes, 1024 * 1024);
}

#[test]
fn state_machine_full_commit_lifecycle() {
    let mut snap = UpdaterStateSnapshot::new("1.0.0", ReleaseChannel::Stable);
    assert_eq!(
        advance_update_state(&mut snap, UpdaterEvent::StartCheck).unwrap(),
        UpdateState::Checking
    );
    assert_eq!(
        advance_update_state(
            &mut snap,
            UpdaterEvent::UpdateAvailable {
                target_version: "1.1.0".to_owned(),
                planned_download_bytes: 4096,
            }
        )
        .unwrap(),
        UpdateState::DownloadingDelta
    );
    assert_eq!(
        advance_update_state(&mut snap, UpdaterEvent::DownloadComplete).unwrap(),
        UpdateState::VerifyingSignature
    );
    assert_eq!(
        advance_update_state(&mut snap, UpdaterEvent::SignatureVerified).unwrap(),
        UpdateState::StagingApply
    );
    assert_eq!(
        advance_update_state(&mut snap, UpdaterEvent::StagingComplete).unwrap(),
        UpdateState::ReadyToRestart
    );
    assert_eq!(
        advance_update_state(
            &mut snap,
            UpdaterEvent::CommitApplied {
                previous_manifest_sha256: make_digest_hex(1),
                committed_epoch_secs: 1_750_000_100,
            }
        )
        .unwrap(),
        UpdateState::Committed
    );
    assert_eq!(snap.current_version, "1.1.0");
    assert_eq!(snap.rollback_slots.len(), 1);
    assert_eq!(snap.rollback_slots[0].version, "1.0.0");
    assert_eq!(
        advance_update_state(&mut snap, UpdaterEvent::ResetToIdle).unwrap(),
        UpdateState::Idle
    );
}

#[test]
fn state_machine_failure_at_each_active_step_triggers_rollback() {
    let stages: Vec<Vec<UpdaterEvent>> = vec![
        vec![UpdaterEvent::StartCheck],
        vec![
            UpdaterEvent::StartCheck,
            UpdaterEvent::UpdateAvailable {
                target_version: "1.2.0".to_owned(),
                planned_download_bytes: 100,
            },
        ],
        vec![
            UpdaterEvent::StartCheck,
            UpdaterEvent::UpdateAvailable {
                target_version: "1.2.0".to_owned(),
                planned_download_bytes: 100,
            },
            UpdaterEvent::DownloadComplete,
        ],
        vec![
            UpdaterEvent::StartCheck,
            UpdaterEvent::UpdateAvailable {
                target_version: "1.2.0".to_owned(),
                planned_download_bytes: 100,
            },
            UpdaterEvent::DownloadComplete,
            UpdaterEvent::SignatureVerified,
        ],
        vec![
            UpdaterEvent::StartCheck,
            UpdaterEvent::UpdateAvailable {
                target_version: "1.2.0".to_owned(),
                planned_download_bytes: 100,
            },
            UpdaterEvent::DownloadComplete,
            UpdaterEvent::SignatureVerified,
            UpdaterEvent::StagingComplete,
        ],
    ];
    for steps in stages {
        let mut snap = UpdaterStateSnapshot::new("1.0.0", ReleaseChannel::Preview);
        for ev in steps {
            advance_update_state(&mut snap, ev).unwrap();
        }
        let next = advance_update_state(
            &mut snap,
            UpdaterEvent::StepFailed {
                reason: "模拟校验失败".to_owned(),
            },
        )
        .unwrap();
        assert_eq!(next, UpdateState::RolledBack);
        assert_eq!(snap.current_version, "1.0.0");
        assert!(snap.last_error.is_some());
    }
}

#[test]
fn state_machine_caps_rollback_slots_at_max() {
    let mut snap = UpdaterStateSnapshot::new("1.0.0", ReleaseChannel::LongTermSupport);
    for idx in 1..=6_u8 {
        let next_ver = format!("1.{idx}.0");
        advance_update_state(&mut snap, UpdaterEvent::StartCheck).unwrap();
        advance_update_state(
            &mut snap,
            UpdaterEvent::UpdateAvailable {
                target_version: next_ver,
                planned_download_bytes: 512,
            },
        )
        .unwrap();
        advance_update_state(&mut snap, UpdaterEvent::DownloadComplete).unwrap();
        advance_update_state(&mut snap, UpdaterEvent::SignatureVerified).unwrap();
        advance_update_state(&mut snap, UpdaterEvent::StagingComplete).unwrap();
        advance_update_state(
            &mut snap,
            UpdaterEvent::CommitApplied {
                previous_manifest_sha256: make_digest_hex(idx),
                committed_epoch_secs: 1_750_000_000 + u64::from(idx),
            },
        )
        .unwrap();
        advance_update_state(&mut snap, UpdaterEvent::ResetToIdle).unwrap();
    }
    assert_eq!(snap.rollback_slots.len(), MAX_ROLLBACK_SLOTS);
    assert_eq!(snap.rollback_slots[0].version, "1.3.0");
    assert_eq!(snap.rollback_slots[2].version, "1.5.0");
    assert_eq!(snap.current_version, "1.6.0");
}

#[test]
fn state_machine_rejects_invalid_transition() {
    let mut snap = UpdaterStateSnapshot::new("1.0.0", ReleaseChannel::Stable);
    let err = advance_update_state(&mut snap, UpdaterEvent::SignatureVerified).unwrap_err();
    assert!(matches!(err, UpdaterError::InvalidStateTransition { .. }));
    assert_eq!(snap.state, UpdateState::Idle);
}

#[test]
fn persistence_roundtrip_is_idempotent_and_detects_tampering() {
    let bpm = BpmMilli::new(120_000).unwrap();
    let ts = TimeSignature::new(4, BeatUnit::Quarter).unwrap();
    let name = NonEmptyString::new("发布包测试工程").unwrap();
    let mut project = Project::new(name, Timebase::new(bpm, ts));
    let mut snap = UpdaterStateSnapshot::new("2.0.0", ReleaseChannel::Stable);
    snap.pending_version = Some("2.1.0".to_owned());
    snap.planned_download_bytes = 2048;

    assert!(load_release_package_updater(&project).unwrap().is_none());
    save_release_package_updater(&mut project, &snap).unwrap();
    assert!(
        project
            .extra_fields
            .contains_key(RELEASE_PACKAGE_SCHEMA_KEY)
    );
    let loaded = load_release_package_updater(&project).unwrap().unwrap();
    assert_eq!(loaded, snap);

    let encoded = encode_updater_snapshot_json(&snap).unwrap();
    let decoded = decode_updater_snapshot_json(&encoded).unwrap();
    assert_eq!(decoded, snap);

    let tampered = encoded.replace("2.1.0", "9.9.9");
    assert!(matches!(
        decode_updater_snapshot_json(&tampered),
        Err(UpdaterError::PersistenceIntegrityMismatch)
    ));

    assert!(remove_release_package_updater(&mut project));
    assert!(load_release_package_updater(&project).unwrap().is_none());
}

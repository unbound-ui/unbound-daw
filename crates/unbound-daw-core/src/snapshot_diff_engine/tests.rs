use std::collections::BTreeMap;

use super::merkle_tree::{ALL_DOMAINS, domain_from_tag, domain_tag};
use super::persistence::{
    decode_manifest, decode_manifest_hex, decode_patch_bundle, encode_manifest,
    encode_manifest_hex, encode_patch_bundle,
};
use super::sha256::{Sha256Hasher, hex_decode, hex_encode, sha256};
use super::{
    SNAPSHOT_DIFF_EXT_KEY, SNAPSHOT_DIFF_SCHEMA_V1, SemanticChangeKind, SnapshotDiffEngine,
    SnapshotDiffError, SnapshotLeafEntry, SnapshotNodeDomain, ThreeWayConflictKind,
};

fn make_leaf(key: &str, domain: SnapshotNodeDomain, payload: &[u8]) -> SnapshotLeafEntry {
    SnapshotLeafEntry {
        entity_key: key.to_string(),
        domain,
        canonical_payload: payload.to_vec(),
        content_sha256: sha256(payload),
    }
}

fn sample_full_domain_leaves() -> Vec<SnapshotLeafEntry> {
    vec![
        make_leaf(
            "transport:main",
            SnapshotNodeDomain::GlobalTransport,
            b"bpm=120",
        ),
        make_leaf("track:01", SnapshotNodeDomain::TrackMetadata, b"name=vocal"),
        make_leaf("clip:01", SnapshotNodeDomain::AudioClip, b"file=take1.wav"),
        make_leaf(
            "midi:01",
            SnapshotNodeDomain::MidiSequence,
            b"notes=60,64,67",
        ),
        make_leaf(
            "midi:02",
            SnapshotNodeDomain::MidiSequence,
            b"notes=62,65,69",
        ),
        make_leaf("auto:01", SnapshotNodeDomain::AutomationLane, b"gain=0.0"),
        make_leaf("insert:01", SnapshotNodeDomain::MixerInsert, b"eq=flat"),
        make_leaf("route:01", SnapshotNodeDomain::RoutingGraph, b"out=master"),
    ]
}

#[test]
fn constants_match_rfc() {
    assert_eq!(SNAPSHOT_DIFF_EXT_KEY, "snapshot_diff_engine_v1");
    assert_eq!(SNAPSHOT_DIFF_SCHEMA_V1, 1);
    assert_eq!(ALL_DOMAINS.len(), 7);
}

#[test]
fn sha256_nist_empty_vector() {
    let digest = sha256(b"");
    assert_eq!(
        hex_encode(&digest),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn sha256_nist_abc_vector() {
    let digest = sha256(b"abc");
    assert_eq!(
        hex_encode(&digest),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn sha256_streaming_multi_block_matches_oneshot() {
    let mut data = Vec::new();
    for i in 0..500u32 {
        data.push((i % 251) as u8);
    }
    let oneshot = sha256(&data);
    let mut hasher = Sha256Hasher::default();
    for chunk in data.chunks(17) {
        hasher.update(chunk);
    }
    assert_eq!(hasher.finalize(), oneshot);
}

#[test]
fn hex_roundtrip_and_errors() {
    let raw = [0x00u8, 0x0f, 0xa5, 0xff];
    let encoded = hex_encode(&raw);
    assert_eq!(encoded, "000fa5ff");
    assert_eq!(hex_decode(&encoded).expect("valid hex"), raw);
    assert!(matches!(
        hex_decode("abc"),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));
    assert!(matches!(
        hex_decode("zz"),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));
}

#[test]
fn domain_tag_roundtrip_and_invalid_tag() {
    for domain in ALL_DOMAINS {
        let tag = domain_tag(domain);
        assert_eq!(domain_from_tag(tag).expect("valid domain"), domain);
    }
    assert!(matches!(
        domain_from_tag(99),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));
}

#[test]
fn merkle_root_is_order_independent_for_200_leaves() {
    let mut leaves = Vec::with_capacity(200);
    for i in 0..200usize {
        let domain = ALL_DOMAINS[i % ALL_DOMAINS.len()];
        let key = format!("entity:{i:04}");
        let payload = format!("payload-{i}-domain-{}", domain_tag(domain));
        leaves.push(make_leaf(&key, domain, payload.as_bytes()));
    }

    let (m_forward, _) = SnapshotDiffEngine::build_manifest(
        "s1",
        vec!["p2".to_string(), "p1".to_string(), "p1".to_string()],
        "alice",
        1000,
        "正序",
        &leaves,
    )
    .expect("forward build");

    let mut reversed = leaves.clone();
    reversed.reverse();
    let (m_reverse, _) = SnapshotDiffEngine::build_manifest(
        "s1",
        vec!["p1".to_string(), "p2".to_string()],
        "alice",
        1000,
        "逆序",
        &reversed,
    )
    .expect("reverse build");

    let mut shuffled = leaves;
    let mut seed: u64 = 0x9e3779b97f4a7c15;
    for i in (1..shuffled.len()).rev() {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let j = (seed as usize) % (i + 1);
        shuffled.swap(i, j);
    }
    let (m_shuffled, _) = SnapshotDiffEngine::build_manifest(
        "s1",
        vec!["p2".to_string(), "p1".to_string()],
        "alice",
        1000,
        "洗牌",
        &shuffled,
    )
    .expect("shuffled build");

    assert_eq!(m_forward.root_hash, m_reverse.root_hash);
    assert_eq!(m_forward.root_hash, m_shuffled.root_hash);
    assert_eq!(m_forward.domain_roots, m_reverse.domain_roots);
    assert_eq!(m_forward.domain_roots, m_shuffled.domain_roots);
    assert_eq!(m_forward.parent_snapshot_ids, vec!["p1", "p2"]);
}

#[test]
fn duplicate_entity_key_returns_error() {
    let leaves = vec![
        make_leaf("dup:1", SnapshotNodeDomain::AudioClip, b"a"),
        make_leaf("dup:1", SnapshotNodeDomain::AudioClip, b"b"),
    ];
    let err = SnapshotDiffEngine::build_manifest("s1", vec![], "bob", 1, "重复", &leaves)
        .expect_err("must reject duplicate");
    assert_eq!(
        err,
        SnapshotDiffError::DuplicateEntityKey("dup:1".to_string())
    );
}

#[test]
fn semantic_diff_skips_unchanged_domains() {
    let base_leaves = sample_full_domain_leaves();
    let mut target_leaves = base_leaves.clone();
    target_leaves[3] = make_leaf(
        "midi:01",
        SnapshotNodeDomain::MidiSequence,
        b"notes=60,63,67",
    );
    target_leaves[4] = make_leaf(
        "midi:02",
        SnapshotNodeDomain::MidiSequence,
        b"notes=62,66,69",
    );

    let (base, _) =
        SnapshotDiffEngine::build_manifest("base", vec![], "a", 10, "基线", &base_leaves)
            .expect("base");
    let (target, _) =
        SnapshotDiffEngine::build_manifest("target", vec![], "a", 20, "目标", &target_leaves)
            .expect("target");

    let summary = SnapshotDiffEngine::compute_semantic_diff(&base, &target);
    assert_eq!(summary.base_snapshot_id, "base");
    assert_eq!(summary.target_snapshot_id, "target");
    assert_eq!(summary.skipped_unchanged_domains.len(), 6);
    assert!(
        !summary
            .skipped_unchanged_domains
            .contains(&SnapshotNodeDomain::MidiSequence)
    );
    assert_eq!(
        summary
            .counts_by_domain
            .get(&SnapshotNodeDomain::MidiSequence),
        Some(&2)
    );
    assert_eq!(summary.items.len(), 2);
    assert!(
        summary
            .items
            .iter()
            .all(|i| i.kind == SemanticChangeKind::Modified)
    );
}

#[test]
fn semantic_diff_handles_added_and_removed_entities() {
    let base_leaves = vec![
        make_leaf("clip:01", SnapshotNodeDomain::AudioClip, b"one"),
        make_leaf("clip:02", SnapshotNodeDomain::AudioClip, b"two"),
    ];
    let target_leaves = vec![
        make_leaf("clip:01", SnapshotNodeDomain::AudioClip, b"one"),
        make_leaf("clip:03", SnapshotNodeDomain::AudioClip, b"three"),
    ];

    let (base, _) =
        SnapshotDiffEngine::build_manifest("b", vec![], "a", 1, "基", &base_leaves).expect("b");
    let (target, _) =
        SnapshotDiffEngine::build_manifest("t", vec![], "a", 2, "目", &target_leaves).expect("t");

    let summary = SnapshotDiffEngine::compute_semantic_diff(&base, &target);
    assert_eq!(summary.items.len(), 2);
    assert_eq!(summary.items[0].entity_key, "clip:02");
    assert_eq!(summary.items[0].kind, SemanticChangeKind::Removed);
    assert_eq!(summary.items[1].entity_key, "clip:03");
    assert_eq!(summary.items[1].kind, SemanticChangeKind::Added);
}

#[test]
fn patch_bundle_roundtrip_restores_exact_target_root() {
    let base_leaves = sample_full_domain_leaves();
    let mut target_leaves = base_leaves.clone();
    target_leaves[0] = make_leaf(
        "transport:main",
        SnapshotNodeDomain::GlobalTransport,
        b"bpm=128",
    );
    target_leaves.remove(2);
    target_leaves.push(make_leaf(
        "clip:99",
        SnapshotNodeDomain::AudioClip,
        b"new-take",
    ));

    let (base, base_payloads) =
        SnapshotDiffEngine::build_manifest("base", vec![], "a", 1, "v1", &base_leaves)
            .expect("base");
    let (target, target_payloads) =
        SnapshotDiffEngine::build_manifest("target", vec![], "a", 2, "v2", &target_leaves)
            .expect("target");

    let patch = SnapshotDiffEngine::create_patch_bundle(&base, &target, &target_payloads)
        .expect("patch create");
    let (rebuilt, rebuilt_payloads) =
        SnapshotDiffEngine::apply_patch_bundle(&base, &base_payloads, &patch).expect("patch apply");

    assert_eq!(rebuilt.root_hash, target.root_hash);
    assert_eq!(rebuilt.domain_roots, target.domain_roots);
    assert_eq!(rebuilt_payloads, target_payloads);
}

#[test]
fn patch_bundle_rejects_modified_base() {
    let base_leaves = sample_full_domain_leaves();
    let mut target_leaves = base_leaves.clone();
    target_leaves[1] = make_leaf("track:01", SnapshotNodeDomain::TrackMetadata, b"name=lead");
    let mut wrong_base_leaves = base_leaves.clone();
    wrong_base_leaves[1] = make_leaf("track:01", SnapshotNodeDomain::TrackMetadata, b"name=other");

    let (base, _) =
        SnapshotDiffEngine::build_manifest("b", vec![], "a", 1, "v1", &base_leaves).expect("b");
    let (target, target_payloads) =
        SnapshotDiffEngine::build_manifest("t", vec![], "a", 2, "v2", &target_leaves).expect("t");
    let (wrong_base, wrong_payloads) =
        SnapshotDiffEngine::build_manifest("w", vec![], "a", 1, "v1x", &wrong_base_leaves)
            .expect("w");

    let patch =
        SnapshotDiffEngine::create_patch_bundle(&base, &target, &target_payloads).expect("patch");
    let err = SnapshotDiffEngine::apply_patch_bundle(&wrong_base, &wrong_payloads, &patch)
        .expect_err("must reject base mismatch");
    assert_eq!(err, SnapshotDiffError::BaseRootMismatch);
}

#[test]
fn patch_bundle_rejects_tampered_checksum() {
    let base_leaves = vec![make_leaf("k1", SnapshotNodeDomain::MixerInsert, b"v1")];
    let target_leaves = vec![make_leaf("k1", SnapshotNodeDomain::MixerInsert, b"v2")];
    let (base, base_payloads) =
        SnapshotDiffEngine::build_manifest("b", vec![], "a", 1, "b", &base_leaves).expect("b");
    let (target, target_payloads) =
        SnapshotDiffEngine::build_manifest("t", vec![], "a", 2, "t", &target_leaves).expect("t");

    let mut patch =
        SnapshotDiffEngine::create_patch_bundle(&base, &target, &target_payloads).expect("patch");
    patch.bundle_sha256[0] ^= 0x01;

    let err = SnapshotDiffEngine::apply_patch_bundle(&base, &base_payloads, &patch)
        .expect_err("must reject tampered checksum");
    assert_eq!(err, SnapshotDiffError::BundleChecksumMismatch);
}

#[test]
fn patch_bundle_rejects_missing_target_payload() {
    let base_leaves = vec![make_leaf("k1", SnapshotNodeDomain::MixerInsert, b"v1")];
    let target_leaves = vec![make_leaf("k1", SnapshotNodeDomain::MixerInsert, b"v2")];
    let (base, _) =
        SnapshotDiffEngine::build_manifest("b", vec![], "a", 1, "b", &base_leaves).expect("b");
    let (target, _) =
        SnapshotDiffEngine::build_manifest("t", vec![], "a", 2, "t", &target_leaves).expect("t");
    let empty_payloads: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let err = SnapshotDiffEngine::create_patch_bundle(&base, &target, &empty_payloads)
        .expect_err("must reject missing payload");
    assert!(matches!(err, SnapshotDiffError::SerializationFailed(_)));
}

#[test]
fn patch_bundle_rejects_tampered_target_root_even_with_valid_checksum() {
    let base_leaves = vec![make_leaf("k1", SnapshotNodeDomain::MixerInsert, b"v1")];
    let target_leaves = vec![make_leaf("k1", SnapshotNodeDomain::MixerInsert, b"v2")];
    let (base, base_payloads) =
        SnapshotDiffEngine::build_manifest("b", vec![], "a", 1, "b", &base_leaves).expect("b");
    let (target, target_payloads) =
        SnapshotDiffEngine::build_manifest("t", vec![], "a", 2, "t", &target_leaves).expect("t");

    let mut patch =
        SnapshotDiffEngine::create_patch_bundle(&base, &target, &target_payloads).expect("patch");
    patch.target_root_hash[31] ^= 0xff;
    patch.bundle_sha256 = super::patch_bundle::compute_bundle_sha256(
        &patch.base_root_hash,
        &patch.target_root_hash,
        &patch.ops,
    );

    let err = SnapshotDiffEngine::apply_patch_bundle(&base, &base_payloads, &patch)
        .expect_err("must reject bad target root");
    assert_eq!(err, SnapshotDiffError::TargetRootVerificationFailed);
}

#[test]
fn patch_bundle_rejects_precondition_hash_mismatch() {
    let base_leaves = vec![make_leaf("k1", SnapshotNodeDomain::AudioClip, b"v1")];
    let target_leaves = vec![make_leaf("k1", SnapshotNodeDomain::AudioClip, b"v2")];
    let (base, base_payloads) =
        SnapshotDiffEngine::build_manifest("b", vec![], "a", 1, "b", &base_leaves).expect("b");
    let (target, target_payloads) =
        SnapshotDiffEngine::build_manifest("t", vec![], "a", 2, "t", &target_leaves).expect("t");

    let mut patch =
        SnapshotDiffEngine::create_patch_bundle(&base, &target, &target_payloads).expect("patch");
    patch.ops[0].expected_before_hash = Some([0xaa; 32]);
    patch.bundle_sha256 = super::patch_bundle::compute_bundle_sha256(
        &patch.base_root_hash,
        &patch.target_root_hash,
        &patch.ops,
    );

    let err = SnapshotDiffEngine::apply_patch_bundle(&base, &base_payloads, &patch)
        .expect_err("must reject precondition mismatch");
    assert_eq!(
        err,
        SnapshotDiffError::PreconditionHashMismatch("k1".to_string())
    );
}

#[test]
fn three_way_conflicts_cover_all_kinds_and_fast_forward() {
    let base_leaves = vec![
        make_leaf("same_mod", SnapshotNodeDomain::MidiSequence, b"base"),
        make_leaf("mod_del", SnapshotNodeDomain::AudioClip, b"base"),
        make_leaf("ff_ours", SnapshotNodeDomain::TrackMetadata, b"base"),
        make_leaf("ff_theirs", SnapshotNodeDomain::AutomationLane, b"base"),
    ];
    let ours_leaves = vec![
        make_leaf("same_mod", SnapshotNodeDomain::MidiSequence, b"ours"),
        make_leaf("mod_del", SnapshotNodeDomain::AudioClip, b"ours-edit"),
        make_leaf("ff_ours", SnapshotNodeDomain::TrackMetadata, b"ours-only"),
        make_leaf("ff_theirs", SnapshotNodeDomain::AutomationLane, b"base"),
        make_leaf("both_add", SnapshotNodeDomain::RoutingGraph, b"ours-add"),
        make_leaf("same_add", SnapshotNodeDomain::MixerInsert, b"identical"),
    ];
    let theirs_leaves = vec![
        make_leaf("same_mod", SnapshotNodeDomain::MidiSequence, b"theirs"),
        make_leaf("ff_ours", SnapshotNodeDomain::TrackMetadata, b"base"),
        make_leaf(
            "ff_theirs",
            SnapshotNodeDomain::AutomationLane,
            b"theirs-only",
        ),
        make_leaf("both_add", SnapshotNodeDomain::RoutingGraph, b"theirs-add"),
        make_leaf("same_add", SnapshotNodeDomain::MixerInsert, b"identical"),
    ];

    let (base, _) =
        SnapshotDiffEngine::build_manifest("base", vec![], "a", 1, "基", &base_leaves).expect("b");
    let (ours, _) =
        SnapshotDiffEngine::build_manifest("ours", vec![], "a", 2, "我", &ours_leaves).expect("o");
    let (theirs, _) =
        SnapshotDiffEngine::build_manifest("theirs", vec![], "b", 2, "他", &theirs_leaves)
            .expect("t");

    let conflicts = SnapshotDiffEngine::detect_three_way_conflicts(&base, &ours, &theirs);
    assert_eq!(conflicts.len(), 3);
    assert_eq!(conflicts[0].entity_key, "both_add");
    assert_eq!(
        conflicts[0].kind,
        ThreeWayConflictKind::BothAddedDifferentContent
    );
    assert_eq!(conflicts[1].entity_key, "mod_del");
    assert_eq!(
        conflicts[1].kind,
        ThreeWayConflictKind::ModifyDeleteConflict
    );
    assert_eq!(conflicts[2].entity_key, "same_mod");
    assert_eq!(
        conflicts[2].kind,
        ThreeWayConflictKind::BothModifiedSameEntity
    );
}

#[test]
fn manifest_persistence_binary_and_hex_roundtrip() {
    let leaves = sample_full_domain_leaves();
    let (manifest, _) = SnapshotDiffEngine::build_manifest(
        "snap-001",
        vec!["snap-000".to_string()],
        "producer",
        1700000000000,
        "混音初版",
        &leaves,
    )
    .expect("manifest");

    let encoded = encode_manifest(&manifest);
    let decoded = decode_manifest(&encoded).expect("decode binary");
    assert_eq!(decoded, manifest);

    let hex = encode_manifest_hex(&manifest);
    let decoded_hex = decode_manifest_hex(&hex).expect("decode hex");
    assert_eq!(decoded_hex, manifest);
}

#[test]
fn manifest_decode_rejects_corruption() {
    let leaves = sample_full_domain_leaves();
    let (manifest, _) =
        SnapshotDiffEngine::build_manifest("s1", vec![], "a", 1, "x", &leaves).expect("manifest");
    let mut encoded = encode_manifest(&manifest);
    encoded[10] ^= 0x04;
    assert_eq!(
        decode_manifest(&encoded).expect_err("must fail checksum"),
        SnapshotDiffError::BundleChecksumMismatch
    );
    assert!(matches!(
        decode_manifest(&[0u8; 4]),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));
}

#[test]
fn patch_bundle_binary_persistence_roundtrip_and_tamper() {
    let base_leaves = sample_full_domain_leaves();
    let mut target_leaves = base_leaves.clone();
    target_leaves[3] = make_leaf("midi:01", SnapshotNodeDomain::MidiSequence, b"updated");
    target_leaves.remove(5);
    target_leaves.push(make_leaf(
        "route:02",
        SnapshotNodeDomain::RoutingGraph,
        b"bus=fx",
    ));

    let (base, _) =
        SnapshotDiffEngine::build_manifest("b", vec![], "a", 1, "b", &base_leaves).expect("b");
    let (target, target_payloads) =
        SnapshotDiffEngine::build_manifest("t", vec![], "a", 2, "t", &target_leaves).expect("t");
    let bundle =
        SnapshotDiffEngine::create_patch_bundle(&base, &target, &target_payloads).expect("bundle");

    let encoded = encode_patch_bundle(&bundle);
    let decoded = decode_patch_bundle(&encoded).expect("decode bundle");
    assert_eq!(decoded, bundle);

    let mut tampered = encoded;
    let last = tampered.len() - 1;
    tampered[last] ^= 0x80;
    assert_eq!(
        decode_patch_bundle(&tampered).expect_err("must reject tamper"),
        SnapshotDiffError::BundleChecksumMismatch
    );
}

#[test]
fn error_display_messages_are_non_empty() {
    let errors = [
        SnapshotDiffError::BaseRootMismatch,
        SnapshotDiffError::TargetRootVerificationFailed,
        SnapshotDiffError::DuplicateEntityKey("k".to_string()),
        SnapshotDiffError::PreconditionHashMismatch("k".to_string()),
        SnapshotDiffError::BundleChecksumMismatch,
        SnapshotDiffError::SerializationFailed("bad".to_string()),
    ];
    for err in errors {
        let msg = format!("{err}");
        assert!(!msg.is_empty());
        let _: &dyn std::error::Error = &err;
    }
}

#[test]
fn empty_snapshot_manifest_and_diff_work() {
    let (empty_a, payloads_a) =
        SnapshotDiffEngine::build_manifest("a", vec![], "u", 0, "空A", &[]).expect("empty a");
    let (empty_b, _) =
        SnapshotDiffEngine::build_manifest("b", vec![], "u", 1, "空B", &[]).expect("empty b");
    assert_eq!(empty_a.root_hash, empty_b.root_hash);
    assert_eq!(empty_a.domain_roots.len(), 7);
    let diff = SnapshotDiffEngine::compute_semantic_diff(&empty_a, &empty_b);
    assert_eq!(diff.skipped_unchanged_domains.len(), 7);
    assert!(diff.items.is_empty());
    let patch = SnapshotDiffEngine::create_patch_bundle(&empty_a, &empty_b, &BTreeMap::new())
        .expect("empty patch");
    assert!(patch.ops.is_empty());
    let (rebuilt, _) =
        SnapshotDiffEngine::apply_patch_bundle(&empty_a, &payloads_a, &patch).expect("apply");
    assert_eq!(rebuilt.root_hash, empty_b.root_hash);
}

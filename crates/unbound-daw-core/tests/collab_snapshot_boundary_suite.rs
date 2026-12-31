#[path = "../src/snapshot_diff_engine/mod.rs"]
mod snapshot_diff_engine;

use std::collections::BTreeMap;

use snapshot_diff_engine::merkle_tree::{
    ALL_DOMAINS, compute_domain_root, domain_tag, hash_leaf_node,
};
use snapshot_diff_engine::patch_bundle::compute_bundle_sha256;
use snapshot_diff_engine::persistence::{
    decode_manifest, decode_manifest_hex, decode_patch_bundle, encode_manifest,
    encode_manifest_hex, encode_patch_bundle,
};
use snapshot_diff_engine::sha256::{Sha256Hasher, hex_decode, hex_encode, sha256};
use snapshot_diff_engine::{
    DeterministicPatchOp, SNAPSHOT_DIFF_SCHEMA_V1, SemanticChangeKind, SnapshotDiffEngine,
    SnapshotDiffError, SnapshotLeafEntry, SnapshotMerkleManifest, SnapshotNodeDomain,
    ThreeWayConflictKind,
};

fn make_leaf(key: &str, domain: SnapshotNodeDomain, payload: &[u8]) -> SnapshotLeafEntry {
    SnapshotLeafEntry {
        entity_key: key.to_string(),
        domain,
        canonical_payload: payload.to_vec(),
        content_sha256: sha256(payload),
    }
}

fn build_ok(
    snapshot_id: &str,
    parents: Vec<String>,
    author_id: &str,
    created_unix_ms: u64,
    label_zh: &str,
    leaves: &[SnapshotLeafEntry],
) -> Result<(SnapshotMerkleManifest, BTreeMap<String, Vec<u8>>), SnapshotDiffError> {
    SnapshotDiffEngine::build_manifest(
        snapshot_id,
        parents,
        author_id,
        created_unix_ms,
        label_zh,
        leaves,
    )
}

fn append_checksum(body: &[u8]) -> Vec<u8> {
    let mut out = body.to_vec();
    let tail = sha256(body);
    out.extend_from_slice(&tail);
    out
}

fn write_u32_le(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_u64_le(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_str_le(out: &mut Vec<u8>, s: &str) {
    write_u32_le(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

fn full_domain_leaves() -> Vec<SnapshotLeafEntry> {
    vec![
        make_leaf(
            "transport:main",
            SnapshotNodeDomain::GlobalTransport,
            b"bpm=120;sig=4/4",
        ),
        make_leaf("track:01", SnapshotNodeDomain::TrackMetadata, b"name=vocal"),
        make_leaf("clip:01", SnapshotNodeDomain::AudioClip, b"file=take1.wav"),
        make_leaf(
            "midi:01",
            SnapshotNodeDomain::MidiSequence,
            b"notes=60,64,67",
        ),
        make_leaf("auto:01", SnapshotNodeDomain::AutomationLane, b"gain=-1.5"),
        make_leaf("insert:01", SnapshotNodeDomain::MixerInsert, b"eq=bell"),
        make_leaf("route:01", SnapshotNodeDomain::RoutingGraph, b"out=master"),
    ]
}

fn resign_patch(
    mut bundle: snapshot_diff_engine::SnapshotPatchBundle,
) -> snapshot_diff_engine::SnapshotPatchBundle {
    bundle.bundle_sha256 = compute_bundle_sha256(
        &bundle.base_root_hash,
        &bundle.target_root_hash,
        &bundle.ops,
    );
    bundle
}

#[test]
fn sha256_nist_multi_block_vectors() {
    let v448 = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    assert_eq!(
        hex_encode(&sha256(v448)),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );

    let v896 = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
    assert_eq!(
        hex_encode(&sha256(v896)),
        "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
    );
}

#[test]
fn sha256_padding_boundaries_match_streaming() {
    let lengths = [0usize, 1, 55, 56, 57, 63, 64, 65, 119, 120, 127, 128, 129];
    for len in lengths {
        let data: Vec<u8> = (0..len).map(|i| ((i * 37 + 13) % 256) as u8).collect();
        let expected = sha256(&data);

        let mut byte_by_byte = Sha256Hasher::new();
        for b in &data {
            byte_by_byte.update(std::slice::from_ref(b));
        }
        assert_eq!(byte_by_byte.finalize(), expected);

        let mut block_aligned = Sha256Hasher::new();
        for chunk in data.chunks(56) {
            block_aligned.update(chunk);
        }
        assert_eq!(block_aligned.finalize(), expected);
    }
}

#[test]
fn hex_decode_edge_cases() -> Result<(), SnapshotDiffError> {
    assert_eq!(hex_decode("")?, Vec::<u8>::new());
    assert_eq!(hex_decode("00FfA5")?, vec![0x00, 0xff, 0xa5]);
    assert!(matches!(
        hex_decode("0"),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));
    assert!(matches!(
        hex_decode("0 "),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));
    assert!(matches!(
        hex_decode("你好"),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));
    Ok(())
}

#[test]
fn empty_domain_roots_are_distinct_across_all_domains() {
    let mut seen = Vec::with_capacity(ALL_DOMAINS.len());
    for domain in ALL_DOMAINS {
        let root = compute_domain_root(domain, &[]);
        assert!(!seen.contains(&root));
        seen.push(root);
    }
    assert_eq!(seen.len(), 7);
}

#[test]
fn merkle_root_single_two_three_and_odd_leaf_counts() {
    let domain = SnapshotNodeDomain::AudioClip;
    let h0 = sha256(b"p0");
    let h1 = sha256(b"p1");
    let h2 = sha256(b"p2");

    let single = compute_domain_root(domain, &[("k0", h0)]);
    assert_eq!(single, hash_leaf_node(domain, "k0", &h0));

    let pair = compute_domain_root(domain, &[("k0", h0), ("k1", h1)]);
    assert_ne!(pair, single);

    let triple = compute_domain_root(domain, &[("k0", h0), ("k1", h1), ("k2", h2)]);
    let leaf0 = hash_leaf_node(domain, "k0", &h0);
    let leaf1 = hash_leaf_node(domain, "k1", &h1);
    let leaf2 = hash_leaf_node(domain, "k2", &h2);
    let mut left_hasher = Sha256Hasher::new();
    left_hasher.update(&[0x01]);
    left_hasher.update(&leaf0);
    left_hasher.update(&leaf1);
    let left_node = left_hasher.finalize();
    let mut right_hasher = Sha256Hasher::new();
    right_hasher.update(&[0x01]);
    right_hasher.update(&leaf2);
    right_hasher.update(&leaf2);
    let right_node = right_hasher.finalize();
    let mut root_hasher = Sha256Hasher::new();
    root_hasher.update(&[0x01]);
    root_hasher.update(&left_node);
    root_hasher.update(&right_node);
    assert_eq!(triple, root_hasher.finalize());

    let five = compute_domain_root(
        domain,
        &[("k0", h0), ("k1", h1), ("k2", h2), ("k3", h0), ("k4", h1)],
    );
    let four = compute_domain_root(domain, &[("k0", h0), ("k1", h1), ("k2", h2), ("k3", h0)]);
    assert_ne!(five, four);
}

#[test]
fn cross_domain_separation_and_duplicate_key_rejection() -> Result<(), SnapshotDiffError> {
    let (m_clip, _) = build_ok(
        "s1",
        vec![],
        "a",
        1,
        "clip",
        &[make_leaf(
            "shared:1",
            SnapshotNodeDomain::AudioClip,
            b"same",
        )],
    )?;
    let (m_midi, _) = build_ok(
        "s2",
        vec![],
        "a",
        1,
        "midi",
        &[make_leaf(
            "shared:1",
            SnapshotNodeDomain::MidiSequence,
            b"same",
        )],
    )?;
    assert_ne!(m_clip.root_hash, m_midi.root_hash);
    assert_ne!(m_clip.domain_roots, m_midi.domain_roots);

    let dup_err = build_ok(
        "s3",
        vec![],
        "a",
        1,
        "dup",
        &[
            make_leaf("shared:1", SnapshotNodeDomain::AudioClip, b"same"),
            make_leaf("shared:1", SnapshotNodeDomain::MidiSequence, b"same"),
        ],
    );
    assert_eq!(
        dup_err,
        Err(SnapshotDiffError::DuplicateEntityKey(
            "shared:1".to_string()
        ))
    );
    Ok(())
}

#[test]
fn manifest_ignores_spoofed_leaf_content_hash_and_metadata() -> Result<(), SnapshotDiffError> {
    let clean = make_leaf("track:1", SnapshotNodeDomain::TrackMetadata, b"gain=0");
    let spoofed = SnapshotLeafEntry {
        entity_key: "track:1".to_string(),
        domain: SnapshotNodeDomain::TrackMetadata,
        canonical_payload: b"gain=0".to_vec(),
        content_sha256: [0xee; 32],
    };

    let (m_clean, _) = build_ok("id-1", vec!["p1".to_string()], "alice", 10, "甲", &[clean])?;
    let (m_spoofed, _) = build_ok(
        "id-2",
        vec!["p9".to_string(), "p2".to_string(), "p2".to_string()],
        "bob",
        99999,
        "乙",
        &[spoofed],
    )?;

    assert_eq!(m_clean.root_hash, m_spoofed.root_hash);
    assert_eq!(m_clean.domain_roots, m_spoofed.domain_roots);
    assert_eq!(m_clean.leaf_hashes, m_spoofed.leaf_hashes);
    assert_eq!(m_spoofed.parent_snapshot_ids, vec!["p2", "p9"]);
    Ok(())
}

#[test]
fn unicode_empty_key_empty_payload_and_large_binary_roundtrip() -> Result<(), SnapshotDiffError> {
    let large_payload: Vec<u8> = (0..131072usize).map(|i| (i % 256) as u8).collect();
    let leaves = vec![
        make_leaf("", SnapshotNodeDomain::GlobalTransport, b""),
        make_leaf(
            "轨道:主唱:01",
            SnapshotNodeDomain::TrackMetadata,
            "人声轨".as_bytes(),
        ),
        make_leaf("blob:large", SnapshotNodeDomain::AudioClip, &large_payload),
    ];

    let (manifest, _) = build_ok(
        "快照-001",
        vec!["父快照-2".to_string(), "父快照-1".to_string()],
        "制作人",
        u64::MAX,
        "极端载荷边界",
        &leaves,
    )?;

    let encoded = encode_manifest(&manifest);
    let decoded = decode_manifest(&encoded)?;
    assert_eq!(decoded, manifest);

    let hex = encode_manifest_hex(&manifest);
    assert_eq!(decode_manifest_hex(&hex)?, manifest);
    Ok(())
}

#[test]
fn semantic_diff_domain_migration_and_empty_transitions() -> Result<(), SnapshotDiffError> {
    let (empty, _) = build_ok("e", vec![], "a", 0, "空", &[])?;
    let full_leaves = full_domain_leaves();
    let (full, _) = build_ok("f", vec![], "a", 1, "满", &full_leaves)?;

    let add_all = SnapshotDiffEngine::compute_semantic_diff(&empty, &full);
    assert_eq!(add_all.skipped_unchanged_domains.len(), 0);
    assert_eq!(add_all.items.len(), full_leaves.len());
    assert!(
        add_all
            .items
            .iter()
            .all(|i| i.kind == SemanticChangeKind::Added)
    );

    let rem_all = SnapshotDiffEngine::compute_semantic_diff(&full, &empty);
    assert_eq!(rem_all.skipped_unchanged_domains.len(), 0);
    assert_eq!(rem_all.items.len(), full_leaves.len());
    assert!(
        rem_all
            .items
            .iter()
            .all(|i| i.kind == SemanticChangeKind::Removed)
    );

    let (src, _) = build_ok(
        "src",
        vec![],
        "a",
        1,
        "源",
        &[make_leaf("x:1", SnapshotNodeDomain::AudioClip, b"payload")],
    )?;
    let (dst, _) = build_ok(
        "dst",
        vec![],
        "a",
        2,
        "迁",
        &[make_leaf(
            "x:1",
            SnapshotNodeDomain::MidiSequence,
            b"payload",
        )],
    )?;
    let migrated = SnapshotDiffEngine::compute_semantic_diff(&src, &dst);
    assert_eq!(migrated.skipped_unchanged_domains.len(), 5);
    assert_eq!(migrated.items.len(), 1);
    assert_eq!(migrated.items[0].kind, SemanticChangeKind::Modified);
    assert_eq!(migrated.items[0].domain, SnapshotNodeDomain::MidiSequence);
    assert_eq!(migrated.items[0].before_hash, migrated.items[0].after_hash);
    assert_eq!(
        migrated
            .counts_by_domain
            .get(&SnapshotNodeDomain::MidiSequence),
        Some(&1)
    );
    Ok(())
}

#[test]
fn patch_bundle_rejects_resigned_tampered_ops() -> Result<(), SnapshotDiffError> {
    let base_leaves = vec![
        make_leaf("k1", SnapshotNodeDomain::AudioClip, b"v1"),
        make_leaf("k2", SnapshotNodeDomain::MixerInsert, b"m1"),
    ];
    let target_leaves = vec![
        make_leaf("k1", SnapshotNodeDomain::AudioClip, b"v2"),
        make_leaf("k3", SnapshotNodeDomain::RoutingGraph, b"r1"),
    ];
    let (base, base_payloads) = build_ok("b", vec![], "a", 1, "b", &base_leaves)?;
    let (target, target_payloads) = build_ok("t", vec![], "a", 2, "t", &target_leaves)?;
    let base_patch = SnapshotDiffEngine::create_patch_bundle(&base, &target, &target_payloads)?;

    let mut missing_payload = base_patch.clone();
    missing_payload.ops[0].payload_after = None;
    let missing_payload = resign_patch(missing_payload);
    assert!(matches!(
        SnapshotDiffEngine::apply_patch_bundle(&base, &base_payloads, &missing_payload),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));

    let mut flipped_payload = base_patch.clone();
    flipped_payload.ops[0].payload_after = Some(b"vx".to_vec());
    let flipped_payload = resign_patch(flipped_payload);
    assert_eq!(
        SnapshotDiffEngine::apply_patch_bundle(&base, &base_payloads, &flipped_payload),
        Err(SnapshotDiffError::TargetRootVerificationFailed)
    );

    let mut wrong_domain = base_patch.clone();
    wrong_domain.ops[0].domain = SnapshotNodeDomain::MidiSequence;
    let wrong_domain = resign_patch(wrong_domain);
    assert_eq!(
        SnapshotDiffEngine::apply_patch_bundle(&base, &base_payloads, &wrong_domain),
        Err(SnapshotDiffError::TargetRootVerificationFailed)
    );

    let mut bad_add_precond = base_patch.clone();
    bad_add_precond.ops[2].expected_before_hash = Some([0x11; 32]);
    let bad_add_precond = resign_patch(bad_add_precond);
    assert_eq!(
        SnapshotDiffEngine::apply_patch_bundle(&base, &base_payloads, &bad_add_precond),
        Err(SnapshotDiffError::PreconditionHashMismatch(
            "k3".to_string()
        ))
    );

    let mut bad_remove_precond = base_patch.clone();
    bad_remove_precond.ops[1].expected_before_hash = None;
    let bad_remove_precond = resign_patch(bad_remove_precond);
    assert_eq!(
        SnapshotDiffEngine::apply_patch_bundle(&base, &base_payloads, &bad_remove_precond),
        Err(SnapshotDiffError::PreconditionHashMismatch(
            "k2".to_string()
        ))
    );

    let (rebuilt, _) = SnapshotDiffEngine::apply_patch_bundle(&base, &base_payloads, &base_patch)?;
    assert_eq!(
        SnapshotDiffEngine::apply_patch_bundle(&rebuilt, &target_payloads, &base_patch),
        Err(SnapshotDiffError::BaseRootMismatch)
    );
    Ok(())
}

#[test]
fn patch_bundle_chained_hops_and_full_wipe() -> Result<(), SnapshotDiffError> {
    let (v0, p0) = build_ok("v0", vec![], "a", 0, "0", &[])?;
    let (v1, p1) = build_ok(
        "v1",
        vec![],
        "a",
        1,
        "1",
        &[make_leaf("e1", SnapshotNodeDomain::AudioClip, b"take1")],
    )?;
    let (v2, p2) = build_ok(
        "v2",
        vec![],
        "a",
        2,
        "2",
        &[
            make_leaf("e1", SnapshotNodeDomain::MidiSequence, b"notes1"),
            make_leaf("e2", SnapshotNodeDomain::TrackMetadata, b"t2"),
        ],
    )?;
    let (v3, p3) = build_ok("v3", vec![], "a", 3, "3", &[])?;

    let b01 = SnapshotDiffEngine::create_patch_bundle(&v0, &v1, &p1)?;
    let b12 = SnapshotDiffEngine::create_patch_bundle(&v1, &v2, &p2)?;
    let b23 = SnapshotDiffEngine::create_patch_bundle(&v2, &v3, &p3)?;

    let (r1, rp1) = SnapshotDiffEngine::apply_patch_bundle(&v0, &p0, &b01)?;
    assert_eq!(r1.root_hash, v1.root_hash);
    assert_eq!(rp1, p1);

    let (r2, rp2) = SnapshotDiffEngine::apply_patch_bundle(&r1, &rp1, &b12)?;
    assert_eq!(r2.root_hash, v2.root_hash);
    assert_eq!(r2.domain_roots, v2.domain_roots);
    assert_eq!(rp2, p2);

    let (r3, rp3) = SnapshotDiffEngine::apply_patch_bundle(&r2, &rp2, &b23)?;
    assert_eq!(r3.root_hash, v3.root_hash);
    assert!(r3.leaf_hashes.is_empty());
    assert!(rp3.is_empty());
    Ok(())
}

#[test]
fn three_way_convergent_edits_reverse_mod_del_and_domain_shift() -> Result<(), SnapshotDiffError> {
    let (base, _) = build_ok(
        "base",
        vec![],
        "a",
        1,
        "基",
        &[
            make_leaf("both_del", SnapshotNodeDomain::AudioClip, b"old"),
            make_leaf("both_same_mod", SnapshotNodeDomain::TrackMetadata, b"v1"),
            make_leaf("rev_mod_del", SnapshotNodeDomain::AutomationLane, b"b"),
            make_leaf("dom_shift", SnapshotNodeDomain::AudioClip, b"same"),
            make_leaf("dom_shift_ff", SnapshotNodeDomain::AudioClip, b"same"),
        ],
    )?;
    let (ours, _) = build_ok(
        "ours",
        vec![],
        "a",
        2,
        "我",
        &[
            make_leaf("both_same_mod", SnapshotNodeDomain::TrackMetadata, b"v2"),
            make_leaf("dom_shift", SnapshotNodeDomain::MixerInsert, b"same"),
            make_leaf("dom_shift_ff", SnapshotNodeDomain::AudioClip, b"same"),
            make_leaf("ours_only_add", SnapshotNodeDomain::MixerInsert, b"o"),
        ],
    )?;
    let (theirs, _) = build_ok(
        "theirs",
        vec![],
        "b",
        2,
        "他",
        &[
            make_leaf("both_same_mod", SnapshotNodeDomain::TrackMetadata, b"v2"),
            make_leaf("rev_mod_del", SnapshotNodeDomain::AutomationLane, b"t"),
            make_leaf("dom_shift", SnapshotNodeDomain::MidiSequence, b"same"),
            make_leaf("dom_shift_ff", SnapshotNodeDomain::MidiSequence, b"same"),
            make_leaf("theirs_only_add", SnapshotNodeDomain::RoutingGraph, b"t"),
        ],
    )?;

    let conflicts = SnapshotDiffEngine::detect_three_way_conflicts(&base, &ours, &theirs);
    assert_eq!(conflicts.len(), 2);
    assert_eq!(conflicts[0].entity_key, "dom_shift");
    assert_eq!(
        conflicts[0].kind,
        ThreeWayConflictKind::BothModifiedSameEntity
    );
    assert_eq!(conflicts[1].entity_key, "rev_mod_del");
    assert_eq!(
        conflicts[1].kind,
        ThreeWayConflictKind::ModifyDeleteConflict
    );
    assert_eq!(conflicts[1].ours_hash, None);
    assert!(conflicts[1].theirs_hash.is_some());

    assert!(SnapshotDiffEngine::detect_three_way_conflicts(&base, &base, &base).is_empty());
    Ok(())
}

#[test]
fn manifest_codec_rejects_all_structural_tampers() -> Result<(), SnapshotDiffError> {
    let leaves = full_domain_leaves();
    let (manifest, _) = build_ok("s1", vec!["p0".to_string()], "a", 100, "主", &leaves)?;
    let encoded = encode_manifest(&manifest);
    let body_len = encoded.len() - 32;

    for trunc_len in [0usize, 1, 15, 31, encoded.len() - 1] {
        let res = decode_manifest(&encoded[..trunc_len]);
        assert!(res.is_err());
    }

    let mut bad_magic = encoded[..body_len].to_vec();
    bad_magic[0] = b'X';
    assert!(matches!(
        decode_manifest(&append_checksum(&bad_magic)),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));

    for bad_ver in [0u32, 2u32] {
        let mut buf = encoded[..body_len].to_vec();
        buf[4..8].copy_from_slice(&bad_ver.to_le_bytes());
        assert!(matches!(
            decode_manifest(&append_checksum(&buf)),
            Err(SnapshotDiffError::SerializationFailed(_))
        ));
    }

    let mut trailing = encoded[..body_len].to_vec();
    trailing.push(0x00);
    assert!(matches!(
        decode_manifest(&append_checksum(&trailing)),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));

    let mut bad_utf8 = Vec::new();
    bad_utf8.extend_from_slice(b"USM1");
    write_u32_le(&mut bad_utf8, SNAPSHOT_DIFF_SCHEMA_V1);
    write_u32_le(&mut bad_utf8, 2);
    bad_utf8.extend_from_slice(&[0xff, 0xfe]);
    assert!(matches!(
        decode_manifest(&append_checksum(&bad_utf8)),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));

    let mut bad_domain_buf = Vec::new();
    bad_domain_buf.extend_from_slice(b"USM1");
    write_u32_le(&mut bad_domain_buf, SNAPSHOT_DIFF_SCHEMA_V1);
    write_str_le(&mut bad_domain_buf, "s");
    write_u32_le(&mut bad_domain_buf, 0);
    write_str_le(&mut bad_domain_buf, "a");
    write_u64_le(&mut bad_domain_buf, 0);
    write_str_le(&mut bad_domain_buf, "l");
    write_u32_le(&mut bad_domain_buf, 1);
    bad_domain_buf.push(99);
    bad_domain_buf.extend_from_slice(&[0u8; 32]);
    bad_domain_buf.extend_from_slice(&[0u8; 32]);
    write_u32_le(&mut bad_domain_buf, 0);
    assert!(matches!(
        decode_manifest(&append_checksum(&bad_domain_buf)),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));

    let mut dup_leaf_buf = Vec::new();
    dup_leaf_buf.extend_from_slice(b"USM1");
    write_u32_le(&mut dup_leaf_buf, SNAPSHOT_DIFF_SCHEMA_V1);
    write_str_le(&mut dup_leaf_buf, "s");
    write_u32_le(&mut dup_leaf_buf, 0);
    write_str_le(&mut dup_leaf_buf, "a");
    write_u64_le(&mut dup_leaf_buf, 0);
    write_str_le(&mut dup_leaf_buf, "l");
    write_u32_le(&mut dup_leaf_buf, 0);
    dup_leaf_buf.extend_from_slice(&[0u8; 32]);
    write_u32_le(&mut dup_leaf_buf, 2);
    for _ in 0..2 {
        write_str_le(&mut dup_leaf_buf, "dup");
        dup_leaf_buf.push(domain_tag(SnapshotNodeDomain::AudioClip));
        dup_leaf_buf.extend_from_slice(&[0u8; 32]);
    }
    assert_eq!(
        decode_manifest(&append_checksum(&dup_leaf_buf)),
        Err(SnapshotDiffError::DuplicateEntityKey("dup".to_string()))
    );

    let mut tampered_root = encoded[..body_len].to_vec();
    let root_offset = body_len
        - 4
        - (leaves.len() * (1 + 32))
        - leaves.iter().map(|l| 4 + l.entity_key.len()).sum::<usize>()
        - 32;
    tampered_root[root_offset] ^= 0xff;
    assert_eq!(
        decode_manifest(&append_checksum(&tampered_root)),
        Err(SnapshotDiffError::TargetRootVerificationFailed)
    );

    let mut tampered_leaf_hash = encoded[..body_len].to_vec();
    tampered_leaf_hash[body_len - 1] ^= 0x01;
    assert_eq!(
        decode_manifest(&append_checksum(&tampered_leaf_hash)),
        Err(SnapshotDiffError::TargetRootVerificationFailed)
    );

    let mut hex = encode_manifest_hex(&manifest);
    hex.pop();
    assert!(matches!(
        decode_manifest_hex(&hex),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));
    Ok(())
}

#[test]
fn patch_bundle_codec_rejects_all_structural_tampers() -> Result<(), SnapshotDiffError> {
    let base_leaves = vec![make_leaf("k1", SnapshotNodeDomain::AudioClip, b"v1")];
    let target_leaves = vec![
        make_leaf("k1", SnapshotNodeDomain::AudioClip, b"v2"),
        make_leaf("k2", SnapshotNodeDomain::MidiSequence, b"m2"),
    ];
    let (base, base_payloads) = build_ok("b", vec![], "a", 1, "b", &base_leaves)?;
    let (target, target_payloads) = build_ok("t", vec![], "a", 2, "t", &target_leaves)?;
    let bundle = SnapshotDiffEngine::create_patch_bundle(&base, &target, &target_payloads)?;
    let encoded = encode_patch_bundle(&bundle);

    for trunc_len in [0usize, 3, 7, 40, encoded.len() - 1] {
        assert!(decode_patch_bundle(&encoded[..trunc_len]).is_err());
    }

    let mut bad_magic = encoded.clone();
    bad_magic[2] = b'M';
    assert!(matches!(
        decode_patch_bundle(&bad_magic),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));

    let mut bad_version = encoded.clone();
    bad_version[4..8].copy_from_slice(&99u32.to_le_bytes());
    assert!(matches!(
        decode_patch_bundle(&bad_version),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));

    let mut trailing = encoded.clone();
    trailing.push(0xaa);
    assert!(matches!(
        decode_patch_bundle(&trailing),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));

    let mut bad_kind = Vec::new();
    bad_kind.extend_from_slice(b"USP1");
    write_u32_le(&mut bad_kind, SNAPSHOT_DIFF_SCHEMA_V1);
    bad_kind.extend_from_slice(&[0u8; 32]);
    bad_kind.extend_from_slice(&[0u8; 32]);
    write_u32_le(&mut bad_kind, 1);
    write_str_le(&mut bad_kind, "k1");
    bad_kind.push(domain_tag(SnapshotNodeDomain::AudioClip));
    bad_kind.push(7);
    bad_kind.push(0);
    bad_kind.push(0);
    bad_kind.extend_from_slice(&[0u8; 32]);
    assert!(matches!(
        decode_patch_bundle(&bad_kind),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));

    let mut bad_opt = Vec::new();
    bad_opt.extend_from_slice(b"USP1");
    write_u32_le(&mut bad_opt, SNAPSHOT_DIFF_SCHEMA_V1);
    bad_opt.extend_from_slice(&[0u8; 32]);
    bad_opt.extend_from_slice(&[0u8; 32]);
    write_u32_le(&mut bad_opt, 1);
    write_str_le(&mut bad_opt, "k1");
    bad_opt.push(domain_tag(SnapshotNodeDomain::AudioClip));
    bad_opt.push(0);
    bad_opt.push(2);
    bad_opt.push(0);
    bad_opt.extend_from_slice(&[0u8; 32]);
    assert!(matches!(
        decode_patch_bundle(&bad_opt),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));

    let mut huge_len = Vec::new();
    huge_len.extend_from_slice(b"USP1");
    write_u32_le(&mut huge_len, SNAPSHOT_DIFF_SCHEMA_V1);
    huge_len.extend_from_slice(&[0u8; 32]);
    huge_len.extend_from_slice(&[0u8; 32]);
    write_u32_le(&mut huge_len, 1);
    write_u32_le(&mut huge_len, u32::MAX);
    assert!(matches!(
        decode_patch_bundle(&huge_len),
        Err(SnapshotDiffError::SerializationFailed(_))
    ));

    let decoded = decode_patch_bundle(&encoded)?;
    let (rebuilt, rebuilt_payloads) =
        SnapshotDiffEngine::apply_patch_bundle(&base, &base_payloads, &decoded)?;
    assert_eq!(rebuilt.root_hash, target.root_hash);
    assert_eq!(rebuilt_payloads, target_payloads);

    let noop_ops: Vec<DeterministicPatchOp> = Vec::new();
    let noop_bundle = snapshot_diff_engine::SnapshotPatchBundle {
        base_root_hash: base.root_hash,
        target_root_hash: base.root_hash,
        bundle_sha256: compute_bundle_sha256(&base.root_hash, &base.root_hash, &noop_ops),
        ops: noop_ops,
    };
    let noop_bytes = encode_patch_bundle(&noop_bundle);
    assert_eq!(decode_patch_bundle(&noop_bytes)?, noop_bundle);
    Ok(())
}

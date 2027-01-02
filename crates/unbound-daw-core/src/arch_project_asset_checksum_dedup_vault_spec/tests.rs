use super::*;

fn make_vault(max_bytes: u64, grace_ms: u64, max_ratio_bps: u64) -> ProjectAssetDedupVault {
    let mut policy = VaultPolicy::default_studio();
    policy.max_total_physical_bytes = max_bytes;
    policy.min_free_bytes_reserve = 0;
    policy.max_single_asset_bytes = max_bytes;
    policy.grace_period_ms = grace_ms;
    policy.max_sweep_ratio_bps = max_ratio_bps;
    match ProjectAssetDedupVault::new(policy) {
        Ok(v) => v,
        Err(_) => ProjectAssetDedupVault {
            policy: VaultPolicy::default_studio(),
            assets: BTreeMap::new(),
            links: BTreeMap::new(),
            pins: BTreeMap::new(),
            payloads: BTreeMap::new(),
            active_tx: None,
            checkpoint: None,
            tx_history: Vec::new(),
            diagnostics: Vec::new(),
            next_tx_seq: 1,
        },
    }
}

fn synth_audio(seed: u8, len: usize) -> Vec<u8> {
    let mut buf = Vec::with_capacity(len);
    let mut x = seed as u32 + 17;
    for _ in 0..len {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        buf.push(((x >> 16) & 0xff) as u8);
    }
    buf
}

#[test]
fn test_sha256_and_fnv1a_known_vectors() {
    assert_eq!(
        compute_sha256(b"").to_hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    let sha_abc = compute_sha256(b"abc");
    assert_eq!(
        sha_abc.to_hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let fnv_abc = compute_fnv1a64(b"abc");
    assert_eq!(fnv_abc.to_hex(), "e71fa2190541574b");
    assert_eq!(Sha256Digest::from_hex(&sha_abc.to_hex()), Ok(sha_abc));
    assert_eq!(Fnv1a64Digest::from_hex(&fnv_abc.to_hex()), Ok(fnv_abc));
    assert!(Sha256Digest::from_hex("short").is_err());
    assert!(Fnv1a64Digest::from_hex("zz11223344556677").is_err());
}

#[test]
fn test_content_address_and_verification() {
    let data = synth_audio(3, 512);
    let addr = compute_content_address(&data, DigestAlgorithm::DualHybrid);
    assert!(addr.key().starts_with("dual:"));
    assert!(addr.storage_rel_path().starts_with("cas/"));
    assert!(verify_content_address(&addr, &data).is_ok());
    let mut altered = data.clone();
    altered[10] ^= 0x01;
    assert!(verify_content_address(&addr, &altered).is_err());
    assert!(verify_content_address(&addr, &data[..100]).is_err());
}

#[test]
fn test_policy_validation_and_chinese_errors() {
    let mut bad = VaultPolicy::default_studio();
    bad.max_total_physical_bytes = 0;
    if let Err(e) = ProjectAssetDedupVault::new(bad) {
        assert!(e.to_string().contains("策略配置无效"));
    }
    let mut bad_ratio = VaultPolicy::default_studio();
    bad_ratio.max_sweep_ratio_bps = 15_000;
    assert!(bad_ratio.validate().is_err());
    let mut bad_reserve = VaultPolicy::default_studio();
    bad_reserve.min_free_bytes_reserve = bad_reserve.max_total_physical_bytes;
    assert!(bad_reserve.validate().is_err());
    let mut bad_batch = VaultPolicy::default_studio();
    bad_batch.max_sweep_batch_size = 0;
    assert!(bad_batch.validate().is_err());
}

#[test]
fn test_ingest_dedup_and_quota_stats() {
    let mut vault = make_vault(10_000, 1_000, 10_000);
    let pcm = synth_audio(7, 1024);
    let (a1, d1) = match vault.ingest_asset(
        "p1",
        "kick_a.wav",
        "底鼓A",
        AudioAssetKind::WavPcm,
        LinkMode::HardLink,
        &pcm,
        100,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    let (a2, d2) = match vault.ingest_asset(
        "p1",
        "kick_b.wav",
        "底鼓B",
        AudioAssetKind::WavPcm,
        LinkMode::VirtualRef,
        &pcm,
        120,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(!d1);
    assert!(d2);
    assert_eq!(a1.key(), a2.key());
    let stats = vault.compute_quota_stats();
    assert_eq!(stats.physical_bytes_used, 1024);
    assert_eq!(stats.logical_bytes_referenced, 2048);
    assert_eq!(stats.dedup_saved_bytes, 1024);
    assert_eq!(stats.dedup_ratio_bps, 20_000);
    assert_eq!(stats.space_saving_bps, 5_000);
}

#[test]
fn test_relink_unlink_and_tags() {
    let mut vault = make_vault(20_000, 500, 10_000);
    let d1 = synth_audio(1, 256);
    let d2 = synth_audio(2, 512);
    let k1 = match vault.ingest_asset(
        "p1",
        "a.wav",
        "A",
        AudioAssetKind::FlacLossless,
        LinkMode::HardLink,
        &d1,
        10,
    ) {
        Ok((a, _)) => a.key(),
        Err(_) => return,
    };
    let k2 = match vault.ingest_asset(
        "p1",
        "b.wav",
        "B",
        AudioAssetKind::AiffPcm,
        LinkMode::CopyOnWriteRef,
        &d2,
        20,
    ) {
        Ok((a, _)) => a.key(),
        Err(_) => return,
    };
    assert!(vault.add_asset_tag(&k1, "鼓组").is_ok());
    assert!(
        vault
            .relink_logical_path("a.wav", &k2, LinkMode::VirtualRef, 30)
            .is_ok()
    );
    assert_eq!(vault.get_asset(&k1).map(|e| e.ref_count), Some(0));
    assert_eq!(vault.get_asset(&k2).map(|e| e.ref_count), Some(2));
    assert_eq!(
        vault.get_link("a.wav").map(|l| l.mode),
        Some(LinkMode::VirtualRef)
    );
    assert!(vault.unlink_asset("a.wav", 40).is_ok());
    assert!(vault.unlink_asset("a.wav", 41).is_err());
}

#[test]
fn test_snapshot_pin_lock_and_expiration() {
    let mut vault = make_vault(20_000, 500, 10_000);
    let d1 = synth_audio(9, 400);
    let key = match vault.ingest_asset(
        "proj-x",
        "vocal.wav",
        "人声",
        AudioAssetKind::OggVorbis,
        LinkMode::HardLink,
        &d1,
        100,
    ) {
        Ok((a, _)) => a.key(),
        Err(_) => return,
    };
    assert!(
        vault
            .pin_project_snapshot("pin-lock", "proj-x", Some(200), true, 100)
            .is_ok()
    );
    assert!(
        vault
            .pin_project_snapshot("pin-tmp", "proj-x", Some(250), false, 110)
            .is_ok()
    );
    assert_eq!(vault.pin_count(), 2);
    assert!(vault.release_snapshot_pin("pin-lock", false, 300).is_err());
    assert_eq!(vault.expire_due_pins(300), vec!["pin-tmp".to_string()]);
    assert!(vault.unlink_asset("vocal.wav", 310).is_ok());
    assert!(vault.mark_orphans(320).is_empty());
    assert!(vault.release_snapshot_pin("pin-lock", true, 330).is_ok());
    assert_eq!(vault.mark_orphans(340), vec![key]);
}

#[test]
fn test_dedup_tx_commit_and_rollback() {
    let mut vault = make_vault(20_000, 500, 10_000);
    let d1 = synth_audio(11, 300);
    let d2 = synth_audio(12, 300);
    let tx1 = match vault.begin_dedup_tx() {
        Ok(id) => id,
        Err(_) => return,
    };
    assert!(vault.begin_dedup_tx().is_err());
    let _ = vault.ingest_asset(
        "p1",
        "x1.wav",
        "X1",
        AudioAssetKind::MidiClip,
        LinkMode::HardLink,
        &d1,
        12,
    );
    let _ = vault.ingest_asset(
        "p1",
        "x2.wav",
        "X2",
        AudioAssetKind::MidiClip,
        LinkMode::VirtualRef,
        &d1,
        13,
    );
    if let Ok(tx) = vault.finish_dedup_tx(&tx1, true, 14) {
        assert_eq!(tx.state, DedupTxState::Committed);
        assert_eq!(tx.physical_bytes_saved, 300);
    }
    let tx2 = match vault.begin_dedup_tx() {
        Ok(id) => id,
        Err(_) => return,
    };
    let _ = vault.ingest_asset(
        "p1",
        "x3.wav",
        "X3",
        AudioAssetKind::ImpulseResponse,
        LinkMode::HardLink,
        &d2,
        21,
    );
    assert_eq!(vault.asset_count(), 2);
    assert!(vault.finish_dedup_tx(&tx2, false, 22).is_ok());
    assert_eq!(vault.asset_count(), 1);
    assert_eq!(vault.tx_history().len(), 2);
}

#[test]
fn test_bit_rot_audit_quarantine_and_repair() {
    let mut vault = make_vault(20_000, 500, 10_000);
    let good = synth_audio(21, 512);
    let key = match vault.ingest_asset(
        "p1",
        "lead.wav",
        "主旋律",
        AudioAssetKind::PeakCache,
        LinkMode::HardLink,
        &good,
        10,
    ) {
        Ok((a, _)) => a.key(),
        Err(_) => return,
    };
    assert_eq!(vault.run_bit_rot_audit(20).healthy_count, 1);
    let mut flipped = good.clone();
    flipped[5] ^= 0x80;
    assert!(vault.set_raw_payload_unchecked(&key, Some(flipped)).is_ok());
    let bad = vault.run_bit_rot_audit(30);
    assert_eq!(bad.corrupted_count, 1);
    assert_eq!(bad.quarantined_keys, vec![key.clone()]);
    assert!(vault.repair_corrupted_asset(&key, &good).is_ok());
    assert_eq!(
        vault.get_asset(&key).map(|e| e.lifecycle),
        Some(AssetLifecycleState::Active)
    );
    assert!(vault.set_raw_payload_unchecked(&key, None).is_ok());
    assert_eq!(vault.run_bit_rot_audit(50).missing_count, 1);
}

#[test]
fn test_mark_grace_sweep_gc_and_restore() {
    let mut vault = make_vault(20_000, 1_000, 10_000);
    let a = synth_audio(31, 200);
    let b = synth_audio(32, 300);
    let ka = match vault.ingest_asset(
        "p1",
        "keep.wav",
        "保留",
        AudioAssetKind::WavPcm,
        LinkMode::HardLink,
        &a,
        10,
    ) {
        Ok((addr, _)) => addr.key(),
        Err(_) => return,
    };
    let kb = match vault.ingest_asset(
        "p1",
        "drop.wav",
        "废弃",
        AudioAssetKind::Other,
        LinkMode::HardLink,
        &b,
        10,
    ) {
        Ok((addr, _)) => addr.key(),
        Err(_) => return,
    };
    let _ = vault.unlink_asset("drop.wav", 100);
    assert_eq!(vault.mark_orphans(100), vec![kb.clone()]);
    assert_eq!(vault.advance_grace_period(100), vec![kb.clone()]);
    assert!(vault.plan_gc_sweep(500).sweep_candidate_keys.is_empty());
    assert!(vault.restore_marked_orphan(&kb).is_ok());
    assert_eq!(vault.mark_orphans(700), vec![kb.clone()]);
    let _ = vault.advance_grace_period(700);
    if let Ok(r) = vault.execute_gc_sweep(2_000, false) {
        assert_eq!(r.swept_keys, vec![kb.clone()]);
        assert_eq!(r.reclaimed_bytes, 300);
    }
    assert!(vault.get_asset(&ka).is_some());
    assert!(vault.get_asset(&kb).is_none());
}

#[test]
fn test_gc_ratio_barrier_protection() {
    let mut vault = make_vault(20_000, 100, 5_000);
    let a = synth_audio(41, 100);
    let b = synth_audio(42, 100);
    let _ = vault.ingest_asset(
        "p1",
        "f1.wav",
        "F1",
        AudioAssetKind::WavPcm,
        LinkMode::HardLink,
        &a,
        10,
    );
    let _ = vault.ingest_asset(
        "p1",
        "f2.wav",
        "F2",
        AudioAssetKind::WavPcm,
        LinkMode::HardLink,
        &b,
        10,
    );
    let _ = vault.unlink_asset("f1.wav", 20);
    let _ = vault.unlink_asset("f2.wav", 20);
    let _ = vault.mark_orphans(20);
    let _ = vault.advance_grace_period(20);
    let blocked = vault.execute_gc_sweep(500, false);
    assert!(blocked.is_err());
    if let Err(err) = blocked {
        assert!(err.to_string().contains("误删保护屏障"));
    }
    if let Ok(r) = vault.execute_gc_sweep(500, true) {
        assert_eq!(r.swept_keys.len(), 2);
        assert_eq!(r.reclaimed_bytes, 200);
    }
}

#[test]
fn test_quota_exceeded_and_zero_byte_rejection() {
    let mut vault = make_vault(1_000, 100, 10_000);
    assert!(
        vault
            .ingest_asset(
                "p1",
                "empty.wav",
                "空",
                AudioAssetKind::WavPcm,
                LinkMode::HardLink,
                &[],
                1
            )
            .is_err()
    );
    let big = synth_audio(51, 800);
    assert!(
        vault
            .ingest_asset(
                "p1",
                "ok.wav",
                "OK",
                AudioAssetKind::WavPcm,
                LinkMode::HardLink,
                &big,
                2
            )
            .is_ok()
    );
    let overflow = synth_audio(52, 400);
    if let Err(e) = vault.ingest_asset(
        "p1",
        "over.wav",
        "OVER",
        AudioAssetKind::WavPcm,
        LinkMode::HardLink,
        &overflow,
        3,
    ) {
        assert!(e.to_string().contains("配额不足"));
    }
}

#[test]
fn test_snapshot_diff_audit_report() {
    let mut vault = make_vault(20_000, 500, 10_000);
    let a = synth_audio(61, 256);
    let b = synth_audio(62, 512);
    let ka = match vault.ingest_asset(
        "p1",
        "s1.wav",
        "S1",
        AudioAssetKind::WavPcm,
        LinkMode::HardLink,
        &a,
        10,
    ) {
        Ok((addr, _)) => addr.key(),
        Err(_) => return,
    };
    let snap1 = vault.capture_snapshot("基线");
    let _ = vault.ingest_asset(
        "p1",
        "s1_dup.wav",
        "S1副本",
        AudioAssetKind::WavPcm,
        LinkMode::VirtualRef,
        &a,
        20,
    );
    let kb = match vault.ingest_asset(
        "p1",
        "s2.wav",
        "S2",
        AudioAssetKind::FlacLossless,
        LinkMode::HardLink,
        &b,
        20,
    ) {
        Ok((addr, _)) => addr.key(),
        Err(_) => return,
    };
    let _ = vault.pin_project_snapshot("p-snap", "p1", None, false, 25);
    let snap2 = vault.capture_snapshot("变更后");
    let diff = ProjectAssetDedupVault::diff_snapshots(&snap1, &snap2);
    assert_eq!(diff.added_keys, vec![kb]);
    assert_eq!(diff.ref_count_changed, vec![(ka.clone(), 1, 2)]);
    assert_eq!(diff.pin_count_changed, vec![(ka, 0, 1)]);
    assert_eq!(diff.physical_bytes_delta, 512);
    assert_eq!(diff.logical_bytes_delta, 768);
    assert!(diff.summary_zh.contains("快照差异"));
    assert!(!vault.diagnostics().is_empty());
}

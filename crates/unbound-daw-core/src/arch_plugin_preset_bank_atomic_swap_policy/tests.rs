use super::*;
use std::collections::BTreeMap;

fn must_ok<T, E: core::fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(true, false, "操作应当成功但失败：{}", e);
            loop {}
        }
    }
}

fn must_err<T, E>(res: Result<T, E>) -> E {
    match res {
        Ok(_) => {
            assert_eq!(true, false, "操作应当失败但却返回成功");
            loop {}
        }
        Err(e) => e,
    }
}

fn sample_catalog_v2() -> ParameterSchemaCatalog {
    let mut cat = must_ok(ParameterSchemaCatalog::new(
        "com.unbound.synth.poly",
        SchemaVersion::new(2, 0, 0),
    ));
    must_ok(cat.register_parameter(
        "cutoff_hz",
        must_ok(ParameterConstraint::new(
            20.0, 20_000.0, 1_200.0, true, true,
        )),
    ));
    must_ok(cat.register_parameter(
        "resonance",
        must_ok(ParameterConstraint::new(0.0, 1.0, 0.25, true, false)),
    ));
    must_ok(cat.register_parameter(
        "drive_db",
        must_ok(ParameterConstraint::new(-12.0, 24.0, 0.0, false, true)),
    ));
    cat
}

fn sample_pipeline(policy: UnknownParameterPolicy) -> SchemaMigrationPipeline {
    let mut pipe = must_ok(SchemaMigrationPipeline::new(policy, 8));
    let rule_1_to_1_5 = must_ok(SchemaMigrationRule::new(
        SchemaVersion::new(1, 0, 0),
        SchemaVersion::new(1, 5, 0),
        "v1_to_v1_5_rename_cutoff",
        vec![
            ParameterMigrationOp::Rename {
                old_id: "filter_freq".into(),
                new_id: "cutoff_hz".into(),
            },
            ParameterMigrationOp::RemoveDeprecated {
                param_id: "legacy_warmth".into(),
            },
        ],
    ));
    let rule_1_5_to_2 = must_ok(SchemaMigrationRule::new(
        SchemaVersion::new(1, 5, 0),
        SchemaVersion::new(2, 0, 0),
        "v1_5_to_v2_rescale_resonance",
        vec![
            ParameterMigrationOp::LinearRescale {
                param_id: "resonance".into(),
                old_min: 0.0,
                old_max: 100.0,
                new_min: 0.0,
                new_max: 1.0,
            },
            ParameterMigrationOp::SetDefaultIfMissing {
                param_id: "drive_db".into(),
                default_value: 3.0,
            },
        ],
    ));
    pipe.register_rule(rule_1_to_1_5);
    pipe.register_rule(rule_1_5_to_2);
    pipe
}

fn build_init_snapshot() -> OfflinePresetSnapshot {
    let mut params = BTreeMap::new();
    params.insert("cutoff_hz".into(), 1_500.0);
    params.insert("resonance".into(), 0.3);
    params.insert("drive_db".into(), 1.5);
    must_ok(build_verified_snapshot(
        1,
        "factory_bank",
        0,
        "InitPad",
        "com.unbound.synth.poly",
        SchemaVersion::new(2, 0, 0),
        params,
        BTreeMap::new(),
    ))
}

fn build_coordinator(policy: UnknownParameterPolicy) -> PresetBankSwapCoordinator {
    let bank = must_ok(PresetBankManifest::new(
        "factory_bank",
        "com.unbound.synth.poly",
        SchemaVersion::new(2, 0, 0),
        16,
    ));
    let xfade = must_ok(CrossfadeWindowConfig::new(
        1.0,
        8_000,
        CrossfadeCurveKind::EqualPowerCosine,
        0.5,
        0.4,
    ));
    let guard = AudioThreadGuardConfig::strict_realtime(64, 512);
    let rollback = RollbackPolicyConfig::strict_default();
    must_ok(PresetBankSwapCoordinator::new(
        bank,
        sample_catalog_v2(),
        sample_pipeline(policy),
        build_init_snapshot(),
        xfade,
        guard,
        rollback,
    ))
}

#[test]
fn test_schema_version_and_digest_roundtrip() {
    let v1 = must_ok(SchemaVersion::parse_wire_string("1.2.3"));
    let v2 = SchemaVersion::new(2, 0, 0);
    assert!(v2.is_upgrade_from(&v1));
    assert_eq!(v1.to_wire_string(), "1.2.3");
    assert_eq!(format!("{}", v1), "1.2.3");

    let bad_ver = must_err(SchemaVersion::parse_wire_string("1.2"));
    assert!(bad_ver.to_string().contains("版本号非法"));

    let snap = build_init_snapshot();
    must_ok(snap.verify_integrity());
    assert_eq!(snap.parameter_value("cutoff_hz"), Some(1_500.0));

    let hex = snap.digest.to_hex_string();
    let parsed = must_ok(PresetIntegrityDigest::parse_hex_string(&hex));
    assert_eq!(parsed, snap.digest);

    let bad_hex = must_err(PresetIntegrityDigest::parse_hex_string("md5:1234:10"));
    assert!(bad_hex.to_string().contains("摘要格式无效"));
}

#[test]
fn test_offline_wire_codec_roundtrip_and_tamper_detection() {
    let mut snap = build_init_snapshot();
    let wire = OfflineWireCodec::encode_snapshot(&snap);
    let record = must_ok(OfflineWireCodec::decode_wire(&wire));
    assert_eq!(record.bank_id, "factory_bank");
    assert_eq!(record.slot_index, 0);
    must_ok(OfflineWireCodec::verify_wire_record_digest(&record));

    let tampered = wire.replace("1500.000000000000", "1600.000000000000");
    let tampered_rec = must_ok(OfflineWireCodec::decode_wire(&tampered));
    let err = must_err(OfflineWireCodec::verify_wire_record_digest(&tampered_rec));
    assert!(matches!(
        err,
        PresetSwapError::IntegrityDigestMismatch(_, _)
    ));
    assert!(err.to_string().contains("摘要不一致"));

    snap.params.insert("cutoff_hz".into(), 999.0);
    let snap_err = must_err(snap.verify_integrity());
    assert!(matches!(
        snap_err,
        PresetSwapError::IntegrityDigestMismatch(_, _)
    ));

    let dup_wire = format!("{}PARAM|cutoff_hz|1000.0|known\n", wire);
    let dup_err = must_err(OfflineWireCodec::decode_wire(&dup_wire));
    assert!(matches!(
        dup_err,
        PresetSwapError::CorruptedWirePayload(_, _)
    ));

    let empty_err = must_err(OfflineWireCodec::decode_wire(""));
    assert!(empty_err.to_string().contains("字节流为空"));
}

#[test]
fn test_multi_hop_migration_and_unknown_policies() {
    let mut legacy_params = BTreeMap::new();
    legacy_params.insert("filter_freq".into(), 25_000.0);
    legacy_params.insert("resonance".into(), 50.0);
    legacy_params.insert("legacy_warmth".into(), 0.8);
    legacy_params.insert("vendor_custom_x".into(), 42.0);
    let legacy_snap = must_ok(build_verified_snapshot(
        1,
        "factory_bank",
        2,
        "LegacyLead",
        "com.unbound.synth.poly",
        SchemaVersion::new(1, 0, 0),
        legacy_params,
        BTreeMap::new(),
    ));
    let wire = OfflineWireCodec::encode_snapshot(&legacy_snap);
    let rec = must_ok(OfflineWireCodec::decode_wire(&wire));
    let cat = sample_catalog_v2();

    let strict_pipe = sample_pipeline(UnknownParameterPolicy::StrictReject);
    let strict_err = must_err(strict_pipe.migrate_wire_record(&rec, &cat, 2));
    assert!(matches!(
        strict_err,
        PresetSwapError::UnknownParameterRejected(_)
    ));

    let drop_pipe = sample_pipeline(UnknownParameterPolicy::DropWithAudit);
    let (dropped_snap, drop_report) = must_ok(drop_pipe.migrate_wire_record(&rec, &cat, 2));
    assert_eq!(dropped_snap.parameter_value("cutoff_hz"), Some(20_000.0));
    assert_eq!(dropped_snap.parameter_value("resonance"), Some(0.5));
    assert_eq!(dropped_snap.parameter_value("drive_db"), Some(3.0));
    assert!(drop_report.unknown_dropped.contains("vendor_custom_x"));
    assert!(drop_report.clamped_params.contains("cutoff_hz"));
    assert_eq!(drop_report.applied_rules.len(), 2);

    let pass_pipe = sample_pipeline(UnknownParameterPolicy::PreservePassthrough);
    let (pass_snap, pass_report) = must_ok(pass_pipe.migrate_wire_record(&rec, &cat, 3));
    assert_eq!(
        pass_snap.preserved_unknowns.get("vendor_custom_x"),
        Some(&42.0)
    );
    assert!(pass_report.unknown_preserved.contains("vendor_custom_x"));
    must_ok(pass_snap.verify_integrity());

    let downgrade = must_err(
        pass_pipe.find_migration_path(SchemaVersion::new(2, 0, 0), SchemaVersion::new(1, 0, 0)),
    );
    assert!(matches!(
        downgrade,
        PresetSwapError::SchemaDowngradeRejected(_, _)
    ));

    let missing = must_err(
        pass_pipe.find_migration_path(SchemaVersion::new(1, 0, 0), SchemaVersion::new(3, 0, 0)),
    );
    assert!(matches!(
        missing,
        PresetSwapError::MissingMigrationStep(_, _)
    ));
}

#[test]
fn test_atomic_double_buffer_swap_and_audio_guard() {
    let mut chan = AtomicDoubleBufferChannel::new(build_init_snapshot());
    assert_eq!(chan.active_slot_index(), 0);
    assert_eq!(chan.back_slot_index(), 1);
    assert!(!chan.is_swap_pending());

    let mut p2 = BTreeMap::new();
    p2.insert("cutoff_hz".into(), 2_400.0);
    p2.insert("resonance".into(), 0.6);
    p2.insert("drive_db".into(), 4.0);
    let snap2 = must_ok(build_verified_snapshot(
        2,
        "factory_bank",
        1,
        "BrightSaw",
        "com.unbound.synth.poly",
        SchemaVersion::new(2, 0, 0),
        p2,
        BTreeMap::new(),
    ));

    chan.set_audio_reader_in_flight(true);
    let busy_err = must_err(chan.stage_back_buffer(snap2.clone(), 100));
    assert!(matches!(busy_err, PresetSwapError::BufferSlotBusy(1)));
    chan.set_audio_reader_in_flight(false);

    let staged = must_ok(chan.stage_back_buffer(snap2.clone(), 100));
    assert_eq!(staged, 1);
    assert!(chan.is_swap_pending());

    let second_busy = must_err(chan.stage_back_buffer(snap2, 110));
    assert!(matches!(second_busy, PresetSwapError::BufferSlotBusy(1)));

    let bad_guard = AudioThreadGuardConfig {
        max_params_per_block: 1,
        allow_dynamic_allocation: false,
        max_swap_latency_samples: 512,
    };
    let budget_err = must_err(chan.commit_on_audio_boundary(128, &bad_guard));
    assert!(matches!(
        budget_err,
        PresetSwapError::AudioThreadAllocationForbidden(_)
    ));

    let ok_guard = AudioThreadGuardConfig::strict_realtime(16, 512);
    let receipt = match must_ok(chan.commit_on_audio_boundary(164, &ok_guard)) {
        Some(r) => r,
        None => {
            assert_eq!(true, false, "应当返回有效提交回执");
            return;
        }
    };
    assert_eq!(receipt.committed_slot, 1);
    assert_eq!(receipt.previous_slot, 0);
    assert_eq!(receipt.committed_epoch, 2);
    assert_eq!(receipt.previous_epoch, 1);
    assert_eq!(receipt.latency_samples, 64);
    assert_eq!(chan.active_slot_index(), 1);
    assert_eq!(chan.commit_count(), 1);

    let (rb_slot, rb_epoch) = must_ok(chan.atomic_rollback_to_previous());
    assert_eq!(rb_slot, 0);
    assert_eq!(rb_epoch, 1);
    assert_eq!(chan.rollback_count(), 1);
}

#[test]
fn test_crossfade_curves_and_anti_pop_anomaly_detection() {
    let lin = must_ok(CrossfadeWindowConfig::new(
        1.0,
        8_000,
        CrossfadeCurveKind::Linear,
        0.8,
        0.5,
    ));
    assert_eq!(lin.window_samples(), 8);
    assert_eq!(lin.evaluate_gains(0.5), (0.5, 0.5));

    let eqp = must_ok(CrossfadeWindowConfig::new(
        1.0,
        8_000,
        CrossfadeCurveKind::EqualPowerCosine,
        0.8,
        0.5,
    ));
    let (g0, g1) = eqp.evaluate_gains(0.5);
    assert!(((g0 * g0 + g1 * g1) - 1.0).abs() < 1e-9);

    let scurve = must_ok(CrossfadeWindowConfig::new(
        1.0,
        8_000,
        CrossfadeCurveKind::SCurveSmoothstep,
        0.8,
        0.5,
    ));
    assert_eq!(scurve.evaluate_gains(0.0), (1.0, 0.0));
    assert_eq!(scurve.evaluate_gains(1.0), (0.0, 1.0));

    let bad_cfg = must_err(CrossfadeWindowConfig::new(
        0.1,
        48_000,
        CrossfadeCurveKind::Linear,
        0.5,
        0.5,
    ));
    assert!(matches!(
        bad_cfg,
        PresetSwapError::CrossfadeConfigOrBufferInvalid(_)
    ));

    let mut proc = CrossfadeWindowProcessor::new(lin);
    proc.arm(1, 2);
    assert!(proc.is_active());
    let old_buf = [0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.1];
    let new_buf = [0.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.2];
    let mut out_buf = [0.0; 8];
    let rep = must_ok(proc.process_block(&old_buf, &new_buf, &mut out_buf));
    assert!(rep.completed);
    assert!(!rep.anomaly_detected);
    assert!((out_buf[0] - 0.1).abs() < 1e-9);
    assert!((out_buf[7] - 0.2).abs() < 1e-9);

    let mut spike_buf = new_buf;
    spike_buf[3] = f64::NAN;
    proc.arm(2, 3);
    let bad_rep = must_ok(proc.process_block(&old_buf, &spike_buf, &mut out_buf));
    assert!(bad_rep.anomaly_detected);
    assert!(bad_rep.anomaly_reason_zh.is_some());

    let mut short_out = [0.0; 4];
    let len_err = must_err(proc.process_block(&old_buf, &new_buf, &mut short_out));
    assert!(matches!(
        len_err,
        PresetSwapError::CrossfadeConfigOrBufferInvalid(_)
    ));
}

#[test]
fn test_coordinator_end_to_end_swap_auto_rollback_and_quarantine() {
    let mut coord = build_coordinator(UnknownParameterPolicy::DropWithAudit);

    let mut p_v1 = BTreeMap::new();
    p_v1.insert("filter_freq".into(), 3_200.0);
    p_v1.insert("resonance".into(), 40.0);
    let snap_v1 = must_ok(build_verified_snapshot(
        1,
        "factory_bank",
        1,
        "WarmKeys",
        "com.unbound.synth.poly",
        SchemaVersion::new(1, 0, 0),
        p_v1,
        BTreeMap::new(),
    ));
    let wire_ok = OfflineWireCodec::encode_snapshot(&snap_v1);

    let stage = must_ok(coord.stage_wire_preset(&wire_ok, 1_000));
    assert_eq!(stage.staged_slot, 1);
    assert_eq!(stage.staged_epoch, 2);
    assert_eq!(
        coord.metrics().phase,
        SwapLifecyclePhase::PendingAudioCommit
    );

    let receipt = match must_ok(coord.commit_on_audio_boundary(1_064)) {
        Some(r) => r,
        None => {
            assert_eq!(true, false, "应当提交成功");
            return;
        }
    };
    assert_eq!(receipt.committed_epoch, 2);
    assert_eq!(coord.metrics().phase, SwapLifecyclePhase::Crossfading);

    let old_blk = [0.05; 8];
    let new_blk = [0.10; 8];
    let mut out_blk = [0.0; 8];
    let block_out = must_ok(coord.advance_audio_block(1_072, &old_blk, &new_blk, &mut out_blk));
    assert!(!block_out.auto_rolled_back);
    assert_eq!(block_out.active_epoch_after, 2);
    assert_eq!(coord.metrics().phase, SwapLifecyclePhase::Committed);

    let mut p_v2 = BTreeMap::new();
    p_v2.insert("cutoff_hz".into(), 5_000.0);
    p_v2.insert("resonance".into(), 0.75);
    let snap_v2 = must_ok(build_verified_snapshot(
        1,
        "factory_bank",
        3,
        "SpikyLead",
        "com.unbound.synth.poly",
        SchemaVersion::new(2, 0, 0),
        p_v2,
        BTreeMap::new(),
    ));
    let wire_v2 = OfflineWireCodec::encode_snapshot(&snap_v2);
    must_ok(coord.stage_wire_preset(&wire_v2, 2_000));
    must_ok(coord.commit_on_audio_boundary(2_064));

    let bad_new_blk = [0.0, 0.95, -0.95, 0.95, -0.95, 0.0, 0.0, 0.0];
    let rb_out = must_ok(coord.advance_audio_block(2_072, &old_blk, &bad_new_blk, &mut out_blk));
    assert!(rb_out.auto_rolled_back);
    assert_eq!(rb_out.active_epoch_after, 2);
    assert_eq!(coord.metrics().phase, SwapLifecyclePhase::RolledBack);
    assert_eq!(coord.metrics().total_rollbacks, 1);

    let tampered_slot3 = wire_v2.replace("5000.000000000000", "5100.000000000000");
    let err_tamper = must_err(coord.stage_wire_preset(&tampered_slot3, 3_000));
    assert!(matches!(
        err_tamper,
        PresetSwapError::IntegrityDigestMismatch(_, _)
    ));
    assert_eq!(
        coord.bank().slot_status(3),
        PresetBankSlotStatus::Quarantined
    );
    assert_eq!(coord.metrics().quarantined_slots, 1);

    let blocked = must_err(coord.stage_wire_preset(&wire_v2, 3_100));
    assert!(matches!(blocked, PresetSwapError::SlotQuarantined(_, 3, _)));

    assert!(coord.clear_slot_quarantine(3));
    assert_eq!(coord.bank().slot_status(3), PresetBankSlotStatus::Loaded);
    must_ok(coord.stage_wire_preset(&wire_v2, 3_200));

    let manual_epoch =
        must_ok(coord.trigger_manual_rollback(3_210, RollbackReason::ManualAbortRequested));
    assert_eq!(manual_epoch, 2);
    assert!(!coord.audit_log().is_empty());
    assert_eq!(must_ok(coord.bank().verify_all_digests()), 3);
    assert!(coord.bank().get_snapshot(0).is_ok());
    assert!(coord.bank().get_snapshot(99).is_err());
    assert!(coord.channel().active_snapshot().is_some());
}

#[test]
fn test_latency_budget_exceeded_and_dc_offset_auto_rollback() {
    let mut coord = build_coordinator(UnknownParameterPolicy::PreservePassthrough);
    let mut params = BTreeMap::new();
    params.insert("cutoff_hz".into(), 4_000.0);
    params.insert("resonance".into(), 0.45);
    params.insert("drive_db".into(), 2.0);
    let snap = must_ok(build_verified_snapshot(
        1,
        "factory_bank",
        4,
        "HighBias",
        "com.unbound.synth.poly",
        SchemaVersion::new(2, 0, 0),
        params,
        BTreeMap::new(),
    ));
    let wire = OfflineWireCodec::encode_snapshot(&snap);

    must_ok(coord.stage_wire_preset(&wire, 100));
    let late_err = must_err(coord.commit_on_audio_boundary(900));
    assert!(matches!(
        late_err,
        PresetSwapError::AudioThreadAllocationForbidden(_)
    ));
    assert_eq!(coord.metrics().phase, SwapLifecyclePhase::RolledBack);

    must_ok(coord.stage_wire_preset(&wire, 1_000));
    must_ok(coord.commit_on_audio_boundary(1_100));
    let old_blk = [0.0; 8];
    let dc_blk = [0.95; 8];
    let mut out_blk = [0.0; 8];
    let res = must_ok(coord.advance_audio_block(1_108, &old_blk, &dc_blk, &mut out_blk));
    assert!(res.auto_rolled_back);
    assert_eq!(res.active_epoch_after, 1);
    assert_eq!(coord.metrics().phase, SwapLifecyclePhase::RolledBack);
}

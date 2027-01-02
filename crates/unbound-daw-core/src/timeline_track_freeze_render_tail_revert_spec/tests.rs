use super::*;

fn sample_sha256(ch: char) -> String {
    std::iter::repeat_n(ch, 64).collect()
}

fn sample_plugins() -> BTreeMap<u32, PluginSlotSnapshot> {
    let mut p0_params = BTreeMap::new();
    p0_params.insert(1, 0.75_f64.to_bits());
    p0_params.insert(2, 120.0_f64.to_bits());
    let mut p1_params = BTreeMap::new();
    p1_params.insert(10, 0.35_f64.to_bits());

    let mut map = BTreeMap::new();
    map.insert(
        0,
        PluginSlotSnapshot {
            instance_id: PluginInstanceId(100),
            slot_index: 0,
            plugin_code: "ub.eq.pro".to_string(),
            state_checksum_hex: sample_sha256('a'),
            bypass_state: PluginBypassState::Active,
            latency_samples: 128,
            parameters: p0_params,
        },
    );
    map.insert(
        1,
        PluginSlotSnapshot {
            instance_id: PluginInstanceId(101),
            slot_index: 1,
            plugin_code: "ub.reverb.hall".to_string(),
            state_checksum_hex: sample_sha256('b'),
            bypass_state: PluginBypassState::BypassedByUser,
            latency_samples: 512,
            parameters: p1_params,
        },
    );
    map
}

fn sample_sends() -> BTreeMap<u64, SendRouteSnapshot> {
    let mut sends = BTreeMap::new();
    sends.insert(
        1,
        SendRouteSnapshot {
            send_id: 1,
            destination_bus_id: 90,
            gain_mdbfs: -6_000,
            pre_fader: false,
            muted: false,
        },
    );
    sends
}

#[test]
fn tail_render_plan_covers_fixed_auto_and_loop_policies() {
    let fixed = compute_tail_render_plan(
        48_000,
        2,
        480_000,
        TailRenderPolicy::FixedTailSeconds { tail_ms: 2_500 },
        0,
    );
    assert_eq!(fixed.as_ref().map(|p| p.tail_frames), Ok(120_000));
    assert_eq!(fixed.as_ref().map(|p| p.total_frames), Ok(600_000));

    let auto = compute_tail_render_plan(
        48_000,
        2,
        480_000,
        TailRenderPolicy::AutoSilenceThreshold {
            threshold_mdbfs: -72_000,
            max_tail_ms: 5_000,
            hold_ms: 500,
        },
        3_000,
    );
    assert_eq!(auto.as_ref().map(|p| p.effective_tail_ms), Ok(3_500));

    let clamped = compute_tail_render_plan(
        48_000,
        2,
        480_000,
        TailRenderPolicy::AutoSilenceThreshold {
            threshold_mdbfs: -72_000,
            max_tail_ms: 5_000,
            hold_ms: 500,
        },
        9_000,
    );
    assert_eq!(clamped.as_ref().map(|p| p.effective_tail_ms), Ok(5_000));

    let loop_wrap =
        compute_tail_render_plan(48_000, 2, 480_000, TailRenderPolicy::LoopWrappedTail, 4_000);
    assert_eq!(loop_wrap.as_ref().map(|p| p.tail_frames), Ok(0));
}

#[test]
fn tail_render_plan_rejects_invalid_inputs_in_chinese() {
    let err_sr = compute_tail_render_plan(1_000, 2, 480, TailRenderPolicy::LoopWrappedTail, 0);
    assert!(matches!(
        err_sr,
        Err(FreezeSpecError::InvalidSampleRate(1_000))
    ));
    if let Err(e) = err_sr {
        assert!(e.to_string().contains("采样率"));
    }

    let err_ch = compute_tail_render_plan(48_000, 0, 480, TailRenderPolicy::LoopWrappedTail, 0);
    assert!(matches!(
        err_ch,
        Err(FreezeSpecError::InvalidChannelCount(0))
    ));

    let err_frames = compute_tail_render_plan(48_000, 2, 0, TailRenderPolicy::LoopWrappedTail, 0);
    assert!(matches!(
        err_frames,
        Err(FreezeSpecError::InvalidContentFrames)
    ));

    let err_tail = compute_tail_render_plan(
        48_000,
        2,
        480,
        TailRenderPolicy::FixedTailSeconds { tail_ms: 99_000 },
        0,
    );
    assert!(matches!(
        err_tail,
        Err(FreezeSpecError::InvalidTailDuration { .. })
    ));

    let err_thresh = compute_tail_render_plan(
        48_000,
        2,
        480,
        TailRenderPolicy::AutoSilenceThreshold {
            threshold_mdbfs: 100,
            max_tail_ms: 1_000,
            hold_ms: 100,
        },
        500,
    );
    assert!(matches!(
        err_thresh,
        Err(FreezeSpecError::InvalidThresholdMdbfs(100))
    ));
}

#[test]
fn freeze_and_unfreeze_restore_exact_plugin_chain_and_bypass() {
    let mut ledger = FreezeAuditLedger::new();
    let tid = FreezeTrackId(7);
    let plugins = sample_plugins();
    let sends = sample_sends();
    assert_eq!(
        ledger.register_track(tid, "主唱轨道".to_string(), plugins.clone(), sends.clone()),
        Ok(())
    );
    let initial_pdc = ledger.tracks.get(&tid).map(|r| r.live_pdc_samples);
    assert_eq!(initial_pdc, Some(128));

    let snap = ledger.begin_freeze(tid, 1, FreezeScope::PostFaderIncludeSends);
    assert!(snap.is_ok());

    let plan = ledger.schedule_tail_render(
        tid,
        48_000,
        2,
        240_000,
        TailRenderPolicy::FixedTailSeconds { tail_ms: 4_000 },
        0,
    );
    assert_eq!(plan.as_ref().map(|p| p.tail_frames), Ok(192_000));

    let hex = sample_sha256('f');
    let manifest = ledger.commit_freeze(tid, hex.clone(), -1_200);
    assert!(manifest.is_ok());

    let frozen_record = ledger.tracks.get(&tid);
    assert_eq!(
        frozen_record.map(|r| r.phase),
        Some(FreezeLifecyclePhase::Frozen)
    );
    assert_eq!(frozen_record.map(|r| r.live_pdc_samples), Some(0));
    assert_eq!(
        frozen_record
            .and_then(|r| r.live_plugins.get(&0))
            .map(|p| p.bypass_state),
        Some(PluginBypassState::OfflineByFreeze)
    );
    assert_eq!(
        frozen_record
            .and_then(|r| r.live_sends.get(&1))
            .map(|s| s.muted),
        Some(true)
    );

    let report = ledger.unfreeze_track(
        tid,
        Some(&hex),
        UnfreezeConflictResolution::RestoreOriginalChain,
    );
    assert_eq!(
        report,
        Ok(UnfreezeVerificationReport {
            track_id: tid,
            restored_plugin_count: 2,
            restored_send_count: 1,
            restored_pdc_samples: 128,
            exact_param_match: true,
            exact_bypass_match: true,
            sha256_verified: true,
            kept_frozen_render_copy: false,
        })
    );

    let after = ledger.tracks.get(&tid);
    assert_eq!(after.map(|r| &r.live_plugins), Some(&plugins));
    assert_eq!(after.map(|r| &r.live_sends), Some(&sends));
    assert_eq!(after.map(|r| r.live_pdc_samples), Some(128));
}

#[test]
fn rollback_freeze_restores_live_state_cleanly() {
    let mut ledger = FreezeAuditLedger::new();
    let tid = FreezeTrackId(9);
    let plugins = sample_plugins();
    let sends = sample_sends();
    assert_eq!(
        ledger.register_track(tid, "钢琴总线".to_string(), plugins.clone(), sends.clone()),
        Ok(())
    );
    assert!(
        ledger
            .begin_freeze(tid, 1, FreezeScope::PreFaderInserts)
            .is_ok()
    );
    assert!(
        ledger
            .schedule_tail_render(
                tid,
                48_000,
                2,
                100_000,
                TailRenderPolicy::LoopWrappedTail,
                0
            )
            .is_ok()
    );
    assert_eq!(ledger.rollback_freeze(tid), Ok(()));

    let rec = ledger.tracks.get(&tid);
    assert_eq!(rec.map(|r| r.phase), Some(FreezeLifecyclePhase::Unfrozen));
    assert_eq!(rec.map(|r| &r.live_plugins), Some(&plugins));
    assert_eq!(rec.map(|r| &r.live_sends), Some(&sends));
    assert_eq!(rec.map(|r| r.live_pdc_samples), Some(128));
}

#[test]
fn modified_frozen_audio_respects_conflict_resolution() {
    let mut ledger = FreezeAuditLedger::new();
    let tid = FreezeTrackId(12);
    assert_eq!(
        ledger.register_track(tid, "合成器".to_string(), sample_plugins(), sample_sends()),
        Ok(())
    );
    assert!(
        ledger
            .begin_freeze(tid, 1, FreezeScope::InstrumentOnly)
            .is_ok()
    );
    assert!(
        ledger
            .schedule_tail_render(tid, 48_000, 2, 96_000, TailRenderPolicy::LoopWrappedTail, 0)
            .is_ok()
    );
    let hex = sample_sha256('c');
    assert!(ledger.commit_freeze(tid, hex.clone(), -3_000).is_ok());
    assert_eq!(ledger.mark_frozen_audio_modified(tid), Ok(()));

    let blocked = ledger.unfreeze_track(tid, Some(&hex), UnfreezeConflictResolution::AbortUnfreeze);
    assert!(matches!(
        blocked,
        Err(FreezeSpecError::UnfreezeBlockedByModifiedFrozenAudio(t)) if t == tid
    ));

    let bad_hex = sample_sha256('d');
    let mismatch = ledger.unfreeze_track(
        tid,
        Some(&bad_hex),
        UnfreezeConflictResolution::RestoreOriginalChain,
    );
    assert!(matches!(
        mismatch,
        Err(FreezeSpecError::ChecksumMismatch { .. })
    ));

    let kept = ledger.unfreeze_track(
        tid,
        Some(&hex),
        UnfreezeConflictResolution::KeepFrozenRenderAsClip,
    );
    assert_eq!(kept.as_ref().map(|r| r.kept_frozen_render_copy), Ok(true));
}

#[test]
fn canonical_f64_bits_normalizes_negative_zero_and_rejects_nan() {
    assert_eq!(canonical_f64_bits(-0.0), Ok(0.0_f64.to_bits()));
    assert_eq!(
        canonical_f64_bits(f64::NAN),
        Err(FreezeSpecError::NonFiniteParameter)
    );
    assert_eq!(
        canonical_f64_bits(f64::INFINITY),
        Err(FreezeSpecError::NonFiniteParameter)
    );
}

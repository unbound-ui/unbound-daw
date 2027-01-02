use super::{
    AudioBlockIndex, CrossfadeCurve, HotReloadPhase, HotReloadSpecError, InstanceRevision,
    ParameterSnapshot, PluginAudioFormat, PluginHotReloadCoordinator, PluginSlotId,
    ShadowPrewarmPolicy,
};
use std::collections::BTreeMap;

fn standard_format() -> PluginAudioFormat {
    PluginAudioFormat {
        sample_rate_hz: 48_000,
        block_size_frames: 64,
        input_channels: 2,
        output_channels: 2,
        latency_samples: 128,
    }
}

fn standard_snapshot(revision: u64) -> ParameterSnapshot {
    let mut params = BTreeMap::new();
    params.insert("cutoff".to_string(), 0.42);
    params.insert("drive".to_string(), 0.15);
    params.insert("mix".to_string(), 1.0);
    match ParameterSnapshot::from_params(InstanceRevision(revision), params) {
        Ok(snap) => snap,
        Err(err) => {
            assert!(false, "构造标准参数快照失败：{}", err);
            ParameterSnapshot {
                revision: InstanceRevision(revision),
                state_checksum: 0,
                normalized_params: BTreeMap::new(),
            }
        }
    }
}

fn build_coordinator(policy: ShadowPrewarmPolicy) -> PluginHotReloadCoordinator {
    match PluginHotReloadCoordinator::new(
        PluginSlotId(72),
        InstanceRevision(1),
        standard_format(),
        standard_snapshot(1),
        policy,
    ) {
        Ok(coord) => coord,
        Err(err) => {
            assert!(false, "初始化协调器失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn test_crossfade_curve_endpoints_and_energy_properties() {
    let (l0_old, l0_new) = CrossfadeCurve::Linear.gains(0.0);
    let (l1_old, l1_new) = CrossfadeCurve::Linear.gains(1.0);
    assert!((l0_old - 1.0).abs() < 1e-12 && l0_new.abs() < 1e-12);
    assert!(l1_old.abs() < 1e-12 && (l1_new - 1.0).abs() < 1e-12);

    let (ep_old, ep_new) = CrossfadeCurve::EqualPowerSineCosine.gains(0.5);
    let power_sum = ep_old * ep_old + ep_new * ep_new;
    assert!((power_sum - 1.0).abs() < 1e-12);

    let (h0_old, h0_new) = CrossfadeCurve::HannWindow.gains(0.0);
    let (hm_old, hm_new) = CrossfadeCurve::HannWindow.gains(0.5);
    let (h1_old, h1_new) = CrossfadeCurve::HannWindow.gains(1.0);
    assert!((h0_old - 1.0).abs() < 1e-12 && h0_new.abs() < 1e-12);
    assert!((hm_old - 0.5).abs() < 1e-12 && (hm_new - 0.5).abs() < 1e-12);
    assert!(h1_old.abs() < 1e-12 && (h1_new - 1.0).abs() < 1e-12);

    assert_eq!(CrossfadeCurve::Linear.label_zh(), "线性淡变");
    assert_eq!(
        CrossfadeCurve::EqualPowerSineCosine.label_zh(),
        "等功率正弦余弦淡变"
    );
    assert_eq!(CrossfadeCurve::HannWindow.label_zh(), "汉宁窗平滑淡变");
}

#[test]
fn test_policy_and_format_validation_errors_in_chinese() {
    let mut bad_policy = ShadowPrewarmPolicy::default();
    bad_policy.min_prewarm_blocks = 0;
    let err = bad_policy.validate();
    assert!(matches!(err, Err(HotReloadSpecError::InvalidPolicy(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("最小预热音频块数"));
    }

    let mut bad_policy_2 = ShadowPrewarmPolicy::default();
    bad_policy_2.crossfade_frames = 4;
    let err2 = bad_policy_2.validate();
    assert!(matches!(err2, Err(HotReloadSpecError::InvalidPolicy(_))));

    let mut bad_format = standard_format();
    bad_format.sample_rate_hz = 1_000;
    let fmt_err = bad_format.validate();
    assert!(matches!(
        fmt_err,
        Err(HotReloadSpecError::InvalidAudioFormat(_))
    ));
    if let Err(e) = fmt_err {
        assert!(e.to_string().contains("采样率"));
    }
}

#[test]
fn test_parameter_snapshot_checksum_and_diff() {
    let snap_a = standard_snapshot(1);
    assert!(snap_a.validate().is_ok());

    let mut tampered = snap_a.clone();
    tampered.state_checksum = tampered.state_checksum.wrapping_add(1);
    let err = tampered.validate();
    assert!(matches!(
        err,
        Err(HotReloadSpecError::InvalidParameterSnapshot(_))
    ));

    let mut params_b = BTreeMap::new();
    params_b.insert("cutoff".to_string(), 0.75);
    params_b.insert("drive".to_string(), 0.15);
    params_b.insert("resonance".to_string(), 0.30);
    let snap_b = match ParameterSnapshot::from_params(InstanceRevision(2), params_b) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "不应构造失败：{}", err);
            return;
        }
    };
    let diff = snap_a.diff_keys(&snap_b);
    assert_eq!(diff.len(), 3);
    assert!(diff.contains("cutoff"));
    assert!(diff.contains("mix"));
    assert!(diff.contains("resonance"));

    let mut out_of_range = BTreeMap::new();
    out_of_range.insert("gain".to_string(), 1.5);
    assert!(matches!(
        ParameterSnapshot::from_params(InstanceRevision(3), out_of_range),
        Err(HotReloadSpecError::InvalidParameterSnapshot(_))
    ));
}

#[test]
fn test_compatibility_checks_reject_mismatch_and_latency_jump() {
    let mut coord = build_coordinator(ShadowPrewarmPolicy::default());

    let non_mono = coord.begin_reload(InstanceRevision(1), standard_format(), standard_snapshot(1));
    assert!(matches!(
        non_mono,
        Err(HotReloadSpecError::NonMonotonicRevision {
            active: 1,
            candidate: 1
        })
    ));

    let mut wrong_sr = standard_format();
    wrong_sr.sample_rate_hz = 96_000;
    assert!(matches!(
        coord.begin_reload(InstanceRevision(2), wrong_sr, standard_snapshot(2)),
        Err(HotReloadSpecError::SampleRateMismatch {
            active_hz: 48_000,
            shadow_hz: 96_000
        })
    ));

    let mut wrong_ch = standard_format();
    wrong_ch.output_channels = 4;
    assert!(matches!(
        coord.begin_reload(InstanceRevision(2), wrong_ch, standard_snapshot(2)),
        Err(HotReloadSpecError::IncompatibleChannelLayout {
            active_in: 2,
            active_out: 2,
            shadow_in: 2,
            shadow_out: 4
        })
    ));

    let mut latency_jump = standard_format();
    latency_jump.latency_samples = 256;
    assert!(matches!(
        coord.begin_reload(InstanceRevision(2), latency_jump, standard_snapshot(2)),
        Err(HotReloadSpecError::LatencyDeltaExceeded {
            delta_samples: 128,
            max_allowed: 0
        })
    ));
}

#[test]
fn test_full_cross_block_atomic_swap_and_deferred_reclaim() {
    let mut policy = ShadowPrewarmPolicy::default();
    policy.min_prewarm_blocks = 2;
    policy.crossfade_frames = 160;
    policy.crossfade_curve = CrossfadeCurve::HannWindow;
    policy.retire_drain_blocks = 3;

    let mut coord = build_coordinator(policy);
    assert_eq!(coord.slot_id(), PluginSlotId(72));
    assert_eq!(coord.active_revision(), InstanceRevision(1));
    assert_eq!(coord.phase(), HotReloadPhase::Idle);

    assert!(
        coord
            .begin_reload(InstanceRevision(2), standard_format(), standard_snapshot(2))
            .is_ok()
    );
    assert_eq!(coord.phase(), HotReloadPhase::StagingCandidate);
    assert!(coord.shadow().is_some());

    let diff = coord.hydrate_shadow_state();
    assert!(diff.is_ok());
    assert_eq!(coord.phase(), HotReloadPhase::PrewarmingShadow);

    let p1 = coord.record_prewarm_block(0.01, 0.5, false, 0.005);
    assert_eq!(p1, Ok(HotReloadPhase::PrewarmingShadow));
    let p2 = coord.record_prewarm_block(0.002, 0.45, false, 0.005);
    assert_eq!(p2, Ok(HotReloadPhase::ArmedForBoundary));

    let old_blk = vec![0.2_f64; 128];
    let new_blk = vec![0.8_f64; 128];
    let mut out1 = vec![0.0_f64; 128];
    let mut out2 = vec![0.0_f64; 128];
    let mut out3 = vec![0.0_f64; 128];

    let o1 = coord.process_audio_block(AudioBlockIndex(100), &old_blk, &new_blk, &mut out1);
    assert!(o1.is_ok());
    if let Ok(outcome) = o1 {
        assert_eq!(outcome.phase_after, HotReloadPhase::Crossfading);
        assert_eq!(outcome.faded_frames_this_block, 64);
        assert_eq!(outcome.remaining_fade_frames, 96);
        assert_eq!(outcome.committed_revision, None);
    }
    assert!(coord.swap_gate().is_some());

    let o2 = coord.process_audio_block(AudioBlockIndex(101), &old_blk, &new_blk, &mut out2);
    assert!(o2.is_ok());
    if let Ok(outcome) = o2 {
        assert_eq!(outcome.phase_after, HotReloadPhase::Crossfading);
        assert_eq!(outcome.faded_frames_this_block, 64);
        assert_eq!(outcome.remaining_fade_frames, 32);
        assert_eq!(outcome.committed_revision, None);
    }

    let o3 = coord.process_audio_block(AudioBlockIndex(102), &old_blk, &new_blk, &mut out3);
    assert!(o3.is_ok());
    if let Ok(outcome) = o3 {
        assert_eq!(outcome.phase_after, HotReloadPhase::Committed);
        assert_eq!(outcome.faded_frames_this_block, 32);
        assert_eq!(outcome.remaining_fade_frames, 0);
        assert_eq!(outcome.committed_revision, Some(InstanceRevision(2)));
    }
    assert_eq!(coord.active_revision(), InstanceRevision(2));
    assert_eq!(coord.retired_queue().len(), 1);
    assert!((out3[127] - 0.8).abs() < 1e-12);

    let early = coord.reclaim_retired_instances(AudioBlockIndex(104));
    assert!(early.is_empty());
    let reclaimed = coord.reclaim_retired_instances(AudioBlockIndex(105));
    assert_eq!(reclaimed.len(), 1);
    assert_eq!(reclaimed[0].revision, InstanceRevision(1));
    assert!(reclaimed[0].reclaimed);
    assert!(!coord.audit_log().is_empty());
}

#[test]
fn test_click_free_audit_passes_on_smooth_crossfade_and_flags_step_click() {
    let mut policy = ShadowPrewarmPolicy::default();
    policy.min_prewarm_blocks = 1;
    policy.crossfade_frames = 64;
    policy.max_step_discontinuity = 0.04;
    policy.max_dc_offset_delta = 0.5;

    let mut coord = build_coordinator(policy);
    assert!(
        coord
            .begin_reload(InstanceRevision(2), standard_format(), standard_snapshot(2))
            .is_ok()
    );
    assert!(coord.hydrate_shadow_state().is_ok());
    assert_eq!(
        coord.record_prewarm_block(0.001, 0.5, false, 0.01),
        Ok(HotReloadPhase::ArmedForBoundary)
    );

    let old_blk = vec![0.0_f64; 128];
    let new_blk = vec![0.5_f64; 128];
    let mut out_blk = vec![0.0_f64; 128];
    assert!(
        coord
            .process_audio_block(AudioBlockIndex(10), &old_blk, &new_blk, &mut out_blk)
            .is_ok()
    );

    let left_channel: Vec<f64> = out_blk.iter().step_by(2).copied().collect();
    let pre_tail = vec![0.0_f64; 16];
    let smooth_report = coord.audit_waveform_continuity(&pre_tail, &left_channel);
    assert!(smooth_report.passed);
    assert_eq!(smooth_report.non_finite_count, 0);
    assert!(smooth_report.max_sample_step <= 0.04);
    assert!(smooth_report.boundary_step < 0.01);

    let hard_cut = vec![0.5_f64; 64];
    let click_report = coord.audit_waveform_continuity(&pre_tail, &hard_cut);
    assert!(!click_report.passed);
    assert!((click_report.boundary_step - 0.5).abs() < 1e-12);
    assert!(
        click_report
            .diagnostics
            .iter()
            .any(|msg| msg.contains("爆音风险"))
    );
}

#[test]
fn test_prewarm_numerical_fault_blocks_revision_and_rolls_back() {
    let mut coord = build_coordinator(ShadowPrewarmPolicy::default());
    assert!(
        coord
            .begin_reload(InstanceRevision(2), standard_format(), standard_snapshot(2))
            .is_ok()
    );
    assert!(coord.hydrate_shadow_state().is_ok());

    let fault = coord.record_prewarm_block(0.01, f64::NAN, true, 0.005);
    assert_eq!(
        fault,
        Err(HotReloadSpecError::PrewarmNumericalFault { block_number: 1 })
    );
    assert_eq!(coord.phase(), HotReloadPhase::RolledBack);
    assert_eq!(coord.active_revision(), InstanceRevision(1));
    assert!(coord.blocked_revisions().contains(&2));

    assert!(coord.acknowledge_rollback().is_ok());
    assert_eq!(coord.phase(), HotReloadPhase::Idle);

    let retry_blocked =
        coord.begin_reload(InstanceRevision(2), standard_format(), standard_snapshot(2));
    assert_eq!(
        retry_blocked,
        Err(HotReloadSpecError::RevisionBlocked { revision: 2 })
    );
}

#[test]
fn test_prewarm_timeout_triggers_rollback_and_blocks_candidate() {
    let mut policy = ShadowPrewarmPolicy::default();
    policy.min_prewarm_blocks = 2;
    policy.max_prewarm_blocks = 3;

    let mut coord = build_coordinator(policy);
    assert!(
        coord
            .begin_reload(InstanceRevision(2), standard_format(), standard_snapshot(2))
            .is_ok()
    );
    assert!(coord.hydrate_shadow_state().is_ok());

    assert_eq!(
        coord.record_prewarm_block(0.2, 0.3, false, 0.01),
        Ok(HotReloadPhase::PrewarmingShadow)
    );
    assert_eq!(
        coord.record_prewarm_block(0.15, 0.3, false, 0.01),
        Ok(HotReloadPhase::PrewarmingShadow)
    );
    let timeout = coord.record_prewarm_block(0.12, 0.3, false, 0.01);
    assert_eq!(
        timeout,
        Err(HotReloadSpecError::PrewarmTimeout {
            elapsed_blocks: 3,
            max_blocks: 3
        })
    );
    assert_eq!(coord.phase(), HotReloadPhase::RolledBack);
    assert!(coord.blocked_revisions().contains(&2));
}

#[test]
fn test_state_checksum_mismatch_rolls_back_when_strict_policy_enabled() {
    let mut coord = build_coordinator(ShadowPrewarmPolicy::default());
    let mut altered_params = BTreeMap::new();
    altered_params.insert("cutoff".to_string(), 0.99);
    altered_params.insert("drive".to_string(), 0.15);
    altered_params.insert("mix".to_string(), 1.0);
    let altered_snap = match ParameterSnapshot::from_params(InstanceRevision(2), altered_params) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "不应构造失败：{}", err);
            return;
        }
    };
    assert!(
        coord
            .begin_reload(InstanceRevision(2), standard_format(), altered_snap)
            .is_ok()
    );

    let err = coord.hydrate_shadow_state();
    assert!(matches!(
        err,
        Err(HotReloadSpecError::StateChecksumMismatch { .. })
    ));
    assert_eq!(coord.phase(), HotReloadPhase::RolledBack);
    assert!(coord.blocked_revisions().contains(&2));
}

#[test]
fn test_manual_abort_and_buffer_length_mismatch_protection() {
    let mut coord = build_coordinator(ShadowPrewarmPolicy::default());
    assert!(
        coord
            .begin_reload(InstanceRevision(3), standard_format(), standard_snapshot(3))
            .is_ok()
    );
    assert!(
        coord
            .abort_and_rollback("用户主动取消本次插件热更新")
            .is_ok()
    );
    assert_eq!(coord.phase(), HotReloadPhase::RolledBack);
    assert!(!coord.blocked_revisions().contains(&3));
    assert!(coord.acknowledge_rollback().is_ok());

    assert!(
        coord
            .begin_reload(InstanceRevision(3), standard_format(), standard_snapshot(3))
            .is_ok()
    );
    assert!(coord.hydrate_shadow_state().is_ok());
    let _ = coord.record_prewarm_block(0.001, 0.2, false, 0.01);
    let _ = coord.record_prewarm_block(0.001, 0.2, false, 0.01);
    assert_eq!(
        coord.record_prewarm_block(0.001, 0.2, false, 0.01),
        Ok(HotReloadPhase::ArmedForBoundary)
    );

    let short_old = vec![0.0_f64; 32];
    let new_blk = vec![0.0_f64; 128];
    let mut out_blk = vec![0.0_f64; 128];
    let err = coord.process_audio_block(AudioBlockIndex(50), &short_old, &new_blk, &mut out_blk);
    assert_eq!(
        err,
        Err(HotReloadSpecError::BufferLengthMismatch {
            required_samples: 128,
            old_len: 32,
            new_len: 128,
            out_len: 128
        })
    );
    assert_eq!(coord.active_format().output_sample_count(), 128);
    assert_eq!(coord.active_snapshot().revision, InstanceRevision(1));
    assert!(coord.policy().require_zero_alloc_audio_thread);
}

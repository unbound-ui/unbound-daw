use super::{
    BypassMode, BypassToggleRequest, CrossfadeCurve, DelayLineState, DeltaHoldPolicy,
    DriftReconciliationPolicy, GlitchRiskLevel, PdcBypassConfig, PdcBypassDeltaError,
    PdcBypassEngine, PluginSlotDescriptor, RouteKind, TrackKind, TransportState,
    evaluate_crossfade_gains,
};

fn build_parallel_mix_engine() -> Result<PdcBypassEngine, PdcBypassDeltaError> {
    let config = PdcBypassConfig::studio_default(48_000)?;
    let mut engine = PdcBypassEngine::new(config)?;
    engine.register_track("vocal", TrackKind::AudioTrack)?;
    engine.register_track("drums", TrackKind::AudioTrack)?;
    engine.register_track("reverb_aux", TrackKind::AuxSendBus)?;
    engine.register_track("master", TrackKind::MasterBus)?;

    engine.add_route("vocal", "master", RouteKind::MainOutput)?;
    engine.add_route("vocal", "reverb_aux", RouteKind::PostFaderSend)?;
    engine.add_route("reverb_aux", "master", RouteKind::MainOutput)?;
    engine.add_route("drums", "master", RouteKind::MainOutput)?;

    engine.insert_plugin(PluginSlotDescriptor {
        track_id: "vocal".to_string(),
        slot_index: 0,
        plugin_id: "linear_eq_v1".to_string(),
        plugin_name: "线性相位均衡器".to_string(),
        reported_latency_samples: 2048,
        supports_native_pdc_bypass: false,
        policy_override: None,
    })?;
    engine.insert_plugin(PluginSlotDescriptor {
        track_id: "drums".to_string(),
        slot_index: 0,
        plugin_id: "bus_comp_v1".to_string(),
        plugin_name: "总线压缩器".to_string(),
        reported_latency_samples: 512,
        supports_native_pdc_bypass: true,
        policy_override: None,
    })?;
    engine.insert_plugin(PluginSlotDescriptor {
        track_id: "reverb_aux".to_string(),
        slot_index: 0,
        plugin_id: "conv_reverb_v1".to_string(),
        plugin_name: "卷积混响".to_string(),
        reported_latency_samples: 1024,
        supports_native_pdc_bypass: false,
        policy_override: None,
    })?;
    Ok(engine)
}

#[test]
fn soft_bypass_preserves_parallel_pdc_alignment_with_zero_glitch() -> Result<(), PdcBypassDeltaError>
{
    let mut engine = build_parallel_mix_engine()?;
    engine.set_transport_state(TransportState::Playing, 1_000)?;

    let before = engine.evaluate_graph();
    assert_eq!(before.global_max_latency_samples, 3072);
    assert_eq!(before.total_bypass_hold_delta_samples, 0);

    let plan = engine.apply_bypass_toggle(BypassToggleRequest {
        track_id: "vocal".to_string(),
        slot_index: 0,
        target_mode: BypassMode::SoftBypassPreserveLatency,
        sample_clock: 2_000,
        crossfade_override_samples: Some(256),
        curve_override: Some(CrossfadeCurve::EqualPower),
        force_immediate_release: false,
    })?;

    assert_eq!(plan.applied_mode, BypassMode::SoftBypassPreserveLatency);
    assert_eq!(plan.hold_delta_before_samples, 0);
    assert_eq!(plan.hold_delta_after_samples, 2048);
    assert_eq!(plan.net_slot_latency_shift_samples, 0);
    assert_eq!(plan.global_max_latency_before_samples, 3072);
    assert_eq!(plan.global_max_latency_after_samples, 3072);
    assert!(!plan.requires_global_pdc_rebalance);
    assert!(!plan.deferred_release_pending);
    assert_eq!(plan.glitch_risk, GlitchRiskLevel::ZeroGlitch);
    assert_eq!(plan.delay_line_state_after, DelayLineState::ActiveHolding);
    assert!(plan.edge_delta_shifts.is_empty());

    let after = engine.evaluate_graph();
    assert_eq!(after.global_max_latency_samples, 3072);
    assert_eq!(after.total_bypass_hold_delta_samples, 2048);
    assert_eq!(after.edge_alignments, before.edge_alignments);

    let restore = engine.apply_bypass_toggle(BypassToggleRequest {
        track_id: "vocal".to_string(),
        slot_index: 0,
        target_mode: BypassMode::Active,
        sample_clock: 4_000,
        crossfade_override_samples: None,
        curve_override: None,
        force_immediate_release: false,
    })?;
    assert_eq!(restore.net_slot_latency_shift_samples, 0);
    assert_eq!(restore.hold_delta_after_samples, 0);
    assert_eq!(restore.glitch_risk, GlitchRiskLevel::ZeroGlitch);
    assert_eq!(restore.delay_line_state_after, DelayLineState::Primed);
    Ok(())
}

#[test]
fn hard_bypass_during_playback_defers_release_until_transport_stop()
-> Result<(), PdcBypassDeltaError> {
    let mut engine = build_parallel_mix_engine()?;
    engine.set_transport_state(TransportState::Playing, 500)?;

    let plan = engine.apply_bypass_toggle(BypassToggleRequest {
        track_id: "vocal".to_string(),
        slot_index: 0,
        target_mode: BypassMode::HardBypassReleaseLatency,
        sample_clock: 1_500,
        crossfade_override_samples: None,
        curve_override: None,
        force_immediate_release: false,
    })?;

    assert_eq!(plan.applied_mode, BypassMode::SoftBypassPreserveLatency);
    assert!(plan.deferred_release_pending);
    assert_eq!(plan.hold_delta_after_samples, 2048);
    assert_eq!(plan.delay_line_state_after, DelayLineState::Draining);
    assert_eq!(plan.glitch_risk, GlitchRiskLevel::ZeroGlitch);

    let flush_while_playing = engine.flush_deferred_releases_on_stop(2_000);
    assert!(matches!(
        flush_while_playing,
        Err(PdcBypassDeltaError::TransportNotStoppedForFlush(
            TransportState::Playing
        ))
    ));

    engine.set_transport_state(TransportState::Stopped, 2_500)?;
    let flush = engine.flush_deferred_releases_on_stop(3_000)?;
    assert_eq!(flush.total_released_samples, 2048);
    assert_eq!(flush.global_max_latency_before_samples, 3072);
    assert_eq!(flush.global_max_latency_after_samples, 1024);
    assert_eq!(flush.flushed_slots, vec![("vocal".to_string(), 0, 2048)]);

    let node = engine.plugin_node("vocal", 0)?;
    assert_eq!(node.mode, BypassMode::HardBypassReleaseLatency);
    assert_eq!(node.bypass_hold_delta_samples, 0);
    assert_eq!(node.pending_release_samples, 0);
    assert_eq!(node.delay_line_state, DelayLineState::BypassedZero);
    Ok(())
}

#[test]
fn strict_zero_glitch_lock_rejects_hard_bypass_release() -> Result<(), PdcBypassDeltaError> {
    let mut config = PdcBypassConfig::studio_default(48_000)?;
    config.default_hold_policy = DeltaHoldPolicy::StrictZeroGlitchLock;
    let mut engine = PdcBypassEngine::new(config)?;
    engine.register_track("master", TrackKind::MasterBus)?;
    engine.insert_plugin(PluginSlotDescriptor {
        track_id: "master".to_string(),
        slot_index: 0,
        plugin_id: "limiter_v2".to_string(),
        plugin_name: "母带限制器".to_string(),
        reported_latency_samples: 4096,
        supports_native_pdc_bypass: false,
        policy_override: None,
    })?;

    let err = engine.apply_bypass_toggle(BypassToggleRequest {
        track_id: "master".to_string(),
        slot_index: 0,
        target_mode: BypassMode::HardBypassReleaseLatency,
        sample_clock: 100,
        crossfade_override_samples: None,
        curve_override: None,
        force_immediate_release: true,
    });
    assert!(matches!(
        err,
        Err(PdcBypassDeltaError::StrictZeroGlitchLockViolation {
            ref track_id,
            slot_index: 0
        }) if track_id == "master"
    ));
    Ok(())
}

#[test]
fn dynamic_latency_drift_while_bypassed_follows_reconciliation_policy()
-> Result<(), PdcBypassDeltaError> {
    let mut config = PdcBypassConfig::studio_default(48_000)?;
    config.drift_policy = DriftReconciliationPolicy::UpdateHoldLineOnTransportStop;
    let mut engine = PdcBypassEngine::new(config)?;
    engine.register_track("lead", TrackKind::AudioTrack)?;
    engine.insert_plugin(PluginSlotDescriptor {
        track_id: "lead".to_string(),
        slot_index: 0,
        plugin_id: "oversample_sat".to_string(),
        plugin_name: "过采样饱和器".to_string(),
        reported_latency_samples: 512,
        supports_native_pdc_bypass: false,
        policy_override: None,
    })?;

    engine.set_transport_state(TransportState::Playing, 100)?;
    engine.apply_bypass_toggle(BypassToggleRequest {
        track_id: "lead".to_string(),
        slot_index: 0,
        target_mode: BypassMode::SoftBypassPreserveLatency,
        sample_clock: 200,
        crossfade_override_samples: None,
        curve_override: None,
        force_immediate_release: false,
    })?;

    let drift_playing = engine.report_plugin_latency_change("lead", 0, 1024, 300)?;
    assert_eq!(drift_playing.latched_samples, 512);
    assert_eq!(drift_playing.hold_delta_after_samples, 512);
    assert_eq!(drift_playing.net_slot_latency_shift_samples, 0);
    assert!(drift_playing.deferred_reconciliation_pending);
    assert!(!drift_playing.requires_global_pdc_rebalance);
    assert_eq!(engine.plugin_node("lead", 0)?.latency_drift_samples(), 512);

    engine.set_transport_state(TransportState::Stopped, 400)?;
    let drift_stopped = engine.report_plugin_latency_change("lead", 0, 1024, 500)?;
    assert_eq!(drift_stopped.latched_samples, 1024);
    assert_eq!(drift_stopped.hold_delta_after_samples, 1024);
    assert_eq!(drift_stopped.net_slot_latency_shift_samples, 512);
    assert!(!drift_stopped.deferred_reconciliation_pending);
    assert!(drift_stopped.requires_global_pdc_rebalance);
    Ok(())
}

#[test]
fn batch_bypass_is_atomic_on_error_and_snapshot_rollback_restores_fingerprint()
-> Result<(), PdcBypassDeltaError> {
    let mut engine = build_parallel_mix_engine()?;
    let snap = engine.capture_snapshot("初始对齐状态")?;
    assert!(snap.fingerprint.starts_with("pdc-bypass-delta-v1:"));
    assert_eq!(snap.fingerprint.len(), "pdc-bypass-delta-v1:".len() + 16);

    let failed_batch = engine.apply_batch_bypass_toggle(vec![
        BypassToggleRequest {
            track_id: "vocal".to_string(),
            slot_index: 0,
            target_mode: BypassMode::SoftBypassPreserveLatency,
            sample_clock: 1_000,
            crossfade_override_samples: None,
            curve_override: None,
            force_immediate_release: false,
        },
        BypassToggleRequest {
            track_id: "missing_track".to_string(),
            slot_index: 0,
            target_mode: BypassMode::SoftBypassPreserveLatency,
            sample_clock: 1_000,
            crossfade_override_samples: None,
            curve_override: None,
            force_immediate_release: false,
        },
    ]);
    assert!(matches!(
        failed_batch,
        Err(PdcBypassDeltaError::TrackNotFound(ref id)) if id == "missing_track"
    ));
    assert_eq!(engine.compute_state_fingerprint(), snap.fingerprint);
    assert_eq!(engine.audit_log().len(), 0);

    let ok_batch = engine.apply_batch_bypass_toggle(vec![
        BypassToggleRequest {
            track_id: "vocal".to_string(),
            slot_index: 0,
            target_mode: BypassMode::SoftBypassPreserveLatency,
            sample_clock: 1_200,
            crossfade_override_samples: None,
            curve_override: None,
            force_immediate_release: false,
        },
        BypassToggleRequest {
            track_id: "drums".to_string(),
            slot_index: 0,
            target_mode: BypassMode::SoftBypassPreserveLatency,
            sample_clock: 1_200,
            crossfade_override_samples: None,
            curve_override: None,
            force_immediate_release: false,
        },
    ])?;
    assert_eq!(ok_batch.plans.len(), 2);
    assert!(!ok_batch.any_global_rebalance_required);
    assert_eq!(ok_batch.highest_glitch_risk, GlitchRiskLevel::ZeroGlitch);
    assert_ne!(engine.compute_state_fingerprint(), snap.fingerprint);

    let restored_fp = engine.rollback_to_snapshot(snap.snapshot_id, 2_000)?;
    assert_eq!(restored_fp, snap.fingerprint);
    assert_eq!(engine.plugin_node("vocal", 0)?.mode, BypassMode::Active);
    assert_eq!(engine.plugin_node("drums", 0)?.mode, BypassMode::Active);
    Ok(())
}

#[test]
fn crossfade_curves_and_cyclic_route_guard_behave_deterministically()
-> Result<(), PdcBypassDeltaError> {
    let curves = [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::RaisedCosine,
        CrossfadeCurve::SmoothStep,
    ];
    for curve in curves {
        let start = evaluate_crossfade_gains(curve, 0, 100, true)?;
        let mid = evaluate_crossfade_gains(curve, 50, 100, true)?;
        let end = evaluate_crossfade_gains(curve, 100, 100, true)?;
        assert!((start.wet_gain - 1.0).abs() < 1e-9);
        assert!(start.dry_delay_gain.abs() < 1e-9);
        assert!(end.wet_gain.abs() < 1e-9);
        assert!((end.dry_delay_gain - 1.0).abs() < 1e-9);
        if curve == CrossfadeCurve::EqualPower {
            let power = mid.wet_gain * mid.wet_gain + mid.dry_delay_gain * mid.dry_delay_gain;
            assert!((power - 1.0).abs() < 1e-9);
        } else {
            assert!((mid.wet_gain + mid.dry_delay_gain - 1.0).abs() < 1e-9);
        }
    }

    let mut engine = build_parallel_mix_engine()?;
    let cycle_err = engine.add_route("master", "vocal", RouteKind::PostFaderSend);
    assert!(matches!(
        cycle_err,
        Err(PdcBypassDeltaError::CyclicRoutingGraph { .. })
    ));

    let clock_err = engine.set_transport_state(TransportState::Playing, 500);
    assert!(clock_err.is_ok());
    let reg_err = engine.set_transport_state(TransportState::Playing, 400);
    assert!(matches!(
        reg_err,
        Err(PdcBypassDeltaError::SampleClockRegression {
            previous_sample: 500,
            provided_sample: 400
        })
    ));
    Ok(())
}

#[test]
fn all_error_messages_are_localized_in_simplified_chinese() {
    let samples = [
        PdcBypassDeltaError::InvalidSampleRate(1000),
        PdcBypassDeltaError::InvalidCrossfadeRange {
            min_samples: 64,
            max_samples: 16,
        },
        PdcBypassDeltaError::CrossfadeOutOfRange {
            requested: 4,
            min_samples: 16,
            max_samples: 4800,
        },
        PdcBypassDeltaError::InvalidLatencyLimit {
            latency_samples: 999_999,
            max_samples: 192_000,
        },
        PdcBypassDeltaError::EmptyIdentifier {
            field: "track_id".to_string(),
        },
        PdcBypassDeltaError::TrackAlreadyExists("t1".to_string()),
        PdcBypassDeltaError::TrackNotFound("t2".to_string()),
        PdcBypassDeltaError::PluginSlotAlreadyExists {
            track_id: "t1".to_string(),
            slot_index: 0,
        },
        PdcBypassDeltaError::PluginSlotNotFound {
            track_id: "t1".to_string(),
            slot_index: 1,
        },
        PdcBypassDeltaError::SelfRoutingDisallowed("t1".to_string()),
        PdcBypassDeltaError::DuplicateRoute {
            source_track: "a".to_string(),
            target_track: "b".to_string(),
            kind: RouteKind::MainOutput,
        },
        PdcBypassDeltaError::RouteNotFound {
            source_track: "a".to_string(),
            target_track: "b".to_string(),
            kind: RouteKind::MainOutput,
        },
        PdcBypassDeltaError::CyclicRoutingGraph {
            source_track: "b".to_string(),
            target_track: "a".to_string(),
        },
        PdcBypassDeltaError::StrictZeroGlitchLockViolation {
            track_id: "m".to_string(),
            slot_index: 0,
        },
        PdcBypassDeltaError::SampleClockRegression {
            previous_sample: 100,
            provided_sample: 50,
        },
        PdcBypassDeltaError::EmptyBatchToggleRequest,
        PdcBypassDeltaError::SnapshotNotFound(42),
        PdcBypassDeltaError::InvalidCrossfadePosition {
            step: 10,
            total_steps: 5,
        },
        PdcBypassDeltaError::DelayLineCapacityExceeded {
            required_samples: 500_000,
            capacity_samples: 192_000,
        },
        PdcBypassDeltaError::TransportNotStoppedForFlush(TransportState::Playing),
    ];

    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}

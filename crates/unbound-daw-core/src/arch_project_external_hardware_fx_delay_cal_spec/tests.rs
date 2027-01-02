use std::collections::BTreeSet;

use super::{
    CalibrationState, DelayCompensationMode, DelayMeasurement,
    ExternalHardwareFxCalibrationRegistry, HardwareFxCalError, HardwareFxProfile,
    LevelMatchVerdict, LevelSpec, LoopbackRoute, NominalLineLevel, ProbeSignalKind,
    RoutingTopology,
};

fn sample_route(topology: RoutingTopology, count: u16) -> LoopbackRoute {
    LoopbackRoute {
        send_bus: "out_hw_1".to_owned(),
        return_bus: "in_hw_1".to_owned(),
        send_channel: 1,
        return_channel: 1,
        send_count: count,
        return_count: count,
        topology,
        sample_rate_hz: 48_000,
        buffer_frames: 128,
    }
}

fn sample_level_spec() -> LevelSpec {
    LevelSpec {
        nominal_level: NominalLineLevel::ProPlus4Dbu,
        send_trim_mdbi: -500,
        return_trim_mdbi: 500,
        headroom_ceiling_mdbfs: -3_000,
        wet_mix_bp: 10_000,
        unity_tolerance_mdb: 500,
        polarity_inverted: false,
    }
}

fn sample_profile(id: &str) -> HardwareFxProfile {
    let mut tags = BTreeSet::new();
    tags.insert("compressor".to_owned());
    tags.insert("analog".to_owned());
    HardwareFxProfile {
        profile_id: id.to_owned(),
        display_name: "立体声模拟压缩器".to_owned(),
        route: sample_route(RoutingTopology::StereoInsert, 2),
        level_spec: sample_level_spec(),
        compensation_mode: DelayCompensationMode::AutomaticPdc,
        manual_override_samples: 0,
        max_latency_samples: 8_192,
        min_confidence_bp: 8_500,
        max_jitter_samples: 12,
        min_snr_mdb: 60_000,
        min_phase_correlation_bp: 8_000,
        max_drift_ppm: 500,
        state: CalibrationState::Unverified,
        measurements: Vec::new(),
        active_snapshot: None,
        tags,
    }
}

fn sample_measurement(probe_id: &str, round_trip: u32, baseline: u32) -> DelayMeasurement {
    DelayMeasurement {
        probe_id: probe_id.to_owned(),
        signal_kind: ProbeSignalKind::MaximumLengthSequence,
        measured_round_trip_samples: round_trip,
        interface_baseline_samples: baseline,
        jitter_samples: 2,
        peak_mdbfs: -6_000,
        noise_floor_mdbfs: -82_000,
        phase_correlation_bp: 9_600,
        confidence_bp: 9_400,
        timestamp_ms: 1_700_000_000_000,
    }
}

#[test]
fn register_and_lock_median_latency() {
    let mut registry = ExternalHardwareFxCalibrationRegistry::new();
    let profile = sample_profile("hw_comp_1");
    assert!(registry.register_profile(profile).is_ok());
    assert_eq!(registry.profile_count(), 1);

    assert!(
        registry
            .record_measurement("hw_comp_1", sample_measurement("p1", 600, 120))
            .is_ok()
    );
    assert!(
        registry
            .record_measurement("hw_comp_1", sample_measurement("p2", 604, 120))
            .is_ok()
    );
    assert!(
        registry
            .record_measurement("hw_comp_1", sample_measurement("p3", 620, 120))
            .is_ok()
    );

    let snapshot = registry.lock_calibration("hw_comp_1", 1_700_000_010_000);
    assert!(snapshot.is_ok());
    if let Ok(snap) = snapshot {
        assert_eq!(snap.state, CalibrationState::Locked);
        assert_eq!(snap.effective_compensation_samples, 484);
        assert_eq!(snap.confidence_bp, 9_400);
        assert_eq!(snap.jitter_samples, 2);
        assert_eq!(snap.snr_mdb, 76_000);
    }

    let exported = registry.export_snapshot_map();
    assert_eq!(exported.len(), 1);
    assert!(exported.contains_key("hw_comp_1"));
}

#[test]
fn measurement_time_conversions() {
    let m = sample_measurement("p1", 600, 120);
    assert_eq!(m.hardware_latency_samples(), 480);
    assert_eq!(m.signal_to_noise_mdb(), 76_000);
    assert_eq!(m.round_trip_micros(48_000), Ok(12_500));
    assert_eq!(m.hardware_latency_micros(48_000), Ok(10_000));
    assert_eq!(
        m.round_trip_micros(8_000),
        Err(HardwareFxCalError::InvalidSampleRate {
            sample_rate_hz: 8_000
        })
    );
    assert_eq!(
        m.hardware_latency_micros(8_000),
        Err(HardwareFxCalError::InvalidSampleRate {
            sample_rate_hz: 8_000
        })
    );
}

#[test]
fn reject_invalid_measurements_and_mark_rejected() {
    let mut registry = ExternalHardwareFxCalibrationRegistry::new();
    assert!(registry.register_profile(sample_profile("hw_eq_1")).is_ok());

    let mut bad_conf = sample_measurement("p_conf", 500, 100);
    bad_conf.confidence_bp = 4_000;
    assert!(matches!(
        registry.record_measurement("hw_eq_1", bad_conf),
        Err(HardwareFxCalError::InsufficientConfidence { .. })
    ));
    assert_eq!(
        registry
            .list_profiles_by_state(CalibrationState::Rejected)
            .len(),
        1
    );

    let mut bad_jitter = sample_measurement("p_jit", 500, 100);
    bad_jitter.jitter_samples = 40;
    assert!(matches!(
        registry.record_measurement("hw_eq_1", bad_jitter),
        Err(HardwareFxCalError::ExcessiveJitter { .. })
    ));

    let mut bad_peak = sample_measurement("p_peak", 500, 100);
    bad_peak.peak_mdbfs = -1_000;
    assert!(matches!(
        registry.record_measurement("hw_eq_1", bad_peak),
        Err(HardwareFxCalError::PeakOverHeadroom { .. })
    ));

    let mut bad_snr = sample_measurement("p_snr", 500, 100);
    bad_snr.noise_floor_mdbfs = -50_000;
    assert!(matches!(
        registry.record_measurement("hw_eq_1", bad_snr),
        Err(HardwareFxCalError::SignalToNoiseTooLow { .. })
    ));

    let mut bad_phase = sample_measurement("p_phase", 500, 100);
    bad_phase.phase_correlation_bp = 2_000;
    assert!(matches!(
        registry.record_measurement("hw_eq_1", bad_phase),
        Err(HardwareFxCalError::PhaseCorrelationMismatch { .. })
    ));

    let bad_lat = sample_measurement("p_lat", 9_000, 100);
    assert!(matches!(
        registry.record_measurement("hw_eq_1", bad_lat),
        Err(HardwareFxCalError::InvalidLatencySamples { .. })
    ));

    let bad_probe = sample_measurement(" ", 500, 100);
    assert!(matches!(
        registry.record_measurement("hw_eq_1", bad_probe),
        Err(HardwareFxCalError::EmptyIdentifier { field: "probe_id" })
    ));
}

#[test]
fn level_match_verdicts_and_trim_guidance() {
    let mut registry = ExternalHardwareFxCalibrationRegistry::new();
    assert!(registry.register_profile(sample_profile("hw_tape")).is_ok());

    let matched = registry.evaluate_level_match("hw_tape", -6_200, -6_000);
    assert!(matches!(
        matched,
        Ok(ref report) if report.verdict == LevelMatchVerdict::Matched && report.recommended_return_trim_mdbi == 700
    ));

    let boost = registry.evaluate_level_match("hw_tape", -9_000, -6_000);
    assert!(matches!(
        boost,
        Ok(ref report) if report.verdict == LevelMatchVerdict::BoostRequired && report.recommended_return_trim_mdbi == 3_500
    ));

    let attenuate = registry.evaluate_level_match("hw_tape", -4_000, -6_000);
    assert!(matches!(
        attenuate,
        Ok(ref report) if report.verdict == LevelMatchVerdict::AttenuateRequired && report.recommended_return_trim_mdbi == -1_500
    ));

    let clip = registry.evaluate_level_match("hw_tape", -1_000, -6_000);
    assert!(matches!(
        clip,
        Ok(ref report) if report.verdict == LevelMatchVerdict::ClipRisk && report.clip_margin_mdbi == -2_000
    ));
}

#[test]
fn drift_detection_and_manual_override_and_reset() {
    let mut registry = ExternalHardwareFxCalibrationRegistry::new();
    assert!(registry.register_profile(sample_profile("hw_rev")).is_ok());

    assert!(matches!(
        registry.detect_drift("hw_rev", 500, 1_000),
        Err(HardwareFxCalError::CalibrationNotReady { .. })
    ));
    assert!(matches!(
        registry.lock_calibration("hw_rev", 100),
        Err(HardwareFxCalError::EmptyProbeHistory { .. })
    ));

    let m = DelayMeasurement {
        probe_id: "p_base".to_owned(),
        signal_kind: ProbeSignalKind::LogarithmicSweep,
        measured_round_trip_samples: 2_100,
        interface_baseline_samples: 100,
        jitter_samples: 1,
        peak_mdbfs: -8_000,
        noise_floor_mdbfs: -90_000,
        phase_correlation_bp: 9_900,
        confidence_bp: 9_800,
        timestamp_ms: 10,
    };
    assert!(registry.record_measurement("hw_rev", m).is_ok());
    assert!(registry.lock_calibration("hw_rev", 20).is_ok());

    let ok_drift = registry.detect_drift("hw_rev", 2_001, 5_000);
    assert!(matches!(
        ok_drift,
        Ok(ref r) if !r.exceeds_tolerance && r.drift_ppm == 500 && r.delta_samples == 1
    ));

    let bad_drift = registry.detect_drift("hw_rev", 2_005, 5_000);
    assert!(matches!(
        bad_drift,
        Ok(ref r) if r.exceeds_tolerance && r.drift_ppm == 2_500 && r.delta_samples == 5
    ));
    assert_eq!(
        registry
            .list_profiles_by_state(CalibrationState::Drifted)
            .len(),
        1
    );

    let ov = registry.apply_manual_override("hw_rev", 1_500, 30);
    assert!(matches!(
        ov,
        Ok(ref s) if s.compensation_mode == DelayCompensationMode::ManualOverride && s.effective_compensation_samples == 1_500
    ));
    assert_eq!(registry.total_compensated_samples(&["hw_rev"]), Ok(1_500));

    assert!(registry.reset_profile("hw_rev").is_ok());
    assert_eq!(
        registry
            .list_profiles_by_state(CalibrationState::Unverified)
            .len(),
        1
    );
    assert!(matches!(
        registry.total_compensated_samples(&["hw_rev"]),
        Err(HardwareFxCalError::CalibrationNotReady { .. })
    ));
}

#[test]
fn route_level_profile_validation_and_queries() {
    let mut registry = ExternalHardwareFxCalibrationRegistry::new();
    let mut mono = sample_profile("hw_mono");
    mono.route = sample_route(RoutingTopology::MonoInsert, 1);
    mono.level_spec.nominal_level = NominalLineLevel::ConsumerMinus10Dbv;
    mono.level_spec.polarity_inverted = true;
    mono.compensation_mode = DelayCompensationMode::ZeroLatencyDirect;
    assert!(registry.register_profile(mono).is_ok());
    assert!(
        registry
            .record_measurement("hw_mono", sample_measurement("pm1", 400, 100))
            .is_ok()
    );
    let snap = registry.lock_calibration("hw_mono", 50);
    assert!(matches!(snap, Ok(ref s) if s.effective_compensation_samples == 0));

    assert_eq!(
        registry.list_profile_ids_by_tag("analog"),
        vec!["hw_mono".to_owned()]
    );
    assert!(matches!(
        registry.register_profile(sample_profile("hw_mono")),
        Err(HardwareFxCalError::DuplicateProfileId { .. })
    ));
    assert!(matches!(
        registry.get_profile("missing"),
        Err(HardwareFxCalError::ProfileNotFound { .. })
    ));
    assert!(registry.remove_profile("hw_mono").is_ok());
    assert_eq!(registry.profile_count(), 0);

    let mut bad_buf = sample_profile("bad_buf");
    bad_buf.route.buffer_frames = 100;
    assert!(matches!(
        bad_buf.validate(),
        Err(HardwareFxCalError::InvalidBufferSize { buffer_frames: 100 })
    ));

    let mut bad_ch = sample_profile("bad_ch");
    bad_ch.route.return_count = 1;
    assert!(matches!(
        bad_ch.validate(),
        Err(HardwareFxCalError::ChannelCountMismatch {
            send_count: 2,
            return_count: 1
        })
    ));

    let mut bad_mix = sample_profile("bad_mix");
    bad_mix.level_spec.wet_mix_bp = 12_000;
    assert!(matches!(
        bad_mix.validate(),
        Err(HardwareFxCalError::InvalidMixRatio { wet_bp: 12_000 })
    ));

    let mut bad_drift = sample_profile("bad_drift");
    bad_drift.max_drift_ppm = 20_000;
    assert!(matches!(
        bad_drift.validate(),
        Err(HardwareFxCalError::InvalidDriftTolerance { .. })
    ));

    let display_err = format!(
        "{}",
        HardwareFxCalError::ProfileNotFound {
            profile_id: "x".to_owned()
        }
    );
    assert!(display_err.contains("未找到硬件效果器校准档案"));
    assert_eq!(CalibrationState::Locked.to_string(), "已锁定");
}

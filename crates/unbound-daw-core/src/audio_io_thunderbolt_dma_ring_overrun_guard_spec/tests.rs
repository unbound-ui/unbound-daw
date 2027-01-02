use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn default_tbt4_link() -> ThunderboltLinkProfile {
    ThunderboltLinkProfile {
        tier: ThunderboltLinkTier::Tbt4,
        payload_limit: PciePayloadLimit::Mps256,
        tunnel_hops: 2,
        link_overhead_ratio: 0.12,
        aspm_wakeup_penalty_us: 35.0,
        max_allowed_jitter_us: 120.0,
    }
}

fn default_ring_config() -> DmaRingConfig {
    DmaRingConfig {
        sample_rate_hz: 48_000,
        channel_count: 32,
        bytes_per_sample: 4,
        capacity_frames: 512,
        period_frames: 64,
        low_watermark_frames: 64,
        high_watermark_frames: 320,
        critical_watermark_frames: 448,
        target_deadline_ratio: 0.75,
    }
}

fn nominal_sample(seq: u64, produced: u64, consumed: u64) -> RingTelemetrySample {
    RingTelemetrySample {
        sequence_id: seq,
        timestamp_us: (seq as f64) * 1333.3,
        produced_frames: produced,
        consumed_frames: consumed,
        pcie_latency_us: 18.0,
        pcie_jitter_us: 9.5,
        dma_burst_bytes: 2048,
        clock_drift_ppm: 1.5,
        aspm_wakeup_event: false,
    }
}

#[test]
fn link_tier_bandwidth_and_latency_ordering() {
    assert!(
        ThunderboltLinkTier::Tbt5.raw_pcie_mb_per_s()
            > ThunderboltLinkTier::Tbt4.raw_pcie_mb_per_s()
    );
    assert!(
        ThunderboltLinkTier::Tbt4.raw_pcie_mb_per_s()
            > ThunderboltLinkTier::Tbt3.raw_pcie_mb_per_s()
    );
    assert!(
        ThunderboltLinkTier::Tbt5.base_hop_latency_us()
            < ThunderboltLinkTier::Tbt4.base_hop_latency_us()
    );
    assert!(
        ThunderboltLinkTier::Tbt4.base_hop_jitter_us()
            < ThunderboltLinkTier::Tbt3.base_hop_jitter_us()
    );
    assert_eq!(ThunderboltLinkTier::Tbt4.label_zh(), "雷电四代");
}

#[test]
fn payload_limit_framing_efficiency_increases_with_mps() {
    assert!(
        PciePayloadLimit::Mps512.framing_efficiency()
            > PciePayloadLimit::Mps256.framing_efficiency()
    );
    assert!(
        PciePayloadLimit::Mps256.framing_efficiency()
            > PciePayloadLimit::Mps128.framing_efficiency()
    );
    assert_eq!(PciePayloadLimit::Mps256.bytes(), 256);
}

#[test]
fn config_validation_rejects_non_power_of_two_and_bad_watermarks() {
    let mut cfg = default_ring_config();
    cfg.capacity_frames = 300;
    let err = cfg.validate();
    assert_eq!(
        err,
        Err(OverrunGuardError::RingCapacityNotPowerOfTwo { frames: 300 })
    );

    let mut cfg2 = default_ring_config();
    cfg2.high_watermark_frames = 460;
    cfg2.critical_watermark_frames = 448;
    let err2 = cfg2.validate();
    assert!(matches!(
        err2,
        Err(OverrunGuardError::InvalidWatermarkRange { .. })
    ));

    let mut cfg3 = default_ring_config();
    cfg3.sample_rate_hz = 1000;
    assert_eq!(
        cfg3.validate(),
        Err(OverrunGuardError::InvalidSampleRate { value_hz: 1000 })
    );
}

#[test]
fn error_display_messages_are_chinese() {
    let err = OverrunGuardError::RingCapacityNotPowerOfTwo { frames: 300 };
    let msg = format!("{err}");
    assert!(msg.contains("二的幂"));
    assert!(msg.contains("300"));

    let missing = format!("{}", OverrunGuardError::MissingEndpointId);
    assert!(missing.contains("端点标识不能为空"));

    let empty = format!("{}", OverrunGuardError::EmptyTelemetryWindow);
    assert!(empty.contains("遥测采样窗口为空"));
}

#[test]
fn link_profile_validation_and_hop_decay() {
    let mut bad_hop = default_tbt4_link();
    bad_hop.tunnel_hops = 0;
    assert_eq!(
        bad_hop.validate(),
        Err(OverrunGuardError::InvalidTunnelDepth { hops: 0 })
    );

    let one_hop = ThunderboltLinkProfile {
        tunnel_hops: 1,
        ..default_tbt4_link()
    };
    let four_hop = ThunderboltLinkProfile {
        tunnel_hops: 4,
        ..default_tbt4_link()
    };
    assert!(one_hop.effective_bandwidth_mb_per_s() > four_hop.effective_bandwidth_mb_per_s());
    assert!(four_hop.tunnel_round_trip_us() > one_hop.tunnel_round_trip_us());
}

#[test]
fn nominal_endpoint_assessment_stays_nominal() {
    let mut spec = ThunderboltDmaRingSpec::new();
    let res = spec.register_endpoint("tb-main", default_tbt4_link(), default_ring_config());
    assert!(res.is_ok());

    for i in 0..8u64 {
        let s = nominal_sample(i, 128 + i * 64, i * 64);
        assert!(spec.record_sample("tb-main", s).is_ok());
    }

    let budget = match spec.compute_jitter_budget("tb-main") {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert!(budget.within_budget);
    assert!(budget.utilization_ratio < 0.25);

    let assessment = match spec.assess_latest("tb-main") {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(assessment.state, DmaRingGuardState::Nominal);
    assert_eq!(assessment.mitigation, OverrunMitigationAction::Continue);
    assert_eq!(assessment.occupancy_frames, 128);
    assert_eq!(assessment.overflow_frames, 0);
    assert!(assessment.reasons.is_empty());
}

#[test]
fn high_watermark_triggers_boost_mitigation() {
    let mut spec = ThunderboltDmaRingSpec::new();
    assert!(
        spec.register_endpoint("tb-hw", default_tbt4_link(), default_ring_config())
            .is_ok()
    );
    assert!(
        spec.record_sample("tb-hw", nominal_sample(0, 360, 0))
            .is_ok()
    );

    let assessment = match spec.assess_latest("tb-hw") {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(assessment.state, DmaRingGuardState::HighWatermark);
    assert_eq!(
        assessment.mitigation,
        OverrunMitigationAction::BoostDmaWatermark
    );
    assert_eq!(assessment.headroom_frames, 152);
    assert!(!assessment.reasons.is_empty());
}

#[test]
fn jitter_spike_and_aspm_event_trigger_safety_margin_expansion() {
    let mut spec = ThunderboltDmaRingSpec::new();
    assert!(
        spec.register_endpoint("tb-jit", default_tbt4_link(), default_ring_config())
            .is_ok()
    );
    let mut spike = nominal_sample(1, 128, 0);
    spike.pcie_jitter_us = 185.0;
    spike.aspm_wakeup_event = true;
    assert!(spec.record_sample("tb-jit", spike).is_ok());

    let budget = match spec.compute_jitter_budget("tb-jit") {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert!(!budget.within_budget);
    assert_eq!(budget.aspm_penalty_us, 35.0);

    let assessment = match spec.assess_latest("tb-jit") {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(assessment.state, DmaRingGuardState::ElevatedJitter);
    assert_eq!(
        assessment.mitigation,
        OverrunMitigationAction::ExpandSafetyMargin
    );
}

#[test]
fn overrun_and_severe_overrun_transition_states() {
    let mut spec = ThunderboltDmaRingSpec::new();
    assert!(
        spec.register_endpoint("tb-ov", default_tbt4_link(), default_ring_config())
            .is_ok()
    );
    assert!(
        spec.record_sample("tb-ov", nominal_sample(0, 528, 0))
            .is_ok()
    );

    let rec = match spec.assess_latest("tb-ov") {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(rec.state, DmaRingGuardState::OverrunRecovery);
    assert_eq!(rec.mitigation, OverrunMitigationAction::ResyncRingPointers);
    assert_eq!(rec.overflow_frames, 16);
    assert_eq!(rec.estimated_time_to_overrun_us, 0.0);

    assert!(
        spec.record_sample("tb-ov", nominal_sample(1, 600, 0))
            .is_ok()
    );
    let halted = match spec.assess_latest("tb-ov") {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(halted.state, DmaRingGuardState::Halted);
    assert_eq!(
        halted.mitigation,
        OverrunMitigationAction::FallbackSafeBuffer
    );
    assert_eq!(halted.overflow_frames, 88);
}

#[test]
fn fleet_compliance_report_tracks_mixed_endpoints() {
    let mut spec = ThunderboltDmaRingSpec::new();
    assert!(
        spec.register_endpoint("ep-a", default_tbt4_link(), default_ring_config())
            .is_ok()
    );
    assert!(
        spec.register_endpoint("ep-b", default_tbt4_link(), default_ring_config())
            .is_ok()
    );
    assert!(
        spec.record_sample("ep-a", nominal_sample(0, 128, 0))
            .is_ok()
    );
    assert!(
        spec.record_sample("ep-b", nominal_sample(0, 530, 0))
            .is_ok()
    );

    let report = match spec.evaluate_fleet_compliance() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let expected_non_compliant: BTreeSet<String> = ["ep-b".to_string()].into_iter().collect();
    assert_eq!(report.non_compliant_endpoints, expected_non_compliant);
    assert_eq!(report.total_overrun_events, 1);

    let keys: BTreeMap<String, bool> = report
        .summaries
        .iter()
        .map(|(k, v)| (k.clone(), v.compliant))
        .collect();
    assert_eq!(keys.get("ep-a"), Some(&true));
    assert_eq!(keys.get("ep-b"), Some(&false));
}

#[test]
fn ring_index_and_percentile_calculations() {
    let sample = nominal_sample(0, 1029, 512);
    assert_eq!(sample.ring_index(1029, 512), 5);
    assert_eq!(sample.ring_index(512, 512), 0);

    let values = [10.0, 2.0, 50.0, 4.0, 100.0];
    assert_eq!(percentile_nearest_rank(&values, 50.0), Ok(10.0));
    assert_eq!(percentile_nearest_rank(&values, 99.0), Ok(100.0));
    assert_eq!(
        percentile_nearest_rank(&[], 95.0),
        Err(OverrunGuardError::EmptyTelemetryWindow)
    );
}

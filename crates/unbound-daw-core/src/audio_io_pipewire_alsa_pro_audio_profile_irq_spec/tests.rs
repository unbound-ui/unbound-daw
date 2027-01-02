use std::collections::BTreeSet;

use super::{
    AlsaSampleFormat, ClockSyncSource, IrqBatchMode, IrqBatchPolicy, PipeWireCardProfile,
    PipeWireNodeConfig, ProAudioClockConfig, ProAudioGraphSpec, ResampleQualityMode, SpecError,
    calculate_roundtrip_latency_us, recommend_quantum_for_latency,
};

fn build_default_node(name: &str, rate: u32, quantum: u32) -> PipeWireNodeConfig {
    let mut assigned = BTreeSet::new();
    assigned.insert(0);
    assigned.insert(1);
    PipeWireNodeConfig {
        node_name: name.to_string(),
        profile: PipeWireCardProfile::ProAudio,
        sample_format: AlsaSampleFormat::S32Le,
        channel_count: 8,
        clock_rate_hz: rate,
        requested_quantum: quantum,
        resample_mode: ResampleQualityMode::Disabled,
        irq_policy: IrqBatchPolicy::default_low_latency(quantum),
        is_hardware_master: true,
        assigned_channels: assigned,
    }
}

#[test]
fn clock_default_studio_48k_is_valid() {
    let clock = ProAudioClockConfig::default_studio_48k();
    assert_eq!(clock.validate(), Ok(()));
    assert_eq!(clock.effective_quantum(), 64);
    assert!(clock.supports_rate(48_000));
    assert!(clock.supports_rate(96_000));
    assert!(!clock.supports_rate(192_000));
    assert!(clock.sync_source.is_hardware_locked());
}

#[test]
fn reject_invalid_sample_rate_and_non_pow2_quantum() {
    let mut bad_rate = ProAudioClockConfig::default_studio_48k();
    bad_rate.default_rate_hz = 47_999;
    assert_eq!(
        bad_rate.validate(),
        Err(SpecError::InvalidSampleRate(47_999))
    );

    let mut bad_quantum = ProAudioClockConfig::default_studio_48k();
    bad_quantum.default_quantum = 96;
    assert_eq!(
        bad_quantum.validate(),
        Err(SpecError::NonPowerOfTwoQuantum(96))
    );

    let mut out_of_range = ProAudioClockConfig::default_studio_48k();
    out_of_range.force_quantum = Some(2_048);
    assert_eq!(
        out_of_range.validate(),
        Err(SpecError::QuantumOutOfRange {
            quantum: 2_048,
            min: 32,
            max: 1_024
        })
    );
}

#[test]
fn reject_non_pro_audio_and_resampling() {
    let clock = ProAudioClockConfig::default_studio_48k();
    let mut node = build_default_node("alsa_output.pci-0000_01_00.0", 48_000, 64);
    node.profile = PipeWireCardProfile::DuplexStereo;
    assert_eq!(
        node.validate_against_clock(&clock),
        Err(SpecError::NonProAudioProfile(
            PipeWireCardProfile::DuplexStereo
        ))
    );

    node.profile = PipeWireCardProfile::ProAudio;
    node.resample_mode = ResampleQualityMode::SincFast;
    assert_eq!(
        node.validate_against_clock(&clock),
        Err(SpecError::ResamplingForbidden {
            requested_rate: 48_000,
            hardware_rate: 48_000
        })
    );
}

#[test]
fn irq_batch_validation_and_wakeup_metrics() {
    let policy = IrqBatchPolicy::default_low_latency(64);
    assert_eq!(policy.validate(64), Ok(()));
    assert_eq!(policy.hardware_buffer_frames(64), 192);
    assert_eq!(policy.wakeup_interval_us(64, 48_000), 1_333);
    let rate = policy.wakeup_rate_hz(64, 48_000);
    assert!((rate - 750.0).abs() < 0.001);

    let mut bad_mult = policy.clone();
    bad_mult.mode = IrqBatchMode::FixedMultiplier;
    bad_mult.batch_frames = 100;
    assert_eq!(
        bad_mult.validate(64),
        Err(SpecError::InvalidBatchMultiplier {
            batch_frames: 100,
            quantum: 64
        })
    );

    let mut bad_period = policy.clone();
    bad_period.period_count = 1;
    assert_eq!(
        bad_period.validate(64),
        Err(SpecError::InvalidPeriodCount(1))
    );
}

#[test]
fn graph_registration_audit_and_rule_export() -> Result<(), SpecError> {
    let clock = ProAudioClockConfig::default_studio_48k();
    let mut graph = ProAudioGraphSpec::new(clock.clone(), 5_000)?;
    assert_eq!(graph.validate_all(), Err(SpecError::ZeroActiveNodes));

    let node_a = build_default_node("alsa_output.studio_main", 48_000, 64);
    let node_b = build_default_node("alsa_input.studio_mic", 48_000, 64);
    graph.register_node(node_a.clone())?;
    assert_eq!(
        graph.register_node(node_a),
        Err(SpecError::DuplicateNodeName(
            "alsa_output.studio_main".to_string()
        ))
    );
    graph.register_node(node_b)?;
    assert_eq!(graph.node_count(), 2);
    assert_eq!(graph.total_active_channels(), 16);
    graph.validate_all()?;

    let reports = graph.audit_passthrough_all();
    assert_eq!(reports.len(), 2);
    assert!(reports[0].zero_resampling_verified);
    assert_eq!(reports[0].bit_depth, 32);

    let rules = graph.export_all_rules();
    assert_eq!(rules.len(), 2);
    assert_eq!(
        rules[0]
            .properties
            .get("device.profile")
            .map(String::as_str),
        Some("pro-audio")
    );
    assert_eq!(
        rules[0]
            .properties
            .get("api.alsa.disable-batch")
            .map(String::as_str),
        Some("true")
    );
    assert_eq!(
        rules[0]
            .properties
            .get("resample.quality")
            .map(String::as_str),
        Some("0")
    );

    let removed = graph.remove_node("alsa_input.studio_mic")?;
    assert_eq!(removed.node_name, "alsa_input.studio_mic");
    assert_eq!(graph.node_count(), 1);
    Ok(())
}

#[test]
fn latency_budget_and_quantum_recommendation() {
    let latency = calculate_roundtrip_latency_us(192, 256, 48_000);
    assert_eq!(latency, 4_256);

    let recommended = recommend_quantum_for_latency(5_000, 3, 48_000);
    assert_eq!(recommended, Some(64));

    let impossible = recommend_quantum_for_latency(100, 4, 48_000);
    assert_eq!(impossible, None);

    let clock = ProAudioClockConfig::default_studio_48k();
    let mut strict_graph = match ProAudioGraphSpec::new(clock, 1_000) {
        Ok(g) => g,
        Err(e) => {
            assert_eq!(e, SpecError::ZeroActiveNodes);
            return;
        }
    };
    let node = build_default_node("alsa_output.strict", 48_000, 64);
    assert_eq!(strict_graph.register_node(node), Ok(()));
    assert_eq!(
        strict_graph.validate_all(),
        Err(SpecError::InvalidLatencyBudgetUs {
            actual_us: 4_256,
            budget_us: 1_000
        })
    );
}

#[test]
fn error_messages_are_simplified_chinese_and_no_overrun_false_positive() -> Result<(), SpecError> {
    let err = SpecError::ResamplingForbidden {
        requested_rate: 44_100,
        hardware_rate: 48_000,
    };
    assert!(err.to_string().contains("无重采样直通规范"));

    assert_eq!(AlsaSampleFormat::S24_3Le.bytes_per_sample(), 3);
    assert!(AlsaSampleFormat::S24_3Le.is_lossless_24bit_or_higher());
    assert!(!AlsaSampleFormat::S16Le.is_lossless_24bit_or_higher());
    assert!(!ClockSyncSource::InternalSoftware.is_hardware_locked());

    let clock = ProAudioClockConfig::default_studio_48k();
    let mut graph = ProAudioGraphSpec::new(clock, 10_000)?;
    let mut risky = build_default_node("alsa_output.jitter", 48_000, 64);
    risky.irq_policy.max_wakeup_jitter_us = 400;
    graph.register_node(risky)?;
    let flagged = graph.detect_irq_overrun_risk(100);
    assert!(flagged.contains("alsa_output.jitter"));
    Ok(())
}

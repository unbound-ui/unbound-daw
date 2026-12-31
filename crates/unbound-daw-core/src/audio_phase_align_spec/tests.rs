use super::{
    ChannelProbe, CorrelationPeak, PhaseAlignError, PhaseAlignSpec, PolarityDecision,
    ReferenceSelectionPolicy, build_alignment_summary, decide_polarity, estimate_delay_offset,
    plan_channel_alignment, select_reference_channel, validate_peak_confidence,
};

fn build_impulse_signal(len: usize, impulse_index: usize, polarity: f64) -> Vec<f64> {
    let mut signal = vec![0.0; len];
    if impulse_index < len {
        signal[impulse_index] = polarity;
    }
    if impulse_index + 1 < len {
        signal[impulse_index + 1] = polarity * 0.45;
    }
    if impulse_index > 0 && impulse_index - 1 < len {
        signal[impulse_index - 1] = polarity * 0.35;
    }
    signal
}

fn make_probe(
    channel_id: u32,
    name: &str,
    rms_energy: f64,
    noise_floor_rms: f64,
    first_transient_sample: Option<usize>,
    group_distance_meters: f64,
) -> ChannelProbe {
    ChannelProbe {
        channel_id,
        name: name.to_string(),
        rms_energy,
        noise_floor_rms,
        first_transient_sample,
        group_distance_meters,
    }
}

#[test]
fn default_spec_computes_window_and_distance() -> Result<(), PhaseAlignError> {
    let spec = PhaseAlignSpec::default_for_sample_rate(48_000)?;
    assert_eq!(spec.max_search_window_samples()?, 1_440);
    let dist = spec.max_acoustic_distance_meters()?;
    assert!((dist - 10.29).abs() < 1e-6);
    Ok(())
}

#[test]
fn invalid_spec_parameters_return_chinese_errors() {
    let bad_rate = PhaseAlignSpec::default_for_sample_rate(4_000);
    match bad_rate {
        Err(err) => assert!(err.to_string().contains("采样率超出合法范围")),
        Ok(_) => assert!(false),
    }

    let mut bad_window = match PhaseAlignSpec::default_for_sample_rate(48_000) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    bad_window.max_search_window_ms = 500.0;
    match bad_window.validate() {
        Err(err) => assert!(err.to_string().contains("最大搜索窗时长超出合法范围")),
        Ok(_) => assert!(false),
    }

    let mut bad_polarity = match PhaseAlignSpec::default_for_sample_rate(48_000) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    bad_polarity.polarity_invert_threshold = 0.10;
    match bad_polarity.validate() {
        Err(err) => assert!(err.to_string().contains("极性反转决策阈值超出合法范围")),
        Ok(_) => assert!(false),
    }
}

#[test]
fn reference_selection_policies_work_deterministically() -> Result<(), PhaseAlignError> {
    let probes = vec![
        make_probe(10, "军鼓底麦", 0.25, 0.008, Some(40), 0.8),
        make_probe(20, "军鼓顶麦", 0.42, 0.005, Some(22), 0.5),
        make_probe(30, "房间左麦", 0.18, 0.002, Some(80), 0.2),
    ];

    let mut spec = PhaseAlignSpec::default_for_sample_rate(48_000)?;
    spec.reference_policy = ReferenceSelectionPolicy::HighestRmsEnergy;
    assert_eq!(select_reference_channel(&spec, &probes)?, 20);

    spec.reference_policy = ReferenceSelectionPolicy::LowestNoiseFloor;
    assert_eq!(select_reference_channel(&spec, &probes)?, 30);

    spec.reference_policy = ReferenceSelectionPolicy::EarliestTransient;
    assert_eq!(select_reference_channel(&spec, &probes)?, 20);

    spec.reference_policy = ReferenceSelectionPolicy::ClosestToGroupCentroid;
    assert_eq!(select_reference_channel(&spec, &probes)?, 30);

    spec.reference_policy = ReferenceSelectionPolicy::ExplicitChannel(10);
    assert_eq!(select_reference_channel(&spec, &probes)?, 10);
    Ok(())
}

#[test]
fn polarity_decision_respects_threshold() -> Result<(), PhaseAlignError> {
    let spec = PhaseAlignSpec::default_for_sample_rate(48_000)?;
    assert_eq!(decide_polarity(&spec, 0.85)?, PolarityDecision::Normal);
    assert_eq!(decide_polarity(&spec, -0.85)?, PolarityDecision::Invert);
    assert_eq!(decide_polarity(&spec, 0.30)?, PolarityDecision::Ambiguous);
    assert_eq!(decide_polarity(&spec, -0.30)?, PolarityDecision::Ambiguous);
    Ok(())
}

#[test]
fn peak_confidence_validation_enforces_ratio_and_magnitude() -> Result<(), PhaseAlignError> {
    let spec = PhaseAlignSpec::default_for_sample_rate(48_000)?;
    let valid_peak = CorrelationPeak {
        lag_samples: 5,
        signed_peak: -0.92,
        secondary_peak_abs: 0.30,
        sub_sample_offset: 0.12,
    };
    let ratio = validate_peak_confidence(&spec, &valid_peak)?;
    assert!(ratio > 3.0);

    let weak_ratio = CorrelationPeak {
        lag_samples: 5,
        signed_peak: 0.60,
        secondary_peak_abs: 0.50,
        sub_sample_offset: 0.0,
    };
    match validate_peak_confidence(&spec, &weak_ratio) {
        Err(PhaseAlignError::LowPeakConfidence { .. }) => {}
        _ => assert!(false),
    }

    let weak_mag = CorrelationPeak {
        lag_samples: 2,
        signed_peak: 0.20,
        secondary_peak_abs: 0.05,
        sub_sample_offset: 0.0,
    };
    match validate_peak_confidence(&spec, &weak_mag) {
        Err(PhaseAlignError::LowCorrelationMagnitude { .. }) => {}
        _ => assert!(false),
    }
    Ok(())
}

#[test]
fn estimate_delay_and_polarity_for_inverted_shifted_mic() -> Result<(), PhaseAlignError> {
    let mut spec = PhaseAlignSpec::default_for_sample_rate(8_000)?;
    spec.max_search_window_ms = 2.0;

    let reference = build_impulse_signal(128, 40, 1.0);
    let target = build_impulse_signal(128, 47, -1.0);

    let peak = estimate_delay_offset(&spec, &reference, &target)?;
    assert_eq!(peak.lag_samples, 7);
    assert!(peak.signed_peak < -0.95);

    let plan = plan_channel_alignment(&spec, 1, 2, &reference, &target)?;
    assert_eq!(plan.delay_offset_samples, 7);
    assert_eq!(plan.polarity, PolarityDecision::Invert);
    assert!(plan.confident);
    Ok(())
}

#[test]
fn build_summary_aligns_non_reference_channels() -> Result<(), PhaseAlignError> {
    let mut spec = PhaseAlignSpec::default_for_sample_rate(8_000)?;
    spec.max_search_window_ms = 2.0;
    spec.reference_policy = ReferenceSelectionPolicy::HighestRmsEnergy;

    let probes = vec![
        make_probe(1, "顶麦参考", 0.50, 0.004, Some(40), 0.1),
        make_probe(2, "底麦反相", 0.30, 0.006, Some(43), 0.2),
        make_probe(3, "近场延迟", 0.25, 0.005, Some(36), 0.4),
    ];
    let s1 = build_impulse_signal(128, 40, 1.0);
    let s2 = build_impulse_signal(128, 43, -1.0);
    let s3 = build_impulse_signal(128, 36, 1.0);
    let signals: Vec<&[f64]> = vec![&s1, &s2, &s3];

    let summary = build_alignment_summary(&spec, &probes, &signals)?;
    assert_eq!(summary.reference_channel_id, 1);
    assert_eq!(summary.plans.len(), 2);

    assert_eq!(summary.plans[0].channel_id, 2);
    assert_eq!(summary.plans[0].delay_offset_samples, 3);
    assert_eq!(summary.plans[0].polarity, PolarityDecision::Invert);

    assert_eq!(summary.plans[1].channel_id, 3);
    assert_eq!(summary.plans[1].delay_offset_samples, -4);
    assert_eq!(summary.plans[1].polarity, PolarityDecision::Normal);
    Ok(())
}

#[test]
fn duplicate_channel_id_and_short_signal_rejected() -> Result<(), PhaseAlignError> {
    let spec = PhaseAlignSpec::default_for_sample_rate(8_000)?;
    let dup_probes = vec![
        make_probe(7, "麦一", 0.3, 0.01, Some(10), 0.1),
        make_probe(7, "麦二", 0.2, 0.01, Some(12), 0.2),
    ];
    match select_reference_channel(&spec, &dup_probes) {
        Err(PhaseAlignError::DuplicateChannelId { channel_id: 7 }) => {}
        _ => assert!(false),
    }

    let short_ref = vec![0.0; 8];
    let short_tgt = vec![0.0; 8];
    match estimate_delay_offset(&spec, &short_ref, &short_tgt) {
        Err(PhaseAlignError::InsufficientSamples {
            actual: 8,
            minimum: 16,
        }) => {}
        _ => assert!(false),
    }
    Ok(())
}

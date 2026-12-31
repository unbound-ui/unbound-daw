use super::{
    BandwidthBudgetConfig, CcAtomicityMode, CcCurveShape, CcEvent7Bit, CcEvent14Bit, CcRampConfig,
    CcRampConfig14Bit, MidiCcSpecError, ThinningConfig, apply_bandwidth_budget,
    combine_14bit_value, expand_14bit_to_7bit_pairs, sample_cc_ramp, sample_cc_ramp_14bit,
    split_14bit_value, thin_cc_events_7bit, validate_14bit_pair_atomicity,
};

#[test]
fn linear_ramp_generates_exact_endpoints_and_midpoint() {
    let config = CcRampConfig {
        channel: 0,
        cc: 11,
        start_tick: 0,
        end_tick: 400,
        start_value: 0,
        end_value: 100,
        step_ticks: 100,
        shape: CcCurveShape::Linear,
    };
    let events = sample_cc_ramp(&config).ok().unwrap_or_default();
    assert_eq!(events.len(), 5);
    assert_eq!(events[0].value, 0);
    assert_eq!(events[2].value, 50);
    assert_eq!(events[4].value, 100);
    assert_eq!(events[4].tick, 400);
}

#[test]
fn scurve_ramp_is_monotonic_and_respects_tension() {
    let soft = CcRampConfig {
        channel: 1,
        cc: 74,
        start_tick: 0,
        end_tick: 100,
        start_value: 0,
        end_value: 127,
        step_ticks: 10,
        shape: CcCurveShape::SCurve { tension: -0.5 },
    };
    let steep = CcRampConfig {
        shape: CcCurveShape::SCurve { tension: 0.8 },
        ..soft
    };
    let soft_events = sample_cc_ramp(&soft).ok().unwrap_or_default();
    let steep_events = sample_cc_ramp(&steep).ok().unwrap_or_default();
    assert_eq!(soft_events.len(), 11);
    assert_eq!(steep_events.len(), 11);
    assert!(steep_events[2].value <= soft_events[2].value);
    assert!(steep_events[8].value >= soft_events[8].value);
    for pair in steep_events.windows(2) {
        assert!(pair[1].value >= pair[0].value);
    }
}

#[test]
fn step_ramp_handles_hold_start_and_immediate_jump() {
    let hold = CcRampConfig {
        channel: 0,
        cc: 64,
        start_tick: 0,
        end_tick: 30,
        start_value: 0,
        end_value: 127,
        step_ticks: 10,
        shape: CcCurveShape::Step { hold_start: true },
    };
    let jump = CcRampConfig {
        shape: CcCurveShape::Step { hold_start: false },
        ..hold
    };
    let hold_events = sample_cc_ramp(&hold).ok().unwrap_or_default();
    let jump_events = sample_cc_ramp(&jump).ok().unwrap_or_default();
    assert_eq!(hold_events[1].value, 0);
    assert_eq!(hold_events[2].value, 0);
    assert_eq!(hold_events[3].value, 127);
    assert_eq!(jump_events[0].value, 0);
    assert_eq!(jump_events[1].value, 127);
    assert_eq!(jump_events[2].value, 127);
}

#[test]
fn single_tick_ramp_emits_end_value() {
    let config = CcRampConfig {
        channel: 2,
        cc: 1,
        start_tick: 50,
        end_tick: 50,
        start_value: 10,
        end_value: 99,
        step_ticks: 10,
        shape: CcCurveShape::Linear,
    };
    let events = sample_cc_ramp(&config).ok().unwrap_or_default();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].tick, 50);
    assert_eq!(events[0].value, 99);
}

#[test]
fn ramp_14bit_and_split_combine_roundtrip() {
    let pair = split_14bit_value(12_345).ok();
    assert_eq!(pair, Some((96, 57)));
    assert_eq!(combine_14bit_value(96, 57).ok(), Some(12_345));
    assert!(matches!(
        split_14bit_value(16_384),
        Err(MidiCcSpecError::InvalidValue14Bit { value: 16_384 })
    ));
    assert!(matches!(
        combine_14bit_value(128, 0),
        Err(MidiCcSpecError::InvalidValue7Bit { value: 128 })
    ));

    let config = CcRampConfig14Bit {
        channel: 0,
        msb_cc: 1,
        start_tick: 0,
        end_tick: 200,
        start_value: 0,
        end_value: 16_383,
        step_ticks: 50,
        shape: CcCurveShape::Linear,
    };
    let events = sample_cc_ramp_14bit(&config).ok().unwrap_or_default();
    assert_eq!(events.len(), 5);
    assert_eq!(events[0].value, 0);
    assert_eq!(events[4].value, 16_383);
}

#[test]
fn invalid_ramp_parameters_return_chinese_errors() {
    let bad_channel = CcRampConfig {
        channel: 16,
        cc: 1,
        start_tick: 0,
        end_tick: 10,
        start_value: 0,
        end_value: 10,
        step_ticks: 5,
        shape: CcCurveShape::Linear,
    };
    let err = sample_cc_ramp(&bad_channel).err();
    assert!(matches!(
        err,
        Some(MidiCcSpecError::InvalidChannel { channel: 16 })
    ));
    if let Some(error) = err {
        assert!(error.message().contains("通道"));
        assert_eq!(error.to_string(), error.message());
    }

    let bad_cc = CcRampConfig {
        channel: 0,
        cc: 128,
        ..bad_channel
    };
    assert!(matches!(
        sample_cc_ramp(&bad_cc),
        Err(MidiCcSpecError::InvalidCcNumber { cc: 128 })
    ));

    let bad_range = CcRampConfig {
        channel: 0,
        cc: 1,
        start_tick: 20,
        end_tick: 10,
        ..bad_channel
    };
    assert!(matches!(
        sample_cc_ramp(&bad_range),
        Err(MidiCcSpecError::InvalidRampRange)
    ));

    let bad_step = CcRampConfig {
        channel: 0,
        cc: 1,
        step_ticks: 0,
        ..bad_channel
    };
    assert!(matches!(
        sample_cc_ramp(&bad_step),
        Err(MidiCcSpecError::InvalidStepInterval)
    ));

    let bad_tension = CcRampConfig {
        channel: 0,
        cc: 1,
        shape: CcCurveShape::SCurve { tension: 1.5 },
        ..bad_channel
    };
    assert!(matches!(
        sample_cc_ramp(&bad_tension),
        Err(MidiCcSpecError::InvalidCurveTension)
    ));

    let too_many = CcRampConfig {
        channel: 0,
        cc: 1,
        start_tick: 0,
        end_tick: 20_000,
        step_ticks: 1,
        ..bad_channel
    };
    assert!(matches!(
        sample_cc_ramp(&too_many),
        Err(MidiCcSpecError::TooManyRampPoints { .. })
    ));
}

#[test]
fn thinning_preserves_extrema_and_inflection_while_dropping_collinear_points() {
    let raw = vec![
        CcEvent7Bit {
            tick: 0,
            channel: 0,
            cc: 11,
            value: 0,
        },
        CcEvent7Bit {
            tick: 10,
            channel: 0,
            cc: 11,
            value: 10,
        },
        CcEvent7Bit {
            tick: 20,
            channel: 0,
            cc: 11,
            value: 20,
        },
        CcEvent7Bit {
            tick: 30,
            channel: 0,
            cc: 11,
            value: 30,
        },
        CcEvent7Bit {
            tick: 40,
            channel: 0,
            cc: 11,
            value: 100,
        },
        CcEvent7Bit {
            tick: 50,
            channel: 0,
            cc: 11,
            value: 60,
        },
        CcEvent7Bit {
            tick: 60,
            channel: 0,
            cc: 11,
            value: 20,
        },
        CcEvent7Bit {
            tick: 70,
            channel: 0,
            cc: 11,
            value: 25,
        },
        CcEvent7Bit {
            tick: 80,
            channel: 0,
            cc: 11,
            value: 50,
        },
        CcEvent7Bit {
            tick: 90,
            channel: 0,
            cc: 11,
            value: 75,
        },
        CcEvent7Bit {
            tick: 100,
            channel: 0,
            cc: 11,
            value: 100,
        },
    ];
    let config = ThinningConfig {
        value_tolerance: 2,
        min_tick_gap: 10,
        preserve_extrema: true,
        preserve_inflection: true,
    };
    let report = thin_cc_events_7bit(&raw, &config).ok();
    assert!(report.is_some());
    if let Some(rep) = report {
        assert_eq!(rep.original_count, 11);
        assert!(rep.dropped_count >= 2);
        assert!(rep.extrema_kept >= 2);
        let kept_values: Vec<u8> = rep.events.iter().map(|event| event.value).collect();
        assert!(kept_values.contains(&100));
        assert!(kept_values.contains(&20));
        assert_eq!(rep.events[0].tick, 0);
        assert_eq!(rep.events[rep.events.len() - 1].tick, 100);
    }

    assert!(matches!(
        thin_cc_events_7bit(&[], &config),
        Err(MidiCcSpecError::EmptyPointSequence)
    ));
    let zero_tol = ThinningConfig {
        value_tolerance: 0,
        ..config
    };
    assert!(matches!(
        thin_cc_events_7bit(&raw, &zero_tol),
        Err(MidiCcSpecError::InvalidTolerance)
    ));
    let non_mono = vec![raw[2], raw[1]];
    assert!(matches!(
        thin_cc_events_7bit(&non_mono, &config),
        Err(MidiCcSpecError::NonMonotonicTicks)
    ));
}

#[test]
fn pair_atomicity_validates_strict_and_adjacent_modes() {
    let source = vec![
        CcEvent14Bit {
            tick: 0,
            channel: 0,
            msb_cc: 1,
            value: 8_192,
        },
        CcEvent14Bit {
            tick: 10,
            channel: 0,
            msb_cc: 11,
            value: 15_000,
        },
    ];
    let expanded = expand_14bit_to_7bit_pairs(&source).ok().unwrap_or_default();
    assert_eq!(expanded.len(), 4);

    let validated = validate_14bit_pair_atomicity(&expanded, CcAtomicityMode::StrictSameTick).ok();
    assert_eq!(validated, Some(source.clone()));

    let mut adjacent = expanded.clone();
    adjacent[1].tick = 1;
    assert!(matches!(
        validate_14bit_pair_atomicity(&adjacent, CcAtomicityMode::StrictSameTick),
        Err(MidiCcSpecError::SplitPairAcrossTick {
            msb_cc: 1,
            lsb_cc: 33,
            msb_tick: 0,
            lsb_tick: 1,
        })
    ));
    assert!(validate_14bit_pair_atomicity(&adjacent, CcAtomicityMode::AllowAdjacentTick).is_ok());

    let orphan_lsb = vec![CcEvent7Bit {
        tick: 5,
        channel: 0,
        cc: 33,
        value: 12,
    }];
    assert!(matches!(
        validate_14bit_pair_atomicity(&orphan_lsb, CcAtomicityMode::StrictSameTick),
        Err(MidiCcSpecError::OrphanLsb {
            msb_cc: 1,
            lsb_cc: 33,
            tick: 5,
        })
    ));

    let incomplete_msb = vec![CcEvent7Bit {
        tick: 5,
        channel: 0,
        cc: 7,
        value: 64,
    }];
    assert!(matches!(
        validate_14bit_pair_atomicity(&incomplete_msb, CcAtomicityMode::StrictSameTick),
        Err(MidiCcSpecError::IncompleteMsbPair {
            msb_cc: 7,
            lsb_cc: 39,
            tick: 5,
        })
    ));

    assert!(matches!(
        expand_14bit_to_7bit_pairs(&[CcEvent14Bit {
            tick: 0,
            channel: 0,
            msb_cc: 32,
            value: 100,
        }]),
        Err(MidiCcSpecError::InvalidMsbCc { cc: 32 })
    ));
}

#[test]
fn bandwidth_budget_throttles_bursts_and_validates_config() {
    let default_cfg = BandwidthBudgetConfig::default();
    assert_eq!(default_cfg.bytes_per_message, 3);

    let tight_cfg = BandwidthBudgetConfig {
        max_bytes_per_second: 10,
        burst_bytes: 6,
        ticks_per_second: 100.0,
        bytes_per_message: 3,
    };
    let events = vec![
        CcEvent7Bit {
            tick: 0,
            channel: 0,
            cc: 11,
            value: 10,
        },
        CcEvent7Bit {
            tick: 0,
            channel: 0,
            cc: 11,
            value: 20,
        },
        CcEvent7Bit {
            tick: 0,
            channel: 0,
            cc: 11,
            value: 30,
        },
        CcEvent7Bit {
            tick: 100,
            channel: 0,
            cc: 11,
            value: 40,
        },
    ];
    let report = apply_bandwidth_budget(&events, &tight_cfg).ok();
    assert!(report.is_some());
    if let Some(rep) = report {
        assert_eq!(rep.allowed.len(), 3);
        assert_eq!(rep.deferred.len(), 1);
        assert_eq!(rep.dropped.len(), 0);
        assert_eq!(rep.bytes_sent, 9);
        assert!(rep.peak_bucket_usage >= 0.99);
    }

    let bad_budget = BandwidthBudgetConfig {
        max_bytes_per_second: 0,
        ..tight_cfg
    };
    assert!(matches!(
        apply_bandwidth_budget(&events, &bad_budget),
        Err(MidiCcSpecError::InvalidBandwidthBudget)
    ));

    let bad_tps = BandwidthBudgetConfig {
        ticks_per_second: f64::NAN,
        ..tight_cfg
    };
    assert!(matches!(
        apply_bandwidth_budget(&events, &bad_tps),
        Err(MidiCcSpecError::InvalidTicksPerSecond)
    ));
}

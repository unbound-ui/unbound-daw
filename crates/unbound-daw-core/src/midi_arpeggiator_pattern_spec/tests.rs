use super::*;

fn sample_cmaj7_chord() -> Vec<ArpInputNote> {
    vec![
        ArpInputNote::new(60, 96, 0),
        ArpInputNote::new(64, 96, 1),
        ArpInputNote::new(67, 96, 2),
        ArpInputNote::new(71, 96, 3),
    ]
}

#[test]
fn ppq_and_rate_ticks_align_with_timebase_960() {
    assert_eq!(SPEC_PPQ, 960);
    assert_eq!(ArpRate::Quarter.step_ticks(), 960);
    assert_eq!(ArpRate::QuarterTriplet.step_ticks(), 640);
    assert_eq!(ArpRate::Eighth.step_ticks(), 480);
    assert_eq!(ArpRate::EighthTriplet.step_ticks(), 320);
    assert_eq!(ArpRate::Sixteenth.step_ticks(), 240);
    assert_eq!(ArpRate::SixteenthTriplet.step_ticks(), 160);
    assert_eq!(ArpRate::ThirtySecond.step_ticks(), 120);
    assert_eq!(ArpRate::ThirtySecondTriplet.step_ticks(), 80);
    assert_eq!(ArpRate::SixtyFourth.step_ticks(), 60);
    assert_eq!(ArpRate::SixtyFourthTriplet.step_ticks(), 40);

    let triplet_count = ArpRate::ALL.iter().filter(|r| r.is_triplet()).count();
    assert_eq!(triplet_count, 5);
}

#[test]
fn euclidean_classic_rhythms_match_bjorklund_theory() {
    let tresillo = EuclideanPattern::new(8, 3, 0);
    assert!(tresillo.is_ok());
    if let Ok(pat) = tresillo {
        assert_eq!(pat.pulse_positions(), vec![0, 3, 6]);
        assert_eq!(pat.active_count(), 3);
        assert_eq!(pat.density_permille(), 375);
    }

    let cinquillo = EuclideanPattern::new(8, 5, 0);
    assert!(cinquillo.is_ok());
    if let Ok(pat) = cinquillo {
        assert_eq!(pat.pulse_positions(), vec![0, 2, 3, 5, 6]);
        assert_eq!(pat.active_count(), 5);
    }

    let rotated = EuclideanPattern::new(8, 3, 1);
    assert!(rotated.is_ok());
    if let Ok(pat) = rotated {
        assert_eq!(pat.pulse_positions(), vec![1, 4, 7]);
    }

    let empty = EuclideanPattern::new(8, 0, 0);
    assert!(empty.is_ok());
    if let Ok(pat) = empty {
        assert_eq!(pat.active_count(), 0);
        assert!(pat.pulse_positions().is_empty());
    }

    let full = EuclideanPattern::new(8, 8, 0);
    assert!(full.is_ok());
    if let Ok(pat) = full {
        assert_eq!(pat.active_count(), 8);
        assert_eq!(pat.density_permille(), 1000);
    }
}

#[test]
fn validation_rejects_out_of_range_parameters_with_chinese_errors() {
    let err_steps = EuclideanPattern::new(0, 0, 0);
    assert_eq!(
        err_steps,
        Err(ArpeggiatorSpecError::InvalidStepCount {
            steps: 0,
            limit: MAX_ARP_STEPS,
        })
    );
    if let Err(err) = err_steps {
        assert!(err.to_string().contains("无效的步数"));
    }

    let err_pulses = EuclideanPattern::new(8, 9, 0);
    assert_eq!(
        err_pulses,
        Err(ArpeggiatorSpecError::InvalidPulseCount {
            pulses: 9,
            steps: 8,
        })
    );

    let mut cfg = ArpPatternConfig::default_up_16th();
    cfg.gate_percent = 300;
    let res = ArpPatternSpec::build_events(&sample_cmaj7_chord(), &cfg);
    assert!(res.is_err());
    if let Err(err) = res {
        assert!(err.to_string().contains("门限比例"));
    }

    let empty_res = ArpPatternSpec::build_events(&[], &ArpPatternConfig::default_up_16th());
    assert_eq!(empty_res, Err(ArpeggiatorSpecError::EmptyInputNotes));

    let bad_scale = ScaleConstraint {
        enabled: true,
        scale_mask: 0,
    };
    assert_eq!(
        bad_scale.validate(),
        Err(ArpeggiatorSpecError::ScaleMaskEmpty)
    );
}

#[test]
fn direction_modes_produce_expected_pitch_sequences() {
    let chord = vec![
        ArpInputNote::new(60, 100, 1),
        ArpInputNote::new(64, 100, 0),
        ArpInputNote::new(67, 100, 2),
    ];

    let mut cfg = ArpPatternConfig::default_up_16th();
    cfg.steps = 6;
    cfg.pulses = 6;

    cfg.direction = ArpDirection::Up;
    let up = ArpPatternSpec::build_events(&chord, &cfg);
    assert!(up.is_ok());
    if let Ok(spec) = up {
        let pitches: Vec<u8> = spec.events.iter().map(|e| e.pitch).collect();
        assert_eq!(pitches, vec![60, 64, 67, 60, 64, 67]);
    }

    cfg.direction = ArpDirection::Down;
    let down = ArpPatternSpec::build_events(&chord, &cfg);
    assert!(down.is_ok());
    if let Ok(spec) = down {
        let pitches: Vec<u8> = spec.events.iter().map(|e| e.pitch).collect();
        assert_eq!(pitches, vec![67, 64, 60, 67, 64, 60]);
    }

    cfg.direction = ArpDirection::UpDown;
    let up_down = ArpPatternSpec::build_events(&chord, &cfg);
    assert!(up_down.is_ok());
    if let Ok(spec) = up_down {
        let pitches: Vec<u8> = spec.events.iter().map(|e| e.pitch).collect();
        assert_eq!(pitches, vec![60, 64, 67, 64, 60, 64]);
    }

    cfg.direction = ArpDirection::OrderPlayed;
    let order = ArpPatternSpec::build_events(&chord, &cfg);
    assert!(order.is_ok());
    if let Ok(spec) = order {
        let pitches: Vec<u8> = spec.events.iter().map(|e| e.pitch).collect();
        assert_eq!(pitches, vec![64, 60, 67, 64, 60, 67]);
    }
}

#[test]
fn deterministic_shuffle_is_bit_exact_for_same_seed() {
    let chord = sample_cmaj7_chord();
    let mut cfg = ArpPatternConfig::default_up_16th();
    cfg.direction = ArpDirection::DeterministicShuffle;
    cfg.seed = 2027;
    cfg.octave_span = 2;

    let run_a = ArpPatternSpec::build_events(&chord, &cfg);
    let run_b = ArpPatternSpec::build_events(&chord, &cfg);
    assert_eq!(run_a, run_b);

    cfg.seed = 2028;
    let run_c = ArpPatternSpec::build_events(&chord, &cfg);
    assert_ne!(run_a, run_c);
}

#[test]
fn swing_ratchets_and_scale_snap_behave_accurately() {
    let chord = vec![ArpInputNote::new(61, 100, 0)];
    let mut cfg = ArpPatternConfig::default_up_16th();
    cfg.steps = 2;
    cfg.pulses = 2;
    cfg.swing_percent = 60;
    cfg.ratchets_per_hit = 2;
    cfg.scale_constraint = ScaleConstraint::C_MAJOR;

    let spec = ArpPatternSpec::build_events(&chord, &cfg);
    assert!(spec.is_ok());
    if let Ok(built) = spec {
        assert_eq!(built.events.len(), 4);
        assert_eq!(built.events[0].pitch, 60);
        assert_eq!(built.events[0].start_tick, 0);
        assert_eq!(built.events[1].start_tick, 120);
        assert_eq!(built.events[2].start_tick, 288);
        assert_eq!(built.events[3].start_tick, 408);
        assert!(built.events[1].velocity < built.events[0].velocity);
    }
}

#[test]
fn legacy_ppq_normalization_converts_480_and_384_without_drift() {
    assert_eq!(normalize_legacy_tick(480, 480), Ok(960));
    assert_eq!(normalize_legacy_tick(240, 480), Ok(480));
    assert_eq!(normalize_legacy_tick(384, 384), Ok(960));
    assert_eq!(normalize_legacy_tick(192, 384), Ok(480));
    assert_eq!(
        normalize_legacy_tick(100, 0),
        Err(ArpeggiatorSpecError::InvalidSourcePpq { source_ppq: 0 })
    );
}

#[test]
fn all_builtin_presets_build_cleanly() {
    let chord = sample_cmaj7_chord();
    for preset in PatternPreset::ALL {
        let cfg = preset.config();
        let built = ArpPatternSpec::build_events(&chord, &cfg);
        assert!(built.is_ok());
        if let Ok(spec) = built {
            assert_eq!(spec.schema_version, SPEC_SCHEMA_VERSION);
            assert_eq!(spec.ppq, SPEC_PPQ);
            assert!(!spec.events.is_empty());
            assert!(!preset.label_zh().is_empty());
            assert!(!spec.unique_pitches().is_empty());
        }
    }
}

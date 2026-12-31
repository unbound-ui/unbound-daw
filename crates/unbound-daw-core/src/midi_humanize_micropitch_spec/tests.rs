use super::*;

fn sample_notes() -> Vec<MidiNoteEvent> {
    vec![
        MidiNoteEvent {
            note_id: 1,
            channel: 0,
            pitch: 60,
            velocity: 96,
            start_tick: 0,
            duration_ticks: 480,
            step_index: 0,
        },
        MidiNoteEvent {
            note_id: 2,
            channel: 0,
            pitch: 64,
            velocity: 84,
            start_tick: 480,
            duration_ticks: 480,
            step_index: 1,
        },
        MidiNoteEvent {
            note_id: 3,
            channel: 1,
            pitch: 67,
            velocity: 108,
            start_tick: 960,
            duration_ticks: 960,
            step_index: 2,
        },
        MidiNoteEvent {
            note_id: 4,
            channel: 1,
            pitch: 72,
            velocity: 72,
            start_tick: 1440,
            duration_ticks: 240,
            step_index: 3,
        },
    ]
}

#[test]
fn canonical_ppq_matches_timebase() {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(drift_curve_point_count(), 16);
}

#[test]
fn determinism_same_seed_produces_identical_fingerprint() {
    let notes = sample_notes();
    let cfg = HumanizeMicroPitchConfig::default_expressive_mpe();
    let a = apply_humanize_micropitch(&notes, &cfg);
    let b = apply_humanize_micropitch(&notes, &cfg);
    assert!(a.is_ok());
    assert!(b.is_ok());
    assert_eq!(a, b);
}

#[test]
fn different_seed_changes_fingerprint() {
    let notes = sample_notes();
    let cfg_a = HumanizeMicroPitchConfig::default_subtle();
    let mut cfg_b = cfg_a.clone();
    cfg_b.seed ^= 0x00ff_00ff;
    let plan_a = apply_humanize_micropitch(&notes, &cfg_a);
    let plan_b = apply_humanize_micropitch(&notes, &cfg_b);
    match (plan_a, plan_b) {
        (Ok(a), Ok(b)) => assert_ne!(a.summary.fingerprint, b.summary.fingerprint),
        _ => panic!("合法配置不应返回错误"),
    }
}

#[test]
fn zero_strength_preserves_original_notes() {
    let notes = sample_notes();
    let mut cfg = HumanizeMicroPitchConfig::default_vintage_analog();
    cfg.strength_bp = 0;
    let plan = match apply_humanize_micropitch(&notes, &cfg) {
        Ok(p) => p,
        Err(err) => panic!("意外错误：{err}"),
    };
    assert_eq!(plan.summary.affected_notes, 0);
    assert_eq!(plan.summary.max_abs_timing_offset_ticks, 0);
    assert_eq!(plan.summary.max_abs_velocity_offset, 0);
    assert_eq!(plan.summary.max_abs_micropitch_cents, 0.0);
    for (orig, out) in notes.iter().zip(plan.notes.iter()) {
        assert!(!out.applied);
        assert_eq!(out.start_tick, orig.start_tick);
        assert_eq!(out.velocity, orig.velocity);
        assert_eq!(out.duration_ticks, orig.duration_ticks);
        assert_eq!(out.pitch_bend_14bit, 0);
    }
}

#[test]
fn scope_filtering_works_for_offbeat_and_channel() {
    let notes = sample_notes();
    let mut cfg = HumanizeMicroPitchConfig::default_subtle();
    cfg.scope = HumanizeScope::OffbeatOnly;
    let offbeat = match apply_humanize_micropitch(&notes, &cfg) {
        Ok(p) => p,
        Err(err) => panic!("意外错误：{err}"),
    };
    assert_eq!(offbeat.summary.affected_notes, 2);
    assert!(!offbeat.notes[0].applied);
    assert!(offbeat.notes[1].applied);
    assert!(!offbeat.notes[2].applied);
    assert!(offbeat.notes[3].applied);

    cfg.scope = HumanizeScope::SelectedChannel { channel: 1 };
    let ch1 = match apply_humanize_micropitch(&notes, &cfg) {
        Ok(p) => p,
        Err(err) => panic!("意外错误：{err}"),
    };
    assert_eq!(ch1.summary.affected_notes, 2);
    assert!(!ch1.notes[0].applied);
    assert!(!ch1.notes[1].applied);
    assert!(ch1.notes[2].applied);
    assert!(ch1.notes[3].applied);
}

#[test]
fn legacy_ppq_normalization_rounds_cleanly() {
    assert_eq!(normalize_tick_to_canonical_ppq(480, 480), Ok(960));
    assert_eq!(normalize_tick_to_canonical_ppq(-240, 480), Ok(-480));
    assert_eq!(normalize_tick_to_canonical_ppq(960, 960), Ok(960));
    assert_eq!(normalize_tick_to_canonical_ppq(1, 300), Ok(3));
    assert!(normalize_tick_to_canonical_ppq(120, 0).is_err());
}

#[test]
fn pitch_bend_and_ump_encoding_roundtrip_bounds() {
    let zero_pb = cents_to_pitch_bend_14bit(0.0, 48.0);
    assert_eq!(zero_pb, Ok(0));
    let pos_pb = cents_to_pitch_bend_14bit(2400.0, 48.0);
    assert_eq!(pos_pb, Ok(4096));
    let neg_pb = cents_to_pitch_bend_14bit(-4800.0, 48.0);
    assert_eq!(neg_pb, Ok(-8192));
    assert!(cents_to_pitch_bend_14bit(5000.0, 48.0).is_err());

    let ump_c4 = match midi_pitch_with_cents_to_ump_7_25(60, 0.0) {
        Ok(v) => v,
        Err(err) => panic!("意外错误：{err}"),
    };
    assert_eq!(ump_c4 >> 25, 60);
    let ump_up = match midi_pitch_with_cents_to_ump_7_25(60, 50.0) {
        Ok(v) => v,
        Err(err) => panic!("意外错误：{err}"),
    };
    assert!(ump_up > ump_c4);
    assert!(midi_pitch_with_cents_to_ump_7_25(128, 0.0).is_err());
}

#[test]
fn drift_curve_evaluation_interpolates_smoothly() {
    let mut curve = [0.0_f32; 16];
    for (idx, slot) in curve.iter_mut().enumerate() {
        *slot = idx as f32;
    }
    assert!((eval_drift_curve(&curve, 0.0) - 0.0).abs() < 1.0e-5);
    assert!((eval_drift_curve(&curve, 1.0) - 15.0).abs() < 1.0e-5);
    assert!((eval_drift_curve(&curve, 0.5) - 7.5).abs() < 1.0e-5);
    assert!((eval_drift_curve(&curve, -1.0) - 0.0).abs() < 1.0e-5);
    assert!((eval_drift_curve(&curve, 2.0) - 15.0).abs() < 1.0e-5);
}

#[test]
fn validation_rejects_bad_config_and_returns_chinese_messages() {
    let mut cfg = HumanizeMicroPitchConfig::default_subtle();
    cfg.ppq = 10;
    let err = match cfg.validate() {
        Ok(()) => panic!("应拒绝无效 PPQ"),
        Err(e) => e,
    };
    assert!(err.to_string().contains("无效的 PPQ"));

    let mut cfg_nan = HumanizeMicroPitchConfig::default_subtle();
    cfg_nan.micropitch_depth_cents = f64::NAN;
    let err_nan = match cfg_nan.validate() {
        Ok(()) => panic!("应拒绝 NaN 参数"),
        Err(e) => e,
    };
    assert!(err_nan.to_string().contains("有限数值"));

    let empty: Vec<MidiNoteEvent> = Vec::new();
    let err_empty = match apply_humanize_micropitch(&empty, &HumanizeMicroPitchConfig::default()) {
        Ok(_) => panic!("应拒绝空音符列表"),
        Err(e) => e,
    };
    assert!(err_empty.to_string().contains("为空"));
}

#[test]
fn all_distributions_and_bias_modes_stay_within_bounds() {
    let notes = sample_notes();
    let distributions = [
        HumanizeDistribution::Uniform,
        HumanizeDistribution::Triangular,
        HumanizeDistribution::GaussianApprox,
        HumanizeDistribution::Laplace,
    ];
    let bias_modes = [
        MicroPitchBiasMode::Centered,
        MicroPitchBiasMode::WarmFlat,
        MicroPitchBiasMode::BrightSharp,
        MicroPitchBiasMode::VelocityLinked,
        MicroPitchBiasMode::PitchRegisterScaled,
    ];

    for dist in distributions {
        for bias in bias_modes {
            let mut cfg = HumanizeMicroPitchConfig::default_expressive_mpe();
            cfg.distribution = dist;
            cfg.bias_mode = bias;
            let plan = match apply_humanize_micropitch(&notes, &cfg) {
                Ok(p) => p,
                Err(err) => panic!("意外错误：{err}"),
            };
            assert_eq!(plan.summary.total_notes, notes.len());
            assert!(plan.summary.max_abs_timing_offset_ticks <= i64::from(cfg.timing_jitter_ticks));
            assert!(plan.summary.max_abs_velocity_offset <= cfg.velocity_jitter);
            assert!(plan.summary.max_abs_micropitch_cents <= 100.0);
        }
    }
}

use super::{
    ArticulationEvent, ArticulationKind, DynamicMarking, DynamicRampCommand, MAX_ARTICULATION_GAIN,
    MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, RampShape, SUBNORMAL_FLUSH_THRESHOLD,
    ScoreArticulationError, ScoreArticulationPreviewEngine,
};

#[test]
fn validates_sample_rate_and_zh_error_messages() {
    let err_low =
        ScoreArticulationPreviewEngine::new(MIN_SAMPLE_RATE_HZ - 1.0, DynamicMarking::MezzoForte);
    assert_eq!(
        err_low.err(),
        Some(ScoreArticulationError::InvalidSampleRate)
    );

    let err_high =
        ScoreArticulationPreviewEngine::new(MAX_SAMPLE_RATE_HZ + 1.0, DynamicMarking::MezzoForte);
    assert_eq!(
        err_high.err(),
        Some(ScoreArticulationError::InvalidSampleRate)
    );

    let err_nan = ScoreArticulationPreviewEngine::new(f32::NAN, DynamicMarking::Piano);
    assert_eq!(
        err_nan.err(),
        Some(ScoreArticulationError::InvalidSampleRate)
    );

    assert_eq!(
        ScoreArticulationError::InvalidSampleRate.to_string(),
        "采样率必须为有限值且位于 8000 至 384000 Hz 之间"
    );
    assert_eq!(
        ScoreArticulationError::InvalidBufferLength.to_string(),
        "音频输入与输出缓冲长度不一致"
    );
    assert_eq!(
        ScoreArticulationError::InvalidRampDuration.to_string(),
        "力度渐强渐弱斜坡时长必须大于零"
    );
    assert_eq!(
        ScoreArticulationError::InvalidEventDuration.to_string(),
        "奏法包络音符时长必须大于零"
    );
}

#[test]
fn dynamic_markings_are_strictly_monotonic_from_pp_to_ff() {
    let ordered = [
        (DynamicMarking::Pianissimo, "pp"),
        (DynamicMarking::Piano, "p"),
        (DynamicMarking::MezzoPiano, "mp"),
        (DynamicMarking::MezzoForte, "mf"),
        (DynamicMarking::Forte, "f"),
        (DynamicMarking::Fortissimo, "ff"),
    ];
    let mut prev_gain = 0.0_f32;
    let mut prev_db = -100.0_f32;
    for (marking, expected_label) in ordered {
        assert_eq!(marking.label(), expected_label);
        assert!(marking.gain() > prev_gain);
        assert!(marking.db_approx() > prev_db);
        prev_gain = marking.gain();
        prev_db = marking.db_approx();
    }
}

#[test]
fn crescendo_and_decrescendo_ramp_shapes_interpolate_smoothly() -> Result<(), ScoreArticulationError>
{
    for shape in [
        RampShape::Linear,
        RampShape::ExponentialSmooth,
        RampShape::SCurve,
    ] {
        let mut engine = ScoreArticulationPreviewEngine::new(48_000.0, DynamicMarking::Pianissimo)?;
        engine.schedule_dynamic_ramp(DynamicRampCommand {
            start_marking: DynamicMarking::Pianissimo,
            target_marking: DynamicMarking::Fortissimo,
            duration_samples: 128,
            shape,
        })?;
        let input = [1.0_f32; 129];
        let mut output = [0.0_f32; 129];
        let stats = engine.process_mono_no_alloc(&input, &mut output, None)?;
        assert_eq!(stats.sample_position, 129);
        assert!((stats.current_dynamic_gain - DynamicMarking::Fortissimo.gain()).abs() < 1e-5);
        assert!(engine.current_dynamic_gain() > DynamicMarking::Pianissimo.gain());

        let mut decresc = ScoreArticulationPreviewEngine::new(48_000.0, DynamicMarking::Forte)?;
        decresc.schedule_dynamic_ramp(DynamicRampCommand {
            start_marking: DynamicMarking::Forte,
            target_marking: DynamicMarking::Piano,
            duration_samples: 64,
            shape,
        })?;
        let in_dec = [1.0_f32; 65];
        let mut out_dec = [0.0_f32; 65];
        let stats_dec = decresc.process_mono_no_alloc(&in_dec, &mut out_dec, None)?;
        assert!((stats_dec.current_dynamic_gain - DynamicMarking::Piano.gain()).abs() < 1e-5);
    }

    let mut bad = ScoreArticulationPreviewEngine::new(48_000.0, DynamicMarking::Piano)?;
    let err = bad.schedule_dynamic_ramp(DynamicRampCommand {
        start_marking: DynamicMarking::Piano,
        target_marking: DynamicMarking::Forte,
        duration_samples: 0,
        shape: RampShape::Linear,
    });
    assert_eq!(err, Err(ScoreArticulationError::InvalidRampDuration));
    Ok(())
}

#[test]
fn staccato_cuts_tail_early_and_accent_boosts_attack() -> Result<(), ScoreArticulationError> {
    let duration = 4_800_u64;
    let input = [0.5_f32; 4_800];
    let mut out_normal = [0.0_f32; 4_800];
    let mut out_staccato = [0.0_f32; 4_800];
    let mut out_accent = [0.0_f32; 4_800];

    let mut eng_normal = ScoreArticulationPreviewEngine::new(48_000.0, DynamicMarking::MezzoForte)?;
    let mut eng_staccato =
        ScoreArticulationPreviewEngine::new(48_000.0, DynamicMarking::MezzoForte)?;
    let mut eng_accent = ScoreArticulationPreviewEngine::new(48_000.0, DynamicMarking::MezzoForte)?;

    let evt_normal = ArticulationEvent {
        kind: ArticulationKind::Normal,
        start_sample: 0,
        duration_samples: duration,
        slur_from_previous: false,
        slur_to_next: false,
        tied_continuation: false,
    };
    let evt_staccato = ArticulationEvent {
        kind: ArticulationKind::Staccato,
        ..evt_normal
    };
    let evt_accent = ArticulationEvent {
        kind: ArticulationKind::Accent,
        ..evt_normal
    };

    eng_normal.process_mono_no_alloc(&input, &mut out_normal, Some(evt_normal))?;
    eng_staccato.process_mono_no_alloc(&input, &mut out_staccato, Some(evt_staccato))?;
    let accent_stats =
        eng_accent.process_mono_no_alloc(&input, &mut out_accent, Some(evt_accent))?;

    assert!(out_normal[3_000].abs() > 0.1);
    assert_eq!(out_staccato[3_000], 0.0);
    assert!(accent_stats.peak_abs > out_normal[1_000].abs());
    Ok(())
}

#[test]
fn legato_slur_and_tie_keep_envelope_continuous() -> Result<(), ScoreArticulationError> {
    let mut engine = ScoreArticulationPreviewEngine::new(48_000.0, DynamicMarking::Forte)?;
    let input = [1.0_f32; 1_000];
    let mut out_a = [0.0_f32; 1_000];
    let mut out_b = [0.0_f32; 1_000];

    let evt_a = ArticulationEvent {
        kind: ArticulationKind::Legato,
        start_sample: 0,
        duration_samples: 1_000,
        slur_from_previous: false,
        slur_to_next: true,
        tied_continuation: false,
    };
    let evt_b = ArticulationEvent {
        kind: ArticulationKind::Legato,
        start_sample: 1_000,
        duration_samples: 1_000,
        slur_from_previous: true,
        slur_to_next: false,
        tied_continuation: true,
    };

    let stats_a = engine.process_mono_no_alloc(&input, &mut out_a, Some(evt_a))?;
    assert!(stats_a.current_envelope_gain > 0.8);

    engine.process_mono_no_alloc(&input, &mut out_b, Some(evt_b))?;
    assert!(out_b[0] > 0.6);
    assert!((out_b[0] - out_a[999]).abs() < 0.05);
    Ok(())
}

#[test]
fn sanitizes_nan_inf_subnormal_and_overrange_samples() -> Result<(), ScoreArticulationError> {
    let mut engine = ScoreArticulationPreviewEngine::new(48_000.0, DynamicMarking::Fortissimo)?;
    let subnormal = SUBNORMAL_FLUSH_THRESHOLD * 0.25;
    let in_l = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        subnormal,
        -subnormal,
        10.0,
        -10.0,
        0.25,
    ];
    let in_r = [0.1, f32::NAN, 0.2, subnormal, 0.3, -5.0, f32::INFINITY, 0.5];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];

    let evt = ArticulationEvent {
        kind: ArticulationKind::Normal,
        start_sample: 0,
        duration_samples: 2_000,
        slur_from_previous: false,
        slur_to_next: false,
        tied_continuation: true,
    };
    let stats = engine.process_stereo_no_alloc(&in_l, &in_r, &mut out_l, &mut out_r, Some(evt))?;
    assert!(stats.sanitized_count >= 5);
    assert!(stats.subnormal_flushed_count >= 3);
    assert!(stats.peak_abs <= MAX_ARTICULATION_GAIN);
    for sample in out_l.iter().chain(out_r.iter()) {
        assert!(sample.is_finite());
        assert!(*sample == 0.0 || sample.abs() >= SUBNORMAL_FLUSH_THRESHOLD);
    }
    Ok(())
}

#[test]
fn rejects_mismatched_buffers_and_zero_duration_events() -> Result<(), ScoreArticulationError> {
    let mut engine = ScoreArticulationPreviewEngine::new(44_100.0, DynamicMarking::MezzoPiano)?;
    let input = [0.0_f32; 32];
    let mut bad_out = [0.0_f32; 16];
    assert_eq!(
        engine.process_mono_no_alloc(&input, &mut bad_out, None),
        Err(ScoreArticulationError::InvalidBufferLength)
    );

    let mut good_out = [0.0_f32; 32];
    let mut out_r = [0.0_f32; 32];
    let bad_r = [0.0_f32; 16];
    assert_eq!(
        engine.process_stereo_no_alloc(&input, &bad_r, &mut good_out, &mut out_r, None),
        Err(ScoreArticulationError::InvalidBufferLength)
    );

    let zero_evt = ArticulationEvent {
        kind: ArticulationKind::Normal,
        start_sample: 0,
        duration_samples: 0,
        slur_from_previous: false,
        slur_to_next: false,
        tied_continuation: false,
    };
    assert_eq!(
        engine.process_mono_no_alloc(&input, &mut good_out, Some(zero_evt)),
        Err(ScoreArticulationError::InvalidEventDuration)
    );
    assert_eq!(
        engine.process_stereo_no_alloc(&input, &input, &mut good_out, &mut out_r, Some(zero_evt)),
        Err(ScoreArticulationError::InvalidEventDuration)
    );
    Ok(())
}

#[test]
fn deterministic_across_multiple_sample_rates_and_reset_seek() -> Result<(), ScoreArticulationError>
{
    for sr in [44_100.0_f32, 48_000.0, 88_200.0, 96_000.0] {
        let mut a = ScoreArticulationPreviewEngine::new(sr, DynamicMarking::Piano)?;
        let mut b = ScoreArticulationPreviewEngine::new(sr, DynamicMarking::Piano)?;
        assert_eq!(a.sample_rate_hz(), sr);
        assert_eq!(a.sample_position(), 0);

        let ramp = DynamicRampCommand {
            start_marking: DynamicMarking::Piano,
            target_marking: DynamicMarking::Forte,
            duration_samples: 256,
            shape: RampShape::SCurve,
        };
        a.schedule_dynamic_ramp(ramp)?;
        b.schedule_dynamic_ramp(ramp)?;

        let evt = ArticulationEvent {
            kind: ArticulationKind::Accent,
            start_sample: 0,
            duration_samples: 512,
            slur_from_previous: false,
            slur_to_next: false,
            tied_continuation: false,
        };
        let input = [0.4_f32; 512];
        let mut out_a = [0.0_f32; 512];
        let mut out_b = [0.0_f32; 512];

        let stats_a = a.process_mono_no_alloc(&input, &mut out_a, Some(evt))?;
        let stats_b = b.process_mono_no_alloc(&input, &mut out_b, Some(evt))?;
        assert_eq!(out_a, out_b);
        assert_eq!(stats_a, stats_b);

        a.seek_sample(1_024);
        assert_eq!(a.sample_position(), 1_024);
        assert_eq!(a.current_envelope_gain(), 0.0);

        a.reset(DynamicMarking::MezzoPiano);
        assert_eq!(a.sample_position(), 0);
        assert_eq!(a.current_dynamic_gain(), DynamicMarking::MezzoPiano.gain());
        a.set_dynamic_immediate(DynamicMarking::Forte);
        assert_eq!(a.current_dynamic_gain(), DynamicMarking::Forte.gain());
        assert_eq!(a.compute_sample_envelope(None, 0), 0.0);
    }
    Ok(())
}

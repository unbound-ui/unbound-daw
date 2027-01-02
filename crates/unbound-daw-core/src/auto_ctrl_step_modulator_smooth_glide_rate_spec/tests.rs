use super::{
    GlideCurve, StepDirection, StepDivision, StepEntry, StepModulatorConfig, StepModulatorError,
    TriggerMode, advance_frames, apply_glide_curve, beats_to_ms, build_schedule, clamp_level,
    compute_preset_summary, effective_glide_ms, ms_to_samples, next_step_index, reset_state,
    step_duration_beats, validate_config,
};

fn sample_config() -> StepModulatorConfig {
    let mut s0 = StepEntry::new(0, 0.0);
    s0.accent = true;
    let mut s1 = StepEntry::new(1, 0.5);
    s1.glide_ms = Some(25.0);
    let mut s2 = StepEntry::new(2, 1.0);
    s2.gate_ratio = 0.5;
    let mut s3 = StepEntry::new(3, -0.5);
    s3.probability = 0.8;

    StepModulatorConfig {
        pattern_id: "bass_step_seq".to_string(),
        bpm: 120.0,
        division: StepDivision::Quarter,
        direction: StepDirection::Forward,
        trigger_mode: TriggerMode::HostSync,
        glide_curve: GlideCurve::Linear,
        default_glide_ms: 10.0,
        swing_percent: 0.0,
        step_count: 4,
        phase_offset_beats: 0.0,
        sample_rate_hz: 8_000.0,
        steps: vec![s0, s1, s2, s3],
    }
}

#[test]
fn validate_accepts_valid_config() {
    let cfg = sample_config();
    assert_eq!(validate_config(&cfg), Ok(()));
}

#[test]
fn validate_rejects_invalid_fields_with_chinese_errors() {
    let mut cfg = sample_config();
    cfg.pattern_id = "   ".to_string();
    let err = validate_config(&cfg).err();
    assert_eq!(err, Some(StepModulatorError::EmptyPatternId));
    assert!(
        StepModulatorError::EmptyPatternId
            .to_string()
            .contains("不能为空")
    );

    let mut cfg_bpm = sample_config();
    cfg_bpm.bpm = 400.0;
    assert_eq!(
        validate_config(&cfg_bpm),
        Err(StepModulatorError::InvalidBpm)
    );

    let mut cfg_sr = sample_config();
    cfg_sr.sample_rate_hz = 4_000.0;
    assert_eq!(
        validate_config(&cfg_sr),
        Err(StepModulatorError::InvalidSampleRate)
    );

    let mut cfg_len = sample_config();
    cfg_len.step_count = 8;
    assert_eq!(
        validate_config(&cfg_len),
        Err(StepModulatorError::StepLengthMismatch {
            declared: 8,
            actual: 4,
        })
    );

    let mut cfg_dup = sample_config();
    cfg_dup.steps[1].index = 0;
    assert_eq!(
        validate_config(&cfg_dup),
        Err(StepModulatorError::DuplicateStepIndex { index: 0 })
    );

    let mut cfg_range = sample_config();
    cfg_range.steps[2].index = 9;
    assert_eq!(
        validate_config(&cfg_range),
        Err(StepModulatorError::StepIndexOutOfRange { index: 9, limit: 4 })
    );

    let mut cfg_lvl = sample_config();
    cfg_lvl.steps[0].level = 1.5;
    assert_eq!(
        validate_config(&cfg_lvl),
        Err(StepModulatorError::InvalidStepLevel { index: 0 })
    );

    let mut cfg_gate = sample_config();
    cfg_gate.steps[0].gate_ratio = 0.01;
    assert_eq!(
        validate_config(&cfg_gate),
        Err(StepModulatorError::InvalidGateRatio { index: 0 })
    );

    let mut cfg_glide = sample_config();
    cfg_glide.default_glide_ms = 5_000.0;
    assert_eq!(
        validate_config(&cfg_glide),
        Err(StepModulatorError::InvalidGlideMs { index: None })
    );

    let mut cfg_step_glide = sample_config();
    cfg_step_glide.steps[1].glide_ms = Some(-1.0);
    assert_eq!(
        validate_config(&cfg_step_glide),
        Err(StepModulatorError::InvalidGlideMs { index: Some(1) })
    );

    let mut cfg_prob = sample_config();
    cfg_prob.steps[3].probability = 1.2;
    assert_eq!(
        validate_config(&cfg_prob),
        Err(StepModulatorError::InvalidProbability { index: 3 })
    );

    let mut cfg_swing = sample_config();
    cfg_swing.swing_percent = 80.0;
    assert_eq!(
        validate_config(&cfg_swing),
        Err(StepModulatorError::InvalidSwingPercent)
    );

    let mut cfg_phase = sample_config();
    cfg_phase.phase_offset_beats = -0.25;
    assert_eq!(
        validate_config(&cfg_phase),
        Err(StepModulatorError::InvalidPhaseOffset)
    );
}

#[test]
fn swing_preserves_pair_duration() {
    let even = step_duration_beats(StepDivision::Sixteenth, 50.0, 0);
    let odd = step_duration_beats(StepDivision::Sixteenth, 50.0, 1);
    assert!(even.is_ok());
    assert!(odd.is_ok());
    if let (Ok(e), Ok(o)) = (even, odd) {
        assert!((e + o - 0.5).abs() < 1e-9);
        assert!(e > o);
    }
}

#[test]
fn division_codes_and_conversions() {
    assert_eq!(StepDivision::Quarter.code(), "1/4");
    assert_eq!(StepDivision::TripletEighth.code(), "1/8T");
    assert_eq!(StepDivision::DottedQuarter.code(), "1/4D");
    assert!((beats_to_ms(1.0, 120.0) - 500.0).abs() < 1e-9);
    assert_eq!(ms_to_samples(100.0, 8_000.0), 800);
    assert_eq!(clamp_level(f64::NAN), 0.0);
    assert_eq!(clamp_level(2.0), 1.0);
    assert_eq!(clamp_level(-3.0), -1.0);
}

#[test]
fn glide_curves_and_clamping() {
    let step = StepEntry::new(0, 1.0);
    assert!((effective_glide_ms(&step, 300.0, 120.0) - 120.0).abs() < 1e-9);

    assert!((apply_glide_curve(GlideCurve::Linear, 0.0, 1.0, 0.5) - 0.5).abs() < 1e-9);
    assert!((apply_glide_curve(GlideCurve::Exponential, 0.0, 1.0, 0.5) - 0.25).abs() < 1e-9);
    assert!((apply_glide_curve(GlideCurve::Logarithmic, 0.0, 1.0, 0.5) - 0.75).abs() < 1e-9);
    assert!((apply_glide_curve(GlideCurve::SCurve, 0.0, 1.0, 0.5) - 0.5).abs() < 1e-9);
    assert!((apply_glide_curve(GlideCurve::Hold, 0.0, 1.0, 0.8) - 0.0).abs() < 1e-9);
    assert!((apply_glide_curve(GlideCurve::Hold, 0.0, 1.0, 1.0) - 1.0).abs() < 1e-9);
}

#[test]
fn direction_traversal_and_seeded_random() {
    assert_eq!(next_step_index(3, 4, StepDirection::Forward, 1, 1).0, 0);
    assert_eq!(next_step_index(0, 4, StepDirection::Backward, -1, 1).0, 3);

    let (p1, s1, _) = next_step_index(2, 4, StepDirection::PingPong, 1, 1);
    assert_eq!((p1, s1), (3, 1));
    let (p2, s2, _) = next_step_index(3, 4, StepDirection::PingPong, 1, 1);
    assert_eq!((p2, s2), (2, -1));
    let (p3, s3, _) = next_step_index(0, 4, StepDirection::PingPong, -1, 1);
    assert_eq!((p3, s3), (1, 1));

    let (r1, _, seed1) = next_step_index(0, 8, StepDirection::RandomSeeded, 1, 42);
    let (r2, _, seed2) = next_step_index(0, 8, StepDirection::RandomSeeded, 1, 42);
    assert_eq!(r1, r2);
    assert_eq!(seed1, seed2);
    assert!(r1 < 8);
}

#[test]
fn schedule_and_summary_are_consistent() {
    let cfg = sample_config();
    let schedule = build_schedule(&cfg);
    assert!(schedule.is_ok());
    if let Ok(entries) = schedule {
        assert_eq!(entries.len(), 4);
        assert!((entries[0].start_beat - 0.0).abs() < 1e-9);
        assert!((entries[1].effective_glide_ms - 25.0).abs() < 1e-9);
        assert!((entries[2].gate_end_beat - 2.5).abs() < 1e-9);
    }

    let summary = compute_preset_summary(&cfg);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.step_count, 4);
        assert_eq!(s.active_steps, 4);
        assert_eq!(s.accented_steps, 1);
        assert!(s.has_glide);
        assert!((s.min_level - (-0.5)).abs() < 1e-9);
        assert!((s.max_level - 1.0).abs() < 1e-9);
        assert!((s.total_beats - 4.0).abs() < 1e-9);
        assert!(s.tags.contains("glide"));
        assert!(s.tags.contains("accent"));
        assert_eq!(s.metadata.get("bpm").map(String::as_str), Some("120.00"));
    }
}

#[test]
fn reset_and_advance_frames_progress_through_steps() {
    let cfg = sample_config();
    let state_res = reset_state(&cfg, 1.0, false);
    assert!(state_res.is_ok());
    if let Ok(mut state) = state_res {
        assert_eq!(state.current_step, 1);
        assert!((state.active_value - 0.5).abs() < 1e-9);

        let frames_res = advance_frames(&cfg, &mut state, 4_200);
        assert!(frames_res.is_ok());
        if let Ok(frames) = frames_res {
            assert_eq!(frames.len(), 4_200);
            assert_eq!(frames[0].step_index, 1);
            assert_eq!(frames[4_199].step_index, 2);
            assert!(state.trigger_count >= 2);
            assert!(frames[4_199].smoothed_value > 0.5);
        }
    }

    let mut cfg_retrig = sample_config();
    cfg_retrig.trigger_mode = TriggerMode::NoteRetrig;
    let retrig = reset_state(&cfg_retrig, 2.5, true);
    assert!(retrig.is_ok());
    if let Ok(st) = retrig {
        assert_eq!(st.current_step, 0);
    }

    let err_zero = reset_state(&cfg, 0.0, false);
    if let Ok(mut st) = err_zero {
        assert_eq!(
            advance_frames(&cfg, &mut st, 0),
            Err(StepModulatorError::InvalidFrameCount)
        );
    }
}

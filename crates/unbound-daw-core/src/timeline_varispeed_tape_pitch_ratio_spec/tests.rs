use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn nominal_state_is_identity() -> Result<(), VarispeedError> {
    let bounds = VarispeedBounds::standard();
    let n = VarispeedState::nominal();
    assert!(approx_eq(n.ratio(), 1.0, 1e-12));
    assert!(approx_eq(n.percent_speed(), 100.0, 1e-12));
    assert!(approx_eq(n.semitones(), 0.0, 1e-12));
    assert!(approx_eq(n.cents(), 0.0, 1e-12));
    assert!(approx_eq(n.speed_delta_percent(), 0.0, 1e-12));
    assert!(n.is_nominal(1e-9));

    let inv = n.inverse(&bounds)?;
    assert!(approx_eq(inv.ratio(), 1.0, 1e-12));
    Ok(())
}

#[test]
fn octave_double_and_half_speed_link_accurately() -> Result<(), VarispeedError> {
    let bounds = VarispeedBounds::standard();
    let up = VarispeedState::from_percent_speed(200.0, &bounds)?;
    assert!(approx_eq(up.ratio(), 2.0, 1e-9));
    assert!(approx_eq(up.semitones(), 12.0, 1e-9));
    assert!(approx_eq(up.cents(), 1200.0, 1e-7));
    assert!(approx_eq(up.speed_delta_percent(), 100.0, 1e-9));
    assert_eq!(up.source_mode(), VarispeedMode::PercentSpeed);

    let down = VarispeedState::from_semitones(-12.0, &bounds)?;
    assert!(approx_eq(down.ratio(), 0.5, 1e-9));
    assert!(approx_eq(down.percent_speed(), 50.0, 1e-9));
    assert!(approx_eq(down.speed_delta_percent(), -50.0, 1e-9));
    assert_eq!(down.source_mode(), VarispeedMode::PitchSemitones);

    let round_trip = VarispeedState::from_ratio(down.ratio(), &bounds)?;
    assert!(approx_eq(round_trip.semitones(), -12.0, 1e-9));
    Ok(())
}

#[test]
fn semitone_and_cents_round_trip() -> Result<(), VarispeedError> {
    let bounds = VarispeedBounds::standard();
    let state = VarispeedState::from_cents(700.0, &bounds)?;
    assert!(approx_eq(state.semitones(), 7.0, 1e-9));
    assert!(approx_eq(state.ratio(), 2.0_f64.powf(7.0 / 12.0), 1e-9));
    let inv = state.inverse(&bounds)?;
    assert!(approx_eq(inv.semitones(), -7.0, 1e-9));
    Ok(())
}

#[test]
fn tempo_duration_and_frame_mapping() -> Result<(), VarispeedError> {
    let bounds = VarispeedBounds::standard();
    let fast = VarispeedState::from_ratio(2.0, &bounds)?;
    assert!(approx_eq(fast.effective_tempo_bpm(120.0)?, 240.0, 1e-9));
    assert!(approx_eq(fast.effective_duration_seconds(10.0)?, 5.0, 1e-9));
    assert!(approx_eq(
        fast.source_frame_from_timeline_frame(100.0)?,
        200.0,
        1e-9
    ));
    assert!(approx_eq(
        fast.timeline_frame_from_source_frame(200.0)?,
        100.0,
        1e-9
    ));

    assert!(fast.effective_tempo_bpm(0.0).is_err());
    assert!(fast.effective_duration_seconds(-1.0).is_err());
    assert!(fast.source_frame_from_timeline_frame(-0.5).is_err());
    Ok(())
}

#[test]
fn bounds_reject_out_of_range_and_non_finite() {
    let bounds = VarispeedBounds::standard();
    assert!(matches!(
        VarispeedState::from_ratio(f64::NAN, &bounds),
        Err(VarispeedError::InvalidFiniteValue("ratio"))
    ));
    assert!(matches!(
        VarispeedState::from_ratio(0.1, &bounds),
        Err(VarispeedError::RatioOutOfRange { .. })
    ));
    assert!(matches!(
        VarispeedState::from_percent_speed(500.0, &bounds),
        Err(VarispeedError::PercentSpeedOutOfRange { .. })
    ));
    assert!(matches!(
        VarispeedState::from_semitones(36.0, &bounds),
        Err(VarispeedError::SemitonesOutOfRange { .. })
    ));
    assert!(matches!(
        bounds.validate_sample_rate(4_000),
        Err(VarispeedError::InvalidSampleRate { hz: 4_000, .. })
    ));
    assert!(VarispeedBounds::new(2.0, 1.0, 8_000, 48_000, 1e-6).is_err());
}

#[test]
fn error_messages_are_chinese() {
    let err = VarispeedError::ZeroFrameCount;
    assert_eq!(err.to_string(), "音频采样帧数必须大于零");
    let err2 = VarispeedError::EmptyPresetName;
    assert_eq!(err2.to_string(), "预设名称不能为空");
}

#[test]
fn sample_rate_compensation_resample_and_keep_host() -> Result<(), VarispeedError> {
    let bounds = VarispeedBounds::standard();
    let state = VarispeedState::from_percent_speed(100.0, &bounds)?;

    let resampled = compute_sample_rate_compensation(
        96_000,
        48_000,
        &state,
        96_000,
        SampleRateCompensationPolicy::ResampleToTargetRate,
        &bounds,
    )?;
    assert!(approx_eq(resampled.clock_ratio, 2.0, 1e-9));
    assert!(approx_eq(resampled.effective_read_ratio, 2.0, 1e-9));
    assert!(approx_eq(resampled.effective_pitch_semitones, 12.0, 1e-9));
    assert_eq!(resampled.output_frames_estimate, 48_000);
    assert!(!resampled.notes.is_empty());

    let kept = compute_sample_rate_compensation(
        96_000,
        48_000,
        &state,
        96_000,
        SampleRateCompensationPolicy::KeepHostClock,
        &bounds,
    )?;
    assert!(approx_eq(kept.effective_read_ratio, 1.0, 1e-9));
    assert!(approx_eq(kept.effective_pitch_semitones, 0.0, 1e-9));
    assert_eq!(kept.output_frames_estimate, 96_000);
    Ok(())
}

#[test]
fn strict_integer_ratio_policy_enforced() -> Result<(), VarispeedError> {
    let bounds = VarispeedBounds::standard();
    let dbl = VarispeedState::from_ratio(2.0, &bounds)?;
    let ok = compute_sample_rate_compensation(
        48_000,
        48_000,
        &dbl,
        48_000,
        SampleRateCompensationPolicy::StrictIntegerRatioOnly,
        &bounds,
    )?;
    assert!(approx_eq(ok.effective_read_ratio, 2.0, 1e-9));

    let frac = VarispeedState::from_ratio(1.5, &bounds)?;
    let err = compute_sample_rate_compensation(
        48_000,
        48_000,
        &frac,
        48_000,
        SampleRateCompensationPolicy::StrictIntegerRatioOnly,
        &bounds,
    );
    assert!(matches!(err, Err(VarispeedError::NonIntegerRatio { .. })));
    Ok(())
}

#[test]
fn snap_to_nearest_semitone_respects_window() -> Result<(), VarispeedError> {
    let bounds = VarispeedBounds::standard();
    let slightly_sharp = VarispeedState::from_cents(104.0, &bounds)?;
    let snapped = slightly_sharp.snap_to_nearest_semitone_if_within(5.0, &bounds)?;
    assert!(approx_eq(snapped.semitones(), 1.0, 1e-9));

    let unsnapped = slightly_sharp.snap_to_nearest_semitone_if_within(2.0, &bounds)?;
    assert!(approx_eq(unsnapped.cents(), 104.0, 1e-7));
    Ok(())
}

#[test]
fn preset_registry_and_batch_evaluation() -> Result<(), VarispeedError> {
    let bounds = VarispeedBounds::standard();
    let mut reg = VarispeedPresetRegistry::standard_tape_presets(&bounds)?;
    assert_eq!(reg.len(), 7);
    let half = reg.get("half_speed")?;
    assert!(approx_eq(half.percent_speed(), 50.0, 1e-9));
    assert!(reg.register("half_speed", half).is_err());
    assert!(reg.register("   ", half).is_err());
    let removed = reg.remove("half_speed")?;
    assert!(approx_eq(removed.ratio(), 0.5, 1e-9));
    assert!(reg.get("half_speed").is_err());

    let mut inputs = BTreeMap::new();
    inputs.insert("clip_a".to_string(), 100.0);
    inputs.insert("clip_b".to_string(), 107.0);
    let batch = evaluate_batch_percent_speeds(&inputs, 1e-6, &bounds)?;
    assert_eq!(batch.converted.len(), 2);
    assert_eq!(batch.non_nominal_keys.len(), 1);
    assert!(batch.non_nominal_keys.contains("clip_b"));
    Ok(())
}

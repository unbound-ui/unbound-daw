use super::*;

fn assert_close(actual: f64, target_val: f64, tol: f64) -> Result<(), String> {
    if (actual - target_val).abs() <= tol {
        Ok(())
    } else {
        Err(format!(
            "浮点数值不匹配：实际={actual}，目标={target_val}，容差={tol}"
        ))
    }
}

#[test]
fn test_metadata_and_polarity_conversion() -> Result<(), String> {
    assert_eq!(spec_id(), "AUTO-CTRL-W84");
    assert_eq!(spec_version(), "1.0.0");
    let uni = PolarityMode::Unipolar;
    let bi = PolarityMode::Bipolar;
    assert_eq!(uni.bounds(), (0.0, 1.0));
    assert_eq!(bi.bounds(), (-1.0, 1.0));
    assert_eq!(uni.label_zh(), "单极性");
    assert_eq!(bi.label_zh(), "双极性");
    assert_close(uni.baseline(), 0.0, 1e-9)?;
    assert_close(uni.convert_value(0.0, bi), -1.0, 1e-9)?;
    assert_close(uni.convert_value(0.5, bi), 0.0, 1e-9)?;
    assert_close(uni.convert_value(1.0, bi), 1.0, 1e-9)?;
    assert_close(bi.convert_value(-1.0, uni), 0.0, 1e-9)?;
    assert_close(bi.convert_value(0.0, uni), 0.5, 1e-9)?;
    assert_close(bi.convert_value(1.0, uni), 1.0, 1e-9)?;
    assert!(!uni.is_valid_value(-0.2));
    assert!(!bi.is_valid_value(f64::NAN));
    Ok(())
}

#[test]
fn test_rate_sync_and_beat_divisions() -> Result<(), String> {
    let divs = [
        BeatDivision::Whole,
        BeatDivision::Half,
        BeatDivision::Quarter,
        BeatDivision::QuarterTriplet,
        BeatDivision::Eighth,
        BeatDivision::EighthDotted,
        BeatDivision::EighthTriplet,
        BeatDivision::Sixteenth,
        BeatDivision::SixteenthTriplet,
        BeatDivision::ThirtySecond,
        BeatDivision::Custom {
            numerator: 3,
            denominator: 16,
        },
    ];
    for d in divs {
        assert!(d.beats_per_step().map_err(|e| e.to_string())? > 0.0);
    }
    assert!(
        BeatDivision::Custom {
            numerator: 0,
            denominator: 4
        }
        .beats_per_step()
        .is_err()
    );

    let sync_mode = RateSyncMode::TempoSync(BeatDivision::Sixteenth);
    assert!(sync_mode.is_tempo_synced());
    assert_close(
        sync_mode
            .steps_per_second(120.0)
            .map_err(|e| e.to_string())?,
        8.0,
        1e-9,
    )?;
    assert_close(
        sync_mode
            .cycle_frequency_hz(120.0, 16)
            .map_err(|e| e.to_string())?,
        0.5,
        1e-9,
    )?;

    let free_mode = RateSyncMode::FreeHz(4.0);
    assert!(!free_mode.is_tempo_synced());
    assert_close(
        free_mode
            .steps_per_second(90.0)
            .map_err(|e| e.to_string())?,
        4.0,
        1e-9,
    )?;
    assert!(RateSyncMode::FreeHz(0.0).validate().is_err());
    assert!(sync_mode.steps_per_second(5.0).is_err());
    Ok(())
}

#[test]
fn test_swing_phase_mapper_roundtrip() -> Result<(), String> {
    let mapper = SwingPhaseMapper::new(0.25, SwingTarget::OddPairs).map_err(|e| e.to_string())?;
    assert_close(mapper.swing_ratio(), 0.25, 1e-9)?;
    assert_close(mapper.pivot(), 1.25, 1e-9)?;
    let (d1, d2) = mapper.step_duration_pair_seconds(0.125);
    assert_close(d1 + d2, 0.25, 1e-9)?;
    assert!(d1 > d2);
    for p in [0.0, 0.25, 0.5, 0.9, 1.0, 1.35, 1.75, 2.4] {
        let w = mapper.warp_step_phase(p).map_err(|e| e.to_string())?;
        let u = mapper.unwarp_step_phase(w).map_err(|e| e.to_string())?;
        assert_close(u, p, 1e-9)?;
    }
    assert!(SwingPhaseMapper::new(0.9, SwingTarget::EighthPairs).is_err());
    assert!(SwingPhaseMapper::new(0.1, SwingTarget::CustomPairWidth(0)).is_err());
    Ok(())
}

#[test]
fn test_interpolation_slew_and_quantize() -> Result<(), String> {
    assert_close(
        interpolate_step_values(
            StepInterpolationMode::StepHold,
            0.2,
            0.8,
            0.5,
            0.0,
            0.0,
            1.0,
        ),
        0.2,
        1e-9,
    )?;
    assert_close(
        interpolate_step_values(
            StepInterpolationMode::StepHold,
            0.2,
            0.8,
            1.0,
            0.0,
            0.0,
            1.0,
        ),
        0.8,
        1e-9,
    )?;
    assert_close(
        interpolate_step_values(StepInterpolationMode::Linear, 0.0, 1.0, 0.5, 0.0, 0.0, 1.0),
        0.5,
        1e-9,
    )?;
    assert_close(
        interpolate_step_values(
            StepInterpolationMode::SmoothStep,
            0.0,
            1.0,
            0.5,
            0.0,
            0.0,
            1.0,
        ),
        0.5,
        1e-9,
    )?;
    let e = interpolate_step_values(
        StepInterpolationMode::Exponential,
        0.0,
        1.0,
        0.5,
        0.5,
        0.0,
        1.0,
    );
    assert!(e > 0.0 && e < 0.5);
    assert_close(
        interpolate_step_values(StepInterpolationMode::Cosine, 0.0, 1.0, 0.5, 0.0, 0.0, 1.0),
        0.5,
        1e-9,
    )?;
    let h = interpolate_step_values(
        StepInterpolationMode::CubicHermite,
        0.2,
        0.8,
        0.5,
        0.0,
        0.0,
        1.0,
    );
    assert!(h > 0.2 && h < 0.8);
    assert_close(apply_slew_limiter(0.0, 1.0, 0.1, 2.0, 2.0), 0.2, 1e-9)?;
    assert_close(apply_slew_limiter(1.0, 0.0, 0.1, 2.0, 3.0), 0.7, 1e-9)?;
    assert_close(
        apply_quantize(0.62, PolarityMode::Unipolar, Some(5)),
        0.5,
        1e-9,
    )?;
    assert_close(
        apply_quantize(0.62, PolarityMode::Unipolar, None),
        0.62,
        1e-9,
    )?;
    Ok(())
}

#[test]
fn test_step_builders_and_prng() -> Result<(), String> {
    assert!(DeterministicPrng::new(0).is_err());
    let mut rng = DeterministicPrng::new(42).map_err(|e| e.to_string())?;
    assert_eq!(rng.state(), 42);
    assert!(rng.roll_probability(1.0));
    assert!(!rng.roll_probability(0.0));
    assert_eq!(rng.next_usize_bounded(1), 0);
    rng.reset(99).map_err(|e| e.to_string())?;
    assert_eq!(rng.state(), 99);

    let step = SequencerStep::new(0.8, StepInterpolationMode::Linear)
        .with_probability(0.75)
        .with_skip(false)
        .with_mute(false)
        .with_glide(true, 0.5, 25.0)
        .with_curve(0.2)
        .with_accent(true)
        .with_gate_ratio(0.8);
    step.validate(0, PolarityMode::Unipolar)
        .map_err(|e| e.to_string())?;
    assert!(step.should_glide(GlideMode::Always));
    assert!(step.should_glide(GlideMode::PerStep));
    assert!(step.should_glide(GlideMode::AccentOnly));
    assert!(!step.should_glide(GlideMode::Off));
    assert_close(
        step.effective_glide_fraction(0.1, GlideMode::PerStep),
        0.5,
        1e-9,
    )?;
    assert_close(
        step.effective_glide_fraction(0.1, GlideMode::Off),
        0.0,
        1e-9,
    )?;
    Ok(())
}

#[test]
fn test_cursor_directions_skip_mute_probability() -> Result<(), String> {
    let mut steps = vec![
        SequencerStep::new(0.1, StepInterpolationMode::StepHold),
        SequencerStep::new(0.2, StepInterpolationMode::StepHold).with_skip(true),
        SequencerStep::new(0.3, StepInterpolationMode::StepHold).with_mute(true),
        SequencerStep::new(0.4, StepInterpolationMode::StepHold).with_probability(0.0),
    ];
    let mut rng = DeterministicPrng::new(7).map_err(|e| e.to_string())?;
    let mut c = StepCursor::new(0, 3, PlayDirection::Forward);
    let e1 = c
        .step_once(&steps, 0, 3, PlayDirection::Forward, &mut rng)
        .map_err(|e| e.to_string())?;
    assert_eq!(e1.to_index, 2);
    assert_eq!(e1.skipped_indices, vec![1]);
    assert_eq!(e1.trigger_state, StepTriggerState::Muted);
    assert_close(e1.emitted_value, 0.0, 1e-9)?;

    let e2 = c
        .step_once(&steps, 0, 3, PlayDirection::Forward, &mut rng)
        .map_err(|e| e.to_string())?;
    assert_eq!(e2.to_index, 3);
    assert_eq!(e2.trigger_state, StepTriggerState::ProbabilityMissed);

    let e3 = c
        .step_once(&steps, 0, 3, PlayDirection::Forward, &mut rng)
        .map_err(|e| e.to_string())?;
    assert_eq!(e3.to_index, 0);
    assert!(e3.wrapped_cycle);

    steps[1].skip = false;
    let mut rev = StepCursor::new(0, 3, PlayDirection::Reverse);
    assert_eq!(
        rev.step_once(&steps, 0, 3, PlayDirection::Reverse, &mut rng)
            .map_err(|e| e.to_string())?
            .to_index,
        2
    );

    let mut pp = StepCursor::new(0, 2, PlayDirection::PingPong);
    let seq = (
        pp.step_once(&steps, 0, 2, PlayDirection::PingPong, &mut rng)
            .map_err(|e| e.to_string())?
            .to_index,
        pp.step_once(&steps, 0, 2, PlayDirection::PingPong, &mut rng)
            .map_err(|e| e.to_string())?
            .to_index,
        pp.step_once(&steps, 0, 2, PlayDirection::PingPong, &mut rng)
            .map_err(|e| e.to_string())?
            .to_index,
        pp.step_once(&steps, 0, 2, PlayDirection::PingPong, &mut rng)
            .map_err(|e| e.to_string())?
            .to_index,
    );
    assert_eq!(seq, (1, 2, 1, 0));

    let _ = pp
        .step_once(&steps, 0, 3, PlayDirection::Random, &mut rng)
        .map_err(|e| e.to_string())?;
    let nr1 = pp
        .step_once(&steps, 0, 3, PlayDirection::RandomNoRepeat, &mut rng)
        .map_err(|e| e.to_string())?;
    let nr2 = pp
        .step_once(&steps, 0, 3, PlayDirection::RandomNoRepeat, &mut rng)
        .map_err(|e| e.to_string())?;
    assert_ne!(nr1.to_index, nr2.to_index);
    let _ = pp
        .step_once(&steps, 0, 3, PlayDirection::BrownianWalk, &mut rng)
        .map_err(|e| e.to_string())?;

    for s in &mut steps {
        s.skip = true;
    }
    assert_eq!(
        c.step_once(&steps, 0, 3, PlayDirection::Forward, &mut rng),
        Err(StepSequencerError::AllStepsSkipped)
    );
    Ok(())
}

#[test]
fn test_clamp_and_modulation_matrix() -> Result<(), String> {
    let (h, hc) = ClampStrategy::HardClamp.apply(1.5, 0.0, 1.0);
    assert_close(h, 1.0, 1e-9)?;
    assert!(hc);
    let (s, sc) = ClampStrategy::SoftSaturate.apply(2.0, 0.0, 1.0);
    assert!(s > 0.5 && s <= 1.0 && sc);
    let (f, fc) = ClampStrategy::FoldBack.apply(1.25, 0.0, 1.0);
    assert_close(f, 0.75, 1e-9)?;
    assert!(fc);

    let mut matrix = ModulationDepthMatrix::new();
    matrix
        .add_target(ModulationTargetSpec::new("cutoff", 0.5, 0.0, 1.0).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    matrix
        .add_target(
            ModulationTargetSpec::new("drive", 0.5, 0.0, 1.0)
                .map_err(|e| e.to_string())?
                .with_clamp_strategy(ClampStrategy::SoftSaturate)
                .with_merge_mode(OutputMergeMode::Multiplicative),
        )
        .map_err(|e| e.to_string())?;
    matrix
        .add_target(
            ModulationTargetSpec::new("hi", 0.2, 0.0, 1.0)
                .map_err(|e| e.to_string())?
                .with_merge_mode(OutputMergeMode::Maximum),
        )
        .map_err(|e| e.to_string())?;
    matrix
        .add_target(
            ModulationTargetSpec::new("lo", 0.8, 0.0, 1.0)
                .map_err(|e| e.to_string())?
                .with_merge_mode(OutputMergeMode::Minimum),
        )
        .map_err(|e| e.to_string())?;
    matrix
        .set_route(ModulationMatrixRoute::new("l1", "cutoff", 0.8).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    matrix
        .set_route(
            ModulationMatrixRoute::new("l1", "drive", 0.5)
                .map_err(|e| e.to_string())?
                .with_invert(true),
        )
        .map_err(|e| e.to_string())?;
    matrix
        .set_route(ModulationMatrixRoute::new("l1", "hi", 0.4).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    matrix
        .set_route(ModulationMatrixRoute::new("l1", "lo", -0.4).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(matrix.target_count(), 4);
    assert_eq!(matrix.route_count(), 4);
    assert!(matrix.routed_lane_ids().contains("l1"));

    let mut outs = BTreeMap::new();
    outs.insert(String::from("l1"), 1.0);
    let evals = matrix.evaluate_targets(&outs).map_err(|e| e.to_string())?;
    let ce = evals
        .get("cutoff")
        .ok_or_else(|| String::from("缺少目标结果"))?;
    assert!(ce.was_clamped);
    assert_close(ce.clamped_value, 1.0, 1e-9)?;
    let _ = matrix.remove_target("hi").map_err(|e| e.to_string())?;
    assert_eq!(matrix.target_count(), 3);
    Ok(())
}

#[test]
fn test_lane_and_engine_end_to_end() -> Result<(), String> {
    let bi_cfg = StepLaneConfig::default_16_step_bipolar("bi");
    bi_cfg.validate().map_err(|e| e.to_string())?;

    let mut lane = StepSequencerLane::new(StepLaneConfig::default_16_step_unipolar("l1"))
        .map_err(|e| e.to_string())?;
    lane.set_step(0, SequencerStep::new(1.0, StepInterpolationMode::Linear))
        .map_err(|e| e.to_string())?;
    assert_close(
        lane.get_step(0).map_err(|e| e.to_string())?.value,
        1.0,
        1e-9,
    )?;
    lane.set_step_count(64).map_err(|e| e.to_string())?;
    assert_eq!(lane.steps().len(), 64);
    lane.set_step_count(8).map_err(|e| e.to_string())?;
    lane.set_polarity(PolarityMode::Bipolar);
    lane.set_swing(0.2, SwingTarget::OddPairs)
        .map_err(|e| e.to_string())?;
    lane.set_rate_mode(RateSyncMode::FreeHz(5.0))
        .map_err(|e| e.to_string())?;
    let _ = lane.sync_to_host_beat(1.5).map_err(|e| e.to_string())?;
    assert!(!lane.history().is_empty());

    let mut engine = StepSequencerEngine::new();
    assert_eq!(engine.transport_state(), TransportState::Stopped);
    engine.set_bpm(128.0).map_err(|e| e.to_string())?;
    engine
        .set_sample_rate(48_000.0)
        .map_err(|e| e.to_string())?;
    engine.add_lane(lane).map_err(|e| e.to_string())?;
    engine
        .matrix_mut()
        .add_target(ModulationTargetSpec::new("res", 0.5, 0.0, 1.0).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    engine
        .matrix_mut()
        .set_route(ModulationMatrixRoute::new("l1", "res", 0.5).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(engine.bpm(), 128.0);
    let _ = engine.advance_seconds(0.01).map_err(|e| e.to_string())?;
    engine.start();
    assert_eq!(engine.transport_state(), TransportState::Playing);
    let _ = engine.sync_host_beat(2.0).map_err(|e| e.to_string())?;
    assert_close(engine.host_beat_pos(), 2.0, 1e-9)?;
    let _ = engine.evaluate_matrix().map_err(|e| e.to_string())?;
    let rendered = engine.render_block_targets(4).map_err(|e| e.to_string())?;
    assert_eq!(
        rendered
            .get("res")
            .ok_or_else(|| String::from("缺少渲染结果"))?
            .len(),
        4
    );
    engine.pause();
    assert_eq!(engine.transport_state(), TransportState::Paused);
    engine.stop();
    assert_eq!(engine.transport_state(), TransportState::Stopped);
    assert!(engine.matrix().target_count() == 1);
    let _ = engine.remove_lane("l1").map_err(|e| e.to_string())?;
    assert!(engine.remove_lane("l1").is_err());
    Ok(())
}

#[test]
fn test_error_messages_chinese() {
    let list = [
        StepSequencerError::InvalidStepCount(0),
        StepSequencerError::StepIndexOutOfBounds(5, 4),
        StepSequencerError::InvalidStepValue(0, 2.0, PolarityMode::Unipolar),
        StepSequencerError::InvalidProbability(0, 1.5),
        StepSequencerError::InvalidGlide(0, -1.0),
        StepSequencerError::InvalidBpm(5.0),
        StepSequencerError::InvalidFreeRateHz(0.0),
        StepSequencerError::InvalidSwingRatio(0.9),
        StepSequencerError::InvalidSampleRate(1000.0),
        StepSequencerError::InvalidPhase(f64::NAN),
        StepSequencerError::InvalidDeltaSeconds(-1.0),
        StepSequencerError::InvalidDepth(2.0),
        StepSequencerError::InvalidTargetBounds(1.0, 0.0),
        StepSequencerError::InvalidTargetBase(2.0, 0.0, 1.0),
        StepSequencerError::EmptyId("目标"),
        StepSequencerError::DuplicateId("目标", String::from("t")),
        StepSequencerError::NotFound("通道", String::from("l")),
        StepSequencerError::MatrixCapacityExceeded(64),
        StepSequencerError::AllStepsSkipped,
        StepSequencerError::InvalidSubdivision(0, 4),
        StepSequencerError::InvalidLoopWindow(4, 2, 8),
        StepSequencerError::InvalidSlewRate(0.0),
        StepSequencerError::InvalidRandomSeed,
        StepSequencerError::InvalidFrameCount(0),
        StepSequencerError::NonFiniteOutput("输出"),
    ];
    for e in list {
        let msg = e.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

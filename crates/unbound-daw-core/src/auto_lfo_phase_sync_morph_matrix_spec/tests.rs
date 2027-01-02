use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn default_transport(bpm: f64, beats: f64) -> HostTransportSnapshot {
    HostTransportSnapshot {
        bpm,
        sample_rate_hz: 48_000.0,
        song_position_beats: beats,
        is_playing: true,
    }
}

#[test]
fn beat_division_straight_dotted_triplet_frequencies() {
    let quarter = BeatDivision::new(NoteValue::Quarter, SubdivisionModifier::Straight);
    let dotted_quarter = BeatDivision::new(NoteValue::Quarter, SubdivisionModifier::Dotted);
    let triplet_eighth = BeatDivision::new(NoteValue::Eighth, SubdivisionModifier::Triplet);
    let four_bars = BeatDivision::new(NoteValue::FourBars, SubdivisionModifier::Straight);
    let two_bars = BeatDivision::new(NoteValue::TwoBars, SubdivisionModifier::Straight);
    let whole = BeatDivision::new(NoteValue::Whole, SubdivisionModifier::Straight);
    let half = BeatDivision::new(NoteValue::Half, SubdivisionModifier::Straight);
    let sixteenth = BeatDivision::new(NoteValue::Sixteenth, SubdivisionModifier::Straight);
    let thirty_second = BeatDivision::new(NoteValue::ThirtySecond, SubdivisionModifier::Straight);

    assert!(approx_eq(quarter.beats_per_cycle(), 1.0, 1e-12));
    assert!(approx_eq(dotted_quarter.beats_per_cycle(), 1.5, 1e-12));
    assert!(approx_eq(
        triplet_eighth.beats_per_cycle(),
        1.0 / 3.0,
        1e-12
    ));
    assert!(approx_eq(four_bars.beats_per_cycle(), 16.0, 1e-12));
    assert!(approx_eq(two_bars.beats_per_cycle(), 8.0, 1e-12));
    assert!(approx_eq(whole.beats_per_cycle(), 4.0, 1e-12));
    assert!(approx_eq(half.beats_per_cycle(), 2.0, 1e-12));
    assert!(approx_eq(sixteenth.beats_per_cycle(), 0.25, 1e-12));
    assert!(approx_eq(thirty_second.beats_per_cycle(), 0.125, 1e-12));

    let q_hz = match quarter.frequency_hz(120.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            0.0
        }
    };
    assert!(approx_eq(q_hz, 2.0, 1e-12));

    let dq_hz = match dotted_quarter.frequency_hz(120.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            0.0
        }
    };
    assert!(approx_eq(dq_hz, 4.0 / 3.0, 1e-12));

    let te_hz = match triplet_eighth.frequency_hz(120.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            0.0
        }
    };
    assert!(approx_eq(te_hz, 6.0, 1e-12));
}

#[test]
fn host_phase_lock_with_initial_offset_and_seeking() {
    let config = LfoConfig {
        rate_mode: LfoRateMode::TempoSync(BeatDivision::new(
            NoteValue::Quarter,
            SubdivisionModifier::Straight,
        )),
        phase_offset: 0.25,
        trigger_mode: TriggerMode::HostPhaseLock,
        polarity: LfoPolarity::Bipolar,
        morph: WaveformMorphSpec::from_waveform(WaveformKind::Sine),
        sh_seed: 42,
    };
    let mut lfo = match LfoInstance::new(config) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let t0 = default_transport(120.0, 0.0);
    let out0 = match lfo.tick(&t0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(approx_eq(out0.phase, 0.25, 1e-12));
    assert!(approx_eq(out0.raw_bipolar, 1.0, 1e-12));

    let t_seek = default_transport(120.0, 3.5);
    let out_seek = match lfo.tick(&t_seek) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(approx_eq(out_seek.phase, 0.75, 1e-12));
    assert!(approx_eq(out_seek.raw_bipolar, -1.0, 1e-12));

    let out_back = match lfo.tick(&t0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(approx_eq(out_back.phase, 0.25, 1e-12));
    assert!(approx_eq(out_back.raw_bipolar, 1.0, 1e-12));
}

#[test]
fn host_phase_lock_free_hz_mode_tracks_song_time() {
    let config = LfoConfig {
        rate_mode: LfoRateMode::FreeHz(2.0),
        phase_offset: 0.0,
        trigger_mode: TriggerMode::HostPhaseLock,
        polarity: LfoPolarity::Bipolar,
        morph: WaveformMorphSpec::from_waveform(WaveformKind::Sawtooth),
        sh_seed: 7,
    };
    let mut lfo = match LfoInstance::new(config) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let transport = default_transport(120.0, 0.5);
    let out = match lfo.tick(&transport) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(approx_eq(out.phase, 0.5, 1e-12));
    assert!(approx_eq(out.raw_bipolar, 0.0, 1e-12));
}

#[test]
fn one_shot_completes_and_holds_until_retriggered() {
    let config = LfoConfig {
        rate_mode: LfoRateMode::FreeHz(1_000.0),
        phase_offset: 0.0,
        trigger_mode: TriggerMode::OneShot,
        polarity: LfoPolarity::Unipolar,
        morph: WaveformMorphSpec::from_waveform(WaveformKind::Sawtooth),
        sh_seed: 9,
    };
    let mut lfo = match LfoInstance::new(config) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let transport = HostTransportSnapshot {
        bpm: 120.0,
        sample_rate_hz: 10_000.0,
        song_position_beats: 0.0,
        is_playing: true,
    };

    let mut last_out = None;
    for _ in 0..10 {
        match lfo.tick(&transport) {
            Ok(v) => last_out = Some(v),
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        }
    }
    let tenth = match last_out {
        Some(v) => v,
        None => {
            assert!(false);
            return;
        }
    };
    assert!(tenth.one_shot_completed);

    let held = match lfo.tick(&transport) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(held.one_shot_completed);
    assert!(approx_eq(held.output_value, 1.0, 1e-9));

    lfo.trigger();
    assert_eq!(lfo.state().trigger_count, 1);
    assert!(!lfo.state().one_shot_completed);
    let restarted = match lfo.tick(&transport) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(approx_eq(restarted.phase, 0.0, 1e-12));
    assert!(approx_eq(restarted.output_value, 0.0, 1e-12));
}

#[test]
fn retrigger_resets_phase_and_advances_sh_step() {
    let config = LfoConfig {
        rate_mode: LfoRateMode::FreeHz(100.0),
        phase_offset: 0.1,
        trigger_mode: TriggerMode::Retrigger,
        polarity: LfoPolarity::Bipolar,
        morph: WaveformMorphSpec::from_waveform(WaveformKind::SampleAndHold),
        sh_seed: 1001,
    };
    let mut lfo = match LfoInstance::new(config) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let transport = HostTransportSnapshot {
        bpm: 120.0,
        sample_rate_hz: 10_000.0,
        song_position_beats: 0.0,
        is_playing: true,
    };

    let first = match lfo.tick(&transport) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let second = match lfo.tick(&transport) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(approx_eq(second.phase, 0.11, 1e-12));
    assert_eq!(first.sh_step_index, 0);

    lfo.trigger();
    let after_retrigger = match lfo.tick(&transport) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(approx_eq(after_retrigger.phase, 0.1, 1e-12));
    assert_eq!(after_retrigger.sh_step_index, 1);
    assert!(approx_eq(
        after_retrigger.raw_bipolar,
        deterministic_sh_value(1001, 1),
        1e-12
    ));
}

#[test]
fn continuous_waveform_morph_and_curves() {
    let sh = 0.6;
    let phase = 0.25;
    let sine = evaluate_single_waveform(WaveformKind::Sine, phase, 0.5, sh);
    let tri = evaluate_single_waveform(WaveformKind::Triangle, phase, 0.5, sh);
    let saw = evaluate_single_waveform(WaveformKind::Sawtooth, phase, 0.5, sh);
    let sq = evaluate_single_waveform(WaveformKind::Square, phase, 0.5, sh);
    let sh_val = evaluate_single_waveform(WaveformKind::SampleAndHold, phase, 0.5, sh);

    assert!(approx_eq(sine, 1.0, 1e-12));
    assert!(approx_eq(tri, 1.0, 1e-12));
    assert!(approx_eq(saw, -0.5, 1e-12));
    assert!(approx_eq(sq, 1.0, 1e-12));
    assert!(approx_eq(sh_val, 0.6, 1e-12));

    let linear_mid = match WaveformMorphSpec::new(1.5, 0.5, MorphCurve::Linear) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(approx_eq(
        linear_mid.evaluate_bipolar(phase, sh),
        (tri + saw) * 0.5,
        1e-12
    ));

    let smooth_quarter = match WaveformMorphSpec::new(2.25, 0.5, MorphCurve::SmoothStep) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let w = MorphCurve::SmoothStep.shape(0.25);
    assert!(approx_eq(
        smooth_quarter.evaluate_bipolar(phase, sh),
        saw * (1.0 - w) + sq * w,
        1e-12
    ));

    let from_norm = match WaveformMorphSpec::from_normalized(1.0, 0.25, MorphCurve::Linear) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(approx_eq(from_norm.evaluate_bipolar(phase, sh), sh, 1e-12));
}

#[test]
fn modulation_matrix_multi_source_sum_and_clamping() {
    let mut matrix = ModulationMatrixEngine::new();

    let lfo_a = LfoConfig {
        rate_mode: LfoRateMode::FreeHz(1.0),
        phase_offset: 0.25,
        trigger_mode: TriggerMode::FreeRun,
        polarity: LfoPolarity::Bipolar,
        morph: WaveformMorphSpec::from_waveform(WaveformKind::Sine),
        sh_seed: 1,
    };
    let lfo_b = LfoConfig {
        rate_mode: LfoRateMode::FreeHz(1.0),
        phase_offset: 0.0,
        trigger_mode: TriggerMode::FreeRun,
        polarity: LfoPolarity::Bipolar,
        morph: WaveformMorphSpec::from_waveform(WaveformKind::Square),
        sh_seed: 2,
    };

    assert!(matrix.register_lfo(LfoSourceId(1), lfo_a).is_ok());
    assert!(matrix.register_lfo(LfoSourceId(2), lfo_b).is_ok());

    let cutoff = match ModTargetSpec::new(ModTargetId(10), "滤波器截止频率", 800.0, 20.0, 1_000.0)
    {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let pan = match ModTargetSpec::new(ModTargetId(20), "声像平衡", -0.8, -1.0, 1.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(matrix.register_target(cutoff).is_ok());
    assert!(matrix.register_target(pan).is_ok());

    let r1 = match ModRouteSpec::new(
        LfoSourceId(1),
        ModTargetId(10),
        0.5,
        ModScaleMode::NormalizedSpan,
        true,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let r2 = match ModRouteSpec::new(
        LfoSourceId(2),
        ModTargetId(10),
        0.25,
        ModScaleMode::NormalizedSpan,
        true,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let r3 = match ModRouteSpec::new(
        LfoSourceId(1),
        ModTargetId(20),
        -0.5,
        ModScaleMode::DirectUnits,
        true,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let r4_disabled = match ModRouteSpec::new(
        LfoSourceId(2),
        ModTargetId(20),
        1.0,
        ModScaleMode::DirectUnits,
        false,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert!(matrix.set_route(r1).is_ok());
    assert!(matrix.set_route(r2).is_ok());
    assert!(matrix.set_route(r3).is_ok());
    assert!(matrix.set_route(r4_disabled).is_ok());

    let active_targets = matrix.active_target_ids();
    assert_eq!(active_targets.len(), 2);
    assert!(active_targets.contains(&ModTargetId(10)));
    assert!(active_targets.contains(&ModTargetId(20)));

    let snap = match matrix.process_sample(&default_transport(120.0, 0.0)) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(snap.sample_index, 0);

    let cutoff_eval = match snap.target_values.get(&ModTargetId(10)) {
        Some(v) => v,
        None => {
            assert!(false);
            return;
        }
    };
    assert_eq!(cutoff_eval.active_route_count, 2);
    assert!(approx_eq(cutoff_eval.raw_mod_sum, 735.0, 1e-9));
    assert!(approx_eq(cutoff_eval.unclamped_value, 1_535.0, 1e-9));
    assert!(approx_eq(cutoff_eval.clamped_value, 1_000.0, 1e-9));
    assert!(cutoff_eval.was_clamped_high);
    assert!(!cutoff_eval.was_clamped_low);

    let pan_eval = match snap.target_values.get(&ModTargetId(20)) {
        Some(v) => v,
        None => {
            assert!(false);
            return;
        }
    };
    assert_eq!(pan_eval.active_route_count, 1);
    assert!(approx_eq(pan_eval.raw_mod_sum, -0.5, 1e-9));
    assert!(approx_eq(pan_eval.unclamped_value, -1.3, 1e-9));
    assert!(approx_eq(pan_eval.clamped_value, -1.0, 1e-9));
    assert!(pan_eval.was_clamped_low);
    assert!(!pan_eval.was_clamped_high);

    assert!(matrix.remove_route(LfoSourceId(2), ModTargetId(10)));
    assert!(!matrix.remove_route(LfoSourceId(2), ModTargetId(10)));
}

#[test]
fn matrix_block_processing_update_trigger_and_reset() {
    let mut matrix = ModulationMatrixEngine::new();
    let lfo_cfg = LfoConfig {
        rate_mode: LfoRateMode::TempoSync(BeatDivision::new(
            NoteValue::Eighth,
            SubdivisionModifier::Straight,
        )),
        phase_offset: 0.0,
        trigger_mode: TriggerMode::HostPhaseLock,
        polarity: LfoPolarity::Bipolar,
        morph: WaveformMorphSpec::from_waveform(WaveformKind::Triangle),
        sh_seed: 123,
    };
    assert!(matrix.register_lfo(LfoSourceId(1), lfo_cfg).is_ok());

    let mut updated = lfo_cfg;
    updated.sh_seed = 456;
    assert!(matrix.update_lfo_config(LfoSourceId(1), updated).is_ok());
    assert!(matrix.trigger_lfo(LfoSourceId(1)).is_ok());
    matrix.trigger_all();

    let transport = default_transport(120.0, 0.0);
    let block = match matrix.process_block(&transport, 4) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(block.len(), 4);
    assert_eq!(block[3].sample_index, 3);
    assert!(matrix.lfo_state(LfoSourceId(1)).is_some());

    let first_phase = match block[0].lfo_outputs.get(&LfoSourceId(1)) {
        Some(v) => v.phase,
        None => {
            assert!(false);
            return;
        }
    };
    let last_phase = match block[3].lfo_outputs.get(&LfoSourceId(1)) {
        Some(v) => v.phase,
        None => {
            assert!(false);
            return;
        }
    };
    assert!(last_phase > first_phase);

    matrix.reset_all();
    let paused = HostTransportSnapshot {
        is_playing: false,
        ..transport
    };
    let paused_block = match matrix.process_block(&paused, 2) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(paused_block[0].sample_index, 0);
    let p0 = match paused_block[0].lfo_outputs.get(&LfoSourceId(1)) {
        Some(v) => v.phase,
        None => {
            assert!(false);
            return;
        }
    };
    let p1 = match paused_block[1].lfo_outputs.get(&LfoSourceId(1)) {
        Some(v) => v.phase,
        None => {
            assert!(false);
            return;
        }
    };
    assert!(approx_eq(p0, p1, 1e-12));
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let errors = [
        LfoSpecError::InvalidFrequency(-1.0),
        LfoSpecError::InvalidBpm(0.0),
        LfoSpecError::InvalidSampleRate(100.0),
        LfoSpecError::InvalidSongPosition(-0.5),
        LfoSpecError::InvalidPhaseOffset(1.5),
        LfoSpecError::InvalidMorphPosition(5.0),
        LfoSpecError::InvalidPulseWidth(0.01),
        LfoSpecError::InvalidTargetRange {
            min: 10.0,
            max: 5.0,
        },
        LfoSpecError::InvalidTargetBaseValue {
            base: 20.0,
            min: 0.0,
            max: 10.0,
        },
        LfoSpecError::EmptyTargetName,
        LfoSpecError::InvalidRouteDepth(2.0),
        LfoSpecError::DuplicateLfoSource(1),
        LfoSpecError::DuplicateTarget(2),
        LfoSpecError::UnknownLfoSource(3),
        LfoSpecError::UnknownTarget(4),
        LfoSpecError::ZeroBlockFrames,
    ];

    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }

    let mut matrix = ModulationMatrixEngine::new();
    let bad_cfg = LfoConfig {
        rate_mode: LfoRateMode::FreeHz(0.0),
        phase_offset: 0.0,
        trigger_mode: TriggerMode::FreeRun,
        polarity: LfoPolarity::Bipolar,
        morph: WaveformMorphSpec::from_waveform(WaveformKind::Sine),
        sh_seed: 0,
    };
    assert!(matches!(
        matrix.register_lfo(LfoSourceId(1), bad_cfg),
        Err(LfoSpecError::InvalidFrequency(_))
    ));
    assert!(matches!(
        WaveformMorphSpec::from_normalized(1.2, 0.5, MorphCurve::Linear),
        Err(LfoSpecError::InvalidMorphPosition(_))
    ));
    assert!(matches!(
        WaveformMorphSpec::new(1.0, 0.99, MorphCurve::Linear),
        Err(LfoSpecError::InvalidPulseWidth(_))
    ));
    assert!(matches!(
        ModTargetSpec::new(ModTargetId(1), "   ", 0.5, 0.0, 1.0),
        Err(LfoSpecError::EmptyTargetName)
    ));
    assert!(matches!(
        ModTargetSpec::new(ModTargetId(1), "增益", 0.5, 1.0, 1.0),
        Err(LfoSpecError::InvalidTargetRange { .. })
    ));
    assert!(matches!(
        ModTargetSpec::new(ModTargetId(1), "增益", 2.0, 0.0, 1.0),
        Err(LfoSpecError::InvalidTargetBaseValue { .. })
    ));
    assert!(matches!(
        ModRouteSpec::new(
            LfoSourceId(1),
            ModTargetId(1),
            1.5,
            ModScaleMode::DirectUnits,
            true
        ),
        Err(LfoSpecError::InvalidRouteDepth(_))
    ));
    assert!(matches!(
        matrix.trigger_lfo(LfoSourceId(99)),
        Err(LfoSpecError::UnknownLfoSource(99))
    ));
    assert!(matches!(
        matrix.process_block(&default_transport(120.0, 0.0), 0),
        Err(LfoSpecError::ZeroBlockFrames)
    ));

    let valid_cfg = LfoConfig {
        rate_mode: LfoRateMode::FreeHz(2.0),
        phase_offset: 0.0,
        trigger_mode: TriggerMode::FreeRun,
        polarity: LfoPolarity::Bipolar,
        morph: WaveformMorphSpec::from_waveform(WaveformKind::Sine),
        sh_seed: 1,
    };
    let inst = match LfoInstance::new(valid_cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(inst.config().sh_seed, 1);
}

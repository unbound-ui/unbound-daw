use super::*;

#[test]
fn test_presets_validate_and_reject_invalid_configs() {
    let presets = [
        default_synced_sine_config("lfo_sine"),
        percussive_saw_duck_config("lfo_duck"),
        poly_pad_freerun_vibrato_config("lfo_vibrato"),
        acid_step_filter_config("lfo_step"),
        transport_locked_autopan_config("lfo_pan"),
    ];
    for cfg in &presets {
        assert!(cfg.validate().is_ok());
        let engine = LfoModulatorEngine::new(cfg.clone(), 48000.0);
        assert!(engine.is_ok());
    }

    let mut bad_id = default_synced_sine_config("   ");
    let err_id = bad_id.validate().err();
    assert!(err_id.is_some());
    if let Some(err) = err_id {
        assert!(err.message_zh().contains("不能为空"));
    }

    bad_id = default_synced_sine_config("ok");
    bad_id.waveform = LfoWaveform::StepSequence;
    bad_id.step_values.clear();
    let err_steps = bad_id.validate().err();
    assert!(err_steps.is_some());
    if let Some(err) = err_steps {
        assert!(err.message_zh().contains("步进"));
    }

    let err_bpm = validate_bpm(f64::NAN).err();
    assert!(err_bpm.is_some());
    if let Some(err) = err_bpm {
        assert!(err.message_zh().contains("BPM"));
    }

    let err_sr = validate_sample_rate(1000.0).err();
    assert!(err_sr.is_some());
    if let Some(err) = err_sr {
        assert!(err.message_zh().contains("采样率"));
    }
}

#[test]
fn test_tempo_sync_divisions_and_periods() {
    let quarter = TempoSyncSpec {
        division: NoteDivision::Quarter,
        modifier: DivisionModifier::Straight,
        bars_multiplier: 1.0,
        beats_per_bar: 4,
        beat_unit: 4,
        swing_amount: 0.0,
    };
    let hz_q = compute_synced_frequency_hz(120.0, &quarter);
    assert!(hz_q.is_ok());
    if let Ok(hz) = hz_q {
        assert!((hz - 2.0).abs() < 1.0e-9);
    }

    let samples_q = compute_period_samples(120.0, 48000.0, &quarter);
    assert!(samples_q.is_ok());
    if let Ok(s) = samples_q {
        assert!((s - 24000.0).abs() < 1.0e-6);
    }

    let dotted_eighth = TempoSyncSpec {
        division: NoteDivision::Eighth,
        modifier: DivisionModifier::Dotted,
        bars_multiplier: 1.0,
        beats_per_bar: 4,
        beat_unit: 4,
        swing_amount: 0.0,
    };
    let beats_de = compute_period_beats(&dotted_eighth);
    assert!(beats_de.is_ok());
    if let Ok(b) = beats_de {
        assert!((b - 0.75).abs() < 1.0e-9);
    }

    let triplet_quarter = TempoSyncSpec {
        division: NoteDivision::Quarter,
        modifier: DivisionModifier::Triplet,
        bars_multiplier: 1.0,
        beats_per_bar: 4,
        beat_unit: 4,
        swing_amount: 0.0,
    };
    let beats_tq = compute_period_beats(&triplet_quarter);
    assert!(beats_tq.is_ok());
    if let Ok(b) = beats_tq {
        assert!((b - (2.0 / 3.0)).abs() < 1.0e-9);
    }

    let bad_custom = TempoSyncSpec {
        division: NoteDivision::CustomRatio {
            numerator: 3,
            denominator: 0,
        },
        modifier: DivisionModifier::Straight,
        bars_multiplier: 1.0,
        beats_per_bar: 4,
        beat_unit: 4,
        swing_amount: 0.0,
    };
    assert!(compute_synced_frequency_hz(120.0, &bad_custom).is_err());
}

#[test]
fn test_waveforms_and_polarity_scaling() {
    let shape = ShapeParams::neutral();
    let s0 = evaluate_waveform(LfoWaveform::Sine, 0.0, &shape, &[], 0.0, 0.0);
    let s1 = evaluate_waveform(LfoWaveform::Sine, 0.25, &shape, &[], 0.0, 0.0);
    assert!(s0.abs() < 1.0e-9);
    assert!((s1 - 1.0).abs() < 1.0e-9);

    let saw0 = evaluate_waveform(LfoWaveform::SawUp, 0.0, &shape, &[], 0.0, 0.0);
    let saw_mid = evaluate_waveform(LfoWaveform::SawUp, 0.5, &shape, &[], 0.0, 0.0);
    assert!((saw0 - (-1.0)).abs() < 1.0e-9);
    assert!(saw_mid.abs() < 1.0e-9);

    let tri_peak = evaluate_waveform(LfoWaveform::Triangle, 0.25, &shape, &[], 0.0, 0.0);
    assert!((tri_peak - 1.0).abs() < 1.0e-9);

    let sq_high = evaluate_waveform(LfoWaveform::Square, 0.2, &shape, &[], 0.0, 0.0);
    let sq_low = evaluate_waveform(LfoWaveform::Square, 0.8, &shape, &[], 0.0, 0.0);
    assert!((sq_high - 1.0).abs() < 1.0e-9);
    assert!((sq_low - (-1.0)).abs() < 1.0e-9);

    let steps = [-1.0, 0.0, 0.5, 1.0];
    let step_val = evaluate_waveform(LfoWaveform::StepSequence, 0.6, &shape, &steps, 0.0, 0.0);
    assert!((step_val - 0.5).abs() < 1.0e-9);

    let uni_pos = apply_polarity(1.0, LfoPolarity::UnipolarPositive, 0.8, 0.0, true);
    assert!((uni_pos - 0.8).abs() < 1.0e-9);
    let uni_neg = apply_polarity(-1.0, LfoPolarity::UnipolarNegative, 0.5, 0.0, true);
    assert!((uni_neg - (-0.5)).abs() < 1.0e-9);
    let clamped = apply_polarity(1.0, LfoPolarity::Bipolar, 1.0, 0.8, true);
    assert!((clamped - 1.0).abs() < 1.0e-9);
}

#[test]
fn test_retrig_modes_and_voice_tracking() {
    let mut cfg = default_synced_sine_config("first_voice");
    cfg.retrig_mode = RetrigMode::KeySyncFirstVoiceOnly;
    cfg.start_phase = 0.25;
    let engine_res = LfoModulatorEngine::new(cfg, 48000.0);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };

    let d1 = engine.handle_note_on(1, 0, 120.0);
    assert!(d1.is_ok());
    if let Ok(dec) = d1 {
        assert!(dec.triggered);
        assert_eq!(dec.reason, RetrigReason::NoteOnFirstVoice);
    }

    assert!(engine.process_block(120.0, 1000).is_ok());
    let d2 = engine.handle_note_on(2, 1000, 120.0);
    assert!(d2.is_ok());
    if let Ok(dec) = d2 {
        assert!(!dec.triggered);
        assert_eq!(dec.reason, RetrigReason::IgnoredAlreadyVoiced);
    }

    assert!(engine.handle_note_on(2, 1001, 120.0).is_err());
    assert!(engine.handle_note_off(1).is_ok());
    assert_eq!(engine.active_voice_count(), 1);
    assert!(engine.handle_note_off(2).is_ok());
    assert_eq!(engine.active_voice_count(), 0);
    assert!(engine.handle_note_off(99).is_err());

    let err_ts = engine.handle_note_on(3, 500, 120.0).err();
    assert!(err_ts.is_some());
    if let Some(err) = err_ts {
        assert!(err.message_zh().contains("单调"));
    }
}

#[test]
fn test_phase_transition_policies_and_defer_zero_cross() {
    let mut cfg_xf = default_synced_sine_config("xfade");
    cfg_xf.transition_policy = PhaseTransitionPolicy::LinearCrossfade { fade_samples: 32 };
    let Ok(mut eng_xf) = LfoModulatorEngine::new(cfg_xf, 48000.0) else {
        return;
    };
    assert!(eng_xf.process_block(120.0, 2000).is_ok());
    let d = eng_xf.handle_note_on(10, 2000, 120.0);
    assert!(d.is_ok());
    let block = eng_xf.process_block(120.0, 40);
    assert!(block.is_ok());
    if let Ok(frames) = block {
        assert_eq!(frames.len(), 40);
        assert!(frames[0].left.is_finite());
    }

    let mut cfg_zc = default_synced_sine_config("zc");
    cfg_zc.transition_policy = PhaseTransitionPolicy::ZeroCrossDefer {
        max_wait_samples: 100,
    };
    let Ok(mut eng_zc) = LfoModulatorEngine::new(cfg_zc, 48000.0) else {
        return;
    };
    assert!(eng_zc.process_block(120.0, 500).is_ok());
    let d_zc = eng_zc.handle_note_on(1, 500, 120.0);
    assert!(d_zc.is_ok());
    if let Ok(dec) = d_zc {
        assert!(dec.deferred);
    }
    assert!(eng_zc.deferred_reset_pending());
    assert!(eng_zc.process_block(120.0, 120).is_ok());
    assert!(!eng_zc.deferred_reset_pending());
}

#[test]
fn test_one_shot_and_ping_pong_modes() {
    let mut cfg_hold = default_synced_sine_config("oneshot_hold");
    cfg_hold.sync_mode = SyncMode::FreeHz;
    cfg_hold.free_rate_hz = 100.0;
    cfg_hold.waveform = LfoWaveform::SawUp;
    cfg_hold.one_shot_mode = OneShotMode::OneShotHoldLast;
    let Ok(mut eng_hold) = LfoModulatorEngine::new(cfg_hold, 10000.0) else {
        return;
    };
    let frames_hold = eng_hold.process_block(120.0, 150);
    assert!(frames_hold.is_ok());
    assert!(eng_hold.one_shot_finished());
    if let Ok(frames) = frames_hold {
        assert!(frames[149].one_shot_finished);
        assert!(frames[149].left > 0.9);
    }

    let mut cfg_pp = default_synced_sine_config("pingpong");
    cfg_pp.sync_mode = SyncMode::FreeHz;
    cfg_pp.free_rate_hz = 100.0;
    cfg_pp.waveform = LfoWaveform::SawUp;
    cfg_pp.one_shot_mode = OneShotMode::PingPong;
    let Ok(mut eng_pp) = LfoModulatorEngine::new(cfg_pp, 10000.0) else {
        return;
    };
    let frames_pp = eng_pp.process_block(120.0, 250);
    assert!(frames_pp.is_ok());
    assert!(!eng_pp.one_shot_finished());
    assert!(eng_pp.cycle_count() >= 2);
}

#[test]
fn test_modulator_bank_determinism_seek_and_audit() {
    let bank_res_a = LfoModulatorBank::new(48000.0);
    let bank_res_b = LfoModulatorBank::new(48000.0);
    assert!(bank_res_a.is_ok());
    assert!(bank_res_b.is_ok());
    let (Ok(mut bank_a), Ok(mut bank_b)) = (bank_res_a, bank_res_b) else {
        return;
    };

    assert!(bank_a.register(default_synced_sine_config("a")).is_ok());
    assert!(bank_a.register(percussive_saw_duck_config("b")).is_ok());
    assert!(bank_a.register(default_synced_sine_config("a")).is_err());

    assert!(bank_b.register(default_synced_sine_config("a")).is_ok());
    assert!(bank_b.register(percussive_saw_duck_config("b")).is_ok());

    let seek_a = bank_a.broadcast_transport_seek(2.5, 60000, 120.0);
    let seek_b = bank_b.broadcast_transport_seek(2.5, 60000, 120.0);
    assert!(seek_a.is_ok());
    assert!(seek_b.is_ok());

    let snap_before = bank_a.snapshot_all();
    assert!(bank_a.process_all_block(120.0, 128).is_ok());
    assert!(bank_b.process_all_block(120.0, 128).is_ok());
    assert_eq!(
        bank_a.compute_bank_fingerprint(),
        bank_b.compute_bank_fingerprint()
    );

    let snap_after = bank_a.snapshot_all();
    if let (Some(b), Some(a)) = (snap_before.get("a"), snap_after.get("a")) {
        let diff = diff_snapshots(b, a);
        assert!(diff.fingerprint_changed);
    }

    let audits = bank_a.audit_all(120.0);
    assert_eq!(audits.len(), 2);
    for report in audits.values() {
        assert!(report.valid);
        assert!(report.phase_in_bounds);
        assert!(report.outputs_finite);
    }

    assert!(bank_a.remove("b").is_ok());
    assert!(bank_a.remove("missing").is_err());
    assert_eq!(bank_a.len(), 1);
}

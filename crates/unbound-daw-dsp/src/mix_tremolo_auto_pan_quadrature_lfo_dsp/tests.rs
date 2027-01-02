use super::*;

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    let diff = if a > b { a - b } else { b - a };
    diff <= tol
}

#[test]
fn quadrature_sine_orthogonality_holds() {
    let mut lfo = match QuadratureLfo::new(48_000.0, 5.0, LfoWaveform::Sine) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    let mut max_err = 0.0_f32;
    let mut i = 0;
    while i < 9_600 {
        let pair = lfo.next_quadrature();
        let energy = pair.in_phase * pair.in_phase + pair.quadrature * pair.quadrature;
        let err = if energy > 1.0 {
            energy - 1.0
        } else {
            1.0 - energy
        };
        if err > max_err {
            max_err = err;
        }
        i += 1;
    }
    assert!(max_err < 1.0e-4);
}

#[test]
fn error_messages_are_chinese_and_validation_rejects_bad_inputs() {
    let mut cfg = TremoloAutoPanConfig::default();
    cfg.sample_rate = 100.0;
    assert_eq!(cfg.validate(), Err(TremoloAutoPanError::InvalidSampleRate));
    assert_eq!(
        TremoloAutoPanError::InvalidSampleRate.message(),
        "采样率无效，必须在 8000 至 384000 Hz 之间"
    );

    let mut cfg = TremoloAutoPanConfig::default();
    cfg.rate_hz = 80.0;
    assert_eq!(cfg.validate(), Err(TremoloAutoPanError::InvalidRateHz));

    let mut cfg = TremoloAutoPanConfig::default();
    cfg.depth = 1.5;
    assert_eq!(cfg.validate(), Err(TremoloAutoPanError::InvalidDepth));

    let mut cfg = TremoloAutoPanConfig::default();
    cfg.phase_offset_rad = 4.0;
    assert_eq!(cfg.validate(), Err(TremoloAutoPanError::InvalidPhaseOffset));

    let mut cfg = TremoloAutoPanConfig::default();
    cfg.stereo_width = -0.1;
    assert_eq!(cfg.validate(), Err(TremoloAutoPanError::InvalidStereoWidth));

    let mut cfg = TremoloAutoPanConfig::default();
    cfg.duty_cycle = 0.99;
    assert_eq!(cfg.validate(), Err(TremoloAutoPanError::InvalidDutyCycle));

    let mut cfg = TremoloAutoPanConfig::default();
    cfg.smoothing_ms = 900.0;
    assert_eq!(cfg.validate(), Err(TremoloAutoPanError::InvalidSmoothingMs));

    let mut cfg = TremoloAutoPanConfig::default();
    cfg.tempo_bpm = 10.0;
    assert_eq!(cfg.validate(), Err(TremoloAutoPanError::InvalidTempoBpm));

    let mut cfg = TremoloAutoPanConfig::default();
    cfg.skew = 1.0;
    assert_eq!(cfg.validate(), Err(TremoloAutoPanError::InvalidShapeSkew));

    let mut cfg = TremoloAutoPanConfig::default();
    cfg.output_trim_db = 18.0;
    assert_eq!(
        cfg.validate(),
        Err(TremoloAutoPanError::InvalidOutputTrimDb)
    );

    let mut cfg = TremoloAutoPanConfig::default();
    cfg.wave_drive = -0.2;
    assert_eq!(cfg.validate(), Err(TremoloAutoPanError::InvalidDrive));

    let mut cfg = TremoloAutoPanConfig::default();
    cfg.softness = 1.2;
    assert_eq!(cfg.validate(), Err(TremoloAutoPanError::InvalidSoftness));

    assert_eq!(
        BeatDivision::new(0, 4),
        Err(TremoloAutoPanError::InvalidWaveDivision)
    );
}

#[test]
fn beat_division_tempo_sync_computes_expected_hz() {
    let quarter = BeatDivision::quarter();
    let hz_q = match quarter.to_hz(120.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    assert!(approx_eq(hz_q, 2.0, 1.0e-5));

    let eighth = BeatDivision::eighth();
    let hz_e = match eighth.to_hz(120.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    assert!(approx_eq(hz_e, 4.0, 1.0e-5));

    let dotted = BeatDivision::dotted_eighth();
    let hz_d = match dotted.to_hz(120.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    assert!(approx_eq(hz_d, 8.0 / 3.0, 1.0e-4));

    let triplet = BeatDivision::triplet_eighth();
    let hz_t = match triplet.to_hz(120.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    assert!(approx_eq(hz_t, 6.0, 1.0e-4));
}

#[test]
fn tremolo_mode_modulates_left_and_right_identically() {
    let mut cfg = TremoloAutoPanConfig::default();
    cfg.mode = ModulationMode::Tremolo;
    cfg.depth = 0.8;
    cfg.smoothing_ms = 0.0;
    cfg.rate_hz = 10.0;

    let mut proc = match TremoloAutoPanProcessor::new(cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };

    let mut i = 0;
    while i < 480 {
        let (l, r) = match proc.process_frame(0.75, 0.75) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{}", err.message());
                return;
            }
        };
        assert!(approx_eq(l, r, 1.0e-6));
        assert!(l >= 0.0 && l <= 0.751);
        i += 1;
    }
}

#[test]
fn quadrature_tremolo_produces_orthogonal_stereo_modulation() {
    let mut cfg = TremoloAutoPanConfig::default();
    cfg.mode = ModulationMode::QuadratureTremolo;
    cfg.depth = 1.0;
    cfg.stereo_width = 1.0;
    cfg.smoothing_ms = 0.0;
    cfg.rate_hz = 4.0;

    let mut proc = match TremoloAutoPanProcessor::new(cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };

    let (l0, r0) = match proc.process_frame(1.0, 1.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    assert!(approx_eq(l0, 0.5, 1.0e-4));
    assert!(approx_eq(r0, 1.0, 1.0e-4));
}

#[test]
fn quadrature_tremolo_width_zero_collapses_to_mono() {
    let mut cfg = TremoloAutoPanConfig::default();
    cfg.mode = ModulationMode::QuadratureTremolo;
    cfg.depth = 0.9;
    cfg.stereo_width = 0.0;
    cfg.smoothing_ms = 0.0;
    let mut proc = match TremoloAutoPanProcessor::new(cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };

    let mut i = 0;
    while i < 200 {
        let (l, r) = match proc.process_frame(0.5, 0.5) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{}", err.message());
                return;
            }
        };
        assert!(approx_eq(l, r, 1.0e-6));
        i += 1;
    }
}

#[test]
fn auto_pan_constant_power_preserves_energy() {
    let mut cfg = TremoloAutoPanConfig::default();
    cfg.mode = ModulationMode::AutoPan;
    cfg.pan_law = PanLaw::ConstantPower;
    cfg.depth = 1.0;
    cfg.stereo_width = 1.0;
    cfg.smoothing_ms = 0.0;
    cfg.rate_hz = 2.0;

    let mut proc = match TremoloAutoPanProcessor::new(cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };

    let mut i = 0;
    while i < 2_400 {
        let (l, r) = match proc.process_frame(1.0, 1.0) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{}", err.message());
                return;
            }
        };
        let energy = l * l + r * r;
        assert!(approx_eq(energy, 1.0, 1.0e-4));
        i += 1;
    }
}

#[test]
fn auto_pan_minus_four_point_five_db_center_gain() {
    let (gl, gr) = compute_pan_gains(0.0, PanLaw::MinusFourPointFiveDb);
    assert!(approx_eq(gl, gr, 1.0e-6));
    assert!(approx_eq(gl, 0.594_603_54, 1.0e-4));
}

#[test]
fn bypass_and_zero_depth_are_transparent() {
    let mut cfg = TremoloAutoPanConfig::default();
    cfg.bypass = true;
    cfg.depth = 1.0;
    cfg.output_trim_db = 6.0;
    let mut proc = match TremoloAutoPanProcessor::new(cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    let (l, r) = match proc.process_frame(0.3, -0.6) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    assert!(approx_eq(l, 0.3, 1.0e-6));
    assert!(approx_eq(r, -0.6, 1.0e-6));

    let mut cfg2 = TremoloAutoPanConfig::default();
    cfg2.depth = 0.0;
    cfg2.mode = ModulationMode::AutoPan;
    cfg2.smoothing_ms = 0.0;
    let mut proc2 = match TremoloAutoPanProcessor::new(cfg2) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    let (l2, r2) = match proc2.process_frame(-0.25, 0.4) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    assert!(approx_eq(l2, -0.25, 1.0e-6));
    assert!(approx_eq(r2, 0.4, 1.0e-6));
}

#[test]
fn all_waveforms_remain_bounded_and_finite() {
    let forms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::Square,
        LfoWaveform::SawUp,
        LfoWaveform::SawDown,
        LfoWaveform::SoftSquare,
        LfoWaveform::LogExp,
    ];
    let mut idx = 0;
    while idx < forms.len() {
        let mut lfo = match QuadratureLfo::new(48_000.0, 20.0, forms[idx]) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{}", err.message());
                return;
            }
        };
        let _ = lfo.set_skew(0.3);
        let _ = lfo.set_wave_drive(0.6);
        let mut i = 0;
        while i < 2_400 {
            let p = lfo.next_quadrature();
            assert!(p.in_phase.is_finite());
            assert!(p.quadrature.is_finite());
            assert!(p.in_phase >= -1.000_1 && p.in_phase <= 1.000_1);
            assert!(p.quadrature >= -1.000_1 && p.quadrature <= 1.000_1);
            i += 1;
        }
        idx += 1;
    }
}

#[test]
fn process_block_validates_lengths_and_non_finite_samples() {
    let cfg = TremoloAutoPanConfig::default();
    let mut proc = match TremoloAutoPanProcessor::new(cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    let mut left = [0.5_f32; 4];
    let mut right = [0.5_f32; 3];
    assert_eq!(
        proc.process_block(&mut left, &mut right),
        Err(TremoloAutoPanError::InvalidBufferLength)
    );

    let mut bad_left = [0.0_f32, f32::NAN, 0.0];
    let mut good_right = [0.0_f32; 3];
    assert_eq!(
        proc.process_block(&mut bad_left, &mut good_right),
        Err(TremoloAutoPanError::NonFiniteSample)
    );
}

#[test]
fn smoothing_transitions_monotonically_without_jumps() {
    let mut sm = match ParameterSmoother::new(0.0, 20.0, 48_000.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    let _ = sm.set_target(1.0);
    let mut prev = sm.current();
    let mut i = 0;
    while i < 4_800 {
        let cur = sm.next_value();
        assert!(cur >= prev);
        assert!(cur - prev < 0.01);
        prev = cur;
        i += 1;
    }
    assert!(approx_eq(prev, 1.0, 0.02));
}

#[test]
fn dual_phase_offset_controls_stereo_relationship() {
    let mut cfg = TremoloAutoPanConfig::default();
    cfg.mode = ModulationMode::DualPhase;
    cfg.phase_offset_rad = PI;
    cfg.depth = 1.0;
    cfg.stereo_width = 1.0;
    cfg.smoothing_ms = 0.0;
    cfg.rate_hz = 5.0;
    let mut proc = match TremoloAutoPanProcessor::new(cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };

    let mut i = 0;
    while i < 500 {
        let (l, r) = match proc.process_frame(1.0, 1.0) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{}", err.message());
                return;
            }
        };
        assert!(approx_eq(l + r, 1.0, 1.0e-4));
        i += 1;
    }
    let tel = proc.telemetry();
    assert_eq!(tel.processed_frames, 500);
}

#[test]
fn apply_config_updates_sample_rate_and_preserves_phase() {
    let cfg = TremoloAutoPanConfig::default();
    let mut proc = match TremoloAutoPanProcessor::new(cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    };
    let mut i = 0;
    while i < 123 {
        let _ = proc.process_frame(0.1, 0.1);
        i += 1;
    }
    let before = proc.telemetry().phase;
    let mut next_cfg = cfg;
    next_cfg.sample_rate = 96_000.0;
    next_cfg.rate_sync = RateSyncMode::TempoSync(BeatDivision::sixteenth());
    next_cfg.tempo_bpm = 120.0;
    match proc.apply_config(next_cfg) {
        Ok(()) => {}
        Err(err) => {
            assert!(false, "{}", err.message());
            return;
        }
    }
    let tel = proc.telemetry();
    assert!(approx_eq(tel.phase, before, 1.0e-6));
    assert!(approx_eq(tel.effective_rate_hz, 8.0, 1.0e-5));
}

use super::*;

const SAMPLE_RATE: f32 = 48_000.0;

#[test]
fn config_validation_rejects_invalid_parameters() {
    assert_eq!(
        TremoloRingModConfig::new(0.0),
        Err(TremoloRingModError::InvalidSampleRate)
    );
    assert_eq!(
        TremoloRingModConfig::new(f32::NAN),
        Err(TremoloRingModError::InvalidSampleRate)
    );

    let base = match TremoloRingModConfig::new(SAMPLE_RATE) {
        Ok(cfg) => cfg,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut cfg = base;
    cfg.rate_hz = 0.0;
    assert_eq!(cfg.validate(), Err(TremoloRingModError::InvalidRateHz));

    cfg = base;
    cfg.carrier_freq_hz = SAMPLE_RATE * 0.5;
    assert_eq!(
        cfg.validate(),
        Err(TremoloRingModError::InvalidCarrierFreqHz)
    );

    cfg = base;
    cfg.depth = 1.5;
    assert_eq!(cfg.validate(), Err(TremoloRingModError::InvalidDepth));

    cfg = base;
    cfg.mix = -0.1;
    assert_eq!(cfg.validate(), Err(TremoloRingModError::InvalidMix));

    cfg = base;
    cfg.stereo_phase_deg = 400.0;
    assert_eq!(
        cfg.validate(),
        Err(TremoloRingModError::InvalidStereoPhaseDeg)
    );

    cfg = base;
    cfg.symmetry = 0.01;
    assert_eq!(cfg.validate(), Err(TremoloRingModError::InvalidSymmetry));

    cfg = base;
    cfg.drive = 2.0;
    assert_eq!(cfg.validate(), Err(TremoloRingModError::InvalidDrive));

    cfg = base;
    cfg.smoothing_ms = 999.0;
    assert_eq!(cfg.validate(), Err(TremoloRingModError::InvalidSmoothingMs));

    cfg = base;
    cfg.output_gain = -1.0;
    assert_eq!(cfg.validate(), Err(TremoloRingModError::InvalidOutputGain));

    assert!(
        TremoloRingModError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );
    assert!(
        TremoloRingModError::BufferLengthMismatch
            .message_zh()
            .contains("长度")
    );
}

#[test]
fn trig_helpers_match_expected_cardinal_values() {
    assert!((sin_turns(0.0) - 0.0).abs() < 1e-5);
    assert!((sin_turns(0.25) - 1.0).abs() < 1e-5);
    assert!((sin_turns(0.5) - 0.0).abs() < 1e-5);
    assert!((sin_turns(0.75) + 1.0).abs() < 1e-5);
    assert!((cos_turns(0.0) - 1.0).abs() < 1e-5);
    assert!((cos_turns(0.25) - 0.0).abs() < 1e-5);
    assert!((cos_turns(0.5) + 1.0).abs() < 1e-5);
    assert!((tanh_approx(0.0) - 0.0).abs() < 1e-6);
    assert!(tanh_approx(10.0) <= 1.0);
    assert!(tanh_approx(-10.0) >= -1.0);
}

#[test]
fn waveforms_stay_bounded_and_respect_symmetry() {
    let waves = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::SawUp,
        LfoWaveform::SawDown,
        LfoWaveform::Square,
        LfoWaveform::SampleAndHold,
    ];
    for wave in waves {
        for step in 0..=100 {
            let phase = (step as f32) / 100.0;
            let value = evaluate_waveform(wave, phase, 0.3, 0.42);
            assert!(value.is_finite());
            assert!((-1.0..=1.0).contains(&value));
        }
    }
    assert_eq!(evaluate_waveform(LfoWaveform::Square, 0.2, 0.3, 0.0), 1.0);
    assert_eq!(evaluate_waveform(LfoWaveform::Square, 0.4, 0.3, 0.0), -1.0);
    assert!((evaluate_waveform(LfoWaveform::Triangle, 0.25, 0.25, 0.0) - 1.0).abs() < 1e-5);
    assert!((evaluate_waveform(LfoWaveform::SampleAndHold, 0.6, 0.5, -0.75) + 0.75).abs() < 1e-6);
}

#[test]
fn tremolo_zero_depth_is_transparent() {
    let mut cfg = match TremoloRingModConfig::new(SAMPLE_RATE) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.depth = 0.0;
    cfg.smoothing_ms = 0.0;
    let mut proc = match TremoloRingModProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for i in 0..256 {
        let x = ((i as f32) * 0.05).clamp(-1.0, 1.0);
        let out = proc.process_sample(StereoFrame { left: x, right: -x });
        assert!((out.left - x).abs() < 1e-6);
        assert!((out.right + x).abs() < 1e-6);
    }
}

#[test]
fn tremolo_stereo_phase_offset_creates_opposite_gain() {
    let mut cfg = match TremoloRingModConfig::new(SAMPLE_RATE) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.mode = ModulationMode::Tremolo;
    cfg.waveform = LfoWaveform::Sine;
    cfg.depth = 1.0;
    cfg.mix = 1.0;
    cfg.stereo_phase_deg = 180.0;
    cfg.rate_hz = 10.0;
    cfg.smoothing_ms = 0.0;
    let mut proc = match TremoloRingModProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut max_diff: f32 = 0.0;
    for _ in 0..4800 {
        let out = proc.process_sample(StereoFrame::mono(1.0));
        assert!(out.left >= 0.0 && out.left <= 1.0);
        assert!(out.right >= 0.0 && out.right <= 1.0);
        let diff = (out.left - out.right).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    assert!(max_diff > 0.9);
}

#[test]
fn ring_mod_and_diode_drive_produce_bipolar_modulation() {
    let mut cfg = match TremoloRingModConfig::new(SAMPLE_RATE) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.mode = ModulationMode::RingMod;
    cfg.carrier_freq_hz = 400.0;
    cfg.depth = 1.0;
    cfg.drive = 0.6;
    cfg.smoothing_ms = 0.0;
    let mut proc = match TremoloRingModProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut saw_positive = false;
    let mut saw_negative = false;
    for _ in 0..480 {
        let out = proc.process_mono_sample(1.0);
        assert!(out.is_finite());
        assert!(out.abs() <= 1.0);
        if out > 0.5 {
            saw_positive = true;
        }
        if out < -0.5 {
            saw_negative = true;
        }
    }
    assert!(saw_positive);
    assert!(saw_negative);
}

#[test]
fn autopan_preserves_equal_power_energy() {
    let mut cfg = match TremoloRingModConfig::new(SAMPLE_RATE) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.mode = ModulationMode::AutoPan;
    cfg.depth = 1.0;
    cfg.mix = 1.0;
    cfg.smoothing_ms = 0.0;
    let mut proc = match TremoloRingModProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    for _ in 0..512 {
        let out = proc.process_sample(StereoFrame::mono(0.8));
        let power = out.left * out.left + out.right * out.right;
        assert!((power - 0.64).abs() < 1e-3);
    }
}

#[test]
fn hybrid_mode_and_tempo_sync_work() {
    let mut cfg = match TremoloRingModConfig::new(SAMPLE_RATE) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.mode = ModulationMode::Hybrid;
    cfg.depth = 0.8;
    cfg.mix = 1.0;
    cfg.drive = 0.3;
    cfg.smoothing_ms = 0.0;
    let mut proc = match TremoloRingModProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let hz = match proc.set_tempo_sync(120.0, SyncDivision::Eighth) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((hz - 4.0).abs() < 1e-5);
    assert_eq!(
        proc.set_tempo_sync(0.0, SyncDivision::Quarter),
        Err(TremoloRingModError::InvalidTempoBpm)
    );

    let mut buffer = [0.5_f32; 128];
    proc.process_mono_in_place(&mut buffer);
    for sample in buffer {
        assert!(sample.is_finite());
        assert!(sample.abs() <= 1.0);
    }
}

#[test]
fn buffer_apis_handle_mismatch_and_match_in_place() {
    let cfg = match TremoloRingModConfig::new(SAMPLE_RATE) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut proc_a = match TremoloRingModProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut proc_b = proc_a.clone();

    let in_l = [0.2_f32, 0.4, -0.3, 0.7];
    let in_r = [-0.1_f32, 0.5, 0.2, -0.6];
    let mut out_l = [0.0_f32; 4];
    let mut out_r = [0.0_f32; 4];
    let mut short = [0.0_f32; 2];

    assert_eq!(
        proc_a.process_stereo_buffers(&in_l, &in_r, &mut short, &mut out_r),
        Err(TremoloRingModError::BufferLengthMismatch)
    );
    assert!(
        proc_a
            .process_stereo_buffers(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );

    let mut inplace_l = in_l;
    let mut inplace_r = in_r;
    assert!(
        proc_b
            .process_stereo_in_place(&mut inplace_l, &mut inplace_r)
            .is_ok()
    );
    assert_eq!(out_l, inplace_l);
    assert_eq!(out_r, inplace_r);

    let nan_out = proc_a.process_sample(StereoFrame {
        left: f32::NAN,
        right: f32::INFINITY,
    });
    assert!(nan_out.left.is_finite());
    assert!(nan_out.right.is_finite());
}

#[test]
fn reset_produces_deterministic_output() {
    let mut cfg = match TremoloRingModConfig::new(SAMPLE_RATE) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.waveform = LfoWaveform::SampleAndHold;
    cfg.rate_hz = 25.0;
    let mut proc = match TremoloRingModProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut first = [0.0_f32; 200];
    let mut second = [0.0_f32; 200];
    for item in first.iter_mut() {
        *item = proc.process_mono_sample(0.75);
    }
    proc.reset();
    for item in second.iter_mut() {
        *item = proc.process_mono_sample(0.75);
    }
    assert_eq!(first, second);
}

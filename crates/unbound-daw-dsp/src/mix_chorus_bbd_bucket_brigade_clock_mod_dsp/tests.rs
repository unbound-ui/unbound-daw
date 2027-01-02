use super::{
    BbdChipModel, BbdChorusConfig, BbdChorusError, BbdChorusPreset, BbdChorusProcessor,
    BbdInterpolation, ChorusMode, LfoWaveform, audit_bbd_config, clock_to_delay_ms,
    delay_ms_to_clock_hz,
};

#[test]
fn clock_and_delay_conversion_roundtrip() {
    let stages = 1024;
    let clk = 64000.0;
    let delay = clock_to_delay_ms(stages, clk);
    assert!((delay - 8.0).abs() < 1.0e-6);
    let recovered = delay_ms_to_clock_hz(stages, delay);
    assert!((recovered - clk).abs() < 1.0e-3);
}

#[test]
fn preset_validation_and_audit_fingerprint_deterministic() {
    let presets = [
        BbdChorusPreset::JunoWarm,
        BbdChorusPreset::Ce2Classic,
        BbdChorusPreset::DimensionWide,
        BbdChorusPreset::VibratoPitch,
        BbdChorusPreset::Mn3005Lush,
    ];
    for preset in presets {
        let cfg = BbdChorusConfig::from_preset(preset);
        assert!(cfg.validate().is_ok());
        let audit1 = audit_bbd_config(48000.0, &cfg);
        let audit2 = audit_bbd_config(48000.0, &cfg);
        assert!(audit1.is_ok());
        assert_eq!(audit1, audit2);
        if let Ok(a) = audit1 {
            assert!(a.min_delay_ms > 0.0);
            assert!(a.min_delay_ms <= a.base_delay_ms);
            assert!(a.base_delay_ms <= a.max_delay_ms);
            assert!(a.min_filter_cutoff_hz <= a.max_filter_cutoff_hz);
        }
    }
}

#[test]
fn rejects_invalid_config_with_zh_message() {
    let mut cfg = BbdChorusConfig::default_config();
    cfg.stage_count = 16;
    let err = BbdChorusProcessor::new(48000.0, cfg).err();
    assert_eq!(err, Some(BbdChorusError::InvalidStageCount));
    if let Some(e) = err {
        assert!(e.message_zh().contains("级数"));
    }

    let bad_sr = BbdChorusProcessor::new(1000.0, BbdChorusConfig::default_config()).err();
    assert_eq!(bad_sr, Some(BbdChorusError::InvalidSampleRate));

    let mut bad_fb = BbdChorusConfig::default_config();
    bad_fb.feedback = 1.2;
    assert_eq!(bad_fb.validate(), Err(BbdChorusError::InvalidFeedback));

    let mut bad_clk = BbdChorusConfig::default_config();
    bad_clk.min_clock_hz = 100000.0;
    bad_clk.max_clock_hz = 50000.0;
    assert_eq!(bad_clk.validate(), Err(BbdChorusError::InvalidClockRange));
}

#[test]
fn processes_stereo_audio_without_nan_or_blowup() {
    let mut proc = match BbdChorusProcessor::with_preset(48000.0, BbdChorusPreset::Ce2Classic) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut energy = 0.0f64;
    let mut i = 0usize;
    while i < 4800 {
        let phase = (i as f64) * 2.0 * core::f64::consts::PI * 220.0 / 48000.0;
        let x = (phase.sin() * 0.4) as f32;
        let (l, r) = proc.process_frame_stereo(x, x);
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(l.abs() < 3.0);
        assert!(r.abs() < 3.0);
        energy += (l as f64) * (l as f64) + (r as f64) * (r as f64);
        i += 1;
    }
    assert!(energy > 10.0);
    let tel = proc.telemetry();
    assert!(tel.clock_ticks_total > 0);
    assert!(tel.current_delay_left_ms > 0.0);
    assert!(tel.current_delay_right_ms > 0.0);
}

#[test]
fn sanitizes_non_finite_inputs() {
    let mut proc = match BbdChorusProcessor::with_preset(44100.0, BbdChorusPreset::JunoWarm) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let samples = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.25, -0.25];
    for s in samples {
        let (l, r) = proc.process_frame_stereo(s, s);
        assert!(l.is_finite());
        assert!(r.is_finite());
    }
}

#[test]
fn stereo_invert_and_quadrature_produce_channel_difference() {
    let mut cfg = BbdChorusConfig::from_preset(BbdChorusPreset::JunoWarm);
    cfg.mode = ChorusMode::InvertStereo;
    cfg.noise_floor = 0.0;
    cfg.wet_mix = 1.0;
    let mut proc = match BbdChorusProcessor::new(48000.0, cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut diff_energy = 0.0f64;
    let mut i = 0usize;
    while i < 4000 {
        let phase = (i as f64) * 2.0 * core::f64::consts::PI * 330.0 / 48000.0;
        let s = (phase.sin() * 0.5) as f32;
        let (l, r) = proc.process_frame_stereo(s, s);
        let d = (l - r) as f64;
        diff_energy += d * d;
        i += 1;
    }
    assert!(diff_energy > 1.0);
}

#[test]
fn block_processing_validates_lengths_and_matches_frame_output() {
    let cfg = BbdChorusConfig::from_preset(BbdChorusPreset::DimensionWide);
    let mut proc_block = match BbdChorusProcessor::new(48000.0, cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut proc_frame = match BbdChorusProcessor::new(48000.0, cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let in_l = [0.1f32, -0.2, 0.3, -0.15, 0.05, 0.25, -0.3, 0.12];
    let in_r = [0.05f32, -0.1, 0.2, -0.25, 0.15, 0.1, -0.2, 0.08];
    let mut out_l = [0.0f32; 8];
    let mut out_r = [0.0f32; 8];
    let mut bad_r = [0.0f32; 4];

    assert_eq!(
        proc_block.process_block_stereo(&in_l, &in_r, &mut out_l, &mut bad_r),
        Err(BbdChorusError::InvalidChannelCount)
    );
    assert!(
        proc_block
            .process_block_stereo(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    let mut i = 0usize;
    while i < 8 {
        let (fl, fr) = proc_frame.process_frame_stereo(in_l[i], in_r[i]);
        assert_eq!(out_l[i], fl);
        assert_eq!(out_r[i], fr);
        i += 1;
    }
}

#[test]
fn all_chip_models_interpolations_and_waveforms_work() {
    let models = [
        BbdChipModel::Mn3004,
        BbdChipModel::Mn3007,
        BbdChipModel::Mn3207,
        BbdChipModel::Mn3005,
        BbdChipModel::Custom,
    ];
    for model in models {
        assert!(model.default_stages() >= 64);
        assert!(!model.display_name_zh().is_empty());
    }
    let interps = [
        BbdInterpolation::SampleHold,
        BbdInterpolation::Linear,
        BbdInterpolation::CubicHermite,
    ];
    let waves = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::JunoTriangle,
        LfoWaveform::DualPhase,
    ];
    for interp in interps {
        assert!(!interp.display_name_zh().is_empty());
        for wave in waves {
            assert!(!wave.display_name_zh().is_empty());
            let mut cfg = BbdChorusConfig::default_config();
            cfg.interpolation = interp;
            cfg.waveform = wave;
            let mut proc = match BbdChorusProcessor::new(48000.0, cfg) {
                Ok(p) => p,
                Err(_) => return assert!(false),
            };
            let y = proc.process_sample_mono(0.3);
            assert!(y.is_finite());
        }
    }
}

#[test]
fn reset_clears_accumulated_state() {
    let mut cfg = BbdChorusConfig::from_preset(BbdChorusPreset::Mn3005Lush);
    cfg.noise_floor = 0.0;
    let mut proc = match BbdChorusProcessor::new(48000.0, cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut i = 0usize;
    while i < 1024 {
        let _ = proc.process_frame_stereo(0.5, -0.5);
        i += 1;
    }
    assert!(proc.telemetry().peak_output > 0.0);
    proc.reset();
    let tel = proc.telemetry();
    assert_eq!(tel.peak_output, 0.0);
    assert_eq!(tel.clock_ticks_total, 0);
    assert_eq!(tel.lfo_phase, 0.0);
}

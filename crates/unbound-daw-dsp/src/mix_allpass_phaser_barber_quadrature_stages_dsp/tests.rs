use super::{
    AllpassStage, BarberpoleConfig, BarberpolePhaser, BarberpolePreset, OutputMode, PhaserError,
    QuadratureHilbertPair, SweepDirection, WindowShape, evaluate_window, log10_f64,
    sanitize_sample,
};

#[test]
fn test_config_validation_rejects_invalid_parameters() {
    let mut cfg = BarberpoleConfig::preset(BarberpolePreset::ClassicUpward, 48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidSampleRate));
    assert!(!PhaserError::InvalidSampleRate.message_zh().is_empty());

    cfg.sample_rate_hz = 48_000.0;
    cfg.stages_per_voice = 5;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidStageCount));

    cfg.stages_per_voice = 6;
    cfg.voice_count = 1;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidVoiceCount));

    cfg.voice_count = 4;
    cfg.rate_hz = 0.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidRate));

    cfg.rate_hz = 0.5;
    cfg.min_freq_hz = 2_000.0;
    cfg.max_freq_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFrequencyRange));

    cfg.min_freq_hz = 100.0;
    cfg.max_freq_hz = 4_000.0;
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFeedback));

    cfg.feedback = 0.5;
    cfg.wet_mix = 1.2;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidWetMix));

    cfg.wet_mix = 0.5;
    cfg.stereo_phase_offset = 0.8;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidStereoOffset));

    cfg.stereo_phase_offset = 0.25;
    cfg.quadrature_depth = -0.1;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidQuadratureDepth));

    cfg.quadrature_depth = 0.5;
    cfg.soft_clip_drive = f64::NAN;
    assert_eq!(cfg.validate(), Err(PhaserError::NonFiniteParameter));
}

#[test]
fn test_allpass_stage_unit_magnitude_across_band() {
    let sr = 48_000.0;
    let mut stage = AllpassStage::new(0.0);
    stage.set_cutoff_hz(1_000.0, sr);
    let freqs = [40.0, 200.0, 1_000.0, 4_000.0, 12_000.0, 20_000.0];
    for f in freqs {
        let mag = stage.magnitude_response(f, sr);
        assert!((mag - 1.0).abs() < 1.0e-9);
    }
    let phase_at_cutoff = stage.phase_response_rad(1_000.0, sr);
    assert!((phase_at_cutoff + core::f64::consts::FRAC_PI_2).abs() < 1.0e-6);
}

#[test]
fn test_hann_window_constant_sum_property() {
    let voices = 4usize;
    let steps = 16usize;
    let mut s = 0usize;
    while s < steps {
        let base = (s as f64) / (steps as f64);
        let mut sum = 0.0;
        let mut v = 0usize;
        while v < voices {
            let p = base + (v as f64) / (voices as f64);
            sum += evaluate_window(WindowShape::Hann, p);
            v += 1;
        }
        assert!((sum - 2.0).abs() < 1.0e-9);
        s += 1;
    }
    let tri_sum =
        evaluate_window(WindowShape::Triangle, 0.25) + evaluate_window(WindowShape::Triangle, 0.75);
    assert!((tri_sum - 1.0).abs() < 1.0e-9);
    let tukey_mid = evaluate_window(WindowShape::Tukey, 0.5);
    assert!((tukey_mid - 1.0).abs() < 1.0e-9);
}

#[test]
fn test_hilbert_quadrature_pair_phase_difference() {
    let sr = 48_000.0;
    let mut pair = QuadratureHilbertPair::new();
    let delta = pair.phase_delta_rad(1_000.0, sr);
    assert!(delta.is_finite());
    let mut n = 0usize;
    let mut energy_i = 0.0;
    let mut energy_q = 0.0;
    while n < 512 {
        let x = ((n as f64) * 2.0 * core::f64::consts::PI * 1_000.0 / sr).sin();
        let (oi, oq) = pair.process(x);
        if n >= 64 {
            energy_i += oi * oi;
            energy_q += oq * oq;
        }
        n += 1;
    }
    assert!(energy_i > 10.0);
    assert!(energy_q > 10.0);
    let ratio = energy_i / energy_q;
    assert!(ratio > 0.8 && ratio < 1.25);
}

#[test]
fn test_barberpole_presets_and_notch_count() {
    let presets = [
        (BarberpolePreset::SubtleWarm, 2usize),
        (BarberpolePreset::ClassicUpward, 3usize),
        (BarberpolePreset::DeepDownward, 4usize),
        (BarberpolePreset::WideQuadrature, 3usize),
        (BarberpolePreset::JetFeedback, 6usize),
    ];
    for (preset, expected_notches) in presets {
        let phaser = match BarberpolePhaser::from_preset(preset, 48_000.0) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert_eq!(phaser.theoretical_notch_count(), expected_notches);
        let phase_val = phaser.allpass_cascade_phase_rad(1_000.0, 1_000.0);
        assert!(phase_val.is_finite());
    }
}

#[test]
fn test_stereo_block_and_interleaved_processing() {
    let mut cfg = BarberpoleConfig::preset(BarberpolePreset::ClassicUpward, 48_000.0);
    cfg.direction = SweepDirection::Alternating;
    cfg.output_mode = OutputMode::BarberpoleStereo;
    let mut phaser = match BarberpolePhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut left = [0.0; 128];
    let mut right = [0.0; 128];
    let mut idx = 0usize;
    while idx < left.len() {
        let t = (idx as f64) * 2.0 * core::f64::consts::PI * 440.0 / 48_000.0;
        left[idx] = t.sin() * 0.5;
        right[idx] = t.cos() * 0.5;
        idx += 1;
    }

    assert!(phaser.process_block_stereo(&mut left, &mut right).is_ok());
    let mut short_right = [0.0; 64];
    assert_eq!(
        phaser.process_block_stereo(&mut left, &mut short_right),
        Err(PhaserError::MismatchedBufferLengths)
    );

    let mut interleaved = [0.25; 64];
    assert!(phaser.process_interleaved_stereo(&mut interleaved).is_ok());
    let mut odd_buf = [0.25; 5];
    assert_eq!(
        phaser.process_interleaved_stereo(&mut odd_buf),
        Err(PhaserError::OddInterleavedLength)
    );

    let mut freqs = [0.0; 8];
    let mut weights = [0.0; 8];
    assert_eq!(phaser.current_voice_frequencies(0, &mut freqs), Ok(4));
    assert_eq!(phaser.current_voice_weights(1, &mut weights), Ok(4));
    assert_eq!(
        phaser.current_voice_frequencies(2, &mut freqs),
        Err(PhaserError::ChannelOutOfRange)
    );
    let mut small = [0.0; 2];
    assert_eq!(
        phaser.current_voice_weights(0, &mut small),
        Err(PhaserError::OutputBufferTooSmall)
    );

    let report = phaser.evaluate_health_report();
    assert_eq!(report.processed_frames, 160);
    assert!(report.max_abs_output < 2.0);
    assert!(report.weight_sum_deviation < 1.0e-6);
    assert!(report.fingerprint != 0);
}

#[test]
fn test_sanitization_and_reset_determinism() {
    assert_eq!(sanitize_sample(f64::NAN), 0.0);
    assert_eq!(sanitize_sample(f64::INFINITY), 0.0);
    assert_eq!(sanitize_sample(1.0e-30), 0.0);
    assert!((log10_f64(1_000.0) - 3.0).abs() < 1.0e-6);

    let cfg = BarberpoleConfig::preset(BarberpolePreset::JetFeedback, 44_100.0);
    let mut p1 = match BarberpolePhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut p2 = match BarberpolePhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let (nl, nr) = p1.process_sample_stereo(f64::NAN, f64::INFINITY);
    assert_eq!(nl, 0.0);
    assert_eq!(nr, 0.0);
    assert_eq!(p1.evaluate_health_report().nan_or_inf_sanitized, 2);

    p1.reset();
    assert_eq!(p1.evaluate_health_report().processed_frames, 0);
    let mut i = 0usize;
    while i < 64 {
        let s = ((i as f64) * 0.1).sin() * 0.4;
        let a = p1.process_sample_stereo(s, -s);
        let b = p2.process_sample_stereo(s, -s);
        assert!((a.0 - b.0).abs() < 1.0e-12);
        assert!((a.1 - b.1).abs() < 1.0e-12);
        i += 1;
    }
    assert_eq!(
        p1.estimate_state_fingerprint(),
        p2.estimate_state_fingerprint()
    );
}

use super::*;

fn make_sine_sample(sample_rate_hz: f64, freq_hz: f64, index: usize, amplitude: f64) -> f64 {
    let phase = 2.0 * PI * freq_hz * (index as f64) / sample_rate_hz;
    amplitude * sin_f64(phase)
}

fn make_pseudo_noise(seed: &mut u64) -> f64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let bits = ((*seed >> 33) as u32) as f64;
    (bits / 2147483647.5) - 1.0
}

#[test]
fn test_math_helpers_accuracy() {
    let db = -12.0;
    let lin = db_to_lin(db);
    assert!((lin - 0.25118864).abs() < 1.0e-4);
    assert!((lin_to_db(lin) - db).abs() < 1.0e-3);
    assert_eq!(db_to_lin(-140.0), 0.0);
    assert_eq!(lin_to_db(0.0), MIN_DB);
    assert!((sqrt_f64(2.0) - SQRT2).abs() < 1.0e-7);
    assert!((sin_f64(PI * 0.5) - 1.0).abs() < 1.0e-7);
    assert!((cos_f64(0.0) - 1.0).abs() < 1.0e-7);
    assert!((cos_f64(PI) + 1.0).abs() < 1.0e-6);
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let ok_cfg = VocalBreathSibilanceConfig::default();
    assert!(ok_cfg.validate().is_ok());

    let mut bad_sr = ok_cfg;
    bad_sr.sample_rate_hz = 1000.0;
    let err = bad_sr.validate().err();
    assert_eq!(err, Some(VocalBreathSibilanceError::InvalidSampleRate));
    assert!(matches!(err, Some(e) if !e.to_string().is_empty()));

    let mut bad_xover = ok_cfg;
    bad_xover.sibilance_split_hz = 30_000.0;
    assert_eq!(
        bad_xover.validate().err(),
        Some(VocalBreathSibilanceError::InvalidCrossoverFrequency)
    );

    let mut bad_q = ok_cfg;
    bad_q.breath_band_q = 12.0;
    assert_eq!(
        bad_q.validate().err(),
        Some(VocalBreathSibilanceError::InvalidFilterQ)
    );

    let mut bad_ratio = ok_cfg;
    bad_ratio.sibilance_ratio = 0.5;
    assert_eq!(
        bad_ratio.validate().err(),
        Some(VocalBreathSibilanceError::InvalidRatio)
    );

    let mut bad_sens = ok_cfg;
    bad_sens.breath_sensitivity = 1.5;
    assert_eq!(
        bad_sens.validate().err(),
        Some(VocalBreathSibilanceError::InvalidSensitivity)
    );

    let mut bad_mix = ok_cfg;
    bad_mix.split_output_mix = -0.1;
    assert_eq!(
        bad_mix.validate().err(),
        Some(VocalBreathSibilanceError::InvalidWeight)
    );

    let mut bad_time = ok_cfg;
    bad_time.breath_release_ms = 1200.0;
    assert_eq!(
        bad_time.validate().err(),
        Some(VocalBreathSibilanceError::InvalidTimeMs)
    );

    let mut bad_gain = ok_cfg;
    bad_gain.sibilance_max_reduction_db = 60.0;
    assert_eq!(
        bad_gain.validate().err(),
        Some(VocalBreathSibilanceError::InvalidGainRangeDb)
    );

    let mut bad_thr = ok_cfg;
    bad_thr.breath_threshold_db = 3.0;
    assert_eq!(
        bad_thr.validate().err(),
        Some(VocalBreathSibilanceError::InvalidThresholdDb)
    );
}

#[test]
fn test_soft_knee_gain_curve() {
    let below = compute_soft_knee_gain_db(-30.0, -20.0, 4.0, 4.0, 12.0);
    assert!((below - 0.0).abs() < 1.0e-9);

    let at_thr = compute_soft_knee_gain_db(-20.0, -20.0, 4.0, 4.0, 12.0);
    assert!(at_thr < 0.0 && at_thr > -1.0);

    let above = compute_soft_knee_gain_db(-12.0, -20.0, 4.0, 0.0, 12.0);
    assert!((above + 6.0).abs() < 1.0e-6);

    let clamped = compute_soft_knee_gain_db(20.0, -20.0, 10.0, 0.0, 9.0);
    assert!((clamped + 9.0).abs() < 1.0e-9);
}

#[test]
fn test_sibilance_reduction_on_high_frequency_burst() {
    let mut cfg = VocalBreathSibilanceConfig::default();
    cfg.sibilance_threshold_db = -26.0;
    cfg.sibilance_ratio = 6.0;
    cfg.sibilance_max_reduction_db = 14.0;
    let mut proc = match VocalBreathSibilanceProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut input = [0.0f64; 1024];
    let mut output = [0.0f64; 1024];
    for (i, sample) in input.iter_mut().enumerate() {
        *sample = make_sine_sample(cfg.sample_rate_hz, 7_800.0, i, 0.35);
    }
    let stats = match proc.process_block(&input, &mut output) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(stats.frames_processed, 1024);
    assert!(stats.sibilance_active_frames > 200);
    assert!(stats.peak_sibilance_reduction_db > 3.0);
    assert!(stats.output_rms_db < stats.input_rms_db - 2.0);
}

#[test]
fn test_voiced_low_frequency_preserves_level() {
    let cfg = VocalBreathSibilanceConfig::default();
    let mut proc = match VocalBreathSibilanceProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut input = [0.0f64; 2048];
    let mut output = [0.0f64; 2048];
    for (i, sample) in input.iter_mut().enumerate() {
        *sample = make_sine_sample(cfg.sample_rate_hz, 240.0, i, 0.35);
    }
    let stats = match proc.process_block(&input, &mut output) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(stats.sibilance_active_frames, 0);
    assert!(stats.peak_breath_reduction_db < 0.5);
    assert!((stats.output_rms_db - stats.input_rms_db).abs() < 0.6);
}

#[test]
fn test_breath_attenuation_activates_on_quiet_unvoiced_noise() {
    let mut cfg = VocalBreathSibilanceConfig::default();
    cfg.breath_threshold_db = -28.0;
    cfg.breath_sensitivity = 0.92;
    cfg.breath_max_attenuation_db = 18.0;
    cfg.breath_floor_ratio = 0.1;
    let mut proc = match VocalBreathSibilanceProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut seed = 0x1234_5678_9abc_def0u64;
    let mut input = [0.0f64; 4096];
    let mut output = [0.0f64; 4096];
    let mut prev_raw = 0.0f64;
    for sample in input.iter_mut() {
        let raw = make_pseudo_noise(&mut seed);
        *sample = (raw - 0.85 * prev_raw) * 0.025;
        prev_raw = raw;
    }
    let stats = match proc.process_block(&input, &mut output) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(stats.breath_active_frames > 0);
    assert!(stats.peak_breath_reduction_db > 1.5);
    assert!(stats.mean_breath_confidence > 0.1);
}

#[test]
fn test_split_block_separates_body_and_sibilance() {
    let cfg = VocalBreathSibilanceConfig::default();
    let mut proc = match VocalBreathSibilanceProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut input = [0.0f64; 1024];
    let mut body = [0.0f64; 1024];
    let mut sib = [0.0f64; 1024];
    for (i, sample) in input.iter_mut().enumerate() {
        *sample = make_sine_sample(cfg.sample_rate_hz, 300.0, i, 0.25)
            + make_sine_sample(cfg.sample_rate_hz, 9_000.0, i, 0.25);
    }
    let stats = match proc.process_split_block(&input, &mut body, &mut sib) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(stats.frames_processed, 1024);
    let mut body_energy = 0.0;
    let mut sib_energy = 0.0;
    for i in 256..1024 {
        body_energy += body[i] * body[i];
        sib_energy += sib[i] * sib[i];
    }
    assert!(body_energy > 1.0);
    assert!(sib_energy > 0.5);
}

#[test]
fn test_stereo_linked_processor_preserves_image() {
    let mut cfg = VocalBreathSibilanceConfig::default();
    cfg.sibilance_threshold_db = -26.0;
    let mut stereo = match StereoVocalBreathSibilanceProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut left_in = [0.0f64; 512];
    let mut right_in = [0.0f64; 512];
    let mut left_out = [0.0f64; 512];
    let mut right_out = [0.0f64; 512];
    for i in 0..512 {
        let s = make_sine_sample(cfg.sample_rate_hz, 8_000.0, i, 0.4);
        left_in[i] = s;
        right_in[i] = s * 0.5;
    }
    let stats =
        match stereo.process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out) {
            Ok(s) => s,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
    assert_eq!(stats.frames_processed, 512);
    for i in 64..512 {
        if left_out[i].abs() > 1.0e-3 {
            let ratio = right_out[i] / left_out[i];
            assert!((ratio - 0.5).abs() < 1.0e-6);
        }
    }
}

#[test]
fn test_error_paths_and_reset() {
    let cfg = VocalBreathSibilanceConfig::default();
    let mut proc = match VocalBreathSibilanceProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        proc.process_sample(f64::NAN).err(),
        Some(VocalBreathSibilanceError::NonFiniteInput)
    );
    assert_eq!(
        proc.process_sample(f64::INFINITY).err(),
        Some(VocalBreathSibilanceError::NonFiniteInput)
    );
    let empty: [f64; 0] = [];
    let mut empty_out: [f64; 0] = [];
    assert_eq!(
        proc.process_block(&empty, &mut empty_out).err(),
        Some(VocalBreathSibilanceError::EmptyInput)
    );
    let input = [0.1f64; 8];
    let mut short_out = [0.0f64; 4];
    assert_eq!(
        proc.process_block(&input, &mut short_out).err(),
        Some(VocalBreathSibilanceError::BufferLengthMismatch)
    );
    proc.reset();
    assert!((proc.last_breath_gain_db() - 0.0).abs() < 1.0e-6);
    assert!((proc.last_sibilance_gain_db() - 0.0).abs() < 1.0e-6);
}

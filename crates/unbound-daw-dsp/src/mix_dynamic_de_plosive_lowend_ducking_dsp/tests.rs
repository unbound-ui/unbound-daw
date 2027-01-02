use super::*;

fn sine_sample(sample_rate_hz: f32, freq_hz: f32, index: usize) -> f32 {
    let phase = MATH_TAU * (freq_hz as f64) * (index as f64) / (sample_rate_hz as f64);
    let (s, _) = sin_cos_f64(phase);
    s as f32
}

fn rms_energy(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &x in samples {
        sum += (x as f64) * (x as f64);
    }
    sqrt_f64(sum / (samples.len() as f64)) as f32
}

#[test]
fn math_helpers_accuracy() {
    assert!(abs_f64(sqrt_f64(2.0) - core::f64::consts::SQRT_2) < 1.0e-12);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(ln_f64(exp_f64(2.5)) - 2.5) < 1.0e-10);
    assert!(abs_f64(log10_f64(pow10_f64(-1.5)) + 1.5) < 1.0e-10);
    let (s, c) = sin_cos_f64(MATH_PI / 6.0);
    assert!(abs_f64(s - 0.5) < 1.0e-10);
    assert!(abs_f64(c - 0.866_025_403_784_438_6) < 1.0e-10);
    assert!(abs_f32(db_to_linear_f32(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(linear_to_db_f32(0.5) + 6.020_6) < 0.02);
}

#[test]
fn preset_validation_and_chinese_errors() {
    let modes = [
        DePlosiveMode::TransparentVocal,
        DePlosiveMode::AggressivePlosive,
        DePlosiveMode::BroadcastSpeech,
        DePlosiveMode::SubtleMastering,
    ];
    for mode in modes {
        let cfg = DePlosiveConfig::mode_preset(mode, 48_000.0);
        assert!(cfg.is_ok());
    }

    let mut bad = match DePlosiveConfig::mode_preset(DePlosiveMode::TransparentVocal, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    bad.sample_rate_hz = 1_000.0;
    let err = match bad.validate() {
        Ok(()) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert_eq!(err, DePlosiveError::InvalidSampleRate);
    assert!(err.message().contains("采样率"));

    bad.sample_rate_hz = 48_000.0;
    bad.plosive_band_low_hz = 200.0;
    bad.plosive_band_high_hz = 100.0;
    assert_eq!(bad.validate(), Err(DePlosiveError::InvalidPlosiveBand));

    bad.plosive_band_low_hz = 40.0;
    bad.plosive_band_high_hz = 180.0;
    bad.reference_mid_low_hz = 150.0;
    assert_eq!(bad.validate(), Err(DePlosiveError::InvalidReferenceBand));

    bad.reference_mid_low_hz = 500.0;
    bad.max_duck_db = 40.0;
    assert_eq!(bad.validate(), Err(DePlosiveError::InvalidMaxDuckDb));
}

#[test]
fn suppresses_low_end_plosive_burst_across_all_modes() {
    let sr = 48_000.0;
    let filter_modes = [
        DuckingFilterMode::DynamicLowShelf,
        DuckingFilterMode::DynamicHighPass,
        DuckingFilterMode::SplitBandLowGain,
    ];
    for fmode in filter_modes {
        let mut cfg = match DePlosiveConfig::mode_preset(DePlosiveMode::AggressivePlosive, sr) {
            Ok(c) => c,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        cfg.ducking_mode = fmode;
        let mut proc = match DynamicDePlosiveProcessor::new(cfg) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut input = [0.0_f32; 4096];
        let mut output = [0.0_f32; 4096];
        let mut i = 0;
        while i < input.len() {
            let env = if i >= 512 && i < 2048 { 0.9 } else { 0.0 };
            input[i] = env * sine_sample(sr, 75.0, i);
            output[i] = proc.process_sample_mono(input[i]);
            i += 1;
        }
        let in_rms = rms_energy(&input[768..2048]);
        let out_rms = rms_energy(&output[768..2048]);
        let snap = proc.meter_snapshot();
        assert!(snap.peak_gain_reduction_db > 4.0);
        assert!(snap.plosive_event_count >= 1);
        assert!(out_rms < in_rms * 0.75);
    }
}

#[test]
fn preserves_midrange_vocal_vowel() {
    let sr = 48_000.0;
    let cfg = match DePlosiveConfig::mode_preset(DePlosiveMode::TransparentVocal, sr) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut proc = match DynamicDePlosiveProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut input = [0.0_f32; 4096];
    let mut output = [0.0_f32; 4096];
    let mut i = 0;
    while i < input.len() {
        input[i] = 0.45 * sine_sample(sr, 1_100.0, i) + 0.15 * sine_sample(sr, 2_200.0, i);
        output[i] = proc.process_sample_mono(input[i]);
        i += 1;
    }
    let in_rms = rms_energy(&input[1024..3584]);
    let out_rms = rms_energy(&output[1024..3584]);
    let snap = proc.meter_snapshot();
    assert!(snap.peak_gain_reduction_db < 0.25);
    assert!(abs_f32(out_rms - in_rms) < 0.02);
}

#[test]
fn bypass_and_listen_delta_and_latency() {
    let sr = 48_000.0;
    let mut cfg = match DePlosiveConfig::mode_preset(DePlosiveMode::TransparentVocal, sr) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.bypass = true;
    let mut proc = match DynamicDePlosiveProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(proc.latency_samples(), 144);

    let mut out = [0.0_f32; 256];
    let mut i = 0;
    while i < out.len() {
        let inp = if i == 10 { 0.8 } else { 0.0 };
        out[i] = proc.process_sample_mono(inp);
        i += 1;
    }
    assert!(abs_f32(out[10 + 144] - 0.8) < 1.0e-6);

    cfg.bypass = false;
    cfg.listen_delta = true;
    assert!(proc.set_config(cfg).is_ok());
    proc.reset();
    let mut delta_buf = [0.0_f32; 2048];
    let mut j = 0;
    while j < delta_buf.len() {
        let x = 0.8 * sine_sample(sr, 70.0, j);
        delta_buf[j] = proc.process_sample_mono(x);
        j += 1;
    }
    assert!(rms_energy(&delta_buf[512..2048]) > 0.05);
}

#[test]
fn stereo_block_and_sidechain_and_nan_safety() {
    let sr = 44_100.0;
    let cfg = match DePlosiveConfig::mode_preset(DePlosiveMode::BroadcastSpeech, sr) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut proc = match DynamicDePlosiveProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut l_short = [0.0_f32; 16];
    let mut r_long = [0.0_f32; 32];
    assert_eq!(
        proc.process_block_stereo(&mut l_short, &mut r_long),
        Err(DePlosiveError::BufferLengthMismatch)
    );

    let mut left = [0.0_f32; 2048];
    let mut right = [0.0_f32; 2048];
    let mut sc = [0.0_f32; 2048];
    let mut i = 0;
    while i < left.len() {
        left[i] = 0.5 * sine_sample(sr, 80.0, i);
        right[i] = 0.5 * sine_sample(sr, 80.0, i);
        sc[i] = 0.9 * sine_sample(sr, 70.0, i);
        i += 1;
    }
    left[50] = f32::NAN;
    right[60] = f32::INFINITY;
    assert!(
        proc.process_block_stereo_with_sidechain(&mut left, &mut right, &sc)
            .is_ok()
    );
    for &x in &left {
        assert!(x.is_finite());
    }
    for &x in &right {
        assert!(x.is_finite());
    }
    assert!(proc.meter_snapshot().peak_gain_reduction_db > 1.0);
    proc.reset_meters();
    assert_eq!(proc.meter_snapshot().plosive_event_count, 0);
    assert_eq!(proc.meter_snapshot().peak_gain_reduction_db, 0.0);
}

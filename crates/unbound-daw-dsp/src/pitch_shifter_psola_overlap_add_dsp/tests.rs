use core::fmt::Write;

use super::{
    PsolaPitchShifter, PsolaPitchShifterConfig, PsolaPitchShifterError, cos_f32,
    hann_window_sample, semitones_cents_to_ratio, sqrt_f32,
};

const TEST_SAMPLE_RATE: f32 = 48000.0;
const TEST_TAU: f32 = core::f32::consts::TAU;
const TEST_FRAC_PI_2: f32 = core::f32::consts::FRAC_PI_2;

struct FixedTextBuf {
    data: [u8; 256],
    len: usize,
}

impl FixedTextBuf {
    fn new() -> Self {
        Self {
            data: [0; 256],
            len: 0,
        }
    }

    fn as_bytes(&self) -> &[u8] {
        &self.data[..self.len]
    }
}

impl Write for FixedTextBuf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let remaining = self.data.len().saturating_sub(self.len);
        let to_copy = if bytes.len() < remaining {
            bytes.len()
        } else {
            remaining
        };
        self.data[self.len..self.len + to_copy].copy_from_slice(&bytes[..to_copy]);
        self.len += to_copy;
        Ok(())
    }
}

fn sin_test(phase: f32) -> f32 {
    cos_f32(phase - TEST_FRAC_PI_2)
}

fn synth_harmonic_voice_sample(sample_index: usize, f0_hz: f32, sample_rate_hz: f32) -> f32 {
    let t = (sample_index as f32) / sample_rate_hz;
    let base = TEST_TAU * f0_hz * t;
    0.55 * cos_f32(base)
        + 0.25 * cos_f32(2.0 * base)
        + 0.12 * cos_f32(3.0 * base)
        + 0.08 * cos_f32(4.0 * base)
}

fn estimate_dominant_frequency_hz(
    signal: &[f32],
    sample_rate_hz: f32,
    min_hz: f32,
    max_hz: f32,
) -> f32 {
    let min_lag = (sample_rate_hz / max_hz) as usize;
    let max_lag = (sample_rate_hz / min_hz) as usize;
    let mut best_corr = -1.0_f32;
    let mut best_lag = min_lag;
    let mut lag = min_lag;
    while lag <= max_lag && lag < signal.len() / 2 {
        let compare_len = signal.len() - lag;
        let mut dot = 0.0_f32;
        let mut e0 = 0.0_f32;
        let mut e1 = 0.0_f32;
        let mut i = 0_usize;
        while i < compare_len {
            let a = signal[i];
            let b = signal[i + lag];
            dot += a * b;
            e0 += a * a;
            e1 += b * b;
            i += 1;
        }
        let denom = sqrt_f32(e0 * e1);
        let corr = if denom > 1.0e-9 { dot / denom } else { -1.0 };
        if corr > best_corr {
            best_corr = corr;
            best_lag = lag;
        }
        lag += 1;
    }

    let threshold = best_corr * 0.9;
    let mut first_lag = best_lag;
    let mut scan = min_lag + 1;
    while scan + 1 <= max_lag && scan + 1 < signal.len() / 2 {
        let prev = autocorrelation_at_lag(signal, scan - 1);
        let curr = autocorrelation_at_lag(signal, scan);
        let next = autocorrelation_at_lag(signal, scan + 1);
        if curr >= prev && curr >= next && curr >= threshold {
            first_lag = scan;
            break;
        }
        scan += 1;
    }
    sample_rate_hz / (first_lag as f32)
}

fn autocorrelation_at_lag(signal: &[f32], lag: usize) -> f32 {
    let compare_len = signal.len() - lag;
    let mut dot = 0.0_f32;
    let mut e0 = 0.0_f32;
    let mut e1 = 0.0_f32;
    let mut i = 0_usize;
    while i < compare_len {
        let a = signal[i];
        let b = signal[i + lag];
        dot += a * b;
        e0 += a * a;
        e1 += b * b;
        i += 1;
    }
    let denom = sqrt_f32(e0 * e1);
    if denom > 1.0e-9 { dot / denom } else { -1.0 }
}

fn assert_chinese_error_message(err: PsolaPitchShifterError) {
    let mut text = FixedTextBuf::new();
    let fmt_ok = write!(&mut text, "{err}").is_ok();
    assert!(fmt_ok);
    let bytes = text.as_bytes();
    assert!(!bytes.is_empty());
    let mut has_multibyte_utf8 = false;
    let mut has_ascii_alpha = false;
    for &b in bytes {
        if b >= 0x80 {
            has_multibyte_utf8 = true;
        }
        if b.is_ascii_alphabetic() {
            has_ascii_alpha = true;
        }
    }
    assert!(has_multibyte_utf8);
    assert!(!has_ascii_alpha);
}

#[test]
fn test_zero_pitch_shift_transparency() {
    let config = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    let Ok(mut shifter) = PsolaPitchShifter::new(config) else {
        assert!(false);
        return;
    };
    let latency = shifter.latency_samples();
    let total_samples = latency + 4096;
    let mut input = [0.0_f32; 8192];
    let mut output = [0.0_f32; 8192];
    for (idx, sample) in input.iter_mut().take(total_samples).enumerate() {
        *sample = synth_harmonic_voice_sample(idx, 220.0, TEST_SAMPLE_RATE);
    }
    let res = shifter.process_block(&input[..total_samples], &mut output[..total_samples]);
    assert!(res.is_ok());

    let eval_start = latency + 1024;
    let eval_count = total_samples - eval_start;
    let mut err_sq = 0.0_f32;
    let mut ref_sq = 0.0_f32;
    let mut i = eval_start;
    while i < total_samples {
        let expected = input[i - latency];
        let actual = output[i];
        let diff = actual - expected;
        err_sq += diff * diff;
        ref_sq += expected * expected;
        i += 1;
    }
    let rmse = sqrt_f32(err_sq / (eval_count as f32));
    let ref_rms = sqrt_f32(ref_sq / (eval_count as f32));
    assert!(ref_rms > 0.2);
    assert!(rmse < 1.0e-3);
    assert!(shifter.telemetry().is_voiced);
}

#[test]
fn test_octave_up_frequency_verification() {
    let mut config = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    config.semitones = 12.0;
    let Ok(mut shifter) = PsolaPitchShifter::new(config) else {
        assert!(false);
        return;
    };
    let latency = shifter.latency_samples();
    let total_samples = latency + 4096;
    let mut input = [0.0_f32; 8192];
    let mut output = [0.0_f32; 8192];
    for (idx, sample) in input.iter_mut().take(total_samples).enumerate() {
        *sample = synth_harmonic_voice_sample(idx, 220.0, TEST_SAMPLE_RATE);
    }
    assert!(
        shifter
            .process_block(&input[..total_samples], &mut output[..total_samples])
            .is_ok()
    );

    let steady_start = latency + 1536;
    let steady = &output[steady_start..steady_start + 2048];
    let detected_hz = estimate_dominant_frequency_hz(steady, TEST_SAMPLE_RATE, 150.0, 700.0);
    assert!(detected_hz > 415.0 && detected_hz < 465.0);
    assert!(shifter.telemetry().grains_synthesized > 10);
}

#[test]
fn test_octave_down_frequency_verification() {
    let mut config = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    config.semitones = -12.0;
    let Ok(mut shifter) = PsolaPitchShifter::new(config) else {
        assert!(false);
        return;
    };
    let latency = shifter.latency_samples();
    let total_samples = latency + 5120;
    let mut input = [0.0_f32; 9216];
    let mut output = [0.0_f32; 9216];
    for (idx, sample) in input.iter_mut().take(total_samples).enumerate() {
        *sample = synth_harmonic_voice_sample(idx, 300.0, TEST_SAMPLE_RATE);
    }
    assert!(
        shifter
            .process_block(&input[..total_samples], &mut output[..total_samples])
            .is_ok()
    );

    let steady_start = latency + 2048;
    let steady = &output[steady_start..steady_start + 2560];
    let detected_hz = estimate_dominant_frequency_hz(steady, TEST_SAMPLE_RATE, 90.0, 450.0);
    assert!(detected_hz > 138.0 && detected_hz < 162.0);
}

#[test]
fn test_extreme_shift_and_no_nan_stability() {
    let config = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    let Ok(mut shifter) = PsolaPitchShifter::new(config) else {
        assert!(false);
        return;
    };
    let shifts: [(f32, f32); 4] = [(24.0, 100.0), (-24.0, -100.0), (19.0, 50.0), (-19.0, -50.0)];
    for &(semi, cents) in &shifts {
        assert!(shifter.set_pitch_shift(semi, cents).is_ok());
        let mut idx = 0_usize;
        while idx < 2048 {
            let phase = TEST_TAU * 180.0 * (idx as f32) / TEST_SAMPLE_RATE;
            let sample = if idx % 257 == 0 {
                1.0
            } else {
                0.7 * sin_test(phase)
            };
            let Ok(out) = shifter.process_sample(sample) else {
                assert!(false);
                return;
            };
            assert!(out.is_finite());
            assert!(out > -16.0 && out < 16.0);
            idx += 1;
        }
    }
    shifter.reset();
    let Ok(after_reset) = shifter.process_sample(0.0) else {
        assert!(false);
        return;
    };
    assert!(after_reset.is_finite());
    assert_eq!(shifter.telemetry().grains_synthesized, 1);
}

#[test]
fn test_unvoiced_passthrough_fallback() {
    let mut config = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    config.semitones = 7.0;
    let Ok(mut shifter) = PsolaPitchShifter::new(config) else {
        assert!(false);
        return;
    };
    let latency = shifter.latency_samples();
    let total_samples = latency + 3072;
    let mut input = [0.0_f32; 7168];
    let mut output = [0.0_f32; 7168];
    let mut state: u32 = 0x1234_5678;
    for sample in input.iter_mut().take(total_samples) {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let norm = ((state >> 8) as f32) / 8_388_608.0 - 1.0;
        *sample = norm * 0.4;
    }
    assert!(
        shifter
            .process_block(&input[..total_samples], &mut output[..total_samples])
            .is_ok()
    );

    let telemetry = shifter.telemetry();
    assert!(!telemetry.is_voiced);
    let eval_start = latency + 1024;
    let mut err_sq = 0.0_f32;
    let mut ref_sq = 0.0_f32;
    let mut i = eval_start;
    while i < total_samples {
        let diff = output[i] - input[i - latency];
        err_sq += diff * diff;
        ref_sq += input[i - latency] * input[i - latency];
        i += 1;
    }
    assert!(ref_sq > 1.0);
    assert!(err_sq / ref_sq < 0.05);
}

#[test]
fn test_hann_window_and_ola_weight_normalization() {
    let len = 256_usize;
    let start_w = hann_window_sample(0, len);
    let mid_w = hann_window_sample(len / 2, len);
    let q1_w = hann_window_sample(len / 4, len);
    let q3_w = hann_window_sample((3 * len) / 4, len);
    assert!(start_w < 1.0e-5);
    assert!(mid_w > 0.999 && mid_w <= 1.001);
    assert!((q1_w - q3_w).abs() < 1.0e-4);
    assert!((q1_w - 0.5).abs() < 1.0e-4);

    let ratio_up = semitones_cents_to_ratio(12.0, 0.0);
    let ratio_down = semitones_cents_to_ratio(-12.0, 0.0);
    assert!((ratio_up - 2.0).abs() < 1.0e-4);
    assert!((ratio_down - 0.5).abs() < 1.0e-4);

    let mut config = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    config.semitones = 7.0;
    let Ok(mut shifter) = PsolaPitchShifter::new(config) else {
        assert!(false);
        return;
    };
    let latency = shifter.latency_samples();
    let total_samples = latency + 3072;
    let mut rms_acc = 0.0_f32;
    let mut count = 0_usize;
    let mut idx = 0_usize;
    while idx < total_samples {
        let s = synth_harmonic_voice_sample(idx, 200.0, TEST_SAMPLE_RATE);
        let Ok(out) = shifter.process_sample(s) else {
            assert!(false);
            return;
        };
        if idx >= latency + 1024 {
            rms_acc += out * out;
            count += 1;
        }
        idx += 1;
    }
    let out_rms = sqrt_f32(rms_acc / (count as f32));
    assert!(out_rms > 0.15 && out_rms < 1.2);
}

#[test]
fn test_dry_wet_mix_and_formant_preservation_controls() {
    let mut config = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    config.semitones = 5.0;
    config.dry_wet_mix = 0.0;
    let Ok(mut shifter) = PsolaPitchShifter::new(config) else {
        assert!(false);
        return;
    };
    let latency = shifter.latency_samples();
    let total_samples = latency + 2048;
    let mut input = [0.0_f32; 6144];
    let mut output = [0.0_f32; 6144];
    for (idx, sample) in input.iter_mut().take(total_samples).enumerate() {
        *sample = synth_harmonic_voice_sample(idx, 240.0, TEST_SAMPLE_RATE);
    }
    assert!(
        shifter
            .process_block(&input[..total_samples], &mut output[..total_samples])
            .is_ok()
    );

    let mut max_diff = 0.0_f32;
    let mut i = latency + 256;
    while i < total_samples {
        let d = (output[i] - input[i - latency]).abs();
        if d > max_diff {
            max_diff = d;
        }
        i += 1;
    }
    assert!(max_diff < 1.0e-5);

    assert!(shifter.set_dry_wet_mix(0.5).is_ok());
    assert!(shifter.set_formant_preservation(0.25).is_ok());
    let Ok(blended) = shifter.process_sample(0.25) else {
        assert!(false);
        return;
    };
    assert!(blended.is_finite());
}

#[test]
fn test_invalid_parameters_return_chinese_errors() {
    let mut bad_sr = PsolaPitchShifterConfig::default_for_sample_rate(1000.0);
    let err_sr = PsolaPitchShifter::new(bad_sr);
    assert_eq!(
        err_sr.err(),
        Some(PsolaPitchShifterError::InvalidSampleRate)
    );
    assert_chinese_error_message(PsolaPitchShifterError::InvalidSampleRate);

    bad_sr = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    bad_sr.semitones = 25.0;
    assert_eq!(
        PsolaPitchShifter::new(bad_sr).err(),
        Some(PsolaPitchShifterError::InvalidSemitones)
    );
    assert_chinese_error_message(PsolaPitchShifterError::InvalidSemitones);

    let mut bad_cents = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    bad_cents.cents = -120.0;
    assert_eq!(
        PsolaPitchShifter::new(bad_cents).err(),
        Some(PsolaPitchShifterError::InvalidCents)
    );
    assert_chinese_error_message(PsolaPitchShifterError::InvalidCents);

    let mut bad_mix = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    bad_mix.dry_wet_mix = 1.5;
    assert_eq!(
        PsolaPitchShifter::new(bad_mix).err(),
        Some(PsolaPitchShifterError::InvalidDryWetMix)
    );
    assert_chinese_error_message(PsolaPitchShifterError::InvalidDryWetMix);

    let mut bad_pitch = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    bad_pitch.min_pitch_hz = 500.0;
    bad_pitch.max_pitch_hz = 400.0;
    assert_eq!(
        PsolaPitchShifter::new(bad_pitch).err(),
        Some(PsolaPitchShifterError::InvalidPitchRange)
    );
    assert_chinese_error_message(PsolaPitchShifterError::InvalidPitchRange);

    let mut bad_voicing = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    bad_voicing.voicing_threshold = 0.0;
    assert_eq!(
        PsolaPitchShifter::new(bad_voicing).err(),
        Some(PsolaPitchShifterError::InvalidVoicingThreshold)
    );
    assert_chinese_error_message(PsolaPitchShifterError::InvalidVoicingThreshold);

    let mut bad_formant = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    bad_formant.formant_preservation = -0.1;
    assert_eq!(
        PsolaPitchShifter::new(bad_formant).err(),
        Some(PsolaPitchShifterError::InvalidFormantPreservation)
    );
    assert_chinese_error_message(PsolaPitchShifterError::InvalidFormantPreservation);

    let mut bad_smooth = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    bad_smooth.mix_smoothing_coeff = 0.0;
    assert_eq!(
        PsolaPitchShifter::new(bad_smooth).err(),
        Some(PsolaPitchShifterError::InvalidSmoothingCoeff)
    );
    assert_chinese_error_message(PsolaPitchShifterError::InvalidSmoothingCoeff);

    let config = PsolaPitchShifterConfig::default_for_sample_rate(TEST_SAMPLE_RATE);
    let Ok(mut shifter) = PsolaPitchShifter::new(config) else {
        assert!(false);
        return;
    };
    assert_eq!(
        shifter.process_sample(f32::NAN).err(),
        Some(PsolaPitchShifterError::NonFiniteInputSample)
    );
    assert_chinese_error_message(PsolaPitchShifterError::NonFiniteInputSample);

    let in_buf = [0.0_f32; 4];
    let mut out_buf = [0.0_f32; 3];
    assert_eq!(
        shifter.process_block(&in_buf, &mut out_buf).err(),
        Some(PsolaPitchShifterError::BufferLengthMismatch)
    );
    assert_chinese_error_message(PsolaPitchShifterError::BufferLengthMismatch);
}

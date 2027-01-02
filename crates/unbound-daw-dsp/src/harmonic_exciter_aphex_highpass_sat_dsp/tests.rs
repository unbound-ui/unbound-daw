use super::*;
use core::fmt::Write;

const TEST_SR: f64 = 48000.0;

struct FixedBuf {
    bytes: [u8; 256],
    len: usize,
}

impl FixedBuf {
    fn new() -> Self {
        Self {
            bytes: [0; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.bytes[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for FixedBuf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let raw = s.as_bytes();
        let avail = self.bytes.len().saturating_sub(self.len);
        let take = if raw.len() < avail { raw.len() } else { avail };
        let mut i = 0usize;
        while i < take {
            self.bytes[self.len + i] = raw[i];
            i += 1;
        }
        self.len += take;
        Ok(())
    }
}

fn fill_sine(buf: &mut [f32], freq_hz: f64, sample_rate_hz: f64, amplitude: f64) {
    let mut i = 0usize;
    while i < buf.len() {
        let phase = TWO_PI * freq_hz * (i as f64) / sample_rate_hz;
        let (s, _) = sin_cos_f64(phase);
        buf[i] = (s * amplitude) as f32;
        i += 1;
    }
}

fn dft_magnitude_at(samples: &[f32], start: usize, freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let n = samples.len().saturating_sub(start);
    if n == 0 {
        return 0.0;
    }
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let mut k = 0usize;
    while k < n {
        let x = samples[start + k] as f64;
        let angle = TWO_PI * freq_hz * (k as f64) / sample_rate_hz;
        let (s, c) = sin_cos_f64(angle);
        re += x * c;
        im -= x * s;
        k += 1;
    }
    2.0 * sqrt_f64(re * re + im * im) / (n as f64)
}

fn mean_value(samples: &[f32], start: usize) -> f64 {
    let n = samples.len().saturating_sub(start);
    if n == 0 {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    let mut i = start;
    while i < samples.len() {
        sum += samples[i] as f64;
        i += 1;
    }
    sum / (n as f64)
}

fn rms_value(samples: &[f32], start: usize) -> f64 {
    let n = samples.len().saturating_sub(start);
    if n == 0 {
        return 0.0;
    }
    let mut sq = 0.0_f64;
    let mut i = start;
    while i < samples.len() {
        let v = samples[i] as f64;
        sq += v * v;
        i += 1;
    }
    sqrt_f64(sq / (n as f64))
}

#[test]
fn math_primitives_accuracy() {
    assert!(abs_f64(sqrt_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(2.0) - 1.4142135623730951) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(9.0) - 3.0) < 1.0e-12);

    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(1.0) - 2.718281828459045) < 1.0e-10);
    assert!(abs_f64(ln_f64(exp_f64(2.5)) - 2.5) < 1.0e-9);
    assert!(abs_f64(ln_f64(1.0)) < 1.0e-12);

    let (s0, c0) = sin_cos_f64(0.0);
    assert!(abs_f64(s0) < 1.0e-12);
    assert!(abs_f64(c0 - 1.0) < 1.0e-12);

    let (sp, cp) = sin_cos_f64(HALF_PI);
    assert!(abs_f64(sp - 1.0) < 1.0e-10);
    assert!(abs_f64(cp) < 1.0e-10);

    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(tanh_f64(1.0) - 0.7615941559557649) < 1.0e-9);
    assert!(abs_f64(tanh_f64(-1.0) + 0.7615941559557649) < 1.0e-9);

    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(db_to_linear(-6.020599913279624) - 0.5) < 1.0e-6);
    assert!(abs_f64(linear_to_db(db_to_linear(-12.0)) + 12.0) < 1.0e-6);
}

#[test]
fn validation_rejects_out_of_range_and_uses_chinese_messages() {
    let base = ExciterConfig::default();
    assert!(base.validate().is_ok());
    assert_eq!(min_sample_rate_hz(), 8000.0);
    assert_eq!(max_sample_rate_hz(), 384000.0);
    assert_eq!(zero_latency_samples(), 0);

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 4000.0;
    assert_eq!(bad_sr.validate(), Err(ExciterError::InvalidSampleRate));

    let mut bad_hp = base;
    bad_hp.sidechain_hpf_hz = 100.0;
    assert_eq!(bad_hp.validate(), Err(ExciterError::InvalidSidechainCutoff));

    let mut bad_nyq = base;
    bad_nyq.sample_rate_hz = 16000.0;
    bad_nyq.sidechain_hpf_hz = 8000.0;
    assert_eq!(
        bad_nyq.validate(),
        Err(ExciterError::SidechainCutoffAboveNyquist)
    );

    let mut bad_q = base;
    bad_q.sidechain_q = 0.2;
    assert_eq!(bad_q.validate(), Err(ExciterError::InvalidFilterQ));

    let mut bad_drive = base;
    bad_drive.drive_db = 48.0;
    assert_eq!(bad_drive.validate(), Err(ExciterError::InvalidDriveDb));

    let mut bad_bal = base;
    bad_bal.even_odd_balance = 1.5;
    assert_eq!(bad_bal.validate(), Err(ExciterError::InvalidEvenOddBalance));

    let mut bad_bias = base;
    bad_bias.asymmetry_bias = 0.95;
    assert_eq!(bad_bias.validate(), Err(ExciterError::InvalidAsymmetryBias));

    let mut bad_dyn = base;
    bad_dyn.dynamic_sensitivity = -0.1;
    assert_eq!(
        bad_dyn.validate(),
        Err(ExciterError::InvalidDynamicSensitivity)
    );

    let mut bad_post = base;
    bad_post.post_hpf_hz = 5.0;
    assert_eq!(bad_post.validate(), Err(ExciterError::InvalidPostHpfCutoff));

    let mut bad_post_nyq = base;
    bad_post_nyq.sample_rate_hz = 16000.0;
    bad_post_nyq.post_hpf_hz = 8000.0;
    assert_eq!(
        bad_post_nyq.validate(),
        Err(ExciterError::PostHpfCutoffAboveNyquist)
    );

    let mut bad_ceil = base;
    bad_ceil.wet_ceiling_db = 3.0;
    assert_eq!(bad_ceil.validate(), Err(ExciterError::InvalidWetCeilingDb));

    let mut bad_atk = base;
    bad_atk.limiter_attack_ms = 0.01;
    assert_eq!(
        bad_atk.validate(),
        Err(ExciterError::InvalidLimiterAttackMs)
    );

    let mut bad_rel = base;
    bad_rel.limiter_release_ms = 2.0;
    assert_eq!(
        bad_rel.validate(),
        Err(ExciterError::InvalidLimiterReleaseMs)
    );

    let mut bad_phase = base;
    bad_phase.phase_shift = 1.2;
    assert_eq!(bad_phase.validate(), Err(ExciterError::InvalidPhaseShift));

    let mut bad_mix = base;
    bad_mix.wet_mix = -0.2;
    assert_eq!(bad_mix.validate(), Err(ExciterError::InvalidWetMix));

    let mut bad_trim = base;
    bad_trim.output_trim_db = 18.0;
    assert_eq!(bad_trim.validate(), Err(ExciterError::InvalidOutputTrimDb));

    let mut bad_smooth = base;
    bad_smooth.smoothing_ms = 0.1;
    assert_eq!(bad_smooth.validate(), Err(ExciterError::InvalidSmoothingMs));

    let variants = [
        ExciterError::InvalidSampleRate,
        ExciterError::InvalidSidechainCutoff,
        ExciterError::SidechainCutoffAboveNyquist,
        ExciterError::InvalidFilterQ,
        ExciterError::InvalidDriveDb,
        ExciterError::InvalidEvenOddBalance,
        ExciterError::InvalidAsymmetryBias,
        ExciterError::InvalidDynamicSensitivity,
        ExciterError::InvalidPostHpfCutoff,
        ExciterError::PostHpfCutoffAboveNyquist,
        ExciterError::InvalidWetCeilingDb,
        ExciterError::InvalidLimiterAttackMs,
        ExciterError::InvalidLimiterReleaseMs,
        ExciterError::InvalidPhaseShift,
        ExciterError::InvalidWetMix,
        ExciterError::InvalidOutputTrimDb,
        ExciterError::InvalidSmoothingMs,
        ExciterError::StereoBufferLengthMismatch,
    ];
    let mut idx = 0usize;
    while idx < variants.len() {
        let mut buf = FixedBuf::new();
        assert!(write!(&mut buf, "{}", variants[idx]).is_ok());
        let text = buf.as_str();
        assert!(!text.is_empty());
        assert!(!text.is_ascii());
        idx += 1;
    }
}

#[test]
fn sidechain_highpass_attenuates_low_and_passes_high() {
    let mut cfg = ExciterConfig::default();
    cfg.sidechain_hpf_hz = 4000.0;
    cfg.sidechain_q = 0.7071067811865476;
    let proc = match HarmonicExciterProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let low_mag = proc.sidechain_magnitude_at(200.0);
    let cutoff_mag = proc.sidechain_magnitude_at(4000.0);
    let high_mag = proc.sidechain_magnitude_at(14000.0);

    assert!(low_mag < 0.01);
    assert!(abs_f64(cutoff_mag - 0.70710678) < 0.03);
    assert!(high_mag > 0.92);
}

#[test]
fn low_frequency_fundamental_stays_clean_in_wet_branch() {
    let mut cfg = ExciterConfig::default();
    cfg.sidechain_hpf_hz = 5000.0;
    cfg.post_hpf_hz = 4000.0;
    cfg.drive_db = 18.0;
    cfg.wet_mix = 1.0;
    cfg.solo_wet = true;
    let mut proc = match HarmonicExciterProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut low_buf = [0.0_f32; 2048];
    fill_sine(&mut low_buf, 120.0, TEST_SR, 0.5);
    let low_metrics = proc.process_mono_in_place(&mut low_buf);

    proc.reset();
    let mut high_buf = [0.0_f32; 2048];
    fill_sine(&mut high_buf, 6000.0, TEST_SR, 0.5);
    let high_metrics = proc.process_mono_in_place(&mut high_buf);

    assert!(low_metrics.wet_rms < 0.005);
    assert!(high_metrics.wet_rms > 0.15);
    assert!(high_metrics.wet_rms > low_metrics.wet_rms * 30.0);
}

#[test]
fn even_and_odd_balance_controls_second_vs_third_harmonic() {
    let mut even_cfg = ExciterConfig::default();
    even_cfg.sidechain_hpf_hz = 1000.0;
    even_cfg.post_hpf_hz = 800.0;
    even_cfg.drive_db = 16.0;
    even_cfg.even_odd_balance = 0.0;
    even_cfg.asymmetry_bias = 0.65;
    even_cfg.dynamic_sensitivity = 0.0;
    even_cfg.wet_mix = 1.0;
    even_cfg.solo_wet = true;
    even_cfg.wet_ceiling_db = 0.0;

    let mut even_proc = match HarmonicExciterProcessor::new(even_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut even_buf = [0.0_f32; 4096];
    fill_sine(&mut even_buf, 2000.0, TEST_SR, 0.45);
    even_proc.process_mono_in_place(&mut even_buf);
    let even_h2 = dft_magnitude_at(&even_buf, 1024, 4000.0, TEST_SR);
    let even_h3 = dft_magnitude_at(&even_buf, 1024, 6000.0, TEST_SR);

    let mut odd_cfg = even_cfg;
    odd_cfg.even_odd_balance = 1.0;
    odd_cfg.asymmetry_bias = 0.0;
    let mut odd_proc = match HarmonicExciterProcessor::new(odd_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut odd_buf = [0.0_f32; 4096];
    fill_sine(&mut odd_buf, 2000.0, TEST_SR, 0.45);
    odd_proc.process_mono_in_place(&mut odd_buf);
    let odd_h2 = dft_magnitude_at(&odd_buf, 1024, 4000.0, TEST_SR);
    let odd_h3 = dft_magnitude_at(&odd_buf, 1024, 6000.0, TEST_SR);

    assert!(even_h2 > 0.08);
    assert!(even_h2 > odd_h2 * 10.0);
    assert!(odd_h3 > 0.08);
    assert!(odd_h3 > odd_h2 * 10.0);
    assert!(even_h2 > even_h3);
}

#[test]
fn post_highpass_removes_dc_offset_under_strong_asymmetry() {
    let mut cfg = ExciterConfig::default();
    cfg.sidechain_hpf_hz = 1500.0;
    cfg.post_hpf_hz = 1200.0;
    cfg.drive_db = 24.0;
    cfg.even_odd_balance = 0.0;
    cfg.asymmetry_bias = 0.8;
    cfg.wet_mix = 1.0;
    cfg.solo_wet = true;
    let mut proc = match HarmonicExciterProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut buf = [0.0_f32; 4096];
    fill_sine(&mut buf, 3000.0, TEST_SR, 0.6);
    let metrics = proc.process_mono_in_place(&mut buf);
    let steady_dc = abs_f64(mean_value(&buf, 1024));

    assert!(steady_dc < 1.0e-3);
    assert!(abs_f64(metrics.wet_dc_offset) < 5.0e-3);
    assert!(proc.post_hpf_magnitude_at(20.0) < 0.005);
}

#[test]
fn auto_peak_limiter_enforces_wet_ceiling_and_reports_gr() {
    let mut cfg = ExciterConfig::default();
    cfg.sidechain_hpf_hz = 1500.0;
    cfg.post_hpf_hz = 1000.0;
    cfg.drive_db = 30.0;
    cfg.wet_ceiling_db = -6.0;
    cfg.limiter_attack_ms = 0.1;
    cfg.limiter_release_ms = 30.0;
    cfg.wet_mix = 1.0;
    cfg.solo_wet = true;
    let mut proc = match HarmonicExciterProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut buf = [0.0_f32; 2048];
    fill_sine(&mut buf, 4000.0, TEST_SR, 0.9);
    let metrics = proc.process_mono_in_place(&mut buf);
    let ceiling_lin = db_to_linear(-6.0);

    assert!(metrics.wet_peak <= ceiling_lin + 1.0e-3);
    assert!(metrics.max_limiter_gr_db > 1.0);
    let (gr_l, _) = proc.current_limiter_gr_db();
    assert!(gr_l >= 0.0);
}

#[test]
fn zero_latency_parallel_mix_and_bypass_and_phase_invert() {
    let mut cfg = ExciterConfig::default();
    cfg.wet_mix = 0.0;
    cfg.output_trim_db = 0.0;
    let mut proc = match HarmonicExciterProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(proc.latency_samples(), 0);

    let dry_sample = 0.42_f64;
    let out_zero_mix = proc.process_sample_mono(dry_sample);
    assert!(abs_f64(out_zero_mix - dry_sample) < 1.0e-12);

    let mut bypass_cfg = ExciterConfig::default();
    bypass_cfg.wet_mix = 0.8;
    bypass_cfg.drive_db = 24.0;
    bypass_cfg.bypass = true;
    let mut bypass_proc = match HarmonicExciterProcessor::new(bypass_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf = [0.0_f32; 512];
    fill_sine(&mut buf, 5000.0, TEST_SR, 0.5);
    let mut ref_buf = [0.0_f32; 512];
    ref_buf.copy_from_slice(&buf);
    let bm = bypass_proc.process_mono_in_place(&mut buf);
    assert!(abs_f64(bm.wet_peak) < 1.0e-12);
    let mut i = 0usize;
    while i < buf.len() {
        assert!((buf[i] - ref_buf[i]).abs() < 1.0e-6);
        i += 1;
    }

    let mut norm_cfg = ExciterConfig::default();
    norm_cfg.wet_mix = 1.0;
    norm_cfg.solo_wet = true;
    norm_cfg.invert_wet_phase = false;
    let mut inv_cfg = norm_cfg;
    inv_cfg.invert_wet_phase = true;

    let mut p_norm = match HarmonicExciterProcessor::new(norm_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut p_inv = match HarmonicExciterProcessor::new(inv_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut b_norm = [0.0_f32; 512];
    let mut b_inv = [0.0_f32; 512];
    fill_sine(&mut b_norm, 5000.0, TEST_SR, 0.4);
    b_inv.copy_from_slice(&b_norm);
    p_norm.process_mono_in_place(&mut b_norm);
    p_inv.process_mono_in_place(&mut b_inv);

    let mut k = 0usize;
    while k < b_norm.len() {
        assert!((b_norm[k] + b_inv[k]).abs() < 1.0e-5);
        k += 1;
    }
}

#[test]
fn stereo_independence_copy_api_and_mismatch_error() {
    let mut proc = match HarmonicExciterProcessor::from_preset(ExciterPreset::MasterSheen, TEST_SR)
    {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut in_l = [0.0_f32; 512];
    let in_r = [0.0_f32; 512];
    fill_sine(&mut in_l, 6000.0, TEST_SR, 0.4);
    let mut out_l = [0.0_f32; 512];
    let mut out_r = [0.0_f32; 512];

    let metrics = match proc.process_stereo_copy(&in_l, &in_r, &mut out_l, &mut out_r) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(metrics.frames_processed, 512);
    assert!(rms_value(&out_l, 64) > 0.2);
    assert!(rms_value(&out_r, 64) < 1.0e-12);

    let mut short_r = [0.0_f32; 128];
    let mut full_l = [0.0_f32; 512];
    assert_eq!(
        proc.process_stereo_in_place(&mut full_l, &mut short_r),
        Err(ExciterError::StereoBufferLengthMismatch)
    );

    let (fl, fr) = proc.process_frame_stereo(0.25, -0.25);
    assert!(fl.is_finite() && fr.is_finite());
}

#[test]
fn non_finite_inputs_are_sanitized_without_state_poisoning() {
    let mut proc = match HarmonicExciterProcessor::from_preset(ExciterPreset::WarmTube, TEST_SR) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf = [0.0_f32; 256];
    fill_sine(&mut buf, 4500.0, TEST_SR, 0.4);
    buf[10] = f32::NAN;
    buf[20] = f32::INFINITY;
    buf[30] = f32::NEG_INFINITY;

    let metrics = proc.process_mono_in_place(&mut buf);
    assert_eq!(metrics.non_finite_inputs, 3);
    let mut i = 0usize;
    while i < buf.len() {
        assert!(buf[i].is_finite());
        i += 1;
    }
    assert_eq!(proc.last_metrics().non_finite_inputs, 3);
}

#[test]
fn live_parameter_update_smooths_transitions_and_all_presets_valid() {
    let presets = [
        ExciterPreset::VocalAir,
        ExciterPreset::MasterSheen,
        ExciterPreset::WarmTube,
        ExciterPreset::PercussionSparkle,
    ];
    let mut p_idx = 0usize;
    while p_idx < presets.len() {
        let mut proc = match HarmonicExciterProcessor::from_preset(presets[p_idx], TEST_SR) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut buf = [0.0_f32; 512];
        fill_sine(&mut buf, 5000.0, TEST_SR, 0.35);
        let m = proc.process_mono_in_place(&mut buf);
        assert!(m.output_peak.is_finite() && m.output_peak > 0.1);
        assert!(m.wet_rms > 0.01);
        p_idx += 1;
    }

    let mut cfg = ExciterConfig::from_preset(ExciterPreset::VocalAir, TEST_SR);
    cfg.wet_mix = 0.0;
    cfg.smoothing_ms = 20.0;
    let mut proc = match HarmonicExciterProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut next_cfg = proc.config();
    next_cfg.wet_mix = 1.0;
    next_cfg.solo_wet = true;
    assert!(proc.update_config(next_cfg).is_ok());

    let mut buf = [0.0_f32; 2048];
    fill_sine(&mut buf, 5000.0, TEST_SR, 0.5);
    proc.process_mono_in_place(&mut buf);
    let early_rms = rms_value(&buf[..256], 0);
    let late_rms = rms_value(&buf, 1536);
    assert!(late_rms > early_rms * 1.3);
}

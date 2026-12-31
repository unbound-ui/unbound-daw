use core::f64::consts::TAU;

use super::{
    LoudnessAnalyzer, LoudnessMatchConfig, LoudnessMatchError, MasteringLoudnessMatcher, abs_f64,
    compute_match_solution, compute_target_lufs_solution, db_to_linear, exp_f64, linear_to_db,
    ln_f64, log10_f64, pow10_f64, sin_cos_f64, tan_f64,
};

fn fill_sine(buf: &mut [f64], freq_hz: f64, sample_rate_hz: f64, amp: f64) {
    let mut i = 0usize;
    while i < buf.len() {
        let phase = TAU * freq_hz * (i as f64) / sample_rate_hz;
        let (s, _) = sin_cos_f64(phase);
        buf[i] = amp * s;
        i += 1;
    }
}

fn fill_multitone(buf: &mut [f64], sample_rate_hz: f64, amps: [f64; 4]) {
    let freqs = [60.0, 400.0, 2500.0, 10000.0];
    let mut i = 0usize;
    while i < buf.len() {
        let t = (i as f64) / sample_rate_hz;
        let mut sum = 0.0;
        let mut b = 0usize;
        while b < 4 {
            let (s, _) = sin_cos_f64(TAU * freqs[b] * t);
            sum += amps[b] * s;
            b += 1;
        }
        buf[i] = sum;
        i += 1;
    }
}

#[test]
fn core_math_accuracy() {
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(1.0) - core::f64::consts::E) < 1.0e-11);
    assert!(abs_f64(ln_f64(core::f64::consts::E) - 1.0) < 1.0e-11);
    assert!(abs_f64(log10_f64(1000.0) - 3.0) < 1.0e-10);
    assert!(abs_f64(pow10_f64(-2.0) - 0.01) < 1.0e-10);
    assert!(abs_f64(db_to_linear(20.0) - 10.0) < 1.0e-9);
    assert!(abs_f64(linear_to_db(0.5) - (-6.0205999)) < 1.0e-5);
    assert!(abs_f64(tan_f64(core::f64::consts::FRAC_PI_4) - 1.0) < 1.0e-10);
}

#[test]
fn config_validation_rejects_bad_values() {
    let mut cfg = LoudnessMatchConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4000.0;
    assert_eq!(cfg.validate(), Err(LoudnessMatchError::InvalidSampleRate));

    cfg = LoudnessMatchConfig::default();
    cfg.crossovers_hz = [1000.0, 500.0, 6000.0];
    assert_eq!(
        cfg.validate(),
        Err(LoudnessMatchError::InvalidCrossoverFrequencies)
    );

    cfg = LoudnessMatchConfig::default();
    cfg.target_lufs = -1.0;
    assert_eq!(
        cfg.validate(),
        Err(LoudnessMatchError::InvalidTargetLoudness)
    );

    cfg = LoudnessMatchConfig::default();
    cfg.max_band_gain_db = 30.0;
    assert_eq!(cfg.validate(), Err(LoudnessMatchError::InvalidMaxGainDb));

    cfg = LoudnessMatchConfig::default();
    cfg.smoothing_ms = 0.1;
    assert_eq!(cfg.validate(), Err(LoudnessMatchError::InvalidSmoothingMs));

    cfg = LoudnessMatchConfig::default();
    cfg.ceiling_dbtp = 1.0;
    assert_eq!(cfg.validate(), Err(LoudnessMatchError::InvalidCeilingDb));

    cfg = LoudnessMatchConfig::default();
    cfg.gate_threshold_dbfs = -5.0;
    assert_eq!(
        cfg.validate(),
        Err(LoudnessMatchError::InvalidGateThreshold)
    );

    cfg = LoudnessMatchConfig::default();
    cfg.match_strength = 1.5;
    assert_eq!(
        cfg.validate(),
        Err(LoudnessMatchError::InvalidMatchStrength)
    );

    cfg = LoudnessMatchConfig::default();
    cfg.band_weights = [0.0, 0.0, 0.0, 0.0];
    assert_eq!(cfg.validate(), Err(LoudnessMatchError::InvalidBandWeights));
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        LoudnessMatchError::InvalidSampleRate,
        LoudnessMatchError::InvalidCrossoverFrequencies,
        LoudnessMatchError::InvalidTargetLoudness,
        LoudnessMatchError::InvalidMaxGainDb,
        LoudnessMatchError::InvalidSmoothingMs,
        LoudnessMatchError::InvalidCeilingDb,
        LoudnessMatchError::InvalidGateThreshold,
        LoudnessMatchError::InvalidMatchStrength,
        LoudnessMatchError::InvalidBandWeights,
        LoudnessMatchError::EmptyBuffer,
        LoudnessMatchError::ChannelLengthMismatch,
        LoudnessMatchError::BlockTooLarge,
        LoudnessMatchError::NonFiniteInput,
        LoudnessMatchError::SignalBelowGate,
    ];
    let mut buf = [0u8; 256];
    let mut i = 0usize;
    while i < errors.len() {
        let mut cursor = SliceWriter {
            buf: &mut buf,
            pos: 0,
        };
        let _ = core::fmt::write(&mut cursor, format_args!("{}", errors[i]));
        let text = core::str::from_utf8(&cursor.buf[..cursor.pos]);
        assert!(text.is_ok());
        if let Ok(s) = text {
            assert!(!s.is_empty());
            assert!(s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        }
        i += 1;
    }
}

struct SliceWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl core::fmt::Write for SliceWriter<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let remaining = self.buf.len().saturating_sub(self.pos);
        if bytes.len() > remaining {
            return Err(core::fmt::Error);
        }
        self.buf[self.pos..self.pos + bytes.len()].copy_from_slice(bytes);
        self.pos += bytes.len();
        Ok(())
    }
}

#[test]
fn analyzer_detects_silence_and_valid_signal() {
    let cfg = LoudnessMatchConfig::default();
    let mut analyzer = match LoudnessAnalyzer::new(cfg) {
        Ok(a) => a,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let silence = [0.0_f64; 1024];
    assert!(analyzer.process_stereo(&silence, &silence).is_ok());
    assert_eq!(
        analyzer.finalize(),
        Err(LoudnessMatchError::SignalBelowGate)
    );

    analyzer.reset();
    let mut tone = [0.0_f64; 4096];
    fill_sine(&mut tone, 1000.0, cfg.sample_rate_hz, 0.25);
    assert!(analyzer.process_stereo(&tone, &tone).is_ok());
    let profile = match analyzer.finalize() {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(profile.gated_frames > 0);
    assert!(profile.integrated_lufs > -25.0 && profile.integrated_lufs < -5.0);
    assert!(profile.peak_dbtp > -14.0 && profile.peak_dbtp < -10.0);
}

#[test]
fn multiband_solution_matches_reference_balance() {
    let cfg = LoudnessMatchConfig::default();
    let mut src_buf = [0.0_f64; 8192];
    let mut ref_buf = [0.0_f64; 8192];
    fill_multitone(&mut src_buf, cfg.sample_rate_hz, [0.08, 0.12, 0.04, 0.02]);
    fill_multitone(&mut ref_buf, cfg.sample_rate_hz, [0.15, 0.15, 0.15, 0.15]);

    let mut src_an = match LoudnessAnalyzer::new(cfg) {
        Ok(a) => a,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut ref_an = match LoudnessAnalyzer::new(cfg) {
        Ok(a) => a,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(src_an.process_stereo(&src_buf, &src_buf).is_ok());
    assert!(ref_an.process_stereo(&ref_buf, &ref_buf).is_ok());

    let src_profile = match src_an.finalize() {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let ref_profile = match ref_an.finalize() {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let solution = match compute_match_solution(&src_profile, &ref_profile, &cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(solution.band_gains_db[3] > solution.band_gains_db[1]);
    assert!(abs_f64(solution.estimated_output_lufs - cfg.target_lufs) < 3.0);
    assert!(solution.estimated_peak_dbtp <= cfg.ceiling_dbtp + 1.0e-6);
}

#[test]
fn processor_applies_gain_and_respects_ceiling() {
    let cfg = LoudnessMatchConfig {
        target_lufs: -10.0,
        ceiling_dbtp: -1.0,
        ..LoudnessMatchConfig::default()
    };
    let mut left = [0.0_f64; 1024];
    let mut right = [0.0_f64; 1024];
    fill_sine(&mut left, 1000.0, cfg.sample_rate_hz, 0.35);
    fill_sine(&mut right, 1000.0, cfg.sample_rate_hz, 0.35);

    let mut analyzer = match LoudnessAnalyzer::new(cfg) {
        Ok(a) => a,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(analyzer.process_stereo(&left, &right).is_ok());
    let profile = match analyzer.finalize() {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let solution = match compute_target_lufs_solution(&profile, &cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut matcher = match MasteringLoudnessMatcher::new(cfg) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    matcher.snap_solution(&solution);

    let ceiling_lin = db_to_linear(cfg.ceiling_dbtp);
    let telemetry = match matcher.process_stereo_in_place(&mut left, &mut right) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(telemetry.frames_processed, 1024);

    let mut i = 0usize;
    while i < left.len() {
        assert!(abs_f64(left[i]) <= ceiling_lin + 1.0e-9);
        assert!(abs_f64(right[i]) <= ceiling_lin + 1.0e-9);
        i += 1;
    }
}

#[test]
fn processor_f32_and_error_guards() {
    let cfg = LoudnessMatchConfig::default();
    let mut matcher = match MasteringLoudnessMatcher::new(cfg) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut empty_l = [0.0_f64; 0];
    let mut empty_r = [0.0_f64; 0];
    assert_eq!(
        matcher.process_stereo_in_place(&mut empty_l, &mut empty_r),
        Err(LoudnessMatchError::EmptyBuffer)
    );

    let mut a = [0.1_f64; 16];
    let mut b = [0.1_f64; 8];
    assert_eq!(
        matcher.process_stereo_in_place(&mut a, &mut b),
        Err(LoudnessMatchError::ChannelLengthMismatch)
    );

    let mut big = [0.0_f64; 2049];
    let mut big2 = [0.0_f64; 2049];
    assert_eq!(
        matcher.process_stereo_in_place(&mut big, &mut big2),
        Err(LoudnessMatchError::BlockTooLarge)
    );

    let mut bad = [f64::NAN; 16];
    let mut ok = [0.0_f64; 16];
    assert_eq!(
        matcher.process_stereo_in_place(&mut bad, &mut ok),
        Err(LoudnessMatchError::NonFiniteInput)
    );

    let mut l32 = [0.2_f32; 256];
    let mut r32 = [0.2_f32; 256];
    let tel = matcher.process_stereo_f32_in_place(&mut l32, &mut r32);
    assert!(tel.is_ok());
}

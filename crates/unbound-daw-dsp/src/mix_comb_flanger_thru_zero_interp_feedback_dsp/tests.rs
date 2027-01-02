use super::*;
use core::fmt::Write;

struct StackWriter {
    buf: [u8; 256],
    len: usize,
}

impl StackWriter {
    fn new() -> Self {
        Self {
            buf: [0; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.buf[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for StackWriter {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.buf.len().saturating_sub(self.len);
        let take = if bytes.len() < avail {
            bytes.len()
        } else {
            avail
        };
        self.buf[self.len..self.len + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        Ok(())
    }
}

fn assert_near(actual: f64, expected: f64, tol: f64) {
    assert!(
        abs_f64(actual - expected) <= tol,
        "actual={} expected={} tol={}",
        actual,
        expected,
        tol
    );
}

#[test]
fn test_math_helpers_accuracy() {
    assert_near(sin_approx(0.0), 0.0, 1.0e-12);
    assert_near(sin_approx(HALF_PI), 1.0, 1.0e-8);
    assert_near(sin_approx(PI), 0.0, 1.0e-8);
    assert_near(sin_approx(-HALF_PI), -1.0, 1.0e-8);
    assert_near(tanh_approx(0.0), 0.0, 1.0e-12);
    assert!(tanh_approx(10.0) > 0.9 && tanh_approx(10.0) <= 1.0);
    assert!(tanh_approx(-10.0) < -0.9 && tanh_approx(-10.0) >= -1.0);
    assert_near(exp_approx(0.0), 1.0, 1.0e-12);
    assert_near(exp_approx(-1.0), 0.36787944117, 1.0e-5);
    assert_near(floor_f64(-1.2), -2.0, 1.0e-12);
    assert_near(floor_f64(3.9), 3.0, 1.0e-12);
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let mut cfg = FlangerConfig::default();
    cfg.sample_rate_hz = 1000.0;
    let err = match ThruZeroCombFlanger::new(cfg) {
        Ok(_) => return assert!(false, "expected error"),
        Err(e) => e,
    };
    let mut w = StackWriter::new();
    let _ = write!(&mut w, "{}", err);
    assert!(w.as_str().contains("采样率"));

    let mut cfg2 = FlangerConfig::default();
    cfg2.feedback = 0.99;
    assert_eq!(
        ThruZeroCombFlanger::new(cfg2).err(),
        Some(FlangerError::InvalidFeedback)
    );

    let mut cfg3 = FlangerConfig::default();
    cfg3.damping_hz = 30000.0;
    assert_eq!(
        ThruZeroCombFlanger::new(cfg3).err(),
        Some(FlangerError::InvalidDampingFreq)
    );

    let mut cfg4 = FlangerConfig::default();
    cfg4.sample_rate_hz = 192000.0;
    cfg4.base_delay_ms = 18.0;
    cfg4.depth_ms = 10.0;
    assert_eq!(
        ThruZeroCombFlanger::new(cfg4).err(),
        Some(FlangerError::DelayBufferOverflow)
    );

    let mut cfg5 = FlangerConfig::default();
    cfg5.stereo_phase_deg = 400.0;
    assert_eq!(
        ThruZeroCombFlanger::new(cfg5).err(),
        Some(FlangerError::InvalidStereoPhase)
    );

    let mut cfg6 = FlangerConfig::default();
    cfg6.base_delay_ms = f64::NAN;
    assert_eq!(
        ThruZeroCombFlanger::new(cfg6).err(),
        Some(FlangerError::InvalidBaseDelay)
    );
}

#[test]
fn test_thru_zero_exact_null_cancellation() {
    let cfg = FlangerConfig {
        lfo_waveform: LfoWaveform::Manual,
        manual_offset_norm: 0.0,
        feedback_mode: FeedbackMode::Off,
        wet_mix: 1.0,
        dry_gain: -1.0,
        interp_mode: InterpMode::Hermite4,
        ..FlangerConfig::default()
    };
    let mut flanger = match ThruZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };
    let mut max_err = 0.0;
    for i in 0..512 {
        let s = sin_approx(i as f64 * 0.13);
        let (ol, or) = flanger.process_sample(s, s * 0.5);
        let el = abs_f64(ol);
        let er = abs_f64(or);
        if el > max_err {
            max_err = el;
        }
        if er > max_err {
            max_err = er;
        }
    }
    assert!(max_err < 1.0e-10, "max_err={}", max_err);
}

#[test]
fn test_thru_zero_crossings_counted() {
    let cfg = FlangerConfig {
        lfo_rate_hz: 10.0,
        stereo_phase_deg: 0.0,
        feedback_mode: FeedbackMode::Off,
        ..FlangerConfig::default()
    };
    let mut flanger = match ThruZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };
    for i in 0..9600 {
        let s = if i == 0 { 1.0 } else { 0.0 };
        let _ = flanger.process_sample(s, s);
    }
    let diag = flanger.diagnostics();
    assert!(diag.thru_zero_crossings >= 4);
}

#[test]
fn test_all_interpolation_modes_finite_and_accurate() {
    let modes = [
        InterpMode::Linear,
        InterpMode::Lagrange3,
        InterpMode::Hermite4,
        InterpMode::Allpass1,
    ];
    for mode in modes {
        let cfg = FlangerConfig {
            interp_mode: mode,
            lfo_waveform: LfoWaveform::Manual,
            manual_offset_norm: 0.25,
            feedback_mode: FeedbackMode::Off,
            dry_gain: 0.0,
            wet_mix: 1.0,
            ..FlangerConfig::default()
        };
        let mut flanger = match ThruZeroCombFlanger::new(cfg) {
            Ok(f) => f,
            Err(_) => return assert!(false, "valid config failed"),
        };
        let mut energy = 0.0;
        for i in 0..600 {
            let s = if i == 0 { 1.0 } else { 0.0 };
            let (ol, or) = flanger.process_sample(s, s);
            assert!(ol.is_finite() && or.is_finite());
            energy += ol * ol;
        }
        assert!(energy > 0.2, "energy={}", energy);
    }
}

#[test]
fn test_comb_polarity_and_cross_feedback() {
    let pos_cfg = FlangerConfig {
        lfo_waveform: LfoWaveform::Manual,
        manual_offset_norm: 0.0,
        polarity: CombPolarity::Positive,
        feedback_mode: FeedbackMode::FeedbackWithDamping,
        feedback: 0.7,
        dry_gain: 0.0,
        wet_mix: 1.0,
        base_delay_ms: 1.0,
        depth_ms: 0.0,
        ..FlangerConfig::default()
    };
    let mut neg_cfg = pos_cfg;
    neg_cfg.polarity = CombPolarity::Negative;

    let mut pos = match ThruZeroCombFlanger::new(pos_cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };
    let mut neg = match ThruZeroCombFlanger::new(neg_cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };
    let mut diff_energy = 0.0;
    for i in 0..300 {
        let s = if i == 0 { 1.0 } else { 0.0 };
        let (pl, _) = pos.process_sample(s, 0.0);
        let (nl, _) = neg.process_sample(s, 0.0);
        let d = pl - nl;
        diff_energy += d * d;
    }
    assert!(diff_energy > 0.1);

    let cross_cfg = FlangerConfig {
        feedback_mode: FeedbackMode::CrossCouple,
        feedback: 0.75,
        dry_gain: 0.0,
        wet_mix: 1.0,
        base_delay_ms: 1.0,
        depth_ms: 0.0,
        lfo_waveform: LfoWaveform::Manual,
        manual_offset_norm: 0.0,
        ..FlangerConfig::default()
    };
    let mut cross = match ThruZeroCombFlanger::new(cross_cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };
    let mut right_energy = 0.0;
    for i in 0..400 {
        let left_in = if i == 0 { 1.0 } else { 0.0 };
        let (_, or) = cross.process_sample(left_in, 0.0);
        right_energy += or * or;
    }
    assert!(right_energy > 0.05);
}

#[test]
fn test_high_feedback_stays_bounded() {
    let cfg = FlangerConfig {
        feedback: 0.98,
        drive: 4.0,
        feedback_mode: FeedbackMode::FeedbackWithDamping,
        lfo_rate_hz: 2.0,
        ..FlangerConfig::default()
    };
    let mut flanger = match ThruZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };
    for i in 0..4096 {
        let s = sin_approx(i as f64 * 0.25) * 0.9;
        let (ol, or) = flanger.process_sample(s, -s);
        assert!(ol.is_finite() && or.is_finite());
        assert!(abs_f64(ol) < 10.0 && abs_f64(or) < 10.0);
    }
}

#[test]
fn test_damping_attenuates_high_frequencies() {
    let dark_cfg = FlangerConfig {
        feedback: 0.85,
        damping_hz: 400.0,
        base_delay_ms: 1.0,
        depth_ms: 0.0,
        lfo_waveform: LfoWaveform::Manual,
        manual_offset_norm: 0.0,
        dry_gain: 0.0,
        wet_mix: 1.0,
        ..FlangerConfig::default()
    };
    let mut bright_cfg = dark_cfg;
    bright_cfg.damping_hz = 18000.0;

    let mut dark = match ThruZeroCombFlanger::new(dark_cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };
    let mut bright = match ThruZeroCombFlanger::new(bright_cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };

    let mut dark_e = 0.0;
    let mut bright_e = 0.0;
    for i in 0..600 {
        let s = if i < 64 {
            if i % 2 == 0 { 0.8 } else { -0.8 }
        } else {
            0.0
        };
        let (dl, _) = dark.process_sample(s, s);
        let (bl, _) = bright.process_sample(s, s);
        dark_e += dl * dl;
        bright_e += bl * bl;
    }
    assert!(dark_e < bright_e);
}

#[test]
fn test_block_processing_and_mismatch_error() {
    let cfg = FlangerConfig::default();
    let mut a = match ThruZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };
    let mut b = match ThruZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };

    let mut left_blk = [0.0; 128];
    let mut right_blk = [0.0; 128];
    for i in 0..128 {
        let v = sin_approx(i as f64 * 0.1);
        left_blk[i] = v;
        right_blk[i] = -v;
    }

    assert!(a.process_block(&mut left_blk, &mut right_blk).is_ok());
    for i in 0..128 {
        let v = sin_approx(i as f64 * 0.1);
        let (ol, or) = b.process_sample(v, -v);
        assert_near(left_blk[i], ol, 1.0e-12);
        assert_near(right_blk[i], or, 1.0e-12);
    }

    let mut short = [0.0; 64];
    assert_eq!(
        a.process_block(&mut left_blk, &mut short).err(),
        Some(FlangerError::ChannelLengthMismatch)
    );
}

#[test]
fn test_reset_and_latency_and_nan_sanitization() {
    let cfg = FlangerConfig::default();
    let mut flanger = match ThruZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };
    assert_eq!(flanger.latency_samples(), 192);

    let (ol, or) = flanger.process_sample(f64::NAN, f64::INFINITY);
    assert!(ol.is_finite() && or.is_finite());

    for _ in 0..500 {
        let _ = flanger.process_sample(0.5, -0.5);
    }
    flanger.reset();
    let diag = flanger.diagnostics();
    assert_near(diag.peak_output, 0.0, 1.0e-12);
    assert_eq!(diag.thru_zero_crossings, 0);
    assert_eq!(diag.feedback_clamp_count, 0);
    assert_eq!(flanger.current_lfo_phase().0, 0.0);
}

#[test]
fn test_lfo_waveforms_and_stereo_phase() {
    let forms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::LogSine,
        LfoWaveform::Manual,
    ];
    for wf in forms {
        for i in 0..100 {
            let p = i as f64 / 100.0;
            let v = eval_lfo(wf, p, 0.3);
            assert!(v >= -1.0 && v <= 1.0);
        }
    }

    let cfg = FlangerConfig {
        stereo_phase_deg: 180.0,
        lfo_waveform: LfoWaveform::Sine,
        ..FlangerConfig::default()
    };
    let mut flanger = match ThruZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(_) => return assert!(false, "valid config failed"),
    };
    for _ in 0..200 {
        let _ = flanger.process_sample(0.1, 0.1);
    }
    let (dl, dr) = flanger.current_delay_samples();
    assert_near(dl + dr, 0.0, 1.0e-5);
}

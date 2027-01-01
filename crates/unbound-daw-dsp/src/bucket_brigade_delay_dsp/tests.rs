use super::{BbdConfig, BbdEngine, BbdError};
use core::fmt::{self, Write};

struct StackText {
    buf: [u8; 256],
    len: usize,
}

impl StackText {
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

impl Write for StackText {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.buf.len().saturating_sub(self.len);
        if bytes.len() > avail {
            return Err(fmt::Error);
        }
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }
}

fn energy(buf: &[f32]) -> f32 {
    let mut sum = 0.0;
    for sample in buf {
        sum += sample * sample;
    }
    sum
}

fn make_engine(config: BbdConfig) -> BbdEngine {
    match BbdEngine::new(48000.0, config) {
        Ok(engine) => engine,
        Err(_) => loop {},
    }
}

#[test]
fn validates_config_and_sample_rate() {
    let cfg = BbdConfig::default();
    assert_eq!(
        BbdEngine::new(4000.0, cfg).err(),
        Some(BbdError::InvalidSampleRate)
    );
    assert_eq!(
        BbdEngine::new(f32::NAN, cfg).err(),
        Some(BbdError::InvalidSampleRate)
    );

    let mut bad = cfg;
    bad.stage_count = 32;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidStageCount));

    bad = cfg;
    bad.delay_ms = 0.5;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidDelayMs));

    bad = cfg;
    bad.feedback = 0.99;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidFeedback));

    bad = cfg;
    bad.mix = 1.2;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidMix));

    bad = cfg;
    bad.drive = 0.0;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidDrive));

    bad = cfg;
    bad.compand_amount = -0.1;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidCompandAmount));

    bad = cfg;
    bad.clock_noise = 0.5;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidClockNoise));

    bad = cfg;
    bad.clock_bleed = 0.2;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidClockBleed));

    bad = cfg;
    bad.hf_rolloff_hz = 100.0;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidRolloffHz));

    bad = cfg;
    bad.mod_depth = 1.5;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidModDepth));

    bad = cfg;
    bad.mod_rate_hz = 0.001;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidModRateHz));

    bad = cfg;
    bad.bias = 0.9;
    assert_eq!(bad.validate().err(), Some(BbdError::InvalidBias));
}

#[test]
fn rejects_non_finite_input_and_buffer_mismatch() {
    let mut engine = make_engine(BbdConfig::default());
    assert_eq!(
        engine.process_sample(f32::NAN).err(),
        Some(BbdError::NonFiniteInput)
    );
    assert_eq!(
        engine.process_sample(f32::INFINITY).err(),
        Some(BbdError::NonFiniteInput)
    );
    let inp = [0.1, 0.2, 0.3];
    let mut out = [0.0, 0.0];
    assert_eq!(
        engine.process_block(&inp, &mut out).err(),
        Some(BbdError::BufferLengthMismatch)
    );
}

#[test]
fn error_display_is_chinese() {
    let mut out = StackText::new();
    let res = write!(out, "{}", BbdError::InvalidDelayMs);
    assert!(res.is_ok());
    assert!(out.as_str().contains("延迟时间"));
    assert!(out.as_str().contains("毫秒"));
}

#[test]
fn produces_delayed_echo_with_finite_output() {
    let cfg = BbdConfig {
        stage_count: 512,
        delay_ms: 20.0,
        feedback: 0.45,
        mix: 1.0,
        clock_noise: 0.0,
        clock_bleed: 0.0,
        mod_depth: 0.0,
        ..BbdConfig::default()
    };
    let mut engine = make_engine(cfg);
    let total = 3000usize;
    let mut out = [0.0_f32; 3000];
    for i in 0..total {
        let sample = if i < 12 { 0.8 } else { 0.0 };
        let res = engine.process_sample(sample);
        assert!(res.is_ok());
        if let Ok(v) = res {
            assert!(v.is_finite());
            out[i] = v;
        }
    }
    let tail_energy = energy(&out[400..2200]);
    assert!(tail_energy > 0.001);
    let telemetry = engine.telemetry();
    assert_eq!(telemetry.processed_samples, total as u64);
    assert!(telemetry.peak_bucket_abs > 0.01);
}

#[test]
fn clock_noise_and_bleed_raise_silent_floor() {
    let quiet_cfg = BbdConfig {
        stage_count: 128,
        delay_ms: 8.0,
        mix: 1.0,
        clock_noise: 0.0,
        clock_bleed: 0.0,
        mod_depth: 0.0,
        ..BbdConfig::default()
    };
    let noisy_cfg = BbdConfig {
        stage_count: 128,
        delay_ms: 8.0,
        mix: 1.0,
        clock_noise: 0.04,
        clock_bleed: 0.03,
        mod_depth: 0.0,
        ..BbdConfig::default()
    };
    let mut quiet = make_engine(quiet_cfg);
    let mut noisy = make_engine(noisy_cfg);
    noisy.seed_noise(42);
    let mut quiet_buf = [0.0_f32; 2048];
    let mut noisy_buf = [0.0_f32; 2048];
    let zeros = [0.0_f32; 2048];
    assert!(quiet.process_block(&zeros, &mut quiet_buf).is_ok());
    assert!(noisy.process_block(&zeros, &mut noisy_buf).is_ok());
    assert!(energy(&quiet_buf) < 1.0e-8);
    assert!(energy(&noisy_buf) > 1.0e-4);
}

#[test]
fn companding_saturation_bounds_high_drive_peaks() {
    let cfg = BbdConfig {
        stage_count: 256,
        delay_ms: 8.0,
        feedback: 0.0,
        mix: 1.0,
        drive: 10.0,
        compand_amount: 0.9,
        clock_noise: 0.0,
        clock_bleed: 0.0,
        mod_depth: 0.0,
        ..BbdConfig::default()
    };
    let mut engine = make_engine(cfg);
    for _ in 0..1600 {
        let res = engine.process_sample(1.2);
        assert!(res.is_ok());
        if let Ok(v) = res {
            assert!(v.is_finite());
            assert!(v.abs() <= 1.5);
        }
    }
    assert!(engine.telemetry().peak_bucket_abs <= 1.5);
}

#[test]
fn hf_rolloff_tracks_clock_nyquist_and_resets_cleanly() {
    let mut cfg = BbdConfig {
        stage_count: 512,
        delay_ms: 200.0,
        hf_rolloff_hz: 16000.0,
        ..BbdConfig::default()
    };
    let mut engine = make_engine(cfg);
    let low_clock_cutoff = engine.active_cutoff_hz();
    assert!(low_clock_cutoff < 1000.0);

    cfg.delay_ms = 20.0;
    assert!(engine.set_config(cfg).is_ok());
    let high_clock_cutoff = engine.active_cutoff_hz();
    assert!(high_clock_cutoff > low_clock_cutoff);

    for _ in 0..64 {
        assert!(engine.process_sample(0.4).is_ok());
    }
    engine.reset();
    let t = engine.telemetry();
    assert_eq!(t.processed_samples, 0);
    assert_eq!(t.peak_bucket_abs, 0.0);
    assert_eq!(t.compressor_envelope, 0.0);
    assert_eq!(t.expander_envelope, 0.0);
}

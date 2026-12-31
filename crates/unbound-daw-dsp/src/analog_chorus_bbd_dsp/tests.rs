use super::{
    AnalogChorusBbdProcessor, BbdChorusConfig, BbdChorusError, BbdChorusMode, cos_unit_f32,
    exp_neg_f32, sin_unit_f32, sqrt_f32, tanh_fast_f32,
};

#[test]
fn presets_validate_successfully() {
    let presets = [
        BbdChorusConfig::mode_i(44_100.0),
        BbdChorusConfig::mode_ii(48_000.0),
        BbdChorusConfig::dimension(96_000.0),
        BbdChorusConfig::vibrato(48_000.0),
    ];
    for cfg in presets {
        assert_eq!(cfg.validate(), Ok(()));
    }
}

#[test]
fn invalid_configs_return_chinese_errors() {
    let mut cfg = BbdChorusConfig::mode_i(48_000.0);
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidSampleRate));

    let mut cfg = BbdChorusConfig::mode_i(48_000.0);
    cfg.rate_hz = 0.0;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidRateHz));

    let mut cfg = BbdChorusConfig::mode_i(48_000.0);
    cfg.depth = 1.5;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidDepth));

    let mut cfg = BbdChorusConfig::mode_i(48_000.0);
    cfg.base_delay_ms = 40.0;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidDelayMs));

    let mut cfg = BbdChorusConfig::mode_i(48_000.0);
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidFeedback));

    let mut cfg = BbdChorusConfig::mode_i(48_000.0);
    cfg.bbd_stages = 300;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidBbdStages));

    let mut cfg = BbdChorusConfig::mode_i(48_000.0);
    cfg.clock_noise_amount = 0.05;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidClockNoise));
}

#[test]
fn error_display_messages_are_non_empty_utf8() {
    let errs = [
        BbdChorusError::InvalidSampleRate,
        BbdChorusError::InvalidRateHz,
        BbdChorusError::InvalidDepth,
        BbdChorusError::InvalidDelayMs,
        BbdChorusError::InvalidFeedback,
        BbdChorusError::InvalidStereoPhase,
        BbdChorusError::InvalidMix,
        BbdChorusError::InvalidDrive,
        BbdChorusError::InvalidToneHz,
        BbdChorusError::InvalidPreEmphasis,
        BbdChorusError::InvalidBbdStages,
        BbdChorusError::InvalidClockNoise,
        BbdChorusError::MismatchedChannelLengths,
        BbdChorusError::OddInterleavedLength,
        BbdChorusError::EmptyBuffer,
    ];
    for err in errs {
        let mut buf = [0_u8; 160];
        let mut writer = FixedWriter {
            buf: &mut buf,
            pos: 0,
        };
        let res = core::fmt::write(&mut writer, format_args!("{err}"));
        assert!(res.is_ok());
        assert!(writer.pos > 0);
        let text = core::str::from_utf8(&writer.buf[..writer.pos]);
        assert!(text.is_ok());
        if let Ok(s) = text {
            assert!(s.chars().any(|c| c as u32 > 127));
        }
    }
}

struct FixedWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl core::fmt::Write for FixedWriter<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.buf.len().saturating_sub(self.pos);
        if bytes.len() > avail {
            return Err(core::fmt::Error);
        }
        self.buf[self.pos..self.pos + bytes.len()].copy_from_slice(bytes);
        self.pos += bytes.len();
        Ok(())
    }
}

#[test]
fn bypass_passes_audio_through() {
    let mut cfg = BbdChorusConfig::mode_i(48_000.0);
    cfg.bypass = true;
    let mut proc = match AnalogChorusBbdProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let (l, r) = proc.process_sample(0.25, -0.5);
    assert!((l - 0.25).abs() < 1.0e-6);
    assert!((r + 0.5).abs() < 1.0e-6);
    assert_eq!(proc.telemetry().processed_frames, 1);
}

#[test]
fn stereo_processing_produces_modulated_width() {
    let cfg = BbdChorusConfig::mode_ii(48_000.0);
    let mut proc = AnalogChorusBbdProcessor::default_48k();
    assert_eq!(proc.set_config(cfg), Ok(()));

    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    for i in 0..left.len() {
        let s = sin_unit_f32((i as f32) * 440.0 / 48_000.0) * 0.4;
        left[i] = s;
        right[i] = s;
    }

    let telemetry = proc.process_stereo_in_place(&mut left, &mut right);
    assert!(telemetry.is_ok());
    if let Ok(t) = telemetry {
        assert!(t.peak_out > 0.05);
        assert!(t.wet_rms > 0.01);
        assert!(t.clock_hz_left > 1_000.0);
        assert_eq!(t.processed_frames, 512);
    }

    let mut diff_energy = 0.0_f32;
    for i in 256..512 {
        let d = left[i] - right[i];
        diff_energy += d * d;
    }
    assert!(diff_energy > 1.0e-3);
}

#[test]
fn interleaved_processing_and_error_guards() {
    let mut proc = AnalogChorusBbdProcessor::default_48k();
    let mut empty = [0.0_f32; 0];
    assert_eq!(
        proc.process_interleaved_in_place(&mut empty),
        Err(BbdChorusError::EmptyBuffer)
    );

    let mut odd = [0.1_f32; 3];
    assert_eq!(
        proc.process_interleaved_in_place(&mut odd),
        Err(BbdChorusError::OddInterleavedLength)
    );

    let mut left = [0.1_f32; 4];
    let mut right = [0.1_f32; 2];
    assert_eq!(
        proc.process_stereo_in_place(&mut left, &mut right),
        Err(BbdChorusError::MismatchedChannelLengths)
    );

    let mut buf = [0.0_f32; 256];
    for i in 0..128 {
        let s = sin_unit_f32((i as f32) * 220.0 / 48_000.0) * 0.3;
        buf[i * 2] = s;
        buf[i * 2 + 1] = s;
    }
    let res = proc.process_interleaved_in_place(&mut buf);
    assert!(res.is_ok());
}

#[test]
fn nan_and_inf_are_sanitized() {
    let mut proc = AnalogChorusBbdProcessor::default_48k();
    let (l, r) = proc.process_sample(f32::NAN, f32::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());
    assert!(proc.telemetry().nan_sanitized_count >= 2);
}

#[test]
fn reset_restores_determinism() {
    let mut proc = AnalogChorusBbdProcessor::default_48k();
    let mut a_l = [0.0_f32; 128];
    let mut a_r = [0.0_f32; 128];
    let mut b_l = [0.0_f32; 128];
    let mut b_r = [0.0_f32; 128];
    for i in 0..128 {
        let s = if i == 0 { 0.8 } else { 0.0 };
        a_l[i] = s;
        a_r[i] = s;
        b_l[i] = s;
        b_r[i] = s;
    }
    assert!(proc.process_stereo_in_place(&mut a_l, &mut a_r).is_ok());
    proc.reset();
    assert!(proc.process_stereo_in_place(&mut b_l, &mut b_r).is_ok());
    for i in 0..128 {
        assert_eq!(a_l[i], b_l[i]);
        assert_eq!(a_r[i], b_r[i]);
    }
}

#[test]
fn core_math_helpers_are_accurate() {
    assert!(sin_unit_f32(0.0).abs() < 1.0e-6);
    assert!((sin_unit_f32(0.25) - 1.0).abs() < 1.0e-3);
    assert!((cos_unit_f32(0.0) - 1.0).abs() < 1.0e-3);
    assert!((tanh_fast_f32(0.0)).abs() < 1.0e-6);
    assert!((tanh_fast_f32(10.0) - 1.0).abs() < 1.0e-6);
    assert!((exp_neg_f32(0.0) - 1.0).abs() < 1.0e-6);
    assert!(exp_neg_f32(1.0) > 0.35 && exp_neg_f32(1.0) < 0.39);
    assert!((sqrt_f32(9.0) - 3.0).abs() < 1.0e-4);
}

#[test]
fn dimension_and_vibrato_modes_operate_cleanly() {
    let mut proc = AnalogChorusBbdProcessor::default_48k();
    assert_eq!(
        proc.set_config(BbdChorusConfig::dimension(48_000.0)),
        Ok(())
    );
    assert_eq!(proc.config().mode, BbdChorusMode::Dimension);
    assert!(proc.estimate_latency_frames() > 100);
    let (l, r) = proc.process_sample(0.3, -0.3);
    assert!(l.is_finite() && r.is_finite());

    assert_eq!(proc.set_config(BbdChorusConfig::vibrato(48_000.0)), Ok(()));
    assert_eq!(proc.config().mode, BbdChorusMode::Vibrato);
    let (vl, vr) = proc.process_sample(0.3, 0.3);
    assert!(vl.is_finite() && vr.is_finite());
}

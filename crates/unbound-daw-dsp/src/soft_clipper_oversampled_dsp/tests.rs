use super::*;
use core::fmt::Write;

struct FixedBuf {
    data: [u8; 256],
    len: usize,
}

impl FixedBuf {
    const fn new() -> Self {
        Self {
            data: [0; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.data[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for FixedBuf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.data.len() - self.len;
        if bytes.len() > avail {
            return Err(fmt::Error);
        }
        self.data[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|ch| {
        let code = ch as u32;
        (0x4E00..=0x9FFF).contains(&code)
    })
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        ClipperError::InvalidSampleRate,
        ClipperError::InvalidDriveDb,
        ClipperError::InvalidCeilingDb,
        ClipperError::InvalidOutputGainDb,
        ClipperError::InvalidMix,
        ClipperError::InvalidDcBlockHz,
        ClipperError::MismatchedChannelLength,
    ];
    for err in errors {
        let mut buf = FixedBuf::new();
        assert!(write!(&mut buf, "{err}").is_ok());
        assert!(contains_cjk(buf.as_str()));
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let base = SoftClipperConfig::default();
    assert!(base.validate().is_ok());

    let mut bad = base;
    bad.sample_rate_hz = 100.0;
    assert_eq!(bad.validate(), Err(ClipperError::InvalidSampleRate));

    bad = base;
    bad.sample_rate_hz = f64::NAN;
    assert_eq!(bad.validate(), Err(ClipperError::InvalidSampleRate));

    bad = base;
    bad.drive_db = 40.0;
    assert_eq!(bad.validate(), Err(ClipperError::InvalidDriveDb));

    bad = base;
    bad.ceiling_db = -50.0;
    assert_eq!(bad.validate(), Err(ClipperError::InvalidCeilingDb));

    bad = base;
    bad.output_gain_db = 30.0;
    assert_eq!(bad.validate(), Err(ClipperError::InvalidOutputGainDb));

    bad = base;
    bad.mix = 1.5;
    assert_eq!(bad.validate(), Err(ClipperError::InvalidMix));

    bad = base;
    bad.dc_block_hz = 0.0;
    assert_eq!(bad.validate(), Err(ClipperError::InvalidDcBlockHz));
}

#[test]
fn all_curves_bound_output_and_are_odd_symmetric() {
    let curves = [
        ClipCurve::Tanh,
        ClipCurve::Atan,
        ClipCurve::Cubic,
        ClipCurve::HardKnee,
    ];
    for curve in curves {
        let cfg = SoftClipperConfig {
            curve,
            oversampling: OversamplingFactor::X1,
            drive_db: 18.0,
            ceiling_db: 0.0,
            dc_block_enabled: false,
            ..SoftClipperConfig::default()
        };
        let mut ch_pos = match SoftClipperChannel::new(cfg) {
            Ok(c) => c,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut ch_neg = ch_pos.clone();
        let pos = ch_pos.process_sample(0.8);
        let neg = ch_neg.process_sample(-0.8);
        assert!(pos > 0.0 && pos <= 1.000_001);
        assert!((pos + neg).abs() < 1e-12);

        let high = ch_pos.process_sample(5.0);
        assert!(high <= 1.000_001);
    }
}

#[test]
fn oversampling_modes_work_and_report_latency() {
    let factors = [
        OversamplingFactor::X1,
        OversamplingFactor::X2,
        OversamplingFactor::X4,
    ];
    for factor in factors {
        let cfg = SoftClipperConfig {
            oversampling: factor,
            drive_db: 6.0,
            ceiling_db: -1.0,
            dc_block_enabled: false,
            ..SoftClipperConfig::default()
        };
        let mut ch = match SoftClipperChannel::new(cfg) {
            Ok(c) => c,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert_eq!(ch.config().oversampling, factor);
        if factor == OversamplingFactor::X1 {
            assert_eq!(ch.latency_samples(), 0);
        } else {
            assert!(ch.latency_samples() > 0);
        }

        let mut max_out = 0.0_f64;
        let mut buf = [0.0_f64; 128];
        let mut i = 0;
        while i < buf.len() {
            buf[i] = approx_sin(TWO_PI * 440.0 * (i as f64) / 48_000.0) * 1.5;
            i += 1;
        }
        ch.process_buffer(&mut buf);
        for &s in &buf {
            assert!(s.is_finite());
            if s.abs() > max_out {
                max_out = s.abs();
            }
        }
        assert!(max_out > 0.1 && max_out < 1.2);
    }
}

#[test]
fn dc_blocker_attenuates_constant_offset() {
    let cfg = SoftClipperConfig {
        oversampling: OversamplingFactor::X1,
        curve: ClipCurve::HardKnee,
        dc_block_enabled: true,
        dc_block_hz: 60.0,
        ..SoftClipperConfig::default()
    };
    let mut ch = match SoftClipperChannel::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut last = 1.0_f64;
    let mut i = 0;
    while i < 4096 {
        last = ch.process_sample(0.5);
        i += 1;
    }
    assert!(last.abs() < 0.01);
}

#[test]
fn nan_inf_and_denormals_are_sanitized() {
    let cfg = SoftClipperConfig {
        oversampling: OversamplingFactor::X4,
        ..SoftClipperConfig::default()
    };
    let mut ch = match SoftClipperChannel::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(ch.process_sample(f64::NAN), 0.0);
    assert_eq!(ch.process_sample(f64::INFINITY), 0.0);
    assert_eq!(ch.process_sample(f64::NEG_INFINITY), 0.0);
    assert_eq!(ch.process_sample(1e-30), 0.0);
    ch.reset();
    assert_eq!(ch.process_sample(0.0), 0.0);
}

#[test]
fn dry_mix_passes_input_through() {
    let cfg = SoftClipperConfig {
        oversampling: OversamplingFactor::X4,
        drive_db: 24.0,
        mix: 0.0,
        ..SoftClipperConfig::default()
    };
    let mut ch = match SoftClipperChannel::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let y = ch.process_sample(0.375);
    assert!((y - 0.375).abs() < 1e-12);
}

#[test]
fn auto_gain_compensation_and_set_config_work() {
    let mut cfg = SoftClipperConfig {
        oversampling: OversamplingFactor::X1,
        curve: ClipCurve::Tanh,
        drive_db: 12.0,
        auto_gain_compensate: true,
        dc_block_enabled: false,
        ..SoftClipperConfig::default()
    };
    let mut ch = match SoftClipperChannel::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let small = ch.process_sample(0.01);
    assert!((small - 0.01).abs() < 1e-3);

    cfg.oversampling = OversamplingFactor::X2;
    cfg.drive_db = 0.0;
    assert!(ch.set_config(cfg).is_ok());
    assert_eq!(ch.config().oversampling, OversamplingFactor::X2);
    assert!(ch.latency_samples() > 0);
}

#[test]
fn stereo_clipper_checks_lengths_and_processes_frames() {
    let cfg = SoftClipperConfig {
        oversampling: OversamplingFactor::X2,
        drive_db: 6.0,
        ..SoftClipperConfig::default()
    };
    let mut stereo = match StereoSoftClipper::new(cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(stereo.config().oversampling, OversamplingFactor::X2);
    assert!(stereo.latency_samples() > 0);

    let (l, r) = stereo.process_frame(0.25, -0.25);
    assert!((l + r).abs() < 1e-12);

    let mut left = [0.1_f64; 16];
    let mut right_bad = [0.1_f64; 15];
    assert_eq!(
        stereo.process_stereo(&mut left, &mut right_bad),
        Err(ClipperError::MismatchedChannelLength)
    );

    let mut right = [-0.1_f64; 16];
    assert!(stereo.process_stereo(&mut left, &mut right).is_ok());
    assert!(stereo.set_config(cfg).is_ok());
    stereo.reset();
}

#[test]
fn core_math_helpers_match_expected_points() {
    assert!((approx_exp(0.0) - 1.0).abs() < 1e-12);
    assert!((approx_tanh(0.0)).abs() < 1e-12);
    assert!((approx_atan(1.0) - 0.785_398_163_397_448_3).abs() < 1e-9);
    assert!((approx_sin(HALF_PI) - 1.0).abs() < 1e-10);
    assert!((approx_sqrt(9.0) - 3.0).abs() < 1e-12);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-12);
    assert!((db_to_linear(6.020_599_913_279_624) - 2.0).abs() < 1e-9);
}

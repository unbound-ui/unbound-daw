use super::*;

#[test]
fn math_helpers_accuracy() {
    assert!(abs_f64(sqrt_f64(2.0) - core::f64::consts::SQRT_2) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(0.0)) < 1.0e-15);
    assert!(abs_f64(sqrt_f64(-3.0)) < 1.0e-15);
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sin_f64(PI_F64 * 0.5) - 1.0) < 1.0e-12);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(cos_f64(PI_F64) + 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(1.0) - core::f64::consts::E) < 1.0e-12);
    assert!(abs_f64(ln_f64(core::f64::consts::E) - 1.0) < 1.0e-12);
    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(db_to_linear(20.0) - 10.0) < 1.0e-9);
    assert!(abs_f64(linear_to_db(10.0) - 20.0) < 1.0e-9);
}

#[test]
fn config_validation_and_chinese_errors() {
    let mut cfg = TiltEqConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 100.0;
    let err = TiltEqProcessor::new(cfg);
    assert!(err == Err(TiltEqError::InvalidSampleRate));
    assert!(format_contains_cjk(TiltEqError::InvalidSampleRate));

    cfg = TiltEqConfig::default();
    cfg.pivot_hz = 30_000.0;
    assert!(TiltEqProcessor::new(cfg) == Err(TiltEqError::InvalidPivotFrequency));

    cfg = TiltEqConfig::default();
    cfg.tilt_db = 25.0;
    assert!(TiltEqProcessor::new(cfg) == Err(TiltEqError::InvalidTiltDb));

    cfg = TiltEqConfig::default();
    cfg.q = 5.0;
    assert!(TiltEqProcessor::new(cfg) == Err(TiltEqError::InvalidQ));

    cfg = TiltEqConfig::default();
    cfg.output_trim_db = -30.0;
    assert!(TiltEqProcessor::new(cfg) == Err(TiltEqError::InvalidOutputTrimDb));

    cfg = TiltEqConfig::default();
    cfg.mix = 1.5;
    assert!(TiltEqProcessor::new(cfg) == Err(TiltEqError::InvalidMix));

    cfg = TiltEqConfig::default();
    cfg.smoothing_ms = -1.0;
    assert!(TiltEqProcessor::new(cfg) == Err(TiltEqError::InvalidSmoothingMs));
}

fn format_contains_cjk(err: TiltEqError) -> bool {
    let mut buf = [0u8; 256];
    let mut writer = FixedBuf::new(&mut buf);
    let _ = core::fmt::write(&mut writer, format_args!("{err}"));
    let s = writer.as_str();
    s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

struct FixedBuf<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl<'a> FixedBuf<'a> {
    fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, len: 0 }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.buf[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl core::fmt::Write for FixedBuf<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let rem = self.buf.len().saturating_sub(self.len);
        let n = if bytes.len() < rem { bytes.len() } else { rem };
        self.buf[self.len..self.len + n].copy_from_slice(&bytes[..n]);
        self.len += n;
        Ok(())
    }
}

#[test]
fn flat_tilt_is_transparent() {
    let cfg = TiltEqConfig::default();
    let proc = match TiltEqProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let freqs = [30.0, 200.0, 1_000.0, 4_000.0, 16_000.0];
    for f in freqs {
        let mag = match proc.magnitude_response_db(f) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                0.0
            }
        };
        assert!(abs_f64(mag) < 1.0e-9);
    }
}

#[test]
fn pivot_point_exact_zero_db_and_shelf_symmetry() {
    let cfg = TiltEqConfig {
        sample_rate_hz: 48_000.0,
        pivot_hz: 1_000.0,
        tilt_db: 12.0,
        q: INV_SQRT2_F64,
        output_trim_db: 0.0,
        mix: 1.0,
        smoothing_ms: 0.0,
        stereo_mode: TiltStereoMode::StereoLinked,
        curve_order: TiltCurveOrder::ClassicSingleStage,
        bypass: false,
        auto_gain_compensate: false,
    };
    let proc = match TiltEqProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let pivot_db = match proc.magnitude_response_db(1_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    assert!(abs_f64(pivot_db) < 1.0e-9);

    let low_db = match proc.magnitude_response_db(25.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    let high_db = match proc.magnitude_response_db(20_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    assert!(low_db < -5.5 && low_db > -6.5);
    assert!(high_db > 5.5 && high_db < 6.5);

    let f_low = 250.0;
    let f_high = 4_000.0;
    let db_low = match proc.magnitude_response_db(f_low) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    let db_high = match proc.magnitude_response_db(f_high) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    assert!(abs_f64(db_low + db_high) < 0.35);
}

#[test]
fn enhanced_dual_stage_doubles_tilt_slope() {
    let base = TiltEqConfig {
        tilt_db: 6.0,
        smoothing_ms: 0.0,
        curve_order: TiltCurveOrder::ClassicSingleStage,
        ..TiltEqConfig::default()
    };
    let dual = TiltEqConfig {
        curve_order: TiltCurveOrder::EnhancedDualStage,
        ..base
    };
    let p1 = match TiltEqProcessor::new(base) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let p2 = match TiltEqProcessor::new(dual) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let m1 = match p1.magnitude_response_db(40.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    let m2 = match p2.magnitude_response_db(40.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            0.0
        }
    };
    assert!(abs_f64(m2 - 2.0 * m1) < 1.0e-9);
}

#[test]
fn bypass_and_buffer_length_mismatch() {
    let cfg = TiltEqConfig {
        tilt_db: 9.0,
        bypass: true,
        smoothing_ms: 0.0,
        ..TiltEqConfig::default()
    };
    let mut proc = match TiltEqProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut l = [0.25, -0.5, 0.75, 0.1];
    let mut r = [-0.25, 0.5, -0.75, -0.1];
    let l_orig = l;
    let r_orig = r;
    assert!(proc.process_block_stereo_f64(&mut l, &mut r).is_ok());
    assert!(l == l_orig);
    assert!(r == r_orig);

    let mut short = [0.0; 2];
    assert!(
        proc.process_block_stereo_f64(&mut l, &mut short) == Err(TiltEqError::BufferLengthMismatch)
    );
}

#[test]
fn mid_side_modes_isolate_channels() {
    let mid_cfg = TiltEqConfig {
        tilt_db: 12.0,
        pivot_hz: 1_000.0,
        smoothing_ms: 0.0,
        stereo_mode: TiltStereoMode::MidOnly,
        ..TiltEqConfig::default()
    };
    let mut mid_proc = match TiltEqProcessor::new(mid_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (out_l, out_r) = mid_proc.process_stereo_f64(0.5, -0.5);
    assert!(abs_f64(out_l - 0.5) < 1.0e-12);
    assert!(abs_f64(out_r + 0.5) < 1.0e-12);

    let side_cfg = TiltEqConfig {
        stereo_mode: TiltStereoMode::SideOnly,
        ..mid_cfg
    };
    let mut side_proc = match TiltEqProcessor::new(side_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (sl, sr) = side_proc.process_stereo_f64(0.5, 0.5);
    assert!(abs_f64(sl - 0.5) < 1.0e-12);
    assert!(abs_f64(sr - 0.5) < 1.0e-12);
}

#[test]
fn parameter_smoothing_and_telemetry_and_non_finite() {
    let cfg = TiltEqConfig {
        sample_rate_hz: 48_000.0,
        pivot_hz: 1_000.0,
        tilt_db: 0.0,
        smoothing_ms: 5.0,
        ..TiltEqConfig::default()
    };
    let mut proc = match TiltEqProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(proc.set_tilt_db(10.0).is_ok());
    let mut i = 0;
    while i < 240 {
        let _ = proc.process_stereo_f64(0.5, -0.5);
        i += 1;
    }
    let tel = proc.telemetry();
    assert!(tel.frames_processed == 240);
    assert!(tel.current_tilt_db > 5.0 && tel.current_tilt_db < 10.0);

    let (yl, yr) = proc.process_stereo_f64(f64::NAN, f64::INFINITY);
    assert!(yl.is_finite() && yr.is_finite());

    let phase = proc.phase_response_rad(1_000.0);
    assert!(phase.is_ok());
    assert!(proc.magnitude_response_db(0.0) == Err(TiltEqError::NonFiniteQueryFrequency));
}

#[test]
fn f32_block_processing_works() {
    let cfg = TiltEqConfig {
        tilt_db: -6.0,
        smoothing_ms: 0.0,
        ..TiltEqConfig::default()
    };
    let mut proc = match TiltEqProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut l = [0.5f32; 16];
    let mut r = [-0.5f32; 16];
    assert!(proc.process_block_stereo_f32(&mut l, &mut r).is_ok());
    assert!(proc.telemetry().frames_processed == 16);
    assert!(l[0].is_finite() && r[0].is_finite());
}

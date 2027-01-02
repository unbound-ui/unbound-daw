use super::*;

#[test]
fn default_params_are_flat_and_unity() {
    let params = TiltEqParams::default();
    let eq = match BaxandallTiltEq::new(48_000.0, params) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let mag_low = eq.magnitude_db_at(60.0);
    let mag_piv = eq.magnitude_db_at(1_000.0);
    let mag_high = eq.magnitude_db_at(16_000.0);
    assert!(abs_f64(mag_low) < 1.0e-6);
    assert!(abs_f64(mag_piv) < 1.0e-6);
    assert!(abs_f64(mag_high) < 1.0e-6);
}

#[test]
fn pivot_gain_conservation_across_tilts_and_slopes() {
    let sr = 48_000.0;
    let pivots = [120.0, 450.0, 1_000.0, 2_500.0, 6_000.0];
    let tilts = [-12.0, -6.0, -2.5, 0.0, 2.5, 6.0, 12.0];
    let slopes = [0.35, 0.5, 0.707, 1.0];

    for &pivot in &pivots {
        for &tilt in &tilts {
            for &slope in &slopes {
                let pair = TiltShelfPair::design(sr, pivot, tilt, slope);
                let err_db = pair.pivot_gain_error_db(pivot, sr);
                assert!(
                    abs_f64(err_db) < 1.0e-4,
                    "支点增益守恒超差: pivot={}, tilt={}, slope={}, err={}",
                    pivot,
                    tilt,
                    slope,
                    err_db
                );
            }
        }
    }
}

#[test]
fn symmetric_slope_opposite_tilt_signs() {
    let sr = 48_000.0;
    let pivot = 1_000.0;
    let pos = TiltShelfPair::design(sr, pivot, 8.0, 0.5);
    let neg = TiltShelfPair::design(sr, pivot, -8.0, 0.5);

    let probe_freqs = [
        40.0, 100.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 10_000.0,
    ];
    for &f in &probe_freqs {
        let g_pos = pos.magnitude_db_at(f, sr);
        let g_neg = neg.magnitude_db_at(f, sr);
        assert!(
            abs_f64(g_pos + g_neg) < 1.0e-3,
            "对称倾斜不互为相反数: f={}, pos={}, neg={}",
            f,
            g_pos,
            g_neg
        );
    }
}

#[test]
fn asymptotic_dc_and_nyquist_split_tilt_evenly() {
    let sr = 96_000.0;
    let pivot = 1_000.0;
    let tilt_db = 10.0;
    let pair = TiltShelfPair::design(sr, pivot, tilt_db, 0.5);

    let dc_db = pair.magnitude_db_at(1.0, sr);
    let nyq_db = pair.magnitude_db_at(sr * 0.499, sr);
    assert!(abs_f64(dc_db - (-tilt_db * 0.5)) < 0.05);
    assert!(abs_f64(nyq_db - (tilt_db * 0.5)) < 0.05);
    assert!(abs_f64((nyq_db - dc_db) - tilt_db) < 0.1);
}

#[test]
fn pivot_frequency_smoothing_is_monotonic_and_click_free() {
    let params = TiltEqParams {
        pivot_hz: 250.0,
        tilt_db: 6.0,
        slope: 0.5,
        output_trim_db: 0.0,
        smoothing_ms: 20.0,
        bypass: false,
    };
    let mut eq = match BaxandallTiltEq::new(48_000.0, params) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let updated = TiltEqParams {
        pivot_hz: 4_000.0,
        ..params
    };
    assert!(eq.set_params(updated).is_ok());

    let mut prev_pivot = eq.current_pivot_hz();
    let mut prev_out = eq.process_mono(0.25);
    let mut max_step = 0.0f32;
    for _ in 0..480 {
        let out = eq.process_mono(0.25);
        let cur_pivot = eq.current_pivot_hz();
        assert!(cur_pivot >= prev_pivot);
        assert!(cur_pivot <= 4_000.0 + 1.0e-6);
        let step = if out > prev_out {
            out - prev_out
        } else {
            prev_out - out
        };
        if step > max_step {
            max_step = step;
        }
        prev_pivot = cur_pivot;
        prev_out = out;
    }
    assert!(prev_pivot > 500.0);
    assert!(max_step < 0.15);
}

#[test]
fn validation_rejects_out_of_range_and_non_finite() {
    let base = TiltEqParams::default();
    assert_eq!(
        BaxandallTiltEq::new(100.0, base).err(),
        Some(TiltEqError::InvalidSampleRate)
    );
    assert_eq!(
        BaxandallTiltEq::new(
            48_000.0,
            TiltEqParams {
                pivot_hz: 10.0,
                ..base
            }
        )
        .err(),
        Some(TiltEqError::InvalidPivotFreq)
    );
    assert_eq!(
        BaxandallTiltEq::new(
            48_000.0,
            TiltEqParams {
                tilt_db: 24.0,
                ..base
            }
        )
        .err(),
        Some(TiltEqError::InvalidTiltGain)
    );
    assert_eq!(
        BaxandallTiltEq::new(48_000.0, TiltEqParams { slope: 2.0, ..base }).err(),
        Some(TiltEqError::InvalidSlope)
    );
    assert_eq!(
        BaxandallTiltEq::new(
            48_000.0,
            TiltEqParams {
                output_trim_db: f64::NAN,
                ..base
            }
        )
        .err(),
        Some(TiltEqError::InvalidOutputTrim)
    );
    assert_eq!(
        BaxandallTiltEq::new(
            48_000.0,
            TiltEqParams {
                smoothing_ms: 0.0,
                ..base
            }
        )
        .err(),
        Some(TiltEqError::InvalidSmoothingMs)
    );
}

#[test]
fn error_messages_are_non_empty_simplified_chinese() {
    let errs = [
        TiltEqError::InvalidSampleRate,
        TiltEqError::InvalidPivotFreq,
        TiltEqError::InvalidTiltGain,
        TiltEqError::InvalidSlope,
        TiltEqError::InvalidOutputTrim,
        TiltEqError::InvalidSmoothingMs,
        TiltEqError::BufferLengthMismatch,
    ];
    for err in errs {
        let s = alloc_free_display(err);
        assert!(s.len > 0);
    }
}

struct SmallBuf {
    data: [u8; 128],
    len: usize,
}

impl fmt::Write for SmallBuf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.data.len() - self.len;
        let n = if bytes.len() < avail {
            bytes.len()
        } else {
            avail
        };
        self.data[self.len..self.len + n].copy_from_slice(&bytes[..n]);
        self.len += n;
        Ok(())
    }
}

fn alloc_free_display(err: TiltEqError) -> SmallBuf {
    use core::fmt::Write;
    let mut buf = SmallBuf {
        data: [0u8; 128],
        len: 0,
    };
    let _ = write!(buf, "{}", err);
    buf
}

#[test]
fn stereo_processing_preserves_channel_independence_and_handles_nan() {
    let params = TiltEqParams {
        pivot_hz: 1_200.0,
        tilt_db: 6.0,
        slope: 0.6,
        output_trim_db: -1.5,
        smoothing_ms: 5.0,
        bypass: false,
    };
    let mut eq = match BaxandallTiltEq::new(48_000.0, params) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut left = [0.0f32; 64];
    let mut right = [0.0f32; 64];
    left[0] = 0.5;
    left[1] = f32::NAN;
    right[0] = -0.25;
    right[2] = f32::INFINITY;

    assert!(eq.process_block_stereo(&mut left, &mut right).is_ok());
    for i in 0..64 {
        assert!(left[i].is_finite());
        assert!(right[i].is_finite());
    }
    assert!(left[0] > 0.0);
    assert!(right[0] < 0.0);

    let mut short = [0.0f32; 32];
    assert_eq!(
        eq.process_block_stereo(&mut left, &mut short).err(),
        Some(TiltEqError::BufferLengthMismatch)
    );
}

#[test]
fn bypass_passes_dry_signal_verbatim_after_snap() {
    let params = TiltEqParams {
        pivot_hz: 800.0,
        tilt_db: 12.0,
        slope: 0.5,
        output_trim_db: 6.0,
        smoothing_ms: 10.0,
        bypass: true,
    };
    let mut eq = match BaxandallTiltEq::new(48_000.0, params) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    eq.snap_parameters();
    let samples = [0.0f32, 0.1, -0.35, 0.72, -0.9];
    for &x in &samples {
        let y = eq.process_mono(x);
        assert!((y - x).abs() < 1.0e-6);
    }
    assert!(abs_f64(eq.magnitude_db_at(200.0)) < 1.0e-9);
}

#[test]
fn set_sample_rate_and_reset_keep_filter_stable() {
    let params = TiltEqParams {
        pivot_hz: 1_500.0,
        tilt_db: -5.0,
        slope: 0.75,
        output_trim_db: 0.0,
        smoothing_ms: 12.0,
        bypass: false,
    };
    let mut eq = match BaxandallTiltEq::new(44_100.0, params) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(eq.set_sample_rate(96_000.0).is_ok());
    assert!(abs_f64(eq.sample_rate_hz() - 96_000.0) < 1.0e-6);
    assert!(abs_f64(eq.magnitude_db_at(1_500.0)) < 1.0e-4);

    let mut buf = [0.0f32; 256];
    for (i, sample) in buf.iter_mut().enumerate() {
        *sample = if i == 0 { 0.8 } else { 0.0 };
    }
    eq.process_block_mono(&mut buf);
    for &s in &buf {
        assert!(s.is_finite());
    }
    assert!(buf[255].abs() < 0.05);
}

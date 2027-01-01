use super::*;

#[test]
fn zero_tilt_is_transparent_passthrough() {
    let config = TiltEqConfig {
        sample_rate_hz: 48_000.0,
        pivot_hz: 1_000.0,
        tilt_db: 0.0,
        shelf_q: BUTTERWORTH_Q,
        low_cut_enabled: false,
        low_cut_hz: 25.0,
        high_cut_enabled: false,
        high_cut_hz: 20_000.0,
        output_trim_db: 0.0,
        mix: 1.0,
        smoothing_ms: 0.0,
    };
    let mut eq = TiltEqProcessor::new(config).ok();
    assert!(eq.is_some());
    if let Some(ref mut proc_eq) = eq {
        let inputs = [0.0f32, 0.25, -0.5, 0.875, -0.125, 0.5];
        for sample in inputs {
            let (l, r) = proc_eq.process_stereo(sample, -sample);
            assert!((l - sample).abs() < 1.0e-6);
            assert!((r + sample).abs() < 1.0e-6);
        }
        assert!(proc_eq.magnitude_response_db(50.0).abs() < 1.0e-6);
        assert!(proc_eq.magnitude_response_db(1_000.0).abs() < 1.0e-6);
        assert!(proc_eq.magnitude_response_db(12_000.0).abs() < 1.0e-6);
    }
}

#[test]
fn positive_and_negative_tilt_are_symmetric_around_pivot() {
    let pos_cfg = TiltEqConfig {
        sample_rate_hz: 48_000.0,
        pivot_hz: 1_000.0,
        tilt_db: 6.0,
        smoothing_ms: 0.0,
        ..TiltEqConfig::default()
    };
    let neg_cfg = TiltEqConfig {
        tilt_db: -6.0,
        ..pos_cfg
    };
    let pos = TiltEqProcessor::new(pos_cfg);
    let neg = TiltEqProcessor::new(neg_cfg);
    assert!(pos.is_ok() && neg.is_ok());
    if let (Ok(pos_eq), Ok(neg_eq)) = (pos, neg) {
        let pos_low = pos_eq.magnitude_response_db(80.0);
        let pos_mid = pos_eq.magnitude_response_db(1_000.0);
        let pos_high = pos_eq.magnitude_response_db(10_000.0);

        let neg_low = neg_eq.magnitude_response_db(80.0);
        let neg_mid = neg_eq.magnitude_response_db(1_000.0);
        let neg_high = neg_eq.magnitude_response_db(10_000.0);

        assert!(pos_low < -2.0);
        assert!(pos_mid.abs() < 0.05);
        assert!(pos_high > 2.0);

        assert!((pos_low + neg_low).abs() < 0.05);
        assert!((pos_mid + neg_mid).abs() < 0.05);
        assert!((pos_high + neg_high).abs() < 0.05);
        assert!((pos_high - pos_low - 6.0).abs() < 0.75);
    }
}

#[test]
fn validates_parameter_boundaries() {
    let base = TiltEqConfig::default();
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            sample_rate_hz: 4_000.0,
            ..base
        })
        .is_err()
    );
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            sample_rate_hz: f64::NAN,
            ..base
        })
        .is_err()
    );
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            pivot_hz: 10.0,
            ..base
        })
        .is_err()
    );
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            tilt_db: 12.1,
            ..base
        })
        .is_err()
    );
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            tilt_db: -12.1,
            ..base
        })
        .is_err()
    );
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            shelf_q: 0.1,
            ..base
        })
        .is_err()
    );
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            shelf_q: 3.0,
            ..base
        })
        .is_err()
    );
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            low_cut_hz: 5.0,
            ..base
        })
        .is_err()
    );
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            high_cut_hz: 30_000.0,
            ..base
        })
        .is_err()
    );
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            output_trim_db: 25.0,
            ..base
        })
        .is_err()
    );
    assert!(TiltEqProcessor::new(TiltEqConfig { mix: -0.1, ..base }).is_err());
    assert!(TiltEqProcessor::new(TiltEqConfig { mix: 1.1, ..base }).is_err());
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            smoothing_ms: -1.0,
            ..base
        })
        .is_err()
    );
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            sample_rate_hz: 16_000.0,
            pivot_hz: 8_000.0,
            ..base
        })
        .is_err()
    );
    assert!(
        TiltEqProcessor::new(TiltEqConfig {
            sample_rate_hz: 16_000.0,
            high_cut_enabled: true,
            high_cut_hz: 10_000.0,
            ..base
        })
        .is_err()
    );
}

#[test]
fn nan_inf_and_denormals_are_sanitized() {
    let config = TiltEqConfig {
        tilt_db: 9.0,
        low_cut_enabled: true,
        low_cut_hz: 40.0,
        high_cut_enabled: true,
        high_cut_hz: 16_000.0,
        smoothing_ms: 0.0,
        ..TiltEqConfig::default()
    };
    let eq = TiltEqProcessor::new(config);
    assert!(eq.is_ok());
    if let Ok(mut proc_eq) = eq {
        let (l1, r1) = proc_eq.process_stereo(f32::NAN, f32::INFINITY);
        assert!(l1.is_finite() && r1.is_finite());
        let (l2, r2) = proc_eq.process_stereo(f32::NEG_INFINITY, 1.0e-40);
        assert!(l2.is_finite() && r2.is_finite());
        for _ in 0..64 {
            let (l, r) = proc_eq.process_stereo(0.0, 0.0);
            assert!(l.is_finite() && r.is_finite());
        }
    }
}

#[test]
fn reset_clears_internal_filter_state() {
    let config = TiltEqConfig {
        tilt_db: 8.0,
        low_cut_enabled: true,
        low_cut_hz: 80.0,
        high_cut_enabled: true,
        high_cut_hz: 12_000.0,
        smoothing_ms: 0.0,
        ..TiltEqConfig::default()
    };
    let eq = TiltEqProcessor::new(config);
    assert!(eq.is_ok());
    if let Ok(mut proc_eq) = eq {
        for i in 0..256 {
            let s = if i % 2 == 0 { 0.7 } else { -0.7 };
            let _ = proc_eq.process_stereo(s, s);
        }
        let (tail_l, tail_r) = proc_eq.process_stereo(0.0, 0.0);
        assert!(tail_l.abs() > 1.0e-5 || tail_r.abs() > 1.0e-5);

        proc_eq.reset();
        let (after_l, after_r) = proc_eq.process_stereo(0.0, 0.0);
        assert_eq!(after_l, 0.0);
        assert_eq!(after_r, 0.0);
    }
}

#[test]
fn block_processing_and_mix_and_trim_work() {
    let config = TiltEqConfig {
        tilt_db: 12.0,
        output_trim_db: -6.0,
        mix: 0.0,
        smoothing_ms: 0.0,
        ..TiltEqConfig::default()
    };
    let eq = TiltEqProcessor::new(config);
    assert!(eq.is_ok());
    if let Ok(mut proc_eq) = eq {
        let mut left = [0.25f32, -0.5, 0.75, 0.0];
        let mut right = [-0.25f32, 0.5, -0.75, 0.125];
        let orig_l = left;
        let orig_r = right;
        assert!(proc_eq.process_block(&mut left, &mut right).is_ok());
        assert_eq!(left, orig_l);
        assert_eq!(right, orig_r);

        let mut short_r = [0.0f32; 2];
        assert_eq!(
            proc_eq.process_block(&mut left, &mut short_r),
            Err(TiltEqError::MismatchedBufferLengths)
        );
    }
}

#[test]
fn low_cut_and_high_cut_attenuate_extremes() {
    let config = TiltEqConfig {
        sample_rate_hz: 48_000.0,
        tilt_db: 0.0,
        low_cut_enabled: true,
        low_cut_hz: 120.0,
        high_cut_enabled: true,
        high_cut_hz: 6_000.0,
        smoothing_ms: 0.0,
        ..TiltEqConfig::default()
    };
    let eq = TiltEqProcessor::new(config);
    assert!(eq.is_ok());
    if let Ok(proc_eq) = eq {
        let sub = proc_eq.magnitude_response_db(20.0);
        let mid = proc_eq.magnitude_response_db(1_000.0);
        let air = proc_eq.magnitude_response_db(20_000.0);
        assert!(sub < -25.0);
        assert!(mid.abs() < 0.25);
        assert!(air < -15.0);
    }
}

#[test]
fn error_display_is_simplified_chinese() {
    let err = TiltEqError::InvalidTiltGainDb;
    let mut buf = [0u8; 256];
    let mut len = 0usize;
    struct FixedBuf<'a> {
        buf: &'a mut [u8],
        len: &'a mut usize,
    }
    impl core::fmt::Write for FixedBuf<'_> {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let bytes = s.as_bytes();
            let avail = self.buf.len().saturating_sub(*self.len);
            if bytes.len() > avail {
                return Err(core::fmt::Error);
            }
            self.buf[*self.len..*self.len + bytes.len()].copy_from_slice(bytes);
            *self.len += bytes.len();
            Ok(())
        }
    }
    let mut writer = FixedBuf {
        buf: &mut buf,
        len: &mut len,
    };
    assert!(core::fmt::write(&mut writer, format_args!("{err}")).is_ok());
    let text = core::str::from_utf8(&buf[..len]);
    assert!(text.is_ok());
    if let Ok(s) = text {
        assert!(s.contains("倾角增益"));
    }
}

#[test]
fn smoothing_ramps_without_step_jump() {
    let config = TiltEqConfig {
        sample_rate_hz: 48_000.0,
        pivot_hz: 1_000.0,
        tilt_db: 0.0,
        smoothing_ms: 20.0,
        ..TiltEqConfig::default()
    };
    let eq = TiltEqProcessor::new(config);
    assert!(eq.is_ok());
    if let Ok(mut proc_eq) = eq {
        assert!(proc_eq.set_output_trim_db(12.0).is_ok());
        let (first_l, _) = proc_eq.process_stereo(0.5, 0.5);
        assert!(first_l > 0.5 && first_l < 0.6);
        let mut last_l = first_l;
        for _ in 0..4_800 {
            let (l, _) = proc_eq.process_stereo(0.5, 0.5);
            last_l = l;
        }
        assert!(last_l > 1.9);
    }
}

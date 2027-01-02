use super::{
    EllipticalBassEqConfig, EllipticalBassEqDsp, EllipticalBassEqError, EllipticalPreset,
    EllipticalSlope, MidSideMatrixMode, decode_mid_side, encode_mid_side,
};

const TEST_TAU: f64 = 6.28318530717958647692;

fn rms(buf: &[f64]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0;
    for &x in buf {
        acc += x * x;
    }
    (acc / buf.len() as f64).sqrt()
}

#[test]
fn mid_side_matrix_roundtrip_both_modes() {
    let pairs = [(0.8, -0.35), (0.0, 0.0), (-0.9, -0.2), (0.5, 0.5)];
    for mode in [MidSideMatrixMode::EqualPower, MidSideMatrixMode::HalfSum] {
        for &(l, r) in &pairs {
            let (m, s) = encode_mid_side(l, r, mode);
            let (dl, dr) = decode_mid_side(m, s, mode);
            assert!((dl - l).abs() < 1e-12);
            assert!((dr - r).abs() < 1e-12);
        }
    }
}

#[test]
fn config_validation_rejects_out_of_range_values_with_chinese_errors() {
    let bad_sr = EllipticalBassEqConfig {
        sample_rate_hz: 1_000.0,
        ..EllipticalBassEqConfig::default()
    };
    let err = EllipticalBassEqDsp::new(bad_sr).err();
    assert!(matches!(
        err,
        Some(EllipticalBassEqError::InvalidSampleRate(_))
    ));
    if let Some(e) = err {
        assert!(format!("{e}").contains("采样率"));
    }

    let bad_fc = EllipticalBassEqConfig {
        side_hpf_cutoff_hz: 600.0,
        ..EllipticalBassEqConfig::default()
    };
    let err = EllipticalBassEqDsp::new(bad_fc).err();
    assert!(matches!(
        err,
        Some(EllipticalBassEqError::InvalidCutoffHz { .. })
    ));
    if let Some(e) = err {
        assert!(format!("{e}").contains("截止频率"));
    }

    let bad_width = EllipticalBassEqConfig {
        stereo_width: 3.0,
        ..EllipticalBassEqConfig::default()
    };
    let err = EllipticalBassEqDsp::new(bad_width).err();
    assert!(matches!(
        err,
        Some(EllipticalBassEqError::InvalidStereoWidth(_))
    ));
    if let Some(e) = err {
        assert!(format!("{e}").contains("立体声宽度"));
    }

    let bad_blend = EllipticalBassEqConfig {
        mono_blend: -0.1,
        ..EllipticalBassEqConfig::default()
    };
    let err = EllipticalBassEqDsp::new(bad_blend).err();
    assert!(matches!(
        err,
        Some(EllipticalBassEqError::InvalidMonoBlend(_))
    ));
    if let Some(e) = err {
        assert!(format!("{e}").contains("混合比例"));
    }

    let bad_gain = EllipticalBassEqConfig {
        mid_gain_db: 18.0,
        ..EllipticalBassEqConfig::default()
    };
    let err = EllipticalBassEqDsp::new(bad_gain).err();
    assert!(matches!(
        err,
        Some(EllipticalBassEqError::InvalidMidGainDb(_))
    ));

    let bad_side_gain = EllipticalBassEqConfig {
        side_gain_db: -15.0,
        ..EllipticalBassEqConfig::default()
    };
    let err = EllipticalBassEqDsp::new(bad_side_gain).err();
    assert!(matches!(
        err,
        Some(EllipticalBassEqError::InvalidSideGainDb(_))
    ));

    let bad_trim = EllipticalBassEqConfig {
        output_trim_db: f64::NAN,
        ..EllipticalBassEqConfig::default()
    };
    let err = EllipticalBassEqDsp::new(bad_trim).err();
    assert!(matches!(
        err,
        Some(EllipticalBassEqError::InvalidOutputTrimDb(_))
    ));

    let bad_smooth = EllipticalBassEqConfig {
        smoothing_ms: 500.0,
        ..EllipticalBassEqConfig::default()
    };
    let err = EllipticalBassEqDsp::new(bad_smooth).err();
    assert!(matches!(
        err,
        Some(EllipticalBassEqError::InvalidSmoothingMs(_))
    ));
}

#[test]
fn elliptical_hpf_attenuates_low_side_and_preserves_high_side() {
    let sr = 48_000.0;
    let cfg = EllipticalBassEqConfig {
        sample_rate_hz: sr,
        slope: EllipticalSlope::Order4_24dB,
        side_hpf_cutoff_hz: 120.0,
        mono_blend: 1.0,
        match_mid_phase: true,
        smoothing_ms: 0.0,
        ..EllipticalBassEqConfig::default()
    };
    let mut dsp = match EllipticalBassEqDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let n = 4800;
    let mut low_l = Vec::with_capacity(n);
    let mut low_r = Vec::with_capacity(n);
    for i in 0..n {
        let s = (TEST_TAU * 35.0 * (i as f64) / sr).sin() * 0.5;
        low_l.push(s);
        low_r.push(-s);
    }
    let res = dsp.process_block_in_place(&mut low_l, &mut low_r);
    assert!(res.is_ok());
    let low_out_rms = rms(&low_l[2400..]);
    assert!(low_out_rms < 0.03);

    dsp.reset();
    let mut high_l = Vec::with_capacity(n);
    let mut high_r = Vec::with_capacity(n);
    for i in 0..n {
        let s = (TEST_TAU * 2_000.0 * (i as f64) / sr).sin() * 0.5;
        high_l.push(s);
        high_r.push(-s);
    }
    let res_high = dsp.process_block_in_place(&mut high_l, &mut high_r);
    assert!(res_high.is_ok());
    let high_out_rms = rms(&high_l[2400..]);
    let expected_rms = 0.5 / 2.0_f64.sqrt();
    assert!((high_out_rms - expected_rms).abs() < 0.01);
}

#[test]
fn pure_mid_signal_passes_through_with_flat_magnitude_when_phase_matched() {
    let sr = 48_000.0;
    for slope in [
        EllipticalSlope::Order1_6dB,
        EllipticalSlope::Order2_12dB,
        EllipticalSlope::Order4_24dB,
        EllipticalSlope::Order6_36dB,
    ] {
        let cfg = EllipticalBassEqConfig {
            sample_rate_hz: sr,
            slope,
            side_hpf_cutoff_hz: 110.0,
            match_mid_phase: true,
            smoothing_ms: 0.0,
            ..EllipticalBassEqConfig::default()
        };
        let mut dsp = match EllipticalBassEqDsp::new(cfg) {
            Ok(d) => d,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };

        for freq in [30.0, 110.0, 500.0, 4_000.0] {
            let db = match dsp.mid_allpass_magnitude_db(freq) {
                Ok(v) => v,
                Err(e) => {
                    assert!(false, "{e}");
                    return;
                }
            };
            assert!(db.abs() < 1e-6);
        }

        let n = 4800;
        let mut l = Vec::with_capacity(n);
        let mut r = Vec::with_capacity(n);
        for i in 0..n {
            let m = (TEST_TAU * 55.0 * (i as f64) / sr).sin() * 0.4;
            l.push(m);
            r.push(m);
        }
        assert!(dsp.process_block_in_place(&mut l, &mut r).is_ok());
        let out_rms = rms(&l[2400..]);
        let expected = 0.4 / 2.0_f64.sqrt();
        assert!((out_rms - expected).abs() < 0.01);
        for i in 0..n {
            assert!((l[i] - r[i]).abs() < 1e-12);
        }
    }
}

#[test]
fn side_hpf_analytic_response_matches_slope_specs() {
    let sr = 48_000.0;
    let fc = 100.0;
    let cases = [
        (EllipticalSlope::Order1_6dB, -3.01, -6.0),
        (EllipticalSlope::Order2_12dB, -3.01, -12.0),
        (EllipticalSlope::Order4_24dB, -6.02, -24.0),
        (EllipticalSlope::Order6_36dB, -3.01, -36.0),
    ];
    for (slope, expected_fc_db, expected_oct_db) in cases {
        let cfg = EllipticalBassEqConfig {
            sample_rate_hz: sr,
            slope,
            side_hpf_cutoff_hz: fc,
            mono_blend: 1.0,
            ..EllipticalBassEqConfig::default()
        };
        let dsp = match EllipticalBassEqDsp::new(cfg) {
            Ok(d) => d,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        let (db_fc, _) = match dsp.side_hpf_response(fc) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        assert!((db_fc - expected_fc_db).abs() < 0.1);

        let (db_low, _) = match dsp.side_hpf_response(25.0) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        let (db_half, _) = match dsp.side_hpf_response(12.5) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
        let oct_drop = db_half - db_low;
        assert!((oct_drop - expected_oct_db).abs() < 0.5);
    }
}

#[test]
fn presets_bypass_side_listen_and_channel_mismatch() {
    for preset in [
        EllipticalPreset::VinylMastering,
        EllipticalPreset::ClubBassTight,
        EllipticalPreset::SubMonoGentle,
        EllipticalPreset::WideMixSafe,
    ] {
        let cfg = EllipticalBassEqConfig::from_preset(preset, 48_000.0);
        assert!(cfg.validate().is_ok());
    }

    let bypass_cfg = EllipticalBassEqConfig {
        bypassed: true,
        mid_gain_db: 6.0,
        side_gain_db: -6.0,
        ..EllipticalBassEqConfig::default()
    };
    let mut dsp = match EllipticalBassEqDsp::new(bypass_cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let (ol, or) = dsp.process_frame(0.25, -0.5);
    assert!((ol - 0.25).abs() < 1e-12);
    assert!((or + 0.5).abs() < 1e-12);

    let listen_cfg = EllipticalBassEqConfig {
        side_listen: true,
        smoothing_ms: 0.0,
        ..EllipticalBassEqConfig::default()
    };
    assert!(dsp.apply_config(listen_cfg).is_ok());
    let (sl, sr_out) = dsp.process_frame(0.3, -0.3);
    assert!((sl + sr_out).abs() < 1e-12);

    let mut l = [0.1, 0.2];
    let mut r = [0.1];
    let err = dsp.process_block_in_place(&mut l, &mut r).err();
    assert!(matches!(
        err,
        Some(EllipticalBassEqError::ChannelLengthMismatch { .. })
    ));
}

#[test]
fn nan_sanitization_and_telemetry_tracking() {
    let cfg = EllipticalBassEqConfig {
        side_hpf_cutoff_hz: 150.0,
        slope: EllipticalSlope::Order4_24dB,
        smoothing_ms: 0.0,
        ..EllipticalBassEqConfig::default()
    };
    let mut dsp = match EllipticalBassEqDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let (l0, r0) = dsp.process_frame(f64::NAN, f64::INFINITY);
    assert!(l0.is_finite());
    assert!(r0.is_finite());

    for i in 0..2048 {
        let low = (TEST_TAU * 40.0 * (i as f64) / 48_000.0).sin() * 0.4;
        let _ = dsp.process_frame(low, -low);
    }
    let tel = dsp.telemetry();
    assert_eq!(tel.nan_sanitized_count, 2);
    assert_eq!(tel.processed_frames, 2049);
    assert!(tel.side_energy_reduction_db < -10.0);
    assert!(tel.correlation >= -1.0 && tel.correlation <= 1.0);
}

use super::{
    HighAttenFreq, HighBoostFreq, LowFreqBand, PultecEqp1aProcessor, PultecError, PultecParams,
    abs_f64, db_to_linear, design_high_shelf, design_low_shelf, design_peaking_eq,
    design_pultec_stages, exp_approx, linear_to_db, ln_approx, sin_cos_approx, sqrt_approx,
};

fn assert_close(actual: f64, target: f64, tol: f64) {
    assert!(
        abs_f64(actual - target) <= tol,
        "actual={actual}, target={target}, tol={tol}"
    );
}

#[test]
fn pure_core_math_accuracy() {
    assert_close(sqrt_approx(2.0), core::f64::consts::SQRT_2, 1.0e-12);
    assert_close(sqrt_approx(0.0625), 0.25, 1.0e-12);
    assert_close(exp_approx(0.0), 1.0, 1.0e-12);
    assert_close(exp_approx(1.0), core::f64::consts::E, 1.0e-11);
    assert_close(ln_approx(core::f64::consts::E), 1.0, 1.0e-11);
    assert_close(ln_approx(10.0), core::f64::consts::LN_10, 1.0e-11);
    assert_close(db_to_linear(0.0), 1.0, 1.0e-11);
    assert_close(linear_to_db(db_to_linear(-6.0)), -6.0, 1.0e-9);

    let (s0, c0) = sin_cos_approx(0.0);
    assert_close(s0, 0.0, 1.0e-12);
    assert_close(c0, 1.0, 1.0e-12);

    let (sp, cp) = sin_cos_approx(core::f64::consts::FRAC_PI_2);
    assert_close(sp, 1.0, 1.0e-11);
    assert_close(cp, 0.0, 1.0e-11);

    let (sn, cn) = sin_cos_approx(-core::f64::consts::PI);
    assert_close(sn, 0.0, 1.0e-11);
    assert_close(cn, -1.0, 1.0e-11);
}

#[test]
fn default_params_are_flat_identity() {
    let params = PultecParams::default();
    let proc = match PultecEqp1aProcessor::new(48_000.0, params) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    for freq in [20.0, 60.0, 200.0, 1_000.0, 5_000.0, 12_000.0, 18_000.0] {
        assert_close(proc.magnitude_db(freq), 0.0, 1.0e-9);
    }
}

#[test]
fn pultec_low_trick_creates_low_boost_and_low_mid_dip() {
    let sr = 48_000.0;
    for band in LowFreqBand::all() {
        assert!(band.atten_hz() > band.boost_hz());
        let params = PultecParams::classic_trick_preset(band, 6.5, 4.5);
        let proc = match PultecEqp1aProcessor::new(sr, params) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "创建处理器失败: {e}");
                return;
            }
        };

        let sub_mag = proc.magnitude_db(band.boost_hz() * 0.5);
        let dip_mag = proc.magnitude_db(band.atten_hz() * 1.5);
        let high_mag = proc.magnitude_db(4_000.0);

        assert!(
            sub_mag > 0.0 && dip_mag < 0.0 && dip_mag < sub_mag,
            "band={band:?} sub_mag={sub_mag} dip_mag={dip_mag}"
        );
        assert_close(high_mag, 0.0, 0.35);
    }
}

#[test]
fn low_boost_only_raises_sub_and_atten_only_cuts_low() {
    let sr = 48_000.0;
    let boost_only = PultecParams {
        low_freq: LowFreqBand::Hz60,
        low_boost_dial: 7.0,
        low_atten_dial: 0.0,
        ..PultecParams::default()
    };
    let atten_only = PultecParams {
        low_freq: LowFreqBand::Hz60,
        low_boost_dial: 0.0,
        low_atten_dial: 7.0,
        ..PultecParams::default()
    };
    let p_boost = match PultecEqp1aProcessor::new(sr, boost_only) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let p_atten = match PultecEqp1aProcessor::new(sr, atten_only) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(p_boost.magnitude_db(30.0) > 4.0);
    assert!(p_atten.magnitude_db(30.0) < -5.0);
}

#[test]
fn high_boost_bandwidth_q_coupling_widens_bell() {
    let sr = 48_000.0;
    let sharp = PultecParams {
        high_boost_freq: HighBoostFreq::Khz10,
        high_boost_dial: 6.0,
        high_bandwidth_dial: 0.5,
        ..PultecParams::default()
    };
    let broad = PultecParams {
        high_boost_freq: HighBoostFreq::Khz10,
        high_boost_dial: 6.0,
        high_bandwidth_dial: 9.5,
        ..PultecParams::default()
    };
    assert!(sharp.high_boost_q() > broad.high_boost_q());

    let p_sharp = match PultecEqp1aProcessor::new(sr, sharp) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let p_broad = match PultecEqp1aProcessor::new(sr, broad) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let sharp_center = p_sharp.magnitude_db(10_000.0);
    let broad_center = p_broad.magnitude_db(10_000.0);
    assert!(sharp_center > 5.0);
    assert!(broad_center > 5.0);

    let sharp_skirt = p_sharp.magnitude_db(5_000.0);
    let broad_skirt = p_broad.magnitude_db(5_000.0);
    assert!(broad_skirt > sharp_skirt);
}

#[test]
fn high_atten_cascade_supports_5k_10k_20k() {
    let sr = 96_000.0;
    for freq in HighAttenFreq::all() {
        let params = PultecParams {
            high_atten_freq: freq,
            high_atten_dial: 8.0,
            ..PultecParams::default()
        };
        let proc = match PultecEqp1aProcessor::new(sr, params) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "初始化失败: {e}");
                return;
            }
        };
        let above = proc.magnitude_db(freq.hz() * 1.8);
        let low = proc.magnitude_db(100.0);
        assert!(above < -6.0, "freq={freq:?} above={above}");
        assert_close(low, 0.0, 0.25);
    }
}

#[test]
fn block_processing_sanitizes_non_finite_and_recovers() {
    let params = PultecParams::classic_trick_preset(LowFreqBand::Hz60, 6.0, 5.0);
    let mut proc = match PultecEqp1aProcessor::new(48_000.0, params) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut left = [
        0.25_f32,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        0.1,
        -0.1,
        0.0,
        0.05,
    ];
    let mut right = [
        0.25_f32,
        0.1,
        f32::NAN,
        0.0,
        -0.1,
        f32::INFINITY,
        0.02,
        -0.02,
    ];

    let metrics = proc.process_stereo_block(&mut left, &mut right);
    assert_eq!(metrics.frames_processed, 8);
    assert!(metrics.sanitized_samples >= 5);
    assert!(proc.total_sanitized() >= 5);

    for s in left.iter().chain(right.iter()) {
        assert!(s.is_finite());
    }

    let mut recovery = [0.0_f32; 64];
    recovery[0] = 0.5;
    let m2 = proc.process_mono_block(&mut recovery);
    assert_eq!(m2.sanitized_samples, 0);
    for s in recovery.iter() {
        assert!(s.is_finite());
    }
}

#[test]
fn bypass_passes_signal_unchanged() {
    let mut params = PultecParams::classic_trick_preset(LowFreqBand::Hz100, 9.0, 8.0);
    params.bypass = true;
    let mut proc = match PultecEqp1aProcessor::new(48_000.0, params) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let original = [0.1_f32, -0.25, 0.5, -0.75, 0.0, 0.33];
    let mut buf = original;
    let metrics = proc.process_mono_block(&mut buf);
    assert_eq!(metrics.frames_processed, original.len());
    assert_eq!(buf, original);
    assert_close(proc.magnitude_db(60.0), 0.0, 1.0e-12);
}

#[test]
fn validation_returns_chinese_errors() {
    let ok = PultecParams::default();
    assert_eq!(
        PultecEqp1aProcessor::new(1_000.0, ok).err(),
        Some(PultecError::InvalidSampleRate)
    );
    let bad_boost = PultecParams {
        low_boost_dial: 12.0,
        ..ok
    };
    assert_eq!(
        design_pultec_stages(48_000.0, &bad_boost).err(),
        Some(PultecError::InvalidLowBoostDial)
    );
    let bad_atten = PultecParams {
        low_atten_dial: f64::NAN,
        ..ok
    };
    assert_eq!(
        design_pultec_stages(48_000.0, &bad_atten).err(),
        Some(PultecError::InvalidLowAttenDial)
    );
    let bad_hb = PultecParams {
        high_boost_dial: -1.0,
        ..ok
    };
    assert_eq!(
        design_pultec_stages(48_000.0, &bad_hb).err(),
        Some(PultecError::InvalidHighBoostDial)
    );
    let bad_bw = PultecParams {
        high_bandwidth_dial: 11.0,
        ..ok
    };
    assert_eq!(
        design_pultec_stages(48_000.0, &bad_bw).err(),
        Some(PultecError::InvalidHighBandwidthDial)
    );
    let bad_ha = PultecParams {
        high_atten_dial: 10.5,
        ..ok
    };
    assert_eq!(
        design_pultec_stages(48_000.0, &bad_ha).err(),
        Some(PultecError::InvalidHighAttenDial)
    );
    let bad_trim = PultecParams {
        output_trim_db: 30.0,
        ..ok
    };
    assert_eq!(
        design_pultec_stages(48_000.0, &bad_trim).err(),
        Some(PultecError::InvalidOutputTrimDb)
    );
    assert_eq!(
        design_low_shelf(48_000.0, 24_000.0, 0.7, 3.0).err(),
        Some(PultecError::InvalidFrequency)
    );
    assert_eq!(
        design_high_shelf(48_000.0, 10_000.0, 0.01, -3.0).err(),
        Some(PultecError::InvalidQualityFactor)
    );
    assert_eq!(
        design_peaking_eq(48_000.0, 1_000.0, 25.0, 3.0).err(),
        Some(PultecError::InvalidQualityFactor)
    );
}

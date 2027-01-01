use super::{
    BassMonoConfig, BassMonoSlope, BiquadFilterType, EqBandParams, MidSideDspError,
    MidSideEngineConfig, MidSideEqStereoShaper, MidSideMatrixMode, MidSidePreset, MonitorSoloMode,
    StereoBalanceLaw, StereoMeterSnapshot, WidthCompensationMode, decode_mid_side, encode_mid_side,
    max_eq_bands,
};
use core::f64::consts::PI;

fn sine_sample(freq_hz: f64, sample_rate: f64, frame: usize) -> f32 {
    let phase = 2.0 * PI * freq_hz * (frame as f64) / sample_rate;
    phase.sin() as f32
}

fn rms_slice(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &s in samples {
        let v = s as f64;
        sum += v * v;
    }
    (sum / (samples.len() as f64)).sqrt()
}

#[test]
fn test_mid_side_matrix_roundtrip_both_modes() {
    let pairs = [
        (0.85, -0.35),
        (-1.0, 1.0),
        (0.42, 0.42),
        (0.0, 0.0),
        (-0.73, -0.19),
    ];
    for &(l, r) in &pairs {
        for mode in [
            MidSideMatrixMode::StandardHalfSum,
            MidSideMatrixMode::EnergyPreservingSqrt2,
        ] {
            let (m, s) = encode_mid_side(l, r, mode);
            let (out_l, out_r) = decode_mid_side(m, s, mode);
            assert!((out_l - l).abs() < 1.0e-12);
            assert!((out_r - r).abs() < 1.0e-12);
        }
    }
}

#[test]
fn test_neutral_passthrough_identity() {
    let Ok(mut engine) = MidSideEqStereoShaper::new(48_000.0) else {
        assert!(false, "初始化引擎失败");
        return;
    };
    engine.snap_parameters();

    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    let mut ref_l = [0.0_f32; 512];
    let mut ref_r = [0.0_f32; 512];
    for i in 0..512 {
        let l = sine_sample(440.0, 48_000.0, i) * 0.6;
        let r = sine_sample(660.0, 48_000.0, i) * 0.5;
        left[i] = l;
        right[i] = r;
        ref_l[i] = l;
        ref_r[i] = r;
    }

    assert!(engine.process_block(&mut left, &mut right).is_ok());
    for i in 0..512 {
        assert!((left[i] - ref_l[i]).abs() < 1.0e-5);
        assert!((right[i] - ref_r[i]).abs() < 1.0e-5);
    }
}

#[test]
fn test_bass_mono_collapses_low_side_and_preserves_high_side() {
    let sr = 48_000.0;
    let Ok(mut engine) = MidSideEqStereoShaper::new(sr) else {
        assert!(false, "初始化引擎失败");
        return;
    };
    assert!(
        engine
            .set_bass_mono(BassMonoConfig {
                enabled: true,
                cutoff_hz: 150.0,
                slope: BassMonoSlope::Order24DbPerOct,
            })
            .is_ok()
    );
    engine.snap_parameters();

    let frames = 4096;
    let mut low_side_out = [0.0_f32; 4096];
    for i in 0..frames {
        let s = sine_sample(40.0, sr, i) * 0.5;
        let (out_l, out_r) = engine.process_sample(s, -s);
        low_side_out[i] = 0.5 * (out_l - out_r);
    }
    let low_rms = rms_slice(&low_side_out[1024..]);
    assert!(low_rms < 0.04);

    engine.reset_state();
    let mut high_side_out = [0.0_f32; 4096];
    for i in 0..frames {
        let s = sine_sample(2_000.0, sr, i) * 0.5;
        let (out_l, out_r) = engine.process_sample(s, -s);
        high_side_out[i] = 0.5 * (out_l - out_r);
    }
    let high_rms = rms_slice(&high_side_out[1024..]);
    assert!(high_rms > 0.30);

    let Ok(low_db) = engine.side_response_db(40.0) else {
        assert!(false, "查询低频响应失败");
        return;
    };
    let Ok(high_db) = engine.side_response_db(2_000.0) else {
        assert!(false, "查询高频响应失败");
        return;
    };
    assert!(low_db < -20.0);
    assert!(high_db.abs() < 0.5);
}

#[test]
fn test_independent_mid_and_side_parametric_eq() {
    let sr = 48_000.0;
    let Ok(mut engine) = MidSideEqStereoShaper::new(sr) else {
        assert!(false, "初始化引擎失败");
        return;
    };
    assert!(
        engine
            .set_mid_band(
                0,
                EqBandParams::new(BiquadFilterType::Bell, 1_000.0, 1.5, 6.0),
            )
            .is_ok()
    );
    assert!(
        engine
            .set_side_band(
                0,
                EqBandParams::new(BiquadFilterType::Bell, 1_000.0, 1.5, -6.0),
            )
            .is_ok()
    );
    engine.snap_parameters();

    let Ok(mid_db) = engine.mid_response_db(1_000.0) else {
        assert!(false, "查询中置频响失败");
        return;
    };
    let Ok(side_db) = engine.side_response_db(1_000.0) else {
        assert!(false, "查询侧置频响失败");
        return;
    };
    assert!((mid_db - 6.0).abs() < 0.25);
    assert!((side_db + 6.0).abs() < 0.25);

    let mut mid_out = [0.0_f32; 2048];
    for i in 0..2048 {
        let sig = sine_sample(1_000.0, sr, i) * 0.25;
        let (out_l, out_r) = engine.process_sample(sig, sig);
        mid_out[i] = 0.5 * (out_l + out_r);
    }
    let mid_rms = rms_slice(&mid_out[512..]);
    let expected_mid_rms = 0.25 * 0.7071 * 2.0;
    assert!((mid_rms - expected_mid_rms).abs() < 0.03);

    engine.reset_state();
    let mut side_out = [0.0_f32; 2048];
    for i in 0..2048 {
        let sig = sine_sample(1_000.0, sr, i) * 0.25;
        let (out_l, out_r) = engine.process_sample(sig, -sig);
        side_out[i] = 0.5 * (out_l - out_r);
    }
    let side_rms = rms_slice(&side_out[512..]);
    let expected_side_rms = 0.25 * 0.7071 * 0.5;
    assert!((side_rms - expected_side_rms).abs() < 0.02);
}

#[test]
fn test_stereo_width_mono_and_widening_with_compensation() {
    let Ok(mut engine) = MidSideEqStereoShaper::new(48_000.0) else {
        assert!(false, "初始化引擎失败");
        return;
    };
    assert!(engine.set_stereo_width(0.0).is_ok());
    engine.snap_parameters();

    let (l, r) = engine.process_sample(0.8, -0.2);
    assert!((l - r).abs() < 1.0e-6);
    assert!((l - 0.3).abs() < 1.0e-5);

    engine.set_width_compensation(WidthCompensationMode::ConstantPowerNormalized);
    assert!(engine.set_stereo_width(1.6).is_ok());
    engine.snap_parameters();

    let (wl, wr) = engine.process_sample(0.6, 0.2);
    let side_widened = 0.5 * (wl - wr);
    let side_orig = 0.5 * (0.6 - 0.2);
    assert!(side_widened > side_orig);
}

#[test]
fn test_stereo_balance_laws() {
    let Ok(mut engine) = MidSideEqStereoShaper::new(48_000.0) else {
        assert!(false, "初始化引擎失败");
        return;
    };
    engine.set_balance_law(StereoBalanceLaw::LinearAttenuation);
    assert!(engine.set_stereo_balance(1.0).is_ok());
    engine.snap_parameters();
    let (l, r) = engine.process_sample(0.5, 0.5);
    assert!(l.abs() < 1.0e-6);
    assert!((r - 0.5).abs() < 1.0e-6);

    engine.set_balance_law(StereoBalanceLaw::EqualPowerCosSin);
    assert!(engine.set_stereo_balance(0.0).is_ok());
    engine.snap_parameters();
    let (cl, cr) = engine.process_sample(0.5, 0.5);
    assert!((cl - 0.5).abs() < 1.0e-5);
    assert!((cr - 0.5).abs() < 1.0e-5);
}

#[test]
fn test_correlation_meter_in_phase_anti_phase_and_uncorrelated() {
    let sr = 48_000.0;
    let Ok(mut engine) = MidSideEqStereoShaper::new(sr) else {
        assert!(false, "初始化引擎失败");
        return;
    };
    assert!(engine.set_meter_window_ms(20.0).is_ok());
    engine.snap_parameters();

    for i in 0..4096 {
        let s = sine_sample(300.0, sr, i) * 0.5;
        let _ = engine.process_sample(s, s);
    }
    let snap_mono = engine.meter_snapshot();
    assert!(snap_mono.correlation > 0.98);
    assert!(!snap_mono.mono_compatibility_warning);
    assert_eq!(snap_mono.phase_status_label(), "同相单声道安全");

    engine.reset_state();
    for i in 0..4096 {
        let s = sine_sample(300.0, sr, i) * 0.5;
        let _ = engine.process_sample(s, -s);
    }
    let snap_anti = engine.meter_snapshot();
    assert!(snap_anti.correlation < -0.98);
    assert!(snap_anti.mono_compatibility_warning);
    assert_eq!(snap_anti.phase_status_label(), "反相抵消风险");

    engine.reset_state();
    for i in 0..4096 {
        let s = sine_sample(300.0, sr, i) * 0.5;
        let _ = engine.process_sample(s, 0.0);
    }
    let snap_left_only = engine.meter_snapshot();
    assert!(snap_left_only.correlation.abs() < 0.05);
    assert!(snap_left_only.balance_indicator < -0.95);
}

#[test]
fn test_click_free_parameter_smoothing() {
    let sr = 48_000.0;
    let Ok(mut engine) = MidSideEqStereoShaper::new(sr) else {
        assert!(false, "初始化引擎失败");
        return;
    };
    assert!(engine.set_smoothing_ms(20.0).is_ok());
    assert!(engine.set_stereo_width(0.0).is_ok());
    engine.snap_parameters();

    let (mut prev_l, mut prev_r) = engine.process_sample(0.5, -0.5);
    assert!(engine.set_stereo_width(2.0).is_ok());

    let mut max_step_l = 0.0_f32;
    let mut max_step_r = 0.0_f32;
    for _ in 0..2048 {
        let (l, r) = engine.process_sample(0.5, -0.5);
        let dl = (l - prev_l).abs();
        let dr = (r - prev_r).abs();
        if dl > max_step_l {
            max_step_l = dl;
        }
        if dr > max_step_r {
            max_step_r = dr;
        }
        prev_l = l;
        prev_r = r;
    }
    assert!(max_step_l < 0.01);
    assert!(max_step_r < 0.01);
    assert!((prev_l - 1.0).abs() < 0.15);
    assert!((prev_r + 1.0).abs() < 0.15);
}

#[test]
fn test_monitor_solo_modes_and_interleaved_processing() {
    let Ok(mut engine) = MidSideEqStereoShaper::new(48_000.0) else {
        assert!(false, "初始化引擎失败");
        return;
    };
    engine.snap_parameters();

    engine.set_monitor_mode(MonitorSoloMode::SideOnly);
    assert_eq!(engine.monitor_mode(), MonitorSoloMode::SideOnly);
    let (sl, sr_out) = engine.process_sample(0.8, 0.2);
    assert!((sl - 0.3).abs() < 1.0e-5);
    assert!((sr_out + 0.3).abs() < 1.0e-5);

    engine.set_monitor_mode(MonitorSoloMode::MidOnly);
    let (ml, mr) = engine.process_sample(0.8, 0.2);
    assert!((ml - 0.5).abs() < 1.0e-5);
    assert!((mr - 0.5).abs() < 1.0e-5);

    engine.set_monitor_mode(MonitorSoloMode::Stereo);
    let mut interleaved = [0.4_f32, -0.2, 0.1, 0.3];
    assert!(engine.process_interleaved(&mut interleaved).is_ok());
    assert!((interleaved[0] - 0.4).abs() < 1.0e-5);
    assert!((interleaved[1] + 0.2).abs() < 1.0e-5);
}

#[test]
fn test_presets_and_chinese_error_validation() {
    assert_eq!(max_eq_bands(), 4);
    let Ok(mut engine) = MidSideEqStereoShaper::new(48_000.0) else {
        assert!(false, "初始化引擎失败");
        return;
    };

    for preset in [
        MidSidePreset::NeutralMastering,
        MidSidePreset::TightBassWideAir,
        MidSidePreset::VocalFocusCenter,
        MidSidePreset::ClubMonoLowEnd,
    ] {
        assert!(!preset.display_name().is_empty());
        assert!(engine.apply_preset(preset).is_ok());
    }

    assert_eq!(
        MidSideEqStereoShaper::new(0.0).err(),
        Some(MidSideDspError::InvalidSampleRate)
    );
    assert_eq!(
        engine.set_mid_band(4, EqBandParams::bypassed()).err(),
        Some(MidSideDspError::InvalidBandIndex)
    );
    assert_eq!(
        engine.set_stereo_width(3.5).err(),
        Some(MidSideDspError::InvalidWidth)
    );
    assert_eq!(
        engine.set_stereo_balance(-1.5).err(),
        Some(MidSideDspError::InvalidBalance)
    );
    assert_eq!(
        engine.set_dry_wet_mix(1.2).err(),
        Some(MidSideDspError::InvalidMix)
    );
    assert_eq!(
        engine.set_mid_gain_db(30.0).err(),
        Some(MidSideDspError::InvalidGainDb)
    );
    assert_eq!(
        engine.set_smoothing_ms(-1.0).err(),
        Some(MidSideDspError::InvalidSmoothingTime)
    );
    assert_eq!(
        engine.set_meter_window_ms(0.1).err(),
        Some(MidSideDspError::InvalidMeterTime)
    );

    let mut l = [0.0_f32; 4];
    let mut r = [0.0_f32; 3];
    assert_eq!(
        engine.process_block(&mut l, &mut r).err(),
        Some(MidSideDspError::BufferLengthMismatch)
    );
    let mut odd = [0.0_f32; 3];
    assert_eq!(
        engine.process_interleaved(&mut odd).err(),
        Some(MidSideDspError::OddInterleavedLength)
    );

    let err_msg = MidSideDspError::InvalidSampleRate.message();
    assert!(err_msg.contains("采样率无效"));
    let silent = StereoMeterSnapshot::silent();
    assert_eq!(silent.phase_status_label(), "相位偏宽需关注");

    let mut cfg = MidSideEngineConfig::new(44_100.0);
    cfg.matrix_mode = MidSideMatrixMode::EnergyPreservingSqrt2;
    assert!(MidSideEqStereoShaper::with_config(cfg).is_ok());
}

#[test]
fn test_nan_and_infinity_input_sanitization() {
    let Ok(mut engine) = MidSideEqStereoShaper::new(48_000.0) else {
        assert!(false, "初始化引擎失败");
        return;
    };
    engine.snap_parameters();

    let (l1, r1) = engine.process_sample(f32::NAN, f32::INFINITY);
    assert!(l1.is_finite());
    assert!(r1.is_finite());
    assert_eq!(l1, 0.0);
    assert_eq!(r1, 0.0);

    let (l2, r2) = engine.process_sample(f32::NEG_INFINITY, 0.25);
    assert!(l2.is_finite());
    assert!(r2.is_finite());
    assert!((r2 - 0.25).abs() < 1.0e-5);
}

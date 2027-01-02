use super::{
    DcBlockerBank, DcBlockerConfig, DcBlockerError, DcBlockerGainMode, ResetPolicy,
    adapt_pole_radius, compute_nyquist_gain, compute_passband_gain,
};
use core::f64::consts::TAU;

#[test]
fn pole_radius_adapts_across_sample_rates_for_consistent_cutoff() {
    let r_44k = adapt_pole_radius(44_100.0, 20.0, DcBlockerGainMode::UnityPassband).ok();
    let r_48k = adapt_pole_radius(48_000.0, 20.0, DcBlockerGainMode::UnityPassband).ok();
    let r_96k = adapt_pole_radius(96_000.0, 20.0, DcBlockerGainMode::UnityPassband).ok();
    let r_192k = adapt_pole_radius(192_000.0, 20.0, DcBlockerGainMode::UnityPassband).ok();

    let (Some(a44), Some(a48), Some(a96), Some(a192)) = (r_44k, r_48k, r_96k, r_192k) else {
        assert!(false, "常见采样率极点自适应不应失败");
        return;
    };

    assert!(a44.pole_radius < a48.pole_radius);
    assert!(a48.pole_radius < a96.pole_radius);
    assert!(a96.pole_radius < a192.pole_radius);
    assert!((a48.nyquist_gain - 1.0).abs() < 1.0e-12);
    assert!((a96.nyquist_gain - 1.0).abs() < 1.0e-12);
    assert!(!a48.clamped);
    assert!(!a192.clamped);

    let diff_sq = (a48.pole_radius - a96.pole_radius * a96.pole_radius).abs();
    assert!(diff_sq < 1.0e-12);
}

#[test]
fn raw_difference_vs_unity_passband_gain_modes() {
    let raw = adapt_pole_radius(48_000.0, 30.0, DcBlockerGainMode::RawDifference).ok();
    let unity = adapt_pole_radius(48_000.0, 30.0, DcBlockerGainMode::UnityPassband).ok();
    let (Some(raw_a), Some(unity_a)) = (raw, unity) else {
        assert!(false, "增益模式计算不应失败");
        return;
    };

    assert!((raw_a.passband_gain - 1.0).abs() < 1.0e-12);
    assert!(raw_a.nyquist_gain > 1.0);
    assert!(
        (unity_a.passband_gain
            - compute_passband_gain(unity_a.pole_radius, DcBlockerGainMode::UnityPassband))
        .abs()
            < 1.0e-12
    );
    assert!(
        (compute_nyquist_gain(unity_a.pole_radius, unity_a.passband_gain) - 1.0).abs() < 1.0e-12
    );
}

#[test]
fn invalid_parameters_return_chinese_errors() {
    assert_eq!(
        adapt_pole_radius(0.0, 20.0, DcBlockerGainMode::UnityPassband).err(),
        Some(DcBlockerError::InvalidSampleRate)
    );
    assert_eq!(
        adapt_pole_radius(f64::NAN, 20.0, DcBlockerGainMode::UnityPassband).err(),
        Some(DcBlockerError::InvalidSampleRate)
    );
    assert_eq!(
        adapt_pole_radius(48_000.0, 0.5, DcBlockerGainMode::UnityPassband).err(),
        Some(DcBlockerError::InvalidCutoffHz)
    );
    assert_eq!(
        adapt_pole_radius(48_000.0, 15_000.0, DcBlockerGainMode::UnityPassband).err(),
        Some(DcBlockerError::CutoffExceedsNyquistLimit)
    );
    assert_eq!(
        DcBlockerBank::<0>::from_sample_rate(48_000.0).err(),
        Some(DcBlockerError::ZeroChannelsNotAllowed)
    );
    let err_msg = DcBlockerError::InvalidSampleRate.as_str();
    assert!(err_msg.contains("采样率"));
}

#[test]
fn dc_step_converges_to_zero_while_preserving_passband_sine() {
    let config = match DcBlockerConfig::new(48_000.0, 20.0, DcBlockerGainMode::UnityPassband) {
        Ok(cfg) => cfg,
        Err(_) => {
            assert!(false, "创建配置失败");
            return;
        }
    };
    let mut bank = match DcBlockerBank::<2>::new(config) {
        Ok(b) => b,
        Err(_) => {
            assert!(false, "创建滤波器组失败");
            return;
        }
    };

    let mut last_dc = 1.0f64;
    for _ in 0..8_000 {
        last_dc = match bank.process_sample_f64(0, 0.75) {
            Ok(v) => v,
            Err(_) => {
                assert!(false, "处理直流样本失败");
                return;
            }
        };
    }
    assert!(last_dc.abs() < 1.0e-5);

    let freq_hz = 1_000.0;
    let mut max_abs = 0.0f64;
    for n in 0..4_800 {
        let s = (TAU * freq_hz * (n as f64) / 48_000.0).sin();
        let out = match bank.process_sample_f64(1, s) {
            Ok(v) => v,
            Err(_) => {
                assert!(false, "处理正弦样本失败");
                return;
            }
        };
        if n > 2_400 && out.abs() > max_abs {
            max_abs = out.abs();
        }
    }
    assert!((max_abs - 1.0).abs() < 0.01);
}

#[test]
fn multichannel_state_reset_modes_and_mask() {
    let mut bank = match DcBlockerBank::<4>::from_sample_rate(48_000.0) {
        Ok(b) => b,
        Err(_) => {
            assert!(false, "创建 4 声道滤波器组失败");
            return;
        }
    };

    for _ in 0..64 {
        let mut frame = [0.5f32, -0.4, 0.8, -0.9];
        assert!(bank.process_frame_in_place(&mut frame).is_ok());
    }

    assert!(bank.reset_channel(0, ResetPolicy::HardZero).is_ok());
    let s0 = bank.channel_state(0).ok();
    let s1 = bank.channel_state(1).ok();
    assert_eq!(
        s0.map(|v| (v.prev_input(), v.prev_output())),
        Some((0.0, 0.0))
    );
    assert!(s1.is_some_and(|v| v.prev_input().abs() > 0.1));

    assert!(bank.reset_channel(1, ResetPolicy::HoldLastInput).is_ok());
    let s1_after = bank.channel_state(1).ok();
    assert!(s1_after.is_some_and(|v| v.prev_input().abs() > 0.1 && v.prev_output() == 0.0));

    let count = bank.reset_mask(0b1100, ResetPolicy::HardZero).ok();
    assert_eq!(count, Some(2));
    assert_eq!(
        bank.channel_state(2)
            .ok()
            .map(|v| (v.prev_input(), v.prev_output())),
        Some((0.0, 0.0))
    );
    assert_eq!(
        bank.channel_state(3)
            .ok()
            .map(|v| (v.prev_input(), v.prev_output())),
        Some((0.0, 0.0))
    );
    assert_eq!(
        bank.reset_channel(4, ResetPolicy::HardZero).err(),
        Some(DcBlockerError::InvalidChannelIndex)
    );
    assert_eq!(
        bank.reset_range(2, 3, ResetPolicy::HardZero).err(),
        Some(DcBlockerError::InvalidChannelRange)
    );
}

#[test]
fn non_finite_input_is_sanitized_and_counted() {
    let mut bank = match DcBlockerBank::<2>::from_sample_rate(48_000.0) {
        Ok(b) => b,
        Err(_) => {
            assert!(false, "创建滤波器组失败");
            return;
        }
    };

    assert_eq!(bank.process_sample_f64(0, f64::NAN).ok(), Some(0.0));
    assert_eq!(bank.process_sample_f64(1, f64::INFINITY).ok(), Some(0.0));
    assert_eq!(bank.total_non_finite_count(), 2);
    assert_eq!(
        bank.channel_state(0).ok().map(|v| v.prev_output()),
        Some(0.0)
    );
    bank.clear_all_fault_counters();
    assert_eq!(bank.total_non_finite_count(), 0);
}

#[test]
fn interleaved_and_planar_processing_match_and_validate_lengths() {
    let mut bank_i = match DcBlockerBank::<2>::from_sample_rate(48_000.0) {
        Ok(b) => b,
        Err(_) => {
            assert!(false, "创建交错滤波器组失败");
            return;
        }
    };
    let mut bank_p = match DcBlockerBank::<2>::from_sample_rate(48_000.0) {
        Ok(b) => b,
        Err(_) => {
            assert!(false, "创建平面滤波器组失败");
            return;
        }
    };

    let mut interleaved = [0.5f32, -0.5, 0.6, -0.4, 0.7, -0.3];
    let mut ch0 = [0.5f32, 0.6, 0.7];
    let mut ch1 = [-0.5f32, -0.4, -0.3];

    assert_eq!(
        bank_i.process_interleaved_in_place(&mut interleaved).ok(),
        Some(3)
    );
    {
        let mut planes: [&mut [f32]; 2] = [&mut ch0, &mut ch1];
        assert_eq!(bank_p.process_planar_in_place(&mut planes).ok(), Some(3));
    }

    for i in 0..3 {
        assert!((interleaved[i * 2] - ch0[i]).abs() < 1.0e-7);
        assert!((interleaved[i * 2 + 1] - ch1[i]).abs() < 1.0e-7);
    }

    let mut bad_interleaved = [0.1f32, 0.2, 0.3];
    assert_eq!(
        bank_i
            .process_interleaved_in_place(&mut bad_interleaved)
            .err(),
        Some(DcBlockerError::BufferAlignmentMismatch)
    );
    let mut short_ch1 = [0.1f32, 0.2];
    let mut mismatched_planes: [&mut [f32]; 2] = [&mut ch0, &mut short_ch1];
    assert_eq!(
        bank_p.process_planar_in_place(&mut mismatched_planes).err(),
        Some(DcBlockerError::BufferAlignmentMismatch)
    );
}

#[test]
fn magnitude_response_zero_at_dc_and_unity_at_nyquist() {
    let bank = match DcBlockerBank::<2>::from_sample_rate(96_000.0) {
        Ok(b) => b,
        Err(_) => {
            assert!(false, "创建 96kHz 滤波器组失败");
            return;
        }
    };
    assert_eq!(bank.magnitude_response_sq(0.0).ok(), Some(0.0));
    let nyq = bank.magnitude_response_sq(48_000.0).ok().unwrap_or(0.0);
    assert!((nyq - 1.0).abs() < 1.0e-12);
    let mid = bank.magnitude_response_sq(1_000.0).ok().unwrap_or(0.0);
    assert!(mid > 0.999);
    assert_eq!(
        bank.magnitude_response_sq(60_000.0).err(),
        Some(DcBlockerError::InvalidFrequency)
    );
}

use core::fmt::Write;

use super::{
    TapeHeadBumpAzimuthCrosstalkProcessor, TapeHeadBumpConfig, TapeHeadBumpError, TapeSpeedIps,
    db_from_linear, sin_cos_f64,
};

struct StackTextBuffer {
    bytes: [u8; 256],
    len: usize,
}

impl StackTextBuffer {
    fn new() -> Self {
        Self {
            bytes: [0; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.bytes[..self.len]) {
            Ok(text) => text,
            Err(_) => "",
        }
    }
}

impl Write for StackTextBuffer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let avail = self.bytes.len().saturating_sub(self.len);
        let copy_len = if src.len() < avail { src.len() } else { avail };
        let mut idx = 0;
        while idx < copy_len {
            self.bytes[self.len + idx] = src[idx];
            idx += 1;
        }
        self.len += copy_len;
        Ok(())
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000 >> 1));
    let mut idx = 0;
    while idx < 6 {
        guess = 0.5 * (guess + x / guess);
        idx += 1;
    }
    guess
}

fn measure_mono_rms(
    config: TapeHeadBumpConfig,
    freq_hz: f64,
    amplitude: f64,
    warmup_frames: usize,
    measure_frames: usize,
) -> f64 {
    let created = TapeHeadBumpAzimuthCrosstalkProcessor::new(config);
    assert!(created.is_ok(), "构建磁带磁头隆起处理器失败");
    let Ok(mut processor) = created else {
        return 0.0;
    };
    let omega = core::f64::consts::TAU * freq_hz / config.sample_rate_hz;
    let total = warmup_frames + measure_frames;
    let mut energy = 0.0;
    let mut frame = 0;
    while frame < total {
        let (sine, _) = sin_cos_f64(omega * (frame as f64));
        let input = sine * amplitude;
        let (out_l, _) = processor.process_frame(input, input);
        if frame >= warmup_frames {
            energy += out_l * out_l;
        }
        frame += 1;
    }
    sqrt_f64(energy / (measure_frames as f64))
}

#[test]
fn test_head_bump_frequency_shift_across_ips() {
    let sample_rate = 48_000.0;
    let speeds = [
        TapeSpeedIps::Ips7_5,
        TapeSpeedIps::Ips15,
        TapeSpeedIps::Ips30,
    ];
    assert!(
        speeds[0].default_head_bump_hz() < speeds[1].default_head_bump_hz(),
        "7.5 IPS 磁头低频隆起中心频率必须低于 15 IPS"
    );
    assert!(
        speeds[1].default_head_bump_hz() < speeds[2].default_head_bump_hz(),
        "15 IPS 磁头低频隆起中心频率必须低于 30 IPS"
    );

    let mut idx = 0;
    while idx < speeds.len() {
        let speed = speeds[idx];
        let mut cfg = TapeHeadBumpConfig::for_speed(sample_rate, speed);
        cfg.head_bump_gain_db = 6.0;
        cfg.crosstalk_db = -120.0;
        cfg.saturation_drive_db = 0.0;
        let bump_hz = speed.default_head_bump_hz();
        let rms_bump = measure_mono_rms(cfg, bump_hz, 0.05, 4_800, 9_600);
        let rms_ref = measure_mono_rms(cfg, 1_000.0, 0.05, 4_800, 9_600);
        let boost_db = db_from_linear(rms_bump / rms_ref);
        assert!(
            boost_db > 4.5 && boost_db < 7.5,
            "对应走带速度的磁头低频隆起频点增益应明显高于中频基准"
        );
        idx += 1;
    }
}

#[test]
fn test_gap_loss_high_frequency_rolloff() {
    let sample_rate = 48_000.0;
    let mut cfg_slow = TapeHeadBumpConfig::for_speed(sample_rate, TapeSpeedIps::Ips7_5);
    cfg_slow.head_bump_gain_db = 0.0;
    cfg_slow.crosstalk_db = -120.0;
    let mut cfg_fast = TapeHeadBumpConfig::for_speed(sample_rate, TapeSpeedIps::Ips30);
    cfg_fast.head_bump_gain_db = 0.0;
    cfg_fast.crosstalk_db = -120.0;

    let slow_mid = measure_mono_rms(cfg_slow, 1_000.0, 0.05, 2_400, 4_800);
    let slow_hi = measure_mono_rms(cfg_slow, 12_000.0, 0.05, 2_400, 4_800);
    let fast_mid = measure_mono_rms(cfg_fast, 1_000.0, 0.05, 2_400, 4_800);
    let fast_hi = measure_mono_rms(cfg_fast, 12_000.0, 0.05, 2_400, 4_800);

    let slow_drop_db = db_from_linear(slow_hi / slow_mid);
    let fast_drop_db = db_from_linear(fast_hi / fast_mid);
    assert!(
        slow_drop_db < fast_drop_db - 1.5,
        "7.5 IPS 走带速度下的磁头间隙高频滚降应显著大于 30 IPS"
    );
}

#[test]
fn test_azimuth_skew_phase_direction_and_zero_symmetry() {
    let sample_rate = 48_000.0;
    let freq_hz = 2_000.0;
    let omega = core::f64::consts::TAU * freq_hz / sample_rate;

    let measure_quadrature_sign = |skew_us: f64| -> (f64, f64) {
        let mut cfg = TapeHeadBumpConfig::for_speed(sample_rate, TapeSpeedIps::Ips15);
        cfg.head_bump_gain_db = 0.0;
        cfg.crosstalk_db = -120.0;
        cfg.azimuth_skew_us = skew_us;
        let created = TapeHeadBumpAzimuthCrosstalkProcessor::new(cfg);
        assert!(created.is_ok(), "构建方位角测试处理器失败");
        let Ok(mut processor) = created else {
            return (0.0, 0.0);
        };
        let mut diff_energy = 0.0;
        let mut cross_sin = 0.0;
        let mut prev_l = 0.0;
        let mut frame = 0;
        while frame < 4_800 {
            let (sine, _) = sin_cos_f64(omega * (frame as f64));
            let sample = sine * 0.05;
            let (out_l, out_r) = processor.process_frame(sample, sample);
            if frame >= 2_400 {
                let diff = out_l - out_r;
                diff_energy += diff * diff;
                let deriv_l = out_l - prev_l;
                cross_sin += deriv_l * out_r;
            }
            prev_l = out_l;
            frame += 1;
        }
        (diff_energy, cross_sin)
    };

    let (zero_diff, _) = measure_quadrature_sign(0.0);
    assert!(zero_diff < 1e-18, "零方位角偏移时左右声道输出必须完全同相");

    let (pos_diff, pos_cross) = measure_quadrature_sign(50.0);
    let (neg_diff, neg_cross) = measure_quadrature_sign(-50.0);
    assert!(pos_diff > 1e-3, "正方位角偏移必须产生明显的左右声道相位差");
    assert!(neg_diff > 1e-3, "负方位角偏移必须产生明显的左右声道相位差");
    assert!(
        pos_cross < 0.0 && neg_cross > 0.0,
        "正负方位角偏移对应的声道超前滞后方向必须相反"
    );
}

#[test]
fn test_crosstalk_isolation_and_frequency_dependence() {
    let sample_rate = 48_000.0;
    let measure_isolation_db = |crosstalk_db: f64, freq_hz: f64| -> (f64, f64) {
        let mut cfg = TapeHeadBumpConfig::for_speed(sample_rate, TapeSpeedIps::Ips15);
        cfg.head_bump_gain_db = 0.0;
        cfg.crosstalk_db = crosstalk_db;
        cfg.crosstalk_filter_hz = 1_000.0;
        let created = TapeHeadBumpAzimuthCrosstalkProcessor::new(cfg);
        assert!(created.is_ok(), "构建串扰测试处理器失败");
        let Ok(mut processor) = created else {
            return (0.0, 0.0);
        };
        let omega = core::f64::consts::TAU * freq_hz / sample_rate;
        let mut left_e = 0.0;
        let mut right_e = 0.0;
        let mut frame = 0;
        while frame < 9_600 {
            let (sine, _) = sin_cos_f64(omega * (frame as f64));
            let (out_l, out_r) = processor.process_frame(sine * 0.05, 0.0);
            if frame >= 4_800 {
                left_e += out_l * out_l;
                right_e += out_r * out_r;
            }
            frame += 1;
        }
        let ratio = sqrt_f64(right_e / left_e);
        (
            db_from_linear(ratio),
            processor.telemetry().peak_crosstalk_bleed,
        )
    };

    let (low_iso_db, low_bleed) = measure_isolation_db(-30.0, 150.0);
    let (high_iso_db, _) = measure_isolation_db(-30.0, 10_000.0);
    assert!(
        low_iso_db > -33.0 && low_iso_db < -27.0,
        "低频段相邻磁道串扰隔离度应与设定分贝值吻合"
    );
    assert!(
        high_iso_db < low_iso_db - 10.0,
        "高频段串扰渗透应低于低频段以符合磁道低通串扰特性"
    );
    assert!(low_bleed > 0.0, "实时遥测应记录到非零串扰峰值");

    let (muted_iso_db, muted_bleed) = measure_isolation_db(-120.0, 150.0);
    assert!(
        muted_iso_db <= -119.0 && muted_bleed == 0.0,
        "最小串扰电平设定下应实现完全声道隔离"
    );
}

#[test]
fn test_tape_saturation_soft_clipping_bounds_and_telemetry() {
    let mut cfg = TapeHeadBumpConfig::for_speed(48_000.0, TapeSpeedIps::Ips15);
    cfg.head_bump_gain_db = 0.0;
    cfg.crosstalk_db = -120.0;
    cfg.saturation_drive_db = 18.0;
    let created = TapeHeadBumpAzimuthCrosstalkProcessor::new(cfg);
    assert!(created.is_ok(), "构建饱和软削波测试处理器失败");
    let Ok(mut processor) = created else {
        return;
    };

    let omega = core::f64::consts::TAU * 440.0 / cfg.sample_rate_hz;
    let mut frame = 0;
    while frame < 2_400 {
        let (sine, _) = sin_cos_f64(omega * (frame as f64));
        let (out_l, out_r) = processor.process_frame(sine * 1.5, -sine * 1.5);
        assert!(
            out_l.is_finite() && out_r.is_finite(),
            "高激励饱和输出必须保持有限数值"
        );
        assert!(
            out_l > -1.0 && out_l < 1.0 && out_r > -1.0 && out_r < 1.0,
            "磁带软削波输出幅值必须严格限制在开区间 (-1.0, 1.0) 内"
        );
        frame += 1;
    }

    let telemetry = processor.telemetry();
    assert!(
        telemetry.peak_saturation_reduction_db > 6.0,
        "高激励条件下遥测必须记录显著的饱和压缩量"
    );
    assert_eq!(
        telemetry.processed_frames, 2_400,
        "已处理帧计数必须精确一致"
    );
}

#[test]
fn test_parameter_validation_and_chinese_diagnostics() {
    let mut bad_sr = TapeHeadBumpConfig::default();
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(
        TapeHeadBumpAzimuthCrosstalkProcessor::new(bad_sr).err(),
        Some(TapeHeadBumpError::InvalidSampleRate),
        "低于下限的采样率必须被拒绝"
    );

    let mut nan_gain = TapeHeadBumpConfig::default();
    nan_gain.head_bump_gain_db = f64::NAN;
    assert_eq!(
        TapeHeadBumpAzimuthCrosstalkProcessor::new(nan_gain).err(),
        Some(TapeHeadBumpError::InvalidHeadBumpGain),
        "非有限值磁头隆起增益必须被拒绝"
    );

    let mut bad_q = TapeHeadBumpConfig::default();
    bad_q.head_bump_q_scale = 5.0;
    assert_eq!(
        TapeHeadBumpAzimuthCrosstalkProcessor::new(bad_q).err(),
        Some(TapeHeadBumpError::InvalidHeadBumpQScale),
        "越界品质因数缩放系数必须被拒绝"
    );

    let mut bad_gap = TapeHeadBumpConfig::default();
    bad_gap.gap_loss_cutoff_scale = 0.1;
    assert_eq!(
        TapeHeadBumpAzimuthCrosstalkProcessor::new(bad_gap).err(),
        Some(TapeHeadBumpError::InvalidGapLossCutoffScale),
        "越界间隙损耗缩放系数必须被拒绝"
    );

    let mut bad_azimuth = TapeHeadBumpConfig::default();
    bad_azimuth.azimuth_skew_us = 300.0;
    assert_eq!(
        TapeHeadBumpAzimuthCrosstalkProcessor::new(bad_azimuth).err(),
        Some(TapeHeadBumpError::InvalidAzimuthSkew),
        "越界方位角时间偏移必须被拒绝"
    );

    let mut bad_ct = TapeHeadBumpConfig::default();
    bad_ct.crosstalk_db = -2.0;
    assert_eq!(
        TapeHeadBumpAzimuthCrosstalkProcessor::new(bad_ct).err(),
        Some(TapeHeadBumpError::InvalidCrosstalkDb),
        "越界串扰电平必须被拒绝"
    );

    let mut bad_ct_hz = TapeHeadBumpConfig::default();
    bad_ct_hz.sample_rate_hz = 16_000.0;
    bad_ct_hz.crosstalk_filter_hz = 9_000.0;
    assert_eq!(
        TapeHeadBumpAzimuthCrosstalkProcessor::new(bad_ct_hz).err(),
        Some(TapeHeadBumpError::InvalidCrosstalkFilterHz),
        "超过奈奎斯特频率的串扰截止频率必须被拒绝"
    );

    let mut bad_drive = TapeHeadBumpConfig::default();
    bad_drive.saturation_drive_db = -1.0;
    assert_eq!(
        TapeHeadBumpAzimuthCrosstalkProcessor::new(bad_drive).err(),
        Some(TapeHeadBumpError::InvalidSaturationDriveDb),
        "负值饱和激励增益必须被拒绝"
    );

    let created = TapeHeadBumpAzimuthCrosstalkProcessor::new(TapeHeadBumpConfig::default());
    assert!(created.is_ok(), "默认配置必须通过校验");
    if let Ok(mut processor) = created {
        let mut left = [0.1, 0.2];
        let mut right = [0.1];
        assert_eq!(
            processor.process_block(&mut left, &mut right),
            Err(TapeHeadBumpError::BlockLengthMismatch),
            "不等长声道缓冲区必须返回长度不一致错误"
        );
    }

    let mut buf = StackTextBuffer::new();
    let fmt_ok = write!(&mut buf, "{}", TapeHeadBumpError::InvalidAzimuthSkew).is_ok();
    assert!(fmt_ok, "格式化中文错误诊断信息失败");
    assert!(
        buf.as_str().contains("方位角时间偏移无效"),
        "错误诊断信息必须为简体中文描述"
    );
}

#[test]
fn test_non_finite_input_guard_and_recovery() {
    let created = TapeHeadBumpAzimuthCrosstalkProcessor::new(TapeHeadBumpConfig::default());
    assert!(created.is_ok(), "构建非有限值防护处理器失败");
    let Ok(mut processor) = created else {
        return;
    };

    let (l1, r1) = processor.process_frame(f64::NAN, 0.25);
    let (l2, r2) = processor.process_frame(f64::INFINITY, f64::NEG_INFINITY);
    let (l3, r3) = processor.process_frame(0.1, -0.1);

    assert!(
        l1.is_finite() && r1.is_finite() && l2.is_finite() && r2.is_finite(),
        "输入包含非有限值时输出必须保持有限且不污染滤波器状态"
    );
    assert!(
        l3.is_finite() && r3.is_finite(),
        "非有限值输入之后的正常音频帧必须恢复稳定输出"
    );
    assert_eq!(
        processor.telemetry().non_finite_input_count,
        3,
        "非有限值输入防护计数必须准确记录每个非法样本"
    );
}

#[test]
fn test_reset_restores_bit_identical_determinism() {
    let mut cfg = TapeHeadBumpConfig::for_speed(48_000.0, TapeSpeedIps::Ips7_5);
    cfg.azimuth_skew_us = 35.0;
    cfg.crosstalk_db = -36.0;
    cfg.saturation_drive_db = 6.0;

    let created = TapeHeadBumpAzimuthCrosstalkProcessor::new(cfg);
    assert!(created.is_ok(), "构建重置确定性测试处理器失败");
    let Ok(mut processor) = created else {
        return;
    };

    let mut first_left = [0.0; 128];
    let mut first_right = [0.0; 128];
    let mut second_left = [0.0; 128];
    let mut second_right = [0.0; 128];

    let mut idx = 0;
    while idx < 128 {
        let phase = (idx as f64) * 0.13;
        let (s, c) = sin_cos_f64(phase);
        first_left[idx] = s * 0.35;
        first_right[idx] = c * 0.25;
        second_left[idx] = s * 0.35;
        second_right[idx] = c * 0.25;
        idx += 1;
    }

    assert!(
        processor
            .process_block(&mut first_left, &mut first_right)
            .is_ok(),
        "首次立体声块处理必须成功"
    );
    processor.reset();
    assert_eq!(
        processor.telemetry().processed_frames,
        0,
        "状态重置后已处理帧数必须归零"
    );
    assert!(
        processor
            .process_block(&mut second_left, &mut second_right)
            .is_ok(),
        "重置后二次立体声块处理必须成功"
    );

    let mut check_idx = 0;
    while check_idx < 128 {
        assert_eq!(
            first_left[check_idx].to_bits(),
            second_left[check_idx].to_bits(),
            "重置后的左声道输出必须与首次运行逐比特一致"
        );
        assert_eq!(
            first_right[check_idx].to_bits(),
            second_right[check_idx].to_bits(),
            "重置后的右声道输出必须与首次运行逐比特一致"
        );
        check_idx += 1;
    }
}

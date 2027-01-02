use core::fmt::Write;

use super::{
    HaasCombGuardConfig, HaasCombGuardError, HaasSide, InterpolationMode,
    StereoHaasPrecedenceCombGuardDsp,
};

struct FixedString<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> FixedString<N> {
    const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.buf[..self.len]) {
            Ok(text) => text,
            Err(_) => "",
        }
    }
}

impl<const N: usize> Write for FixedString<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let remain = N.saturating_sub(self.len);
        let take = if bytes.len() < remain {
            bytes.len()
        } else {
            remain
        };
        let mut i = 0;
        while i < take {
            self.buf[self.len + i] = bytes[i];
            i += 1;
        }
        self.len += take;
        Ok(())
    }
}

fn sine_wave(freq_hz: f32, sample_rate_hz: f32, sample_idx: usize) -> f32 {
    let cycles = (freq_hz * (sample_idx as f32)) / sample_rate_hz;
    let frac = cycles - (cycles as i64 as f32);
    let mut x = frac * core::f32::consts::TAU;
    if x > core::f32::consts::PI {
        x -= core::f32::consts::TAU;
    } else if x < -core::f32::consts::PI {
        x += core::f32::consts::TAU;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let mut a = x * sign;
    if a > core::f32::consts::FRAC_PI_2 {
        a = core::f32::consts::PI - a;
    }
    let a2 = a * a;
    let poly = a
        * (1.0
            - a2 * ((1.0 / 6.0)
                - a2 * ((1.0 / 120.0) - a2 * ((1.0 / 5_040.0) - a2 * (1.0 / 362_880.0)))));
    poly * sign
}

fn make_dsp(config: HaasCombGuardConfig) -> StereoHaasPrecedenceCombGuardDsp {
    match StereoHaasPrecedenceCombGuardDsp::new(config) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "初始化哈斯梳状保护处理器失败: {}", err);
            loop {}
        }
    }
}

#[test]
fn test_exact_integer_and_fractional_delay_offset() {
    let config_int = HaasCombGuardConfig {
        sample_rate_hz: 48_000.0,
        delayed_side: HaasSide::Right,
        interpolation: InterpolationMode::Linear,
        delay_ms: 5.0,
        wet_mix: 1.0,
        haas_gain: 1.0,
        air_damping_amount: 0.0,
        low_bypass_enabled: false,
        comb_guard_strength: 0.0,
        ..HaasCombGuardConfig::default()
    };
    let mut dsp_int = make_dsp(config_int);
    let mut left = [0.0_f32; 320];
    let mut right = [0.0_f32; 320];
    left[0] = 1.0;
    right[0] = 1.0;

    let res = dsp_int.process_block(&mut left, &mut right);
    assert!(res.is_ok(), "整数采样延迟块处理应当成功");

    let mut peak_idx = 0usize;
    let mut peak_val = 0.0_f32;
    let mut idx = 0;
    while idx < right.len() {
        if right[idx].abs() > peak_val {
            peak_val = right[idx].abs();
            peak_idx = idx;
        }
        idx += 1;
    }
    assert_eq!(
        peak_idx, 240,
        "5.0 ms 在 48 kHz 下应精确对齐到第 240 个采样点"
    );
    assert!(
        (peak_val - 1.0).abs() < 1.0e-4,
        "无阻尼无护栏时脉冲幅度应保持 1.0"
    );

    let config_frac = HaasCombGuardConfig {
        delay_ms: 240.5 / 48.0,
        interpolation: InterpolationMode::Hermite,
        ..config_int
    };
    let mut dsp_frac = make_dsp(config_frac);
    let mut left_f = [0.0_f32; 320];
    let mut right_f = [0.0_f32; 320];
    left_f[0] = 1.0;
    right_f[0] = 1.0;
    let res_f = dsp_frac.process_block(&mut left_f, &mut right_f);
    assert!(res_f.is_ok(), "亚采样 Hermite 延迟块处理应当成功");
    assert!(
        (right_f[240] - right_f[241]).abs() < 1.0e-4 && right_f[240] > 0.5,
        "半采样偏移下相邻两采样点应对称分担主脉冲能量"
    );
}

#[test]
fn test_low_frequency_bypass_preserves_mono_phase() {
    let base = HaasCombGuardConfig {
        sample_rate_hz: 48_000.0,
        delayed_side: HaasSide::Right,
        interpolation: InterpolationMode::Hermite,
        delay_ms: 8.333_333,
        wet_mix: 1.0,
        haas_gain: 1.0,
        air_damping_amount: 0.0,
        low_bypass_enabled: true,
        low_bypass_hz: 260.0,
        comb_guard_strength: 0.0,
        ..HaasCombGuardConfig::default()
    };
    let mut dsp_bypass = make_dsp(base);
    let mut dsp_no_bypass = make_dsp(HaasCombGuardConfig {
        low_bypass_enabled: false,
        ..base
    });

    let mut l_bypass = [0.0_f32; 2048];
    let mut r_bypass = [0.0_f32; 2048];
    let mut l_nobypass = [0.0_f32; 2048];
    let mut r_nobypass = [0.0_f32; 2048];
    let mut i = 0;
    while i < 2048 {
        let s = sine_wave(60.0, 48_000.0, i);
        l_bypass[i] = s;
        r_bypass[i] = s;
        l_nobypass[i] = s;
        r_nobypass[i] = s;
        i += 1;
    }

    assert!(
        dsp_bypass
            .process_block(&mut l_bypass, &mut r_bypass)
            .is_ok(),
        "启用低频旁通时处理应成功"
    );
    assert!(
        dsp_no_bypass
            .process_block(&mut l_nobypass, &mut r_nobypass)
            .is_ok(),
        "关闭低频旁通时处理应成功"
    );

    let mut mono_bypass = 0.0_f32;
    let mut mono_nobypass = 0.0_f32;
    let mut j = 1024;
    while j < 2048 {
        let m1 = 0.5 * (l_bypass[j] + r_bypass[j]);
        let m2 = 0.5 * (l_nobypass[j] + r_nobypass[j]);
        mono_bypass += m1 * m1;
        mono_nobypass += m2 * m2;
        j += 1;
    }

    assert!(
        mono_bypass > mono_nobypass * 8.0,
        "开启低频旁通后 60 Hz 单声道叠加能量应显著高于未旁通状态，避免低频相位抵消"
    );
    assert!(
        dsp_bypass.last_telemetry().phase_correlation > 0.85,
        "开启低频旁通后低频信号左右声道相位相关性应保持在 0.85 以上"
    );
}

#[test]
fn test_comb_guard_triggers_and_mitigates_mono_cancellation() {
    let base = HaasCombGuardConfig {
        sample_rate_hz: 48_000.0,
        delayed_side: HaasSide::Right,
        interpolation: InterpolationMode::Hermite,
        delay_ms: 0.5,
        wet_mix: 1.0,
        haas_gain: 1.0,
        air_damping_amount: 0.0,
        low_bypass_enabled: true,
        low_bypass_hz: 120.0,
        comb_guard_threshold: 0.25,
        comb_guard_strength: 1.0,
        ..HaasCombGuardConfig::default()
    };
    let mut dsp_guarded = make_dsp(base);
    let mut dsp_unguarded = make_dsp(HaasCombGuardConfig {
        comb_guard_strength: 0.0,
        ..base
    });

    let mut l_g = [0.0_f32; 2048];
    let mut r_g = [0.0_f32; 2048];
    let mut l_u = [0.0_f32; 2048];
    let mut r_u = [0.0_f32; 2048];
    let mut i = 0;
    while i < 2048 {
        let s = sine_wave(1_000.0, 48_000.0, i);
        l_g[i] = s;
        r_g[i] = s;
        l_u[i] = s;
        r_u[i] = s;
        i += 1;
    }

    let tel_g = match dsp_guarded.process_block(&mut l_g, &mut r_g) {
        Ok(t) => t,
        Err(_) => {
            assert!(false, "启用梳状滤波保护时处理不应失败");
            return;
        }
    };
    assert!(
        dsp_unguarded.process_block(&mut l_u, &mut r_u).is_ok(),
        "关闭梳状滤波保护时处理不应失败"
    );

    let mut mono_g = 0.0_f32;
    let mut mono_u = 0.0_f32;
    let mut j = 1024;
    while j < 2048 {
        let mg = 0.5 * (l_g[j] + r_g[j]);
        let mu = 0.5 * (l_u[j] + r_u[j]);
        mono_g += mg * mg;
        mono_u += mu * mu;
        j += 1;
    }

    assert!(tel_g.comb_guard_engaged, "半周期反相梳状陷波时护栏必须触发");
    assert!(
        tel_g.comb_risk > 0.7,
        "反相叠加时梳状滤波风险评估应高于 0.7"
    );
    assert!(
        tel_g.comb_guard_gain < 0.4,
        "梳状护栏应显著衰减延迟声道增益"
    );
    assert!(
        tel_g.comb_guard_reduction_db > 6.0,
        "梳状护栏衰减量应大于 6 dB"
    );
    assert!(
        mono_g > mono_u * 4.0,
        "启用梳状滤波护栏后单声道叠加残余能量应显著高于未保护状态"
    );
}

#[test]
fn test_air_absorption_lowpass_damps_high_frequency() {
    let base = HaasCombGuardConfig {
        sample_rate_hz: 48_000.0,
        delayed_side: HaasSide::Left,
        interpolation: InterpolationMode::Hermite,
        delay_ms: 4.0,
        wet_mix: 1.0,
        haas_gain: 1.0,
        air_damping_hz: 1_500.0,
        air_damping_amount: 1.0,
        low_bypass_enabled: false,
        comb_guard_strength: 0.0,
        ..HaasCombGuardConfig::default()
    };
    let mut dsp_damped = make_dsp(base);
    let mut dsp_bright = make_dsp(HaasCombGuardConfig {
        air_damping_amount: 0.0,
        ..base
    });

    let mut l_d = [0.0_f32; 1024];
    let mut r_d = [0.0_f32; 1024];
    let mut l_b = [0.0_f32; 1024];
    let mut r_b = [0.0_f32; 1024];
    let mut i = 0;
    while i < 1024 {
        let s = sine_wave(8_000.0, 48_000.0, i);
        l_d[i] = s;
        r_d[i] = s;
        l_b[i] = s;
        r_b[i] = s;
        i += 1;
    }

    assert!(
        dsp_damped.process_block(&mut l_d, &mut r_d).is_ok(),
        "高频空气吸收阻尼处理应成功"
    );
    assert!(
        dsp_bright.process_block(&mut l_b, &mut r_b).is_ok(),
        "无阻尼对照处理应成功"
    );

    let mut e_damped = 0.0_f32;
    let mut e_bright = 0.0_f32;
    let mut j = 400;
    while j < 1024 {
        e_damped += l_d[j] * l_d[j];
        e_bright += l_b[j] * l_b[j];
        j += 1;
    }

    assert!(
        e_damped < e_bright * 0.15,
        "1500 Hz 空气吸收低通阻尼应对 8 kHz 延迟声道高频能量产生显著衰减"
    );
}

#[test]
fn test_parameter_smoothing_prevents_clicks_and_tracks_target() {
    let mut config = HaasCombGuardConfig {
        sample_rate_hz: 48_000.0,
        delay_ms: 2.0,
        wet_mix: 0.2,
        low_bypass_enabled: false,
        comb_guard_strength: 0.0,
        smoothing_ms: 15.0,
        ..HaasCombGuardConfig::default()
    };
    let mut dsp = make_dsp(config);

    let mut l1 = [0.5_f32; 256];
    let mut r1 = [0.5_f32; 256];
    assert!(
        dsp.process_block(&mut l1, &mut r1).is_ok(),
        "首段稳态块处理应成功"
    );

    config.delay_ms = 14.0;
    config.wet_mix = 1.0;
    assert!(
        dsp.update_config(config).is_ok(),
        "运行时更新合法参数应成功"
    );

    let mut l2 = [0.5_f32; 4096];
    let mut r2 = [0.5_f32; 4096];
    let tel = match dsp.process_block(&mut l2, &mut r2) {
        Ok(t) => t,
        Err(_) => {
            assert!(false, "参数平滑过渡段处理不应失败");
            return;
        }
    };

    let mut max_step = 0.0_f32;
    let mut i = 1;
    while i < r2.len() {
        let diff = (r2[i] - r2[i - 1]).abs();
        if diff > max_step {
            max_step = diff;
        }
        i += 1;
    }

    assert!(
        max_step < 0.05,
        "参数突变经平滑插值后相邻采样点差值应保持平滑无爆音"
    );
    assert!(
        (tel.effective_delay_ms - 14.0).abs() < 0.25,
        "平滑完成后有效延迟时间应收敛至目标 14.0 ms"
    );
}

#[test]
fn test_block_telemetry_stereo_widening_and_bounds() {
    let config = HaasCombGuardConfig {
        sample_rate_hz: 48_000.0,
        delayed_side: HaasSide::Right,
        delay_ms: 9.5,
        wet_mix: 1.0,
        haas_gain: 0.9,
        air_damping_hz: 8_000.0,
        air_damping_amount: 0.25,
        low_bypass_enabled: true,
        low_bypass_hz: 160.0,
        comb_guard_strength: 0.5,
        ..HaasCombGuardConfig::default()
    };
    let mut dsp = make_dsp(config);

    let mut left = [0.0_f32; 1024];
    let mut right = [0.0_f32; 1024];
    let mut i = 0;
    while i < 1024 {
        let s = 0.6 * sine_wave(700.0, 48_000.0, i) + 0.3 * sine_wave(1_900.0, 48_000.0, i);
        left[i] = s;
        right[i] = s;
        i += 1;
    }

    let tel = match dsp.process_block(&mut left, &mut right) {
        Ok(t) => t,
        Err(_) => {
            assert!(false, "遥测测试块处理不应失败");
            return;
        }
    };

    assert_eq!(tel.processed_frames, 1024, "遥测帧数应与输入块长度一致");
    assert!(
        tel.stereo_width > 0.1 && tel.stereo_width <= 1.0,
        "单声道输入经哈斯延迟后立体声宽度遥测应显著大于 0.1"
    );
    assert!(
        tel.mono_compatibility >= 0.0 && tel.mono_compatibility <= 1.0,
        "单声道兼容度遥测应处于合法归一化范围"
    );
    assert!(
        tel.phase_correlation >= -1.0 && tel.phase_correlation <= 1.0,
        "相位相关性遥测应处于 [-1.0, 1.0] 范围"
    );
    assert!(
        tel.peak_output > 0.1 && tel.peak_output < 2.0,
        "输出峰值遥测应在合理幅度区间"
    );
}

#[test]
fn test_zero_alloc_reset_restores_bit_exact_determinism() {
    let config = HaasCombGuardConfig::default();
    let mut dsp = make_dsp(config);

    let mut l_first = [0.0_f32; 512];
    let mut r_first = [0.0_f32; 512];
    let mut l_second = [0.0_f32; 512];
    let mut r_second = [0.0_f32; 512];
    let mut i = 0;
    while i < 512 {
        let s = 0.5 * sine_wave(440.0, 48_000.0, i) + 0.25 * sine_wave(2_300.0, 48_000.0, i);
        l_first[i] = s;
        r_first[i] = s;
        l_second[i] = s;
        r_second[i] = s;
        i += 1;
    }

    let tel1 = match dsp.process_block(&mut l_first, &mut r_first) {
        Ok(t) => t,
        Err(_) => {
            assert!(false, "首次处理不应失败");
            return;
        }
    };

    let (nan_l, nan_r) = dsp.process_frame(f32::NAN, f32::INFINITY);
    assert!(
        nan_l.is_finite() && nan_r.is_finite(),
        "非有限输入采样必须被安全净化且不污染状态"
    );

    dsp.reset();

    let tel2 = match dsp.process_block(&mut l_second, &mut r_second) {
        Ok(t) => t,
        Err(_) => {
            assert!(false, "复位后二次处理不应失败");
            return;
        }
    };

    assert_eq!(tel1, tel2, "零分配复位后块级遥测结果必须完全一致");
    let mut j = 0;
    while j < 512 {
        assert_eq!(
            l_first[j].to_bits(),
            l_second[j].to_bits(),
            "复位后左声道输出必须逐比特一致"
        );
        assert_eq!(
            r_first[j].to_bits(),
            r_second[j].to_bits(),
            "复位后右声道输出必须逐比特一致"
        );
        j += 1;
    }
}

#[test]
fn test_invalid_parameters_and_chinese_error_diagnostics() {
    let base = HaasCombGuardConfig::default();

    let bad_sr = HaasCombGuardConfig {
        sample_rate_hz: 4_000.0,
        ..base
    };
    assert_eq!(
        StereoHaasPrecedenceCombGuardDsp::new(bad_sr).err(),
        Some(HaasCombGuardError::InvalidSampleRate),
        "低于 8000 Hz 的采样率必须被拒绝"
    );

    let bad_delay_low = HaasCombGuardConfig {
        delay_ms: 0.05,
        ..base
    };
    assert_eq!(
        StereoHaasPrecedenceCombGuardDsp::new(bad_delay_low).err(),
        Some(HaasCombGuardError::InvalidDelayMs),
        "低于 0.1 ms 的延迟时间必须被拒绝"
    );

    let bad_delay_high = HaasCombGuardConfig {
        delay_ms: 40.0,
        ..base
    };
    assert_eq!(
        StereoHaasPrecedenceCombGuardDsp::new(bad_delay_high).err(),
        Some(HaasCombGuardError::InvalidDelayMs),
        "高于 35.0 ms 的延迟时间必须被拒绝"
    );

    let bad_air = HaasCombGuardConfig {
        air_damping_hz: 24_000.0,
        ..base
    };
    assert_eq!(
        StereoHaasPrecedenceCombGuardDsp::new(bad_air).err(),
        Some(HaasCombGuardError::InvalidAirDampingHz),
        "超出奈奎斯特安全上限的空气吸收截止频率必须被拒绝"
    );

    let bad_low = HaasCombGuardConfig {
        low_bypass_hz: 1_500.0,
        ..base
    };
    assert_eq!(
        StereoHaasPrecedenceCombGuardDsp::new(bad_low).err(),
        Some(HaasCombGuardError::InvalidLowBypassHz),
        "超出范围的低频旁通分频点必须被拒绝"
    );

    let bad_unit = HaasCombGuardConfig {
        comb_guard_strength: 1.2,
        ..base
    };
    assert_eq!(
        StereoHaasPrecedenceCombGuardDsp::new(bad_unit).err(),
        Some(HaasCombGuardError::InvalidUnitRange),
        "超出 [0.0, 1.0] 的归一化参数必须被拒绝"
    );

    let bad_smooth = HaasCombGuardConfig {
        smoothing_ms: f32::NAN,
        ..base
    };
    assert_eq!(
        StereoHaasPrecedenceCombGuardDsp::new(bad_smooth).err(),
        Some(HaasCombGuardError::InvalidSmoothingMs),
        "非有限平滑时间常数必须被拒绝"
    );

    let mut dsp = make_dsp(base);
    let mut empty_l: [f32; 0] = [];
    let mut empty_r: [f32; 0] = [];
    assert_eq!(
        dsp.process_block(&mut empty_l, &mut empty_r),
        Err(HaasCombGuardError::EmptyBlock),
        "空音频块必须返回错误"
    );

    let mut short_l = [0.0_f32; 4];
    let mut long_r = [0.0_f32; 8];
    assert_eq!(
        dsp.process_block(&mut short_l, &mut long_r),
        Err(HaasCombGuardError::ChannelLengthMismatch),
        "左右声道长度不一致必须返回错误"
    );

    let mut msg = FixedString::<128>::new();
    let _ = write!(&mut msg, "{}", HaasCombGuardError::InvalidDelayMs);
    assert!(
        msg.as_str().contains("哈斯延迟时间"),
        "错误诊断文本必须使用简体中文"
    );
}

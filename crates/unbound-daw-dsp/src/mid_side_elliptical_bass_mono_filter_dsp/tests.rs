use core::f64::consts::{FRAC_PI_2, PI};
use core::fmt::Write;

use super::{
    EllipticalBassMonoConfig, EllipticalBassMonoError, FilterSlope,
    MidSideEllipticalBassMonoFilter, decode_mid_side, encode_mid_side,
};

struct StackText {
    buf: [u8; 256],
    len: usize,
}

impl StackText {
    fn new() -> Self {
        Self {
            buf: [0; 256],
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

impl Write for StackText {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.buf.len().saturating_sub(self.len);
        let take = if bytes.len() < avail {
            bytes.len()
        } else {
            avail
        };
        self.buf[self.len..self.len + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        Ok(())
    }
}

fn sine_wave_sample(phase_rad: f64) -> f32 {
    let two_pi = 2.0 * PI;
    let turns = (phase_rad / two_pi) as i64;
    let mut x = phase_rad - (turns as f64) * two_pi;
    if x < 0.0 {
        x += two_pi;
    }
    let (sign, reduced) = if x <= FRAC_PI_2 {
        (1.0, x)
    } else if x <= PI {
        (1.0, PI - x)
    } else if x <= PI + FRAC_PI_2 {
        (-1.0, x - PI)
    } else {
        (-1.0, two_pi - x)
    };
    let u2 = reduced * reduced;
    let s = reduced
        * (1.0
            + u2 * (-1.0 / 6.0
                + u2 * (1.0 / 120.0
                    + u2 * (-1.0 / 5_040.0 + u2 * (1.0 / 362_880.0 - u2 / 39_916_800.0)))));
    (sign * s) as f32
}

fn build_filter(config: EllipticalBassMonoConfig) -> MidSideEllipticalBassMonoFilter {
    match MidSideEllipticalBassMonoFilter::new(config) {
        Ok(filter) => filter,
        Err(_) => {
            assert!(false, "合法配置创建滤波器失败");
            loop {}
        }
    }
}

#[test]
fn test_ms_matrix_roundtrip_and_zero_convergence_bypass() {
    let left_in = 0.72_f64;
    let right_in = -0.31_f64;
    let (mid, side) = encode_mid_side(left_in, right_in);
    let (left_out, right_out) = decode_mid_side(mid, side);
    assert!(
        (left_out - left_in).abs() < 1.0e-12,
        "中侧矩阵编解码左声道应精确还原"
    );
    assert!(
        (right_out - right_in).abs() < 1.0e-12,
        "中侧矩阵编解码右声道应精确还原"
    );

    let mut cfg = EllipticalBassMonoConfig::mastering_default(48_000.0);
    cfg.mono_convergence = 0.0;
    cfg.phase_align_mid = false;
    cfg.smoothing_ms = 0.0;
    let mut filter = build_filter(cfg);

    let mut left = [0.5_f32, -0.25, 0.8, -0.6];
    let mut right = [-0.4_f32, 0.75, 0.1, -0.2];
    let orig_l = left;
    let orig_r = right;
    let metrics = match filter.process_stereo_block(&mut left, &mut right) {
        Ok(m) => m,
        Err(_) => {
            assert!(false, "零收敛直通块处理不应失败");
            return;
        }
    };
    for i in 0..left.len() {
        assert!(
            (left[i] - orig_l[i]).abs() < 1.0e-6,
            "收敛比例为零且关闭全通对齐时左声道应保持不变"
        );
        assert!(
            (right[i] - orig_r[i]).abs() < 1.0e-6,
            "收敛比例为零且关闭全通对齐时右声道应保持不变"
        );
    }
    assert_eq!(metrics.processed_frames, 4, "统计帧数应等于输入块长度");
    assert!(
        metrics.side_attenuation_db.abs() < 1.0e-3,
        "零收敛直通时侧通道衰减分贝应接近零"
    );
}

#[test]
fn test_low_frequency_side_attenuation_across_slopes() {
    let sample_rate = 48_000.0_f32;
    let freq_hz = 40.0_f64;
    let cutoff_hz = 160.0_f32;
    let total_frames = 4096_usize;
    let settle_frames = 2048_usize;

    let slopes = [
        FilterSlope::Order1Db6,
        FilterSlope::Order2Db12,
        FilterSlope::Order4Db24,
    ];
    let mut out_side_rms_by_slope = [0.0_f32; 3];
    let mut convergence_by_slope = [0.0_f32; 3];

    for (idx, slope) in slopes.iter().enumerate() {
        let mut cfg = EllipticalBassMonoConfig::mastering_default(sample_rate);
        cfg.cutoff_hz = cutoff_hz;
        cfg.slope = *slope;
        cfg.smoothing_ms = 0.0;
        let mut filter = build_filter(cfg);

        let mut warm_l = [0.0_f32; 2048];
        let mut warm_r = [0.0_f32; 2048];
        for n in 0..settle_frames {
            let phase = 2.0 * PI * freq_hz * (n as f64) / (sample_rate as f64);
            let s = sine_wave_sample(phase);
            warm_l[n] = s;
            warm_r[n] = -s;
        }
        assert!(
            filter
                .process_stereo_block(&mut warm_l, &mut warm_r)
                .is_ok(),
            "预热块处理应成功"
        );

        let mut meas_l = [0.0_f32; 2048];
        let mut meas_r = [0.0_f32; 2048];
        for n in 0..(total_frames - settle_frames) {
            let phase = 2.0 * PI * freq_hz * ((settle_frames + n) as f64) / (sample_rate as f64);
            let s = sine_wave_sample(phase);
            meas_l[n] = s;
            meas_r[n] = -s;
        }
        let metrics = match filter.process_stereo_block(&mut meas_l, &mut meas_r) {
            Ok(m) => m,
            Err(_) => {
                assert!(false, "低频测量块处理应成功");
                return;
            }
        };
        out_side_rms_by_slope[idx] = metrics.output_side_rms;
        convergence_by_slope[idx] = metrics.bass_mono_convergence_ratio;
        assert!(
            metrics.side_attenuation_db > 10.0,
            "40Hz 侧通道能量在 160Hz 截止频率下应显著衰减"
        );
    }

    assert!(
        out_side_rms_by_slope[1] < out_side_rms_by_slope[0],
        "12dB/oct 二阶斜率低频侧通道残留应低于 6dB/oct 一阶斜率"
    );
    assert!(
        out_side_rms_by_slope[2] < out_side_rms_by_slope[1],
        "24dB/oct 四阶斜率低频侧通道残留应低于 12dB/oct 二阶斜率"
    );
    assert!(
        convergence_by_slope[2] > 0.90,
        "四阶椭圆低频单声道收敛度应超过 90%"
    );
}

#[test]
fn test_high_frequency_stereo_preservation() {
    let sample_rate = 48_000.0_f32;
    let freq_hz = 4_000.0_f64;
    let slopes = [
        FilterSlope::Order1Db6,
        FilterSlope::Order2Db12,
        FilterSlope::Order4Db24,
    ];

    for slope in slopes {
        let mut cfg = EllipticalBassMonoConfig::mastering_default(sample_rate);
        cfg.cutoff_hz = 120.0;
        cfg.slope = slope;
        cfg.smoothing_ms = 0.0;
        let mut filter = build_filter(cfg);

        let mut left = [0.0_f32; 1024];
        let mut right = [0.0_f32; 1024];
        for n in 0..1024 {
            let phase = 2.0 * PI * freq_hz * (n as f64) / (sample_rate as f64);
            let s = sine_wave_sample(phase);
            left[n] = s;
            right[n] = -s;
        }
        let metrics = match filter.process_stereo_block(&mut left, &mut right) {
            Ok(m) => m,
            Err(_) => {
                assert!(false, "高频保留测试块处理应成功");
                return;
            }
        };
        let preserve_ratio = metrics.output_side_rms / metrics.input_side_rms;
        assert!(
            preserve_ratio > 0.98 && preserve_ratio < 1.02,
            "4kHz 高频立体声侧通道能量应保持接近单位增益"
        );
    }
}

#[test]
fn test_mid_allpass_phase_alignment_prevents_transition_cancellation() {
    let sample_rate = 48_000.0_f32;
    let cutoff_hz = 120.0_f32;

    let mut cfg_aligned = EllipticalBassMonoConfig::mastering_default(sample_rate);
    cfg_aligned.cutoff_hz = cutoff_hz;
    cfg_aligned.slope = FilterSlope::Order4Db24;
    cfg_aligned.phase_align_mid = true;
    cfg_aligned.smoothing_ms = 0.0;

    let mut cfg_unaligned = cfg_aligned;
    cfg_unaligned.phase_align_mid = false;

    let mut filter_aligned = build_filter(cfg_aligned);
    let mut filter_unaligned = build_filter(cfg_unaligned);

    let mut aligned_left_sq = 0.0_f64;
    let mut unaligned_left_sq = 0.0_f64;
    let mut aligned_mid_sq = 0.0_f64;
    let mut input_mid_sq = 0.0_f64;

    for n in 0..4800 {
        let phase = 2.0 * PI * (cutoff_hz as f64) * (n as f64) / (sample_rate as f64);
        let sig = sine_wave_sample(phase);
        let (al, ar) = filter_aligned.process_sample(sig, 0.0);
        let (ul, _) = filter_unaligned.process_sample(sig, 0.0);

        if n >= 2400 {
            let (mid_a, _) = encode_mid_side(al as f64, ar as f64);
            let (mid_in, _) = encode_mid_side(sig as f64, 0.0);
            aligned_left_sq += (al as f64) * (al as f64);
            unaligned_left_sq += (ul as f64) * (ul as f64);
            aligned_mid_sq += mid_a * mid_a;
            input_mid_sq += mid_in * mid_in;
        }
    }

    assert!(
        aligned_left_sq > unaligned_left_sq * 2.5,
        "开启中通道全通相位对齐后，截止频率过渡带左声道能量应显著高于未对齐导致的反相抵消"
    );
    let mid_gain_ratio = aligned_mid_sq / input_mid_sq;
    assert!(
        mid_gain_ratio > 0.98 && mid_gain_ratio < 1.02,
        "中通道全通相位对齐应保持单位幅频响应"
    );
}

#[test]
fn test_convergence_smoothing_prevents_zipper_noise() {
    let mut cfg = EllipticalBassMonoConfig::mastering_default(48_000.0);
    cfg.cutoff_hz = 200.0;
    cfg.slope = FilterSlope::Order2Db12;
    cfg.phase_align_mid = false;
    cfg.mono_convergence = 0.0;
    cfg.smoothing_ms = 10.0;

    let mut filter = build_filter(cfg);
    for _ in 0..2048 {
        let _ = filter.process_sample(0.5, -0.5);
    }

    assert!(
        filter.set_mono_convergence(1.0).is_ok(),
        "更新低频单声道收敛比例应成功"
    );

    let mut prev_side = 0.5_f32;
    let mut max_step = 0.0_f32;
    for _ in 0..1024 {
        let (l, r) = filter.process_sample(0.5, -0.5);
        let side = 0.5 * (l - r);
        let step = (side - prev_side).abs();
        if step > max_step {
            max_step = step;
        }
        prev_side = side;
    }

    assert!(
        max_step < 0.01,
        "开启 10 毫秒平滑插值后，单采样步进变化应极小以消除拉链噪声"
    );
    assert!(
        prev_side.abs() < 0.1,
        "平滑收敛完成后直流侧通道分量应趋近于零"
    );
}

#[test]
fn test_non_finite_input_and_denormal_protection() {
    let mut cfg = EllipticalBassMonoConfig::mastering_default(48_000.0);
    cfg.smoothing_ms = 0.0;
    let mut filter = build_filter(cfg);

    let mut left = [
        f32::NAN,
        f32::INFINITY,
        1.0e-30_f32,
        0.0_f32,
        0.25_f32,
        0.25_f32,
    ];
    let mut right = [
        0.1_f32,
        f32::NEG_INFINITY,
        -1.0e-30_f32,
        0.0_f32,
        0.25_f32,
        0.25_f32,
    ];
    let metrics = match filter.process_stereo_block(&mut left, &mut right) {
        Ok(m) => m,
        Err(_) => {
            assert!(false, "包含非有限采样的缓冲区应被安全净化而非报错");
            return;
        }
    };

    assert_eq!(
        metrics.non_finite_sanitized_count, 3,
        "应精确统计 3 个非有限输入采样"
    );
    for i in 0..left.len() {
        assert!(left[i].is_finite(), "输出左声道采样必须全部为有限值");
        assert!(right[i].is_finite(), "输出右声道采样必须全部为有限值");
    }

    let mut silence_l = [0.0_f32; 256];
    let mut silence_r = [0.0_f32; 256];
    for _ in 0..32 {
        silence_l.fill(0.0);
        silence_r.fill(0.0);
        assert!(
            filter
                .process_stereo_block(&mut silence_l, &mut silence_r)
                .is_ok(),
            "静音段反非正规数冲洗应正常完成"
        );
    }
    assert!(
        silence_l[255] == 0.0 && silence_r[255] == 0.0,
        "长静音段尾端应通过反非正规数保护彻底归零"
    );
}

#[test]
fn test_parameter_validation_and_chinese_error_messages() {
    let mut bad_sr = EllipticalBassMonoConfig::mastering_default(48_000.0);
    bad_sr.sample_rate_hz = 1_000.0;
    let err_sr = MidSideEllipticalBassMonoFilter::new(bad_sr);
    assert!(
        matches!(
            err_sr,
            Err(EllipticalBassMonoError::InvalidSampleRate { .. })
        ),
        "过低采样率应返回采样率无效错误"
    );

    let mut bad_cut = EllipticalBassMonoConfig::mastering_default(48_000.0);
    bad_cut.cutoff_hz = 25_000.0;
    let err_cut = MidSideEllipticalBassMonoFilter::new(bad_cut);
    assert!(
        matches!(
            err_cut,
            Err(EllipticalBassMonoError::InvalidCutoffFrequency { .. })
        ),
        "超过安全奈奎斯特比例的截止频率应返回截止频率无效错误"
    );

    let mut bad_conv = EllipticalBassMonoConfig::mastering_default(48_000.0);
    bad_conv.mono_convergence = 1.5;
    let err_conv = MidSideEllipticalBassMonoFilter::new(bad_conv);
    assert!(
        matches!(
            err_conv,
            Err(EllipticalBassMonoError::InvalidConvergenceRatio { .. })
        ),
        "超出范围的收敛比例应返回收敛比例无效错误"
    );

    let mut bad_smooth = EllipticalBassMonoConfig::mastering_default(48_000.0);
    bad_smooth.smoothing_ms = -5.0;
    let err_smooth = MidSideEllipticalBassMonoFilter::new(bad_smooth);
    assert!(
        matches!(
            err_smooth,
            Err(EllipticalBassMonoError::InvalidSmoothingTime { .. })
        ),
        "负平滑时间应返回平滑时间无效错误"
    );

    let mut filter = build_filter(EllipticalBassMonoConfig::mastering_default(48_000.0));
    let mut l_buf = [0.0_f32; 8];
    let mut r_buf = [0.0_f32; 4];
    let err_len = filter.process_stereo_block(&mut l_buf, &mut r_buf);
    match err_len {
        Err(err) => {
            assert!(
                matches!(
                    err,
                    EllipticalBassMonoError::BufferLengthMismatch {
                        left_len: 8,
                        right_len: 4
                    }
                ),
                "长度不一致缓冲区应返回长度不匹配错误"
            );
            let mut text = StackText::new();
            assert!(write!(text, "{err}").is_ok(), "错误格式化写入应成功");
            assert!(
                text.as_str().contains("左右声道缓冲区长度不一致"),
                "错误文案必须为简体中文"
            );
        }
        Ok(_) => assert!(false, "左右声道长度不一致时必须返回错误"),
    }
}

#[test]
fn test_block_correlation_metrics_and_deterministic_reset() {
    let mut cfg = EllipticalBassMonoConfig::mastering_default(48_000.0);
    cfg.cutoff_hz = 180.0;
    cfg.slope = FilterSlope::Order4Db24;
    cfg.smoothing_ms = 0.0;

    let mut filter = build_filter(cfg);
    let mut mono_l = [0.0_f32; 512];
    let mut mono_r = [0.0_f32; 512];
    for n in 0..512 {
        let s = sine_wave_sample(2.0 * PI * 100.0 * (n as f64) / 48_000.0);
        mono_l[n] = s;
        mono_r[n] = s;
    }
    let m1 = match filter.process_stereo_block(&mut mono_l, &mut mono_r) {
        Ok(m) => m,
        Err(_) => {
            assert!(false, "单声道块处理应成功");
            return;
        }
    };
    assert!(
        m1.stereo_correlation > 0.999,
        "同相单声道信号的相关性统计应接近正一"
    );

    let mut stereo_l_first = [0.0_f32; 256];
    let mut stereo_r_first = [0.0_f32; 256];
    for n in 0..256 {
        let low = sine_wave_sample(2.0 * PI * 50.0 * (n as f64) / 48_000.0);
        let high = sine_wave_sample(2.0 * PI * 2_000.0 * (n as f64) / 48_000.0);
        stereo_l_first[n] = low + 0.5 * high;
        stereo_r_first[n] = -low + 0.5 * high;
    }
    let mut stereo_l_second = stereo_l_first;
    let mut stereo_r_second = stereo_r_first;

    filter.reset();
    assert!(
        filter
            .process_stereo_block(&mut stereo_l_first, &mut stereo_r_first)
            .is_ok(),
        "首次重置后处理应成功"
    );

    filter.reset();
    assert!(
        filter
            .process_stereo_block(&mut stereo_l_second, &mut stereo_r_second)
            .is_ok(),
        "二次重置后处理应成功"
    );

    for i in 0..256 {
        assert_eq!(
            stereo_l_first[i].to_bits(),
            stereo_l_second[i].to_bits(),
            "重置后相同输入应产生按位一致的左声道输出"
        );
        assert_eq!(
            stereo_r_first[i].to_bits(),
            stereo_r_second[i].to_bits(),
            "重置后相同输入应产生按位一致的右声道输出"
        );
    }
}

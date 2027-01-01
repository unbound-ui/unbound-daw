use core::f64::consts::PI;
use core::fmt::Write;

use super::{
    ExciterHarmonicMode, SpectralTiltAirExciterConfig, SpectralTiltAirExciterError,
    SpectralTiltAirExciterMono, SpectralTiltAirExciterStereo, TiltTopology, abs_f64,
    flush_denormal, linear_to_db, sanitize_sample, sin_cos_f64, sqrt_f64,
};

struct FixedTextBuf {
    data: [u8; 256],
    len: usize,
}

impl FixedTextBuf {
    fn new() -> Self {
        Self {
            data: [0; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.data[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for FixedTextBuf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.data.len().saturating_sub(self.len);
        let take = if bytes.len() < avail {
            bytes.len()
        } else {
            avail
        };
        let mut i = 0;
        while i < take {
            self.data[self.len + i] = bytes[i];
            i += 1;
        }
        self.len += take;
        Ok(())
    }
}

fn measure_steady_sine_gain_db(
    dsp: &mut SpectralTiltAirExciterMono,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> f64 {
    dsp.reset();
    let warmup = 4_096_usize;
    let measure = 4_096_usize;
    let amp = 0.25;
    let w = 2.0 * PI * freq_hz / sample_rate_hz;
    let mut in_sq = 0.0;
    let mut out_sq = 0.0;

    let mut n = 0;
    while n < warmup + measure {
        let (s, _) = sin_cos_f64(w * (n as f64));
        let x = amp * s;
        let y = dsp.process_sample(x);
        if n >= warmup {
            in_sq += x * x;
            out_sq += y * y;
        }
        n += 1;
    }

    let ratio = sqrt_f64(out_sq / in_sq);
    linear_to_db(ratio)
}

fn measure_harmonic_magnitude(samples: &[f64], target_freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let w = 2.0 * PI * target_freq_hz / sample_rate_hz;
    let mut re = 0.0;
    let mut im = 0.0;
    let mut i = 0;
    while i < samples.len() {
        let (s, c) = sin_cos_f64(w * (i as f64));
        re += samples[i] * c;
        im -= samples[i] * s;
        i += 1;
    }
    let n = samples.len() as f64;
    2.0 * sqrt_f64(re * re + im * im) / n
}

#[test]
fn tilt_pivot_gain_stays_zero_db_for_both_topologies() {
    let sr = 48_000.0;
    let pivots = [650.0, 1_000.0, 2_400.0];
    let topologies = [TiltTopology::FirstOrder, TiltTopology::SecondOrder];

    for topology in topologies {
        for pivot in pivots {
            let cfg = SpectralTiltAirExciterConfig {
                sample_rate_hz: sr,
                tilt_gain_db: 6.0,
                pivot_hz: pivot,
                tilt_topology: topology,
                auto_loudness_comp: false,
                ..SpectralTiltAirExciterConfig::default()
            };
            let mut dsp = match SpectralTiltAirExciterMono::new(cfg) {
                Ok(v) => v,
                Err(_) => {
                    assert!(false, "创建有效频谱倾斜处理器不应失败");
                    return;
                }
            };
            let analytic = dsp.tilt_magnitude_db(pivot);
            assert!(abs_f64(analytic) < 0.01, "支点解析增益偏离零分贝过大");
            let measured = measure_steady_sine_gain_db(&mut dsp, pivot, sr);
            assert!(
                abs_f64(measured) < 0.05,
                "支点稳态正弦测量增益偏离零分贝过大"
            );
        }
    }
}

#[test]
fn tilt_positive_and_negative_slopes_are_symmetric() {
    let sr = 48_000.0;
    let pivot = 1_000.0;
    let topologies = [TiltTopology::FirstOrder, TiltTopology::SecondOrder];
    let probes = [120.0, 300.0, 3_500.0, 8_000.0];

    for topology in topologies {
        let pos_cfg = SpectralTiltAirExciterConfig {
            sample_rate_hz: sr,
            tilt_gain_db: 6.0,
            pivot_hz: pivot,
            tilt_topology: topology,
            auto_loudness_comp: false,
            ..SpectralTiltAirExciterConfig::default()
        };
        let neg_cfg = SpectralTiltAirExciterConfig {
            tilt_gain_db: -6.0,
            ..pos_cfg
        };
        let mut pos_dsp = match SpectralTiltAirExciterMono::new(pos_cfg) {
            Ok(v) => v,
            Err(_) => {
                assert!(false, "创建正斜率处理器失败");
                return;
            }
        };
        let mut neg_dsp = match SpectralTiltAirExciterMono::new(neg_cfg) {
            Ok(v) => v,
            Err(_) => {
                assert!(false, "创建负斜率处理器失败");
                return;
            }
        };

        let pos_low = pos_dsp.tilt_magnitude_db(120.0);
        let pos_high = pos_dsp.tilt_magnitude_db(8_000.0);
        assert!(pos_low < -1.5, "正倾斜在低频端应衰减");
        assert!(pos_high > 1.5, "正倾斜在高频端应提升");

        for freq in probes {
            let g_pos = pos_dsp.tilt_magnitude_db(freq);
            let g_neg = neg_dsp.tilt_magnitude_db(freq);
            assert!(
                abs_f64(g_pos + g_neg) < 0.01,
                "正负频谱倾斜在解析幅频响应上必须严格对称"
            );
            let m_pos = measure_steady_sine_gain_db(&mut pos_dsp, freq, sr);
            let m_neg = measure_steady_sine_gain_db(&mut neg_dsp, freq, sr);
            assert!(
                abs_f64(m_pos + m_neg) < 0.08,
                "正负频谱倾斜在时域稳态增益上必须对称"
            );
        }
    }
}

#[test]
fn air_shelf_clamps_frequency_safely_against_nyquist_and_boosts_highs() {
    let cfg_96k = SpectralTiltAirExciterConfig {
        sample_rate_hz: 96_000.0,
        air_freq_hz: 24_000.0,
        air_gain_db: 6.0,
        auto_loudness_comp: false,
        ..SpectralTiltAirExciterConfig::default()
    };
    let dsp_96k = match SpectralTiltAirExciterMono::new(cfg_96k) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "高采样率空气感处理器初始化失败");
            return;
        }
    };
    let eff_96k = dsp_96k.effective_frequencies();
    assert!(
        abs_f64(eff_96k.air_freq_hz - 24_000.0) < 1.0,
        "高采样率下空气感频率应支持达到两万四千赫兹"
    );
    let high_boost = dsp_96k.air_shelf_magnitude_db(30_000.0);
    let low_change = dsp_96k.air_shelf_magnitude_db(200.0);
    assert!(high_boost > 4.0, "空气感搁架应明显提升高频频段");
    assert!(abs_f64(low_change) < 0.15, "空气感搁架不应显著扰动低频频段");

    let cfg_44k = SpectralTiltAirExciterConfig {
        sample_rate_hz: 44_100.0,
        air_freq_hz: 24_000.0,
        air_gain_db: 8.0,
        auto_loudness_comp: false,
        ..SpectralTiltAirExciterConfig::default()
    };
    let mut dsp_44k = match SpectralTiltAirExciterMono::new(cfg_44k) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "标准采样率空气感处理器初始化失败");
            return;
        }
    };
    let eff_44k = dsp_44k.effective_frequencies();
    assert!(
        eff_44k.air_freq_hz <= 44_100.0 * 0.45 + 1.0e-6,
        "空气感频率必须钳位在奈奎斯特安全上限以内"
    );

    let measured = measure_steady_sine_gain_db(&mut dsp_44k, eff_44k.air_freq_hz, 44_100.0);
    assert!(
        measured.is_finite() && measured > 3.0,
        "钳位后的空气感滤波器应稳定工作并在拐点处提供预期提升"
    );

    let cfg_low_sr = SpectralTiltAirExciterConfig {
        sample_rate_hz: 16_000.0,
        pivot_hz: 12_000.0,
        air_freq_hz: 22_000.0,
        exciter_highpass_hz: 15_000.0,
        ..SpectralTiltAirExciterConfig::default()
    };
    let dsp_low_sr = match SpectralTiltAirExciterMono::new(cfg_low_sr) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "低采样率边界钳位初始化失败");
            return;
        }
    };
    let eff_low = dsp_low_sr.effective_frequencies();
    assert!(
        eff_low.pivot_hz < eff_low.nyquist_hz,
        "支点频率必须低于奈奎斯特频率"
    );
    assert!(
        eff_low.air_freq_hz < eff_low.nyquist_hz,
        "空气感频率必须低于奈奎斯特频率"
    );
    assert!(
        eff_low.exciter_highpass_hz < eff_low.nyquist_hz,
        "激励器高通频率必须低于奈奎斯特频率"
    );
}

#[test]
fn harmonic_exciter_produces_even_and_odd_high_frequency_harmonics_without_dc() {
    let sr = 96_000.0;
    let f0 = 4_000.0;
    let warmup = 4_096_usize;
    let window = 2_400_usize;

    let run_mode = |mode: ExciterHarmonicMode, asym: f64| -> (f64, f64, f64) {
        let cfg = SpectralTiltAirExciterConfig {
            sample_rate_hz: sr,
            exciter_drive: 0.9,
            exciter_mix: 0.8,
            exciter_highpass_hz: 2_000.0,
            exciter_asymmetry: asym,
            exciter_mode: mode,
            auto_loudness_comp: false,
            ..SpectralTiltAirExciterConfig::default()
        };
        let mut dsp = match SpectralTiltAirExciterMono::new(cfg) {
            Ok(v) => v,
            Err(_) => {
                assert!(false, "激励器初始化失败");
                return (0.0, 0.0, 0.0);
            }
        };
        let w = 2.0 * PI * f0 / sr;
        let mut captured = [0.0_f64; 2_400];
        let mut dc_sum = 0.0;
        let mut n = 0;
        while n < warmup + window {
            let (s, _) = sin_cos_f64(w * (n as f64));
            let y = dsp.process_sample(0.6 * s);
            if n >= warmup {
                captured[n - warmup] = y;
                dc_sum += y;
            }
            n += 1;
        }
        let h2 = measure_harmonic_magnitude(&captured, 2.0 * f0, sr);
        let h3 = measure_harmonic_magnitude(&captured, 3.0 * f0, sr);
        let dc_avg = abs_f64(dc_sum / (window as f64));
        (h2, h3, dc_avg)
    };

    let (even_h2, even_h3, even_dc) = run_mode(ExciterHarmonicMode::EvenWarmth, 0.85);
    let (odd_h2, odd_h3, odd_dc) = run_mode(ExciterHarmonicMode::OddPresence, 0.85);

    assert!(even_h2 > 0.01, "偶次激励模式应产生显著二次谐波");
    assert!(even_h3 > 0.005, "偶次激励模式软饱和应伴随三次谐波");
    assert!(
        even_dc < 1.0e-3,
        "高通隔直后偶次激励支路不应残留明显直流偏置"
    );

    assert!(odd_h3 > 0.01, "奇次激励模式应产生显著三次谐波");
    assert!(odd_h2 < 1.0e-4, "奇次激励模式不应产生明显偶次谐波");
    assert!(odd_dc < 1.0e-4, "奇次激励模式不应产生直流偏置");
}

#[test]
fn silence_has_zero_drift_under_extreme_settings() {
    let cfg = SpectralTiltAirExciterConfig {
        sample_rate_hz: 48_000.0,
        tilt_gain_db: 12.0,
        pivot_hz: 1_200.0,
        air_freq_hz: 18_000.0,
        air_gain_db: 12.0,
        exciter_drive: 1.0,
        exciter_mix: 1.0,
        exciter_asymmetry: 1.0,
        exciter_mode: ExciterHarmonicMode::EvenWarmth,
        auto_loudness_comp: true,
        wet_mix: 1.0,
        output_trim_db: 6.0,
        ..SpectralTiltAirExciterConfig::default()
    };
    let mut stereo = match SpectralTiltAirExciterStereo::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "极限参数立体声处理器初始化失败");
            return;
        }
    };
    let mut i = 0;
    while i < 8_192 {
        let (l, r) = stereo.process_frame(0.0, 0.0);
        assert!(l == 0.0 && r == 0.0, "静音输入必须保持严格零漂移");
        i += 1;
    }
}

#[test]
fn nan_inf_and_denormal_samples_are_sanitized() {
    assert!(sanitize_sample(f64::NAN) == 0.0, "非数值输入必须净化为零");
    assert!(
        sanitize_sample(f64::INFINITY) == 0.0,
        "正无穷输入必须净化为零"
    );
    assert!(
        sanitize_sample(f64::NEG_INFINITY) == 0.0,
        "负无穷输入必须净化为零"
    );
    assert!(flush_denormal(1.0e-310) == 0.0, "次正规数必须被冲洗为零");

    let cfg = SpectralTiltAirExciterConfig {
        tilt_gain_db: 4.0,
        air_gain_db: 4.0,
        exciter_drive: 0.7,
        exciter_mix: 0.5,
        ..SpectralTiltAirExciterConfig::default()
    };
    let mut dsp = match SpectralTiltAirExciterMono::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "净化测试处理器初始化失败");
            return;
        }
    };

    let mut block = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e-310,
        -1.0e-310,
        0.25,
        -0.25,
        0.1,
    ];
    dsp.process_block(&mut block);
    for sample in block {
        assert!(sample.is_finite(), "处理后的输出必须全部为有限数值");
    }
}

#[test]
fn wet_mix_and_auto_loudness_compensation_behave_as_expected() {
    let base = SpectralTiltAirExciterConfig {
        sample_rate_hz: 48_000.0,
        tilt_gain_db: 6.0,
        air_gain_db: 6.0,
        exciter_drive: 0.8,
        exciter_mix: 0.6,
        auto_loudness_comp: false,
        wet_mix: 0.0,
        output_trim_db: 0.0,
        ..SpectralTiltAirExciterConfig::default()
    };
    let mut dry_only = match SpectralTiltAirExciterMono::new(base) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "纯干声处理器初始化失败");
            return;
        }
    };
    let mut n = 0;
    while n < 128 {
        let x = ((n as f64) * 0.13) - 0.5;
        let y = dry_only.process_sample(x);
        assert!(
            abs_f64(y - x) < 1.0e-12,
            "干湿比例为零时输出必须严格等于干声"
        );
        n += 1;
    }

    let mut uncomp = match SpectralTiltAirExciterMono::new(SpectralTiltAirExciterConfig {
        wet_mix: 1.0,
        auto_loudness_comp: false,
        ..base
    }) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "无补偿处理器初始化失败");
            return;
        }
    };
    let mut comp = match SpectralTiltAirExciterMono::new(SpectralTiltAirExciterConfig {
        wet_mix: 1.0,
        auto_loudness_comp: true,
        ..base
    }) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "自动响度补偿处理器初始化失败");
            return;
        }
    };
    assert!(
        comp.estimated_loudness_comp_db() < -1.0,
        "开启正增益与激励时自动响度补偿应给出负补偿分贝"
    );
    let g_uncomp = measure_steady_sine_gain_db(&mut uncomp, 1_000.0, 48_000.0);
    let g_comp = measure_steady_sine_gain_db(&mut comp, 1_000.0, 48_000.0);
    assert!(
        g_comp < g_uncomp - 1.0,
        "开启自动响度补偿后稳态输出电平应低于未补偿输出"
    );
}

#[test]
fn invalid_configs_and_mismatched_stereo_buffers_return_chinese_errors() {
    let bad_sr = SpectralTiltAirExciterConfig {
        sample_rate_hz: 0.0,
        ..SpectralTiltAirExciterConfig::default()
    };
    let err_sr = match SpectralTiltAirExciterMono::new(bad_sr) {
        Ok(_) => {
            assert!(false, "零采样率必须报错");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(err_sr, SpectralTiltAirExciterError::InvalidSampleRate);

    let bad_wet = SpectralTiltAirExciterConfig {
        wet_mix: 1.5,
        ..SpectralTiltAirExciterConfig::default()
    };
    let err_wet = match SpectralTiltAirExciterMono::new(bad_wet) {
        Ok(_) => {
            assert!(false, "越界干湿比例必须报错");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(err_wet, SpectralTiltAirExciterError::InvalidWetMix);

    let mut stereo = match SpectralTiltAirExciterStereo::new(SpectralTiltAirExciterConfig::default())
    {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "默认立体声处理器初始化失败");
            return;
        }
    };
    let mut left = [0.0_f64; 4];
    let mut right = [0.0_f64; 3];
    let err_len = match stereo.process_block(&mut left, &mut right) {
        Ok(_) => {
            assert!(false, "声道长度不一致必须报错");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(err_len, SpectralTiltAirExciterError::ChannelLengthMismatch);

    let all_errors = [
        SpectralTiltAirExciterError::InvalidSampleRate,
        SpectralTiltAirExciterError::InvalidTiltGainDb,
        SpectralTiltAirExciterError::InvalidPivotHz,
        SpectralTiltAirExciterError::InvalidAirGainDb,
        SpectralTiltAirExciterError::InvalidAirFreqHz,
        SpectralTiltAirExciterError::InvalidAirSlope,
        SpectralTiltAirExciterError::InvalidExciterDrive,
        SpectralTiltAirExciterError::InvalidExciterMix,
        SpectralTiltAirExciterError::InvalidExciterHighpassHz,
        SpectralTiltAirExciterError::InvalidExciterAsymmetry,
        SpectralTiltAirExciterError::InvalidWetMix,
        SpectralTiltAirExciterError::InvalidOutputTrimDb,
        SpectralTiltAirExciterError::ChannelLengthMismatch,
    ];
    for err in all_errors {
        let mut buf = FixedTextBuf::new();
        let _ = write!(&mut buf, "{err}");
        let msg = buf.as_str();
        assert!(!msg.is_empty(), "错误消息不能为空");
        let has_chinese = msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
        assert!(has_chinese, "所有错误消息必须包含简体中文说明");
    }
}

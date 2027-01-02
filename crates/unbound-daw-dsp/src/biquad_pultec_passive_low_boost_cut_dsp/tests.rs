use core::f64::consts::TAU;
use core::fmt::Write;

use super::{
    PultecError, PultecHighAttenFreq, PultecHighBoostFreq, PultecLowFreq, PultecParams,
    PultecPassiveEq, PultecStereoEq, abs_f64, log10_f64, sin_cos_f64, sqrt_f64,
};

struct FixedBuf {
    data: [u8; 256],
    len: usize,
}

impl FixedBuf {
    fn new() -> Self {
        Self {
            data: [0u8; 256],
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

impl Write for FixedBuf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.data.len().saturating_sub(self.len);
        let take = if bytes.len() < avail {
            bytes.len()
        } else {
            avail
        };
        self.data[self.len..self.len + take].copy_from_slice(&bytes[..take]);
        self.len += take;
        Ok(())
    }
}

fn measure_sine_gain_db(eq: &mut PultecPassiveEq, freq_hz: f64) -> f64 {
    eq.reset_state();
    let sr = eq.sample_rate();
    let warmup = 4_800usize;
    let measure = 9_600usize;
    let mut in_sq = 0.0;
    let mut out_sq = 0.0;
    let mut idx = 0usize;
    while idx < warmup + measure {
        let phase = TAU * freq_hz * (idx as f64) / sr;
        let (s, _) = sin_cos_f64(phase);
        let x = 0.25 * s;
        let y = eq.process_sample(x);
        if idx >= warmup {
            in_sq += x * x;
            out_sq += y * y;
        }
        idx += 1;
    }
    let ratio = sqrt_f64((out_sq / in_sq.max(1.0e-24)).max(1.0e-24));
    20.0 * log10_f64(ratio)
}

#[test]
fn test_bypass_flat_response_and_unity_signal() {
    let mut params = PultecParams::default();
    params.low_boost = 7.0;
    params.low_atten = 5.0;
    params.high_boost = 6.0;
    params.high_atten = 4.0;
    params.bypass = true;

    let Ok(mut eq) = PultecPassiveEq::new(48_000.0, params) else {
        assert!(false, "直通模式下初始化均衡器失败");
        return;
    };

    let freqs = [20.0, 60.0, 200.0, 1_000.0, 8_000.0, 16_000.0];
    let mut resp = [0.0; 6];
    let Ok(count) = eq.sample_frequency_response(&freqs, &mut resp) else {
        assert!(false, "直通模式采样频响失败");
        return;
    };
    assert_eq!(count, 6, "直通模式频响采样点数不匹配");
    for &db in &resp {
        assert!(
            abs_f64(db) < 1.0e-9,
            "直通模式频响必须严格平坦，当前为 {db} 分贝"
        );
    }

    let measured = measure_sine_gain_db(&mut eq, 1_000.0);
    assert!(
        abs_f64(measured) < 1.0e-6,
        "直通模式时域正弦增益应为 0 分贝，实测为 {measured} 分贝"
    );

    let flat_params = PultecParams::default();
    let Ok(flat_eq) = PultecPassiveEq::new(48_000.0, flat_params) else {
        assert!(false, "零旋钮初始化均衡器失败");
        return;
    };
    for &f in &freqs {
        let Ok(db) = flat_eq.evaluate_magnitude_db(f) else {
            assert!(false, "零旋钮评估频响失败");
            return;
        };
        assert!(
            abs_f64(db) < 1.0e-6,
            "零旋钮状态在 {f} 赫兹处应为平坦响应，当前为 {db} 分贝"
        );
    }
}

#[test]
fn test_pultec_trick_low_boost_and_low_mid_dip() {
    let mut params = PultecParams::default();
    params.low_freq = PultecLowFreq::Hz60;
    params.low_boost = 6.5;
    params.low_atten = 6.0;

    let Ok(mut eq) = PultecPassiveEq::new(48_000.0, params) else {
        assert!(false, "初始化低频同步提升衰减均衡器失败");
        return;
    };

    let Ok(db_30) = eq.evaluate_magnitude_db(30.0) else {
        assert!(false, "评估 30 赫兹频响失败");
        return;
    };
    let Ok(db_60) = eq.evaluate_magnitude_db(60.0) else {
        assert!(false, "评估 60 赫兹频响失败");
        return;
    };
    let Ok(db_200) = eq.evaluate_magnitude_db(200.0) else {
        assert!(false, "评估 200 赫兹频响失败");
        return;
    };
    let Ok(db_1k) = eq.evaluate_magnitude_db(1_000.0) else {
        assert!(false, "评估 1000 赫兹频响失败");
        return;
    };

    assert!(
        db_30 > 2.0,
        "同时开启低频提升与衰减时 30 赫兹应保持厚重提升，当前为 {db_30} 分贝"
    );
    assert!(
        db_60 > 0.5,
        "同时开启低频提升与衰减时 60 赫兹应为正向提升，当前为 {db_60} 分贝"
    );
    assert!(
        db_200 < -1.2,
        "同时开启低频提升与衰减时 200 赫兹中低频应形成浑浊凹陷，当前为 {db_200} 分贝"
    );
    assert!(
        abs_f64(db_1k) < 0.6,
        "1000 赫兹中频应基本回归平坦，当前为 {db_1k} 分贝"
    );

    let td_30 = measure_sine_gain_db(&mut eq, 30.0);
    let td_200 = measure_sine_gain_db(&mut eq, 200.0);
    assert!(
        abs_f64(td_30 - db_30) < 0.25,
        "30 赫兹时域实测增益 {td_30} 与解析频响 {db_30} 偏差过大"
    );
    assert!(
        abs_f64(td_200 - db_200) < 0.25,
        "200 赫兹时域实测增益 {td_200} 与解析频响 {db_200} 偏差过大"
    );
}

#[test]
fn test_all_low_freq_steps_shift_dip_frequency() {
    let steps = [
        PultecLowFreq::Hz20,
        PultecLowFreq::Hz30,
        PultecLowFreq::Hz60,
        PultecLowFreq::Hz100,
    ];
    let mut prev_trough_hz = 0.0;

    for &step in &steps {
        let mut params = PultecParams::default();
        params.low_freq = step;
        params.low_boost = 6.0;
        params.low_atten = 6.0;

        let Ok(eq) = PultecPassiveEq::new(48_000.0, params) else {
            assert!(false, "切换低频档位初始化失败");
            return;
        };

        let mut min_db = 100.0;
        let mut trough_hz = 0.0;
        let mut f = 25.0;
        while f <= 600.0 {
            let Ok(db) = eq.evaluate_magnitude_db(f) else {
                assert!(false, "扫频评估低频凹陷位置失败");
                return;
            };
            if db < min_db {
                min_db = db;
                trough_hz = f;
            }
            f += 5.0;
        }

        assert!(
            min_db < -1.0,
            "档位低频凹陷深度不足，最低点仅 {min_db} 分贝"
        );
        assert!(
            trough_hz > prev_trough_hz,
            "更高低频档位应使中低频凹陷谷底向高频移动：当前 {trough_hz} 赫兹，上一档 {prev_trough_hz} 赫兹"
        );
        prev_trough_hz = trough_hz;
    }
}

#[test]
fn test_high_boost_bandwidth_shapes_skirt() {
    let mut narrow = PultecParams::default();
    narrow.high_boost_freq = PultecHighBoostFreq::Hz8000;
    narrow.high_boost = 6.0;
    narrow.high_bandwidth = 1.0;

    let mut broad = narrow;
    broad.high_bandwidth = 9.0;

    let Ok(eq_narrow) = PultecPassiveEq::new(48_000.0, narrow) else {
        assert!(false, "初始化窄带宽高频提升均衡器失败");
        return;
    };
    let Ok(eq_broad) = PultecPassiveEq::new(48_000.0, broad) else {
        assert!(false, "初始化宽带宽高频提升均衡器失败");
        return;
    };

    let Ok(narrow_peak) = eq_narrow.evaluate_magnitude_db(8_000.0) else {
        assert!(false, "评估窄带宽峰值失败");
        return;
    };
    let Ok(broad_peak) = eq_broad.evaluate_magnitude_db(8_000.0) else {
        assert!(false, "评估宽带宽峰值失败");
        return;
    };
    let Ok(narrow_skirt) = eq_narrow.evaluate_magnitude_db(4_000.0) else {
        assert!(false, "评估窄带宽裙边失败");
        return;
    };
    let Ok(broad_skirt) = eq_broad.evaluate_magnitude_db(4_000.0) else {
        assert!(false, "评估宽带宽裙边失败");
        return;
    };

    assert!(
        abs_f64(narrow_peak - broad_peak) < 0.2,
        "不同带宽下中心频率峰值增益应基本一致：窄 {narrow_peak}，宽 {broad_peak}"
    );
    assert!(
        broad_skirt > narrow_skirt + 1.5,
        "宽带宽在 4000 赫兹裙边处提升应明显大于窄带宽：宽 {broad_skirt}，窄 {narrow_skirt}"
    );
}

#[test]
fn test_high_atten_rolloff_5k_10k_20k() {
    let freqs = [
        PultecHighAttenFreq::Hz5000,
        PultecHighAttenFreq::Hz10000,
        PultecHighAttenFreq::Hz20000,
    ];
    let mut atten_at_10k = [0.0; 3];

    for (idx, &hf) in freqs.iter().enumerate() {
        let mut params = PultecParams::default();
        params.high_atten_freq = hf;
        params.high_atten = 7.0;

        let Ok(eq) = PultecPassiveEq::new(96_000.0, params) else {
            assert!(false, "初始化高频衰减均衡器失败");
            return;
        };

        let Ok(db_1k) = eq.evaluate_magnitude_db(1_000.0) else {
            assert!(false, "评估 1000 赫兹频响失败");
            return;
        };
        let Ok(db_10k) = eq.evaluate_magnitude_db(10_000.0) else {
            assert!(false, "评估 10000 赫兹频响失败");
            return;
        };
        let Ok(db_20k) = eq.evaluate_magnitude_db(20_000.0) else {
            assert!(false, "评估 20000 赫兹频响失败");
            return;
        };

        assert!(
            db_20k < db_10k && db_10k < db_1k,
            "高频衰减在高频段应呈单调滚降：1k={db_1k}，10k={db_10k}，20k={db_20k}"
        );
        atten_at_10k[idx] = db_10k;
    }

    assert!(
        atten_at_10k[0] < atten_at_10k[1] && atten_at_10k[1] < atten_at_10k[2],
        "越低的高频衰减转折档位在 10000 赫兹处应衰减更深：5k={}，10k={}，20k={}",
        atten_at_10k[0],
        atten_at_10k[1],
        atten_at_10k[2]
    );
}

#[test]
fn test_transformer_saturation_output_gain_and_stereo() {
    let mut params = PultecParams::default();
    params.output_gain_db = 6.0;
    params.transformer_drive = 0.7;

    let Ok(mut stereo) = PultecStereoEq::new(48_000.0, params) else {
        assert!(false, "初始化立体声均衡器失败");
        return;
    };

    let (z_l, z_r) = stereo.process_stereo_sample(0.0, 0.0);
    assert!(
        abs_f64(z_l) < 1.0e-12 && abs_f64(z_r) < 1.0e-12,
        "静音输入下变压器染色级不得产生直流偏置"
    );

    let (pos_l, neg_r) = stereo.process_stereo_sample(0.5, -0.5);
    assert!(
        pos_l.is_finite() && neg_r.is_finite(),
        "变压器染色输出必须为有限值"
    );
    assert!(
        abs_f64(pos_l) < 1.0 && abs_f64(neg_r) < 1.0,
        "输出级软饱和应限制大幅值过冲"
    );
    assert!(
        abs_f64(abs_f64(pos_l) - abs_f64(neg_r)) > 1.0e-4,
        "非对称变压器染色应对正负半周产生轻微偶次谐波差异"
    );
    assert!(
        stereo.left_metrics().saturation_peak_amount > 0.0,
        "实时指标应记录变压器饱和压缩量"
    );
}

#[test]
fn test_parameter_validation_and_chinese_errors() {
    let default_params = PultecParams::default();
    let bad_sr = PultecPassiveEq::new(1_000.0, default_params);
    assert!(
        matches!(bad_sr, Err(PultecError::InvalidSampleRate(_))),
        "过低采样率必须被拒绝"
    );
    if let Err(err) = bad_sr {
        let mut buf = FixedBuf::new();
        let _ = write!(&mut buf, "{err}");
        assert!(
            buf.as_str().contains("采样率无效"),
            "错误文案必须为简体中文，当前为：{}",
            buf.as_str()
        );
    }

    let mut bad_low = default_params;
    bad_low.low_boost = 12.0;
    assert!(
        matches!(
            PultecPassiveEq::new(48_000.0, bad_low),
            Err(PultecError::InvalidLowBoost(_))
        ),
        "超范围低频提升旋钮值必须被拒绝"
    );

    let mut nan_drive = default_params;
    nan_drive.transformer_drive = f64::NAN;
    assert!(
        matches!(
            PultecPassiveEq::new(48_000.0, nan_drive),
            Err(PultecError::InvalidTransformerDrive(_))
        ),
        "非有限变压器驱动量必须被拒绝"
    );

    let Ok(eq) = PultecPassiveEq::new(48_000.0, default_params) else {
        assert!(false, "默认参数初始化失败");
        return;
    };
    assert!(
        matches!(
            eq.evaluate_magnitude_db(24_000.0),
            Err(PultecError::InvalidQueryFrequency(_))
        ),
        "达到或超过奈奎斯特频率的频响查询必须被拒绝"
    );

    let freqs = [60.0, 200.0, 1_000.0];
    let mut short_out = [0.0; 2];
    assert!(
        matches!(
            eq.sample_frequency_response(&freqs, &mut short_out),
            Err(PultecError::OutputBufferTooShort {
                expected: 3,
                actual: 2
            })
        ),
        "输出缓冲区长度不足时必须返回明确错误"
    );
}

#[test]
fn test_non_finite_input_protection_and_metrics() {
    let mut params = PultecParams::default();
    params.low_boost = 5.0;
    params.low_atten = 4.0;
    params.high_boost = 3.0;
    params.transformer_drive = 0.25;

    let Ok(mut eq) = PultecPassiveEq::new(48_000.0, params) else {
        assert!(false, "初始化非有限值保护测试实例失败");
        return;
    };

    let mut block = [0.2, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.25, -0.25];
    eq.process_block(&mut block);

    for (idx, &sample) in block.iter().enumerate() {
        assert!(
            sample.is_finite(),
            "第 {idx} 个输出样本包含非有限值：{sample}"
        );
    }

    let metrics = eq.metrics();
    assert_eq!(
        metrics.non_finite_sanitized_count, 3,
        "非有限输入清洗计数应为 3，当前为 {}",
        metrics.non_finite_sanitized_count
    );
    assert_eq!(
        metrics.processed_samples, 6,
        "已处理样本计数应为 6，当前为 {}",
        metrics.processed_samples
    );
    assert!(
        metrics.rms_output().is_finite() && metrics.rms_output() > 0.0,
        "实时输出有效值指标应为正有限值"
    );
}

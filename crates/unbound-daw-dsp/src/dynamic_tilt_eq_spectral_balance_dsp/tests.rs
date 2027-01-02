use super::{
    DynamicTiltConfig, DynamicTiltEqDsp, DynamicTiltError, log10_f64, sin_cos_f64, sqrt_f64,
};

const TEST_SR: f64 = 48_000.0;
const TEST_TWO_PI: f64 = core::f64::consts::TAU;

fn sine_sample(freq_hz: f64, sample_idx: usize, amplitude: f64) -> f32 {
    let phase = TEST_TWO_PI * freq_hz * (sample_idx as f64) / TEST_SR;
    let (s, _) = sin_cos_f64(phase);
    (s * amplitude) as f32
}

fn measure_tone_gain_db(dsp: &mut DynamicTiltEqDsp, freq_hz: f64) -> f64 {
    dsp.reset();
    let warmup = 4_800;
    let measure = 4_800;
    let amp = 0.25;
    for i in 0..warmup {
        let x = sine_sample(freq_hz, i, amp);
        let _ = dsp.process_mono_sample(x);
    }
    let mut in_sq = 0.0;
    let mut out_sq = 0.0;
    for i in warmup..(warmup + measure) {
        let x = sine_sample(freq_hz, i, amp);
        let y = dsp.process_mono_sample(x);
        in_sq += (x as f64) * (x as f64);
        out_sq += (y as f64) * (y as f64);
    }
    let in_rms = sqrt_f64(in_sq / (measure as f64));
    let out_rms = sqrt_f64(out_sq / (measure as f64));
    20.0 * log10_f64(out_rms / in_rms)
}

#[test]
fn test_static_positive_tilt_response_around_pivot() -> Result<(), DynamicTiltError> {
    let cfg = DynamicTiltConfig {
        sample_rate_hz: TEST_SR,
        pivot_freq_hz: 1_000.0,
        static_tilt_db: 6.0,
        max_dynamic_tilt_db: 0.0,
        dynamic_strength: 0.0,
        ..DynamicTiltConfig::default()
    };
    let mut dsp = DynamicTiltEqDsp::new(cfg)?;
    let low_gain = measure_tone_gain_db(&mut dsp, 120.0);
    let pivot_gain = measure_tone_gain_db(&mut dsp, 1_000.0);
    let high_gain = measure_tone_gain_db(&mut dsp, 8_000.0);

    assert!(
        low_gain < -2.0 && low_gain > -3.6,
        "正倾斜下低频增益应位于 -3.6 dB 至 -2.0 dB 之间，实际为 {:.3} dB",
        low_gain
    );
    assert!(
        pivot_gain > -0.35 && pivot_gain < 0.35,
        "正倾斜下枢轴频率处增益应接近 0 dB，实际为 {:.3} dB",
        pivot_gain
    );
    assert!(
        high_gain > 2.0 && high_gain < 3.6,
        "正倾斜下高频增益应位于 2.0 dB 至 3.6 dB 之间，实际为 {:.3} dB",
        high_gain
    );
    assert!(
        high_gain - low_gain > 4.5,
        "正倾斜下高频相对低频的净倾斜差应大于 4.5 dB，实际为 {:.3} dB",
        high_gain - low_gain
    );
    Ok(())
}

#[test]
fn test_static_negative_tilt_is_symmetric_to_positive() -> Result<(), DynamicTiltError> {
    let pos_cfg = DynamicTiltConfig {
        sample_rate_hz: TEST_SR,
        pivot_freq_hz: 1_000.0,
        static_tilt_db: 6.0,
        max_dynamic_tilt_db: 0.0,
        dynamic_strength: 0.0,
        ..DynamicTiltConfig::default()
    };
    let neg_cfg = DynamicTiltConfig {
        static_tilt_db: -6.0,
        ..pos_cfg
    };
    let mut pos_dsp = DynamicTiltEqDsp::new(pos_cfg)?;
    let mut neg_dsp = DynamicTiltEqDsp::new(neg_cfg)?;

    let pos_low = measure_tone_gain_db(&mut pos_dsp, 120.0);
    let pos_high = measure_tone_gain_db(&mut pos_dsp, 8_000.0);
    let neg_low = measure_tone_gain_db(&mut neg_dsp, 120.0);
    let neg_pivot = measure_tone_gain_db(&mut neg_dsp, 1_000.0);
    let neg_high = measure_tone_gain_db(&mut neg_dsp, 8_000.0);

    assert!(
        neg_low > 2.0 && neg_high < -2.0,
        "负倾斜应提升低频并衰减高频，实际低频 {:.3} dB、高频 {:.3} dB",
        neg_low,
        neg_high
    );
    assert!(
        neg_pivot > -0.35 && neg_pivot < 0.35,
        "负倾斜下枢轴频率处增益应接近 0 dB，实际为 {:.3} dB",
        neg_pivot
    );
    assert!(
        (pos_low + neg_low) > -0.3 && (pos_low + neg_low) < 0.3,
        "正负静态倾斜的低频响应应对称，实际之和为 {:.3} dB",
        pos_low + neg_low
    );
    assert!(
        (pos_high + neg_high) > -0.3 && (pos_high + neg_high) < 0.3,
        "正负静态倾斜的高频响应应对称，实际之和为 {:.3} dB",
        pos_high + neg_high
    );
    Ok(())
}

#[test]
fn test_bass_heavy_signal_auto_brightening_correction() -> Result<(), DynamicTiltError> {
    let cfg = DynamicTiltConfig {
        sample_rate_hz: TEST_SR,
        pivot_freq_hz: 1_000.0,
        static_tilt_db: 0.0,
        target_slope_db_per_oct: 0.0,
        max_dynamic_tilt_db: 6.0,
        dynamic_strength: 0.75,
        attack_ms: 15.0,
        release_ms: 120.0,
        ..DynamicTiltConfig::default()
    };
    let mut dsp = DynamicTiltEqDsp::new(cfg)?;
    let mut block = [0.0_f32; 512];
    let mut last_telemetry = dsp.telemetry();
    for blk in 0..30 {
        for (idx, slot) in block.iter_mut().enumerate() {
            let n = blk * 512 + idx;
            *slot = sine_sample(150.0, n, 0.45) + sine_sample(4_500.0, n, 0.05);
        }
        last_telemetry = dsp.process_mono_block(&mut block);
    }

    assert!(
        last_telemetry.spectral_balance_db < -6.0,
        "低频过重信号的频谱明暗比应显著为负，实际为 {:.3} dB",
        last_telemetry.spectral_balance_db
    );
    assert!(
        last_telemetry.dynamic_tilt_left_db > 2.0,
        "低频过重信号应触发正向明亮倾斜校正，实际动态偏移为 {:.3} dB",
        last_telemetry.dynamic_tilt_left_db
    );
    assert!(
        last_telemetry.estimated_centroid_hz < 1_000.0,
        "低频过重信号的估算频谱质心应低于枢轴频率，实际为 {:.1} Hz",
        last_telemetry.estimated_centroid_hz
    );
    Ok(())
}

#[test]
fn test_harsh_bright_signal_auto_softening_correction() -> Result<(), DynamicTiltError> {
    let cfg = DynamicTiltConfig {
        sample_rate_hz: TEST_SR,
        pivot_freq_hz: 1_000.0,
        static_tilt_db: 0.0,
        target_slope_db_per_oct: 0.0,
        max_dynamic_tilt_db: 6.0,
        dynamic_strength: 0.75,
        attack_ms: 15.0,
        release_ms: 120.0,
        ..DynamicTiltConfig::default()
    };
    let mut dsp = DynamicTiltEqDsp::new(cfg)?;
    let mut block = [0.0_f32; 512];
    let mut last_telemetry = dsp.telemetry();
    for blk in 0..30 {
        for (idx, slot) in block.iter_mut().enumerate() {
            let n = blk * 512 + idx;
            *slot = sine_sample(150.0, n, 0.05) + sine_sample(5_000.0, n, 0.45);
        }
        last_telemetry = dsp.process_mono_block(&mut block);
    }

    assert!(
        last_telemetry.spectral_balance_db > 6.0,
        "高频刺耳信号的频谱明暗比应显著为正，实际为 {:.3} dB",
        last_telemetry.spectral_balance_db
    );
    assert!(
        last_telemetry.dynamic_tilt_left_db < -2.0,
        "高频刺耳信号应触发负向柔和倾斜校正，实际动态偏移为 {:.3} dB",
        last_telemetry.dynamic_tilt_left_db
    );
    assert!(
        last_telemetry.estimated_centroid_hz > 1_000.0,
        "高频刺耳信号的估算频谱质心应高于枢轴频率，实际为 {:.1} Hz",
        last_telemetry.estimated_centroid_hz
    );
    Ok(())
}

#[test]
fn test_dynamic_tilt_respects_max_offset_clamp() -> Result<(), DynamicTiltError> {
    let limit_db = 2.5;
    let cfg = DynamicTiltConfig {
        sample_rate_hz: TEST_SR,
        pivot_freq_hz: 1_000.0,
        static_tilt_db: 0.0,
        target_slope_db_per_oct: 0.0,
        max_dynamic_tilt_db: limit_db,
        dynamic_strength: 1.0,
        attack_ms: 10.0,
        release_ms: 80.0,
        ..DynamicTiltConfig::default()
    };
    let mut dsp = DynamicTiltEqDsp::new(cfg)?;
    let mut block = [0.0_f32; 512];

    for blk in 0..25 {
        for (idx, slot) in block.iter_mut().enumerate() {
            *slot = sine_sample(100.0, blk * 512 + idx, 0.5);
        }
        let t = dsp.process_mono_block(&mut block);
        assert!(
            t.dynamic_tilt_left_db <= (limit_db as f32) + 1.0e-4,
            "正向动态倾斜偏移不得超过限幅 {:.2} dB，实际为 {:.4} dB",
            limit_db,
            t.dynamic_tilt_left_db
        );
    }
    assert!(
        dsp.telemetry().dynamic_tilt_left_db > 2.2,
        "极端低频信号下动态倾斜偏移应逼近上限，实际为 {:.3} dB",
        dsp.telemetry().dynamic_tilt_left_db
    );

    dsp.reset();
    for blk in 0..25 {
        for (idx, slot) in block.iter_mut().enumerate() {
            *slot = sine_sample(7_500.0, blk * 512 + idx, 0.5);
        }
        let t = dsp.process_mono_block(&mut block);
        assert!(
            t.dynamic_tilt_left_db >= -(limit_db as f32) - 1.0e-4,
            "负向动态倾斜偏移不得低于负限幅 -{:.2} dB，实际为 {:.4} dB",
            limit_db,
            t.dynamic_tilt_left_db
        );
    }
    assert!(
        dsp.telemetry().dynamic_tilt_left_db < -2.2,
        "极端高频信号下动态倾斜偏移应逼近下限，实际为 {:.3} dB",
        dsp.telemetry().dynamic_tilt_left_db
    );
    Ok(())
}

#[test]
fn test_stereo_link_coupled_vs_unlinked_channels() -> Result<(), DynamicTiltError> {
    let linked_cfg = DynamicTiltConfig {
        sample_rate_hz: TEST_SR,
        pivot_freq_hz: 1_000.0,
        max_dynamic_tilt_db: 6.0,
        dynamic_strength: 0.8,
        attack_ms: 15.0,
        release_ms: 100.0,
        stereo_link: 1.0,
        ..DynamicTiltConfig::default()
    };
    let unlinked_cfg = DynamicTiltConfig {
        stereo_link: 0.0,
        ..linked_cfg
    };
    let mut linked_dsp = DynamicTiltEqDsp::new(linked_cfg)?;
    let mut unlinked_dsp = DynamicTiltEqDsp::new(unlinked_cfg)?;

    let mut left_a = [0.0_f32; 512];
    let mut right_a = [0.0_f32; 512];
    let mut left_b = [0.0_f32; 512];
    let mut right_b = [0.0_f32; 512];

    for blk in 0..25 {
        for idx in 0..512 {
            let n = blk * 512 + idx;
            let l_sig = sine_sample(160.0, n, 0.45);
            let r_sig = sine_sample(5_200.0, n, 0.45);
            left_a[idx] = l_sig;
            right_a[idx] = r_sig;
            left_b[idx] = l_sig;
            right_b[idx] = r_sig;
        }
        let _ = linked_dsp.process_stereo_block(&mut left_a, &mut right_a)?;
        let _ = unlinked_dsp.process_stereo_block(&mut left_b, &mut right_b)?;
    }

    let linked_t = linked_dsp.telemetry();
    let unlinked_t = unlinked_dsp.telemetry();
    let linked_diff = (linked_t.dynamic_tilt_left_db - linked_t.dynamic_tilt_right_db).abs();

    assert!(
        linked_diff < 1.0e-4,
        "完全立体声联动时左右声道动态倾斜偏移应完全一致，实际差值为 {:.6} dB",
        linked_diff
    );
    assert!(
        unlinked_t.dynamic_tilt_left_db > 2.0 && unlinked_t.dynamic_tilt_right_db < -2.0,
        "解除立体声联动时左右声道应独立向相反方向校正，实际左 {:.3} dB、右 {:.3} dB",
        unlinked_t.dynamic_tilt_left_db,
        unlinked_t.dynamic_tilt_right_db
    );
    Ok(())
}

#[test]
fn test_parameter_validation_and_chinese_diagnostics() -> Result<(), DynamicTiltError> {
    let base = DynamicTiltConfig::default();

    let invalid_cases = [
        (
            DynamicTiltConfig {
                sample_rate_hz: 4_000.0,
                ..base
            },
            DynamicTiltError::InvalidSampleRate,
        ),
        (
            DynamicTiltConfig {
                sample_rate_hz: f64::NAN,
                ..base
            },
            DynamicTiltError::InvalidSampleRate,
        ),
        (
            DynamicTiltConfig {
                pivot_freq_hz: 150.0,
                ..base
            },
            DynamicTiltError::InvalidPivotFreq,
        ),
        (
            DynamicTiltConfig {
                pivot_freq_hz: 4_500.0,
                ..base
            },
            DynamicTiltError::InvalidPivotFreq,
        ),
        (
            DynamicTiltConfig {
                sample_rate_hz: 8_000.0,
                pivot_freq_hz: 3_800.0,
                ..base
            },
            DynamicTiltError::InvalidPivotFreq,
        ),
        (
            DynamicTiltConfig {
                static_tilt_db: 24.0,
                ..base
            },
            DynamicTiltError::InvalidStaticTilt,
        ),
        (
            DynamicTiltConfig {
                target_slope_db_per_oct: 8.0,
                ..base
            },
            DynamicTiltError::InvalidTargetSlope,
        ),
        (
            DynamicTiltConfig {
                max_dynamic_tilt_db: -1.0,
                ..base
            },
            DynamicTiltError::InvalidMaxDynamicTilt,
        ),
        (
            DynamicTiltConfig {
                dynamic_strength: 1.5,
                ..base
            },
            DynamicTiltError::InvalidDynamicStrength,
        ),
        (
            DynamicTiltConfig {
                shelf_slope: 0.1,
                ..base
            },
            DynamicTiltError::InvalidShelfSlope,
        ),
        (
            DynamicTiltConfig {
                attack_ms: 0.5,
                ..base
            },
            DynamicTiltError::InvalidTimeConstant,
        ),
        (
            DynamicTiltConfig {
                stereo_link: 1.2,
                ..base
            },
            DynamicTiltError::InvalidStereoLink,
        ),
        (
            DynamicTiltConfig {
                detector_threshold_db: 3.0,
                ..base
            },
            DynamicTiltError::InvalidThreshold,
        ),
    ];

    for (cfg, expected) in invalid_cases {
        let actual = DynamicTiltEqDsp::new(cfg);
        assert!(
            actual.is_err(),
            "非法参数配置应当返回错误，期望错误码为 {:?}",
            expected
        );
        if let Err(err) = actual {
            assert_eq!(
                err, expected,
                "错误类型与预期不符：实际 {:?}，期望 {:?}",
                err, expected
            );
            assert!(!err.diagnostic_message().is_empty(), "中文诊断信息不能为空");
        }
    }

    let mut dsp = DynamicTiltEqDsp::new(base)?;
    let mut left = [0.0_f32; 8];
    let mut right = [0.0_f32; 4];
    let stereo_err = dsp.process_stereo_block(&mut left, &mut right);
    assert_eq!(
        stereo_err,
        Err(DynamicTiltError::MismatchedChannelLength),
        "左右声道长度不一致时应返回长度不匹配错误"
    );
    Ok(())
}

#[test]
fn test_non_finite_input_protection_and_recovery() -> Result<(), DynamicTiltError> {
    let cfg = DynamicTiltConfig {
        sample_rate_hz: TEST_SR,
        pivot_freq_hz: 1_200.0,
        static_tilt_db: 3.0,
        max_dynamic_tilt_db: 6.0,
        dynamic_strength: 0.7,
        ..DynamicTiltConfig::default()
    };
    let mut dsp = DynamicTiltEqDsp::new(cfg)?;
    let mut block = [0.0_f32; 256];
    for (idx, slot) in block.iter_mut().enumerate() {
        *slot = sine_sample(440.0, idx, 0.3);
    }
    block[10] = f32::NAN;
    block[50] = f32::INFINITY;
    block[120] = f32::NEG_INFINITY;

    let telemetry = dsp.process_mono_block(&mut block);
    assert_eq!(
        telemetry.non_finite_sanitized_count, 3,
        "非有限输入样本清洗计数应精确等于 3，实际为 {}",
        telemetry.non_finite_sanitized_count
    );
    for (idx, &sample) in block.iter().enumerate() {
        assert!(
            sample.is_finite(),
            "第 {} 个输出样本必须为有限值，实际为 {}",
            idx,
            sample
        );
    }

    let mut recovery = [0.0_f32; 256];
    for (idx, slot) in recovery.iter_mut().enumerate() {
        *slot = sine_sample(1_000.0, idx, 0.25);
    }
    let rec_telemetry = dsp.process_mono_block(&mut recovery);
    assert!(
        rec_telemetry.spectral_balance_db.is_finite()
            && rec_telemetry.dynamic_tilt_left_db.is_finite()
            && rec_telemetry.total_tilt_left_db.is_finite(),
        "非有限输入之后恢复处理的遥测指标必须全部保持有限"
    );
    for (idx, &sample) in recovery.iter().enumerate() {
        assert!(
            sample.is_finite(),
            "恢复阶段第 {} 个输出样本必须为有限值",
            idx
        );
    }
    Ok(())
}

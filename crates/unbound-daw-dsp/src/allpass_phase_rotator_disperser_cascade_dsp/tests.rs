use super::*;

fn synth_asymmetric_harmonic_wave(
    buf: &mut [f32],
    sample_rate_hz: f64,
    fundamental_hz: f64,
    harmonics: usize,
    decay_power: f64,
) {
    let mut n = 0usize;
    while n < buf.len() {
        let t = (n as f64) / sample_rate_hz;
        let mut acc = 0.0;
        let mut h = 1usize;
        while h <= harmonics {
            let amp = 1.0 / exp_f64(decay_power * ln_f64(h as f64));
            acc += amp * cos_f64(TAU * fundamental_hz * (h as f64) * t);
            h += 1;
        }
        buf[n] = (acc * 0.25) as f32;
        n += 1;
    }
}

#[test]
fn test_validation_and_chinese_error_messages() {
    assert_eq!(min_cascade_stages(), 1);
    assert_eq!(max_cascade_stages(), 16);
    assert!(denormal_flush_threshold() > 0.0);

    assert_eq!(
        CascadeConfig::uniform(4000.0, 4, AllpassOrder::FirstOrder, 200.0, 0.707),
        Err(AllpassError::InvalidSampleRate)
    );
    assert_eq!(
        CascadeConfig::uniform(48000.0, 0, AllpassOrder::FirstOrder, 200.0, 0.707),
        Err(AllpassError::InvalidStageCount)
    );
    assert_eq!(
        CascadeConfig::uniform(48000.0, 17, AllpassOrder::FirstOrder, 200.0, 0.707),
        Err(AllpassError::InvalidStageCount)
    );
    assert_eq!(
        CascadeConfig::uniform(48000.0, 4, AllpassOrder::SecondOrder, 24000.0, 0.707),
        Err(AllpassError::InvalidFrequency)
    );
    assert_eq!(
        CascadeConfig::uniform(48000.0, 4, AllpassOrder::SecondOrder, 500.0, 0.01),
        Err(AllpassError::InvalidQualityFactor)
    );
    assert_eq!(
        CascadeConfig::distributed(
            48000.0,
            4,
            AllpassOrder::FirstOrder,
            200.0,
            0.707,
            5.0,
            CascadeDistribution::GeometricSpread,
        ),
        Err(AllpassError::InvalidSpreadRatio)
    );

    let all_errors = [
        AllpassError::InvalidSampleRate,
        AllpassError::InvalidStageCount,
        AllpassError::InvalidFrequency,
        AllpassError::InvalidQualityFactor,
        AllpassError::InvalidSpreadRatio,
        AllpassError::InvalidMixRatio,
        AllpassError::InvalidStageIndex,
        AllpassError::NonFiniteInput,
        AllpassError::EmptyBuffer,
        AllpassError::ChannelMismatch,
    ];
    let mut i = 0usize;
    while i < all_errors.len() {
        let msg = all_errors[i].message_zh();
        assert!(!msg.is_empty(), "错误文案不能为空");
        assert!(!msg.is_ascii(), "错误文案必须使用简体中文");
        i += 1;
    }

    let empty: [f32; 0] = [];
    assert_eq!(
        analyze_waveform_asymmetry(&empty),
        Err(AllpassError::EmptyBuffer)
    );
    let mut bad_buf = [0.0f32, f32::NAN, 0.2f32];
    let cfg_res = CascadeConfig::vocal_phase_rotator(48000.0);
    assert!(cfg_res.is_ok(), "人声相位旋转预设应合法");
    if let Ok(cfg) = cfg_res {
        let proc_res = AllpassPhaseRotatorCascade::new(cfg);
        assert!(proc_res.is_ok(), "级联初始化应成功");
        if let Ok(mut proc_unit) = proc_res {
            assert_eq!(
                proc_unit.process_block_in_place(&mut bad_buf),
                Err(AllpassError::NonFiniteInput)
            );
            assert_eq!(
                proc_unit.stage_coeffs(10),
                Err(AllpassError::InvalidStageIndex)
            );
            assert_eq!(
                proc_unit.set_wet_mix(1.5),
                Err(AllpassError::InvalidMixRatio)
            );
        }
    }
}

#[test]
fn test_unity_magnitude_zero_amplitude_distortion_across_orders_and_stages() {
    let sample_rate = 48000.0;
    let stage_counts = [1usize, 4, 8, 16];
    let orders = [AllpassOrder::FirstOrder, AllpassOrder::SecondOrder];
    let test_freqs = [
        20.0, 50.0, 100.0, 250.0, 600.0, 1000.0, 2500.0, 6000.0, 12000.0, 20000.0,
    ];

    let mut oi = 0usize;
    while oi < orders.len() {
        let mut si = 0usize;
        while si < stage_counts.len() {
            let cfg_res = CascadeConfig::distributed(
                sample_rate,
                stage_counts[si],
                orders[oi],
                120.0,
                1.4,
                1.22,
                CascadeDistribution::GeometricSpread,
            );
            assert!(cfg_res.is_ok(), "配置构建应成功");
            if let Ok(cfg) = cfg_res {
                let unit_res = AllpassPhaseRotatorCascade::new(cfg);
                assert!(unit_res.is_ok(), "处理器构建应成功");
                if let Ok(unit) = unit_res {
                    assert!(unit.is_all_stages_stable(), "所有级联极点必须位于单位圆内");
                    let mut fi = 0usize;
                    while fi < test_freqs.len() {
                        let resp_res = unit.frequency_response(test_freqs[fi]);
                        assert!(resp_res.is_ok(), "频响计算应成功");
                        if let Ok(resp) = resp_res {
                            let dev_db = abs_f64(resp.magnitude_db());
                            assert!(dev_db < 1.0e-10, "全通网络全频段幅频偏差必须接近 0 dB");
                        }
                        fi += 1;
                    }
                }
            }
            si += 1;
        }
        oi += 1;
    }
}

#[test]
fn test_time_domain_sine_unity_gain_16_stage_disperser() {
    let sample_rate = 48000.0;
    let cfg_res = CascadeConfig::transient_disperser(sample_rate, 16, 800.0, 2.0);
    assert!(cfg_res.is_ok(), "16 级色散器配置应合法");
    if let Ok(cfg) = cfg_res {
        let unit_res = AllpassPhaseRotatorCascade::new(cfg);
        assert!(unit_res.is_ok(), "16 级色散器初始化应成功");
        if let Ok(mut unit) = unit_res {
            let sine_freq = 1000.0;
            let mut steady_in_sq = 0.0;
            let mut steady_out_sq = 0.0;
            let mut steady_count = 0usize;
            let mut n = 0usize;
            while n < 4032 {
                let x = sin_f64(TAU * sine_freq * (n as f64) / sample_rate);
                let y = unit.process_sample_f64(x);
                if n >= 2112 {
                    steady_in_sq += x * x;
                    steady_out_sq += y * y;
                    steady_count += 1;
                }
                n += 1;
            }
            let rms_in = sqrt_f64(steady_in_sq / (steady_count as f64));
            let rms_out = sqrt_f64(steady_out_sq / (steady_count as f64));
            let gain_err_db = abs_f64(20.0 * log10_f64(rms_out / rms_in));
            assert!(
                gain_err_db < 0.01,
                "16 级全通色散器时域稳态幅频增益必须保持单位增益"
            );
        }
    }
}

#[test]
fn test_phase_shift_and_group_delay_dispersion_control() {
    let sample_rate = 48000.0;

    let first_cfg = CascadeConfig::uniform(sample_rate, 1, AllpassOrder::FirstOrder, 1000.0, 0.707);
    assert!(first_cfg.is_ok(), "一阶单级配置应合法");
    if let Ok(cfg) = first_cfg {
        if let Ok(unit) = AllpassPhaseRotatorCascade::new(cfg) {
            if let Ok(phase_at_fc) = unit.unwrapped_phase_radians(1000.0) {
                assert!(
                    abs_f64(phase_at_fc + FRAC_PI_2) < 1.0e-9,
                    "一阶全通在转折频率处的相移应精确为负二分之派"
                );
            }
        }
    }

    let low_q_cfg = CascadeConfig::transient_disperser(sample_rate, 8, 600.0, 0.7);
    let high_q_cfg = CascadeConfig::transient_disperser(sample_rate, 8, 600.0, 4.0);
    assert!(
        low_q_cfg.is_ok() && high_q_cfg.is_ok(),
        "二阶色散器配置应合法"
    );
    if let (Ok(c_low), Ok(c_high)) = (low_q_cfg, high_q_cfg) {
        if let (Ok(u_low), Ok(u_high)) = (
            AllpassPhaseRotatorCascade::new(c_low),
            AllpassPhaseRotatorCascade::new(c_high),
        ) {
            if let Ok(phase_at_f0) = u_low.unwrapped_phase_radians(600.0) {
                let expected = -8.0 * PI;
                assert!(
                    abs_f64(phase_at_f0 - expected) < 1.0e-7,
                    "8 级二阶全通在中心频率处的累积相移应为负 8 派"
                );
            }
            if let (Ok(gd_low), Ok(gd_high)) =
                (u_low.group_delay_ms(600.0), u_high.group_delay_ms(600.0))
            {
                assert!(gd_low > 0.0, "群延迟必须严格为正");
                assert!(
                    gd_high > gd_low * 3.0,
                    "提高品质因数必须显著增强中心频率附近的群延迟集中度"
                );
            }
            if let (Ok(p_low), Ok(p_high)) = (
                u_low.measure_dispersion_profile(50.0, 12000.0, 128),
                u_high.measure_dispersion_profile(50.0, 12000.0, 128),
            ) {
                assert!(
                    p_high.dispersion_span_ms > p_low.dispersion_span_ms,
                    "高 Q 色散跨度应大于低 Q 色散跨度"
                );
                assert!(
                    p_high.max_magnitude_deviation_db < 1.0e-9,
                    "色散剖面中最大幅频偏差必须接近 0 dB"
                );
            }
        }
    }

    let c16 = CascadeConfig::transient_disperser(sample_rate, 16, 600.0, 1.5);
    let c8 = CascadeConfig::transient_disperser(sample_rate, 8, 600.0, 1.5);
    if let (Ok(cfg16), Ok(cfg8)) = (c16, c8) {
        if let (Ok(u16), Ok(u8)) = (
            AllpassPhaseRotatorCascade::new(cfg16),
            AllpassPhaseRotatorCascade::new(cfg8),
        ) {
            if let (Ok(gd16), Ok(gd8)) = (
                u16.group_delay_samples(600.0),
                u8.group_delay_samples(600.0),
            ) {
                assert!(
                    abs_f64(gd16 - 2.0 * gd8) < 1.0e-9,
                    "16 级相同全通群延迟必须精确等于 8 级的 2 倍"
                );
            }
        }
    }
}

#[test]
fn test_vocal_and_brass_asymmetric_crest_factor_reduction() {
    let sample_rate = 48000.0;
    let mut vocal_before = [0.0f32; 4096];
    let mut vocal_after = [0.0f32; 4096];
    synth_asymmetric_harmonic_wave(&mut vocal_before, sample_rate, 150.0, 12, 0.75);

    let vocal_cfg_res = CascadeConfig::vocal_phase_rotator(sample_rate);
    assert!(vocal_cfg_res.is_ok(), "人声相位旋转预设应合法");
    if let Ok(cfg) = vocal_cfg_res {
        if let Ok(mut rotator) = AllpassPhaseRotatorCascade::new(cfg) {
            let proc_res = rotator.process_block_to(&vocal_before, &mut vocal_after);
            assert!(proc_res.is_ok(), "人声缓冲处理应成功");
            let rep_res =
                evaluate_symmetrization(&vocal_before[960..3840], &vocal_after[960..3840]);
            assert!(rep_res.is_ok(), "人声对称化评估应成功");
            if let Ok(rep) = rep_res {
                assert!(
                    rep.before.polarity_asymmetry_ratio > 0.35,
                    "原始人声测试波形应具备明显正负不对称性"
                );
                assert!(
                    rep.crest_reduction_db > 1.5,
                    "多级全通相位旋转应显著降低人声非对称波形峰值因数"
                );
                assert!(
                    rep.headroom_gain_db > 1.5,
                    "峰值因数降低应带来可观的动态余量释放"
                );
                assert!(rep.asymmetry_reduction > 0.15, "极性不对称度应显著下降");
                assert!(
                    abs_f64(rep.rms_drift_db) < 0.15,
                    "稳态能量 RMS 漂移应极小以证明未削波失真"
                );
                assert!(!rep.status_summary.is_ascii(), "诊断摘要必须为简体中文");
            }
        }
    }

    let mut brass_before = [0.0f32; 4096];
    let mut brass_after = [0.0f32; 4096];
    synth_asymmetric_harmonic_wave(&mut brass_before, sample_rate, 220.0, 14, 0.6);

    let brass_cfg_res = CascadeConfig::brass_symmetrizer(sample_rate);
    assert!(brass_cfg_res.is_ok(), "铜管对称化预设应合法");
    if let Ok(cfg) = brass_cfg_res {
        if let Ok(mut rotator) = AllpassPhaseRotatorCascade::new(cfg) {
            let proc_res = rotator.process_block_to(&brass_before, &mut brass_after);
            assert!(proc_res.is_ok(), "铜管缓冲处理应成功");
            let rep_res =
                evaluate_symmetrization(&brass_before[1091..3927], &brass_after[1091..3927]);
            assert!(rep_res.is_ok(), "铜管对称化评估应成功");
            if let Ok(rep) = rep_res {
                assert!(
                    rep.crest_reduction_db > 1.5,
                    "铜管非对称波形峰值因数应显著降低"
                );
                assert!(abs_f64(rep.rms_drift_db) < 0.15, "铜管稳态 RMS 应守恒");
            }
        }
    }

    let opt_res = optimize_phase_rotation_for_crest(&brass_before, sample_rate, 1024);
    assert!(opt_res.is_ok(), "自动相位旋转搜索应成功");
    if let Ok(opt) = opt_res {
        assert!(opt.evaluated_candidates >= 20, "应评估足够多的候选配置");
        assert!(
            opt.best_crest_reduction_db > 2.0,
            "自动搜索应找到显著降低峰值因数的最佳全通配置"
        );
        assert!(!opt.summary_zh.is_ascii(), "优化摘要必须为简体中文");
    }
}

#[test]
fn test_denormal_flush_protection_and_non_finite_recovery() {
    let sample_rate = 48000.0;
    let modes = [DenormalGuardMode::FlushToZero, DenormalGuardMode::Hybrid];

    let mut mi = 0usize;
    while mi < modes.len() {
        let cfg_res = CascadeConfig::transient_disperser(sample_rate, 12, 400.0, 2.5);
        assert!(cfg_res.is_ok(), "色散器配置应合法");
        if let Ok(mut cfg) = cfg_res {
            cfg.denormal_guard = modes[mi];
            if let Ok(mut unit) = AllpassPhaseRotatorCascade::new(cfg) {
                let _ = unit.process_sample_f64(1.0e-22);
                let mut n = 0usize;
                let mut last_out = 1.0;
                while n < 16384 {
                    last_out = unit.process_sample_f64(0.0);
                    assert!(last_out.is_finite(), "输出不得出现非有限数值");
                    assert!(!last_out.is_subnormal(), "静音拖尾期不得残留次正规数");
                    n += 1;
                }
                assert_eq!(last_out, 0.0, "长静音尾部应归零冲刷完毕");
                assert!(
                    unit.denormal_flush_count() > 0,
                    "应触发并统计防次正规数冲刷计数"
                );

                let recovered = unit.process_sample_f64(f64::NAN);
                assert!(recovered.is_finite(), "输入 NaN 时应安全恢复为有限输出");
                let recovered_inf = unit.process_sample_f64(f64::INFINITY);
                assert!(recovered_inf.is_finite(), "输入 Inf 时应安全恢复为有限输出");
            }
        }
        mi += 1;
    }
}

#[test]
fn test_stereo_processing_dry_wet_polarity_and_live_update() {
    let sample_rate = 48000.0;
    let cfg_res = CascadeConfig::mastering_gentle_rotator(sample_rate);
    assert!(cfg_res.is_ok(), "母带轻度相位旋转预设应合法");
    if let Ok(mut cfg) = cfg_res {
        cfg.wet_mix = 0.0;
        if let Ok(mut dry_unit) = AllpassPhaseRotatorCascade::new(cfg) {
            let y = dry_unit.process_sample_f64(0.42);
            assert!(
                abs_f64(y - 0.42) < 1.0e-12,
                "纯干比例时输出必须精确等于输入"
            );
        }

        cfg.wet_mix = 1.0;
        let stereo_res = StereoAllpassCascade::new(cfg);
        assert!(stereo_res.is_ok(), "双声道处理器初始化应成功");
        if let Ok(mut stereo) = stereo_res {
            let mut left = [0.0f32; 256];
            let mut right = [0.0f32; 256];
            synth_asymmetric_harmonic_wave(&mut left, sample_rate, 130.0, 8, 0.8);
            let mut short_right = [0.0f32; 128];
            assert_eq!(
                stereo.process_stereo_block_in_place(&mut left, &mut short_right),
                Err(AllpassError::ChannelMismatch)
            );
            let res = stereo.process_stereo_block_in_place(&mut left, &mut right);
            assert!(res.is_ok(), "双声道同长度处理应成功");
            let mut all_zero_right = true;
            let mut i = 0usize;
            while i < right.len() {
                if right[i] != 0.0 {
                    all_zero_right = false;
                }
                i += 1;
            }
            assert!(all_zero_right, "左声道有信号时右声道静音不得产生串扰");

            cfg.polarity = PolarityMode::Inverted;
            assert!(stereo.update_config(cfg).is_ok(), "在线更新配置应成功");
            stereo.reset();
            let (l_out, _) = stereo.process_frame(0.5, 0.0);
            assert!(l_out.is_finite(), "极性反转后输出应保持有限");
            assert_eq!(stereo.left().stage_count(), 4);
            assert_eq!(stereo.right().stage_count(), 4);
        }
    }
}

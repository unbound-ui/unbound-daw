use super::*;

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0_f32;
    }
    let mut sum = 0.0_f32;
    for &s in samples {
        sum += s * s;
    }
    sqrt_f32(sum / (samples.len() as f32))
}

fn peak_abs(samples: &[f32]) -> f32 {
    let mut pk = 0.0_f32;
    for &s in samples {
        let a = abs_f32(s);
        if a > pk {
            pk = a;
        }
    }
    pk
}

fn harmonic_ratio_metric(samples: &[f32], freq_hz: f32, sample_rate_hz: f32) -> f32 {
    if samples.is_empty() {
        return 0.0_f32;
    }
    let n = samples.len() as f32;
    let mut re1 = 0.0_f32;
    let mut im1 = 0.0_f32;
    let mut total_sq = 0.0_f32;
    for (i, &s) in samples.iter().enumerate() {
        let angle = TAU * freq_hz * (i as f32) / sample_rate_hz;
        re1 += s * cos_f32(angle);
        im1 -= s * sin_f32(angle);
        total_sq += s * s;
    }
    let fund_sq = 2.0_f32 * (re1 * re1 + im1 * im1) / max_f32(n, 1.0_f32);
    let resid_sq = max_f32(total_sq - fund_sq, 0.0_f32);
    sqrt_f32(resid_sq / max_f32(fund_sq, TINY_EPS))
}

#[test]
fn math_helpers_are_accurate_and_finite() {
    assert!(abs_f32(sqrt_f32(0.0_f32)) < 1.0e-6_f32);
    assert!(abs_f32(sqrt_f32(4.0_f32) - 2.0_f32) < 1.0e-5_f32);
    assert!(abs_f32(sqrt_f32(2.0_f32) - 1.4142135_f32) < 1.0e-5_f32);
    assert_eq!(sqrt_f32(-3.0_f32), 0.0_f32);
    assert_eq!(sqrt_f32(f32::NAN), 0.0_f32);

    assert!(abs_f32(exp_f32(0.0_f32) - 1.0_f32) < 1.0e-5_f32);
    assert!(abs_f32(exp_f32(1.0_f32) - 2.7182817_f32) < 1.0e-4_f32);
    assert!(abs_f32(ln_f32(exp_f32(2.5_f32)) - 2.5_f32) < 1.0e-4_f32);
    assert!(abs_f32(log10_f32(100.0_f32) - 2.0_f32) < 1.0e-4_f32);
    assert!(abs_f32(pow10_f32(-1.0_f32) - 0.1_f32) < 1.0e-5_f32);

    assert!(abs_f32(tanh_f32(0.0_f32)) < 1.0e-6_f32);
    assert!(abs_f32(tanh_f32(10.0_f32) - 1.0_f32) < 1.0e-6_f32);
    assert!(abs_f32(tanh_f32(-10.0_f32) + 1.0_f32) < 1.0e-6_f32);
    assert!(abs_f32(tanh_f32(1.0_f32) - 0.7615942_f32) < 1.0e-4_f32);

    assert!(abs_f32(sin_f32(0.0_f32)) < 1.0e-6_f32);
    assert!(abs_f32(cos_f32(0.0_f32) - 1.0_f32) < 1.0e-5_f32);
    assert!(abs_f32(sin_f32(0.5_f32 * PI) - 1.0_f32) < 1.0e-5_f32);
    assert!(abs_f32(cos_f32(PI) + 1.0_f32) < 1.0e-5_f32);

    assert!(abs_f32(db_to_lin(0.0_f32) - 1.0_f32) < 1.0e-5_f32);
    assert!(abs_f32(db_to_lin(-6.0206_f32) - 0.5_f32) < 1.0e-3_f32);
    assert!(abs_f32(lin_to_db(0.5_f32) + 6.0206_f32) < 1.0e-2_f32);
    assert_eq!(lin_to_db(0.0_f32), DB_FLOOR);
}

#[test]
fn config_validation_reports_chinese_errors() {
    let invalid_cases = [
        VariMuTubeTransformerSaturator::with_default_config(4000.0_f32),
        VariMuTubeTransformerSaturator::with_default_config(f32::NAN),
        VariMuTubeTransformerSaturator::new(
            48000.0_f32,
            VariMuConfig {
                input_gain_db: 45.0_f32,
                ..VariMuConfig::default()
            },
        ),
        VariMuTubeTransformerSaturator::new(
            48000.0_f32,
            VariMuConfig {
                output_gain_db: -42.0_f32,
                ..VariMuConfig::default()
            },
        ),
        VariMuTubeTransformerSaturator::new(
            48000.0_f32,
            VariMuConfig {
                threshold_db: 5.0_f32,
                ..VariMuConfig::default()
            },
        ),
        VariMuTubeTransformerSaturator::new(
            48000.0_f32,
            VariMuConfig {
                max_ratio: 0.5_f32,
                ..VariMuConfig::default()
            },
        ),
        VariMuTubeTransformerSaturator::new(
            48000.0_f32,
            VariMuConfig {
                knee_width_db: 0.1_f32,
                ..VariMuConfig::default()
            },
        ),
        VariMuTubeTransformerSaturator::new(
            48000.0_f32,
            VariMuConfig {
                bias_voltage_v: -20.0_f32,
                ..VariMuConfig::default()
            },
        ),
        VariMuTubeTransformerSaturator::new(
            48000.0_f32,
            VariMuConfig {
                core_saturation: 1.5_f32,
                ..VariMuConfig::default()
            },
        ),
        VariMuTubeTransformerSaturator::new(
            48000.0_f32,
            VariMuConfig {
                core_flux_cutoff_hz: 10.0_f32,
                ..VariMuConfig::default()
            },
        ),
        VariMuTubeTransformerSaturator::new(
            48000.0_f32,
            VariMuConfig {
                core_hysteresis: -0.2_f32,
                ..VariMuConfig::default()
            },
        ),
        VariMuTubeTransformerSaturator::new(
            48000.0_f32,
            VariMuConfig {
                dry_wet: 1.2_f32,
                ..VariMuConfig::default()
            },
        ),
    ];

    for result in invalid_cases {
        match result {
            Ok(_) => assert!(false),
            Err(err) => {
                assert!(contains_cjk(err.code()));
                assert!(contains_cjk(err.message()));
                assert!(!err.message().is_empty());
            }
        }
    }

    assert_eq!(
        SaturationOversample::from_factor(3),
        Err(VariMuError::InvalidOversampleFactor)
    );
    assert_eq!(
        SaturationOversample::from_factor(1),
        Ok(SaturationOversample::X1)
    );
    assert_eq!(
        SaturationOversample::from_factor(2),
        Ok(SaturationOversample::X2)
    );
    assert_eq!(
        SaturationOversample::from_factor(4),
        Ok(SaturationOversample::X4)
    );
}

#[test]
fn six_time_constant_presets_and_program_release() {
    let presets = TimeConstantPreset::all();
    assert_eq!(presets.len(), 6);
    for (idx, &preset) in presets.iter().enumerate() {
        assert_eq!(preset.index(), idx);
        assert_eq!(TimeConstantPreset::from_index(idx), Some(preset));
        assert!(contains_cjk(preset.label_zh()));
        let spec = preset.spec();
        assert!(spec.attack_ms > 0.0_f32);
        assert!(spec.release_slow_ms >= spec.release_fast_ms);
        assert!((0.0_f32..=1.0_f32).contains(&spec.program_blend));
    }
    assert_eq!(TimeConstantPreset::from_index(6), None);

    let mut env_fast = DualStageEnvelope::new(TimeConstantPreset::Position1FastFixed, 48000.0_f32);
    let mut env_auto =
        DualStageEnvelope::new(TimeConstantPreset::Position6ProgramAutoDeep, 48000.0_f32);
    for _ in 0..8000 {
        let _ = env_fast.process(14.0_f32);
        let _ = env_auto.process(14.0_f32);
    }
    let mut tail_fast = 0.0_f32;
    let mut tail_auto = 0.0_f32;
    for _ in 0..24000 {
        tail_fast = env_fast.process(0.0_f32);
        tail_auto = env_auto.process(0.0_f32);
    }
    assert!(tail_auto > tail_fast);
    assert!(env_auto.effective_blend > 0.4_f32);
    assert_eq!(env_fast.effective_blend, 0.0_f32);
}

#[test]
fn progressive_soft_knee_curve_is_monotonic_and_smooth() {
    let curve = VariMuGainCurve::new(-20.0_f32, 10.0_f32, 18.0_f32, -4.0_f32);
    let (gr_below, ratio_below) = curve.gain_reduction_db(-40.0_f32);
    assert_eq!(gr_below, 0.0_f32);
    assert_eq!(ratio_below, 1.0_f32);

    let mut prev_gr = 0.0_f32;
    let mut prev_ratio = 1.0_f32;
    for step in -35..=0 {
        let level = step as f32;
        let (gr, ratio) = curve.gain_reduction_db(level);
        assert!(gr >= prev_gr - 1.0e-5_f32);
        assert!(ratio >= prev_ratio - 1.0e-5_f32);
        assert!(gr.is_finite() && ratio.is_finite());
        prev_gr = gr;
        prev_ratio = ratio;
    }
    assert!(prev_gr > 8.0_f32);
    assert!(prev_ratio > 6.0_f32);
}

#[test]
fn stereo_linked_vs_dual_mono_and_mid_side_topologies() {
    let mut linked = match VariMuTubeTransformerSaturator::new(
        48000.0_f32,
        VariMuConfig {
            topology: ChannelTopology::StereoLinked,
            threshold_db: -22.0_f32,
            input_gain_db: 6.0_f32,
            transformer_enabled: false,
            oversample: SaturationOversample::X1,
            ..VariMuConfig::default()
        },
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut dual = match VariMuTubeTransformerSaturator::new(
        48000.0_f32,
        VariMuConfig {
            topology: ChannelTopology::DualMono,
            threshold_db: -22.0_f32,
            input_gain_db: 6.0_f32,
            transformer_enabled: false,
            oversample: SaturationOversample::X1,
            ..VariMuConfig::default()
        },
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    for i in 0..4000 {
        let l = 0.7_f32 * sin_f32(TAU * 440.0_f32 * (i as f32) / 48000.0_f32);
        let r = 0.02_f32 * sin_f32(TAU * 440.0_f32 * (i as f32) / 48000.0_f32);
        let _ = linked.process_sample_pair(l, r);
        let _ = dual.process_sample_pair(l, r);
    }

    let m_linked = linked.meters();
    let m_dual = dual.meters();
    assert!(abs_f32(m_linked.gr_left_db - m_linked.gr_right_db) < 1.0e-4_f32);
    assert!(m_dual.gr_left_db > m_dual.gr_right_db + 1.0_f32);

    let mut mid_only = match VariMuTubeTransformerSaturator::new(
        48000.0_f32,
        VariMuConfig {
            topology: ChannelTopology::MidOnly,
            threshold_db: -24.0_f32,
            input_gain_db: 4.0_f32,
            auto_makeup: false,
            oversample: SaturationOversample::X1,
            ..VariMuConfig::default()
        },
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for i in 0..2000 {
        let s = 0.5_f32 * sin_f32(TAU * 330.0_f32 * (i as f32) / 48000.0_f32);
        let _ = mid_only.process_sample_pair(s, -s);
    }
    assert!(mid_only.meters().gr_mid_db < 0.1_f32);
    assert_eq!(mid_only.meters().gr_side_db, 0.0_f32);

    let mut side_only = match VariMuTubeTransformerSaturator::new(
        48000.0_f32,
        VariMuConfig {
            topology: ChannelTopology::SideOnly,
            threshold_db: -24.0_f32,
            side_threshold_offset_db: 0.0_f32,
            input_gain_db: 6.0_f32,
            auto_makeup: false,
            oversample: SaturationOversample::X1,
            ..VariMuConfig::default()
        },
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for i in 0..2000 {
        let s = 0.5_f32 * sin_f32(TAU * 330.0_f32 * (i as f32) / 48000.0_f32);
        let _ = side_only.process_sample_pair(s, -s);
    }
    assert!(side_only.meters().gr_side_db > 1.0_f32);
    assert_eq!(side_only.meters().gr_mid_db, 0.0_f32);
}

#[test]
fn mid_side_roundtrip_and_stereo_width() {
    let l_in = 0.63_f32;
    let r_in = -0.27_f32;
    let (m, s) = MidSideMatrix::encode(l_in, r_in);
    let (l_out, r_out) = MidSideMatrix::decode(m, s);
    assert!(abs_f32(l_out - l_in) < 1.0e-5_f32);
    assert!(abs_f32(r_out - r_in) < 1.0e-5_f32);

    let mut mono = MidSideMatrix::new(0.0_f32, 48000.0_f32);
    let (wm, ws) = mono.apply_width_and_mono(m, s, 0.0_f32);
    assert_eq!(wm, m);
    assert_eq!(ws, 0.0_f32);

    let (_, wide_s) = mono.apply_width_and_mono(m, s, 1.8_f32);
    assert!(abs_f32(wide_s) > abs_f32(s) * 1.7_f32);
}

#[test]
fn iron_core_transformer_saturates_low_frequencies_stronger() {
    let sr = 48000.0_f32;
    let n = 4800;
    let mut t_low = IronCoreTransformer::new(
        CoreMaterial::SiliconSteel,
        12.0_f32,
        0.0_f32,
        0.85_f32,
        90.0_f32,
        0.55_f32,
        sr,
    );
    let mut t_high = IronCoreTransformer::new(
        CoreMaterial::SiliconSteel,
        12.0_f32,
        0.0_f32,
        0.85_f32,
        90.0_f32,
        0.55_f32,
        sr,
    );

    let mut low_out = [0.0_f32; 4800];
    let mut high_out = [0.0_f32; 4800];
    for i in 0..n {
        let low_in = 0.65_f32 * sin_f32(TAU * 50.0_f32 * (i as f32) / sr);
        let high_in = 0.65_f32 * sin_f32(TAU * 2400.0_f32 * (i as f32) / sr);
        low_out[i] = t_low.process(low_in);
        high_out[i] = t_high.process(high_in);
    }

    assert!(t_low.peak_flux_util > t_high.peak_flux_util * 1.5_f32);
    let low_thd = harmonic_ratio_metric(&low_out[960..], 50.0_f32, sr);
    let high_thd = harmonic_ratio_metric(&high_out[960..], 2400.0_f32, sr);
    assert!(low_thd.is_finite() && high_thd.is_finite());
    assert!(low_thd > high_thd);
}

#[test]
fn core_materials_and_hysteresis_produce_distinct_responses() {
    let sr = 48000.0_f32;
    let mut nickel = IronCoreTransformer::new(
        CoreMaterial::NickelPermalloy,
        10.0_f32,
        0.0_f32,
        0.7_f32,
        80.0_f32,
        0.4_f32,
        sr,
    );
    let mut vintage = IronCoreTransformer::new(
        CoreMaterial::CustomVintage,
        10.0_f32,
        0.0_f32,
        0.7_f32,
        80.0_f32,
        0.4_f32,
        sr,
    );
    let mut diff_energy = 0.0_f32;
    for i in 0..1024 {
        let x = 0.55_f32 * sin_f32(TAU * 60.0_f32 * (i as f32) / sr);
        let yn = nickel.process(x);
        let yv = vintage.process(x);
        let d = yn - yv;
        diff_energy += d * d;
    }
    assert!(diff_energy > 1.0e-3_f32);

    let b_pos = vintage.bh_saturate(0.6_f32, 1.0_f32);
    let b_neg = vintage.bh_saturate(0.6_f32, -1.0_f32);
    assert!(abs_f32(b_pos - b_neg) > 0.01_f32);
}

#[test]
fn bypass_and_dry_mix_preserve_signal() {
    let mut proc_bypass = match VariMuTubeTransformerSaturator::new(
        48000.0_f32,
        VariMuConfig {
            bypassed: true,
            ..VariMuConfig::default()
        },
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (ol, or) = proc_bypass.process_sample_pair(0.42_f32, -0.31_f32);
    assert_eq!(ol, 0.42_f32);
    assert_eq!(or, -0.31_f32);

    let mut proc_dry = match VariMuTubeTransformerSaturator::new(
        48000.0_f32,
        VariMuConfig {
            dry_wet: 0.0_f32,
            ..VariMuConfig::default()
        },
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (dl, dr) = proc_dry.process_sample_pair(0.35_f32, -0.25_f32);
    assert!(abs_f32(dl - 0.35_f32) < 1.0e-5_f32);
    assert!(abs_f32(dr + 0.25_f32) < 1.0e-5_f32);
}

#[test]
fn block_and_interleaved_processing_and_error_guards() {
    let mut p = match VariMuTubeTransformerSaturator::with_default_config(48000.0_f32) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut empty_l = [0.0_f32; 0];
    let mut empty_r = [0.0_f32; 0];
    assert_eq!(
        p.process_stereo_block(&mut empty_l, &mut empty_r),
        Err(VariMuError::EmptyBlock)
    );
    assert_eq!(
        p.process_interleaved_stereo(&mut empty_l),
        Err(VariMuError::EmptyBlock)
    );

    let mut a = [0.1_f32; 4];
    let mut b = [0.1_f32; 3];
    assert_eq!(
        p.process_stereo_block(&mut a, &mut b),
        Err(VariMuError::BufferLengthMismatch)
    );

    let mut odd = [0.1_f32; 5];
    assert_eq!(
        p.process_interleaved_stereo(&mut odd),
        Err(VariMuError::BufferLengthMismatch)
    );

    let mut nan_l = [0.1_f32, f32::NAN];
    let mut ok_r = [0.1_f32, 0.2_f32];
    assert_eq!(
        p.process_stereo_block(&mut nan_l, &mut ok_r),
        Err(VariMuError::NonFiniteSample)
    );

    let mut p1 = p.clone();
    let mut p2 = p.clone();
    let mut left = [0.2_f32, 0.3_f32, -0.25_f32, 0.4_f32];
    let mut right = [-0.15_f32, 0.2_f32, 0.35_f32, -0.3_f32];
    let mut interleaved = [
        left[0], right[0], left[1], right[1], left[2], right[2], left[3], right[3],
    ];
    assert_eq!(p1.process_stereo_block(&mut left, &mut right), Ok(()));
    assert_eq!(p2.process_interleaved_stereo(&mut interleaved), Ok(()));

    for i in 0..4 {
        assert!(abs_f32(left[i] - interleaved[i * 2]) < 1.0e-6_f32);
        assert!(abs_f32(right[i] - interleaved[i * 2 + 1]) < 1.0e-6_f32);
    }
}

#[test]
fn presets_and_oversampling_modes_stay_finite_and_deterministic() {
    let presets = [
        VariMuConfig::mastering_glue(),
        VariMuConfig::vocal_velvet(),
        VariMuConfig::drum_bus_punch(),
        VariMuConfig::stereo_width_sculpt(),
        VariMuConfig::vintage_transformer_warm(),
    ];
    let rates = [44100.0_f32, 48000.0_f32, 96000.0_f32];

    for &cfg in &presets {
        assert_eq!(cfg.validate(), Ok(()));
        for &sr in &rates {
            let mut p1 = match VariMuTubeTransformerSaturator::new(sr, cfg) {
                Ok(p) => p,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
            let mut p2 = p1.clone();
            let mut buf1 = [0.0_f32; 512];
            let mut buf2 = [0.0_f32; 512];
            for i in 0..256 {
                let s = 0.45_f32 * sin_f32(TAU * 120.0_f32 * (i as f32) / sr);
                let (l1, r1) = p1.process_sample_pair(s, s * 0.7_f32);
                let (l2, r2) = p2.process_sample_pair(s, s * 0.7_f32);
                assert!(l1.is_finite() && r1.is_finite());
                assert_eq!(l1, l2);
                assert_eq!(r1, r2);
                buf1[i * 2] = l1;
                buf1[i * 2 + 1] = r1;
                buf2[i * 2] = l2;
                buf2[i * 2 + 1] = r2;
            }
            assert!(rms(&buf1) > 0.0_f32);
            assert!(peak_abs(&buf2) < 16.0_f32);
            let h = p1.estimate_harmonics(-6.0_f32, 55.0_f32);
            assert!(h.thd_percent.is_finite() && h.thd_percent > 0.0_f32);
        }
    }
}

#[test]
fn dc_blocker_and_meter_reset_work_correctly() {
    let mut blocker = DcBlocker::new(10.0_f32, 48000.0_f32);
    let mut last = 1.0_f32;
    for _ in 0..20000 {
        last = blocker.process(0.5_f32);
    }
    assert!(abs_f32(last) < 1.0e-3_f32);

    let mut proc = match VariMuTubeTransformerSaturator::with_default_config(48000.0_f32) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for i in 0..1024 {
        let s = 0.6_f32 * sin_f32(TAU * 100.0_f32 * (i as f32) / 48000.0_f32);
        let _ = proc.process_sample_pair(s, s);
    }
    let before = proc.meters();
    assert!(before.input_rms_db > DB_FLOOR);
    assert!(before.input_peak_db > DB_FLOOR);
    proc.reset_meters();
    let after = proc.meters();
    assert_eq!(after.input_rms_db, DB_FLOOR);
    assert_eq!(after.input_peak_db, DB_FLOOR);
    assert_eq!(after.clipped_samples, 0);
}

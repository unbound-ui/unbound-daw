use super::*;
use std::f64::consts::PI;

#[test]
fn test_presets_and_labels_zh() {
    let presets = [
        LoopWrapPreset::SeamlessPad,
        LoopWrapPreset::TightDrumLoop,
        LoopWrapPreset::VocalPhrase,
        LoopWrapPreset::AmbientBed,
        LoopWrapPreset::SampleExactLinear,
    ];
    for preset in presets {
        assert!(!preset.label_zh().is_empty());
        assert!(preset.config().validate().is_ok());
    }
    assert!(WrapCrossfadeCurve::EqualPowerSineCosine.is_equal_power());
    assert!(WrapCrossfadeCurve::EqualPowerSqrt.is_equal_power());
    assert!(!WrapCrossfadeCurve::Linear.is_equal_power());
    assert_eq!(WrapPlacementMode::Centered.to_string(), "居中对称重叠");
    assert_eq!(ZeroCrossPolicy::SnapNearest.to_string(), "吸附最近零交叉点");
    assert_eq!(
        LoopBoundaryAlignment::BlockAligned.to_string(),
        "音频块边界对齐"
    );
    assert_eq!(
        OverflowHandlePolicy::ClampToAvailable.to_string(),
        "自动钳位至可用范围"
    );
    assert_eq!(ZeroCrossSlope::Rising.to_string(), "上升沿过零");
}

#[test]
fn test_alignment_and_bar_conversion() {
    let aligned = align_sample_to_grid(130, 64, 1_000);
    assert_eq!(aligned, Ok(128));
    let rounded_up = align_sample_to_grid(165, 64, 1_000);
    assert_eq!(rounded_up, Ok(192));

    let region = LoopRegionSamples {
        start_sample: 130,
        end_sample: 1_002,
        source_total_samples: 2_048,
    };
    let res = align_loop_region(region, LoopBoundaryAlignment::BlockAligned, 64);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.start_sample, 128);
        assert_eq!(r.end_sample, 1_024);
    }

    let bar_samples = compute_bar_loop_samples(48_000, 120.0, 4, 2);
    assert_eq!(bar_samples, Ok(192_000));
    assert_eq!(ms_to_samples(48_000, 50.0), Ok(2_400));
    let ms = samples_to_ms(48_000, 2_400);
    assert!(ms.is_ok());
    if let Ok(v) = ms {
        assert!((v - 50.0).abs() < 1.0e-9);
    }
}

#[test]
fn test_weight_curves_equal_power_and_linear() {
    let linear_mid = evaluate_wrap_weights(WrapCrossfadeCurve::Linear, 0.5, 1.0, 0.0);
    assert!(linear_mid.is_ok());
    if let Ok(p) = linear_mid {
        assert!((p.fade_out - 0.5).abs() < 1.0e-12);
        assert!((p.fade_in - 0.5).abs() < 1.0e-12);
        assert!((p.linear_sum - 1.0).abs() < 1.0e-12);
    }

    let eq_mid = evaluate_wrap_weights(WrapCrossfadeCurve::EqualPowerSineCosine, 0.5, 1.0, 0.0);
    assert!(eq_mid.is_ok());
    if let Ok(p) = eq_mid {
        assert!((p.power_sum - 1.0).abs() < 1.0e-12);
    }

    let sqrt_mid = evaluate_wrap_weights(WrapCrossfadeCurve::EqualPowerSqrt, 0.5, 1.0, 0.0);
    assert!(sqrt_mid.is_ok());
    if let Ok(p) = sqrt_mid {
        assert!((p.power_sum - 1.0).abs() < 1.0e-12);
    }

    let smooth_mid =
        evaluate_wrap_weights(WrapCrossfadeCurve::EqualPowerSmoothStep, 0.37, 1.0, 0.0);
    assert!(smooth_mid.is_ok());
    if let Ok(p) = smooth_mid {
        assert!((p.power_sum - 1.0).abs() < 1.0e-12);
    }

    let cosine_mid = evaluate_wrap_weights(WrapCrossfadeCurve::EqualGainCosine, 0.5, 1.0, 0.0);
    assert!(cosine_mid.is_ok());
    if let Ok(p) = cosine_mid {
        assert!((p.linear_sum - 1.0).abs() < 1.0e-12);
    }

    let power_law = evaluate_wrap_weights(WrapCrossfadeCurve::CustomPowerLaw, 0.25, 2.0, 0.0);
    assert!(power_law.is_ok());
    if let Ok(p) = power_law {
        assert!((p.fade_out - 0.5625).abs() < 1.0e-12);
        assert!((p.fade_in - 0.0625).abs() < 1.0e-12);
    }
}

#[test]
fn test_curve_energy_audit_and_lut() {
    let audit = audit_wrap_curve_energy(WrapCrossfadeCurve::EqualPowerSineCosine, 65, 1.0, 0.0);
    assert!(audit.is_ok());
    if let Ok(a) = audit {
        assert_eq!(a.point_count, 65);
        assert!(a.monotonic_ok);
        assert!(a.max_power_error_db < 1.0e-6);
        assert!(a.digest_fnv1a64 != 0);
    }

    let lin_audit = audit_wrap_curve_energy(WrapCrossfadeCurve::Linear, 33, 1.0, 0.0);
    assert!(lin_audit.is_ok());
    if let Ok(a) = lin_audit {
        assert!(a.monotonic_ok);
        assert!((a.min_linear_sum - 1.0).abs() < 1.0e-12);
        assert!((a.max_linear_sum - 1.0).abs() < 1.0e-12);
    }

    assert_eq!(
        sample_wrap_weight_lut(WrapCrossfadeCurve::Linear, 1, 1.0, 0.0),
        Err(LoopXfadeWrapError::InvalidLutPointCount(1))
    );
}

#[test]
fn test_zero_cross_detection_and_snapping() {
    let mut wave = Vec::with_capacity(256);
    for i in 0..256 {
        let x = (i as f64) * 2.0 * PI / 32.0;
        wave.push(x.sin());
    }
    let rising = find_nearest_zero_cross(&wave, 33, 8, ZeroCrossSlope::Rising);
    assert!(rising.is_ok());
    if let Ok(Some(cand)) = rising {
        assert_eq!(cand.sample_index, 32);
        assert_eq!(cand.slope, ZeroCrossSlope::Rising);
    } else {
        assert!(false, "未找到预期的上升沿过零点");
    }

    let falling = find_nearest_zero_cross(&wave, 17, 8, ZeroCrossSlope::Falling);
    assert!(falling.is_ok());
    if let Ok(Some(cand)) = falling {
        assert_eq!(cand.sample_index, 16);
        assert_eq!(cand.slope, ZeroCrossSlope::Falling);
    } else {
        assert!(false, "未找到预期的下降沿过零点");
    }

    let dc = vec![0.5_f64; 64];
    let none_found = find_nearest_zero_cross(&dc, 32, 10, ZeroCrossSlope::Any);
    assert_eq!(none_found, Ok(None));
}

#[test]
fn test_resolve_wrap_window_modes_and_clamping() {
    let region = LoopRegionSamples {
        start_sample: 20,
        end_sample: 520,
        source_total_samples: 530,
    };
    let mut cfg = LoopWrapPreset::SeamlessPad.config();
    cfg.xfade_samples = 100;
    cfg.placement = WrapPlacementMode::Centered;
    cfg.overflow_policy = OverflowHandlePolicy::ClampToAvailable;

    let resolved = resolve_wrap_window(region, &cfg, None);
    assert!(resolved.is_ok());
    if let Ok(w) = resolved {
        assert!(w.clamped);
        assert_eq!(w.loop_len, 500);
        assert!(w.pre_len <= 20);
        assert!(w.post_len <= 10);
        assert!(w.pre_len + w.post_len <= w.xfade_len);
    }

    cfg.overflow_policy = OverflowHandlePolicy::StrictError;
    let strict_err = resolve_wrap_window(region, &cfg, None);
    assert_eq!(
        strict_err,
        Err(LoopXfadeWrapError::InsufficientPreRoll {
            available: 20,
            required: 50,
        })
    );

    let full_region = LoopRegionSamples {
        start_sample: 200,
        end_sample: 1_200,
        source_total_samples: 1_600,
    };
    cfg.placement = WrapPlacementMode::CustomRatio;
    cfg.custom_pre_ratio = 0.25;
    cfg.xfade_samples = 200;
    let custom_res = resolve_wrap_window(full_region, &cfg, None);
    assert!(custom_res.is_ok());
    if let Ok(w) = custom_res {
        assert!(!w.clamped);
        assert_eq!(w.pre_len, 50);
        assert_eq!(w.post_len, 150);
    }
}

#[test]
fn test_render_looped_seamless_sine_and_stats() {
    let ch = 2_usize;
    let frames = 2_048_usize;
    let mut source = Vec::with_capacity(frames * ch);
    for i in 0..frames {
        let s = ((i as f64) * 2.0 * PI / 64.0).sin() * 0.5;
        source.push(s);
        source.push(-s);
    }
    let region = LoopRegionSamples {
        start_sample: 256,
        end_sample: 1_280,
        source_total_samples: frames as u64,
    };
    let mut cfg = LoopWrapPreset::SeamlessPad.config();
    cfg.channel_count = ch;
    cfg.xfade_samples = 128;
    cfg.curve = WrapCrossfadeCurve::EqualPowerSineCosine;

    let window = resolve_wrap_window(region, &cfg, None);
    assert!(window.is_ok());
    if let Ok(w) = window {
        let rendered = render_looped_interleaved(&source, &w, &cfg, 3);
        assert!(rendered.is_ok());
        if let Ok((buf, stats)) = rendered {
            assert_eq!(buf.len(), 1_024 * 3 * ch);
            assert_eq!(stats.loop_count, 3);
            assert_eq!(stats.total_frames, 1_024 * 3);
            assert!(stats.peak_abs > 0.0 && stats.peak_abs <= 1.0);
            assert!(stats.rms > 0.0);
            assert!(stats.xfade_frames_applied > 0);
            assert!(stats.digest_fnv1a64 != 0);
            assert!(stats.seam_max_step < 0.25);
        }
    }
}

#[test]
fn test_render_linear_constant_signal_unity() {
    let ch = 1_usize;
    let frames = 1_024_usize;
    let source = vec![0.75_f64; frames * ch];
    let region = LoopRegionSamples {
        start_sample: 128,
        end_sample: 640,
        source_total_samples: frames as u64,
    };
    let mut cfg = LoopWrapPreset::SampleExactLinear.config();
    cfg.channel_count = ch;
    cfg.xfade_samples = 64;
    cfg.placement = WrapPlacementMode::Centered;
    cfg.curve = WrapCrossfadeCurve::Linear;

    let window = resolve_wrap_window(region, &cfg, None);
    assert!(window.is_ok());
    if let Ok(w) = window {
        let rendered = render_looped_interleaved(&source, &w, &cfg, 2);
        assert!(rendered.is_ok());
        if let Ok((buf, stats)) = rendered {
            for &v in &buf {
                assert!((v - 0.75).abs() < 1.0e-12);
            }
            assert!(stats.seam_max_step < 1.0e-12);
        }
    }
}

#[test]
fn test_error_paths_and_zh_messages() {
    let bad_region = LoopRegionSamples {
        start_sample: 500,
        end_sample: 400,
        source_total_samples: 1_000,
    };
    let err = bad_region.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.message_zh().contains("循环选区"));
        assert!(e.to_string().contains("500"));
    }

    let mut cfg = LoopXfadeWrapConfig::default_music_loop();
    cfg.sample_rate = 1_000;
    assert_eq!(
        cfg.validate(),
        Err(LoopXfadeWrapError::InvalidSampleRate(1_000))
    );

    cfg = LoopXfadeWrapConfig::default_music_loop();
    cfg.xfade_samples = 0;
    assert_eq!(cfg.validate(), Err(LoopXfadeWrapError::ZeroCrossfadeLength));

    cfg = LoopXfadeWrapConfig::default_music_loop();
    cfg.gain_compensation_db = 30.0;
    assert_eq!(
        cfg.validate(),
        Err(LoopXfadeWrapError::InvalidGainCompensationDb)
    );

    let dc = vec![0.4_f64; 128];
    let mut zc_cfg = LoopXfadeWrapConfig::default_music_loop();
    zc_cfg.zero_cross_policy = ZeroCrossPolicy::StrictRequire;
    zc_cfg.zero_cross_search_radius = 16;
    let region = LoopRegionSamples {
        start_sample: 40,
        end_sample: 100,
        source_total_samples: 128,
    };
    let zc_err = resolve_wrap_window(region, &zc_cfg, Some(&dc));
    assert!(matches!(
        zc_err,
        Err(LoopXfadeWrapError::ZeroCrossNotFound { .. })
    ));

    assert_eq!(
        evaluate_wrap_weights(WrapCrossfadeCurve::Linear, 1.5, 1.0, 0.0),
        Err(LoopXfadeWrapError::InvalidPhaseValue)
    );
    assert_eq!(
        compute_bar_loop_samples(48_000, 10.0, 4, 1),
        Err(LoopXfadeWrapError::InvalidTempoBpm)
    );
}

#[test]
fn test_planner_deterministic_ordering_and_digest() {
    let mut planner = LoopRegionWrapPlanner::new();
    let region_a = LoopRegionSamples {
        start_sample: 128,
        end_sample: 1_152,
        source_total_samples: 2_048,
    };
    let region_b = LoopRegionSamples {
        start_sample: 256,
        end_sample: 2_304,
        source_total_samples: 4_096,
    };
    let mut cfg_eq = LoopWrapPreset::SeamlessPad.config();
    cfg_eq.xfade_samples = 128;
    let mut cfg_lin = LoopWrapPreset::SampleExactLinear.config();
    cfg_lin.xfade_samples = 64;

    let res_b = planner.register_plan(20, String::from("主副歌桥段"), region_b, &cfg_lin, None);
    let res_a = planner.register_plan(10, String::from("前奏铺底"), region_a, &cfg_eq, None);
    assert!(res_a.is_ok());
    assert!(res_b.is_ok());
    assert_eq!(planner.count(), 2);
    assert_eq!(planner.total_xfade_samples(), 192);

    let ordered: Vec<u64> = planner.all_plans().iter().map(|p| p.region_id).collect();
    assert_eq!(ordered, vec![10, 20]);

    let dup_id = planner.register_plan(10, String::from("新标签"), region_a, &cfg_eq, None);
    assert_eq!(dup_id, Err(LoopXfadeWrapError::DuplicatePlanId(10)));

    let dup_label = planner.register_plan(30, String::from("前奏铺底"), region_a, &cfg_eq, None);
    assert_eq!(dup_label, Err(LoopXfadeWrapError::DuplicatePlanLabel));

    let empty_label = planner.register_plan(30, String::from("   "), region_a, &cfg_eq, None);
    assert_eq!(empty_label, Err(LoopXfadeWrapError::EmptyPlanLabel));

    let curve_counts = planner.audit_counts_by_curve();
    assert_eq!(curve_counts.get("等功率正弦余弦"), Some(&1));
    assert_eq!(curve_counts.get("线性等增益"), Some(&1));

    let d1 = planner.planner_digest();
    assert!(d1 != 0);
    assert!(planner.remove_plan(20).is_some());
    assert_eq!(planner.count(), 1);
    assert_ne!(planner.planner_digest(), d1);
}

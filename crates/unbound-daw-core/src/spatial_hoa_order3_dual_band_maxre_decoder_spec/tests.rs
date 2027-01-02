use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_acn_mapping_and_spherical_harmonics_orthonormality() {
    assert_eq!(hoa_order(), 3);
    assert_eq!(hoa_channel_count(), 16);

    let mut idx = 0usize;
    while idx < 16 {
        let (deg, ord) = match acn_to_degree_order(idx) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "意外错误：{e}");
                return;
            }
        };
        let roundtrip = match acn_index(deg, ord) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "意外错误：{e}");
                return;
            }
        };
        assert_eq!(roundtrip, idx);
        idx += 1;
    }

    assert!(acn_index(4, 0).is_err());
    assert!(acn_index(2, 3).is_err());
    assert!(acn_to_degree_order(16).is_err());

    let pts = fibonacci_sphere_points(2000);
    let inv_n = 1.0 / (pts.len() as f64);
    let mut gram = [[0.0; 16]; 16];
    for &(az, el) in &pts {
        let sh = evaluate_sh_with_convention(az, el, NormalizationConvention::N3d);
        for i in 0..16 {
            for j in 0..16 {
                gram[i][j] += sh[i] * sh[j] * inv_n;
            }
        }
    }

    for i in 0..16 {
        assert!(
            approx_eq(gram[i][i], 1.0, 0.03),
            "对角线 i={i} 期望约 1.0，实际 {}",
            gram[i][i]
        );
        for j in 0..16 {
            if i != j {
                assert!(
                    gram[i][j].abs() < 0.03,
                    "非对角线 ({i},{j}) 期望约 0.0，实际 {}",
                    gram[i][j]
                );
            }
        }
    }
}

#[test]
fn test_maxre_and_inphase_weights() {
    let basic = BandWeightingMode::Basic.order_weights();
    assert_eq!(basic, [1.0, 1.0, 1.0, 1.0]);

    let exact = BandWeightingMode::MaxReExact.order_weights();
    assert!(approx_eq(exact[0], 1.0, 1e-12));
    assert!(approx_eq(exact[1], 0.8611363115940526, 1e-12));
    assert!(approx_eq(exact[2], 0.6123336207187138, 1e-12));
    assert!(approx_eq(exact[3], 0.3047469849552060, 1e-12));
    assert!(exact[0] > exact[1] && exact[1] > exact[2] && exact[2] > exact[3]);

    let zotter = BandWeightingMode::MaxReZotterApprox.order_weights();
    assert!(approx_eq(zotter[1], exact[1], 0.002));
    assert!(approx_eq(zotter[2], exact[2], 0.002));
    assert!(approx_eq(zotter[3], exact[3], 0.002));

    let inphase = BandWeightingMode::InPhase.order_weights();
    assert!(approx_eq(inphase[0], 1.0, 1e-12));
    assert!(approx_eq(inphase[1], 0.6, 1e-12));
    assert!(approx_eq(inphase[2], 0.2, 1e-12));
    assert!(approx_eq(inphase[3], 1.0 / 35.0, 1e-12));

    let ch_w = BandWeightingMode::MaxReExact.channel_weights();
    assert_eq!(ch_w[0], exact[0]);
    assert_eq!(ch_w[3], exact[1]);
    assert_eq!(ch_w[8], exact[2]);
    assert_eq!(ch_w[15], exact[3]);
}

#[test]
fn test_crossover_lr4_lr8_unity_sum_and_phase() {
    let lr4 = CrossoverFilterBankSpec::build(CrossoverTopology::LinkwitzRiley4, 48_000.0, 450.0);
    assert_eq!(lr4.topology.biquad_stages(), 2);
    assert!(approx_eq(lr4.low_response_mag(450.0), 0.5, 1e-3));
    assert!(approx_eq(lr4.high_response_mag(450.0), 0.5, 1e-3));
    assert!(approx_eq(lr4.sum_response_mag(450.0), 1.0, 1e-3));
    assert!(approx_eq(lr4.sum_response_mag(100.0), 1.0, 1e-2));
    assert!(approx_eq(lr4.sum_response_mag(4_000.0), 1.0, 1e-2));
    assert!(lr4.phase_difference_deg(450.0).abs() < 1.0);

    let lr8 = CrossoverFilterBankSpec::build(CrossoverTopology::LinkwitzRiley8, 48_000.0, 500.0);
    assert_eq!(lr8.topology.biquad_stages(), 4);
    assert!(approx_eq(lr8.low_response_mag(500.0), 0.5, 1e-3));
    assert!(approx_eq(lr8.high_response_mag(500.0), 0.5, 1e-3));
    assert!(approx_eq(lr8.sum_response_mag(500.0), 1.0, 1e-3));

    let fir = CrossoverFilterBankSpec::build(CrossoverTopology::LinearPhaseFir, 48_000.0, 450.0);
    assert_eq!(fir.topology.biquad_stages(), 0);
    assert!(approx_eq(fir.sum_response_mag(450.0), 1.0, 1e-12));
    assert!(approx_eq(fir.phase_difference_deg(450.0), 0.0, 1e-12));
}

#[test]
fn test_tdesign24_dual_band_quality_and_checksum() {
    let cfg = DualBandDecoderConfig {
        sample_rate_hz: 48_000.0,
        crossover_hz: recommended_crossover_hz(343.0, 0.0875),
        crossover_topology: CrossoverTopology::LinkwitzRiley4,
        low_band_mode: BandWeightingMode::Basic,
        high_band_mode: BandWeightingMode::MaxReExact,
        gain_matching: GainMatchingMode::PreserveEnergy,
        solve_method: DecoderSolveMethod::PseudoInverse,
        input_convention: NormalizationConvention::Sn3d,
        regularization_lambda: 0.02,
        speed_of_sound_mps: 343.0,
        head_radius_m: 0.0875,
        apply_distance_delay: true,
        apply_distance_gain: false,
        include_lfe_metadata: true,
    };

    let spec = match DualBandHoaDecoderSpec::from_preset(SpeakerLayoutPreset::TDesign24, cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "构建 TDesign24 失败：{e}");
            return;
        }
    };

    assert_eq!(spec.full_range_speakers.len(), 24);
    assert!(spec.lfe_speaker_ids.is_empty());
    assert_eq!(spec.quality.effective_rank, 16);
    assert!(spec.quality.condition_number < 5.0);
    assert!(spec.quality.low_band.mean_rv > 0.85);
    assert!(spec.quality.high_band.mean_re > 0.78);
    assert!(spec.quality.high_band.mean_re_error_deg < 8.0);
    assert!(spec.quality.energy_balance_db.abs() < 1.5);
    assert!(spec.verify_checksum().is_ok());

    let summary = spec.format_summary_zh();
    assert!(summary.contains("三阶 HOA 双频段 Max-rE 解码器规范"));
    assert!(summary.contains("校验和"));

    let mut tampered = spec.clone();
    tampered.checksum ^= 1;
    assert!(tampered.verify_checksum().is_err());
}

#[test]
fn test_atmos_714_and_916_lfe_exclusion_and_solve_methods() {
    let cfg_pinv = DualBandDecoderConfig {
        solve_method: DecoderSolveMethod::PseudoInverse,
        gain_matching: GainMatchingMode::PreserveEnergy,
        regularization_lambda: 0.1,
        ..DualBandDecoderConfig::default()
    };
    let spec714 = match DualBandHoaDecoderSpec::from_preset(SpeakerLayoutPreset::Atmos714, cfg_pinv)
    {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "构建 7.1.4 失败：{e}");
            return;
        }
    };
    assert_eq!(spec714.full_range_speakers.len(), 11);
    assert!(spec714.lfe_speaker_ids.contains("LFE"));
    assert!(spec714.speaker_compensation("LFE").is_none());
    assert!(spec714.speaker_compensation("L").is_some());

    let cfg_epad = DualBandDecoderConfig {
        solve_method: DecoderSolveMethod::EnergyPreserving,
        gain_matching: GainMatchingMode::PreservePressure,
        regularization_lambda: 0.05,
        ..DualBandDecoderConfig::default()
    };
    let spec916 = match DualBandHoaDecoderSpec::from_preset(SpeakerLayoutPreset::Atmos916, cfg_epad)
    {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "构建 9.1.6 失败：{e}");
            return;
        }
    };
    assert_eq!(spec916.full_range_speakers.len(), 15);
    assert!(spec916.lfe_speaker_ids.contains("LFE"));
    assert!(spec916.high_matrix.frobenius_norm > 0.0);

    let cfg_samp = DualBandDecoderConfig {
        solve_method: DecoderSolveMethod::Sampling,
        gain_matching: GainMatchingMode::None,
        ..DualBandDecoderConfig::default()
    };
    let spec_ico =
        match DualBandHoaDecoderSpec::from_preset(SpeakerLayoutPreset::Icosahedron12, cfg_samp) {
            Ok(s) => s,
            Err(e) => {
                assert!(false, "构建 Icosahedron12 失败：{e}");
                return;
            }
        };
    assert_eq!(spec_ico.full_range_speakers.len(), 12);
    assert!(approx_eq(
        spec_ico.high_matrix.band_gain_compensation,
        1.0,
        1e-12
    ));
}

#[test]
fn test_distance_delay_compensation_and_validation_errors() {
    let custom = vec![
        SpeakerPosition::new("Near", 30.0, 0.0, 1.5).with_trim_db(-1.5),
        SpeakerPosition::new("Far", -30.0, 0.0, 3.215).with_polarity_inverted(true),
        SpeakerPosition::new("Center", 0.0, 0.0, 2.0).with_weight(1.2),
        SpeakerPosition::new("Back", 180.0, 0.0, 2.0),
    ];
    let spec = match DualBandHoaDecoderSpec::build(
        "自定义不等距测试",
        SpeakerLayoutPreset::Custom,
        custom,
        DualBandDecoderConfig::default(),
    ) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "自定义布局失败：{e}");
            return;
        }
    };
    let near = match spec.speaker_compensation("Near") {
        Some(c) => c,
        None => {
            assert!(false, "缺少 Near 补偿");
            return;
        }
    };
    let far = match spec.speaker_compensation("Far") {
        Some(c) => c,
        None => {
            assert!(false, "缺少 Far 补偿");
            return;
        }
    };
    assert!(approx_eq(far.delay_ms, 0.0, 1e-9));
    assert_eq!(far.delay_samples, 0);
    assert!(far.invert_polarity);
    assert!(approx_eq(near.delay_ms, 5.0, 1e-6));
    assert_eq!(near.delay_samples, 240);

    let mut bad_cfg = DualBandDecoderConfig::default();
    bad_cfg.sample_rate_hz = 100.0;
    let err = DualBandHoaDecoderSpec::from_preset(SpeakerLayoutPreset::Quad40, bad_cfg);
    assert!(err.is_err());

    let dup = vec![
        SpeakerPosition::new("A", 0.0, 0.0, 2.0),
        SpeakerPosition::new("A", 90.0, 0.0, 2.0),
    ];
    let err_dup = DualBandHoaDecoderSpec::build(
        "重复测试",
        SpeakerLayoutPreset::Custom,
        dup,
        DualBandDecoderConfig::default(),
    );
    assert!(err_dup.is_err());

    let err_empty = DualBandHoaDecoderSpec::build(
        "空布局",
        SpeakerLayoutPreset::Custom,
        Vec::new(),
        DualBandDecoderConfig::default(),
    );
    assert!(err_empty.is_err());

    let err_lfe_only = DualBandHoaDecoderSpec::build(
        "仅 LFE",
        SpeakerLayoutPreset::Custom,
        vec![SpeakerPosition::new("LFE", 0.0, 0.0, 2.0).with_lfe(true)],
        DualBandDecoderConfig::default(),
    );
    assert!(err_lfe_only.is_err());

    let err_dist = SpeakerPosition::new("Bad", 0.0, 0.0, 0.05).validate();
    assert!(err_dist.is_err());
    if let Err(e) = err_dist {
        assert!(e.message_zh().contains("距离"));
    }
}

#[test]
fn test_realtime_processor_sanitization_and_registry() {
    let spec = match DualBandHoaDecoderSpec::from_preset(
        SpeakerLayoutPreset::Cube8,
        DualBandDecoderConfig::default(),
    ) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "构建 Cube8 失败：{e}");
            return;
        }
    };

    let mut rt = DualBandHoaDecoderRt::from_spec(&spec);
    let mut out = vec![0.0; 8];
    let mut wrong_out = vec![0.0; 4];
    let sh_front = evaluate_sh_sn3d(0.0, 0.0);

    assert!(rt.process_frame(&sh_front, &mut wrong_out).is_err());

    let mut i = 0usize;
    while i < 128 {
        if let Err(e) = rt.process_frame(&sh_front, &mut out) {
            assert!(false, "实时处理失败：{e}");
            return;
        }
        for &v in &out {
            assert!(v.is_finite());
        }
        i += 1;
    }

    let mut bad_frame = [0.0; 16];
    bad_frame[0] = f64::NAN;
    bad_frame[1] = f64::INFINITY;
    bad_frame[2] = 1.0e-30;
    assert!(rt.process_frame(&bad_frame, &mut out).is_ok());
    assert_eq!(rt.sanitized_sample_count(), 2);
    for &v in &out {
        assert!(v.is_finite());
    }

    rt.reset();
    assert_eq!(rt.sanitized_sample_count(), 0);

    let mut reg = DecoderSpecRegistry::new();
    assert!(reg.is_empty());
    reg.insert("cube8", spec);
    assert_eq!(reg.len(), 1);
    assert_eq!(reg.keys(), vec!["cube8".to_string()]);
    assert!(reg.get("cube8").is_ok());
    assert!(reg.get("missing").is_err());
}

#[test]
fn test_all_enum_labels_zh_and_low_band_decode() {
    let spec = match DualBandHoaDecoderSpec::from_preset(
        SpeakerLayoutPreset::TDesign24,
        DualBandDecoderConfig::default(),
    ) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "构建 TDesign24 失败：{e}");
            return;
        }
    };
    let sh = evaluate_sh_sn3d(45.0, 30.0);
    let mut out = vec![0.0; 24];
    assert!(spec.low_matrix.decode_frame(&sh, &mut out).is_ok());
    let mut bad = vec![0.0; 3];
    assert!(spec.low_matrix.decode_frame(&sh, &mut bad).is_err());

    assert!(!NormalizationConvention::N3d.label_zh().is_empty());
    assert!(!NormalizationConvention::Fuma.label_zh().is_empty());
    assert!(!BandWeightingMode::Basic.label_zh().is_empty());
    assert!(!BandWeightingMode::MaxReExact.label_zh().is_empty());
    assert!(!BandWeightingMode::MaxReZotterApprox.label_zh().is_empty());
    assert!(!BandWeightingMode::InPhase.label_zh().is_empty());
    assert!(!CrossoverTopology::LinkwitzRiley4.label_zh().is_empty());
    assert!(!CrossoverTopology::LinkwitzRiley8.label_zh().is_empty());
    assert!(!CrossoverTopology::LinearPhaseFir.label_zh().is_empty());
    assert!(!GainMatchingMode::PreserveEnergy.label_zh().is_empty());
    assert!(!GainMatchingMode::PreservePressure.label_zh().is_empty());
    assert!(!GainMatchingMode::None.label_zh().is_empty());
    assert!(!DecoderSolveMethod::Sampling.label_zh().is_empty());
    assert!(!DecoderSolveMethod::PseudoInverse.label_zh().is_empty());
    assert!(!DecoderSolveMethod::EnergyPreserving.label_zh().is_empty());
    assert!(!SpeakerLayoutPreset::Atmos712.label_zh().is_empty());
    assert!(!SpeakerLayoutPreset::Atmos914.label_zh().is_empty());
    assert!(!SpeakerLayoutPreset::Stereo20.label_zh().is_empty());
    assert!(!SpeakerLayoutPreset::Surround51.label_zh().is_empty());
    assert!(!SpeakerLayoutPreset::Octahedron6.label_zh().is_empty());
}

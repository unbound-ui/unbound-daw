use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn order_channel_counts_and_acn_mapping() {
    assert_eq!(
        AmbisonicOrder::First.channel_count(DimensionMode::Full3D),
        4
    );
    assert_eq!(
        AmbisonicOrder::Second.channel_count(DimensionMode::Full3D),
        9
    );
    assert_eq!(
        AmbisonicOrder::Third.channel_count(DimensionMode::Full3D),
        16
    );
    assert_eq!(
        AmbisonicOrder::Seventh.channel_count(DimensionMode::Full3D),
        64
    );
    assert_eq!(
        AmbisonicOrder::First.channel_count(DimensionMode::Horizontal2D),
        3
    );
    assert_eq!(
        AmbisonicOrder::Third.channel_count(DimensionMode::Horizontal2D),
        7
    );

    let ch3d = build_acn_channels(AmbisonicOrder::Third, DimensionMode::Full3D);
    assert_eq!(ch3d.len(), 16);
    for (idx, spec) in ch3d.iter().enumerate() {
        assert_eq!(spec.acn, idx);
        let expected = ((spec.order as isize) * (spec.order as isize)
            + (spec.order as isize)
            + spec.degree) as usize;
        assert_eq!(expected, spec.acn);
    }

    let ch2d = build_acn_channels(AmbisonicOrder::Second, DimensionMode::Horizontal2D);
    assert_eq!(ch2d.len(), 5);
    assert_eq!(
        ch2d[0],
        AcnChannelSpec {
            acn: 0,
            order: 0,
            degree: 0
        }
    );
    assert_eq!(
        ch2d[1],
        AcnChannelSpec {
            acn: 1,
            order: 1,
            degree: -1
        }
    );
    assert_eq!(
        ch2d[2],
        AcnChannelSpec {
            acn: 2,
            order: 1,
            degree: 1
        }
    );
    assert_eq!(
        ch2d[3],
        AcnChannelSpec {
            acn: 3,
            order: 2,
            degree: -2
        }
    );
    assert_eq!(
        ch2d[4],
        AcnChannelSpec {
            acn: 4,
            order: 2,
            degree: 2
        }
    );
}

#[test]
fn max_re_3d_matches_legendre_roots() -> Result<(), String> {
    let (w1, r1) = compute_raw_order_weights(
        AmbisonicOrder::First,
        DimensionMode::Full3D,
        DecodeWeightingMode::MaxRe,
        None,
    )
    .map_err(|e| e.to_string())?;
    let expected_foa = 1.0_f64 / 3.0_f64.sqrt();
    assert!(approx_eq(r1, expected_foa, 1e-10));
    assert!(approx_eq(w1[0], 1.0, 1e-12));
    assert!(approx_eq(w1[1], expected_foa, 1e-10));

    let (w3, r3) = compute_raw_order_weights(
        AmbisonicOrder::Third,
        DimensionMode::Full3D,
        DecodeWeightingMode::MaxRe,
        None,
    )
    .map_err(|e| e.to_string())?;
    let expected_hoa3 = ((3.0 + 2.0 * (6.0_f64 / 5.0).sqrt()) / 7.0).sqrt();
    assert!(approx_eq(r3, expected_hoa3, 1e-10));
    assert!(approx_eq(legendre_poly(4, r3), 0.0, 1e-10));
    assert!(approx_eq(w3[0], 1.0, 1e-12));
    assert!(w3[0] > w3[1] && w3[1] > w3[2] && w3[2] > w3[3]);
    assert!(w3[3] > 0.0);
    Ok(())
}

#[test]
fn max_re_2d_and_in_phase_weights() -> Result<(), String> {
    let (w2d, r2d) = compute_raw_order_weights(
        AmbisonicOrder::Third,
        DimensionMode::Horizontal2D,
        DecodeWeightingMode::MaxRe,
        None,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(w2d.len(), 4);
    assert!(approx_eq(r2d, (PI / 8.0).cos(), 1e-12));
    for (l, &w) in w2d.iter().enumerate() {
        assert!(approx_eq(w, ((l as f64) * PI / 8.0).cos(), 1e-12));
    }

    let (ip3, _) = compute_raw_order_weights(
        AmbisonicOrder::Third,
        DimensionMode::Full3D,
        DecodeWeightingMode::InPhase,
        None,
    )
    .map_err(|e| e.to_string())?;
    assert!(approx_eq(ip3[0], 1.0, 1e-12));
    assert!(approx_eq(ip3[1], 9.0 / 12.0, 1e-12));
    assert!(approx_eq(ip3[2], 36.0 / 120.0, 1e-12));
    assert!(approx_eq(ip3[3], 36.0 / 720.0, 1e-12));
    assert!(ip3[0] > ip3[1] && ip3[1] > ip3[2] && ip3[2] > ip3[3]);
    Ok(())
}

#[test]
fn energy_and_amplitude_normalization_profiles() -> Result<(), String> {
    let energy_prof = build_order_weight_profile(
        AmbisonicOrder::Third,
        DimensionMode::Full3D,
        DecodeWeightingMode::MaxRe,
        GainNormalization::PreserveEnergy,
        None,
    )
    .map_err(|e| e.to_string())?;
    let mut weighted_energy = 0.0;
    for (l, &g) in energy_prof.scaled_weights.iter().enumerate() {
        weighted_energy += ((2 * l + 1) as f64) * g * g;
    }
    assert!(approx_eq(weighted_energy, 16.0, 1e-10));

    let amp_prof = build_order_weight_profile(
        AmbisonicOrder::Third,
        DimensionMode::Full3D,
        DecodeWeightingMode::InPhase,
        GainNormalization::PreserveAmplitude,
        None,
    )
    .map_err(|e| e.to_string())?;
    let mut weighted_amp = 0.0;
    for (l, &g) in amp_prof.scaled_weights.iter().enumerate() {
        weighted_amp += ((2 * l + 1) as f64) * g;
    }
    assert!(approx_eq(weighted_amp, 16.0, 1e-10));
    Ok(())
}

#[test]
fn dual_band_compile_and_lfe_exclusion() -> Result<(), String> {
    let mut db = DualBandCrossoverSpec::default_for_order(AmbisonicOrder::Third, 48000.0);
    db.topology = CrossoverTopology::LinearPhaseFir;
    db.low_band_mode = DecodeWeightingMode::Basic;
    db.high_band_mode = DecodeWeightingMode::MaxRe;
    db.high_band_trim_db = -1.5;
    assert!(db.estimated_group_delay_samples() >= 32);

    let cfg = DecoderConfig {
        order: AmbisonicOrder::Third,
        dimension: DimensionMode::Full3D,
        ordering: ChannelOrdering::Acn,
        normalization_scheme: NormalizationScheme::Sn3d,
        weighting_mode: DecodeWeightingMode::DualBand,
        gain_normalization: GainNormalization::PreserveEnergy,
        custom_weights: None,
        dual_band: Some(db),
        speakers: SpeakerLayoutPreset::Atmos714.build_speakers(),
    };
    let plan = compile_decoder_plan(&cfg).map_err(|e| e.to_string())?;
    assert_eq!(plan.low_matrix.speaker_count(), 11);
    assert!(plan.lfe_speaker_ids.contains(&4));
    assert!(plan.high_matrix.is_some());
    assert!(plan.high_band_weights.is_some());
    Ok(())
}

#[test]
fn quality_evaluation_max_re_improves_r_e_over_basic() -> Result<(), String> {
    let speakers = SpeakerLayoutPreset::Icosahedron12.build_speakers();
    let test_dirs = [
        (0.0, 0.0),
        (45.0, 15.0),
        (-90.0, 0.0),
        (135.0, -20.0),
        (0.0, 60.0),
        (-150.0, 35.0),
    ];

    let basic_plan = compile_decoder_plan(&DecoderConfig {
        order: AmbisonicOrder::Third,
        dimension: DimensionMode::Full3D,
        ordering: ChannelOrdering::Acn,
        normalization_scheme: NormalizationScheme::N3d,
        weighting_mode: DecodeWeightingMode::Basic,
        gain_normalization: GainNormalization::PreserveEnergy,
        custom_weights: None,
        dual_band: None,
        speakers: speakers.clone(),
    })
    .map_err(|e| e.to_string())?;

    let max_re_plan = compile_decoder_plan(&DecoderConfig {
        order: AmbisonicOrder::Third,
        dimension: DimensionMode::Full3D,
        ordering: ChannelOrdering::Acn,
        normalization_scheme: NormalizationScheme::N3d,
        weighting_mode: DecodeWeightingMode::MaxRe,
        gain_normalization: GainNormalization::PreserveEnergy,
        custom_weights: None,
        dual_band: None,
        speakers: speakers.clone(),
    })
    .map_err(|e| e.to_string())?;

    let q_basic = evaluate_decoder_quality(&basic_plan, &speakers, &test_dirs, false)
        .map_err(|e| e.to_string())?;
    let q_max_re = evaluate_decoder_quality(&max_re_plan, &speakers, &test_dirs, false)
        .map_err(|e| e.to_string())?;

    assert_eq!(q_basic.sample_count, 6);
    assert_eq!(q_max_re.sample_count, 6);
    assert!(q_max_re.mean_r_e > q_basic.mean_r_e);
    assert!(q_max_re.max_r_e_angle_error_deg < 25.0);
    Ok(())
}

#[test]
fn registry_fingerprint_is_deterministic_and_sensitive() -> Result<(), String> {
    let mut cfg = DecoderConfig {
        order: AmbisonicOrder::First,
        dimension: DimensionMode::Full3D,
        ordering: ChannelOrdering::Acn,
        normalization_scheme: NormalizationScheme::Sn3d,
        weighting_mode: DecodeWeightingMode::MaxRe,
        gain_normalization: GainNormalization::PreserveEnergy,
        custom_weights: None,
        dual_band: None,
        speakers: SpeakerLayoutPreset::Cube80.build_speakers(),
    };

    let mut reg = DecodeSpecRegistry::new();
    let fp1 = reg
        .register("cube_foa_maxre", &cfg)
        .map_err(|e| e.to_string())?;
    let fp2 = reg
        .register("cube_foa_maxre_dup", &cfg)
        .map_err(|e| e.to_string())?;
    assert_eq!(fp1, fp2);
    assert_eq!(reg.len(), 2);

    cfg.weighting_mode = DecodeWeightingMode::InPhase;
    let fp3 = reg
        .register("cube_foa_inphase", &cfg)
        .map_err(|e| e.to_string())?;
    assert_ne!(fp1, fp3);
    assert!(!reg.is_empty());
    Ok(())
}

#[test]
fn validation_errors_report_simplified_chinese() {
    let err_order = AmbisonicOrder::from_usize(9);
    assert!(matches!(
        err_order,
        Err(DecodeSpecError::UnsupportedOrder { order: 9 })
    ));
    if let Err(e) = err_order {
        assert!(e.message_zh().contains("不支持"));
        assert!(e.to_string().contains("9"));
    }

    let err_norm = compile_decoder_plan(&DecoderConfig {
        order: AmbisonicOrder::Fourth,
        dimension: DimensionMode::Full3D,
        ordering: ChannelOrdering::Acn,
        normalization_scheme: NormalizationScheme::Fuma,
        weighting_mode: DecodeWeightingMode::MaxRe,
        gain_normalization: GainNormalization::PreserveEnergy,
        custom_weights: None,
        dual_band: None,
        speakers: SpeakerLayoutPreset::Atmos916.build_speakers(),
    });
    assert!(matches!(
        err_norm,
        Err(DecodeSpecError::IncompatibleNormalization { .. })
    ));
    if let Err(e) = err_norm {
        assert!(e.message_zh().contains("归一化"));
    }

    let err_custom = compile_decoder_plan(&DecoderConfig {
        order: AmbisonicOrder::Second,
        dimension: DimensionMode::Full3D,
        ordering: ChannelOrdering::Acn,
        normalization_scheme: NormalizationScheme::Sn3d,
        weighting_mode: DecodeWeightingMode::Custom,
        gain_normalization: GainNormalization::None,
        custom_weights: Some(vec![1.0, 0.5]),
        dual_band: None,
        speakers: SpeakerLayoutPreset::Cube80.build_speakers(),
    });
    assert!(matches!(
        err_custom,
        Err(DecodeSpecError::InvalidCustomWeightCount {
            expected: 3,
            actual: 2
        })
    ));

    let err_nested = compile_decoder_plan(&DecoderConfig {
        order: AmbisonicOrder::First,
        dimension: DimensionMode::Horizontal2D,
        ordering: ChannelOrdering::Acn,
        normalization_scheme: NormalizationScheme::Sn2d,
        weighting_mode: DecodeWeightingMode::DualBand,
        gain_normalization: GainNormalization::PreserveEnergy,
        custom_weights: None,
        dual_band: Some(DualBandCrossoverSpec {
            crossover_hz: 800.0,
            sample_rate_hz: 48000.0,
            topology: CrossoverTopology::LinkwitzRiley4,
            low_band_mode: DecodeWeightingMode::DualBand,
            high_band_mode: DecodeWeightingMode::MaxRe,
            high_band_trim_db: 0.0,
        }),
        speakers: SpeakerLayoutPreset::Octagon80.build_speakers(),
    });
    assert!(matches!(
        err_nested,
        Err(DecodeSpecError::NestedDualBandNotAllowed)
    ));
}

use super::{
    AmbisonicsOrder, ChannelOrdering, DecoderTopology, DirectionDeg, HoaDecoderSpecError, Matrix,
    ShelfCrossoverSpec, SpeakerLayout, SpeakerPosition, SphericalNormalization, WeightingProfile,
    compute_modal_weights, convert_norm_factor, energy_compensation_gain,
    evaluate_direction_metrics, evaluate_sh_basis, in_phase_degree_weights, largest_legendre_root,
    legendre_poly_and_deriv, max_re_approx_weight, max_re_degree_weights, preset_5_1_layout,
    preset_7_1_4_layout, preset_cube_layout, preset_dodecahedron_layout, preset_octahedron_layout,
    preset_quad_layout, recommended_shelf_crossover_hz, run_acoustic_audit,
    synthesize_dual_band_decoder,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_order_and_channel_counts_and_formats() -> Result<(), HoaDecoderSpecError> {
    assert!(AmbisonicsOrder::new(0).is_err());
    assert!(AmbisonicsOrder::new(8).is_err());
    for n in 1..=7 {
        let ord = AmbisonicsOrder::new(n)?;
        assert_eq!(ord.get(), n);
        assert_eq!(ord.channel_count(), (n + 1) * (n + 1));
        assert_eq!(ord.horizontal_channel_count(), 2 * n + 1);
        assert!(ChannelOrdering::Acn.validate_for_order(ord).is_ok());
        assert!(SphericalNormalization::Sn3d.validate_for_order(ord).is_ok());
        assert!(SphericalNormalization::N3d.validate_for_order(ord).is_ok());
        if n <= 3 {
            assert!(ChannelOrdering::Fuma.validate_for_order(ord).is_ok());
            assert!(
                SphericalNormalization::FumaNorm
                    .validate_for_order(ord)
                    .is_ok()
            );
        } else {
            assert!(ChannelOrdering::Fuma.validate_for_order(ord).is_err());
            assert!(
                SphericalNormalization::FumaNorm
                    .validate_for_order(ord)
                    .is_err()
            );
        }
    }
    Ok(())
}

#[test]
fn test_sn3d_n3d_fuma_conversion_factors() -> Result<(), HoaDecoderSpecError> {
    for l in 0..=5 {
        let to_n3d =
            convert_norm_factor(l, SphericalNormalization::Sn3d, SphericalNormalization::N3d)?;
        let back =
            convert_norm_factor(l, SphericalNormalization::N3d, SphericalNormalization::Sn3d)?;
        assert!(approx_eq(to_n3d, ((2 * l + 1) as f64).sqrt(), 1e-12));
        assert!(approx_eq(to_n3d * back, 1.0, 1e-12));
    }
    let w_fuma = convert_norm_factor(
        0,
        SphericalNormalization::Sn3d,
        SphericalNormalization::FumaNorm,
    )?;
    assert!(approx_eq(w_fuma, 1.0 / 2.0_f64.sqrt(), 1e-12));
    assert!(
        convert_norm_factor(
            4,
            SphericalNormalization::Sn3d,
            SphericalNormalization::FumaNorm
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn test_real_sh_basis_first_order_cardinal_directions() -> Result<(), HoaDecoderSpecError> {
    let ord = AmbisonicsOrder::new(1)?;
    let front = evaluate_sh_basis(
        ord,
        SphericalNormalization::Sn3d,
        DirectionDeg::new(0.0, 0.0, "F")?,
    )?;
    assert!(approx_eq(front[0], 1.0, 1e-12));
    assert!(approx_eq(front[1], 0.0, 1e-12));
    assert!(approx_eq(front[2], 0.0, 1e-12));
    assert!(approx_eq(front[3], 1.0, 1e-12));

    let left = evaluate_sh_basis(
        ord,
        SphericalNormalization::Sn3d,
        DirectionDeg::new(90.0, 0.0, "L")?,
    )?;
    assert!(approx_eq(left[0], 1.0, 1e-12));
    assert!(approx_eq(left[1], 1.0, 1e-12));
    assert!(approx_eq(left[2], 0.0, 1e-12));
    assert!(approx_eq(left[3], 0.0, 1e-12));

    let top = evaluate_sh_basis(
        ord,
        SphericalNormalization::Sn3d,
        DirectionDeg::new(0.0, 90.0, "T")?,
    )?;
    assert!(approx_eq(top[0], 1.0, 1e-12));
    assert!(approx_eq(top[1], 0.0, 1e-12));
    assert!(approx_eq(top[2], 1.0, 1e-12));
    assert!(approx_eq(top[3], 0.0, 1e-12));
    Ok(())
}

#[test]
fn test_max_re_exact_roots_match_legendre_and_approx() -> Result<(), HoaDecoderSpecError> {
    for n in 1..=7 {
        let ord = AmbisonicsOrder::new(n)?;
        let x0 = largest_legendre_root(n + 1)?;
        let (p_val, _) = legendre_poly_and_deriv(n + 1, x0);
        assert!(p_val.abs() < 1e-11);

        let w = max_re_degree_weights(ord)?;
        assert_eq!(w.len(), n + 1);
        assert!(approx_eq(w[0], 1.0, 1e-12));
        for l in 1..=n {
            assert!(w[l] > 0.0 && w[l] < w[l - 1]);
        }
        let approx_l1 = max_re_approx_weight(ord, 1);
        assert!(approx_eq(w[1], approx_l1, 0.005));
    }
    let w1 = max_re_degree_weights(AmbisonicsOrder::new(1)?)?;
    assert!(approx_eq(w1[1], (1.0_f64 / 3.0_f64).sqrt(), 1e-12));
    let w2 = max_re_degree_weights(AmbisonicsOrder::new(2)?)?;
    assert!(approx_eq(w2[1], (3.0_f64 / 5.0_f64).sqrt(), 1e-12));
    assert!(approx_eq(
        w2[2],
        0.5 * (3.0 * (3.0_f64 / 5.0_f64) - 1.0),
        1e-12
    ));
    Ok(())
}

#[test]
fn test_in_phase_modal_weights_and_energy_gain() -> Result<(), HoaDecoderSpecError> {
    for n in 1..=5 {
        let ord = AmbisonicsOrder::new(n)?;
        let w = in_phase_degree_weights(ord);
        assert_eq!(w.len(), n + 1);
        assert!(approx_eq(w[0], 1.0, 1e-12));
        for l in 1..=n {
            assert!(w[l] > 0.0 && w[l] < w[l - 1]);
        }
        let g = energy_compensation_gain(ord, &w)?;
        assert!(g > 1.0 && g.is_finite());
    }
    let ord3 = AmbisonicsOrder::new(3)?;
    let custom = compute_modal_weights(ord3, &WeightingProfile::Custom(vec![1.0, 0.8, 0.5, 0.2]))?;
    assert_eq!(custom.len(), 16);
    assert!(compute_modal_weights(ord3, &WeightingProfile::Custom(vec![1.0, 0.5])).is_err());
    Ok(())
}

#[test]
fn test_recommended_shelf_crossover_scales_with_order() -> Result<(), HoaDecoderSpecError> {
    let f1 = recommended_shelf_crossover_hz(AmbisonicsOrder::new(1)?, 0.0875, 343.0)?;
    let f3 = recommended_shelf_crossover_hz(AmbisonicsOrder::new(3)?, 0.0875, 343.0)?;
    assert!(approx_eq(f3, f1 * 3.0, 1e-9));
    let spec = ShelfCrossoverSpec::default_for_order(AmbisonicsOrder::new(3)?, 48_000.0)?;
    let (lp, hp) = spec.lr4_band_magnitudes(spec.crossover_hz);
    assert!(approx_eq(lp, 0.5, 1e-12));
    assert!(approx_eq(hp, 0.5, 1e-12));
    assert!(approx_eq(lp + hp, 1.0, 1e-12));
    assert!(recommended_shelf_crossover_hz(AmbisonicsOrder::new(1)?, 0.001, 343.0).is_err());
    assert!(recommended_shelf_crossover_hz(AmbisonicsOrder::new(1)?, 0.1, 100.0).is_err());
    Ok(())
}

#[test]
fn test_matrix_invert_and_pseudoinverse_accuracy() -> Result<(), HoaDecoderSpecError> {
    let m = Matrix::new(2, 2, vec![4.0, 7.0, 2.0, 6.0])?;
    let inv = m.invert_square()?;
    let prod = m.multiply(&inv)?;
    assert!(approx_eq(prod.get(0, 0), 1.0, 1e-12));
    assert!(approx_eq(prod.get(1, 1), 1.0, 1e-12));
    assert!(approx_eq(prod.get(0, 1), 0.0, 1e-12));
    assert!(approx_eq(prod.get(1, 0), 0.0, 1e-12));

    let singular = Matrix::new(2, 2, vec![1.0, 2.0, 2.0, 4.0])?;
    assert!(singular.invert_square().is_err());

    let reg_pinv = singular.pseudoinverse_regularized(1e-2)?;
    assert!(reg_pinv.frobenius_norm().is_finite());
    Ok(())
}

#[test]
fn test_synthesize_dual_band_decoder_quad_order1() -> Result<(), HoaDecoderSpecError> {
    let layout = preset_quad_layout()?;
    let stats = layout.spherical_stats();
    assert_eq!(stats.active_main_speakers, 4);
    assert_eq!(stats.lfe_channels, 0);
    assert!(stats.centroid_norm < 1e-12);
    assert!(approx_eq(stats.min_separation_deg, 90.0, 1e-9));

    let spec = ShelfCrossoverSpec::default_for_order(AmbisonicsOrder::new(1)?, 48_000.0)?;
    let dec =
        synthesize_dual_band_decoder(&layout, &spec, DecoderTopology::EnergyPreserving, 1e-3)?;
    assert_eq!(dec.low_band_matrix.rows, 4);
    assert_eq!(dec.low_band_matrix.cols, 4);
    assert!(dec.verify_checksum().is_ok());
    assert!(dec.high_band_energy_gain > dec.low_band_energy_gain);
    Ok(())
}

#[test]
fn test_synthesize_dual_band_decoder_dodecahedron_order3() -> Result<(), HoaDecoderSpecError> {
    let layout = preset_dodecahedron_layout()?;
    let stats = layout.spherical_stats();
    assert_eq!(stats.active_main_speakers, 20);
    assert!(stats.centroid_norm < 1e-10);

    let spec = ShelfCrossoverSpec::default_for_order(AmbisonicsOrder::new(3)?, 48_000.0)?;
    let dec = synthesize_dual_band_decoder(&layout, &spec, DecoderTopology::ModeMatching, 0.0)?;
    assert_eq!(dec.low_band_matrix.rows, 20);
    assert_eq!(dec.low_band_matrix.cols, 16);
    assert!(dec.verify_checksum().is_ok());

    let dirs = vec![
        DirectionDeg::new(0.0, 0.0, "F")?,
        DirectionDeg::new(60.0, 20.0, "FLH")?,
        DirectionDeg::new(-120.0, -15.0, "RRL")?,
        DirectionDeg::new(0.0, 80.0, "ZEN")?,
    ];
    let low_audit = run_acoustic_audit(&dec, &dirs, false)?;
    let high_audit = run_acoustic_audit(&dec, &dirs, true)?;
    let low_re = low_audit
        .summary_metrics
        .get("r_e_mean")
        .copied()
        .unwrap_or(0.0);
    let high_re = high_audit
        .summary_metrics
        .get("r_e_mean")
        .copied()
        .unwrap_or(0.0);
    assert!(high_re > low_re);
    assert!(high_re > 0.7);
    let high_re_err = high_audit
        .summary_metrics
        .get("r_e_error_max_deg")
        .copied()
        .unwrap_or(180.0);
    assert!(high_re_err < 10.0);
    Ok(())
}

#[test]
fn test_presets_and_maxre_on_cube_and_atmos() -> Result<(), HoaDecoderSpecError> {
    let cube = preset_cube_layout()?;
    let spec1 = ShelfCrossoverSpec::default_for_order(AmbisonicsOrder::new(1)?, 48_000.0)?;
    let dec_cube = synthesize_dual_band_decoder(&cube, &spec1, DecoderTopology::ModeMatching, 0.0)?;
    let front = DirectionDeg::new(0.0, 0.0, "F")?;
    let m_low = evaluate_direction_metrics(&dec_cube, front, false)?;
    let m_high = evaluate_direction_metrics(&dec_cube, front, true)?;
    assert!(m_high.r_e_magnitude > m_low.r_e_magnitude);
    assert!(m_high.r_e_error_deg < 1.0);

    let s51 = preset_5_1_layout()?;
    assert_eq!(s51.spherical_stats().lfe_channels, 1);
    let s714 = preset_7_1_4_layout()?;
    assert_eq!(s714.spherical_stats().active_main_speakers, 11);
    let oct = preset_octahedron_layout()?;
    assert_eq!(oct.spherical_stats().active_main_speakers, 6);
    Ok(())
}

#[test]
fn test_layout_validation_and_chinese_error_messages() -> Result<(), HoaDecoderSpecError> {
    let err_empty_name = SpeakerLayout::new("   ", vec![]);
    assert!(err_empty_name.is_err());
    if let Err(e) = err_empty_name {
        assert!(e.to_string().contains("不能为空"));
    }

    let s1 = SpeakerPosition::new("L", 30.0, 0.0, 2.0, false)?;
    let s2 = SpeakerPosition::new("L", -30.0, 0.0, 2.0, false)?;
    let err_dup = SpeakerLayout::new("DupTest", vec![s1, s2]);
    assert!(err_dup.is_err());
    if let Err(e) = err_dup {
        assert!(e.to_string().contains("重复"));
    }

    let err_el = SpeakerPosition::new("BadEl", 0.0, 95.0, 2.0, false);
    assert!(err_el.is_err());
    if let Err(e) = err_el {
        assert!(e.to_string().contains("仰角"));
    }

    let err_dist = SpeakerPosition::new("BadDist", 0.0, 0.0, 0.0, false);
    assert!(err_dist.is_err());
    if let Err(e) = err_dist {
        assert!(e.to_string().contains("距离"));
    }
    Ok(())
}

#[test]
fn test_checksum_determinism_and_report_fields() -> Result<(), HoaDecoderSpecError> {
    let layout = preset_cube_layout()?;
    let spec = ShelfCrossoverSpec::default_for_order(AmbisonicsOrder::new(1)?, 48_000.0)?;
    let dec_a = synthesize_dual_band_decoder(&layout, &spec, DecoderTopology::Sampling, 0.0)?;
    let dec_b = synthesize_dual_band_decoder(&layout, &spec, DecoderTopology::Sampling, 0.0)?;
    assert_eq!(dec_a.checksum_fnv1a64, dec_b.checksum_fnv1a64);
    assert!(dec_a.verify_checksum().is_ok());

    let mut tampered = dec_a.clone();
    tampered
        .low_band_matrix
        .set(0, 0, tampered.low_band_matrix.get(0, 0) + 0.1);
    assert!(tampered.verify_checksum().is_err());

    let report = dec_a.canonical_report();
    assert!(report.contains("Cube-8.0"));
    assert!(report.contains("ACN/SN3D"));
    assert!(report.contains("Max-rE"));
    assert!(report.contains("校验和="));
    Ok(())
}

#[test]
fn test_regularization_handles_rank_deficient_layout() -> Result<(), HoaDecoderSpecError> {
    let layout = SpeakerLayout::new(
        "Collinear-Pair",
        vec![
            SpeakerPosition::new("L", 90.0, 0.0, 2.0, false)?,
            SpeakerPosition::new("R", -90.0, 0.0, 2.0, false)?,
        ],
    )?;
    let spec = ShelfCrossoverSpec::default_for_order(AmbisonicsOrder::new(2)?, 48_000.0)?;
    assert!(
        synthesize_dual_band_decoder(&layout, &spec, DecoderTopology::ModeMatching, 0.0).is_err()
    );
    let dec =
        synthesize_dual_band_decoder(&layout, &spec, DecoderTopology::EnergyPreserving, 1e-2)?;
    assert!(dec.verify_checksum().is_ok());
    assert!(dec.high_band_matrix.frobenius_norm().is_finite());
    Ok(())
}

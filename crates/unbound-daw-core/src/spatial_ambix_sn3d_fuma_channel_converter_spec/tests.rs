use super::*;

#[test]
fn test_acn_fuma_bijection_and_labels() {
    let expected = [
        (0, 0, "W"),
        (1, 2, "Y"),
        (2, 3, "Z"),
        (3, 1, "X"),
        (4, 8, "V"),
        (5, 6, "T"),
        (6, 4, "R"),
        (7, 5, "S"),
        (8, 7, "U"),
        (9, 15, "Q"),
        (10, 13, "O"),
        (11, 11, "M"),
        (12, 9, "K"),
        (13, 10, "L"),
        (14, 12, "N"),
        (15, 14, "P"),
    ];

    for (acn, fuma, label) in expected {
        let got_fuma = acn_to_fuma_index(acn);
        assert_eq!(got_fuma, Ok(fuma));
        let got_acn = fuma_index_to_acn(fuma);
        assert_eq!(got_acn, Ok(acn));
        let got_label = fuma_label_for_acn(acn);
        assert_eq!(got_label, Ok(label));
        let sh = SphericalHarmonicIndex::from_acn(acn);
        assert!(sh.is_ok());
        if let Ok(index) = sh {
            assert_eq!(index.acn_index(), acn);
            assert_eq!(index.fuma_label(), label);
        }
    }

    assert!(acn_to_fuma_index(16).is_err());
    assert!(fuma_index_to_acn(16).is_err());
    assert!(SphericalHarmonicIndex::from_acn(16).is_err());
    assert!(SphericalHarmonicIndex::new(2, 3).is_err());
}

#[test]
fn test_fuma_sn3d_gain_factors() {
    let tol = 1.0e-12_f64;
    let pairs = [
        (0, 2.0_f64.sqrt()),
        (1, 1.0),
        (2, 1.0),
        (3, 1.0),
        (4, 2.0_f64 / 3.0_f64.sqrt()),
        (5, 2.0_f64 / 3.0_f64.sqrt()),
        (6, 1.0),
        (7, 2.0_f64 / 3.0_f64.sqrt()),
        (8, 2.0_f64 / 3.0_f64.sqrt()),
        (9, (8.0_f64 / 5.0_f64).sqrt()),
        (10, 3.0_f64 / 5.0_f64.sqrt()),
        (11, (45.0_f64 / 32.0_f64).sqrt()),
        (12, 1.0),
        (13, (45.0_f64 / 32.0_f64).sqrt()),
        (14, 3.0_f64 / 5.0_f64.sqrt()),
        (15, (8.0_f64 / 5.0_f64).sqrt()),
    ];

    for (acn, expected) in pairs {
        let forward = fuma_to_sn3d_gain(acn);
        assert!(forward.is_ok());
        let inverse = sn3d_to_fuma_gain(acn);
        assert!(inverse.is_ok());
        if let (Ok(f), Ok(inv)) = (forward, inverse) {
            assert!((f - expected).abs() < tol);
            assert!((f * inv - 1.0).abs() < tol);
        }
    }
}

#[test]
fn test_roundtrip_all_orders() {
    let orders = [
        AmbisonicOrder::Order0,
        AmbisonicOrder::Order1,
        AmbisonicOrder::Order2,
        AmbisonicOrder::Order3,
    ];
    let opts = ConversionOptions::default();

    for order in orders {
        let fwd = build_ambix_fuma_plan(
            order,
            ConversionDirection::AmbiXToFuma,
            AxisPolarityConfig::identity(),
        );
        assert!(fwd.is_ok());
        let rev = build_ambix_fuma_plan(
            order,
            ConversionDirection::FumaToAmbiX,
            AxisPolarityConfig::identity(),
        );
        assert!(rev.is_ok());
        if let (Ok(fwd_plan), Ok(rev_plan)) = (fwd, rev) {
            let audit = fwd_plan.audit_roundtrip(1.0e-12);
            assert!(audit.is_ok());
            if let Ok(report) = audit {
                assert!(report.plan_valid);
                assert!(report.is_bijective);
                assert!(report.max_roundtrip_error < 1.0e-12);
            }

            let count = order.full_3d_channel_count();
            let input: Vec<f64> = (0..count).map(|i| (i as f64 + 1.0) * 0.125 - 0.5).collect();
            let mut mid = vec![0.0_f64; count];
            let mut out = vec![0.0_f64; count];
            assert!(fwd_plan.convert_frame_f64(&input, &mut mid, &opts).is_ok());
            assert!(rev_plan.convert_frame_f64(&mid, &mut out, &opts).is_ok());
            for (a, b) in input.iter().zip(out.iter()) {
                assert!((a - b).abs() < 1.0e-12);
            }
        }
    }
}

#[test]
fn test_n3d_sn3d_fuma_chained_consistency() {
    let order = AmbisonicOrder::Order2;
    let src = AmbisonicFormat::fuma_maxn(order);
    let mid_fmt = AmbisonicFormat::acn_n3d(order);
    let dst = AmbisonicFormat::ambix_sn3d(order);

    let p1 = build_conversion_plan(src, mid_fmt, AxisPolarityConfig::identity(), true);
    let p2 = build_conversion_plan(mid_fmt, dst, AxisPolarityConfig::identity(), true);
    let direct = build_conversion_plan(src, dst, AxisPolarityConfig::identity(), true);
    assert!(p1.is_ok() && p2.is_ok() && direct.is_ok());

    if let (Ok(plan1), Ok(plan2), Ok(direct_plan)) = (p1, p2, direct) {
        let count = order.full_3d_channel_count();
        let input: Vec<f64> = (0..count).map(|i| (i as f64 + 1.0) * 0.1).collect();
        let mut mid = vec![0.0_f64; count];
        let mut out_chain = vec![0.0_f64; count];
        let mut out_direct = vec![0.0_f64; count];
        let opts = ConversionOptions::default();

        assert!(plan1.convert_frame_f64(&input, &mut mid, &opts).is_ok());
        assert!(plan2.convert_frame_f64(&mid, &mut out_chain, &opts).is_ok());
        assert!(
            direct_plan
                .convert_frame_f64(&input, &mut out_direct, &opts)
                .is_ok()
        );
        for (a, b) in out_chain.iter().zip(out_direct.iter()) {
            assert!((a - b).abs() < 1.0e-12);
        }
    }
}

#[test]
fn test_horizontal_2d_and_order_mismatch_warnings() {
    let src = AmbisonicFormat::ambix_sn3d(AmbisonicOrder::Order3);
    let dst = AmbisonicFormat::fuma_maxn_2d(AmbisonicOrder::Order1);

    let strict = build_conversion_plan(src, dst, AxisPolarityConfig::identity(), true);
    assert!(strict.is_err());

    let lenient = build_conversion_plan(src, dst, AxisPolarityConfig::identity(), false);
    assert!(lenient.is_ok());
    if let Ok(plan) = lenient {
        assert_eq!(plan.source_format.channel_count(), 16);
        assert_eq!(plan.target_format.channel_count(), 3);
        assert_eq!(plan.entries.len(), 3);
        assert!(plan.warnings_zh.len() >= 2);
        let audit = plan.audit_roundtrip(1.0e-12);
        assert!(audit.is_ok());
        if let Ok(report) = audit {
            assert!(report.plan_valid);
            assert!(!report.is_bijective);
            assert_eq!(report.missing_source_channels.len(), 13);
        }
    }
}

#[test]
fn test_planar_interleaved_sanitization_and_clipping() {
    let plan = build_ambix_fuma_plan(
        AmbisonicOrder::Order1,
        ConversionDirection::AmbiXToFuma,
        AxisPolarityConfig::identity(),
    );
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        let opts = ConversionOptions {
            flush_denormals: true,
            sanitize_non_finite: true,
            clip_peak_limit: Some(0.5),
            global_trim_db: 0.0,
            strict_dimension_match: true,
        };
        let input_planar = vec![
            vec![1.0_f64, f64::NAN],
            vec![1.0e-25_f64, 0.25],
            vec![f64::INFINITY, -0.8],
            vec![0.4, -0.2],
        ];
        let mut out_planar = vec![vec![0.0_f64; 2]; 4];
        let stats = p.convert_planar_f64(&input_planar, &mut out_planar, &opts);
        assert!(stats.is_ok());
        if let Ok(st) = stats {
            assert_eq!(st.frames_processed, 2);
            assert_eq!(st.sanitized_non_finite_count, 2);
            assert!(st.denormals_flushed_count >= 1);
            assert_eq!(st.peak_clipped_count, 2);
        }
        assert!((out_planar[0][0] - 0.5).abs() < 1.0e-12);
        assert_eq!(out_planar[0][1], 0.0);
        assert!((out_planar[3][1] - (-0.5)).abs() < 1.0e-12);

        let interleaved_in = vec![0.5_f32, 0.2, -0.3, 0.4, 0.1, -0.2, 0.3, -0.4];
        let mut interleaved_out = vec![0.0_f32; 8];
        let st_i = p.convert_interleaved_f32(
            &interleaved_in,
            &mut interleaved_out,
            &ConversionOptions::default(),
        );
        assert!(st_i.is_ok());
        assert!((f64::from(interleaved_out[0]) - 0.5 / 2.0_f64.sqrt()).abs() < 1.0e-6);
        assert!((interleaved_out[1] - 0.4).abs() < 1.0e-6);
        assert!((interleaved_out[2] - 0.2).abs() < 1.0e-6);
        assert!((interleaved_out[3] - (-0.3)).abs() < 1.0e-6);
    }
}

#[test]
fn test_axis_polarity_flip_and_registry() {
    let polarity = AxisPolarityConfig {
        invert_x: false,
        invert_y: true,
        invert_z: true,
    };
    let plan = build_ambix_fuma_plan(
        AmbisonicOrder::Order1,
        ConversionDirection::AmbiXToFuma,
        polarity,
    );
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        let input = [1.0_f64, 0.5, 0.25, 0.75];
        let mut out = [0.0_f64; 4];
        assert!(
            p.convert_frame_f64(&input, &mut out, &ConversionOptions::default())
                .is_ok()
        );
        assert!((out[0] - 1.0 / 2.0_f64.sqrt()).abs() < 1.0e-12);
        assert!((out[1] - 0.75).abs() < 1.0e-12);
        assert!((out[2] - (-0.5)).abs() < 1.0e-12);
        assert!((out[3] - (-0.25)).abs() < 1.0e-12);

        let table = p.render_mapping_table_zh();
        assert!(table.contains("反相"));
        assert!(table.contains("告警"));

        let mut registry = BatchConversionRegistry::new();
        assert!(
            registry
                .register("foa_ambix_to_fuma".to_string(), p.clone())
                .is_ok()
        );
        assert!(registry.register(" ".to_string(), p).is_err());
        assert!(registry.pin("foa_ambix_to_fuma").is_ok());
        assert!(registry.remove("foa_ambix_to_fuma").is_err());
        let reports = registry.audit_all(1.0e-12);
        assert!(reports.is_ok());
        if let Ok(map) = reports {
            assert_eq!(map.len(), 1);
            if let Some(r) = map.get("foa_ambix_to_fuma") {
                assert!(r.plan_valid);
            }
        }
        assert!(registry.unpin("foa_ambix_to_fuma").is_ok());
        assert!(registry.remove("foa_ambix_to_fuma").is_ok());
    }
}

#[test]
fn test_chinese_error_messages_and_determinism() {
    let e1 = AmbisonicOrder::from_u8(5).err();
    assert!(e1.is_some());
    if let Some(err) = e1 {
        assert!(err.message_zh().contains("不支持的 Ambisonics 阶数"));
    }

    let bad_opts = ConversionOptions {
        global_trim_db: f64::NAN,
        ..ConversionOptions::default()
    };
    let e2 = bad_opts.validate().err();
    assert!(e2.is_some());
    if let Some(err) = e2 {
        assert!(err.message_zh().contains("非有限数值"));
    }

    let p1 = build_ambix_fuma_plan(
        AmbisonicOrder::Order3,
        ConversionDirection::FumaToAmbiX,
        AxisPolarityConfig::identity(),
    );
    let p2 = build_ambix_fuma_plan(
        AmbisonicOrder::Order3,
        ConversionDirection::FumaToAmbiX,
        AxisPolarityConfig::identity(),
    );
    assert!(p1.is_ok() && p2.is_ok());
    if let (Ok(a), Ok(b)) = (p1, p2) {
        assert_eq!(a.checksum_fnv1a64, b.checksum_fnv1a64);
    }
}

use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn pan_law_center_attenuations_match_spec() {
    assert!(approx_eq(PanLaw::ZeroDb.center_attenuation_db(), 0.0, 1e-6));
    assert!(approx_eq(
        PanLaw::MinusThreeDb.center_attenuation_db(),
        -3.0103,
        1e-3
    ));
    assert!(approx_eq(
        PanLaw::EqualPowerSinCos.center_attenuation_db(),
        -3.0103,
        1e-3
    ));
    assert!(approx_eq(
        PanLaw::MinusFourPointFiveDb.center_attenuation_db(),
        -4.5154,
        1e-3
    ));
    assert!(approx_eq(
        PanLaw::MinusSixDb.center_attenuation_db(),
        -6.0206,
        1e-3
    ));
    assert!(approx_eq(
        PanLaw::LinearMinusSixDb.center_attenuation_db(),
        -6.0206,
        1e-3
    ));
    let custom = PanLaw::CustomAttenuation { center_db: -4.0 };
    assert!(approx_eq(custom.center_attenuation_db(), -4.0, 1e-6));
    let (cl, cr) = custom.pan_pair_gains(0.0);
    assert!(approx_eq(cl, cr, 1e-6));
    assert!(approx_eq(linear_to_db(cl), -4.0, 1e-4));
}

#[test]
fn pan_law_extremes_and_equal_power_invariant() {
    let laws = [
        PanLaw::ZeroDb,
        PanLaw::MinusThreeDb,
        PanLaw::MinusFourPointFiveDb,
        PanLaw::MinusSixDb,
        PanLaw::EqualPowerSinCos,
        PanLaw::LinearMinusSixDb,
        PanLaw::CustomAttenuation { center_db: -5.0 },
    ];
    for law in laws {
        let (ll, lr) = law.pan_pair_gains(-1.0);
        assert!(approx_eq(ll, 1.0, 1e-9));
        assert!(approx_eq(lr, 0.0, 1e-9));
        let (rl, rr) = law.pan_pair_gains(1.0);
        assert!(approx_eq(rl, 0.0, 1e-9));
        assert!(approx_eq(rr, 1.0, 1e-9));
    }

    for step in -10..=10 {
        let pan = step as f64 / 10.0;
        let (l, r) = PanLaw::EqualPowerSinCos.pan_pair_gains(pan);
        assert!(approx_eq(l * l + r * r, 1.0, 1e-9));
    }
}

#[test]
fn balance_gains_only_attenuate_opposite_channel() {
    let (l_center, r_center) = PanLaw::MinusThreeDb.balance_gains(0.0);
    assert!(approx_eq(l_center, 1.0, 1e-9));
    assert!(approx_eq(r_center, 1.0, 1e-9));

    let (l_left, r_left) = PanLaw::MinusThreeDb.balance_gains(-0.5);
    assert!(approx_eq(l_left, 1.0, 1e-9));
    assert!(r_left < 1.0 && r_left > 0.0);

    let (l_right, r_right) = PanLaw::MinusThreeDb.balance_gains(1.0);
    assert!(approx_eq(l_right, 0.0, 1e-9));
    assert!(approx_eq(r_right, 1.0, 1e-9));
}

#[test]
fn balance_gains_cover_all_laws() {
    let laws = [
        PanLaw::ZeroDb,
        PanLaw::MinusFourPointFiveDb,
        PanLaw::MinusSixDb,
        PanLaw::LinearMinusSixDb,
        PanLaw::CustomAttenuation { center_db: -3.5 },
    ];
    for law in laws {
        let (ll, lr) = law.balance_gains(-0.5);
        assert!(approx_eq(ll, 1.0, 1e-9));
        assert!(lr > 0.0 && lr < 1.0);
        let (rl, rr) = law.balance_gains(0.5);
        assert!(rl > 0.0 && rl < 1.0);
        assert!(approx_eq(rr, 1.0, 1e-9));
    }
}

#[test]
fn dual_pan_swap_and_center_mono_matrix() {
    let swap_spec = MixerPanSpec::new(
        "ch-swap",
        PanMode::DualPan {
            left_pan: 1.0,
            right_pan: -1.0,
        },
        PanLaw::MinusThreeDb,
        CompensationMode::None,
    );
    let swap_report = match swap_spec.evaluate() {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    let (out_l, out_r) = swap_report.matrix.process_stereo_sample(0.8, -0.4);
    assert!(approx_eq(out_l, -0.4, 1e-9));
    assert!(approx_eq(out_r, 0.8, 1e-9));
    assert!(!swap_report.phase_inverted);

    let mono_center = MixerPanSpec::new(
        "ch-mono",
        PanMode::DualPan {
            left_pan: 0.0,
            right_pan: 0.0,
        },
        PanLaw::MinusThreeDb,
        CompensationMode::CenterUnity,
    );
    let report = match mono_center.evaluate() {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(approx_eq(report.compensation_gain_db, 3.0103, 1e-3));
    assert!(approx_eq(report.matrix.ll, 1.0, 1e-6));
    assert!(approx_eq(report.matrix.rr, 1.0, 1e-6));
}

#[test]
fn stereo_combined_width_narrow_and_reverse() {
    let full = MixerPanSpec::new(
        "ch-full",
        PanMode::StereoCombined {
            center: 0.0,
            width: 1.0,
        },
        PanLaw::MinusThreeDb,
        CompensationMode::PowerMatched,
    )
    .with_correlation(-1.0);
    let full_report = match full.evaluate() {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(approx_eq(full_report.compensation_gain_db, 0.0, 1e-6));

    let narrow = MixerPanSpec::new(
        "ch-narrow",
        PanMode::StereoCombined {
            center: 0.0,
            width: 0.0,
        },
        PanLaw::MinusThreeDb,
        CompensationMode::PowerMatched,
    );
    let narrow_report = match narrow.evaluate() {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(narrow_report.compensation_gain_db > 1.0);

    let reverse = MixerPanSpec::new(
        "ch-rev",
        PanMode::StereoCombined {
            center: 0.0,
            width: -1.0,
        },
        PanLaw::MinusSixDb,
        CompensationMode::None,
    );
    let rev_report = match reverse.evaluate() {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(approx_eq(rev_report.matrix.lr, 1.0, 1e-9));
    assert!(approx_eq(rev_report.matrix.rl, 1.0, 1e-9));
    assert!(approx_eq(rev_report.matrix.ll, 0.0, 1e-9));
    assert!(approx_eq(rev_report.matrix.rr, 0.0, 1e-9));
}

#[test]
fn edge_headroom_tapers_boost_at_hard_edges() {
    let center = MixerPanSpec::new(
        "ch-c",
        PanMode::DualPan {
            left_pan: 0.0,
            right_pan: 0.0,
        },
        PanLaw::MinusSixDb,
        CompensationMode::EdgeHeadroom,
    )
    .with_max_headroom_db(8.0);
    let edge = MixerPanSpec::new(
        "ch-e",
        PanMode::DualPan {
            left_pan: -1.0,
            right_pan: 1.0,
        },
        PanLaw::MinusSixDb,
        CompensationMode::EdgeHeadroom,
    );
    let c_rep = match center.evaluate() {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    let e_rep = match edge.evaluate() {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(c_rep.compensation_gain_db > 5.9);
    assert!(approx_eq(e_rep.compensation_gain_db, 0.0, 1e-6));
}

#[test]
fn validation_errors_are_chinese_and_accurate() {
    let empty = MixerPanSpec::new(
        "   ",
        PanMode::Balance { pan: 0.0 },
        PanLaw::ZeroDb,
        CompensationMode::None,
    );
    assert_eq!(empty.validate(), Err(PanSpecError::EmptyChannelId));
    assert!(empty.validate().err().map(|e| e.to_string()).is_some());

    let bad_pan = MixerPanSpec::new(
        "ch-1",
        PanMode::Balance { pan: 1.5 },
        PanLaw::ZeroDb,
        CompensationMode::None,
    );
    let msg = bad_pan
        .validate()
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(msg.contains("超出合法范围"));

    let bad_width = MixerPanSpec::new(
        "ch-2",
        PanMode::StereoCombined {
            center: 0.0,
            width: 2.0,
        },
        PanLaw::ZeroDb,
        CompensationMode::None,
    );
    assert!(matches!(
        bad_width.validate(),
        Err(PanSpecError::InvalidWidthRange { .. })
    ));

    let bad_law = MixerPanSpec::new(
        "ch-3",
        PanMode::Balance { pan: 0.0 },
        PanLaw::CustomAttenuation { center_db: -15.0 },
        CompensationMode::None,
    );
    assert!(matches!(
        bad_law.validate(),
        Err(PanSpecError::InvalidCenterDb { .. })
    ));

    let bad_corr = MixerPanSpec::new(
        "ch-4",
        PanMode::Balance { pan: 0.0 },
        PanLaw::ZeroDb,
        CompensationMode::None,
    )
    .with_correlation(1.2);
    assert!(matches!(
        bad_corr.validate(),
        Err(PanSpecError::InvalidCorrelation { .. })
    ));

    let bad_headroom = MixerPanSpec::new(
        "ch-5",
        PanMode::Balance { pan: 0.0 },
        PanLaw::ZeroDb,
        CompensationMode::None,
    )
    .with_max_headroom_db(20.0);
    assert!(matches!(
        bad_headroom.validate(),
        Err(PanSpecError::InvalidHeadroomDb { .. })
    ));

    let over_headroom = MixerPanSpec::new(
        "ch-6",
        PanMode::DualPan {
            left_pan: 0.0,
            right_pan: 0.0,
        },
        PanLaw::MinusSixDb,
        CompensationMode::CenterUnity,
    )
    .with_max_headroom_db(3.0);
    assert!(matches!(
        over_headroom.evaluate(),
        Err(PanSpecError::CompensationExceedsHeadroom { .. })
    ));
}

#[test]
fn registry_crud_ordering_and_summary() {
    let mut reg = PanLawRegistry::new();
    assert!(reg.is_empty());

    let c1 = MixerPanSpec::new(
        "drums",
        PanMode::StereoCombined {
            center: 0.0,
            width: 0.8,
        },
        PanLaw::MinusThreeDb,
        CompensationMode::PowerMatched,
    )
    .with_correlation(0.5);
    let c2 = MixerPanSpec::new(
        "bass",
        PanMode::Balance { pan: 0.0 },
        PanLaw::ZeroDb,
        CompensationMode::None,
    );
    let c3 = MixerPanSpec::new(
        "guitar",
        PanMode::DualPan {
            left_pan: 0.0,
            right_pan: 0.0,
        },
        PanLaw::MinusSixDb,
        CompensationMode::CenterUnity,
    )
    .with_correlation(1.0)
    .with_max_headroom_db(8.0);

    assert!(reg.register(c1.clone()).is_ok());
    assert!(reg.register(c2).is_ok());
    assert!(reg.register(c3).is_ok());
    assert_eq!(reg.len(), 3);
    assert_eq!(reg.channel_ids(), vec!["bass", "drums", "guitar"]);
    assert!(matches!(
        reg.register(c1),
        Err(PanSpecError::DuplicateChannelId { .. })
    ));
    assert!(reg.get("drums").is_some());

    let updated = MixerPanSpec::new(
        "bass",
        PanMode::Balance { pan: -0.2 },
        PanLaw::MinusThreeDb,
        CompensationMode::PowerMatched,
    )
    .with_mono_fold_check(false);
    assert!(reg.upsert(updated).is_ok());

    let all = match reg.evaluate_all() {
        Ok(map) => map,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(all.len(), 3);

    let single = match reg.evaluate_channel("guitar") {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(approx_eq(single.compensation_gain_db, 6.0206, 1e-3));
    assert!(!single.mono_fold_safe);

    let summary = match reg.summarize() {
        Ok(s) => s,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(summary.total_channels, 3);
    assert_eq!(summary.balance_channels, 1);
    assert_eq!(summary.dual_pan_channels, 1);
    assert_eq!(summary.combined_channels, 1);
    assert!(summary.mono_fold_risk_channels.contains("guitar"));
    assert!(approx_eq(summary.max_compensation_db, 6.0206, 1e-3));

    assert!(reg.remove("bass").is_ok());
    assert!(matches!(
        reg.remove("missing"),
        Err(PanSpecError::ChannelNotFound { .. })
    ));
    assert!(matches!(
        reg.evaluate_channel("missing"),
        Err(PanSpecError::ChannelNotFound { .. })
    ));
}

#[test]
fn interpolation_and_identity_matrix_helpers() {
    let id = RoutingMatrix::identity();
    assert!(id.is_finite());
    assert!(!id.is_phase_inverted());
    let (l, r) = id.process_stereo_sample(0.25, -0.5);
    assert!(approx_eq(l, 0.25, 1e-9));
    assert!(approx_eq(r, -0.5, 1e-9));
    let (le, re) = id.output_energies(0.0);
    assert!(approx_eq(le, 1.0, 1e-9));
    assert!(approx_eq(re, 1.0, 1e-9));
    assert!(approx_eq(energy_to_db(1.0), 0.0, 1e-9));
    assert!(approx_eq(db_to_linear(-6.0206), 0.5, 1e-4));

    let mid = interpolate_pan_law_gains(PanLaw::MinusThreeDb, PanLaw::MinusSixDb, 0.0, 0.5);
    let expected = 0.5
        * (PanLaw::MinusThreeDb.pan_pair_gains(0.0).0 + PanLaw::MinusSixDb.pan_pair_gains(0.0).0);
    assert!(approx_eq(mid.0, expected, 1e-9));
    assert!(approx_eq(mid.1, expected, 1e-9));
}

#[test]
fn error_display_covers_remaining_variants() {
    let errors = [
        PanSpecError::EmptyChannelId,
        PanSpecError::InvalidPanRange {
            field: "测试字段",
            value: 2.0,
        },
        PanSpecError::InvalidWidthRange { value: -2.0 },
        PanSpecError::InvalidCenterDb { value: 1.0 },
        PanSpecError::InvalidCorrelation { value: -1.5 },
        PanSpecError::InvalidHeadroomDb { value: -1.0 },
        PanSpecError::CompensationExceedsHeadroom {
            channel_id: "ch-a".to_string(),
            required_db: 6.0,
            limit_db: 3.0,
        },
        PanSpecError::ChannelNotFound {
            channel_id: "ch-b".to_string(),
        },
        PanSpecError::DuplicateChannelId {
            channel_id: "ch-c".to_string(),
        },
        PanSpecError::NonFiniteMatrix {
            channel_id: "ch-d".to_string(),
        },
    ];
    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
    }
}

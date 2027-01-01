use super::{
    BlockMeanSquare, ComplianceVerdict, ComplianceViolation, LoudnessChannelKind,
    LoudnessGateError, LoudnessGateSpec, TruePeakStatus, compute_loudness_range,
    evaluate_compliance, evaluate_true_peak, integrate_gated_loudness,
    integrate_multichannel_blocks, lufs_to_mean_square, mean_square_to_lufs, weighted_block_energy,
};

#[test]
fn default_specs_are_valid() {
    assert_eq!(LoudnessGateSpec::ebu_r128_default().validate(), Ok(()));
    assert_eq!(LoudnessGateSpec::streaming_default().validate(), Ok(()));
}

#[test]
fn invalid_spec_reports_chinese_error() {
    let mut spec = LoudnessGateSpec::ebu_r128_default();
    spec.max_true_peak_dbtp = 0.5;
    let err = spec.validate().err();
    assert_eq!(err, Some(LoudnessGateError::InvalidPeakCeiling));
    if let Some(detail) = err {
        assert!(detail.to_string().contains("真峰值"));
    }

    let mut bad_pct = LoudnessGateSpec::ebu_r128_default();
    bad_pct.lra_low_percentile = 0.95;
    bad_pct.lra_high_percentile = 0.10;
    assert_eq!(
        bad_pct.validate(),
        Err(LoudnessGateError::InvalidPercentile)
    );
}

#[test]
fn energy_and_lufs_round_trip() {
    let target = -23.0;
    let energy = lufs_to_mean_square(target).ok().unwrap_or(0.0);
    let restored = mean_square_to_lufs(energy).ok().flatten().unwrap_or(0.0);
    assert!((restored - target).abs() < 1e-9);
    assert_eq!(mean_square_to_lufs(0.0), Ok(None));
    assert_eq!(
        mean_square_to_lufs(-0.1),
        Err(LoudnessGateError::NegativeEnergy("均方能量"))
    );
}

#[test]
fn channel_weights_match_bs1770() {
    assert!((LoudnessChannelKind::FrontLeft.bs1770_weight() - 1.0).abs() < 1e-12);
    assert!((LoudnessChannelKind::SurroundLeft.bs1770_weight() - 1.41).abs() < 1e-12);
    assert_eq!(LoudnessChannelKind::LowFrequency.bs1770_weight(), 0.0);

    let energies = [0.01, 0.01, 0.02];
    let weights = [
        LoudnessChannelKind::FrontLeft.bs1770_weight(),
        LoudnessChannelKind::FrontRight.bs1770_weight(),
        LoudnessChannelKind::LowFrequency.bs1770_weight(),
    ];
    let weighted = weighted_block_energy(&energies, &weights);
    assert!(weighted.is_ok());
    if let Ok(value) = weighted {
        assert!((value - 0.02).abs() < 1e-12);
    }
    assert_eq!(
        weighted_block_energy(&[0.1], &[1.0, 1.0]),
        Err(LoudnessGateError::ChannelMismatch {
            weights: 2,
            channels: 1
        })
    );
}

#[test]
fn gated_integration_filters_abs_and_rel_blocks() {
    let spec = LoudnessGateSpec::ebu_r128_default();
    let blocks = [-80.0, -72.0, -40.0, -23.0, -23.2, -22.8];
    let result = integrate_gated_loudness(&blocks, &spec);
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert_eq!(report.total_blocks, 6);
        assert_eq!(report.abs_gated_blocks, 4);
        assert_eq!(report.rel_gated_blocks, 3);
        let integrated = report.integrated_lufs.unwrap_or(0.0);
        assert!((integrated - (-23.0)).abs() < 0.15);
    }
}

#[test]
fn all_silent_blocks_return_none_integrated() {
    let spec = LoudnessGateSpec::ebu_r128_default();
    let report = integrate_gated_loudness(&[-90.0, -75.0, -70.1], &spec);
    assert!(report.is_ok());
    if let Ok(data) = report {
        assert_eq!(data.abs_gated_blocks, 0);
        assert_eq!(data.rel_gated_blocks, 0);
        assert_eq!(data.integrated_lufs, None);
    }
}

#[test]
fn multichannel_integration_ignores_lfe() {
    let spec = LoudnessGateSpec::ebu_r128_default();
    let weights = [
        LoudnessChannelKind::FrontLeft.bs1770_weight(),
        LoudnessChannelKind::FrontRight.bs1770_weight(),
        LoudnessChannelKind::LowFrequency.bs1770_weight(),
    ];
    let l_energy = lufs_to_mean_square(-26.0103).ok().unwrap_or(0.0);
    let b0 = BlockMeanSquare::new(0, vec![l_energy, l_energy, 10.0]);
    let b1 = BlockMeanSquare::new(1, vec![0.0, 0.0, 100.0]);
    assert!(b0.is_ok());
    assert!(b1.is_ok());
    if let (Ok(first), Ok(second)) = (b0, b1) {
        let report = integrate_multichannel_blocks(&[first, second], &weights, &spec);
        assert!(report.is_ok());
        if let Ok(data) = report {
            assert_eq!(data.total_blocks, 2);
            assert_eq!(data.abs_gated_blocks, 1);
            let value = data.integrated_lufs.unwrap_or(0.0);
            assert!((value - (-23.0)).abs() < 0.05);
        }
    }
}

#[test]
fn lra_computes_percentile_spread() {
    let spec = LoudnessGateSpec::ebu_r128_default();
    let short_term: Vec<f64> = (0..11).map(|i| -28.0 + i as f64).collect();
    let report = compute_loudness_range(&short_term, &spec);
    assert!(report.is_ok());
    if let Ok(data) = report {
        assert_eq!(data.rel_gated_blocks, 11);
        let low = data.low_lufs.unwrap_or(0.0);
        let high = data.high_lufs.unwrap_or(0.0);
        let lra = data.lra_lu.unwrap_or(0.0);
        assert!((low - (-27.0)).abs() < 1e-9);
        assert!((high - (-18.5)).abs() < 1e-9);
        assert!((lra - 8.5).abs() < 1e-9);
    }
}

#[test]
fn true_peak_detects_ceiling_and_full_scale_overshoot() {
    let spec = LoudnessGateSpec::ebu_r128_default();
    let ok_report = evaluate_true_peak(&[0.0, 0.5, -0.8], &spec);
    assert!(ok_report.is_ok());
    if let Ok(data) = ok_report {
        assert_eq!(data.status, TruePeakStatus::Compliant);
        assert_eq!(data.exceeding_sample_count, 0);
    }

    let ceil_report = evaluate_true_peak(&[0.5, 0.95, -0.92], &spec);
    assert!(ceil_report.is_ok());
    if let Ok(data) = ceil_report {
        assert_eq!(data.exceeding_sample_count, 2);
        assert!(matches!(data.status, TruePeakStatus::ExceedsCeiling { .. }));
    }

    let clip_report = evaluate_true_peak(&[0.5, 1.1], &spec);
    assert!(clip_report.is_ok());
    if let Ok(data) = clip_report {
        assert!(matches!(
            data.status,
            TruePeakStatus::ExceedsFullScale { .. }
        ));
    }
}

#[test]
fn compliance_pass_and_fail_verdicts() {
    let spec = LoudnessGateSpec::ebu_r128_default();
    let pass = evaluate_compliance(
        &[-23.2, -23.0, -22.8],
        &[-25.0, -23.0, -21.0],
        &[0.2, -0.7],
        &spec,
    );
    assert!(pass.is_ok());
    if let Ok(report) = pass {
        assert_eq!(report.verdict, ComplianceVerdict::Pass);
    }

    let fail = evaluate_compliance(
        &[-18.0, -18.2],
        &[-31.0, -31.0, -30.0, -10.0, -10.0],
        &[0.99],
        &spec,
    );
    assert!(fail.is_ok());
    if let Ok(report) = fail {
        if let ComplianceVerdict::Fail(violations) = report.verdict {
            assert!(
                violations
                    .iter()
                    .any(|v| matches!(v, ComplianceViolation::IntegratedOutOfRange { .. }))
            );
            assert!(
                violations
                    .iter()
                    .any(|v| matches!(v, ComplianceViolation::LraExceeded { .. }))
            );
            assert!(
                violations
                    .iter()
                    .any(|v| matches!(v, ComplianceViolation::TruePeakExceeded { .. }))
            );
        } else {
            assert!(false);
        }
    }
}

#[test]
fn non_finite_inputs_are_rejected() {
    let spec = LoudnessGateSpec::ebu_r128_default();
    assert_eq!(
        integrate_gated_loudness(&[f64::NAN], &spec),
        Err(LoudnessGateError::NonFiniteInput("瞬时响度块"))
    );
    assert_eq!(
        compute_loudness_range(&[f64::INFINITY], &spec),
        Err(LoudnessGateError::NonFiniteInput("短期响度块"))
    );
    assert_eq!(
        evaluate_true_peak(&[f64::NEG_INFINITY], &spec),
        Err(LoudnessGateError::NonFiniteInput("过采样真峰值样本"))
    );
}

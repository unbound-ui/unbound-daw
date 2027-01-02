use super::{
    HrtfGridNode, HrtfSofaDataset, HrtfSofaError, InterpWeights, SampleRatePolicy,
    SphericalDirection, SphericalTriangle, build_binaural_interp_report, compute_delay_alignment,
    plan_sample_rate_match,
};

fn build_sample_dataset() -> Result<HrtfSofaDataset, HrtfSofaError> {
    let mut ds = HrtfSofaDataset::new(48_000)?;
    let n1 = HrtfGridNode::new(1, SphericalDirection::new(0.0, 0.0)?, 4.0, 128, 48_000)?;
    let n2 = HrtfGridNode::new(2, SphericalDirection::new(30.0, 0.0)?, 12.0, 128, 48_000)?;
    let n3 = HrtfGridNode::new(3, SphericalDirection::new(15.0, 30.0)?, 8.0, 128, 48_000)?;
    ds.insert_node(n1)?;
    ds.insert_node(n2)?;
    ds.insert_node(n3)?;
    Ok(ds)
}

#[test]
fn spherical_direction_normalizes_and_rejects_invalid() -> Result<(), HrtfSofaError> {
    let dir = SphericalDirection::new(-30.0, 15.0)?;
    assert!((dir.azimuth_deg - 330.0).abs() < 1.0e-9);
    assert!((dir.elevation_deg - 15.0).abs() < 1.0e-9);

    let err = SphericalDirection::new(10.0, 95.0);
    assert!(matches!(err, Err(HrtfSofaError::InvalidCoordinate { .. })));
    Ok(())
}

#[test]
fn spherical_triangle_weights_match_vertex_and_centroid() -> Result<(), HrtfSofaError> {
    let v0 = SphericalDirection::new(0.0, 0.0)?;
    let v1 = SphericalDirection::new(30.0, 0.0)?;
    let v2 = SphericalDirection::new(15.0, 30.0)?;
    let tri = SphericalTriangle::new([1, 2, 3], [v0, v1, v2])?;

    let w_v0 = tri.solve_weights(v0)?;
    assert!((w_v0.weights[0] - 1.0).abs() < 1.0e-6);
    assert!(w_v0.weights[1].abs() < 1.0e-6);
    assert!(w_v0.weights[2].abs() < 1.0e-6);

    let mid = SphericalDirection::new(15.0, 10.0)?;
    let w_mid = tri.solve_weights(mid)?;
    let sum: f64 = w_mid.weights.iter().sum();
    assert!((sum - 1.0).abs() < 1.0e-6);
    assert!(w_mid.weights.iter().all(|w| *w >= 0.0));
    Ok(())
}

#[test]
fn collinear_triangle_is_rejected() -> Result<(), HrtfSofaError> {
    let v0 = SphericalDirection::new(0.0, 0.0)?;
    let v1 = SphericalDirection::new(10.0, 0.0)?;
    let v2 = SphericalDirection::new(20.0, 0.0)?;
    let err = SphericalTriangle::new([1, 2, 3], [v0, v1, v2]);
    assert!(matches!(err, Err(HrtfSofaError::CollinearTriangle { .. })));
    Ok(())
}

#[test]
fn hrir_interpolation_respects_weights_and_lengths() -> Result<(), HrtfSofaError> {
    let w = InterpWeights::new([1, 2, 3], [0.5, 0.25, 0.25])?;
    let out = w.interpolate_hrir([&[1.0, 2.0], &[3.0, 4.0], &[5.0, 6.0]])?;
    assert!((out[0] - 2.5).abs() < 1.0e-9);
    assert!((out[1] - 3.5).abs() < 1.0e-9);

    let mismatch = w.interpolate_hrir([&[1.0, 2.0], &[3.0], &[5.0, 6.0]]);
    assert!(matches!(
        mismatch,
        Err(HrtfSofaError::HrirLengthMismatch { .. })
    ));
    Ok(())
}

#[test]
fn delay_alignment_and_itd_microseconds() -> Result<(), HrtfSofaError> {
    let w = InterpWeights::new([1, 2, 3], [0.5, 0.25, 0.25])?;
    let delay = compute_delay_alignment(w, [4.0, 12.0, 8.0], [2.0, 6.0, 4.0], 48_000)?;
    assert!((delay.interpolated_itd_samples - 7.0).abs() < 1.0e-9);
    assert!((delay.common_delay_samples - 2.0).abs() < 1.0e-9);
    assert!((delay.residual_delay_samples - 1.5).abs() < 1.0e-9);
    assert_eq!(delay.integer_shift, 8);
    assert!((delay.fractional_shift - 0.5).abs() < 1.0e-9);
    assert!((delay.itd_microseconds() - (7.0 * 1_000_000.0 / 48_000.0)).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn sample_rate_matching_policies() -> Result<(), HrtfSofaError> {
    let strict_ok = plan_sample_rate_match(48_000, 48_000, 128, SampleRatePolicy::StrictMatch)?;
    assert!(!strict_ok.requires_resample);
    assert_eq!(strict_ok.output_hrir_length, 128);

    let strict_err = plan_sample_rate_match(44_100, 48_000, 128, SampleRatePolicy::StrictMatch);
    assert!(matches!(
        strict_err,
        Err(HrtfSofaError::SampleRateMismatch { .. })
    ));

    let resampled =
        plan_sample_rate_match(48_000, 96_000, 128, SampleRatePolicy::WindowedSincResample)?;
    assert!(resampled.requires_resample);
    assert_eq!(resampled.output_hrir_length, 256);
    Ok(())
}

#[test]
fn dataset_report_end_to_end() -> Result<(), HrtfSofaError> {
    let ds = build_sample_dataset()?;
    let target = SphericalDirection::new(15.0, 10.0)?;
    let ids = ds.nearest_three_ids(target)?;
    let report = build_binaural_interp_report(
        &ds,
        ids,
        target,
        [1.0, 2.0, 1.5],
        48_000,
        SampleRatePolicy::StrictMatch,
    )?;
    assert_eq!(report.sample_rate_plan.output_hrir_length, 128);
    let sum: f64 = report.weights.weights.iter().sum();
    assert!((sum - 1.0).abs() < 1.0e-6);
    assert!(report.delay_alignment.interpolated_itd_samples >= 4.0);
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let msg = HrtfSofaError::EmptyDataset.to_string();
    assert!(msg.contains("数据集为空"));
    let mismatch = HrtfSofaError::SampleRateMismatch {
        source_hz: 44_100,
        target_hz: 48_000,
    }
    .to_string();
    assert!(mismatch.contains("采样率不匹配"));
}

use super::{
    BesselThomsonConfig, BesselThomsonError, BesselThomsonFilter, FilterOrder, FilterSlopeMode,
    TuningMode,
};

fn build_filter(
    sr: f64,
    cutoff: f64,
    order: FilterOrder,
    tuning: TuningMode,
    slope: FilterSlopeMode,
    mix: f64,
) -> Result<BesselThomsonFilter, BesselThomsonError> {
    BesselThomsonFilter::new(BesselThomsonConfig::new(
        sr, cutoff, order, tuning, slope, mix,
    ))
}

#[test]
fn lowpass_unity_dc_gain_all_orders() -> Result<(), BesselThomsonError> {
    let orders = [
        FilterOrder::Order1,
        FilterOrder::Order2,
        FilterOrder::Order3,
        FilterOrder::Order4,
        FilterOrder::Order5,
        FilterOrder::Order6,
    ];
    for order in orders {
        let filter = build_filter(
            48_000.0,
            1_000.0,
            order,
            TuningMode::MinusThreeDb,
            FilterSlopeMode::LowPass,
            1.0,
        )?;
        let dc_mag = filter.magnitude_response(0.0);
        assert!((dc_mag - 1.0).abs() < 1.0e-12);
    }
    Ok(())
}

#[test]
fn minus_three_db_tuning_matches_cutoff_magnitude() -> Result<(), BesselThomsonError> {
    let orders = [
        FilterOrder::Order1,
        FilterOrder::Order2,
        FilterOrder::Order3,
        FilterOrder::Order4,
        FilterOrder::Order5,
        FilterOrder::Order6,
    ];
    for order in orders {
        let filter = build_filter(
            48_000.0,
            2_000.0,
            order,
            TuningMode::MinusThreeDb,
            FilterSlopeMode::LowPass,
            1.0,
        )?;
        let db = filter.magnitude_db(2_000.0);
        assert!((db + 3.0103).abs() < 0.05);
    }
    Ok(())
}

#[test]
fn highpass_attenuates_dc_and_passes_nyquist() -> Result<(), BesselThomsonError> {
    let orders = [
        FilterOrder::Order1,
        FilterOrder::Order2,
        FilterOrder::Order3,
        FilterOrder::Order4,
        FilterOrder::Order5,
        FilterOrder::Order6,
    ];
    for order in orders {
        let filter = build_filter(
            48_000.0,
            1_000.0,
            order,
            TuningMode::MinusThreeDb,
            FilterSlopeMode::HighPass,
            1.0,
        )?;
        assert!(filter.magnitude_response(0.0) < 1.0e-12);
        assert!((filter.magnitude_response(24_000.0) - 1.0).abs() < 1.0e-9);
    }
    Ok(())
}

#[test]
fn delay_matched_mode_preserves_flat_group_delay() -> Result<(), BesselThomsonError> {
    let filter = build_filter(
        48_000.0,
        1_000.0,
        FilterOrder::Order4,
        TuningMode::DelayMatched,
        FilterSlopeMode::LowPass,
        1.0,
    )?;
    let nominal_delay = filter.nominal_dc_group_delay_samples();
    let analysis = filter.analyze_passband_group_delay(900.0, 32)?;
    assert!((analysis.dc_delay_samples - nominal_delay).abs() < 0.15);
    assert!(analysis.flatness_ratio < 0.03);
    Ok(())
}

#[test]
fn step_response_has_minimal_overshoot() -> Result<(), BesselThomsonError> {
    let mut filter = build_filter(
        48_000.0,
        1_500.0,
        FilterOrder::Order4,
        TuningMode::MinusThreeDb,
        FilterSlopeMode::LowPass,
        1.0,
    )?;
    let mut peak = 0.0_f64;
    let mut last = 0.0_f64;
    for _ in 0..2048 {
        last = filter.process_sample_mono(1.0);
        if last > peak {
            peak = last;
        }
    }
    assert!((last - 1.0).abs() < 1.0e-6);
    assert!(peak < 1.012);
    Ok(())
}

#[test]
fn mix_zero_acts_as_transparent_bypass() -> Result<(), BesselThomsonError> {
    let mut filter = build_filter(
        48_000.0,
        500.0,
        FilterOrder::Order6,
        TuningMode::MinusThreeDb,
        FilterSlopeMode::LowPass,
        0.0,
    )?;
    for idx in 0..64 {
        let input = (idx as f64) * 0.01 - 0.3;
        let out = filter.process_sample_mono(input);
        assert!((out - input).abs() < 1.0e-15);
    }
    Ok(())
}

#[test]
fn stereo_channels_process_independently_and_reset() -> Result<(), BesselThomsonError> {
    let mut filter = build_filter(
        48_000.0,
        1_200.0,
        FilterOrder::Order3,
        TuningMode::MinusThreeDb,
        FilterSlopeMode::LowPass,
        1.0,
    )?;
    let mut left = [1.0, 0.5, 0.0, -0.5, 0.25];
    let mut right = [0.0, 0.0, 0.0, 0.0, 0.0];
    filter.process_block_stereo(&mut left, &mut right)?;
    assert!(left[0] > 0.0);
    for sample in right {
        assert!(sample.abs() < 1.0e-15);
    }
    filter.reset();
    let after = filter.process_sample_mono(0.0);
    assert!(after.abs() < 1.0e-15);
    Ok(())
}

#[test]
fn update_config_switches_order_and_slope() -> Result<(), BesselThomsonError> {
    let mut filter = build_filter(
        48_000.0,
        1_000.0,
        FilterOrder::Order2,
        TuningMode::DelayMatched,
        FilterSlopeMode::LowPass,
        1.0,
    )?;
    assert_eq!(filter.section_coeffs().len(), 1);
    let next = BesselThomsonConfig::new(
        96_000.0,
        3_000.0,
        FilterOrder::Order5,
        TuningMode::MinusThreeDb,
        FilterSlopeMode::HighPass,
        0.75,
    );
    filter.update_config(next)?;
    assert_eq!(filter.section_coeffs().len(), 3);
    assert_eq!(filter.config(), next);
    Ok(())
}

#[test]
fn rejects_invalid_parameters_with_chinese_messages() {
    let bad_sr = build_filter(
        4_000.0,
        1_000.0,
        FilterOrder::Order2,
        TuningMode::DelayMatched,
        FilterSlopeMode::LowPass,
        1.0,
    );
    assert!(bad_sr.is_err());
    if let Err(err) = bad_sr {
        assert!(err.to_string().contains("采样率无效"));
    }

    let bad_cutoff = build_filter(
        48_000.0,
        22_000.0,
        FilterOrder::Order2,
        TuningMode::DelayMatched,
        FilterSlopeMode::LowPass,
        1.0,
    );
    assert!(bad_cutoff.is_err());
    if let Err(err) = bad_cutoff {
        assert!(err.to_string().contains("截止频率无效"));
    }

    let bad_mix = build_filter(
        48_000.0,
        1_000.0,
        FilterOrder::Order2,
        TuningMode::DelayMatched,
        FilterSlopeMode::LowPass,
        1.5,
    );
    assert!(bad_mix.is_err());
    if let Err(err) = bad_mix {
        assert!(err.to_string().contains("干湿混合比例无效"));
    }
}

#[test]
fn rejects_mismatched_blocks_and_non_finite_samples() -> Result<(), BesselThomsonError> {
    let mut filter = build_filter(
        48_000.0,
        1_000.0,
        FilterOrder::Order2,
        TuningMode::DelayMatched,
        FilterSlopeMode::LowPass,
        1.0,
    )?;
    let mut left = [0.0; 4];
    let mut right = [0.0; 3];
    let mismatch = filter.process_block_stereo(&mut left, &mut right);
    assert!(mismatch.is_err());
    if let Err(err) = mismatch {
        assert!(err.to_string().contains("长度不一致"));
    }

    let mut bad_buf = [0.0, f64::NAN, 0.2];
    let nan_err = filter.process_block_mono(&mut bad_buf);
    assert!(nan_err.is_err());
    if let Err(err) = nan_err {
        assert!(err.to_string().contains("非有限音频采样值"));
    }
    Ok(())
}

#[test]
fn rejects_invalid_analysis_range() -> Result<(), BesselThomsonError> {
    let filter = build_filter(
        48_000.0,
        1_000.0,
        FilterOrder::Order4,
        TuningMode::DelayMatched,
        FilterSlopeMode::LowPass,
        1.0,
    )?;
    let err_res = filter.analyze_passband_group_delay(1_000.0, 1);
    assert!(err_res.is_err());
    if let Err(err) = err_res {
        assert!(err.to_string().contains("群延迟分析参数无效"));
    }
    Ok(())
}

#[test]
fn chinese_labels_are_populated() {
    assert!(!FilterOrder::Order1.label_zh().is_empty());
    assert!(!FilterOrder::Order6.label_zh().is_empty());
    assert!(!TuningMode::DelayMatched.label_zh().is_empty());
    assert!(!TuningMode::MinusThreeDb.label_zh().is_empty());
    assert!(!FilterSlopeMode::LowPass.label_zh().is_empty());
    assert!(!FilterSlopeMode::HighPass.label_zh().is_empty());
}

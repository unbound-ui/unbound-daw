use super::*;

fn sample_geometries(layout: SurroundLayout, radius_m: f64) -> Vec<SpeakerGeometry> {
    standard_layout_specs(layout)
        .into_values()
        .map(|spec| SpeakerGeometry {
            channel: spec.channel,
            azimuth_deg: spec.azimuth_deg,
            elevation_deg: spec.elevation_deg,
            distance_m: radius_m,
        })
        .collect()
}

fn sample_measurements(
    layout: SurroundLayout,
    bed_dbc: f64,
    lfe_dbc: f64,
) -> Vec<ChannelSplMeasurement> {
    required_channels(layout)
        .into_iter()
        .map(|channel| ChannelSplMeasurement {
            channel,
            measured_dbc: if channel.is_lfe() { lfe_dbc } else { bed_dbc },
            is_lfe_band_limited: channel.is_lfe(),
        })
        .collect()
}

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn speed_of_sound_matches_temperature_model() {
    let c0 = speed_of_sound_mps(0.0);
    assert!(matches!(c0, Ok(v) if approx_eq(v, 331.3, 1e-9)));

    let c20 = speed_of_sound_mps(20.0);
    assert!(matches!(c20, Ok(v) if approx_eq(v, 343.42, 1e-9)));

    assert!(matches!(
        speed_of_sound_mps(-50.0),
        Err(DelayTrimError::InvalidTemperatureC(_))
    ));
    assert!(matches!(
        speed_of_sound_mps(f64::NAN),
        Err(DelayTrimError::InvalidTemperatureC(_))
    ));
}

#[test]
fn standard_layout_channel_counts_and_angles() {
    let s51 = standard_layout_specs(SurroundLayout::Layout51);
    assert_eq!(s51.len(), 6);
    assert_eq!(
        s51.get(&SpeakerChannel::LeftSurround)
            .map(|s| s.azimuth_deg),
        Some(-110.0)
    );

    let s71 = standard_layout_specs(SurroundLayout::Layout71);
    assert_eq!(s71.len(), 8);
    assert_eq!(
        s71.get(&SpeakerChannel::LeftRearSurround)
            .map(|s| s.azimuth_deg),
        Some(-140.0)
    );

    let s714 = standard_layout_specs(SurroundLayout::Layout714);
    assert_eq!(s714.len(), 12);
    assert_eq!(
        s714.get(&SpeakerChannel::LeftTopFront)
            .map(|s| s.elevation_deg),
        Some(45.0)
    );
}

#[test]
fn non_equidistant_delay_alignment_computes_sub_sample_delays() {
    let mut geoms = sample_geometries(SurroundLayout::Layout51, 3.0);
    for g in &mut geoms {
        if g.channel == SpeakerChannel::LeftSurround {
            g.distance_m = 2.0;
        }
    }
    let report = match compute_delay_alignment(SurroundLayout::Layout51, &geoms, 20.0, 48_000.0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert!(approx_eq(report.reference_distance_m, 3.0, 1e-9));
    let left_delay = report
        .channels
        .get(&SpeakerChannel::Left)
        .map(|c| c.delay_ms);
    assert!(matches!(left_delay, Some(v) if approx_eq(v, 0.0, 1e-9)));

    let Some(ls) = report.channels.get(&SpeakerChannel::LeftSurround) else {
        assert!(false, "缺少左环绕结果");
        return;
    };
    let target_s = 1.0 / 343.42;
    assert!(approx_eq(ls.delay_ms, target_s * 1000.0, 1e-6));
    assert!(approx_eq(ls.delay_samples, target_s * 48_000.0, 1e-6));
    assert_eq!(ls.integer_samples, 139);
    assert!(ls.fractional_sample > 0.7 && ls.fractional_sample < 0.8);
}

#[test]
fn temperature_change_shifts_delay_compensation() {
    let mut geoms = sample_geometries(SurroundLayout::Layout71, 3.5);
    for g in &mut geoms {
        if g.channel == SpeakerChannel::Center {
            g.distance_m = 2.5;
        }
    }
    let cold = match compute_delay_alignment(SurroundLayout::Layout71, &geoms, 10.0, 96_000.0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let warm = match compute_delay_alignment(SurroundLayout::Layout71, &geoms, 30.0, 96_000.0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let c_cold = cold
        .channels
        .get(&SpeakerChannel::Center)
        .map(|c| c.delay_ms);
    let c_warm = warm
        .channels
        .get(&SpeakerChannel::Center)
        .map(|c| c.delay_ms);
    match (c_cold, c_warm) {
        (Some(d1), Some(d2)) => assert!(d1 > d2),
        _ => assert!(false, "缺少中置结果"),
    }
}

#[test]
fn spl_calibration_supports_79_and_85_dbc_with_lfe_plus_10db() {
    let m79 = sample_measurements(SurroundLayout::Layout51, 77.5, 89.0);
    let r79 = match compute_spl_calibration(
        SurroundLayout::Layout51,
        &m79,
        ReferenceSplStandard::SmallRoom79Dbc,
        12.0,
        0.5,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert!(r79.all_within_range);
    let left_trim = r79
        .channels
        .get(&SpeakerChannel::Left)
        .map(|c| c.trim_gain_db);
    assert!(matches!(left_trim, Some(v) if approx_eq(v, 1.5, 1e-9)));
    assert!(
        matches!(r79.lfe_check, Some(c) if c.compliant && approx_eq(c.target_lfe_dbc, 89.0, 1e-9))
    );

    let m85 = sample_measurements(SurroundLayout::Layout714, 85.0, 96.5);
    let r85 = match compute_spl_calibration(
        SurroundLayout::Layout714,
        &m85,
        ReferenceSplStandard::ReferenceCinema85Dbc,
        12.0,
        0.5,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert!(
        matches!(r85.lfe_check, Some(c) if !c.compliant && approx_eq(c.deviation_db, 1.5, 1e-9))
    );
}

#[test]
fn rejects_unbandlimited_lfe_and_missing_or_duplicate_channels() {
    let mut bad_lfe = sample_measurements(SurroundLayout::Layout51, 79.0, 89.0);
    for m in &mut bad_lfe {
        if m.channel == SpeakerChannel::Lfe {
            m.is_lfe_band_limited = false;
        }
    }
    assert!(matches!(
        compute_spl_calibration(
            SurroundLayout::Layout51,
            &bad_lfe,
            ReferenceSplStandard::SmallRoom79Dbc,
            12.0,
            0.5
        ),
        Err(DelayTrimError::InvalidLfeBandLimitFlag)
    ));

    let mut missing = sample_geometries(SurroundLayout::Layout51, 2.5);
    missing.pop();
    assert!(matches!(
        validate_geometry_set(SurroundLayout::Layout51, &missing),
        Err(DelayTrimError::MissingRequiredChannel { .. })
    ));

    let mut dup = sample_geometries(SurroundLayout::Layout51, 2.5);
    dup.push(dup[0]);
    assert!(matches!(
        validate_geometry_set(SurroundLayout::Layout51, &dup),
        Err(DelayTrimError::DuplicateChannel(_))
    ));
}

#[test]
fn inverse_square_and_pink_noise_helpers_work() {
    let trim = inverse_square_trim_db(1.5, 3.0);
    assert!(matches!(trim, Ok(v) if approx_eq(v, -6.0205999, 1e-5)));

    let gain = pink_noise_reference_gain_db(-23.0, -20.0);
    assert!(matches!(gain, Ok(v) if approx_eq(v, 3.0, 1e-9)));
}

#[test]
fn full_calibration_plan_aggregates_all_checks() {
    let cfg = CalibrationConfig::default_for(
        SurroundLayout::Layout714,
        48_000.0,
        ReferenceSplStandard::SmallRoom79Dbc,
    );
    let mut geoms = sample_geometries(SurroundLayout::Layout714, 3.0);
    for g in &mut geoms {
        if g.channel == SpeakerChannel::LeftTopFront {
            g.azimuth_deg = -42.0;
        }
    }
    let meas = sample_measurements(SurroundLayout::Layout714, 79.0, 89.0);
    let plan = match build_calibration_plan(&cfg, &geoms, &meas) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert!(plan.angles_compliant);
    assert!(plan.spl_report.all_within_range);
    assert!(matches!(plan.spl_report.lfe_check, Some(c) if c.compliant));
    assert_eq!(plan.delay_report.channels.len(), 12);
}

#[test]
fn error_messages_are_chinese() {
    let err = DelayTrimError::EmptySpeakerSet;
    let msg = format!("{err}");
    assert!(msg.contains("扬声器"));
}

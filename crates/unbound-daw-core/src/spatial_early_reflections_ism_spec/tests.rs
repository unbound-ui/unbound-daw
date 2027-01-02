use super::*;

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn default_order_two_produces_exact_25_unique_taps() -> Result<(), EarlyReflectionsIsmError> {
    let config = build_default_control_room_config();
    let report = solve_early_reflections_ism(&config)?;

    assert_eq!(report.counts_by_order.get(&0).copied(), Some(1));
    assert_eq!(report.counts_by_order.get(&1).copied(), Some(6));
    assert_eq!(report.counts_by_order.get(&2).copied(), Some(18));
    assert_eq!(report.first_order_taps.len(), 6);
    assert_eq!(report.second_order_taps.len(), 18);
    assert_eq!(report.all_taps.len(), 25);

    let mut ids = BTreeSet::new();
    for tap in &report.all_taps {
        assert!(ids.insert(tap.id.clone()));
    }
    Ok(())
}

#[test]
fn order_zero_and_one_respect_max_order() -> Result<(), EarlyReflectionsIsmError> {
    let mut cfg0 = build_default_control_room_config();
    cfg0.max_order = 0;
    let rep0 = solve_early_reflections_ism(&cfg0)?;
    assert_eq!(rep0.all_taps.len(), 1);
    assert!(rep0.first_order_taps.is_empty());
    assert!(rep0.second_order_taps.is_empty());
    assert!(rep0.initial_time_delay_gap_ms.is_none());

    let mut cfg1 = build_default_control_room_config();
    cfg1.max_order = 1;
    let rep1 = solve_early_reflections_ism(&cfg1)?;
    assert_eq!(rep1.all_taps.len(), 7);
    assert_eq!(rep1.first_order_taps.len(), 6);
    assert!(rep1.second_order_taps.is_empty());
    assert!(rep1.initial_time_delay_gap_ms.is_some());
    Ok(())
}

#[test]
fn west_and_floor_first_order_delays_match_analytic_geometry()
-> Result<(), EarlyReflectionsIsmError> {
    let room = RoomDimensions::new(6.0, 4.0, 3.0);
    let source = Point3D::new(1.0, 2.0, 1.0);
    let listener = Point3D::new(4.0, 2.0, 1.0);
    let mut cfg = IsmConfig::new(room, source, listener, RoomMaterialSet::uniform(0.0));
    cfg.air_absorption_np_per_m.clear();
    for band in FrequencyBand::all() {
        cfg.air_absorption_np_per_m.insert(band, 0.0);
    }

    let report = solve_early_reflections_ism(&cfg)?;
    assert!(approx_eq(report.direct_tap.distance_m, 3.0, 1e-9));
    let expected_direct_ms = (3.0 / 343.0) * 1000.0;
    assert!(approx_eq(
        report.direct_tap.delay_ms,
        expected_direct_ms,
        1e-9
    ));

    let west_tap = report.first_order_taps.iter().find(|t| t.id == "1:X0");
    assert!(west_tap.is_some());
    if let Some(tap) = west_tap {
        assert!(approx_eq(tap.distance_m, 5.0, 1e-9));
        assert!(approx_eq(tap.broadband_gain_1khz, 0.2, 1e-9));
    }

    let floor_tap = report.first_order_taps.iter().find(|t| t.id == "1:Z0");
    assert!(floor_tap.is_some());
    if let Some(tap) = floor_tap {
        let expected_d = (3.0_f64 * 3.0 + 2.0 * 2.0).sqrt();
        assert!(approx_eq(tap.distance_m, expected_d, 1e-9));
        assert!(approx_eq(tap.broadband_gain_1khz, 1.0 / expected_d, 1e-9));
    }
    Ok(())
}

#[test]
fn higher_absorption_strictly_reduces_reflection_gain() -> Result<(), EarlyReflectionsIsmError> {
    let room = RoomDimensions::new(5.0, 5.0, 3.0);
    let source = Point3D::new(1.5, 2.5, 1.5);
    let listener = Point3D::new(3.5, 2.5, 1.5);

    let hard_cfg = IsmConfig::new(room, source, listener, RoomMaterialSet::uniform(0.05));
    let soft_cfg = IsmConfig::new(room, source, listener, RoomMaterialSet::uniform(0.65));

    let hard_rep = solve_early_reflections_ism(&hard_cfg)?;
    let soft_rep = solve_early_reflections_ism(&soft_cfg)?;

    for (h, s) in hard_rep
        .first_order_taps
        .iter()
        .zip(soft_rep.first_order_taps.iter())
    {
        assert!(s.broadband_gain_1khz < h.broadband_gain_1khz);
    }

    let hard_1k = hard_rep
        .direct_to_early_ratio_db
        .get(&FrequencyBand::Hz1000)
        .copied()
        .unwrap_or(0.0);
    let soft_1k = soft_rep
        .direct_to_early_ratio_db
        .get(&FrequencyBand::Hz1000)
        .copied()
        .unwrap_or(0.0);
    assert!(soft_1k > hard_1k);
    Ok(())
}

#[test]
fn air_absorption_attenuates_high_frequencies_more_than_low() -> Result<(), EarlyReflectionsIsmError>
{
    let room = RoomDimensions::new(12.0, 8.0, 5.0);
    let source = Point3D::new(2.0, 4.0, 1.5);
    let listener = Point3D::new(10.0, 4.0, 1.5);
    let cfg = IsmConfig::new(room, source, listener, RoomMaterialSet::uniform(0.2));
    let rep = solve_early_reflections_ism(&cfg)?;

    let low = rep
        .direct_tap
        .band_gains
        .get(&FrequencyBand::Hz125)
        .copied()
        .unwrap_or(0.0);
    let high = rep
        .direct_tap
        .band_gains
        .get(&FrequencyBand::Hz8000)
        .copied()
        .unwrap_or(0.0);
    assert!(high < low);
    Ok(())
}

#[test]
fn taps_are_sorted_by_delay_and_window_filter_works() -> Result<(), EarlyReflectionsIsmError> {
    let cfg = build_default_control_room_config();
    let rep = solve_early_reflections_ism(&cfg)?;

    for pair in rep.all_taps.windows(2) {
        assert!(pair[0].delay_ms <= pair[1].delay_ms);
        assert!(pair[0].delay_samples <= pair[1].delay_samples);
    }

    let early_15ms = filter_taps_by_delay_window(&rep, 0.0, 15.0);
    assert!(!early_15ms.is_empty());
    assert!(early_15ms.len() < rep.all_taps.len());
    for tap in &early_15ms {
        assert!(tap.delay_ms <= 15.0);
    }
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let mut bad_room = build_default_control_room_config();
    bad_room.room.length_x_m = 0.0;
    let err = solve_early_reflections_ism(&bad_room);
    assert!(matches!(
        err,
        Err(EarlyReflectionsIsmError::InvalidRoomDimension { axis: "X", .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("房间"));
    }

    let mut outside = build_default_control_room_config();
    outside.source.x_m = 9.0;
    let err = solve_early_reflections_ism(&outside);
    assert!(matches!(
        err,
        Err(EarlyReflectionsIsmError::PointOutsideRoom {
            role: "声源",
            axis: "X",
            ..
        })
    ));

    let mut bad_order = build_default_control_room_config();
    bad_order.max_order = 3;
    assert!(matches!(
        solve_early_reflections_ism(&bad_order),
        Err(EarlyReflectionsIsmError::InvalidMaxOrder { order: 3 })
    ));

    let mut bad_alpha = build_default_control_room_config();
    bad_alpha.materials = RoomMaterialSet::uniform(1.2);
    assert!(matches!(
        solve_early_reflections_ism(&bad_alpha),
        Err(EarlyReflectionsIsmError::InvalidAbsorptionCoefficient { .. })
    ));

    let mut bad_rate = build_default_control_room_config();
    bad_rate.sample_rate_hz = 0;
    assert!(matches!(
        solve_early_reflections_ism(&bad_rate),
        Err(EarlyReflectionsIsmError::InvalidSampleRate { sample_rate_hz: 0 })
    ));

    let mut degenerate = build_default_control_room_config();
    degenerate.listener = degenerate.source;
    assert!(matches!(
        solve_early_reflections_ism(&degenerate),
        Err(EarlyReflectionsIsmError::DegenerateDirectDistance { .. })
    ));
}

#[test]
fn sabine_rt60_is_positive_and_decreases_with_absorption() -> Result<(), EarlyReflectionsIsmError> {
    let room = RoomDimensions::new(6.0, 4.0, 3.0);
    let source = Point3D::new(1.5, 2.0, 1.2);
    let listener = Point3D::new(4.5, 2.0, 1.2);
    let low_abs = solve_early_reflections_ism(&IsmConfig::new(
        room,
        source,
        listener,
        RoomMaterialSet::uniform(0.15),
    ))?;
    let high_abs = solve_early_reflections_ism(&IsmConfig::new(
        room,
        source,
        listener,
        RoomMaterialSet::uniform(0.50),
    ))?;

    let rt_low = low_abs
        .sabine_rt60_s_by_band
        .get(&FrequencyBand::Hz1000)
        .copied()
        .unwrap_or(0.0);
    let rt_high = high_abs
        .sabine_rt60_s_by_band
        .get(&FrequencyBand::Hz1000)
        .copied()
        .unwrap_or(0.0);
    assert!(rt_low.is_finite() && rt_low > 0.0);
    assert!(rt_high.is_finite() && rt_high > 0.0);
    assert!(rt_high < rt_low);
    assert!(low_abs.summary_zh.contains("ITDG"));
    Ok(())
}

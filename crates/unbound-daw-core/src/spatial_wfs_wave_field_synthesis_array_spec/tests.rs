use super::{
    AcousticEnvironment, ArrayGeometryKind, SecondarySourceArray, TaperingConfig, Vec2,
    VirtualSource, WfsError, compute_spatial_aliasing_hz, recommended_max_spacing_m,
    synthesize_driving_table,
};
use std::f64::consts::PI;

fn must<T, E: std::fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            loop {}
        }
    }
}

#[test]
fn linear_array_point_source_delay_and_amplitude_symmetry() {
    let array = must(SecondarySourceArray::build_linear(
        Vec2::new(-2.0, 0.0),
        Vec2::new(2.0, 0.0),
        9,
        true,
    ));
    assert_eq!(array.kind(), ArrayGeometryKind::Linear);
    assert_eq!(array.speaker_count(), 9);
    assert!((array.mean_spacing_m() - 0.5).abs() < 1e-9);

    let env = must(AcousticEnvironment::standard(48_000.0));
    let source = must(VirtualSource::point(1, Vec2::new(0.0, -2.0), 1.0));
    let tapering = TaperingConfig::disabled();

    let table = must(synthesize_driving_table(
        &array, &source, &env, &tapering, 1_500.0,
    ));
    assert_eq!(table.active_count(), 9);

    let center = must(table.by_speaker.get(&4).ok_or("缺少中心扬声器"));
    let left = must(table.by_speaker.get(&1).ok_or("缺少左侧扬声器"));
    let right = must(table.by_speaker.get(&7).ok_or("缺少右侧扬声器"));

    assert!(center.delay_seconds < left.delay_seconds);
    assert!(center.raw_gain > left.raw_gain);
    assert!((left.delay_seconds - right.delay_seconds).abs() < 1e-9);
    assert!((left.raw_gain - right.raw_gain).abs() < 1e-9);
}

#[test]
fn plane_wave_constant_delay_gradient_and_incidence() {
    let array = must(SecondarySourceArray::build_linear(
        Vec2::new(-1.5, 0.0),
        Vec2::new(1.5, 0.0),
        7,
        true,
    ));
    let env = must(AcousticEnvironment::standard(48_000.0));
    let theta = PI / 6.0;
    let dir = Vec2::new(theta.sin(), theta.cos());
    let source = must(VirtualSource::plane_wave(2, dir, 1.0));
    let tapering = TaperingConfig::disabled();

    let table = must(synthesize_driving_table(
        &array, &source, &env, &tapering, 1_500.0,
    ));
    assert_eq!(table.active_count(), 7);
    assert!(table.causal_offset_seconds > 0.0);

    let target_step = array.mean_spacing_m() * theta.sin() / env.speed_of_sound_mps;
    for idx in 0..6 {
        let a = must(table.by_speaker.get(&idx).ok_or("缺少扬声器"));
        let b = must(table.by_speaker.get(&(idx + 1)).ok_or("缺少扬声器"));
        let diff = b.delay_seconds - a.delay_seconds;
        assert!((diff - target_step).abs() < 1e-9);
        assert!((a.incidence_angle_rad - theta).abs() < 1e-9);
    }
}

#[test]
fn focused_source_delay_reversal_converges_at_focus() {
    let array = must(SecondarySourceArray::build_linear(
        Vec2::new(-2.0, 0.0),
        Vec2::new(2.0, 0.0),
        9,
        true,
    ));
    let env = must(AcousticEnvironment::standard(48_000.0));
    let focus_pos = Vec2::new(0.0, 1.5);
    let source = must(VirtualSource::focused(
        3,
        focus_pos,
        Vec2::new(0.0, 1.0),
        1.0,
    ));
    let tapering = TaperingConfig::disabled();

    let table = must(synthesize_driving_table(
        &array, &source, &env, &tapering, 1_500.0,
    ));
    assert_eq!(table.active_count(), 9);

    let edge = must(table.by_speaker.get(&0).ok_or("缺少边缘扬声器"));
    let center = must(table.by_speaker.get(&4).ok_or("缺少中心扬声器"));
    assert!(edge.delay_seconds < center.delay_seconds);

    let mut arrival_times = Vec::new();
    for spk in array.speakers() {
        let entry = must(table.by_speaker.get(&spk.index).ok_or("缺少条目"));
        let travel_time = spk.position.distance(focus_pos) / env.speed_of_sound_mps;
        arrival_times.push(entry.delay_seconds + travel_time);
    }
    let ref_arrival = arrival_times[0];
    for t in arrival_times {
        assert!((t - ref_arrival).abs() < 1e-9);
    }
}

#[test]
fn cosine_tapering_window_suppresses_edges_and_preserves_center() {
    let config = must(TaperingConfig::new(true, 0.25, 0.1));
    let w0 = must(config.weight_at_normalized_pos(0.0));
    let w_mid_edge = must(config.weight_at_normalized_pos(0.125));
    let w_center = must(config.weight_at_normalized_pos(0.5));
    let w_end = must(config.weight_at_normalized_pos(1.0));

    assert!((w0 - 0.1).abs() < 1e-9);
    assert!((w_end - 0.1).abs() < 1e-9);
    assert!(w_mid_edge > w0 && w_mid_edge < 1.0);
    assert!((w_center - 1.0).abs() < 1e-9);

    let array = must(SecondarySourceArray::build_linear(
        Vec2::new(-2.0, 0.0),
        Vec2::new(2.0, 0.0),
        9,
        true,
    ));
    let env = must(AcousticEnvironment::standard(48_000.0));
    let source = must(VirtualSource::point(4, Vec2::new(0.0, -3.0), 1.0));
    let table = must(synthesize_driving_table(
        &array, &source, &env, &config, 1_000.0,
    ));

    let e0 = must(table.by_speaker.get(&0).ok_or("缺少左端扬声器"));
    let e4 = must(table.by_speaker.get(&4).ok_or("缺少中心扬声器"));
    let e8 = must(table.by_speaker.get(&8).ok_or("缺少右端扬声器"));
    assert!(e0.taper_weight < e4.taper_weight);
    assert!((e0.taper_weight - e8.taper_weight).abs() < 1e-9);
    assert!((e4.taper_weight - 1.0).abs() < 1e-9);
}

#[test]
fn spatial_aliasing_frequency_respects_spacing_and_incidence() {
    let f_tight = must(compute_spatial_aliasing_hz(0.10, 343.0, PI / 6.0, 0.0));
    let f_wide = must(compute_spatial_aliasing_hz(0.20, 343.0, PI / 6.0, 0.0));
    let f_grazing = must(compute_spatial_aliasing_hz(0.10, 343.0, PI / 2.0, PI / 2.0));

    assert!(f_tight > f_wide);
    assert!((f_tight / f_wide - 2.0).abs() < 1e-9);
    assert!((f_grazing - 343.0 / 0.20).abs() < 1e-9);

    let rec = must(recommended_max_spacing_m(1_715.0, 343.0));
    assert!((rec - 0.10).abs() < 1e-9);
}

#[test]
fn circular_array_geometry_normals_and_active_mask() {
    let array = must(SecondarySourceArray::build_circular(
        Vec2::new(0.0, 0.0),
        2.0,
        16,
    ));
    assert!(array.is_closed());
    assert_eq!(array.speaker_count(), 16);
    assert!(array.tags().contains("circular"));

    for spk in array.speakers() {
        assert!((spk.inward_normal.norm() - 1.0).abs() < 1e-9);
        let to_center = array.center().sub(spk.position).normalize();
        let dot = match to_center {
            Some(v) => v.dot(spk.inward_normal),
            None => 0.0,
        };
        assert!((dot - 1.0).abs() < 1e-9);
    }

    let env = must(AcousticEnvironment::standard(48_000.0));
    let source = must(VirtualSource::point(5, Vec2::new(-5.0, 0.0), 1.0));
    let tapering = TaperingConfig::default_cosine();
    let table = must(synthesize_driving_table(
        &array, &source, &env, &tapering, 1_000.0,
    ));

    assert!(table.active_count() > 0 && table.active_count() < 16);
    let front = must(table.by_speaker.get(&8).ok_or("缺少前侧扬声器"));
    let back = must(table.by_speaker.get(&0).ok_or("缺少背侧扬声器"));
    assert!(front.active);
    assert!(!back.active);
}

#[test]
fn polyline_array_open_and_closed_arc_spacing() {
    let open_verts = [
        Vec2::new(-2.0, 0.0),
        Vec2::new(0.0, 0.0),
        Vec2::new(0.0, 2.0),
    ];
    let open_arr = must(SecondarySourceArray::build_polyline(
        &open_verts,
        false,
        9,
        true,
    ));
    assert_eq!(open_arr.kind(), ArrayGeometryKind::Polyline);
    assert!(!open_arr.is_closed());
    assert!((open_arr.total_length_m() - 4.0).abs() < 1e-9);

    let closed_verts = [
        Vec2::new(-1.0, -1.0),
        Vec2::new(1.0, -1.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(-1.0, 1.0),
    ];
    let closed_arr = must(SecondarySourceArray::build_polyline(
        &closed_verts,
        true,
        16,
        true,
    ));
    assert!(closed_arr.is_closed());
    assert!((closed_arr.total_length_m() - 8.0).abs() < 1e-9);
    assert!((closed_arr.mean_spacing_m() - 0.5).abs() < 1e-9);
}

#[test]
fn reference_line_calibration_normalizes_gain() {
    let array = must(SecondarySourceArray::build_linear(
        Vec2::new(-2.0, 0.0),
        Vec2::new(2.0, 0.0),
        9,
        true,
    ));
    let env = must(AcousticEnvironment::standard(48_000.0));
    let ref_pos = Vec2::new(0.0, 2.0);
    let source = must(
        must(VirtualSource::point(6, Vec2::new(0.0, -2.0), 0.75)).with_reference_position(ref_pos),
    );
    let tapering = TaperingConfig::default_cosine();

    let table = must(synthesize_driving_table(
        &array, &source, &env, &tapering, 1_500.0,
    ));
    let mut reconstructed = 0.0;
    for spk in array.speakers() {
        let entry = must(table.by_speaker.get(&spk.index).ok_or("缺少条目"));
        if entry.active {
            let d = spk.position.distance(ref_pos);
            reconstructed += entry.calibrated_gain / d.sqrt();
        }
    }
    assert!((reconstructed - 0.75).abs() < 1e-9);
}

#[test]
fn invalid_geometry_and_parameters_return_chinese_errors() {
    let err_count =
        SecondarySourceArray::build_linear(Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), 1, true);
    assert!(matches!(
        err_count,
        Err(WfsError::InvalidSpeakerCount { .. })
    ));
    if let Err(e) = err_count {
        assert!(e.to_string().contains("扬声器数量不足"));
    }

    let err_radius = SecondarySourceArray::build_circular(Vec2::new(0.0, 0.0), -1.0, 8);
    assert!(matches!(err_radius, Err(WfsError::InvalidGeometry(_))));
    if let Err(e) = err_radius {
        assert!(e.to_string().contains("阵列几何配置非法"));
    }

    let err_env = AcousticEnvironment::new(-343.0, 48_000.0, 2.0, 500.0);
    assert!(matches!(err_env, Err(WfsError::InvalidEnvironment(_))));
    if let Err(e) = err_env {
        assert!(e.to_string().contains("声学环境参数非法"));
    }

    let err_taper = TaperingConfig::new(true, 0.8, 0.0);
    assert!(matches!(err_taper, Err(WfsError::InvalidTapering(_))));
    if let Err(e) = err_taper {
        assert!(e.to_string().contains("边缘锥形窗参数非法"));
    }

    let err_coord = VirtualSource::point(9, Vec2::new(f64::NAN, 0.0), 1.0);
    assert!(matches!(err_coord, Err(WfsError::InvalidCoordinate(_))));
    if let Err(e) = err_coord {
        assert!(e.to_string().contains("坐标参数非法"));
    }

    let err_poly = SecondarySourceArray::build_polyline(
        &[Vec2::new(0.0, 0.0), Vec2::new(0.0, 0.0)],
        false,
        4,
        true,
    );
    assert!(matches!(err_poly, Err(WfsError::InvalidGeometry(_))));
}

#[test]
fn driving_table_delay_bounds_and_deterministic_collections() {
    let array = must(SecondarySourceArray::build_linear(
        Vec2::new(-1.0, 0.0),
        Vec2::new(1.0, 0.0),
        5,
        true,
    ));
    let tight_env = must(AcousticEnvironment::new(343.0, 48_000.0, 2.0, 1.0));
    let far_source = must(VirtualSource::point(7, Vec2::new(0.0, -5.0), 1.0));
    let tapering = TaperingConfig::default_cosine();

    let err = synthesize_driving_table(&array, &far_source, &tight_env, &tapering, 1_500.0);
    assert!(matches!(err, Err(WfsError::DelayExceedsLimit { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("超出上限"));
    }

    let normal_env = must(AcousticEnvironment::standard(48_000.0));
    let ok_table = must(synthesize_driving_table(
        &array,
        &far_source,
        &normal_env,
        &tapering,
        1_500.0,
    ));
    assert_eq!(
        ok_table.active_speaker_indices.len(),
        ok_table.active_count()
    );
    assert!(ok_table.min_aliasing_hz().is_some());
    assert!(ok_table.max_delay_seconds() > 0.0);
}

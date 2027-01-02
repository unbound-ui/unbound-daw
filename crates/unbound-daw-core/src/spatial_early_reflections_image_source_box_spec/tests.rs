use super::*;

fn sample_studio_room(alpha: f64) -> ShoeboxRoom {
    ShoeboxRoom::new(6.0, 8.0, 3.0, WallAbsorption::uniform(alpha))
}

#[test]
fn enumerates_exact_first_and_second_order_counts() {
    let first = enumerate_image_indices(1);
    assert_eq!(first.len(), 6);

    let up_to_second = enumerate_image_indices(2);
    assert_eq!(up_to_second.len(), 24);
}

#[test]
fn computes_valid_first_and_second_order_report_and_passes_spec() {
    let room = sample_studio_room(0.2);
    let source = Vec3Meters::new(2.0, 2.0, 1.5);
    let listener = Vec3Meters::new(4.0, 5.0, 1.5);
    let spec = EarlyReflectionSpec::default();

    let report = match compute_early_reflections(&room, source, listener, &spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    assert_eq!(report.total_first_order, 6);
    assert_eq!(report.total_second_order, 18);
    assert_eq!(report.taps.len(), 24);
    assert!(report.itdg_ms.is_some());
    assert!(validate_early_reflection_report(&room, &spec, &report).is_ok());

    let expected_direct = source.distance_to(listener);
    assert!((report.direct_distance_m - expected_direct).abs() < 1.0e-9);
    for tap in &report.taps {
        assert!(tap.path_length_m >= report.direct_distance_m - 1.0e-9);
        assert!(tap.gain_db <= 0.0 + 1.0e-9);
    }
}

#[test]
fn first_order_ceiling_and_floor_match_symmetry_when_centered() {
    let room = sample_studio_room(0.15);
    let source = Vec3Meters::new(3.0, 2.5, 1.5);
    let listener = Vec3Meters::new(3.0, 5.5, 1.5);
    let spec = EarlyReflectionSpec {
        max_order: 1,
        ..EarlyReflectionSpec::default()
    };

    let report = match compute_early_reflections(&room, source, listener, &spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    assert_eq!(report.total_first_order, 6);
    assert_eq!(report.total_second_order, 0);

    let floor_tap = report
        .taps
        .iter()
        .find(|t| t.wall_sequence == vec![WallFace::NegZ]);
    let ceiling_tap = report
        .taps
        .iter()
        .find(|t| t.wall_sequence == vec![WallFace::PosZ]);
    assert!(floor_tap.is_some() && ceiling_tap.is_some());
    if let (Some(f), Some(c)) = (floor_tap, ceiling_tap) {
        assert!((f.delay_ms - c.delay_ms).abs() < 1.0e-9);
        assert!((f.attenuation_amplitude - c.attenuation_amplitude).abs() < 1.0e-9);
        assert!(f.elevation_deg < 0.0);
        assert!(c.elevation_deg > 0.0);
    }
}

#[test]
fn wall_absorption_one_eliminates_reflections_from_that_wall() {
    let mut absorption = WallAbsorption::uniform(0.25);
    absorption.set(WallFace::NegZ, 1.0);
    let room = ShoeboxRoom::new(5.0, 6.0, 3.0, absorption);
    let source = Vec3Meters::new(1.5, 1.5, 1.2);
    let listener = Vec3Meters::new(3.5, 4.0, 1.5);
    let spec = EarlyReflectionSpec::default();

    let report = match compute_early_reflections(&room, source, listener, &spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    assert!(!report.wall_hit_counts.contains_key(&WallFace::NegZ));
    assert!(report.total_first_order == 5);
    assert!(validate_early_reflection_report(&room, &spec, &report).is_ok());
}

#[test]
fn rejects_invalid_absorption_and_out_of_bounds_positions() {
    let mut bad_abs = WallAbsorption::uniform(0.3);
    bad_abs.set(WallFace::PosX, 1.2);
    let bad_room = ShoeboxRoom::new(5.0, 6.0, 3.0, bad_abs);
    let spec = EarlyReflectionSpec::default();
    let err = compute_early_reflections(
        &bad_room,
        Vec3Meters::new(1.0, 1.0, 1.0),
        Vec3Meters::new(2.0, 2.0, 1.0),
        &spec,
    );
    assert!(matches!(
        err,
        Err(EarlyReflectionError::InvalidAbsorption { .. })
    ));

    let good_room = sample_studio_room(0.2);
    let pos_err = compute_early_reflections(
        &good_room,
        Vec3Meters::new(0.01, 2.0, 1.5),
        Vec3Meters::new(3.0, 4.0, 1.5),
        &spec,
    );
    assert!(matches!(
        pos_err,
        Err(EarlyReflectionError::InvalidPosition { .. })
    ));
}

#[test]
fn rejects_tampered_delay_or_energy_in_validation() {
    let room = sample_studio_room(0.2);
    let source = Vec3Meters::new(2.0, 2.0, 1.5);
    let listener = Vec3Meters::new(4.0, 5.0, 1.5);
    let spec = EarlyReflectionSpec::default();

    let mut report = match compute_early_reflections(&room, source, listener, &spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    report.taps[0].delay_ms += 1.0;
    let err = validate_early_reflection_report(&room, &spec, &report);
    assert!(matches!(
        err,
        Err(EarlyReflectionError::ValidationFailed { .. })
    ));
}

#[test]
fn sabine_and_eyring_rt60_follow_expected_ordering() {
    let room = sample_studio_room(0.3);
    let sabine = match room.sabine_rt60_s() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let eyring = match room.eyring_rt60_s() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert!(sabine > 0.0);
    assert!(eyring > 0.0);
    assert!(eyring < sabine);
}

#[test]
fn max_delay_cutoff_filters_late_reflections() {
    let room = ShoeboxRoom::new(12.0, 16.0, 6.0, WallAbsorption::uniform(0.1));
    let source = Vec3Meters::new(3.0, 3.0, 2.0);
    let listener = Vec3Meters::new(9.0, 11.0, 2.0);
    let spec = EarlyReflectionSpec {
        max_delay_ms: 45.0,
        ..EarlyReflectionSpec::default()
    };

    let report = match compute_early_reflections(&room, source, listener, &spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    assert!(report.taps.len() < 24);
    for tap in &report.taps {
        assert!(tap.delay_ms <= 45.0 + 1.0e-6);
    }
    assert!(validate_early_reflection_report(&room, &spec, &report).is_ok());
}

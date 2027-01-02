use super::{
    ImageSourceLatticeKey, ReflectionOrder, ShoeboxEarlyReflectionError, ShoeboxRoomSpec,
    ShoeboxWallId, Vec3M, WallAbsorptionProfile, compute_early_reflections,
    default_speed_of_sound_mps, expected_tap_count, second_order_only_tap_count,
};
use std::collections::BTreeMap;

fn sample_room() -> ShoeboxRoomSpec {
    ShoeboxRoomSpec {
        dimensions_m: Vec3M::new(6.0, 8.0, 3.0),
        speed_of_sound_mps: default_speed_of_sound_mps(),
        sample_rate_hz: 48_000,
        air_absorption_db_per_m: 0.01,
        walls: WallAbsorptionProfile::studio_control_room(),
    }
}

#[test]
fn first_order_returns_six_sorted_taps() {
    let room = sample_room();
    let src = Vec3M::new(3.0, 6.0, 1.5);
    let lst = Vec3M::new(3.0, 2.0, 1.5);
    let report = match compute_early_reflections(&room, src, lst, ReflectionOrder::First) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };
    assert_eq!(
        report.taps.len(),
        expected_tap_count(ReflectionOrder::First)
    );
    for tap in &report.taps {
        assert_eq!(tap.order, ReflectionOrder::First);
        assert_eq!(tap.wall_hits.len(), 1);
        assert!(tap.polarity_inverted);
        assert!(tap.relative_delay_ms >= 0.0);
        assert!(tap.combined_gain > 0.0 && tap.combined_gain <= 1.0);
    }
    for pair in report.taps.windows(2) {
        assert!(pair[0].relative_delay_ms <= pair[1].relative_delay_ms);
    }
    assert!((report.direct_distance_m - 4.0).abs() < 1.0e-9);
    let floor_tap = report.taps.iter().find(|t| {
        t.key
            == ImageSourceLatticeKey {
                ix: 0,
                iy: 0,
                iz: -1,
            }
    });
    assert!(floor_tap.is_some());
    if let Some(tap) = floor_tap {
        assert!((tap.distance_m - 5.0).abs() < 1.0e-9);
        assert!((tap.direct_delta_distance_m - 1.0).abs() < 1.0e-9);
        assert_eq!(tap.wall_hits, vec![ShoeboxWallId::FloorZMin]);
        assert!(tap.elevation_deg < 0.0);
    }
}

#[test]
fn second_order_returns_twenty_four_taps_and_wall_counts() {
    let room = sample_room();
    let src = Vec3M::new(2.0, 5.5, 1.4);
    let lst = Vec3M::new(3.8, 2.2, 1.2);
    let report = match compute_early_reflections(&room, src, lst, ReflectionOrder::Second) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };
    assert_eq!(
        report.taps.len(),
        expected_tap_count(ReflectionOrder::Second)
    );
    let second_count = report
        .taps
        .iter()
        .filter(|t| t.order == ReflectionOrder::Second)
        .count();
    assert_eq!(second_count, second_order_only_tap_count());
    let first_hits: usize = report
        .taps
        .iter()
        .filter(|t| t.order == ReflectionOrder::First)
        .map(|t| t.wall_hits.len())
        .sum();
    let second_hits: usize = report
        .taps
        .iter()
        .filter(|t| t.order == ReflectionOrder::Second)
        .map(|t| t.wall_hits.len())
        .sum();
    assert_eq!(first_hits, 6);
    assert_eq!(second_hits, 36);
    let total_wall_counts: usize = report.wall_hit_counts.values().sum();
    assert_eq!(total_wall_counts, 42);
    for tap in &report.taps {
        if tap.order == ReflectionOrder::Second {
            assert!(!tap.polarity_inverted);
        }
    }
}

#[test]
fn axial_second_order_distance_is_exact() {
    let mut room = sample_room();
    room.dimensions_m = Vec3M::new(10.0, 10.0, 4.0);
    let src = Vec3M::new(2.0, 5.0, 2.0);
    let lst = Vec3M::new(4.0, 5.0, 2.0);
    let report = match compute_early_reflections(&room, src, lst, ReflectionOrder::Second) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };
    let pos_double = report.taps.iter().find(|t| {
        t.key
            == ImageSourceLatticeKey {
                ix: 2,
                iy: 0,
                iz: 0,
            }
    });
    assert!(pos_double.is_some());
    if let Some(tap) = pos_double {
        assert!((tap.distance_m - 18.0).abs() < 1.0e-9);
        assert_eq!(
            tap.wall_hits,
            vec![ShoeboxWallId::WestXMin, ShoeboxWallId::EastXMax]
        );
    }
    let neg_double = report.taps.iter().find(|t| {
        t.key
            == ImageSourceLatticeKey {
                ix: -2,
                iy: 0,
                iz: 0,
            }
    });
    assert!(neg_double.is_some());
    if let Some(tap) = neg_double {
        assert!((tap.distance_m - 22.0).abs() < 1.0e-9);
        assert_eq!(
            tap.wall_hits,
            vec![ShoeboxWallId::EastXMax, ShoeboxWallId::WestXMin]
        );
    }
}

#[test]
fn higher_wall_absorption_reduces_reflected_energy() {
    let mut live_room = sample_room();
    live_room.walls = WallAbsorptionProfile::live_chamber();
    let mut treated_room = sample_room();
    treated_room.walls = match WallAbsorptionProfile::uniform(0.75) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };
    let src = Vec3M::new(3.0, 6.0, 1.5);
    let lst = Vec3M::new(3.0, 2.0, 1.5);
    let live_report = match compute_early_reflections(&live_room, src, lst, ReflectionOrder::Second)
    {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };
    let treated_report =
        match compute_early_reflections(&treated_room, src, lst, ReflectionOrder::Second) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "{}", err.message_zh());
                return;
            }
        };
    assert!(treated_report.total_reflected_energy < live_report.total_reflected_energy);
    assert!(treated_report.direct_to_early_ratio_db > live_report.direct_to_early_ratio_db);
    assert!(treated_report.sabine_rt60_estimate_s < live_report.sabine_rt60_estimate_s);
}

#[test]
fn fingerprint_is_deterministic() {
    let room = sample_room();
    let src = Vec3M::new(2.5, 5.0, 1.6);
    let lst = Vec3M::new(3.2, 2.4, 1.2);
    let r1 = match compute_early_reflections(&room, src, lst, ReflectionOrder::Second) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };
    let r2 = match compute_early_reflections(&room, src, lst, ReflectionOrder::Second) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{}", err.message_zh());
            return;
        }
    };
    assert_eq!(r1.fingerprint_fnv1a64, r2.fingerprint_fnv1a64);
    assert_eq!(r1.taps, r2.taps);
}

#[test]
fn validation_rejects_invalid_inputs_with_zh_messages() {
    let mut bad_room = sample_room();
    bad_room.dimensions_m = Vec3M::new(0.2, 8.0, 3.0);
    let src = Vec3M::new(3.0, 6.0, 1.5);
    let lst = Vec3M::new(3.0, 2.0, 1.5);
    let err = compute_early_reflections(&bad_room, src, lst, ReflectionOrder::First);
    assert!(matches!(
        err,
        Err(ShoeboxEarlyReflectionError::InvalidRoomDimension { axis: "x", .. })
    ));
    if let Err(e) = err {
        assert!(!e.message_zh().is_empty());
    }

    let good_room = sample_room();
    let oob_err = compute_early_reflections(
        &good_room,
        Vec3M::new(0.01, 2.0, 1.5),
        lst,
        ReflectionOrder::First,
    );
    assert!(matches!(
        oob_err,
        Err(ShoeboxEarlyReflectionError::SourceOutOfBounds)
    ));

    let close_err = compute_early_reflections(
        &good_room,
        Vec3M::new(3.0, 2.0, 1.5),
        Vec3M::new(3.01, 2.0, 1.5),
        ReflectionOrder::First,
    );
    assert!(matches!(
        close_err,
        Err(ShoeboxEarlyReflectionError::SourceListenerTooClose { .. })
    ));

    let mut incomplete = BTreeMap::new();
    incomplete.insert(ShoeboxWallId::WestXMin, 0.2);
    assert!(matches!(
        WallAbsorptionProfile::from_map(incomplete),
        Err(ShoeboxEarlyReflectionError::MissingWallAbsorption { .. })
    ));
}

use super::*;

fn sample_config(max_order: u8, include_direct: bool) -> ImageSourceConfig {
    let wall_materials = WallAbsorptionMatrix::from_presets([
        WallMaterialPreset::WoodPanel,
        WallMaterialPreset::WoodPanel,
        WallMaterialPreset::HeavyCurtain,
        WallMaterialPreset::Drywall,
        WallMaterialPreset::Carpet,
        WallMaterialPreset::AcousticFoam,
    ]);
    ImageSourceConfig {
        room: RoomDimensions {
            length_x: 6.0,
            depth_y: 8.0,
            height_z: 3.2,
        },
        source: RoomVec3::new(2.0, 5.5, 1.5),
        listener: RoomVec3::new(3.0, 2.5, 1.2),
        max_order,
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.0,
        reference_distance_m: 1.0,
        include_direct,
        wall_materials,
    }
}

#[test]
fn enumerates_exact_allen_berkley_order_counts() {
    let matrix = enumerate_image_sources(&sample_config(3, false));
    assert!(matrix.is_ok());
    let matrix = match matrix {
        Ok(value) => value,
        Err(_) => return,
    };

    assert_eq!(matrix.order_counts.get(&1), Some(&6));
    assert_eq!(matrix.order_counts.get(&2), Some(&18));
    assert_eq!(matrix.order_counts.get(&3), Some(&38));
    assert_eq!(matrix.entries.len(), 62);
    assert!(!matrix.order_counts.contains_key(&0));

    let with_direct = enumerate_image_sources(&sample_config(3, true));
    assert!(with_direct.is_ok());
    let with_direct = match with_direct {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(with_direct.order_counts.get(&0), Some(&1));
    assert_eq!(with_direct.entries.len(), 63);
}

#[test]
fn first_order_reflections_match_six_wall_mirror_positions() {
    let cfg = sample_config(1, false);
    let matrix = match enumerate_image_sources(&cfg) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(matrix.entries.len(), 6);

    let expected = [
        RoomVec3::new(-2.0, 5.5, 1.5),
        RoomVec3::new(10.0, 5.5, 1.5),
        RoomVec3::new(2.0, -5.5, 1.5),
        RoomVec3::new(2.0, 10.5, 1.5),
        RoomVec3::new(2.0, 5.5, -1.5),
        RoomVec3::new(2.0, 5.5, 4.9),
    ];
    for target in expected {
        let found = matrix.entries.iter().any(|entry| {
            (entry.image_position.x - target.x).abs() < 1.0e-9
                && (entry.image_position.y - target.y).abs() < 1.0e-9
                && (entry.image_position.z - target.z).abs() < 1.0e-9
        });
        assert!(found);
    }

    for wall in RoomWall::all() {
        assert_eq!(matrix.wall_hit_totals.get(&wall), Some(&1));
    }
}

#[test]
fn entries_are_sorted_by_arrival_time_and_gain_matches_formula() {
    let cfg = sample_config(3, true);
    let matrix = match enumerate_image_sources(&cfg) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for pair in matrix.entries.windows(2) {
        assert!(pair[0].arrival_time_ms <= pair[1].arrival_time_ms);
    }
    let first = &matrix.entries[0];
    assert_eq!(first.order, 0);
    assert!((first.distance_m - matrix.direct_distance_m).abs() < 1.0e-9);
    assert!((first.arrival_time_ms - matrix.direct_delay_ms).abs() < 1.0e-9);
    let expected_samples = first.arrival_time_ms * 0.001 * cfg.sample_rate_hz;
    assert!((first.arrival_samples - expected_samples).abs() < 1.0e-9);
    assert_eq!(
        first.arrival_sample_index,
        expected_samples.round() as usize
    );
    assert!((first.inverse_distance_gain - (1.0 / first.distance_m)).abs() < 1.0e-9);
    for &factor in &first.band_reflection_factors {
        assert!((factor - 1.0).abs() < 1.0e-12);
    }
}

#[test]
fn incident_direction_covers_cardinal_axes_without_negative_zero() {
    let listener = RoomVec3::new(0.0, 0.0, 0.0);
    let (az_front, el_front) =
        compute_incident_direction_deg(listener, RoomVec3::new(0.0, 2.0, 0.0));
    assert!((az_front - 0.0).abs() < 1.0e-9 && !az_front.is_sign_negative());
    assert!((el_front - 0.0).abs() < 1.0e-9 && !el_front.is_sign_negative());

    let (az_right, el_right) =
        compute_incident_direction_deg(listener, RoomVec3::new(2.0, 0.0, 0.0));
    assert!((az_right - 90.0).abs() < 1.0e-9);
    assert!((el_right - 0.0).abs() < 1.0e-9);

    let (az_left, _) = compute_incident_direction_deg(listener, RoomVec3::new(-2.0, 0.0, 0.0));
    assert!((az_left + 90.0).abs() < 1.0e-9);

    let (az_back, _) = compute_incident_direction_deg(listener, RoomVec3::new(0.0, -2.0, 0.0));
    assert!((az_back - 180.0).abs() < 1.0e-9);

    let (_, el_up) = compute_incident_direction_deg(listener, RoomVec3::new(0.0, 0.0, 3.0));
    assert!((el_up - 90.0).abs() < 1.0e-9);

    let (_, el_down) = compute_incident_direction_deg(listener, RoomVec3::new(0.0, 0.0, -3.0));
    assert!((el_down + 90.0).abs() < 1.0e-9);
}

#[test]
fn higher_wall_absorption_reduces_reflection_energy() {
    let mut reflective = sample_config(2, false);
    reflective.wall_materials = WallAbsorptionMatrix::uniform(WallMaterialPreset::Concrete);
    let mut absorptive = sample_config(2, false);
    absorptive.wall_materials = WallAbsorptionMatrix::uniform(WallMaterialPreset::AcousticFoam);

    let ref_matrix = match enumerate_image_sources(&reflective) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let abs_matrix = match enumerate_image_sources(&absorptive) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for band in FrequencyBand::all() {
        let idx = band.index();
        assert!(abs_matrix.energy_decay_by_band[idx] < ref_matrix.energy_decay_by_band[idx]);
    }
}

#[test]
fn sabine_rt60_matches_positive_decay_expectation() {
    let cfg = sample_config(1, false);
    let rt60_concrete = cfg.room.sabine_rt60_seconds(
        &WallAbsorptionMatrix::uniform(WallMaterialPreset::Concrete),
        FrequencyBand::Hz1000,
    );
    let rt60_foam = cfg.room.sabine_rt60_seconds(
        &WallAbsorptionMatrix::uniform(WallMaterialPreset::AcousticFoam),
        FrequencyBand::Hz1000,
    );
    assert!(rt60_concrete.is_ok() && rt60_foam.is_ok());
    if let (Ok(c_val), Ok(f_val)) = (rt60_concrete, rt60_foam) {
        assert!(c_val > f_val);
        assert!(f_val > 0.0);
    }

    let zero_matrix = WallAbsorptionMatrix {
        walls: [BandAbsorption {
            coefficients: [0.0; 7],
        }; 6],
    };
    let err = cfg
        .room
        .sabine_rt60_seconds(&zero_matrix, FrequencyBand::Hz500);
    assert_eq!(err, Err(EarlyReflectionSpecError::ZeroAcousticAbsorption));
}

#[test]
fn validation_rejects_invalid_inputs_with_zh_messages() {
    let mut cfg = sample_config(0, false);
    assert_eq!(
        enumerate_image_sources(&cfg),
        Err(EarlyReflectionSpecError::InvalidReflectionOrder)
    );
    cfg.max_order = 4;
    assert_eq!(
        enumerate_image_sources(&cfg),
        Err(EarlyReflectionSpecError::InvalidReflectionOrder)
    );

    let mut cfg = sample_config(2, false);
    cfg.room.length_x = -1.0;
    assert_eq!(
        enumerate_image_sources(&cfg),
        Err(EarlyReflectionSpecError::InvalidRoomDimensions)
    );

    let mut cfg = sample_config(2, false);
    cfg.source.x = 0.0;
    assert_eq!(
        enumerate_image_sources(&cfg),
        Err(EarlyReflectionSpecError::SourceOutOfRoom)
    );

    let mut cfg = sample_config(2, false);
    cfg.listener.z = cfg.room.height_z;
    assert_eq!(
        enumerate_image_sources(&cfg),
        Err(EarlyReflectionSpecError::ListenerOutOfRoom)
    );

    let mut cfg = sample_config(2, false);
    cfg.sample_rate_hz = f64::NAN;
    assert_eq!(
        enumerate_image_sources(&cfg),
        Err(EarlyReflectionSpecError::InvalidSampleRate)
    );

    let mut cfg = sample_config(2, false);
    cfg.speed_of_sound_mps = 0.0;
    assert_eq!(
        enumerate_image_sources(&cfg),
        Err(EarlyReflectionSpecError::InvalidSpeedOfSound)
    );

    let mut cfg = sample_config(2, false);
    cfg.reference_distance_m = -0.5;
    assert_eq!(
        enumerate_image_sources(&cfg),
        Err(EarlyReflectionSpecError::InvalidReferenceDistance)
    );

    assert_eq!(
        BandAbsorption::new([1.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.2]),
        Err(EarlyReflectionSpecError::InvalidAbsorptionCoefficient)
    );

    let err_msg = EarlyReflectionSpecError::InvalidReflectionOrder.message_zh();
    assert!(err_msg.contains("反射阶数"));
}

#[test]
fn digest_is_deterministic_across_runs() {
    let cfg = sample_config(3, true);
    let m1 = enumerate_image_sources(&cfg);
    let m2 = enumerate_image_sources(&cfg);
    assert!(m1.is_ok() && m2.is_ok());
    if let (Ok(first), Ok(second)) = (m1, m2) {
        assert_eq!(fnv1a_digest_matrix(&first), fnv1a_digest_matrix(&second));
    }
}

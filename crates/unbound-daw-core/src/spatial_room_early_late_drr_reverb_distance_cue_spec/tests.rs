use super::*;

#[test]
fn test_schema_version_and_chinese_messages() {
    assert_eq!(spec_schema_version(), "spatial_room_drr_distance_cue_v1");
    let errors = [
        DrrDistanceCueError::NonFiniteValue { field: "x" },
        DrrDistanceCueError::OutOfRange { field: "x" },
        DrrDistanceCueError::InvalidDistanceBounds,
        DrrDistanceCueError::InvalidRoomGeometry,
        DrrDistanceCueError::InvalidDrrClampBounds,
        DrrDistanceCueError::EmptyCurveTable,
        DrrDistanceCueError::MonotonicityViolation { distance_mm: 1000 },
        DrrDistanceCueError::InvalidPresetName,
        DrrDistanceCueError::EnergyNormalizationFailed,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn test_rejects_non_finite_and_invalid_ranges() {
    let mut bad_air = AirCondition::studio_standard();
    bad_air.temperature_celsius = f64::NAN;
    assert_eq!(
        bad_air.validate(),
        Err(DrrDistanceCueError::NonFiniteValue {
            field: "temperature_celsius"
        })
    );

    bad_air.temperature_celsius = 120.0;
    assert_eq!(
        bad_air.validate(),
        Err(DrrDistanceCueError::OutOfRange {
            field: "temperature_celsius"
        })
    );

    let (mut bad_room, _, _, _) = DistanceCuePreset::ControlRoomNearfield.build_spec();
    bad_room.source_listener_min_m = 6.0;
    bad_room.source_listener_max_m = 2.0;
    assert_eq!(
        bad_room.validate(),
        Err(DrrDistanceCueError::InvalidDistanceBounds)
    );

    let mut bad_cfg = DrrCurveConfig::default_physical();
    bad_cfg.drr_clamp_min_db = 0.0;
    bad_cfg.drr_clamp_max_db = 0.0;
    assert_eq!(
        bad_cfg.validate(),
        Err(DrrDistanceCueError::InvalidDrrClampBounds)
    );
}

#[test]
fn test_critical_distance_and_directivity_scaling() -> Result<(), DrrDistanceCueError> {
    let (room, _, _, _) = DistanceCuePreset::ScoringStageLarge.build_spec();
    let dc_omni = room.critical_distance_m(SourceDirectivity::Omnidirectional)?;
    let dc_cardioid = room.critical_distance_m(SourceDirectivity::Cardioid)?;
    let dc_hyper = room.critical_distance_m(SourceDirectivity::Hypercardioid)?;

    assert!(dc_cardioid > dc_omni);
    assert!(dc_hyper > dc_cardioid);
    assert!((dc_hyper / dc_omni - 2.0).abs() < 1e-6);

    let di_hyper = SourceDirectivity::Hypercardioid.directivity_index_db()?;
    assert!((di_hyper - 6.020_599_9).abs() < 1e-4);
    Ok(())
}

#[test]
fn test_iso9613_air_absorption_monotonic_and_humidity() -> Result<(), DrrDistanceCueError> {
    let std_air = AirCondition::studio_standard();
    let profile = compute_air_absorption_profile(&std_air)?;
    assert_eq!(profile.len(), 9);

    let mut prev = 0.0;
    for band in FrequencyBand::all_bands() {
        let alpha = match profile.get(&band) {
            Some(v) => *v,
            None => return Err(DrrDistanceCueError::EmptyCurveTable),
        };
        assert!(alpha >= prev);
        prev = alpha;
    }

    let dry_air = AirCondition::dry_hall();
    let humid_air = AirCondition::humid_stage();
    let dry_16k = compute_air_attenuation_db(&dry_air, 16_000.0, 20.0)?;
    let humid_16k = compute_air_attenuation_db(&humid_air, 16_000.0, 20.0)?;
    assert!(dry_16k > humid_16k);
    assert!(dry_16k > 1.0);
    Ok(())
}

#[test]
fn test_drr_at_critical_distance_and_inverse_distance_law() -> Result<(), DrrDistanceCueError> {
    let (room, air, _, _) = DistanceCuePreset::ScoringStageLarge.build_spec();
    let config = DrrCurveConfig::default_physical();
    let dc = room.critical_distance_m(SourceDirectivity::Omnidirectional)?;

    let eval_dc =
        evaluate_distance_cue(&room, &air, SourceDirectivity::Omnidirectional, &config, dc)?;
    assert!(eval_dc.drr_raw_db.abs() < 1e-6);
    assert!(eval_dc.drr_shaped_db.abs() < 1e-6);

    let eval_2dc = evaluate_distance_cue(
        &room,
        &air,
        SourceDirectivity::Omnidirectional,
        &config,
        dc * 2.0,
    )?;
    let drop_db = eval_dc.drr_raw_db - eval_2dc.drr_raw_db;
    assert!((drop_db - 6.020_599_9).abs() < 1e-4);
    Ok(())
}

#[test]
fn test_energy_conservation_across_zones_and_laws() -> Result<(), DrrDistanceCueError> {
    let (room, air, dir, _) = DistanceCuePreset::ConcertHallSymphonic.build_spec();
    let laws = [
        DrrCurveLaw::PhysicalSabine,
        DrrCurveLaw::NearFieldSoftened,
        DrrCurveLaw::CinemaControlled,
        DrrCurveLaw::HyperExternalized,
    ];
    let distances = [0.4, 1.0, 3.0, 8.0, 18.0, 40.0];

    for law in laws {
        let mut config = DrrCurveConfig::default_physical();
        config.law = law;
        for d in distances {
            let eval = evaluate_distance_cue(&room, &air, dir, &config, d)?;
            let total_e = eval.direct_gain * eval.direct_gain
                + eval.early_gain * eval.early_gain
                + eval.late_gain * eval.late_gain;
            assert!((total_e - 1.0).abs() < 1e-9);
            assert!(eval.recommended_lpf_hz >= 2_400.0);
            assert!(eval.recommended_lpf_hz <= 20_000.0);
            assert!(eval.binaural_externalization_index >= 0.0);
            assert!(eval.binaural_externalization_index <= 1.0);
        }
    }
    Ok(())
}

#[test]
fn test_zone_classification_boundaries() {
    assert_eq!(
        DistancePerceptionZone::from_ratio(0.10),
        DistancePerceptionZone::Intimate
    );
    assert_eq!(
        DistancePerceptionZone::from_ratio(0.50),
        DistancePerceptionZone::Near
    );
    assert_eq!(
        DistancePerceptionZone::from_ratio(1.00),
        DistancePerceptionZone::Mid
    );
    assert_eq!(
        DistancePerceptionZone::from_ratio(2.50),
        DistancePerceptionZone::Far
    );
    assert_eq!(
        DistancePerceptionZone::from_ratio(5.00),
        DistancePerceptionZone::DiffuseHorizon
    );
    assert_eq!(
        DistancePerceptionZone::Near.recommended_binaural_mode(),
        BinauralCueMode::Near
    );
    assert_eq!(
        DistancePerceptionZone::Far.recommended_binaural_mode(),
        BinauralCueMode::Far
    );
}

#[test]
fn test_coupled_hf_drr_attenuates_faster_with_distance() -> Result<(), DrrDistanceCueError> {
    let (room, air, dir, config) = DistanceCuePreset::ConcertHallSymphonic.build_spec();
    let near = evaluate_distance_cue(&room, &air, dir, &config, 2.0)?;
    let far = evaluate_distance_cue(&room, &air, dir, &config, 36.0)?;

    let near_125 = match near.coupled_drr_by_band_db.get(&FrequencyBand::Hz125) {
        Some(v) => *v,
        None => return Err(DrrDistanceCueError::EmptyCurveTable),
    };
    let far_125 = match far.coupled_drr_by_band_db.get(&FrequencyBand::Hz125) {
        Some(v) => *v,
        None => return Err(DrrDistanceCueError::EmptyCurveTable),
    };
    let near_16k = match near.coupled_drr_by_band_db.get(&FrequencyBand::Hz16000) {
        Some(v) => *v,
        None => return Err(DrrDistanceCueError::EmptyCurveTable),
    };
    let far_16k = match far.coupled_drr_by_band_db.get(&FrequencyBand::Hz16000) {
        Some(v) => *v,
        None => return Err(DrrDistanceCueError::EmptyCurveTable),
    };

    assert!((near_16k - far_16k) > (near_125 - far_125));
    assert!(far.recommended_lpf_hz < near.recommended_lpf_hz);
    assert!(far.hf_tilt_db_per_octave < near.hf_tilt_db_per_octave);
    Ok(())
}

#[test]
fn test_table_monotonicity_fingerprint_and_interpolation() -> Result<(), DrrDistanceCueError> {
    let (room, air, dir, config) = DistanceCuePreset::ControlRoomNearfield.build_spec();
    let distances = [0.5, 1.0, 2.0, 3.5, 5.0];

    let t1 = DrrDistanceCueTable::build(room, air, dir, config, &distances)?;
    let t2 = DrrDistanceCueTable::build(room, air, dir, config, &distances)?;
    t1.validate_monotonicity()?;
    assert_eq!(t1.fnv1a_64_fingerprint(), t2.fnv1a_64_fingerprint());

    let interp = t1.interpolate_drr_db(1.5)?;
    let d1 = match t1.lookup_nearest(1.0) {
        Some(e) => e.drr_shaped_db,
        None => return Err(DrrDistanceCueError::EmptyCurveTable),
    };
    let d2 = match t1.lookup_nearest(2.0) {
        Some(e) => e.drr_shaped_db,
        None => return Err(DrrDistanceCueError::EmptyCurveTable),
    };
    assert!(interp <= d1 && interp >= d2);
    assert!(!t1.covered_zones().is_empty());
    Ok(())
}

#[test]
fn test_all_presets_and_canonical_snapshot() -> Result<(), DrrDistanceCueError> {
    let distances = [1.0, 2.0, 4.0, 8.0, 16.0];
    let mut snapshots = BTreeSet::new();

    for preset in DistanceCuePreset::all_presets() {
        let snap = CouplingSpecSnapshot::from_preset(preset, &distances)?;
        let summary = snap.to_canonical_summary();
        assert!(summary.contains("规范版本=spatial_room_drr_distance_cue_v1"));
        assert!(summary.contains(preset.label_zh()));
        assert!(snapshots.insert(snap.fingerprint_fnv1a));
    }
    assert_eq!(snapshots.len(), 5);
    assert_eq!(
        DistanceCuePreset::from_slug("concert_hall_symphonic")?,
        DistanceCuePreset::ConcertHallSymphonic
    );
    assert_eq!(
        DistanceCuePreset::from_slug("missing_preset"),
        Err(DrrDistanceCueError::InvalidPresetName)
    );
    Ok(())
}

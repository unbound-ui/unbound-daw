use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::LOG10_E;
use std::fs;
use std::path::Path;

use super::{
    COALSEAM_MICROSEISMIC_EXTRA_KEY, COALSEAM_MODEL_SCHEMA_VERSION, CoalStrataZone,
    CoalseamModelError, CoalseamRockburstMicroseismicModel, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME,
    GeophoneChannelSpec, MAX_MICROSEISMIC_EVENTS, MAX_WORKFACE_GEOPHONES, MicroseismicEventRecord,
    RockburstHazardGrade, RockburstPrecursorAssessment, StrataVelocityParams,
    assess_rockburst_hazard, estimate_gutenberg_richter_b_value, estimate_hypocentral_distance_m,
    fnv1a_64, load_from_extra_fields, save_to_extra_fields, seal_microseismic_model,
    verify_microseismic_model,
};

fn standard_velocity() -> StrataVelocityParams {
    StrataVelocityParams {
        p_wave_speed_m_s: 4200.0,
        s_wave_speed_m_s: 2400.0,
        quality_factor_q: 85.0,
    }
}

fn sample_model() -> CoalseamRockburstMicroseismicModel {
    let mut geophones = BTreeMap::new();
    geophones.insert(
        1,
        GeophoneChannelSpec {
            channel_id: 1,
            label_zh: String::from("回风巷一号检波器"),
            zone: CoalStrataZone::MainRoofKeyStratum,
            east_m: 120.5,
            north_m: 45.0,
            depth_m: 680.0,
            sample_rate_hz: 1000,
            enabled: true,
        },
    );
    geophones.insert(
        2,
        GeophoneChannelSpec {
            channel_id: 2,
            label_zh: String::from("运输巷二号检波器"),
            zone: CoalStrataZone::CoalSeamFront,
            east_m: 240.0,
            north_m: -32.5,
            depth_m: 695.0,
            sample_rate_hz: 1000,
            enabled: true,
        },
    );
    let mut active_channel_ids = BTreeSet::new();
    active_channel_ids.insert(1);
    active_channel_ids.insert(2);
    let events = vec![MicroseismicEventRecord {
        event_id: 1001,
        timestamp_ms: 1_735_600_001_000,
        east_m: 185.0,
        north_m: 12.0,
        depth_m: 672.0,
        energy_joules: 2.4e4,
        local_magnitude_ml: 0.95,
        p_s_diff_s: 0.042,
        energy_index_ei: 1.35,
        zone: CoalStrataZone::MainRoofKeyStratum,
    }];
    CoalseamRockburstMicroseismicModel {
        schema_version: COALSEAM_MODEL_SCHEMA_VERSION,
        mine_name_zh: String::from("示范高应力矿井"),
        workface_code: String::from("WF-2301"),
        velocity: standard_velocity(),
        geophones,
        active_channel_ids,
        events,
        checksum_fnv1a64: 0,
    }
}

#[test]
fn hypocentral_distance_accuracy() {
    let velocity = standard_velocity();
    let zero_dist = estimate_hypocentral_distance_m(&velocity, 0.0);
    assert!(matches!(zero_dist, Ok(val) if val.abs() <= 1.0e-6));

    let dt = 0.05_f64;
    let expected = (4200.0 * 2400.0) / (4200.0 - 2400.0) * dt;
    let actual = estimate_hypocentral_distance_m(&velocity, dt);
    assert!(matches!(actual, Ok(val) if (val - expected).abs() <= 1.0e-6));
    assert_eq!(expected, 280.0);

    let dt_small = 0.0125_f64;
    let expected_small = 70.0_f64;
    let actual_small = estimate_hypocentral_distance_m(&velocity, dt_small);
    assert!(matches!(actual_small, Ok(val) if (val - expected_small).abs() <= 1.0e-6));
}

#[test]
fn gutenberg_richter_b_value_stability() {
    let mags = [0.2, 0.5, 0.8, 1.0, 1.2, 1.5, 2.0, 2.2];
    let mc = 0.5;
    let res = estimate_gutenberg_richter_b_value(&mags, mc);
    let expected_mean = (0.5 + 0.8 + 1.0 + 1.2 + 1.5 + 2.0 + 2.2) / 7.0;
    let expected_b = LOG10_E / (expected_mean - mc);
    assert!(matches!(res, Ok(val) if (val - expected_b).abs() <= 1.0e-9));

    let reversed = [2.2, 2.0, 1.5, 1.2, 1.0, 0.8, 0.5, 0.2];
    let res_rev = estimate_gutenberg_richter_b_value(&reversed, mc);
    assert!(matches!(res_rev, Ok(val) if (val - expected_b).abs() <= 1.0e-9));

    let shifted: Vec<f64> = mags.iter().map(|m| m + 1.0).collect();
    let res_shifted = estimate_gutenberg_richter_b_value(&shifted, mc + 1.0);
    assert!(matches!(res_shifted, Ok(val) if (val - expected_b).abs() <= 1.0e-9));
}

#[test]
fn four_hazard_grade_boundaries() {
    assert_eq!(
        assess_rockburst_hazard(1.30, 5.0e3, 0.9, 1.5),
        Ok(RockburstHazardGrade::NoneHazard)
    );
    assert_eq!(
        assess_rockburst_hazard(1.05, 5.0e3, 0.9, 1.5),
        Ok(RockburstHazardGrade::WeakHazard)
    );
    assert_eq!(
        assess_rockburst_hazard(1.30, 1.0e4, 0.9, 1.5),
        Ok(RockburstHazardGrade::WeakHazard)
    );
    assert_eq!(
        assess_rockburst_hazard(1.30, 5.0e3, 1.2, 1.5),
        Ok(RockburstHazardGrade::WeakHazard)
    );
    assert_eq!(
        assess_rockburst_hazard(1.30, 5.0e3, 0.9, 3.0),
        Ok(RockburstHazardGrade::WeakHazard)
    );
    assert_eq!(
        assess_rockburst_hazard(0.85, 5.0e3, 0.9, 1.5),
        Ok(RockburstHazardGrade::ModerateHazard)
    );
    assert_eq!(
        assess_rockburst_hazard(1.30, 1.0e5, 0.9, 1.5),
        Ok(RockburstHazardGrade::ModerateHazard)
    );
    assert_eq!(
        assess_rockburst_hazard(1.30, 5.0e3, 1.8, 1.5),
        Ok(RockburstHazardGrade::ModerateHazard)
    );
    assert_eq!(
        assess_rockburst_hazard(1.30, 5.0e3, 0.9, 8.0),
        Ok(RockburstHazardGrade::ModerateHazard)
    );
    assert_eq!(
        assess_rockburst_hazard(1.30, 1.0e6, 0.9, 1.5),
        Ok(RockburstHazardGrade::StrongHazard)
    );
    assert_eq!(
        assess_rockburst_hazard(0.65, 1.0e5, 0.9, 1.5),
        Ok(RockburstHazardGrade::StrongHazard)
    );
    assert_eq!(
        assess_rockburst_hazard(1.30, 5.0e3, 2.5, 15.0),
        Ok(RockburstHazardGrade::StrongHazard)
    );

    let assessment = RockburstPrecursorAssessment {
        b_value: 0.65,
        total_energy_joules: 1.0e5,
        mean_energy_index: 2.1,
        event_rate_per_hour: 12.0,
        hazard_grade: RockburstHazardGrade::StrongHazard,
    };
    assert_eq!(assessment.hazard_grade.label_zh(), "强冲击危险");
}

#[test]
fn invalid_params_rejection() {
    let inverted_vel = StrataVelocityParams {
        p_wave_speed_m_s: 2400.0,
        s_wave_speed_m_s: 4200.0,
        quality_factor_q: 80.0,
    };
    assert_eq!(
        estimate_hypocentral_distance_m(&inverted_vel, 0.1),
        Err(CoalseamModelError::InvalidVelocityParams)
    );

    let nan_vel = StrataVelocityParams {
        p_wave_speed_m_s: f64::NAN,
        s_wave_speed_m_s: 2400.0,
        quality_factor_q: 80.0,
    };
    assert_eq!(
        estimate_hypocentral_distance_m(&nan_vel, 0.1),
        Err(CoalseamModelError::InvalidVelocityParams)
    );

    assert_eq!(
        estimate_hypocentral_distance_m(&standard_velocity(), -0.01),
        Err(CoalseamModelError::InvalidObservationMetric)
    );
    assert_eq!(
        estimate_gutenberg_richter_b_value(&[], 0.5),
        Err(CoalseamModelError::InvalidObservationMetric)
    );
    assert_eq!(
        estimate_gutenberg_richter_b_value(&[0.5, 0.5, 0.5], 0.5),
        Err(CoalseamModelError::InvalidObservationMetric)
    );
    assert_eq!(
        estimate_gutenberg_richter_b_value(&[0.8, f64::INFINITY], 0.5),
        Err(CoalseamModelError::InvalidObservationMetric)
    );
    assert_eq!(
        assess_rockburst_hazard(0.0, 1.0e4, 1.0, 1.0),
        Err(CoalseamModelError::InvalidObservationMetric)
    );
    assert_eq!(
        assess_rockburst_hazard(1.0, -1.0, 1.0, 1.0),
        Err(CoalseamModelError::InvalidObservationMetric)
    );

    let mut empty_code = sample_model();
    empty_code.workface_code = String::from("   ");
    assert_eq!(
        seal_microseismic_model(&mut empty_code),
        Err(CoalseamModelError::EmptyWorkfaceCode)
    );

    let mut too_many_geophones = sample_model();
    for idx in 1..=((MAX_WORKFACE_GEOPHONES + 1) as u16) {
        too_many_geophones.geophones.insert(
            idx,
            GeophoneChannelSpec {
                channel_id: idx,
                label_zh: String::from("测点"),
                zone: CoalStrataZone::ImmediateRoof,
                east_m: 0.0,
                north_m: 0.0,
                depth_m: 500.0,
                sample_rate_hz: 1000,
                enabled: true,
            },
        );
    }
    assert_eq!(
        seal_microseismic_model(&mut too_many_geophones),
        Err(CoalseamModelError::GeophoneCapacityExceeded)
    );

    let mut too_many_events = sample_model();
    too_many_events.events.clear();
    for idx in 0..=MAX_MICROSEISMIC_EVENTS {
        too_many_events.events.push(MicroseismicEventRecord {
            event_id: idx as u64,
            timestamp_ms: 1_735_600_000_000 + idx as u64,
            east_m: 10.0,
            north_m: 20.0,
            depth_m: 600.0,
            energy_joules: 1000.0,
            local_magnitude_ml: 0.5,
            p_s_diff_s: 0.02,
            energy_index_ei: 1.0,
            zone: CoalStrataZone::GobGoafEdge,
        });
    }
    assert_eq!(
        seal_microseismic_model(&mut too_many_events),
        Err(CoalseamModelError::EventCapacityExceeded)
    );

    let errors = [
        CoalseamModelError::EmptyWorkfaceCode,
        CoalseamModelError::InvalidVelocityParams,
        CoalseamModelError::GeophoneCapacityExceeded,
        CoalseamModelError::EventCapacityExceeded,
        CoalseamModelError::InvalidObservationMetric,
        CoalseamModelError::ChecksumMismatch,
        CoalseamModelError::CodecFailed,
    ];
    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn fnv1a64_extra_fields_roundtrip_and_tamper() {
    assert_eq!(fnv1a_64(b""), FNV1A_64_OFFSET_BASIS);
    let expected_a = (FNV1A_64_OFFSET_BASIS ^ u64::from(b'a')).wrapping_mul(FNV1A_64_PRIME);
    assert_eq!(fnv1a_64(b"a"), expected_a);
    assert_eq!(
        COALSEAM_MICROSEISMIC_EXTRA_KEY,
        "coalseam_rockburst_microseismic_model_v1"
    );
    assert_eq!(COALSEAM_MODEL_SCHEMA_VERSION, 1);

    let mut model = sample_model();
    let sealed = seal_microseismic_model(&mut model);
    assert!(sealed.is_ok());
    assert_eq!(verify_microseismic_model(&model), Ok(()));

    let mut extra_fields = BTreeMap::new();
    assert_eq!(load_from_extra_fields(&extra_fields), Ok(None));
    assert_eq!(save_to_extra_fields(&mut extra_fields, &model), sealed);
    assert_eq!(
        load_from_extra_fields(&extra_fields),
        Ok(Some(model.clone()))
    );

    if let Some(json) = extra_fields.get_mut(COALSEAM_MICROSEISMIC_EXTRA_KEY) {
        *json = json.replacen("WF-2301", "WF-2302", 1);
    }
    assert_eq!(
        load_from_extra_fields(&extra_fields),
        Err(CoalseamModelError::ChecksumMismatch)
    );

    let mut flipped = model.clone();
    flipped.checksum_fnv1a64 ^= 1;
    assert_eq!(
        verify_microseismic_model(&flipped),
        Err(CoalseamModelError::ChecksumMismatch)
    );
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("coalseam_rockburst_microseismic_model");
    let raw_forbidden_substrings = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "wrap"].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
    ];
    let forbidden_words = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["ex", "pect"].concat(),
        ["g", "en"].concat(),
    ];

    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let mut checked_files = 0usize;
    if let Ok(iter) = entries {
        for item in iter.flatten() {
            let path = item.path();
            if path.extension().and_then(|s| s.to_str()) != Some("rs") {
                continue;
            }
            let content = fs::read_to_string(&path);
            assert!(content.is_ok());
            if let Ok(text) = content {
                for token in &raw_forbidden_substrings {
                    assert!(
                        !text.contains(token.as_str()),
                        "文件 {:?} 命中禁用标记",
                        path.file_name()
                    );
                }
                for word in text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
                    for forbidden in &forbidden_words {
                        assert_ne!(
                            word,
                            forbidden.as_str(),
                            "文件 {:?} 命中禁用标识",
                            path.file_name()
                        );
                    }
                }
                checked_files += 1;
            }
        }
    }
    assert_eq!(checked_files, 5);
}

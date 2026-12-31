use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::bess_thermal_vent_ae_model::{
    BessAeObservationFrame, BessModelError, CellChemistryKind, EXTRA_FIELDS_KEY,
    FNV1A_64_OFFSET_BASIS, MAX_BESS_RACKS, ThermalRunawayStage, active_rack_ids,
    decode_extra_fields, encode_extra_fields, evaluate_bess_thermal_stage, fnv1a_64,
    load_from_extra_fields, save_to_extra_fields,
};

fn base_frame() -> BessAeObservationFrame {
    BessAeObservationFrame {
        timestamp_ms: 1_700_000_000_000,
        rack_id: 3,
        module_id: 1,
        cell_temp_c: 28.0,
        temp_rise_rate_c_per_min: 0.1,
        ae_rms_norm: 0.05,
        boiling_hf_band_ratio: 0.08,
        venting_crest_factor: 1.8,
        kurtosis: 2.5,
        valve_pop_burst_count: 0,
    }
}

fn contains_gen_identifier(source: &str) -> bool {
    let target = ["g", "e", "n"].concat();
    source
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .any(|token| token == target)
}

#[test]
fn fnv1a_64_matches_standard_vectors() {
    assert_eq!(fnv1a_64(b""), FNV1A_64_OFFSET_BASIS);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c_u64);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8_u64);
}

#[test]
fn thermal_runaway_five_stage_sequence_classified_accurately() {
    let nominal = base_frame();
    let swelling = BessAeObservationFrame {
        ae_rms_norm: 0.35,
        temp_rise_rate_c_per_min: 1.1,
        kurtosis: 4.3,
        ..base_frame()
    };
    let boiling = BessAeObservationFrame {
        cell_temp_c: 68.0,
        temp_rise_rate_c_per_min: 2.5,
        ae_rms_norm: 0.55,
        boiling_hf_band_ratio: 0.62,
        kurtosis: 5.0,
        ..base_frame()
    };
    let venting = BessAeObservationFrame {
        cell_temp_c: 82.0,
        temp_rise_rate_c_per_min: 4.2,
        ae_rms_norm: 0.78,
        boiling_hf_band_ratio: 0.74,
        venting_crest_factor: 8.5,
        kurtosis: 9.2,
        valve_pop_burst_count: 2,
        ..base_frame()
    };
    let propagating = BessAeObservationFrame {
        cell_temp_c: 125.0,
        temp_rise_rate_c_per_min: 15.0,
        ae_rms_norm: 0.96,
        boiling_hf_band_ratio: 0.91,
        venting_crest_factor: 14.0,
        kurtosis: 13.5,
        valve_pop_burst_count: 6,
        ..base_frame()
    };

    let cases = [
        (nominal, ThermalRunawayStage::NominalIdle, false),
        (
            swelling,
            ThermalRunawayStage::SwellingStrainPrecursor,
            false,
        ),
        (
            boiling,
            ThermalRunawayStage::ElectrolyteBoilingWarning,
            false,
        ),
        (venting, ThermalRunawayStage::SafetyValveVentingAlarm, true),
        (
            propagating,
            ThermalRunawayStage::PropagatingRunawayCritical,
            true,
        ),
    ];

    let mut prev_risk = -1.0_f32;
    for (frame, target_stage, target_vent) in cases {
        let result =
            evaluate_bess_thermal_stage(CellChemistryKind::LfpPrismatic, &[frame], 0.45, 6.0);
        assert!(result.is_ok());
        if let Ok(assessment) = result {
            assert_eq!(assessment.stage, target_stage);
            assert_eq!(assessment.valve_vent_detected, target_vent);
            assert_eq!(assessment.highest_risk_rack_id, 3);
            assert!(assessment.risk_score_pct >= prev_risk);
            prev_risk = assessment.risk_score_pct;
        }
    }
}

#[test]
fn extra_fields_roundtrip_and_tamper_detection() {
    let frame = BessAeObservationFrame {
        rack_id: 7,
        cell_temp_c: 76.0,
        boiling_hf_band_ratio: 0.68,
        venting_crest_factor: 7.4,
        kurtosis: 7.8,
        valve_pop_burst_count: 1,
        ..base_frame()
    };
    let assessment_res =
        evaluate_bess_thermal_stage(CellChemistryKind::NcmPouch, &[frame], 0.45, 6.0);
    assert!(assessment_res.is_ok());
    let Ok(assessment) = assessment_res else {
        return;
    };

    let encoded_res = encode_extra_fields(&assessment);
    assert!(encoded_res.is_ok());
    let Ok(encoded) = encoded_res else {
        return;
    };
    let decoded_res = decode_extra_fields(&encoded);
    assert_eq!(decoded_res, Ok(assessment.clone()));

    let mut tampered = encoded.clone();
    let mid = tampered.len() / 2;
    tampered[mid] ^= 0x01;
    assert_eq!(
        decode_extra_fields(&tampered),
        Err(BessModelError::ChecksumMismatch)
    );

    let mut extra_fields = BTreeMap::<String, Value>::new();
    assert_eq!(load_from_extra_fields(&extra_fields), Ok(None));
    assert_eq!(save_to_extra_fields(&mut extra_fields, &assessment), Ok(()));
    assert!(extra_fields.contains_key(EXTRA_FIELDS_KEY));
    assert_eq!(load_from_extra_fields(&extra_fields), Ok(Some(assessment)));

    if let Some(Value::String(hex)) = extra_fields.get_mut(EXTRA_FIELDS_KEY) {
        let mut bytes = hex.as_bytes().to_vec();
        if let Some(slot) = bytes.first_mut() {
            *slot = if *slot == b'0' { b'1' } else { b'0' };
        }
        if let Ok(corrupted) = String::from_utf8(bytes) {
            *hex = corrupted;
        }
    }
    assert_eq!(
        load_from_extra_fields(&extra_fields),
        Err(BessModelError::ChecksumMismatch)
    );
}

#[test]
fn invalid_inputs_return_explicit_errors() {
    assert_eq!(
        evaluate_bess_thermal_stage(CellChemistryKind::LfpPrismatic, &[], 0.45, 6.0),
        Err(BessModelError::EmptyObservationFrames)
    );

    let nan_frame = BessAeObservationFrame {
        cell_temp_c: f32::NAN,
        ..base_frame()
    };
    assert_eq!(
        evaluate_bess_thermal_stage(CellChemistryKind::LfpPrismatic, &[nan_frame], 0.45, 6.0),
        Err(BessModelError::NonFiniteMetric)
    );

    let inf_frame = BessAeObservationFrame {
        venting_crest_factor: f32::INFINITY,
        ..base_frame()
    };
    assert_eq!(
        evaluate_bess_thermal_stage(CellChemistryKind::LfpPrismatic, &[inf_frame], 0.45, 6.0),
        Err(BessModelError::NonFiniteMetric)
    );

    let out_of_range = BessAeObservationFrame {
        boiling_hf_band_ratio: 1.5,
        ..base_frame()
    };
    assert_eq!(
        evaluate_bess_thermal_stage(CellChemistryKind::LfpPrismatic, &[out_of_range], 0.45, 6.0),
        Err(BessModelError::OutOfRangeMetric)
    );

    let rack_overflow = BessAeObservationFrame {
        rack_id: MAX_BESS_RACKS as u16,
        ..base_frame()
    };
    assert_eq!(
        evaluate_bess_thermal_stage(CellChemistryKind::LfpPrismatic, &[rack_overflow], 0.45, 6.0),
        Err(BessModelError::RackCapacityExceeded)
    );
}

#[test]
fn active_rack_ids_collects_sorted_unique_ids() {
    let f1 = BessAeObservationFrame {
        rack_id: 9,
        ..base_frame()
    };
    let f2 = BessAeObservationFrame {
        rack_id: 2,
        ..base_frame()
    };
    let f3 = BessAeObservationFrame {
        rack_id: 9,
        ..base_frame()
    };
    let ids = active_rack_ids(&[f1, f2, f3]);
    let collected: Vec<u16> = ids.into_iter().collect();
    assert_eq!(collected, vec![2, 9]);
}

#[test]
fn source_hygiene_guard() {
    let module_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("bess_thermal_vent_ae_model");
    let entries_res = fs::read_dir(&module_dir);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };

    let forbidden = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap"].concat(),
        ["ex", "pect"].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["unreach", "able!"].concat(),
    ];

    let mut file_count = 0_usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            continue;
        };
        for token in &forbidden {
            assert!(
                !content.contains(token),
                "forbidden token found in {:?}",
                path
            );
        }
        assert!(
            !contains_gen_identifier(&content),
            "forbidden reserved identifier found in {:?}",
            path
        );
    }
    assert_eq!(file_count, 5);
}

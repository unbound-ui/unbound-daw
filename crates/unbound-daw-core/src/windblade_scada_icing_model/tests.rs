use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    ErosionStage, IcingSeverity, ScadaIcingError, ScadaSample,
    WINDBLADE_SCADA_ICING_EXTRA_FIELD_KEY, WindbladeScadaLedger, evaluate_icing_entry,
    fnv1a_64_ledger,
};

fn make_sample(
    timestamp_epoch_s: u64,
    wind_speed_ms: f64,
    active_power_kw: f64,
    reference_power_kw: f64,
    ambient_temp_c: f64,
) -> ScadaSample {
    ScadaSample {
        timestamp_epoch_s,
        wind_speed_ms,
        rotor_rpm: 11.5,
        pitch_angle_deg: 2.0,
        active_power_kw,
        reference_power_kw,
        ambient_temp_c,
        relative_humidity_pct: 88.0,
    }
}

#[test]
fn icing_severity_boundaries_all_levels() {
    let clear_sample = make_sample(1, 8.0, 1900.0, 2000.0, 5.0);
    let clear_res = evaluate_icing_entry(1, &clear_sample, 0.2, 0.1);
    assert!(matches!(
        clear_res.as_ref().map(|e| e.icing_severity),
        Ok(IcingSeverity::Clear)
    ));
    assert!(matches!(
        clear_res.as_ref().map(|e| e.ice_throw_gate_locked),
        Ok(false)
    ));

    let light_by_deficit = make_sample(2, 8.0, 1840.0, 2000.0, 3.5);
    assert!(matches!(
        evaluate_icing_entry(2, &light_by_deficit, 0.1, 0.1).map(|e| e.icing_severity),
        Ok(IcingSeverity::LightRime)
    ));

    let light_by_acoustic = make_sample(3, 8.0, 1990.0, 2000.0, 3.5);
    assert!(matches!(
        evaluate_icing_entry(3, &light_by_acoustic, 0.35, 0.1).map(|e| e.icing_severity),
        Ok(IcingSeverity::LightRime)
    ));

    let mod_by_deficit = make_sample(4, 10.0, 1640.0, 2000.0, 2.5);
    let mod_res = evaluate_icing_entry(4, &mod_by_deficit, 0.1, 0.1);
    assert!(matches!(
        mod_res.as_ref().map(|e| e.icing_severity),
        Ok(IcingSeverity::ModerateGlaze)
    ));
    assert!(matches!(
        mod_res.as_ref().map(|e| e.ice_throw_gate_locked),
        Ok(false)
    ));

    let mod_by_acoustic = make_sample(5, 11.9, 1990.0, 2000.0, 2.5);
    let mod_ac_res = evaluate_icing_entry(5, &mod_by_acoustic, 0.55, 0.1);
    assert!(matches!(
        mod_ac_res.as_ref().map(|e| e.icing_severity),
        Ok(IcingSeverity::ModerateGlaze)
    ));
    assert!(matches!(
        mod_ac_res.as_ref().map(|e| e.ice_throw_gate_locked),
        Ok(false)
    ));

    let severe_by_deficit = make_sample(6, 9.0, 1300.0, 2000.0, 2.0);
    let severe_res = evaluate_icing_entry(6, &severe_by_deficit, 0.1, 0.1);
    assert!(matches!(
        severe_res.as_ref().map(|e| e.icing_severity),
        Ok(IcingSeverity::SevereShutdown)
    ));
    assert!(matches!(
        severe_res.as_ref().map(|e| e.ice_throw_gate_locked),
        Ok(true)
    ));

    let severe_by_acoustic = make_sample(7, 5.0, 1990.0, 2000.0, 2.0);
    assert!(matches!(
        evaluate_icing_entry(7, &severe_by_acoustic, 0.78, 0.1)
            .map(|e| (e.icing_severity, e.ice_throw_gate_locked)),
        Ok((IcingSeverity::SevereShutdown, true))
    ));
}

#[test]
fn ice_throw_gate_locks_on_moderate_glaze_high_wind() {
    let sample_at_threshold = make_sample(10, 12.0, 1600.0, 2000.0, 2.2);
    let entry = evaluate_icing_entry(10, &sample_at_threshold, 0.2, 0.1);
    assert!(matches!(
        entry
            .as_ref()
            .map(|e| (e.icing_severity, e.ice_throw_gate_locked)),
        Ok((IcingSeverity::ModerateGlaze, true))
    ));

    let mut ledger = WindbladeScadaLedger::new("WTG-01");
    if let Ok(item) = entry {
        ledger.record_entry(item);
    }
    assert_eq!(
        ledger.attempt_unlock_ice_throw_gate(10, 12.0),
        Err(ScadaIcingError::IceThrowZoneViolation)
    );
    assert_eq!(ledger.attempt_unlock_ice_throw_gate(10, 9.5), Ok(true));
    assert_eq!(ledger.locked_gate_count(), 0);
    assert_eq!(ledger.verify_checksum(), Ok(()));
}

#[test]
fn erosion_stage_boundaries_all_levels() {
    let base = make_sample(20, 9.0, 1950.0, 2000.0, 10.0);
    assert!(matches!(
        evaluate_icing_entry(20, &base, 0.0, 0.24).map(|e| e.erosion_stage),
        Ok(ErosionStage::Nominal)
    ));
    assert!(matches!(
        evaluate_icing_entry(21, &base, 0.0, 0.25).map(|e| e.erosion_stage),
        Ok(ErosionStage::EarlyPitting)
    ));
    assert!(matches!(
        evaluate_icing_entry(22, &base, 0.0, 0.50).map(|e| e.erosion_stage),
        Ok(ErosionStage::ModerateDelamination)
    ));
    assert!(matches!(
        evaluate_icing_entry(23, &base, 0.0, 0.75).map(|e| e.erosion_stage),
        Ok(ErosionStage::CriticalRepair)
    ));
}

#[test]
fn input_validation_and_chinese_messages() {
    let bad_power = make_sample(30, 8.0, 100.0, -5.0, 0.0);
    let err_power = evaluate_icing_entry(30, &bad_power, 0.1, 0.1);
    assert_eq!(err_power, Err(ScadaIcingError::InvalidPowerReading));

    let bad_wind = make_sample(31, -1.0, 1000.0, 2000.0, 0.0);
    assert_eq!(
        evaluate_icing_entry(31, &bad_wind, 0.1, 0.1),
        Err(ScadaIcingError::InvalidWindSpeed)
    );

    let bad_temp_low = make_sample(32, 8.0, 1000.0, 2000.0, -60.1);
    assert_eq!(
        evaluate_icing_entry(32, &bad_temp_low, 0.1, 0.1),
        Err(ScadaIcingError::InvalidAmbientTemp)
    );

    let bad_temp_high = make_sample(33, 8.0, 1000.0, 2000.0, 65.1);
    assert_eq!(
        evaluate_icing_entry(33, &bad_temp_high, 0.1, 0.1),
        Err(ScadaIcingError::InvalidAmbientTemp)
    );

    let all_errors = [
        ScadaIcingError::InvalidPowerReading,
        ScadaIcingError::InvalidWindSpeed,
        ScadaIcingError::InvalidAmbientTemp,
        ScadaIcingError::IceThrowZoneViolation,
        ScadaIcingError::ChecksumMismatch {
            expected: 1,
            actual: 2,
        },
    ];
    for err in &all_errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn fnv1a_checksum_tamper_detection_and_extra_fields() {
    assert_eq!(fnv1a_64_ledger(b""), 0xcbf29ce484222325);
    let mut ledger = WindbladeScadaLedger::new("WTG-NORTH-07");
    let sample = make_sample(40, 10.5, 1400.0, 2000.0, 1.0);
    if let Ok(entry) = evaluate_icing_entry(40, &sample, 0.65, 0.45) {
        ledger.record_entry(entry);
    }
    assert_eq!(ledger.verify_checksum(), Ok(()));

    let mut extra_fields = BTreeMap::new();
    ledger.insert_to_extra_fields(&mut extra_fields);
    assert_eq!(
        WINDBLADE_SCADA_ICING_EXTRA_FIELD_KEY,
        "windblade_scada_icing_model_v1"
    );
    let stored = extra_fields.get(WINDBLADE_SCADA_ICING_EXTRA_FIELD_KEY);
    assert!(stored.is_some());
    if let Some(text) = stored {
        assert!(text.contains("v=1;id=WTG-NORTH-07;entries=1;sum="));
        assert!(text.contains(&format!("{:016x}", ledger.checksum_fnv1a64)));
    }

    let summary = ledger.summary_zh();
    assert!(summary.contains("WTG-NORTH-07"));
    assert!(summary.contains("1"));
    assert_eq!(ledger.max_icing_severity(), IcingSeverity::ModerateGlaze);
    assert_eq!(ledger.max_erosion_stage(), ErosionStage::EarlyPitting);
    assert_eq!(
        ledger.severity_counts().get(&IcingSeverity::ModerateGlaze),
        Some(&1)
    );

    let original_sum = ledger.checksum_fnv1a64;
    ledger.checksum_fnv1a64 ^= 1;
    let verify_err = ledger.verify_checksum();
    assert!(matches!(
        verify_err,
        Err(ScadaIcingError::ChecksumMismatch { expected, actual })
            if expected == (original_sum ^ 1) && actual == original_sum
    ));
}

#[test]
fn clamping_and_low_reference_power() {
    let low_ref = make_sample(50, 2.0, 0.5, 0.8, 0.0);
    let res = evaluate_icing_entry(50, &low_ref, 1.8, -0.4);
    assert!(res.is_ok());
    if let Ok(entry) = res {
        assert_eq!(entry.power_deficit_ratio, 0.0);
        assert_eq!(entry.acoustic_icing_index, 1.0);
        assert_eq!(entry.acoustic_erosion_index, 0.0);
        assert_eq!(entry.icing_severity, IcingSeverity::SevereShutdown);
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("windblade_scada_icing_model");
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
    assert!(checked_files >= 3);
}

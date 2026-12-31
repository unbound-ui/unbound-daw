use super::{
    AuscultationAnatomicalSite, AuscultationSiteSpec, CARDIOPULM_MODEL_EXTRA_KEY,
    CARDIOPULM_SCHEMA_VERSION, CardiacCycleMarker, CardiopulmAuscultationModel,
    CardiopulmModelError, MAX_AUSCULTATION_SITES, MAX_CARDIAC_CYCLES, StethoscopeFilterMode,
    compute_cardiac_cycle_summary, fnv1a_64,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[test]
fn cardiac_cycle_bpm_and_systole_ratio() {
    let cycles = [CardiacCycleMarker {
        cycle_index: 0,
        s1_onset_ms: 0.0,
        s2_onset_ms: 300.0,
        next_s1_onset_ms: 800.0,
        s1_peak_amplitude: 0.9,
        s2_peak_amplitude: 0.6,
    }];
    let summary_res = compute_cardiac_cycle_summary(&cycles);
    assert!(summary_res.is_ok());
    let Ok(summary) = summary_res else {
        return;
    };
    assert_eq!(summary.cycle_count, 1);
    assert!((summary.mean_heart_rate_bpm - 75.0).abs() <= 1.0e-9);
    assert!((summary.mean_systole_ms - 300.0).abs() <= 1.0e-9);
    assert!((summary.mean_diastole_ms - 500.0).abs() <= 1.0e-9);
    assert!((summary.systole_to_diastole_ratio - 0.6).abs() <= 1.0e-9);
    assert!((summary.s1_to_s2_amplitude_ratio - 1.5).abs() <= 1.0e-9);
}

#[test]
fn invalid_site_and_cycle_errors() {
    let mut model = CardiopulmAuscultationModel::default_standard_chest_exam();
    assert_eq!(model.schema_version, CARDIOPULM_SCHEMA_VERSION);
    assert!(model.validate().is_ok());

    model.session_code = String::from("   ");
    assert_eq!(
        model.validate(),
        Err(CardiopulmModelError::EmptySessionCode)
    );

    model = CardiopulmAuscultationModel::default_standard_chest_exam();
    if let Some(site) = model.sites.get_mut(&1) {
        site.sample_rate_hz = 1_999;
    }
    assert_eq!(
        model.validate(),
        Err(CardiopulmModelError::InvalidSampleRate)
    );

    if let Some(site) = model.sites.get_mut(&1) {
        site.sample_rate_hz = 48_001;
    }
    assert_eq!(
        model.validate(),
        Err(CardiopulmModelError::InvalidSampleRate)
    );

    if let Some(site) = model.sites.get_mut(&1) {
        site.sample_rate_hz = 4_000;
        site.gain_calibration_db = f64::NAN;
    }
    assert_eq!(
        model.validate(),
        Err(CardiopulmModelError::InvalidGainCalibration)
    );

    if let Some(site) = model.sites.get_mut(&1) {
        site.gain_calibration_db = f64::INFINITY;
    }
    assert_eq!(
        model.validate(),
        Err(CardiopulmModelError::InvalidGainCalibration)
    );

    if let Some(site) = model.sites.get_mut(&1) {
        site.gain_calibration_db = -30.1;
    }
    assert_eq!(
        model.validate(),
        Err(CardiopulmModelError::InvalidGainCalibration)
    );

    model = CardiopulmAuscultationModel::default_standard_chest_exam();
    for id in 3..=(MAX_AUSCULTATION_SITES as u16 + 1) {
        model.sites.insert(
            id,
            AuscultationSiteSpec {
                site_id: id,
                anatomical_site: AuscultationAnatomicalSite::LeftUpperLungLobe,
                label_zh: String::from("左上肺叶听诊区"),
                filter_mode: StethoscopeFilterMode::ExtendedWideband,
                sample_rate_hz: 4_000,
                gain_calibration_db: 0.0,
            },
        );
    }
    assert_eq!(
        model.validate(),
        Err(CardiopulmModelError::SiteCapacityExceeded)
    );

    model = CardiopulmAuscultationModel::default_standard_chest_exam();
    for index in 0..=(MAX_CARDIAC_CYCLES as u32) {
        model.cardiac_cycles.push(CardiacCycleMarker {
            cycle_index: index,
            s1_onset_ms: 0.0,
            s2_onset_ms: 300.0,
            next_s1_onset_ms: 800.0,
            s1_peak_amplitude: 0.8,
            s2_peak_amplitude: 0.5,
        });
    }
    assert_eq!(
        model.validate(),
        Err(CardiopulmModelError::CycleCapacityExceeded)
    );

    assert_eq!(
        compute_cardiac_cycle_summary(&[]),
        Err(CardiopulmModelError::InvalidCardiacCycleTiming)
    );

    let bad_cycles = [
        CardiacCycleMarker {
            cycle_index: 0,
            s1_onset_ms: 300.0,
            s2_onset_ms: 300.0,
            next_s1_onset_ms: 800.0,
            s1_peak_amplitude: 0.8,
            s2_peak_amplitude: 0.5,
        },
        CardiacCycleMarker {
            cycle_index: 1,
            s1_onset_ms: 0.0,
            s2_onset_ms: 300.0,
            next_s1_onset_ms: 250.0,
            s1_peak_amplitude: 0.8,
            s2_peak_amplitude: 0.5,
        },
        CardiacCycleMarker {
            cycle_index: 2,
            s1_onset_ms: -1.0,
            s2_onset_ms: 300.0,
            next_s1_onset_ms: 800.0,
            s1_peak_amplitude: 0.8,
            s2_peak_amplitude: 0.5,
        },
        CardiacCycleMarker {
            cycle_index: 3,
            s1_onset_ms: 0.0,
            s2_onset_ms: 300.0,
            next_s1_onset_ms: 800.0,
            s1_peak_amplitude: 0.0,
            s2_peak_amplitude: 0.5,
        },
        CardiacCycleMarker {
            cycle_index: 4,
            s1_onset_ms: f64::NEG_INFINITY,
            s2_onset_ms: 300.0,
            next_s1_onset_ms: 800.0,
            s1_peak_amplitude: 0.8,
            s2_peak_amplitude: 0.5,
        },
    ];
    for cycle in bad_cycles {
        assert_eq!(
            compute_cardiac_cycle_summary(&[cycle]),
            Err(CardiopulmModelError::InvalidCardiacCycleTiming)
        );
    }
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);

    let mut model = CardiopulmAuscultationModel::default_standard_chest_exam();
    model.cardiac_cycles.push(CardiacCycleMarker {
        cycle_index: 0,
        s1_onset_ms: 0.0,
        s2_onset_ms: 300.0,
        next_s1_onset_ms: 800.0,
        s1_peak_amplitude: 1.0,
        s2_peak_amplitude: 0.8,
    });
    model
        .calibration_notes_zh
        .insert(String::from("环境"), String::from("安静诊室基线校准"));
    let digest_res = model.recompute_checksum();
    assert!(digest_res.is_ok());
    let Ok(digest) = digest_res else {
        return;
    };
    assert_ne!(digest, 0);
    assert!(model.verify_checksum().is_ok());

    let payload_res = model.to_extra_field_json();
    assert!(payload_res.is_ok());
    let Ok(payload) = payload_res else {
        return;
    };

    let mut extra_fields: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    extra_fields.insert(
        String::from(CARDIOPULM_MODEL_EXTRA_KEY),
        serde_json::Value::String(payload.clone()),
    );
    let stored_opt = extra_fields.get(CARDIOPULM_MODEL_EXTRA_KEY);
    assert!(matches!(stored_opt, Some(serde_json::Value::String(_))));
    let Some(serde_json::Value::String(stored)) = stored_opt else {
        return;
    };
    let decoded_res = CardiopulmAuscultationModel::from_extra_field_json(stored);
    assert!(decoded_res.is_ok());
    let Ok(decoded) = decoded_res else {
        return;
    };
    assert_eq!(decoded, model);

    let tampered = payload.replacen("4000", "8000", 1);
    assert_ne!(tampered, payload);
    assert!(matches!(
        CardiopulmAuscultationModel::from_extra_field_json(&tampered),
        Err(CardiopulmModelError::ChecksumMismatch { .. })
    ));

    let mut mutated = model.clone();
    mutated.checksum_fnv1a_64 ^= 1;
    assert!(matches!(
        mutated.verify_checksum(),
        Err(CardiopulmModelError::ChecksumMismatch { .. })
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let errors = [
        CardiopulmModelError::EmptySessionCode,
        CardiopulmModelError::InvalidSampleRate,
        CardiopulmModelError::InvalidGainCalibration,
        CardiopulmModelError::SiteCapacityExceeded,
        CardiopulmModelError::CycleCapacityExceeded,
        CardiopulmModelError::InvalidCardiacCycleTiming,
        CardiopulmModelError::ChecksumMismatch {
            expected: 1,
            actual: 2,
        },
        CardiopulmModelError::CodecFailed(String::from("格式错误")),
    ];
    for err in errors {
        let text = err.to_string();
        assert!(
            text.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cardiopulm_auscultation_model");
    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };

    let line_comment = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");
    let forbidden_tokens = [
        line_comment,
        block_open,
        block_close,
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimpl", "emented!("),
    ];
    let gen_kw = concat!("g", "en");

    let mut checked_files = 0_usize;
    for entry_res in entries {
        assert!(entry_res.is_ok());
        let Ok(entry) = entry_res else {
            return;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            return;
        };
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "forbidden token {:?} found in {:?}",
                token,
                path
            );
        }
        let words = content.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'));
        for word in words {
            assert_ne!(word, gen_kw, "reserved keyword found in {:?}", path);
        }
    }
    assert_eq!(checked_files, 5);
}

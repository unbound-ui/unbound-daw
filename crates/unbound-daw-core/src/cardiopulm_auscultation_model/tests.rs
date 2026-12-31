use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    AuscultationAnatomicalSite, AuscultationSiteSpec, CARDIOPULM_MODEL_EXTRA_KEY,
    CARDIOPULM_SCHEMA_VERSION, CardiacCycleMarker, CardiopulmAuscultationModel,
    CardiopulmModelError, MAX_AUSCULTATION_SITES, MAX_CARDIAC_CYCLES, StethoscopeFilterMode,
    compute_cardiac_cycle_summary, fnv1a_64,
};

#[test]
fn cardiac_cycle_bpm_and_systole_ratio() {
    let cycles = vec![CardiacCycleMarker {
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
    assert!((summary.mean_heart_rate_bpm - 75.0).abs() <= 1e-9);
    assert!((summary.mean_systole_ms - 300.0).abs() <= 1e-9);
    assert!((summary.mean_diastole_ms - 500.0).abs() <= 1e-9);
    assert!((summary.systole_to_diastole_ratio - 0.6).abs() <= 1e-9);
    assert!((summary.s1_to_s2_amplitude_ratio - 1.5).abs() <= 1e-9);

    let multi = vec![
        CardiacCycleMarker {
            cycle_index: 0,
            s1_onset_ms: 100.0,
            s2_onset_ms: 400.0,
            next_s1_onset_ms: 900.0,
            s1_peak_amplitude: 1.0,
            s2_peak_amplitude: 0.5,
        },
        CardiacCycleMarker {
            cycle_index: 1,
            s1_onset_ms: 900.0,
            s2_onset_ms: 1200.0,
            next_s1_onset_ms: 1700.0,
            s1_peak_amplitude: 0.8,
            s2_peak_amplitude: 0.8,
        },
    ];
    let multi_res = compute_cardiac_cycle_summary(&multi);
    assert!(multi_res.is_ok());
    let Ok(multi_summary) = multi_res else {
        return;
    };
    assert_eq!(multi_summary.cycle_count, 2);
    assert!((multi_summary.mean_heart_rate_bpm - 75.0).abs() <= 1e-9);
    assert!((multi_summary.systole_to_diastole_ratio - 0.6).abs() <= 1e-9);
    assert!((multi_summary.s1_to_s2_amplitude_ratio - 1.5).abs() <= 1e-9);
}

#[test]
fn invalid_site_and_cycle_errors() {
    assert_eq!(
        compute_cardiac_cycle_summary(&[]),
        Err(CardiopulmModelError::InvalidCardiacCycleTiming)
    );

    let reversed_cycle = vec![CardiacCycleMarker {
        cycle_index: 0,
        s1_onset_ms: 300.0,
        s2_onset_ms: 200.0,
        next_s1_onset_ms: 800.0,
        s1_peak_amplitude: 0.8,
        s2_peak_amplitude: 0.5,
    }];
    assert_eq!(
        compute_cardiac_cycle_summary(&reversed_cycle),
        Err(CardiopulmModelError::InvalidCardiacCycleTiming)
    );

    let non_monotonic_next_s1 = vec![CardiacCycleMarker {
        cycle_index: 0,
        s1_onset_ms: 0.0,
        s2_onset_ms: 300.0,
        next_s1_onset_ms: 300.0,
        s1_peak_amplitude: 0.8,
        s2_peak_amplitude: 0.5,
    }];
    assert_eq!(
        compute_cardiac_cycle_summary(&non_monotonic_next_s1),
        Err(CardiopulmModelError::InvalidCardiacCycleTiming)
    );

    let nan_cycle = vec![CardiacCycleMarker {
        cycle_index: 0,
        s1_onset_ms: 0.0,
        s2_onset_ms: f64::NAN,
        next_s1_onset_ms: 800.0,
        s1_peak_amplitude: 0.8,
        s2_peak_amplitude: 0.5,
    }];
    assert_eq!(
        compute_cardiac_cycle_summary(&nan_cycle),
        Err(CardiopulmModelError::InvalidCardiacCycleTiming)
    );

    let zero_amp_cycle = vec![CardiacCycleMarker {
        cycle_index: 0,
        s1_onset_ms: 0.0,
        s2_onset_ms: 300.0,
        next_s1_onset_ms: 800.0,
        s1_peak_amplitude: 0.0,
        s2_peak_amplitude: 0.5,
    }];
    assert_eq!(
        compute_cardiac_cycle_summary(&zero_amp_cycle),
        Err(CardiopulmModelError::InvalidCardiacCycleTiming)
    );

    let mut empty_code = CardiopulmAuscultationModel::default_standard_chest_exam();
    empty_code.session_code = String::from("   ");
    assert_eq!(
        empty_code.validate(),
        Err(CardiopulmModelError::EmptySessionCode)
    );

    let mut bad_rate = CardiopulmAuscultationModel::default_standard_chest_exam();
    if let Some(site) = bad_rate.sites.get_mut(&1) {
        site.sample_rate_hz = 1_000;
    }
    assert_eq!(
        bad_rate.validate(),
        Err(CardiopulmModelError::InvalidSampleRate)
    );

    let mut high_rate = CardiopulmAuscultationModel::default_standard_chest_exam();
    if let Some(site) = high_rate.sites.get_mut(&1) {
        site.sample_rate_hz = 96_000;
    }
    assert_eq!(
        high_rate.validate(),
        Err(CardiopulmModelError::InvalidSampleRate)
    );

    let mut bad_gain = CardiopulmAuscultationModel::default_standard_chest_exam();
    if let Some(site) = bad_gain.sites.get_mut(&2) {
        site.gain_calibration_db = 31.0;
    }
    assert_eq!(
        bad_gain.validate(),
        Err(CardiopulmModelError::InvalidGainCalibration)
    );

    let mut inf_gain = CardiopulmAuscultationModel::default_standard_chest_exam();
    if let Some(site) = inf_gain.sites.get_mut(&2) {
        site.gain_calibration_db = f64::INFINITY;
    }
    assert_eq!(
        inf_gain.validate(),
        Err(CardiopulmModelError::InvalidGainCalibration)
    );

    let mut too_many_sites = CardiopulmAuscultationModel::default_standard_chest_exam();
    too_many_sites.sites.clear();
    for idx in 0..=MAX_AUSCULTATION_SITES {
        let id = idx as u16;
        too_many_sites.sites.insert(
            id,
            AuscultationSiteSpec {
                site_id: id,
                anatomical_site: AuscultationAnatomicalSite::AorticValveArea,
                label_zh: String::from("主动脉瓣听诊区"),
                filter_mode: StethoscopeFilterMode::ExtendedWideband,
                sample_rate_hz: 4_000,
                gain_calibration_db: 0.0,
            },
        );
    }
    assert_eq!(
        too_many_sites.validate(),
        Err(CardiopulmModelError::SiteCapacityExceeded)
    );

    let mut too_many_cycles = CardiopulmAuscultationModel::default_standard_chest_exam();
    for idx in 0..=MAX_CARDIAC_CYCLES {
        let base = (idx as f64) * 800.0;
        too_many_cycles.cardiac_cycles.push(CardiacCycleMarker {
            cycle_index: idx as u32,
            s1_onset_ms: base,
            s2_onset_ms: base + 300.0,
            next_s1_onset_ms: base + 800.0,
            s1_peak_amplitude: 1.0,
            s2_peak_amplitude: 0.7,
        });
    }
    assert_eq!(
        too_many_cycles.validate(),
        Err(CardiopulmModelError::CycleCapacityExceeded)
    );
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() {
    assert_eq!(
        CARDIOPULM_MODEL_EXTRA_KEY,
        "cardiopulm_auscultation_model_v1"
    );
    assert_eq!(CARDIOPULM_SCHEMA_VERSION, 1);
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_ne!(fnv1a_64(b"cardiopulm-a"), fnv1a_64(b"cardiopulm-b"));

    let mut model = CardiopulmAuscultationModel::default_standard_chest_exam();
    model.cardiac_cycles.push(CardiacCycleMarker {
        cycle_index: 0,
        s1_onset_ms: 0.0,
        s2_onset_ms: 300.0,
        next_s1_onset_ms: 800.0,
        s1_peak_amplitude: 0.9,
        s2_peak_amplitude: 0.6,
    });
    model.calibration_notes_zh.insert(
        String::from("环境说明"),
        String::from("诊室静默背景基线校准"),
    );

    let digest_res = model.recompute_checksum();
    assert!(digest_res.is_ok());
    let Ok(digest) = digest_res else {
        return;
    };
    assert_eq!(model.checksum_fnv1a_64, digest);
    assert_eq!(model.verify_checksum(), Ok(()));

    let json_res = model.to_extra_field_json();
    assert!(json_res.is_ok());
    let Ok(json) = json_res else {
        return;
    };

    let mut extra_fields: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    extra_fields.insert(
        String::from(CARDIOPULM_MODEL_EXTRA_KEY),
        serde_json::Value::String(json.clone()),
    );
    assert!(extra_fields.contains_key(CARDIOPULM_MODEL_EXTRA_KEY));

    let restored_res = CardiopulmAuscultationModel::from_extra_field_json(&json);
    assert!(restored_res.is_ok());
    let Ok(restored) = restored_res else {
        return;
    };
    assert_eq!(restored, model);

    let tampered_json = json.replacen("诊室静默背景基线校准", "诊室静默背景基线篡改", 1);
    assert_ne!(tampered_json, json);
    let tamper_res = CardiopulmAuscultationModel::from_extra_field_json(&tampered_json);
    assert!(matches!(
        tamper_res,
        Err(CardiopulmModelError::ChecksumMismatch { .. })
    ));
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

    let line_comment = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let banned_tokens = [
        line_comment,
        block_open,
        block_close,
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["Draw2dColor", "::Rgba"].concat(),
    ];
    let banned_word = ["g", "en"].concat();

    let mut checked_files = 0usize;
    for entry_res in entries {
        assert!(entry_res.is_ok());
        let Ok(entry) = entry_res else {
            continue;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            continue;
        };
        for token in &banned_tokens {
            assert!(
                !content.contains(token.as_str()),
                "禁用词元命中：{token} 于 {}",
                path.display()
            );
        }
        for word in content.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            assert_ne!(
                word,
                banned_word.as_str(),
                "禁用保留字命中于 {}",
                path.display()
            );
        }
        checked_files += 1;
    }
    assert_eq!(checked_files, 5);
}

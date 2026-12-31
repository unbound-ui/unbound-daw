use std::fs;
use std::path::Path;

use crate::eco_soundscape_index_model::{
    ECO_INDEX_EXTRA_FIELD_KEY, EcoAlertKind, EcoAlertThreshold, EcoIndexSnapshot,
    EcoSoundscapeLedger, SoundscapeBandConfig, SoundscapeHealthGrade, classify_soundscape_health,
    compute_aci_cluster, compute_adi_shannon, compute_biophony_index, compute_ndsi,
    evaluate_alert_rules,
};

#[test]
fn ndsi_and_health_grade_bounds() {
    assert_eq!(ECO_INDEX_EXTRA_FIELD_KEY, "bioacoustic.eco_index.v1");
    let cfg = SoundscapeBandConfig::default();
    assert!(cfg.biophony_min_hz < cfg.biophony_max_hz);
    let ledger = EcoSoundscapeLedger::default();
    assert!(ledger.snapshots.is_empty());

    let zero = compute_ndsi(0.0, 0.0);
    assert_eq!(zero, Ok(0.0));

    let pure_bio = compute_ndsi(10.0, 0.0);
    assert_eq!(pure_bio, Ok(1.0));

    let pure_anthro = compute_ndsi(0.0, 10.0);
    assert_eq!(pure_anthro, Ok(-1.0));

    let balanced = compute_ndsi(5.0, 5.0);
    assert_eq!(balanced, Ok(0.0));

    for b in [0.0_f64, 0.25, 1.0, 4.5, 100.0] {
        for a in [0.0_f64, 0.25, 1.0, 4.5, 100.0] {
            let result = compute_ndsi(b, a);
            assert!(result.is_ok());
            if let Ok(v) = result {
                assert!((-1.0..=1.0).contains(&v));
            }
        }
    }

    let neg = compute_ndsi(-1.0, 1.0);
    assert!(neg.is_err());
    if let Err(err) = neg {
        assert_eq!(err.code, "NEGATIVE_ENERGY");
        assert!(
            err.message_zh
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }

    let nan_err = compute_ndsi(f64::NAN, 1.0);
    assert!(nan_err.is_err());
    if let Err(err) = nan_err {
        assert_eq!(err.code, "INVALID_ENERGY");
        assert!(
            err.message_zh
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }

    assert_eq!(
        classify_soundscape_health(0.6, 1.8, 0.7),
        SoundscapeHealthGrade::Pristine
    );
    assert_eq!(
        classify_soundscape_health(0.2, 1.2, 0.4),
        SoundscapeHealthGrade::Healthy
    );
    assert_eq!(
        classify_soundscape_health(-0.1, 0.8, 0.3),
        SoundscapeHealthGrade::ModerateDisturbance
    );
    assert_eq!(
        classify_soundscape_health(-0.5, 0.2, 0.1),
        SoundscapeHealthGrade::HighDisturbance
    );
}

#[test]
fn aci_adi_bi_reference_cases() {
    let f0 = [0.2_f32, 0.8, 0.8, 0.5];
    let f1 = [0.2_f32, 0.8, 0.8, 0.5];
    let f2 = [0.2_f32, 0.8, 0.8, 0.5];
    let steady = compute_aci_cluster(&[&f0, &f1, &f2], 1, 3);
    assert!(steady.is_ok());
    if let Ok(val) = steady {
        assert!(val.abs() < 1e-6);
    }

    let g0 = [0.0_f32, 1.0, 2.0];
    let g1 = [0.0_f32, 3.0, 2.0];
    let modulated = compute_aci_cluster(&[&g0, &g1], 1, 3);
    assert!(modulated.is_ok());
    if let Ok(val) = modulated {
        assert!((val - 0.5).abs() < 1e-5);
    }

    assert!(compute_aci_cluster(&[&g0], 0, 2).is_err());
    assert!(compute_aci_cluster(&[&g0, &g1], 2, 2).is_err());
    assert!(compute_aci_cluster(&[&g0, &g1], 0, 4).is_err());

    let uniform_bands = [-30.0_f32; 6];
    let adi = compute_adi_shannon(&uniform_bands, -50.0);
    assert!(adi.is_ok());
    if let Ok(val) = adi {
        let expected = (6.0_f32).ln();
        assert!((val - expected).abs() < 1e-4);
    }

    let quiet_bands = [-60.0_f32; 4];
    assert_eq!(compute_adi_shannon(&quiet_bands, -50.0), Ok(0.0));
    assert!(compute_adi_shannon(&[], -50.0).is_err());

    let flat_psd = [-40.0_f32; 10];
    let bi_flat = compute_biophony_index(&flat_psd, 500.0, 1000.0, 4000.0);
    assert_eq!(bi_flat, Ok(0.0));

    let peak_psd = [-50.0_f32, -50.0, -30.0, -40.0, -50.0, -50.0];
    let bi_peak = compute_biophony_index(&peak_psd, 1000.0, 1000.0, 4000.0);
    assert!(bi_peak.is_ok());
    if let Ok(val) = bi_peak {
        assert!((val - 30.0).abs() < 1e-4);
    }
    assert!(compute_biophony_index(&[], 500.0, 1000.0, 2000.0).is_err());
    assert!(compute_biophony_index(&peak_psd, 0.0, 1000.0, 2000.0).is_err());

    let snapshot = EcoIndexSnapshot {
        window_start_ms: 0,
        window_end_ms: 1000,
        aci_value: 0.4,
        adi_shannon: 0.8,
        ndsi_value: -0.45,
        biophony_index: 2.0,
        spectral_entropy_norm: 0.2,
        biophony_energy_dbfs: -72.0,
        anthrophony_energy_dbfs: -18.0,
        grade: SoundscapeHealthGrade::HighDisturbance,
    };
    let threshold = EcoAlertThreshold {
        max_anthrophony_dbfs: -25.0,
        min_ndsi: -0.1,
        min_spectral_entropy: 0.4,
        min_biophony_dbfs: -60.0,
    };
    let alerts = evaluate_alert_rules(&snapshot, &threshold);
    assert_eq!(alerts.len(), 4);
    assert_eq!(alerts[0].kind, EcoAlertKind::AnthrophonySurge);
    assert_eq!(alerts[1].kind, EcoAlertKind::BiophonyDrop);
    assert_eq!(alerts[2].kind, EcoAlertKind::BroadbandSaturation);
    assert_eq!(alerts[3].kind, EcoAlertKind::SilenceDropout);
    for event in &alerts {
        assert_eq!(event.timestamp_ms, 1000);
        assert!(
            event
                .message_zh
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("eco_soundscape_index_model");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let Ok(read_dir) = entries else {
        return;
    };
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let bad_tokens = [
        slash_slash,
        slash_star,
        star_slash,
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
    ];
    let mut file_count: usize = 0;
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            continue;
        };
        for token in &bad_tokens {
            assert!(!content.contains(token.as_str()));
        }
        let gen_word = ["g", "en"].concat();
        for word in content.split(|c: char| !c.is_alphanumeric() && c != '_') {
            assert_ne!(word, gen_word.as_str());
        }
    }
    assert!(file_count >= 4);
}

use super::{Bs2bPreset, Bs2bProfileCatalog, Bs2bSpecError, Bs2bViolationKind};

#[test]
fn preset_defaults_are_compliant() {
    for preset in [
        Bs2bPreset::Default,
        Bs2bPreset::ChuMoy,
        Bs2bPreset::JanMeier,
    ] {
        let spec = match super::Bs2bCrossfeedSpec::from_preset(preset, 48_000) {
            Ok(s) => s,
            Err(err) => {
                assert!(false, "{}", err.message_zh());
                return;
            }
        };
        let report = match spec.evaluate() {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "{}", err.message_zh());
                return;
            }
        };
        assert!(report.compliant);
        assert!(report.violations.is_empty());
        assert!(!report.effective_bypassed);
        assert!(!report.interlock_bypassed);
        assert!(report.low_freq_phase_diff_deg < 10.0);
        assert!((report.cutoff_phase_deg + 45.0).abs() < 1e-6);
        assert!(report.mono_sum_dc_error_db < 1e-6);
        assert_eq!(report.stage_metrics_db.len(), 9);
    }
}

#[test]
fn preset_labels_and_nominals_match_spec() {
    assert_eq!(Bs2bPreset::Default.nominal_cutoff_hz(), Some(700.0));
    assert_eq!(Bs2bPreset::Default.nominal_feed_db(), Some(4.5));
    assert_eq!(Bs2bPreset::ChuMoy.nominal_feed_db(), Some(6.0));
    assert_eq!(Bs2bPreset::JanMeier.nominal_cutoff_hz(), Some(650.0));
    assert_eq!(Bs2bPreset::JanMeier.nominal_feed_db(), Some(9.5));
    assert_eq!(Bs2bPreset::Custom.nominal_cutoff_hz(), None);
    assert_eq!(Bs2bPreset::Custom.nominal_feed_db(), None);
    assert!(!Bs2bPreset::Default.label_zh().is_empty());
}

#[test]
fn rejects_non_finite_and_out_of_range_parameters() {
    let mut spec = match super::Bs2bCrossfeedSpec::from_preset(Bs2bPreset::Default, 48_000) {
        Ok(s) => s,
        Err(_) => return,
    };

    spec.cutoff_hz = f64::NAN;
    assert_eq!(spec.validate(), Err(Bs2bSpecError::NonFiniteParameter));

    spec.cutoff_hz = 250.0;
    assert!(matches!(
        spec.validate(),
        Err(Bs2bSpecError::CutoffOutOfRange { .. })
    ));

    spec.cutoff_hz = 700.0;
    spec.feed_db = 16.0;
    assert!(matches!(
        spec.validate(),
        Err(Bs2bSpecError::FeedAttenuationOutOfRange { .. })
    ));

    spec.feed_db = 4.5;
    spec.sample_rate_hz = 22_050;
    assert!(matches!(
        spec.validate(),
        Err(Bs2bSpecError::SampleRateOutOfRange { .. })
    ));

    spec.sample_rate_hz = 48_000;
    spec.low_freq_ref_hz = 10.0;
    assert!(matches!(
        spec.validate(),
        Err(Bs2bSpecError::ReferenceFrequencyOutOfRange { .. })
    ));

    spec.low_freq_ref_hz = 300.0;
    spec.cutoff_hz = 300.0;
    assert!(matches!(
        spec.validate(),
        Err(Bs2bSpecError::ReferenceFrequencyNotBelowCutoff { .. })
    ));

    spec.low_freq_ref_hz = 100.0;
    spec.cutoff_hz = 700.0;
    spec.max_low_freq_phase_diff_deg = 0.0;
    assert!(matches!(
        spec.validate(),
        Err(Bs2bSpecError::PhaseThresholdOutOfRange { .. })
    ));
}

#[test]
fn detects_hrtf_interlock_and_phase_violations() {
    let mut spec = match super::Bs2bCrossfeedSpec::from_preset(Bs2bPreset::Default, 48_000) {
        Ok(s) => s,
        Err(_) => return,
    };
    spec.binaural_hrtf_active = true;
    spec.bypassed = false;
    spec.cutoff_hz = 300.0;
    spec.low_freq_ref_hz = 200.0;
    spec.max_low_freq_phase_diff_deg = 15.0;

    let report = match spec.evaluate() {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(!report.compliant);
    assert!(report.interlock_bypassed);
    assert!(report.effective_bypassed);
    assert!(
        report
            .violations
            .contains(&Bs2bViolationKind::InterlockBypassRequired)
    );
    assert!(
        report
            .violations
            .contains(&Bs2bViolationKind::LowFreqPhaseExcessive)
    );
}

#[test]
fn profile_catalog_orders_and_evaluates_deterministically() {
    let mut catalog = Bs2bProfileCatalog::new();
    let default_spec = match super::Bs2bCrossfeedSpec::from_preset(Bs2bPreset::Default, 48_000) {
        Ok(s) => s,
        Err(_) => return,
    };
    let meier_spec = match super::Bs2bCrossfeedSpec::from_preset(Bs2bPreset::JanMeier, 96_000) {
        Ok(s) => s,
        Err(_) => return,
    };

    assert_eq!(
        catalog.insert("   ", default_spec),
        Err(Bs2bSpecError::EmptyProfileName)
    );
    assert!(catalog.insert("b_meier", meier_spec).is_ok());
    assert!(catalog.insert("a_default", default_spec).is_ok());
    assert_eq!(catalog.len(), 2);
    assert!(!catalog.is_empty());
    assert!(catalog.get(" a_default ").is_some());

    let reports = match catalog.evaluate_all() {
        Ok(r) => r,
        Err(_) => return,
    };
    let keys: Vec<&String> = reports.keys().collect();
    assert_eq!(keys, vec!["a_default", "b_meier"]);
}

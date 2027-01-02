use super::{
    BusLoudnessMeasurement, ComplianceVerdict, LoudnessGuardError, LoudnessStandard,
    LoudnessTargetProfile, ProjectLoudnessGuard, ViolationCode, ViolationSeverity,
};

fn sample_master_bus(integrated: i32, true_peak: i32) -> BusLoudnessMeasurement {
    BusLoudnessMeasurement {
        bus_id: "master".to_owned(),
        bus_name: "主输出总线".to_owned(),
        sample_rate_hz: 48_000,
        oversampling_factor: 4,
        integrated_milli_lufs: integrated,
        short_term_max_milli_lufs: integrated.saturating_add(2_000),
        momentary_max_milli_lufs: integrated.saturating_add(4_000),
        true_peak_milli_dbtp: true_peak,
        lra_milli_lu: 8_000,
        is_master: true,
        is_muted: false,
    }
}

#[test]
fn standard_profiles_validate_and_expose_bounds() {
    let standards = [
        LoudnessStandard::EbuR128,
        LoudnessStandard::AtscA85,
        LoudnessStandard::ItuBs1770,
        LoudnessStandard::Spotify,
        LoudnessStandard::AppleMusic,
        LoudnessStandard::PodcastStereo,
        LoudnessStandard::PodcastMono,
        LoudnessStandard::Custom,
    ];
    for std_kind in standards {
        let profile = LoudnessTargetProfile::from_standard(std_kind);
        assert!(profile.validate().is_ok());
        assert!(!std_kind.label_zh().is_empty());
        assert!(profile.lower_bound_milli_lufs() <= profile.target_milli_lufs);
        assert!(profile.upper_bound_milli_lufs() >= profile.target_milli_lufs);
    }
}

#[test]
fn rejects_invalid_profile_parameters() {
    let mut p = LoudnessTargetProfile::from_standard(LoudnessStandard::EbuR128);
    p.target_milli_lufs = -80_000;
    assert!(matches!(
        p.validate(),
        Err(LoudnessGuardError::InvalidTargetLufs { .. })
    ));

    let mut p = LoudnessTargetProfile::from_standard(LoudnessStandard::EbuR128);
    p.tolerance_milli_lu = 12_000;
    assert!(matches!(
        p.validate(),
        Err(LoudnessGuardError::InvalidToleranceLu { .. })
    ));

    let mut p = LoudnessTargetProfile::from_standard(LoudnessStandard::EbuR128);
    p.max_true_peak_milli_dbtp = 500;
    assert!(matches!(
        p.validate(),
        Err(LoudnessGuardError::InvalidMaxTruePeak { .. })
    ));

    let mut p = LoudnessTargetProfile::from_standard(LoudnessStandard::EbuR128);
    p.max_lra_milli_lu = 500;
    assert!(matches!(
        p.validate(),
        Err(LoudnessGuardError::InvalidMaxLra { .. })
    ));

    let mut p = LoudnessTargetProfile::from_standard(LoudnessStandard::EbuR128);
    p.max_short_term_milli_lufs = -30_000;
    assert!(matches!(
        p.validate(),
        Err(LoudnessGuardError::InvalidPolicyCombination { .. })
    ));

    let mut p = LoudnessTargetProfile::from_standard(LoudnessStandard::EbuR128);
    p.max_momentary_milli_lufs = -22_000;
    assert!(matches!(
        p.validate(),
        Err(LoudnessGuardError::InvalidPolicyCombination { .. })
    ));

    let mut p = LoudnessTargetProfile::from_standard(LoudnessStandard::EbuR128);
    p.required_oversampling = 0;
    assert!(matches!(
        p.validate(),
        Err(LoudnessGuardError::InvalidOversamplingFactor { .. })
    ));
}

#[test]
fn rejects_invalid_guard_and_bus_inputs() {
    let profile = LoudnessTargetProfile::from_standard(LoudnessStandard::Spotify);
    assert_eq!(
        ProjectLoudnessGuard::new("   ", profile.clone()),
        Err(LoudnessGuardError::EmptyProjectId)
    );

    let mut guard = match ProjectLoudnessGuard::new("proj-01", profile) {
        Ok(g) => g,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(guard.project_id(), "proj-01");

    let mut bad = sample_master_bus(-14_000, -1_200);
    bad.bus_id = "".to_owned();
    assert_eq!(guard.record_bus(bad), Err(LoudnessGuardError::EmptyBusId));

    let mut bad = sample_master_bus(-14_000, -1_200);
    bad.bus_name = " ".to_owned();
    assert_eq!(guard.record_bus(bad), Err(LoudnessGuardError::EmptyBusName));

    let mut bad = sample_master_bus(-14_000, -1_200);
    bad.sample_rate_hz = 4_000;
    assert!(matches!(
        guard.record_bus(bad),
        Err(LoudnessGuardError::InvalidSampleRate { .. })
    ));

    let mut bad = sample_master_bus(-14_000, -1_200);
    bad.oversampling_factor = 0;
    assert!(matches!(
        guard.record_bus(bad),
        Err(LoudnessGuardError::InvalidOversamplingFactor { .. })
    ));

    let mut bad = sample_master_bus(-14_000, -1_200);
    bad.lra_milli_lu = 70_000;
    assert!(matches!(
        guard.record_bus(bad),
        Err(LoudnessGuardError::InvalidMeasurement { .. })
    ));

    let good = sample_master_bus(-14_000, -1_200);
    assert!(guard.record_bus(good.clone()).is_ok());
    assert!(matches!(
        guard.record_bus(good),
        Err(LoudnessGuardError::DuplicateBusId { .. })
    ));
    assert!(matches!(
        guard.evaluate_bus("missing"),
        Err(LoudnessGuardError::BusNotFound { .. })
    ));
}

#[test]
fn compliant_spotify_master_passes_export_gate() {
    let profile = LoudnessTargetProfile::from_standard(LoudnessStandard::Spotify);
    let mut guard = match ProjectLoudnessGuard::new("album-master", profile) {
        Ok(g) => g,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let master = sample_master_bus(-14_200, -1_100);
    assert!(guard.record_bus(master).is_ok());
    assert_eq!(guard.bus_count(), 1);

    let report = match guard.check_export_gate() {
        Ok(r) => r,
        Err(errs) => {
            assert!(errs.is_empty());
            return;
        }
    };
    assert_eq!(report.verdict, ComplianceVerdict::Compliant);
    assert_eq!(report.evaluated_buses, 1);
    assert_eq!(report.blocking_count, 0);
    assert_eq!(report.warning_count, 0);
    assert!(report.export_allowed());
    assert!(report.summary_zh().contains("合规通过"));
}

#[test]
fn blocks_true_peak_overage_and_recommends_limiter() {
    let profile = LoudnessTargetProfile::from_standard(LoudnessStandard::AtscA85);
    let mut guard = match ProjectLoudnessGuard::new("broadcast-ad", profile) {
        Ok(g) => g,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let master = sample_master_bus(-22_000, -500);
    assert!(guard.record_bus(master).is_ok());

    let bus_report = match guard.evaluate_bus("master") {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(bus_report.verdict, ComplianceVerdict::Blocked);
    assert!(
        bus_report
            .violations
            .iter()
            .any(|v| v.code == ViolationCode::TruePeakExceeded
                && v.severity == ViolationSeverity::Blocking)
    );
    assert_eq!(bus_report.recommendation.recommended_gain_milli_db, -2_000);
    assert_eq!(bus_report.recommendation.limiter_ceiling_milli_dbtp, -2_000);

    let gate = guard.check_export_gate();
    assert!(gate.is_err());
    if let Err(blockers) = gate {
        assert!(!blockers.is_empty());
        assert!(blockers.iter().all(|v| v.message.contains("主输出总线")));
    }
}

#[test]
fn detects_low_oversampling_and_missing_master_and_exempt_handling() {
    let profile = LoudnessTargetProfile::from_standard(LoudnessStandard::EbuR128);
    let mut guard = match ProjectLoudnessGuard::new("docu-mix", profile) {
        Ok(g) => g,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let stem = BusLoudnessMeasurement {
        bus_id: "sfx".to_owned(),
        bus_name: "音效分轨".to_owned(),
        sample_rate_hz: 48_000,
        oversampling_factor: 2,
        integrated_milli_lufs: -28_000,
        short_term_max_milli_lufs: -15_000,
        momentary_max_milli_lufs: -9_000,
        true_peak_milli_dbtp: -300,
        lra_milli_lu: 22_000,
        is_master: false,
        is_muted: false,
    };
    assert!(guard.record_bus(stem).is_ok());

    let report = guard.evaluate_project();
    assert_eq!(report.verdict, ComplianceVerdict::Blocked);
    assert!(
        report
            .global_violations
            .iter()
            .any(|v| v.code == ViolationCode::MasterBusMissing)
    );

    let sfx_report = report.bus_reports.get("sfx");
    assert!(sfx_report.is_some());
    if let Some(sr) = sfx_report {
        assert!(
            sr.violations
                .iter()
                .any(|v| v.code == ViolationCode::InsufficientOversampling)
        );
        assert!(
            sr.violations
                .iter()
                .any(|v| v.code == ViolationCode::ShortTermExceeded)
        );
        assert!(
            sr.violations
                .iter()
                .any(|v| v.code == ViolationCode::MomentaryExceeded)
        );
        assert!(
            sr.violations
                .iter()
                .any(|v| v.code == ViolationCode::LoudnessRangeExceeded)
        );
        assert!(sr.recommendation.requires_true_peak_limiting);
    }

    assert!(guard.set_exempt("sfx", true).is_ok());
    let master = sample_master_bus(-23_000, -1_500);
    assert!(guard.record_bus(master).is_ok());
    let report = guard.evaluate_project();
    assert_eq!(report.verdict, ComplianceVerdict::Compliant);
    assert!(report.exempt_buses.contains("sfx"));

    assert!(guard.set_exempt("sfx", false).is_ok());
    assert!(guard.remove_bus("sfx").is_ok());
    assert_eq!(guard.bus_count(), 1);
}

#[test]
fn muted_bus_skipped_and_profile_update_and_bus_update_work() {
    let profile = LoudnessTargetProfile::from_standard(LoudnessStandard::PodcastStereo);
    let mut guard = match ProjectLoudnessGuard::new("pod-ep1", profile) {
        Ok(g) => g,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let mut muted = sample_master_bus(-5_000, 3_000);
    muted.bus_id = "scratch".to_owned();
    muted.bus_name = "草稿轨".to_owned();
    muted.is_master = false;
    muted.is_muted = true;
    assert!(guard.record_bus(muted).is_ok());

    let master = sample_master_bus(-16_000, -1_200);
    assert!(guard.record_bus(master).is_ok());

    let report = guard.evaluate_project();
    assert_eq!(report.evaluated_buses, 1);
    assert_eq!(report.skipped_muted_buses, 1);
    assert_eq!(report.verdict, ComplianceVerdict::Compliant);

    let mono_profile = LoudnessTargetProfile::from_standard(LoudnessStandard::PodcastMono);
    assert!(guard.set_profile(mono_profile).is_ok());
    assert_eq!(guard.profile().standard, LoudnessStandard::PodcastMono);

    let updated_master = sample_master_bus(-19_000, -1_500);
    assert!(guard.update_bus(updated_master).is_ok());
    let report = guard.evaluate_project();
    assert_eq!(report.verdict, ComplianceVerdict::Compliant);
    assert!(report.summary_zh().contains("单声道播客标准"));

    let mut ghost = sample_master_bus(-19_000, -1_500);
    ghost.bus_id = "ghost".to_owned();
    assert!(matches!(
        guard.update_bus(ghost),
        Err(LoudnessGuardError::BusNotFound { .. })
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let errors = [
        LoudnessGuardError::EmptyProjectId,
        LoudnessGuardError::EmptyBusId,
        LoudnessGuardError::EmptyBusName,
        LoudnessGuardError::DuplicateBusId {
            bus_id: "b1".to_owned(),
        },
        LoudnessGuardError::BusNotFound {
            bus_id: "b2".to_owned(),
        },
        LoudnessGuardError::InvalidTargetLufs {
            value_milli_lufs: -90_000,
        },
        LoudnessGuardError::InvalidToleranceLu {
            value_milli_lu: -1_000,
        },
        LoudnessGuardError::InvalidMaxTruePeak {
            value_milli_dbtp: 1_000,
        },
        LoudnessGuardError::InvalidMaxLra {
            value_milli_lu: 50_000,
        },
        LoudnessGuardError::InvalidShortTermLimit {
            value_milli_lufs: -70_000,
        },
        LoudnessGuardError::InvalidMomentaryLimit {
            value_milli_lufs: -70_000,
        },
        LoudnessGuardError::InvalidSampleRate { sample_rate_hz: 0 },
        LoudnessGuardError::InvalidOversamplingFactor { factor: 0 },
        LoudnessGuardError::InvalidMeasurement {
            field: "真峰值".to_owned(),
            value_milli: 50_000,
        },
        LoudnessGuardError::InvalidPolicyCombination {
            reason: "测试原因".to_owned(),
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

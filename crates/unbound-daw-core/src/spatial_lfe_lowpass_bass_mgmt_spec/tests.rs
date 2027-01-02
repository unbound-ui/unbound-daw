use super::{
    BassManagementConfig, BedChannelRole, CrossoverTopology, FilterSlope, LfeStandardProfile,
    SurroundBedLayout, ValidationCode, ValidationSeverity, audit_bass_management, db_to_linear,
    default_bass_management_config, default_lfe_lowpass_spec, estimate_summed_sub_peak_db,
    linear_to_db, validate_bass_management, validate_lfe_lowpass,
};

#[test]
fn layout_metadata_and_lfe_support_match_spec() {
    assert_eq!(SurroundBedLayout::Stereo20.channel_count(), 2);
    assert!(!SurroundBedLayout::Stereo20.supports_lfe());
    assert_eq!(SurroundBedLayout::Surround51.channel_count(), 6);
    assert!(SurroundBedLayout::Surround51.supports_lfe());
    assert_eq!(SurroundBedLayout::Surround71.canonical_channels().len(), 8);
    assert_eq!(SurroundBedLayout::Atmos714.canonical_channels().len(), 12);
    assert_eq!(SurroundBedLayout::Atmos916.canonical_channels().len(), 16);
    assert!(BedChannelRole::Lfe.is_lfe());
    assert!(BedChannelRole::TopFrontLeft.is_height());
    assert!(BedChannelRole::Center.is_main_bed());
}

#[test]
fn db_and_linear_conversions_handle_edge_values() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-9);
    assert!((db_to_linear(20.0) - 10.0).abs() < 1e-9);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1e-9);
    assert!((linear_to_db(10.0) - 20.0).abs() < 1e-9);
    assert_eq!(db_to_linear(f64::NAN), 0.0);
    assert_eq!(linear_to_db(0.0), f64::NEG_INFINITY);
    assert_eq!(linear_to_db(-2.0), f64::NEG_INFINITY);
}

#[test]
fn default_51_and_714_configs_pass_validation() {
    let cfg51 = default_bass_management_config(
        SurroundBedLayout::Surround51,
        LfeStandardProfile::DolbyAtmosHome,
        48_000,
    );
    let report51 = match validate_bass_management(&cfg51) {
        Ok(report) => report,
        Err(issues) => panic_free_fail("5.1 默认配置应校验通过", &issues),
    };
    assert!(report51.is_valid());
    assert_eq!(report51.error_count(), 0);
    assert_eq!(report51.warning_count(), 0);
    assert_eq!(report51.active_redirect_channels.len(), 5);
    assert!(report51.phase_alignment_ok);

    let cfg714 = default_bass_management_config(
        SurroundBedLayout::Atmos714,
        LfeStandardProfile::ItuBs2051,
        96_000,
    );
    let report714 = audit_bass_management(&cfg714);
    assert!(report714.is_valid());
    assert_eq!(report714.active_redirect_channels.len(), 11);
}

fn panic_free_fail(label: &str, issues: &[super::ValidationIssue]) -> super::BassRoutingReport {
    assert!(issues.is_empty(), "{label}: {issues:?}");
    super::BassRoutingReport {
        layout: SurroundBedLayout::Surround51,
        active_redirect_channels: std::collections::BTreeSet::new(),
        estimated_lfe_sum_linear: 0.0,
        estimated_lfe_sum_db: f64::NEG_INFINITY,
        effective_lfe_headroom_margin_db: 0.0,
        phase_alignment_ok: false,
        issues: Vec::new(),
    }
}

#[test]
fn stereo_layout_rejects_lfe_lowpass_spec() {
    let spec = default_lfe_lowpass_spec(LfeStandardProfile::DolbyAtmosHome, 48_000);
    let issues = validate_lfe_lowpass(&spec, SurroundBedLayout::Stereo20);
    assert!(
        issues
            .iter()
            .any(|item| item.code == ValidationCode::LayoutDoesNotSupportLfe)
    );
}

#[test]
fn linkwitz_riley_and_butterworth_responses_attenuate_above_cutoff() {
    let spec = default_lfe_lowpass_spec(LfeStandardProfile::DolbyAtmosHome, 48_000);
    let at_cutoff = spec.magnitude_response_db(80.0);
    let above = spec.magnitude_response_db(160.0);
    let passband = spec.magnitude_response_db(20.0);
    assert!((at_cutoff - (-6.0206)).abs() < 0.05);
    assert!(passband > -0.2);
    assert!(above < -20.0);

    let hp_cutoff = spec.highpass_magnitude_response_db(80.0);
    assert!((hp_cutoff - (-6.0206)).abs() < 0.05);
    assert!(spec.highpass_magnitude_response_db(20.0) < -20.0);

    let mut bw = spec;
    bw.topology = CrossoverTopology::Butterworth;
    assert!((bw.magnitude_response_db(80.0) - (-3.0103)).abs() < 0.05);
}

#[test]
fn invalid_cutoff_sample_rate_and_mismatch_report_errors() {
    let mut spec = default_lfe_lowpass_spec(LfeStandardProfile::DolbyCinema, 44_100);
    spec.sample_rate_hz = 32_000;
    spec.cutoff_hz = 160.0;
    spec.highpass_cutoff_hz = 80.0;
    spec.gain_db = 18.0;
    spec.bypass = true;

    let issues = validate_lfe_lowpass(&spec, SurroundBedLayout::Surround51);
    let codes: std::collections::BTreeSet<ValidationCode> = issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&ValidationCode::InvalidSampleRate));
    assert!(codes.contains(&ValidationCode::CutoffOutOfRange));
    assert!(codes.contains(&ValidationCode::HighpassCutoffMismatch));
    assert!(codes.contains(&ValidationCode::LfeGainOutOfBounds));
    assert!(codes.contains(&ValidationCode::BypassedLowpassOnLfe));
    assert!(codes.contains(&ValidationCode::CutoffProfileMismatch));
}

#[test]
fn lfe_self_redirection_and_missing_highpass_fail_validation() {
    let mut cfg = default_bass_management_config(
        SurroundBedLayout::Surround51,
        LfeStandardProfile::DolbyAtmosHome,
        48_000,
    );
    if let Some(lfe) = cfg.routes.get_mut(&BedChannelRole::Lfe) {
        lfe.redirect_to_sub = true;
    }
    if let Some(front_left) = cfg.routes.get_mut(&BedChannelRole::FrontLeft) {
        front_left.highpass_enabled = false;
        front_left.main_path_gain_db = 0.0;
        front_left.bass_send_gain_db = 0.0;
    }

    let report = audit_bass_management(&cfg);
    assert!(!report.is_valid());
    let codes: std::collections::BTreeSet<ValidationCode> =
        report.issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&ValidationCode::LfeSelfRedirectionForbidden));
    assert!(codes.contains(&ValidationCode::RedirectionWithoutHighpass));
    assert!(codes.contains(&ValidationCode::DoubleBassSumRisk));
}

#[test]
fn subwoofer_alignment_limits_and_limiter_warning_work() {
    let mut cfg = default_bass_management_config(
        SurroundBedLayout::Surround51,
        LfeStandardProfile::DolbyAtmosHome,
        48_000,
    );
    cfg.subwoofer.trim_db = 15.0;
    cfg.subwoofer.delay_ms = 120.0;
    cfg.subwoofer.max_headroom_dbfs = 0.5;
    cfg.subwoofer.lfe_in_band_boost_db = 8.0;
    cfg.subwoofer.limiter_enabled = false;
    cfg.lfe_lowpass.slope = FilterSlope::Order12DbOct;
    cfg.lfe_lowpass.topology = CrossoverTopology::LinkwitzRiley;

    let report = audit_bass_management(&cfg);
    assert!(!report.phase_alignment_ok);
    let codes: std::collections::BTreeSet<ValidationCode> =
        report.issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&ValidationCode::SubTrimOutOfBounds));
    assert!(codes.contains(&ValidationCode::SubDelayOutOfRange));
    assert!(codes.contains(&ValidationCode::SubHeadroomUnsafe));
    assert!(codes.contains(&ValidationCode::MissingLimiterForHighBoost));
    assert!(codes.contains(&ValidationCode::Lr2PolarityWarning));
    assert!(codes.contains(&ValidationCode::SummedPeakHeadroomExceeded));
}

#[test]
fn disabled_subwoofer_with_active_routes_is_rejected() {
    let mut cfg = default_bass_management_config(
        SurroundBedLayout::Surround51,
        LfeStandardProfile::DtsHdMaster,
        48_000,
    );
    cfg.subwoofer.enabled = false;

    let (linear, db) = estimate_summed_sub_peak_db(&cfg);
    assert_eq!(linear, 0.0);
    assert_eq!(db, f64::NEG_INFINITY);

    let err_issues = match validate_bass_management(&cfg) {
        Ok(_) => Vec::new(),
        Err(issues) => issues,
    };
    assert!(
        err_issues
            .iter()
            .any(|i| i.code == ValidationCode::SubDisabledWithActiveRoutes)
    );
}

#[test]
fn delay_mismatch_and_invalid_channel_are_reported() {
    let mut cfg: BassManagementConfig = default_bass_management_config(
        SurroundBedLayout::Surround51,
        LfeStandardProfile::DolbyAtmosHome,
        48_000,
    );
    cfg.subwoofer.delay_ms = 10.0;
    if let Some(center) = cfg.routes.get_mut(&BedChannelRole::Center) {
        center.sub_delay_compensation_ms = 0.0;
    }
    cfg.routes.insert(
        BedChannelRole::RearLeft,
        super::ChannelBassRoute {
            source: BedChannelRole::RearLeft,
            redirect_to_sub: false,
            bass_send_gain_db: 0.0,
            highpass_enabled: false,
            main_path_gain_db: 0.0,
            sub_delay_compensation_ms: 0.0,
        },
    );

    let report = audit_bass_management(&cfg);
    assert!(!report.is_valid());
    assert!(
        report
            .warnings()
            .iter()
            .any(|i| i.code == ValidationCode::DelayCompensationMismatch)
    );
    assert!(
        report
            .errors()
            .iter()
            .any(|i| i.code == ValidationCode::InvalidChannelForLayout)
    );
    assert!(
        report
            .issues
            .iter()
            .all(|i| i.severity == ValidationSeverity::Error
                || i.severity == ValidationSeverity::Warning)
    );
}

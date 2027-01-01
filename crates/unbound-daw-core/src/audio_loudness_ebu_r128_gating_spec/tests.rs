use super::*;

#[test]
fn default_config_frames_and_overlap() -> Result<(), R128GatingError> {
    let config = GatingSpecConfig::default_48k();
    assert_eq!(config.momentary_block_frames()?, 19_200);
    assert_eq!(config.short_term_block_frames()?, 144_000);
    assert_eq!(config.hop_frames()?, 4_800);
    assert_eq!(config.momentary_overlap_frames()?, 14_400);
    assert_eq!(config.short_term_overlap_frames()?, 139_200);
    Ok(())
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut bad_rate = GatingSpecConfig::default_48k();
    bad_rate.sample_rate_hz = 4_000;
    assert!(matches!(
        bad_rate.validate(),
        Err(R128GatingError::InvalidSampleRate { rate_hz: 4_000 })
    ));

    let mut bad_hop = GatingSpecConfig::default_48k();
    bad_hop.hop_ms = 500;
    assert!(matches!(
        bad_hop.validate(),
        Err(R128GatingError::InvalidHopMs {
            hop_ms: 500,
            momentary_window_ms: 400
        })
    ));

    let mut bad_pct = GatingSpecConfig::default_48k();
    bad_pct.lra_low_percentile = 0.95;
    bad_pct.lra_high_percentile = 0.10;
    assert!(matches!(
        bad_pct.validate(),
        Err(R128GatingError::InvalidPercentileRange { .. })
    ));
}

#[test]
fn energy_and_lufs_round_trip() -> Result<(), R128GatingError> {
    let target = -23.0;
    let energy = lufs_to_energy(target)?;
    let restored = energy_to_lufs(energy)?;
    assert!((restored - target).abs() < 1e-12);
    assert_eq!(energy_to_lufs(0.0)?, f64::NEG_INFINITY);
    assert_eq!(lufs_to_energy(f64::NEG_INFINITY)?, 0.0);
    assert!(energy_to_lufs(-0.5).is_err());
    assert!(lufs_to_energy(f64::NAN).is_err());
    assert!(lufs_to_energy(f64::INFINITY).is_err());
    assert_eq!(normalize_zero(-0.0).to_bits(), 0.0_f64.to_bits());
    Ok(())
}

#[test]
fn channel_weights_match_surround_spec() -> Result<(), R128GatingError> {
    assert_eq!(ChannelLayout::Mono.channel_count(), 1);
    assert_eq!(ChannelLayout::Stereo.channel_count(), 2);
    assert_eq!(ChannelLayout::Surround51.channel_count(), 6);
    assert_eq!(ChannelLayout::Surround71.channel_count(), 8);

    let energy_51 =
        compute_weighted_block_energy(&[1.0, 1.0, 0.0, 5.0, 1.0, 1.0], &ChannelLayout::Surround51)?;
    let expected = 1.0 + 1.0 + 1.4125375446227544 * 2.0;
    assert!((energy_51 - expected).abs() < 1e-12);

    let mismatch = compute_weighted_block_energy(&[1.0, 1.0], &ChannelLayout::Surround51);
    assert!(matches!(
        mismatch,
        Err(R128GatingError::ChannelCountMismatch {
            expected: 6,
            actual: 2
        })
    ));

    let empty = ChannelLayout::Custom(Vec::new()).weights();
    assert!(matches!(empty, Err(R128GatingError::EmptyChannelLayout)));
    Ok(())
}

#[test]
fn integrated_loudness_two_stage_gating_filters_quiet_blocks() -> Result<(), R128GatingError> {
    let config = GatingSpecConfig::default_48k();
    let energies = [
        0.0,
        lufs_to_energy(-75.0)?,
        lufs_to_energy(-40.0)?,
        lufs_to_energy(-23.0)?,
        lufs_to_energy(-23.0)?,
        lufs_to_energy(-23.0)?,
    ];
    let report = compute_integrated_loudness(&energies, &config)?;
    assert!(!report.is_silence);
    assert_eq!(report.total_blocks, 6);
    assert_eq!(report.abs_gated_blocks, 4);
    assert_eq!(report.abs_rejected_blocks, 2);
    assert_eq!(report.rel_gated_blocks, 3);
    assert_eq!(report.rel_rejected_blocks, 1);
    assert!((report.integrated_lufs - (-23.0)).abs() < 1e-12);

    let report_again = compute_integrated_loudness(&energies, &config)?;
    assert_eq!(report.digest, report_again.digest);
    Ok(())
}

#[test]
fn integrated_loudness_all_silence() -> Result<(), R128GatingError> {
    let config = GatingSpecConfig::default_48k();
    let energies = [0.0, lufs_to_energy(-80.0)?, lufs_to_energy(-70.0)?];
    let report = compute_integrated_loudness(&energies, &config)?;
    assert!(report.is_silence);
    assert_eq!(report.abs_gated_blocks, 0);
    assert_eq!(report.abs_rejected_blocks, 3);
    assert_eq!(report.integrated_lufs, f64::NEG_INFINITY);
    Ok(())
}

#[test]
fn loudness_range_percentiles_and_relative_gate() -> Result<(), R128GatingError> {
    let config = GatingSpecConfig::default_48k();
    let mut energies = vec![lufs_to_energy(-80.0)?, lufs_to_energy(-55.0)?];
    for value in -30..=-11 {
        energies.push(lufs_to_energy(value as f64)?);
    }
    let report = compute_loudness_range(&energies, &config)?;
    assert!(!report.is_silence);
    assert_eq!(report.total_blocks, 22);
    assert_eq!(report.abs_gated_blocks, 21);
    assert_eq!(report.rel_gated_blocks, 20);
    assert_eq!(report.rel_rejected_blocks, 1);
    assert!((report.low_percentile_lufs - (-28.1)).abs() < 1e-9);
    assert!((report.high_percentile_lufs - (-11.95)).abs() < 1e-9);
    assert!((report.lra_lu - 16.15).abs() < 1e-9);
    Ok(())
}

#[test]
fn compliance_evaluation_covers_pass_warning_and_fail() -> Result<(), R128GatingError> {
    let config = GatingSpecConfig::default_48k();
    let pass_energies = [lufs_to_energy(-23.0)?; 4];
    let pass_int = compute_integrated_loudness(&pass_energies, &config)?;
    let pass_lra = compute_loudness_range(&pass_energies, &config)?;
    let pass_report =
        evaluate_r128_compliance(&R128BroadcastProfile::EbuR128, &pass_int, &pass_lra, -1.5)?;
    assert_eq!(pass_report.overall_status, ComplianceStatus::Compliant);
    assert!((pass_report.true_peak_headroom_db - 0.5).abs() < 1e-12);
    assert_eq!(pass_report.recommended_gain_db, 0.0);

    let loud_energies = [lufs_to_energy(-18.0)?; 4];
    let loud_int = compute_integrated_loudness(&loud_energies, &config)?;
    let fail_report =
        evaluate_r128_compliance(&R128BroadcastProfile::EbuR128, &loud_int, &pass_lra, -0.2)?;
    assert_eq!(fail_report.overall_status, ComplianceStatus::NonCompliant);
    assert!((fail_report.loudness_delta_lu - 5.0).abs() < 1e-12);
    assert!((fail_report.recommended_gain_db - (-5.0)).abs() < 1e-12);
    assert!(
        fail_report
            .findings
            .iter()
            .any(|f| f.code == "INTEGRATED_OUT_OF_RANGE")
    );
    assert!(
        fail_report
            .findings
            .iter()
            .any(|f| f.code == "TRUE_PEAK_EXCEEDED")
    );

    let silence_int = compute_integrated_loudness(&[0.0], &config)?;
    let silence_lra = compute_loudness_range(&[0.0], &config)?;
    let warn_report = evaluate_r128_compliance(
        &R128BroadcastProfile::EbuR128,
        &silence_int,
        &silence_lra,
        -12.0,
    )?;
    assert_eq!(warn_report.overall_status, ComplianceStatus::Warning);
    assert_eq!(warn_report.recommended_gain_db, 0.0);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = R128GatingError::EmptyBlockSeries;
    let msg = err.to_string();
    assert!(msg.contains("不能为空"));
    assert!(R128BroadcastProfile::EbuR128.label_zh().contains("广播"));
    assert_eq!(ComplianceStatus::Compliant.label_zh(), "达标");
    assert_eq!(ChannelRole::Lfe.label_zh(), "低频效果");
}

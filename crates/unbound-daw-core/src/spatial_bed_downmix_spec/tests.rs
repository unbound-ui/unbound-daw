use super::*;

#[test]
fn layout_metadata_matches_spec() {
    let layouts = [
        (BedLayoutKind::Stereo20, 2, false, false, None),
        (BedLayoutKind::Surround51, 6, false, false, Some(3)),
        (BedLayoutKind::Atmos712, 10, true, false, Some(3)),
        (BedLayoutKind::Atmos714, 12, true, false, Some(3)),
        (BedLayoutKind::Atmos914, 14, true, true, Some(3)),
        (BedLayoutKind::Atmos916, 16, true, true, Some(3)),
    ];
    for (layout, count, has_height, has_wide, lfe_idx) in layouts {
        assert_eq!(layout.channel_count(), count);
        assert_eq!(layout.channels().len(), count);
        assert_eq!(layout.has_height_layer(), has_height);
        assert_eq!(layout.has_wide_layer(), has_wide);
        assert_eq!(layout.lfe_channel_index(), lfe_idx);
        assert!(!layout.label_zh().is_empty());
    }
    assert_eq!(MAX_BED_CHANNELS, BedLayoutKind::Atmos916.channel_count());
    assert_eq!(STEREO_CHANNEL_COUNT, 2);
}

#[test]
fn channel_helpers_and_mirror_pairs_are_consistent() {
    for &ch in BedLayoutKind::Atmos916.channels() {
        assert!(!ch.code().is_empty());
        assert!(!ch.label_zh().is_empty());
        if let Some(mirror) = ch.mirror_pair() {
            assert_eq!(mirror.mirror_pair(), Some(ch));
            assert_ne!(mirror, ch);
        } else {
            assert!(ch.is_center() || ch.is_lfe());
        }
    }
    assert!(BedChannelId::Ltf.is_height());
    assert!(BedChannelId::Rtm.is_height());
    assert!(BedChannelId::Ltr.is_height());
    assert!(!BedChannelId::L.is_height());
    assert!(BedChannelId::C.is_center());
    assert!(BedChannelId::Lfe.is_lfe());
}

#[test]
fn build_all_layouts_and_standards_validate_cleanly() -> Result<(), DownmixSpecError> {
    let standards = [
        DownmixStandard::ItuBs775LoRo,
        DownmixStandard::DolbyAtmosLoRo,
        DownmixStandard::DolbyProLogicLtRt,
        DownmixStandard::BroadcastEbuR128,
        DownmixStandard::MonoSafeCheck,
    ];
    let layouts = [
        BedLayoutKind::Stereo20,
        BedLayoutKind::Surround51,
        BedLayoutKind::Atmos712,
        BedLayoutKind::Atmos714,
        BedLayoutKind::Atmos914,
        BedLayoutKind::Atmos916,
    ];
    for layout in layouts {
        for standard in standards {
            let spec = build_standard_matrix(layout, standard)?;
            spec.validate()?;
            assert_eq!(spec.schema_version, SPEC_SCHEMA_VERSION);
            assert!(!standard.label_zh().is_empty());
            assert_eq!(
                standard.is_phase_shifted(),
                standard == DownmixStandard::DolbyProLogicLtRt
            );
            assert!(validate_matrix_symmetry(&spec, 1e-12)?);
            let fp_a = spec.fingerprint_fnv1a_64();
            let fp_b = build_standard_matrix(layout, standard)?.fingerprint_fnv1a_64();
            assert_eq!(fp_a, fp_b);
        }
    }
    Ok(())
}

#[test]
fn itu_bs775_51_fold_frame_and_block() -> Result<(), DownmixSpecError> {
    let spec = build_standard_matrix(BedLayoutKind::Surround51, DownmixStandard::ItuBs775LoRo)?;
    let frame = [0.5, 0.25, 1.0, 1.0, 0.4, 0.0];
    let stereo = spec.fold_frame(&frame)?;
    let expected_l = 0.5 + INV_SQRT2 * 1.0 + INV_SQRT2 * 0.4;
    let expected_r = 0.25 + INV_SQRT2 * 1.0;
    assert!((stereo[0] - expected_l).abs() < 1e-12);
    assert!((stereo[1] - expected_r).abs() < 1e-12);

    let frames: [&[f64]; 2] = [&frame, &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0]];
    let mut out_l = [0.0; 2];
    let mut out_r = [0.0; 2];
    let count = spec.fold_block(&frames, &mut out_l, &mut out_r)?;
    assert_eq!(count, 2);
    assert!((out_l[0] - expected_l).abs() < 1e-12);
    assert!((out_r[0] - expected_r).abs() < 1e-12);
    assert_eq!(out_l[1], 0.0);
    assert_eq!(out_r[1], 0.0);
    Ok(())
}

#[test]
fn normalization_modes_behave_as_contracted() -> Result<(), DownmixSpecError> {
    let peak_safe = DownmixMatrixSpec::build(
        BedLayoutKind::Atmos916,
        DownmixStandard::DolbyAtmosLoRo,
        LfeFoldMode::Mute,
        NormalizationMode::PeakSafe,
    )?;
    assert!(peak_safe.worst_case_peak_left() <= MAX_TRUE_PEAK_HEADROOM_LINEAR + 1e-12);
    assert!(peak_safe.worst_case_peak_right() <= MAX_TRUE_PEAK_HEADROOM_LINEAR + 1e-12);

    let energy_norm = DownmixMatrixSpec::build(
        BedLayoutKind::Atmos714,
        DownmixStandard::BroadcastEbuR128,
        LfeFoldMode::Mute,
        NormalizationMode::EnergyPreserving,
    )?;
    let total_power = energy_norm.total_power_left() + energy_norm.total_power_right();
    assert!((total_power - 2.0 * UNITY_GAIN).abs() < 1e-12);
    Ok(())
}

#[test]
fn phase_validation_detects_pass_warning_and_fail() -> Result<(), DownmixSpecError> {
    let atmos = build_standard_matrix(BedLayoutKind::Atmos714, DownmixStandard::DolbyAtmosLoRo)?;
    let report = validate_matrix_phase(&atmos)?;
    assert_eq!(report.status, PhaseCheckStatus::Pass);
    assert_eq!(report.status.label_zh(), "通过");
    assert!(!report.has_lfe_phase_hazard);
    assert!(!report.has_center_polarity_mismatch);
    assert!(!report.has_cancellation_risk);
    assert!(!report.summary_zh.is_empty());

    let lfe_warn = DownmixMatrixSpec::build(
        BedLayoutKind::Surround51,
        DownmixStandard::ItuBs775LoRo,
        LfeFoldMode::AttenuatedMinus10Db,
        NormalizationMode::None,
    )?;
    let lfe_report = validate_matrix_phase(&lfe_warn)?;
    assert_eq!(lfe_report.status, PhaseCheckStatus::Warning);
    assert_eq!(lfe_report.status.label_zh(), "警告");
    assert!(lfe_report.has_lfe_phase_hazard);

    let mut bad_center =
        build_standard_matrix(BedLayoutKind::Surround51, DownmixStandard::ItuBs775LoRo)?;
    if let Some(center) = bad_center.entries.get_mut(&BedChannelId::C) {
        center.right_phase = PhasePolarity::Inverted;
    }
    let fail_report = validate_matrix_phase(&bad_center)?;
    assert_eq!(fail_report.status, PhaseCheckStatus::Fail);
    assert_eq!(fail_report.status.label_zh(), "不通过");
    assert!(fail_report.has_center_polarity_mismatch);
    assert!(fail_report.has_cancellation_risk);
    assert!(
        fail_report
            .phase_cancellation_channels
            .contains(&BedChannelId::C)
    );

    let ltrt = build_standard_matrix(
        BedLayoutKind::Surround51,
        DownmixStandard::DolbyProLogicLtRt,
    )?;
    let ltrt_report = validate_matrix_phase(&ltrt)?;
    assert!(
        ltrt_report
            .phase_cancellation_channels
            .contains(&BedChannelId::Lss)
    );
    assert!(!ltrt_report.phase_cancellation_channels.is_empty());
    assert_eq!(ltrt.mono_sum_gain_for(BedChannelId::L), UNITY_GAIN);
    assert_eq!(ltrt.mono_sum_gain_for(BedChannelId::Ltr), 0.0);
    assert_eq!(PhasePolarity::InPhase.label_zh(), "同相 (0°)");
    assert_eq!(PhasePolarity::Inverted.label_zh(), "反相 (180°)");
    assert_eq!(PhasePolarity::QuadraturePos90.label_zh(), "正交 (+90°)");
    assert_eq!(PhasePolarity::QuadratureNeg90.label_zh(), "正交 (-90°)");
    Ok(())
}

#[test]
fn signal_fold_audit_detects_in_phase_and_anti_phase() -> Result<(), DownmixSpecError> {
    let in_l = [0.5, -0.5, 0.25, -0.25];
    let in_r = [0.5, -0.5, 0.25, -0.25];
    let pass_audit = audit_folded_stereo_signal(&in_l, &in_r, 0.0)?;
    assert_eq!(pass_audit.frame_count, 4);
    assert_eq!(pass_audit.status, PhaseCheckStatus::Pass);
    assert!((pass_audit.correlation - 1.0).abs() < 1e-12);
    assert!(pass_audit.mono_cancellation_db.abs() < 1e-12);
    assert!((pass_audit.stereo_rms_left - pass_audit.stereo_rms_right).abs() < 1e-12);
    assert!((pass_audit.stereo_peak_left - 0.5).abs() < 1e-12);
    assert!((pass_audit.stereo_peak_right - 0.5).abs() < 1e-12);
    assert!(pass_audit.mono_rms > 0.0);

    let out_r = [-0.5, 0.5, -0.25, 0.25];
    let fail_audit = audit_folded_stereo_signal(&in_l, &out_r, 0.0)?;
    assert_eq!(fail_audit.status, PhaseCheckStatus::Fail);
    assert!((fail_audit.correlation + 1.0).abs() < 1e-12);
    assert_eq!(fail_audit.mono_cancellation_db, -120.0);
    Ok(())
}

#[test]
fn error_paths_return_simplified_chinese_messages() {
    let lfe_err = DownmixMatrixSpec::build(
        BedLayoutKind::Surround51,
        DownmixStandard::ItuBs775LoRo,
        LfeFoldMode::Custom { gain_linear: 1.5 },
        NormalizationMode::None,
    );
    assert!(matches!(
        lfe_err,
        Err(DownmixSpecError::LfeSafetyViolation { .. })
    ));
    if let Err(err) = lfe_err {
        assert!(err.to_string().contains("低频效果声道"));
    }

    let ok_spec = build_standard_matrix(BedLayoutKind::Stereo20, DownmixStandard::ItuBs775LoRo);
    assert!(ok_spec.is_ok());
    if let Ok(spec) = ok_spec {
        assert!(matches!(
            spec.fold_frame(&[0.1]),
            Err(DownmixSpecError::ChannelCountMismatch { .. })
        ));
        assert!(matches!(
            spec.fold_frame(&[f64::NAN, 0.0]),
            Err(DownmixSpecError::NonFiniteAudioSample { .. })
        ));
        let mut tiny_l = [0.0; 0];
        let mut tiny_r = [0.0; 1];
        let frames: [&[f64]; 1] = [&[0.0, 0.0]];
        assert!(matches!(
            spec.fold_block(&frames, &mut tiny_l, &mut tiny_r),
            Err(DownmixSpecError::OutputBufferTooSmall { .. })
        ));
        assert!(matches!(
            validate_matrix_symmetry(&spec, -0.1),
            Err(DownmixSpecError::InvalidTolerance { .. })
        ));
        let mut broken = spec.clone();
        broken.entries.remove(&BedChannelId::R);
        assert!(matches!(
            broken.validate(),
            Err(DownmixSpecError::MissingChannelEntry { .. })
        ));
        let mut extra = spec.clone();
        extra.entries.insert(
            BedChannelId::Lfe,
            ChannelFoldCoeff::new(
                BedChannelId::Lfe,
                0.0,
                0.0,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
        );
        assert!(matches!(
            extra.validate(),
            Err(DownmixSpecError::UnexpectedChannelForLayout { .. })
        ));
        let mut non_finite = spec.clone();
        if let Some(left_entry) = non_finite.entries.get_mut(&BedChannelId::L) {
            left_entry.left_gain = f64::INFINITY;
        }
        assert!(matches!(
            non_finite.validate(),
            Err(DownmixSpecError::NonFiniteCoefficient { .. })
        ));
        let mut out_of_range = spec.clone();
        if let Some(left_entry) = out_of_range.entries.get_mut(&BedChannelId::L) {
            left_entry.left_gain = MAX_MATRIX_COEFFICIENT_ABS + 1.0;
        }
        assert!(matches!(
            out_of_range.validate(),
            Err(DownmixSpecError::CoefficientOutOfRange { .. })
        ));
        let mut zero_spec = spec;
        for coeff in zero_spec.entries.values_mut() {
            coeff.left_gain = 0.0;
            coeff.right_gain = 0.0;
        }
        assert!(matches!(
            zero_spec.validate(),
            Err(DownmixSpecError::ZeroEnergyMatrix)
        ));
    }

    assert!(matches!(
        audit_folded_stereo_signal(&[0.0], &[0.0, 0.0], 0.0),
        Err(DownmixSpecError::MismatchedStereoBufferLength { .. })
    ));
    assert!(matches!(
        audit_folded_stereo_signal(&[], &[], 0.0),
        Err(DownmixSpecError::EmptyAudioSignal)
    ));
}

#[test]
fn denormal_and_negative_zero_are_flushed() {
    assert_eq!(flush_denormal(1e-25), 0.0);
    assert_eq!(flush_denormal(-1e-25), 0.0);
    assert_eq!(normalize_zero(-0.0).to_bits(), 0.0_f64.to_bits());
    let coeff = ChannelFoldCoeff::new(
        BedChannelId::L,
        -0.0,
        1e-30,
        PhasePolarity::InPhase,
        PhasePolarity::InPhase,
    );
    assert_eq!(coeff.effective_left().to_bits(), 0.0_f64.to_bits());
    assert_eq!(coeff.effective_right().to_bits(), 0.0_f64.to_bits());
}

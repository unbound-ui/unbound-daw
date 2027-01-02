use super::{
    BallisticsCoeffs, BallisticsProfile, CalibrationPreset, ChannelLinkMode, ChannelMeterState,
    MeterScaleSpec, MeterStandard, MeterZone, MeteringSpecError, MixerMeterBank,
    ReferenceCalibrationSpec, RmsScaleConvention, ScalePoint, bbc_ppm_to_dbfs, dbfs_to_bbc_ppm,
    dbfs_to_dbu, dbfs_to_ebu_ppm, dbfs_to_linear, dbfs_to_spl_dbc, dbfs_to_vu, dbu_to_dbfs,
    dbu_to_dbv, dbv_to_dbu, diff_bank_snapshots, ebu_ppm_to_dbfs, generate_sine_tone,
    linear_to_dbfs, rms_to_dbfs, run_ballistics_compliance_audit, vu_to_dbfs,
};

#[test]
fn test_presets_validation_and_unit_conversions() {
    let standards = [
        MeterStandard::VuAnsiC165,
        MeterStandard::PpmTypeIDin45406,
        MeterStandard::PpmTypeINordicN9,
        MeterStandard::PpmTypeIIaBbc,
        MeterStandard::PpmTypeIIbEbu,
        MeterStandard::DigitalSamplePeak,
        MeterStandard::ItuBs1770TruePeak,
        MeterStandard::KSystem12,
        MeterStandard::KSystem14,
        MeterStandard::KSystem20,
    ];
    for std_kind in standards {
        let profile = BallisticsProfile::preset(std_kind);
        assert!(profile.validate().is_ok());
        assert!(profile.return_rate_db_per_sec() > 0.0);
        assert!(!std_kind.label_zh().is_empty());
        assert!(!profile.detector.label_zh().is_empty());
        let scale = MeterScaleSpec::preset(std_kind);
        assert!(scale.validate().is_ok());
        let coeffs = BallisticsCoeffs::compute(&profile, 48000);
        assert!(coeffs.is_ok());
    }

    let presets = [
        CalibrationPreset::EbuR68Plus4Dbu,
        CalibrationPreset::EbuR68ZeroDbu,
        CalibrationPreset::SmpteRp155,
        CalibrationPreset::K20Film,
        CalibrationPreset::K14Music,
        CalibrationPreset::K12Broadcast,
        CalibrationPreset::ConsumerMinus10Dbv,
    ];
    for preset in presets {
        let cal = ReferenceCalibrationSpec::preset(preset);
        assert!(cal.validate().is_ok());
        assert!(!preset.label_zh().is_empty());
    }

    let ebu = ReferenceCalibrationSpec::preset(CalibrationPreset::EbuR68Plus4Dbu);
    assert!((ebu.digital_headroom_db() - 18.0).abs() < 1e-9);
    assert!((ebu.analog_clipping_dbu() - 22.0).abs() < 1e-9);
    assert!((dbfs_to_vu(-18.0, &ebu) - 0.0).abs() < 1e-9);
    assert!((vu_to_dbfs(0.0, &ebu) - (-18.0)).abs() < 1e-9);
    assert!((dbfs_to_dbu(-18.0, &ebu) - 4.0).abs() < 1e-9);
    assert!((dbu_to_dbfs(4.0, &ebu) - (-18.0)).abs() < 1e-9);
    assert!((dbv_to_dbu(dbu_to_dbv(4.0)) - 4.0).abs() < 1e-9);
    assert!((dbfs_to_bbc_ppm(-18.0, &ebu) - 4.0).abs() < 1e-9);
    assert!((bbc_ppm_to_dbfs(6.0, &ebu) - (-10.0)).abs() < 1e-9);
    assert!((dbfs_to_ebu_ppm(-9.0, &ebu) - 9.0).abs() < 1e-9);
    assert!((ebu_ppm_to_dbfs(9.0, &ebu) - (-9.0)).abs() < 1e-9);
    assert!((dbfs_to_spl_dbc(-18.0, &ebu) - 79.0).abs() < 1e-9);

    let amp = dbfs_to_linear(-6.0);
    assert!((linear_to_dbfs(amp) - (-6.0)).abs() < 1e-6);
    let sine_rms = core::f64::consts::FRAC_1_SQRT_2;
    assert!(rms_to_dbfs(sine_rms, RmsScaleConvention::Aes17Sine).abs() < 1e-6);
    assert!((rms_to_dbfs(sine_rms, RmsScaleConvention::SquareWaveRaw) - (-3.0103)).abs() < 1e-3);
}

#[test]
fn test_scale_mapping_monotonicity_and_bounds() {
    let vu_scale = MeterScaleSpec::preset(MeterStandard::VuAnsiC165);
    assert!((vu_scale.map_db_to_normalized(-20.0) - 0.0).abs() < 1e-9);
    assert!((vu_scale.map_db_to_normalized(-99.0) - 0.0).abs() < 1e-9);
    assert!((vu_scale.map_db_to_normalized(0.0) - 0.75).abs() < 1e-9);
    assert!((vu_scale.map_db_to_normalized(3.0) - 1.0).abs() < 1e-9);
    assert!((vu_scale.map_db_to_normalized(12.0) - 1.0).abs() < 1e-9);

    let bbc_scale = MeterScaleSpec::preset(MeterStandard::PpmTypeIIaBbc);
    assert!((bbc_scale.map_db_to_normalized(0.0) - 0.5).abs() < 1e-9);
    assert!(bbc_scale.map_db_to_normalized(4.0) > bbc_scale.map_db_to_normalized(0.0));

    let bad_scale = MeterScaleSpec {
        standard: MeterStandard::VuAnsiC165,
        points: vec![
            ScalePoint {
                level_db: 0.0,
                normalized_pos: 0.5,
                label: "0".to_string(),
            },
            ScalePoint {
                level_db: -5.0,
                normalized_pos: 0.8,
                label: "-5".to_string(),
            },
        ],
    };
    assert!(bad_scale.validate().is_err());
}

#[test]
fn test_vu_and_ppm_compliance_audits() {
    let cal_ebu = ReferenceCalibrationSpec::preset(CalibrationPreset::EbuR68Plus4Dbu);
    let cal_smpte = ReferenceCalibrationSpec::preset(CalibrationPreset::SmpteRp155);

    let vu_audit = run_ballistics_compliance_audit(
        BallisticsProfile::preset(MeterStandard::VuAnsiC165),
        cal_smpte,
        48000,
    );
    assert!(vu_audit.is_ok());
    if let Ok(report) = vu_audit {
        assert!(report.all_passed());
        assert_eq!(report.compliance_score_bps, 10000);
        let summary = report.render_summary_zh();
        assert!(summary.contains("表头弹道与校准审计报告"));
        assert!(summary.contains("通过"));
    }

    let din_audit = run_ballistics_compliance_audit(
        BallisticsProfile::preset(MeterStandard::PpmTypeIDin45406),
        cal_ebu,
        48000,
    );
    assert!(din_audit.is_ok());
    if let Ok(report) = din_audit {
        assert!(report.all_passed());
        assert_eq!(report.compliance_score_bps, 10000);
    }

    let bbc_audit = run_ballistics_compliance_audit(
        BallisticsProfile::preset(MeterStandard::PpmTypeIIaBbc),
        cal_ebu,
        48000,
    );
    assert!(bbc_audit.is_ok());
    if let Ok(report) = bbc_audit {
        assert!(report.all_passed());
        assert_eq!(report.compliance_score_bps, 10000);
    }

    let k14_audit = run_ballistics_compliance_audit(
        BallisticsProfile::preset(MeterStandard::KSystem14),
        ReferenceCalibrationSpec::preset(CalibrationPreset::K14Music),
        48000,
    );
    assert!(k14_audit.is_ok());
    if let Ok(report) = k14_audit {
        assert!(report.all_passed());
    }
}

#[test]
fn test_true_peak_intersample_detection_and_clip_latch() {
    let cal = ReferenceCalibrationSpec::preset(CalibrationPreset::EbuR68Plus4Dbu);
    let profile = BallisticsProfile::preset(MeterStandard::ItuBs1770TruePeak);
    let meter_res = ChannelMeterState::new(profile, cal, 48000);
    assert!(meter_res.is_ok());
    if let Ok(mut meter) = meter_res {
        let isp_tone = generate_sine_tone(48000, 12000.0, 0.0, 20.0, core::f64::consts::FRAC_PI_4);
        assert!(isp_tone.is_ok());
        if let Ok(samples) = isp_tone {
            let max_sample = samples.iter().map(|s| s.abs()).fold(0.0_f64, f64::max);
            assert!(max_sample <= 0.72);
            let reading = meter.process_block(&samples);
            assert!(reading.is_ok());
            if let Ok(r) = reading {
                assert!(r.true_peak_dbtp > -0.5);
                assert!(r.clip_latched);
                assert!(r.clip_event_count >= 1);
                assert_eq!(r.zone, MeterZone::OverloadClip);
            }
            meter.reset_clip_and_hold();
            assert!(!meter.reading().clip_latched);
        }
    }
}

#[test]
fn test_mixer_meter_bank_link_modes_snapshot_and_diff() {
    let cal = ReferenceCalibrationSpec::preset(CalibrationPreset::EbuR68Plus4Dbu);
    let bank_res = MixerMeterBank::new(48000, cal);
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        assert!(
            bank.register_strip(
                "bus_master",
                "主总线立体声",
                BallisticsProfile::preset(MeterStandard::PpmTypeIIbEbu),
                None,
                ChannelLinkMode::MaxLinked,
                2,
            )
            .is_ok()
        );
        assert!(
            bank.register_strip(
                "bus_ms",
                "母带中侧监听",
                BallisticsProfile::preset(MeterStandard::DigitalSamplePeak),
                None,
                ChannelLinkMode::MidSide,
                2,
            )
            .is_ok()
        );
        assert!(
            bank.register_strip(
                "bus_rms",
                "伴奏能量合成",
                BallisticsProfile::preset(MeterStandard::KSystem14),
                Some(ReferenceCalibrationSpec::preset(
                    CalibrationPreset::K14Music
                )),
                ChannelLinkMode::RmsPowerSummed,
                2,
            )
            .is_ok()
        );

        let snap_before = bank.capture_snapshot(1);
        assert!(snap_before.verify_integrity().is_ok());

        let tone_l = generate_sine_tone(48000, 1000.0, -18.0, 50.0, 0.0);
        let tone_r = generate_sine_tone(48000, 1000.0, -18.0, 50.0, 0.0);
        assert!(tone_l.is_ok() && tone_r.is_ok());
        if let (Ok(l), Ok(r)) = (tone_l, tone_r) {
            let ms_res = bank.process_strip_block("bus_ms", &[&l, &r]);
            assert!(ms_res.is_ok());
            if let Ok(ms_summary) = ms_res {
                assert!(ms_summary.per_channel[0].dbfs > -16.0);
                assert!(ms_summary.per_channel[1].dbfs < -100.0);
            }

            let hot = generate_sine_tone(48000, 1000.0, 0.0, 20.0, 0.0);
            assert!(hot.is_ok());
            if let Ok(hot_buf) = hot {
                let master_res = bank.process_strip_block("bus_master", &[&hot_buf, &hot_buf]);
                assert!(master_res.is_ok());
                if let Ok(master_summary) = master_res {
                    assert!(master_summary.any_clip_latched);
                    assert_eq!(master_summary.worst_zone, MeterZone::OverloadClip);
                }
            }
        }

        let snap_after = bank.capture_snapshot(2);
        assert!(snap_after.verify_integrity().is_ok());
        let diff_res = diff_bank_snapshots(&snap_before, &snap_after);
        assert!(diff_res.is_ok());
        if let Ok(diff) = diff_res {
            assert!(diff.added_channels.is_empty());
            assert!(diff.removed_channels.is_empty());
            assert_eq!(diff.changed_strips.len(), 2);
        }

        let mut tampered = snap_after.clone();
        tampered.revision = 99;
        let verify_err = tampered.verify_integrity();
        assert!(matches!(
            verify_err,
            Err(MeteringSpecError::ChecksumMismatch { .. })
        ));

        bank.reset_all_clips();
        if let Ok(after_reset) = bank.strip_summary("bus_master") {
            assert!(!after_reset.any_clip_latched);
        }
    }
}

#[test]
fn test_chinese_error_messages_and_boundary_guards() {
    let bad_sr = MixerMeterBank::new(
        1000,
        ReferenceCalibrationSpec::preset(CalibrationPreset::EbuR68Plus4Dbu),
    );
    assert!(bad_sr.is_err());
    if let Err(err) = bad_sr {
        assert!(err.to_string().contains("采样率配置无效"));
    }

    let mut bad_cal = ReferenceCalibrationSpec::preset(CalibrationPreset::EbuR68Plus4Dbu);
    bad_cal.zero_ref_dbfs = f64::NAN;
    let nan_err = bad_cal.validate();
    assert!(nan_err.is_err());
    if let Err(err) = nan_err {
        assert!(err.to_string().contains("非有限浮点数值"));
    }

    let mut bad_profile = BallisticsProfile::preset(MeterStandard::VuAnsiC165);
    bad_profile.scale_min_db = 10.0;
    bad_profile.scale_max_db = 5.0;
    let scale_err = bad_profile.validate();
    assert!(scale_err.is_err());
    if let Err(err) = scale_err {
        assert!(err.to_string().contains("表头弹道规范非法"));
    }

    let meter_res = ChannelMeterState::new(
        BallisticsProfile::preset(MeterStandard::DigitalSamplePeak),
        ReferenceCalibrationSpec::preset(CalibrationPreset::EbuR68Plus4Dbu),
        48000,
    );
    assert!(meter_res.is_ok());
    if let Ok(mut meter) = meter_res {
        let empty_err = meter.process_block(&[]);
        assert!(empty_err.is_err());
        if let Err(err) = empty_err {
            assert!(err.to_string().contains("输入音频采样块为空"));
        }
        let inf_err = meter.process_sample(f64::INFINITY);
        assert!(inf_err.is_err());
        if let Err(err) = inf_err {
            assert!(err.to_string().contains("非有限浮点数值"));
        }
    }

    if let Ok(mut bank) = MixerMeterBank::new(
        48000,
        ReferenceCalibrationSpec::preset(CalibrationPreset::EbuR68Plus4Dbu),
    ) {
        let ms_mono = bank.register_strip(
            "mono_ms",
            "错误中侧通道",
            BallisticsProfile::preset(MeterStandard::VuAnsiC165),
            None,
            ChannelLinkMode::MidSide,
            1,
        );
        assert!(ms_mono.is_err());
        if let Err(err) = ms_mono {
            assert!(err.to_string().contains("仅支持 2 声道立体声"));
        }

        assert!(
            bank.register_strip(
                "ch1",
                "人声轨",
                BallisticsProfile::preset(MeterStandard::VuAnsiC165),
                None,
                ChannelLinkMode::Independent,
                1,
            )
            .is_ok()
        );
        let dup = bank.register_strip(
            "ch1",
            "重复人声轨",
            BallisticsProfile::preset(MeterStandard::VuAnsiC165),
            None,
            ChannelLinkMode::Independent,
            1,
        );
        assert!(dup.is_err());
        if let Err(err) = dup {
            assert!(err.to_string().contains("禁止重复注册"));
        }

        let missing = bank.remove_strip("non_existent");
        assert!(missing.is_err());
        if let Err(err) = missing {
            assert!(err.to_string().contains("未找到指定的调音台表头通道"));
        }
    }
}

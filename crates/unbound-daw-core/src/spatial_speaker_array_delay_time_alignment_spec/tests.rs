use super::{
    AcousticEnvironment, AlignmentError, AlignmentReferenceMode, ArrayLayoutPreset,
    FractionalDelayBudget, ListeningPoint, SpeakerArrayCalibrationSpec, SpeakerChannelDescriptor,
    SpeakerPosition, SpeakerRole, SphericalCoord, SplCalibrationConfig, SubwooferPhaseConfig,
    SweetSpotSpec, SymmetryAuditThresholds, Vec3, WarningCategory, build_preset_template,
    calibrate_speaker_array, compute_config_fingerprint_fnv1a64, default_atmospheric_pressure_kpa,
    default_lfe_inband_offset_db, default_reference_spl_cinema_db,
    default_reference_spl_nearfield_db, default_relative_humidity_percent,
    default_subwoofer_crossover_hz, default_temperature_celsius, fnv1a64_offset_basis,
    fnv1a64_prime,
};

fn build_asymmetric_51_spec() -> SpeakerArrayCalibrationSpec {
    let speakers = vec![
        SpeakerChannelDescriptor {
            channel_id: String::from("L"),
            role: SpeakerRole::Left,
            position: SpeakerPosition::Cartesian(Vec3 {
                x_m: -1.5,
                y_m: 2.6,
                z_m: 0.0,
            }),
            is_lfe: false,
            nominal_sensitivity_db_spl: 88.0,
            measured_spl_db: 79.0,
            polarity_inverted: false,
            intrinsic_latency_ms: 0.0,
        },
        SpeakerChannelDescriptor {
            channel_id: String::from("R"),
            role: SpeakerRole::Right,
            position: SpeakerPosition::Cartesian(Vec3 {
                x_m: 1.8,
                y_m: 2.9,
                z_m: 0.0,
            }),
            is_lfe: false,
            nominal_sensitivity_db_spl: 88.0,
            measured_spl_db: 77.0,
            polarity_inverted: false,
            intrinsic_latency_ms: 0.0,
        },
        SpeakerChannelDescriptor {
            channel_id: String::from("C"),
            role: SpeakerRole::Center,
            position: SpeakerPosition::Cartesian(Vec3 {
                x_m: 0.0,
                y_m: 2.5,
                z_m: 0.0,
            }),
            is_lfe: false,
            nominal_sensitivity_db_spl: 88.0,
            measured_spl_db: 80.5,
            polarity_inverted: false,
            intrinsic_latency_ms: 0.0,
        },
        SpeakerChannelDescriptor {
            channel_id: String::from("LFE"),
            role: SpeakerRole::Lfe,
            position: SpeakerPosition::Cartesian(Vec3 {
                x_m: 0.5,
                y_m: 2.2,
                z_m: -0.3,
            }),
            is_lfe: true,
            nominal_sensitivity_db_spl: 90.0,
            measured_spl_db: 89.0,
            polarity_inverted: false,
            intrinsic_latency_ms: 0.0,
        },
        SpeakerChannelDescriptor {
            channel_id: String::from("LS"),
            role: SpeakerRole::LeftSurround,
            position: SpeakerPosition::SphericalRelativeToOrigin(SphericalCoord {
                azimuth_deg: -110.0,
                elevation_deg: 0.0,
                distance_m: 2.4,
            }),
            is_lfe: false,
            nominal_sensitivity_db_spl: 87.0,
            measured_spl_db: 79.0,
            polarity_inverted: false,
            intrinsic_latency_ms: 0.0,
        },
        SpeakerChannelDescriptor {
            channel_id: String::from("RS"),
            role: SpeakerRole::RightSurround,
            position: SpeakerPosition::SphericalRelativeToOrigin(SphericalCoord {
                azimuth_deg: 110.0,
                elevation_deg: 0.0,
                distance_m: 2.4,
            }),
            is_lfe: false,
            nominal_sensitivity_db_spl: 87.0,
            measured_spl_db: 79.0,
            polarity_inverted: false,
            intrinsic_latency_ms: 0.0,
        },
    ];

    SpeakerArrayCalibrationSpec {
        layout_preset: ArrayLayoutPreset::Surround51,
        sweet_spot: SweetSpotSpec::Single(Vec3::origin()),
        environment: AcousticEnvironment::standard(),
        sample_rate_hz: 48_000,
        reference_mode: AlignmentReferenceMode::AllSpeakers,
        delay_budget: FractionalDelayBudget::standard(),
        subwoofer_phase: SubwooferPhaseConfig::standard(),
        spl_config: SplCalibrationConfig::nearfield_79db(),
        symmetry_thresholds: SymmetryAuditThresholds::standard(),
        speakers,
    }
}

#[test]
fn test_asymmetric_51_time_alignment_and_farthest_zero_ms_invariant() {
    let spec = build_asymmetric_51_spec();
    let report = match calibrate_speaker_array(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "预期 5.1 校准成功，实际报错：{}", err);
            return;
        }
    };

    assert_eq!(report.reference_channel_id, "R");
    let ref_ch = match report.channel_results.get("R") {
        Some(ch) => ch,
        None => {
            assert!(false, "缺少基准通道结果");
            return;
        }
    };
    assert!((ref_ch.alignment_delay_ms - 0.0).abs() <= 1e-12);
    assert!((ref_ch.alignment_delay_us - 0.0).abs() <= 1e-12);
    assert_eq!(ref_ch.integer_delay_samples, 0);
    assert!((ref_ch.fractional_delay_samples - 0.0).abs() <= 1e-12);

    for ch in report.channel_results.values() {
        assert!(ch.alignment_delay_ms >= 0.0);
        let reconstructed_toa = ch.total_toa_ms + ch.alignment_delay_ms;
        assert!((reconstructed_toa - report.reference_max_toa_ms).abs() < 1e-6);
        let expected_samples = ch.alignment_delay_ms * 48.0;
        assert!((ch.total_delay_samples - expected_samples).abs() < 1e-6);
        assert!(ch.fractional_delay_samples >= 0.0 && ch.fractional_delay_samples < 1.0);
    }

    let sym_lr = report
        .symmetry_audits
        .iter()
        .find(|a| a.left_role == SpeakerRole::Left && a.right_role == SpeakerRole::Right);
    assert!(sym_lr.is_some());
    if let Some(pair) = sym_lr {
        assert!(!pair.within_tolerance);
        assert!(pair.distance_delta_m > 0.3);
        assert!((pair.spl_delta_db - 2.0).abs() < 1e-6);
    }
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.category == WarningCategory::SymmetryDeviation)
    );
}

#[test]
fn test_atmos_714_asymmetric_weighted_sweet_spot_and_fingerprint_determinism() {
    let mut speakers = match build_preset_template(ArrayLayoutPreset::Atmos714, 3.0, 85.0) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "构建 7.1.4 模板失败：{}", err);
            return;
        }
    };
    if let Some(ltf) = speakers
        .iter_mut()
        .find(|s| s.role == SpeakerRole::LeftTopFront)
    {
        ltf.position = SpeakerPosition::SphericalRelativeToOrigin(SphericalCoord {
            azimuth_deg: -45.0,
            elevation_deg: 45.0,
            distance_m: 3.6,
        });
    }

    let sweet_spot = SweetSpotSpec::WeightedMultiPoint(vec![
        ListeningPoint {
            id: String::from("主混音位"),
            position: Vec3 {
                x_m: 0.0,
                y_m: 0.0,
                z_m: 0.0,
            },
            weight: 3.0,
        },
        ListeningPoint {
            id: String::from("副审听位"),
            position: Vec3 {
                x_m: 0.4,
                y_m: -0.4,
                z_m: 0.0,
            },
            weight: 1.0,
        },
    ]);

    let spec_a = SpeakerArrayCalibrationSpec {
        layout_preset: ArrayLayoutPreset::Atmos714,
        sweet_spot: sweet_spot.clone(),
        environment: AcousticEnvironment {
            temperature_celsius: 23.5,
            relative_humidity_percent: 60.0,
            atmospheric_pressure_kpa: 101.325,
        },
        sample_rate_hz: 96_000,
        reference_mode: AlignmentReferenceMode::MainSpeakersOnly,
        delay_budget: FractionalDelayBudget::standard(),
        subwoofer_phase: SubwooferPhaseConfig::standard(),
        spl_config: SplCalibrationConfig::cinema_85db(),
        symmetry_thresholds: SymmetryAuditThresholds::standard(),
        speakers: speakers.clone(),
    };

    let mut reversed_speakers = speakers;
    reversed_speakers.reverse();
    let spec_b = SpeakerArrayCalibrationSpec {
        speakers: reversed_speakers,
        ..spec_a.clone()
    };

    let report_a = match calibrate_speaker_array(&spec_a) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "7.1.4 校准 A 失败：{}", err);
            return;
        }
    };
    let report_b = match calibrate_speaker_array(&spec_b) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "7.1.4 校准 B 失败：{}", err);
            return;
        }
    };

    assert_eq!(report_a.channel_results.len(), 12);
    assert!((report_a.effective_sweet_spot.x_m - 0.1).abs() < 1e-9);
    assert!((report_a.effective_sweet_spot.y_m - (-0.1)).abs() < 1e-9);
    assert!(report_a.listening_zone_radius_m > 0.4);
    assert!(report_a.speed_of_sound_mps > 345.0 && report_a.speed_of_sound_mps < 347.5);
    assert_eq!(
        report_a.config_fingerprint_fnv1a64,
        report_b.config_fingerprint_fnv1a64
    );
    assert_eq!(
        report_a.config_fingerprint_hex,
        report_b.config_fingerprint_hex
    );
    assert_eq!(
        compute_config_fingerprint_fnv1a64(&spec_a),
        report_a.config_fingerprint_fnv1a64
    );
    assert_eq!(report_a.config_fingerprint_hex.len(), 16);

    let ref_item = report_a.channel_results.get(&report_a.reference_channel_id);
    assert!(ref_item.is_some());
    if let Some(ch) = ref_item {
        assert!((ch.alignment_delay_ms - 0.0).abs() <= 1e-12);
        assert!(!ch.is_lfe);
    }
}

#[test]
fn test_spl_trim_clamping_and_headroom_warnings() {
    let mut spec = build_asymmetric_51_spec();
    spec.spl_config = SplCalibrationConfig {
        target_reference_spl_db: 85.0,
        lfe_inband_offset_db: 10.0,
        max_safe_boost_db: 6.0,
        max_safe_cut_db: -12.0,
        nominal_headroom_db: 20.0,
        min_safe_headroom_db: 16.0,
    };
    if let Some(ch_l) = spec.speakers.iter_mut().find(|s| s.channel_id == "L") {
        ch_l.measured_spl_db = 75.0;
    }
    if let Some(ch_c) = spec.speakers.iter_mut().find(|s| s.channel_id == "C") {
        ch_c.measured_spl_db = 100.0;
    }

    let report = match calibrate_speaker_array(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "声压级配平测试失败：{}", err);
            return;
        }
    };

    if let Some(ch_l) = report.channel_results.get("L") {
        assert!((ch_l.raw_spl_trim_db - 10.0).abs() < 1e-6);
        assert!((ch_l.applied_spl_trim_db - 6.0).abs() < 1e-6);
        assert!(ch_l.boost_clamped);
        assert!(ch_l.headroom_warning);
        assert!((ch_l.projected_spl_db - 81.0).abs() < 1e-6);
        assert!((ch_l.remaining_headroom_db - 14.0).abs() < 1e-6);
    } else {
        assert!(false, "缺少 L 通道结果");
    }

    if let Some(ch_c) = report.channel_results.get("C") {
        assert!((ch_c.raw_spl_trim_db - (-15.0)).abs() < 1e-6);
        assert!((ch_c.applied_spl_trim_db - (-12.0)).abs() < 1e-6);
        assert!(ch_c.cut_clamped);
        assert!(!ch_c.headroom_warning);
    } else {
        assert!(false, "缺少 C 通道结果");
    }

    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.category == WarningCategory::SplBoostClamped && w.channel_id == "L")
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.category == WarningCategory::SplCutClamped && w.channel_id == "C")
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.category == WarningCategory::ClippingHeadroomRisk && w.channel_id == "L")
    );
}

#[test]
fn test_subwoofer_crossover_phase_inversion_recommendation() {
    let mut spec = build_asymmetric_51_spec();
    let speed = match spec.environment.speed_of_sound_mps() {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "声速计算失败：{}", err);
            return;
        }
    };
    let half_wavelength_80hz_m = speed / (2.0 * 80.0);

    for spk in &mut spec.speakers {
        if spk.is_lfe {
            spk.position = SpeakerPosition::Cartesian(Vec3 {
                x_m: 0.0,
                y_m: 4.0 - half_wavelength_80hz_m,
                z_m: 0.0,
            });
            spk.polarity_inverted = false;
        } else if spk.role == SpeakerRole::Right {
            spk.position = SpeakerPosition::Cartesian(Vec3 {
                x_m: 0.0,
                y_m: 4.0,
                z_m: 0.0,
            });
        }
    }

    let report = match calibrate_speaker_array(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "低音炮相位校准失败：{}", err);
            return;
        }
    };

    let sub = match report.subwoofer_phase_results.get("LFE") {
        Some(s) => s,
        None => {
            assert!(false, "缺少 LFE 相位对齐结果");
            return;
        }
    };
    assert!(sub.recommend_polarity_invert);
    assert!(sub.initial_phase_diff_deg.abs() > 170.0);
    assert!(sub.optimal_invert_polarity);
    assert!(sub.optimal_fine_delay_ms <= 0.1);
    assert!(sub.residual_phase_error_deg < 2.0);
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.category == WarningCategory::SubwooferPolarityInversionRecommended)
    );
}

#[test]
fn test_presets_custom_3d_and_constants() {
    assert!((default_reference_spl_nearfield_db() - 79.0).abs() < 1e-9);
    assert!((default_reference_spl_cinema_db() - 85.0).abs() < 1e-9);
    assert!((default_lfe_inband_offset_db() - 10.0).abs() < 1e-9);
    assert!((default_subwoofer_crossover_hz() - 80.0).abs() < 1e-9);
    assert!((default_temperature_celsius() - 20.0).abs() < 1e-9);
    assert!((default_relative_humidity_percent() - 50.0).abs() < 1e-9);
    assert!((default_atmospheric_pressure_kpa() - 101.325).abs() < 1e-9);
    assert_eq!(fnv1a64_offset_basis(), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a64_prime(), 0x0000_0100_0000_01b3);

    for preset in [
        ArrayLayoutPreset::Stereo,
        ArrayLayoutPreset::Surround51,
        ArrayLayoutPreset::Surround71,
        ArrayLayoutPreset::Atmos714,
        ArrayLayoutPreset::Atmos916,
        ArrayLayoutPreset::Custom3d,
    ] {
        let speakers = match build_preset_template(preset, 2.5, 79.0) {
            Ok(s) => s,
            Err(err) => {
                assert!(false, "预设 {:?} 模板失败：{}", preset, err);
                return;
            }
        };
        let spec = SpeakerArrayCalibrationSpec {
            layout_preset: preset,
            sweet_spot: SweetSpotSpec::Single(Vec3::origin()),
            environment: AcousticEnvironment::standard(),
            sample_rate_hz: 48_000,
            reference_mode: AlignmentReferenceMode::AllSpeakers,
            delay_budget: FractionalDelayBudget::standard(),
            subwoofer_phase: SubwooferPhaseConfig::standard(),
            spl_config: SplCalibrationConfig::nearfield_79db(),
            symmetry_thresholds: SymmetryAuditThresholds::standard(),
            speakers,
        };
        let report = match calibrate_speaker_array(&spec) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "预设 {:?} 校准失败：{}", preset, err);
                return;
            }
        };
        assert_eq!(report.layout_preset, preset);
        for audit in &report.symmetry_audits {
            assert!(audit.within_tolerance);
        }
    }

    let custom_spec = SpeakerArrayCalibrationSpec {
        layout_preset: ArrayLayoutPreset::Custom3d,
        sweet_spot: SweetSpotSpec::Single(Vec3::origin()),
        environment: AcousticEnvironment::standard(),
        sample_rate_hz: 48_000,
        reference_mode: AlignmentReferenceMode::AllSpeakers,
        delay_budget: FractionalDelayBudget {
            max_total_delay_ms: 2.0,
            max_integer_samples: 96,
            allpass_order: 1,
            min_fractional_threshold_samples: 0.01,
            max_residual_phase_error_deg: 0.1,
            fail_on_budget_exceeded: false,
        },
        subwoofer_phase: SubwooferPhaseConfig::standard(),
        spl_config: SplCalibrationConfig::nearfield_79db(),
        symmetry_thresholds: SymmetryAuditThresholds::standard(),
        speakers: vec![
            SpeakerChannelDescriptor {
                channel_id: String::from("FRONT_CUSTOM"),
                role: SpeakerRole::Custom(String::from("前场顶置")),
                position: SpeakerPosition::Cartesian(Vec3 {
                    x_m: 0.0,
                    y_m: 1.0,
                    z_m: 0.5,
                }),
                is_lfe: false,
                nominal_sensitivity_db_spl: 88.0,
                measured_spl_db: 79.0,
                polarity_inverted: false,
                intrinsic_latency_ms: 0.0,
            },
            SpeakerChannelDescriptor {
                channel_id: String::from("FAR_CUSTOM"),
                role: SpeakerRole::Custom(String::from("远场补声")),
                position: SpeakerPosition::Cartesian(Vec3 {
                    x_m: 0.0,
                    y_m: 5.0,
                    z_m: 0.5,
                }),
                is_lfe: false,
                nominal_sensitivity_db_spl: 88.0,
                measured_spl_db: 79.0,
                polarity_inverted: false,
                intrinsic_latency_ms: 0.0,
            },
        ],
    };
    let custom_report = match calibrate_speaker_array(&custom_spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "自定义 3D 校准失败：{}", err);
            return;
        }
    };
    assert!(
        custom_report
            .warnings
            .iter()
            .any(|w| w.category == WarningCategory::DelayBudgetOverflow)
    );
    assert!(
        custom_report
            .warnings
            .iter()
            .any(|w| w.category == WarningCategory::FractionalPhaseError)
    );
}

#[test]
fn test_invalid_inputs_return_chinese_errors() {
    fn assert_zh_err<T>(res: Result<T, AlignmentError>, keyword: &str) {
        match res {
            Ok(_) => assert!(false, "预期返回包含「{}」的中文错误", keyword),
            Err(err) => {
                let msg = err.to_string();
                assert!(
                    msg.contains(keyword),
                    "错误信息未包含「{}」：{}",
                    keyword,
                    msg
                );
                assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
            }
        }
    }

    let mut bad_sr = build_asymmetric_51_spec();
    bad_sr.sample_rate_hz = 1000;
    assert_zh_err(calibrate_speaker_array(&bad_sr), "采样率");

    let mut bad_temp = build_asymmetric_51_spec();
    bad_temp.environment.temperature_celsius = 120.0;
    assert_zh_err(calibrate_speaker_array(&bad_temp), "环境温度");

    let mut bad_hum = build_asymmetric_51_spec();
    bad_hum.environment.relative_humidity_percent = 150.0;
    assert_zh_err(calibrate_speaker_array(&bad_hum), "相对湿度");

    let mut bad_press = build_asymmetric_51_spec();
    bad_press.environment.atmospheric_pressure_kpa = 20.0;
    assert_zh_err(calibrate_speaker_array(&bad_press), "大气压强");

    let mut empty_pts = build_asymmetric_51_spec();
    empty_pts.sweet_spot = SweetSpotSpec::WeightedMultiPoint(Vec::new());
    assert_zh_err(calibrate_speaker_array(&empty_pts), "多听音点");

    let mut bad_weight = build_asymmetric_51_spec();
    bad_weight.sweet_spot = SweetSpotSpec::WeightedMultiPoint(vec![ListeningPoint {
        id: String::from("P1"),
        position: Vec3::origin(),
        weight: 0.0,
    }]);
    assert_zh_err(calibrate_speaker_array(&bad_weight), "权重");

    let mut at_sweet_spot = build_asymmetric_51_spec();
    at_sweet_spot.speakers[0].position = SpeakerPosition::Cartesian(Vec3::origin());
    assert_zh_err(calibrate_speaker_array(&at_sweet_spot), "重合");

    let mut dup_id = build_asymmetric_51_spec();
    dup_id.speakers[1].channel_id = String::from("L");
    assert_zh_err(calibrate_speaker_array(&dup_id), "重复的扬声器通道标识");

    let mut lfe_mismatch = build_asymmetric_51_spec();
    lfe_mismatch.speakers[0].is_lfe = true;
    assert_zh_err(calibrate_speaker_array(&lfe_mismatch), "低音炮角色");

    let mut missing_role = build_asymmetric_51_spec();
    missing_role.speakers.pop();
    assert_zh_err(calibrate_speaker_array(&missing_role), "至少需要");

    let mut strict_budget = build_asymmetric_51_spec();
    strict_budget.delay_budget.max_total_delay_ms = 0.2;
    strict_budget.delay_budget.fail_on_budget_exceeded = true;
    assert_zh_err(calibrate_speaker_array(&strict_budget), "超过最大允许预算");

    let mut bad_sub = build_asymmetric_51_spec();
    bad_sub.subwoofer_phase.crossover_hz = 500.0;
    assert_zh_err(calibrate_speaker_array(&bad_sub), "分频点频率");

    let mut bad_spl = build_asymmetric_51_spec();
    bad_spl.spl_config.target_reference_spl_db = 140.0;
    assert_zh_err(calibrate_speaker_array(&bad_spl), "目标参考声压级");

    let mut bad_sym = build_asymmetric_51_spec();
    bad_sym.symmetry_thresholds.max_distance_delta_m = -1.0;
    assert_zh_err(calibrate_speaker_array(&bad_sym), "距离偏差");

    assert_zh_err(
        build_preset_template(ArrayLayoutPreset::Stereo, -1.0, 79.0).map(|_| ()),
        "距离必须为正",
    );
}

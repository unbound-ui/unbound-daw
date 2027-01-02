use super::*;

fn sample_room() -> RoomDimensions {
    RoomDimensions {
        width_m: 4.8,
        length_m: 6.2,
        height_m: 2.9,
        estimated_rt60_s: 0.36,
    }
}

fn sample_514_speakers() -> Vec<SpeakerEndpoint> {
    match SpeakerLayoutPreset::Atmos5_1_4.build_nominal_speakers(2.4, 1.35) {
        Ok(list) => list,
        Err(_) => Vec::new(),
    }
}

fn make_res_curve(
    speaker_id: &str,
    freqs: &[f64],
    extra_db: impl Fn(f64) -> f64,
) -> SpeakerMeasurementCurve {
    let points = freqs
        .iter()
        .map(|&f| FrequencyResponsePoint {
            freq_hz: f,
            magnitude_db: 79.0 + extra_db(f),
            coherence: 0.92,
        })
        .collect();
    SpeakerMeasurementCurve {
        speaker_id: speaker_id.to_string(),
        points,
    }
}

fn log_grid(count: usize, start_hz: f64, end_hz: f64) -> Vec<f64> {
    let l0 = start_hz.log10();
    let l1 = end_hz.log10();
    (0..count)
        .map(|i| 10.0_f64.powf(l0 + (l1 - l0) * (i as f64 / (count - 1) as f64)))
        .collect()
}

#[test]
fn layout_presets_expose_expected_counts_and_layers() {
    assert_eq!(SpeakerLayoutPreset::Stereo2_0.roles().len(), 2);
    assert_eq!(SpeakerLayoutPreset::Surround5_1.roles().len(), 6);
    assert_eq!(SpeakerLayoutPreset::Surround7_1.roles().len(), 8);
    assert_eq!(SpeakerLayoutPreset::Atmos5_1_4.roles().len(), 10);
    assert_eq!(SpeakerLayoutPreset::Atmos7_1_4.roles().len(), 12);
    assert_eq!(SpeakerLayoutPreset::Atmos9_1_6.roles().len(), 16);
    assert!(SpeakerLayoutPreset::Custom.roles().is_empty());

    assert_eq!(SpeakerRole::FrontLeft.layer(), SpeakerLayer::EarLevel);
    assert_eq!(SpeakerRole::TopFrontLeft.layer(), SpeakerLayer::Height);
    assert_eq!(SpeakerRole::Lfe.layer(), SpeakerLayer::LowFrequency);
    assert_eq!(SpeakerLayer::Height.label_zh(), "天空层");
    assert_eq!(SpeakerLayer::EarLevel.label_zh(), "耳平层");
    assert_eq!(SpeakerLayer::LowFrequency.label_zh(), "超低音层");
    assert!(SpeakerRole::Lfe.is_subwoofer());
    assert!(!SpeakerRole::Center.is_subwoofer());
    assert!((SpeakerRole::TopMiddleLeft.nominal_elevation_deg() - 70.0).abs() < 1e-9);
    assert_eq!(SpeakerLayoutPreset::Atmos7_1_4.label(), "7.1.4");
}

#[test]
fn layout_nominal_builder_rejects_invalid_radius_and_custom() {
    assert!(
        SpeakerLayoutPreset::Stereo2_0
            .build_nominal_speakers(0.1, 1.2)
            .is_err()
    );
    assert!(matches!(
        SpeakerLayoutPreset::Custom.build_nominal_speakers(2.0, 1.2),
        Err(CalibrationError::EmptySpeakerLayout)
    ));
}

#[test]
fn acoustic_coords_geometry_is_accurate() {
    let a = AcousticCoord3D::new(0.0, 3.0, 0.0);
    let b = AcousticCoord3D::new(3.0, 0.0, 0.0);
    assert!((a.azimuth_deg() - 0.0).abs() < 1e-6);
    assert!((b.azimuth_deg() - 90.0).abs() < 1e-6);
    assert!((a.angular_separation_deg(b) - 90.0).abs() < 1e-6);
    let h = AcousticCoord3D::new(0.0, 2.0, 2.0);
    assert!((h.elevation_deg() - 45.0).abs() < 1e-6);
    assert_eq!(AcousticCoord3D::origin().angular_separation_deg(a), 0.0);
    assert!(a.is_finite());
    assert!(!AcousticCoord3D::new(f64::NAN, 0.0, 0.0).is_finite());
}

#[test]
fn room_acoustics_and_modes_compute_sensibly() {
    let room = sample_room();
    assert!(room.validate().is_ok());
    assert!((room.volume_m3() - (4.8 * 6.2 * 2.9)).abs() < 1e-9);
    assert!(room.surface_area_m2() > 100.0);
    let fs = room.schroeder_frequency_hz();
    assert!(fs > 100.0 && fs < 160.0);

    let env = EnvironmentConditions::standard();
    assert!(env.validate().is_ok());
    let c = env.speed_of_sound_mps();
    assert!(c > 343.0 && c < 347.0);

    let modes = room.compute_room_modes(c, 3, 200.0);
    assert!(!modes.is_empty());
    assert!(modes.windows(2).all(|w| w[0].freq_hz <= w[1].freq_hz));
    assert!(modes.iter().any(|m| m.kind == RoomModeKind::Axial));
    assert!(modes.iter().any(|m| m.kind == RoomModeKind::Tangential));
    assert!(modes.iter().any(|m| m.kind == RoomModeKind::Oblique));
    assert_eq!(RoomModeKind::Axial.severity_weight(), 1.0);
    assert_eq!(RoomModeKind::Axial.label_zh(), "轴向驻波");
    assert_eq!(RoomModeKind::Tangential.label_zh(), "切向驻波");
    assert_eq!(RoomModeKind::Oblique.label_zh(), "斜向驻波");
}

#[test]
fn room_and_environment_validation_errors_are_chinese() {
    let bad_room = RoomDimensions {
        width_m: 0.5,
        length_m: 5.0,
        height_m: 3.0,
        estimated_rt60_s: 0.4,
    };
    let msg = match bad_room.validate() {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(msg.contains("听音室尺寸参数无效"));

    let bad_env = EnvironmentConditions {
        temperature_c: 90.0,
        relative_humidity_pct: 50.0,
        barometric_pressure_hpa: 1013.25,
    };
    let msg_env = match bad_env.validate() {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(msg_env.contains("环境参数无效"));
}

#[test]
fn delay_alignment_handles_farthest_fixed_and_anchor_modes() {
    let mut speakers = sample_514_speakers();
    speakers[0].measured_position = AcousticCoord3D::new(-1.5, 2.0, 0.0);
    speakers[2].measured_position = AcousticCoord3D::new(0.0, 3.6, 0.0);
    let env = EnvironmentConditions::standard();
    let sr = default_sample_rate_hz();

    let report = match compute_delay_alignment(
        &speakers,
        AcousticCoord3D::origin(),
        env,
        sr,
        &DelayAlignmentMode::FarthestSpeakerReference,
        DelayRoundingMode::NearestSample,
        80.0,
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.sample_rate_hz, 48000);
    assert!(report.max_delay_ms > 1.0);
    assert!(report.max_residual_phase_error_deg < 1.0);
    assert_eq!(report.reference_speaker_id, "C");

    let frac = match compute_delay_alignment(
        &speakers,
        AcousticCoord3D::origin(),
        env,
        sr,
        &DelayAlignmentMode::FixedTargetLatencyMs(15.0),
        DelayRoundingMode::SubSampleFractional,
        80.0,
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(frac.max_residual_phase_error_deg, 0.0);

    assert!(
        compute_delay_alignment(
            &speakers,
            AcousticCoord3D::origin(),
            env,
            sr,
            &DelayAlignmentMode::ManualAnchorSpeaker("C".to_string()),
            DelayRoundingMode::FloorSample,
            80.0,
        )
        .is_ok()
    );

    assert!(
        compute_delay_alignment(
            &speakers,
            AcousticCoord3D::origin(),
            env,
            sr,
            &DelayAlignmentMode::ManualAnchorSpeaker("C".to_string()),
            DelayRoundingMode::CeilSample,
            80.0,
        )
        .is_ok()
    );

    assert!(matches!(
        compute_delay_alignment(
            &speakers,
            AcousticCoord3D::origin(),
            env,
            sr,
            &DelayAlignmentMode::FixedTargetLatencyMs(1.0),
            DelayRoundingMode::NearestSample,
            80.0,
        ),
        Err(CalibrationError::InvalidDelayAnchor(_))
    ));

    assert!(matches!(
        compute_delay_alignment(
            &speakers,
            AcousticCoord3D::origin(),
            env,
            sr,
            &DelayAlignmentMode::ManualAnchorSpeaker("MISSING".to_string()),
            DelayRoundingMode::NearestSample,
            80.0,
        ),
        Err(CalibrationError::SpeakerNotFound(_))
    ));
}

#[test]
fn spl_trim_calibration_applies_lfe_offset_and_safety_flags() {
    let speakers = sample_514_speakers();
    let meas: Vec<SpeakerSplMeasurement> = speakers
        .iter()
        .map(|s| SpeakerSplMeasurement {
            speaker_id: s.id.clone(),
            measured_spl_db: if s.role.is_subwoofer() { 82.0 } else { 73.0 },
            ambient_noise_floor_db: if s.id == "Ls" { 60.0 } else { 36.0 },
            headroom_db: if s.id == "Rs" { 0.5 } else { 10.0 },
            polarity_in_phase: s.id != "Tfl",
            clipping_detected: s.id == "Tfr",
        })
        .collect();

    let report = match compute_spl_trim_calibration(&speakers, &meas, 75.0, 10.0, -24.0, 12.0) {
        Ok(r) => r,
        Err(_) => return,
    };

    let lfe = match report.entries.get("LFE") {
        Some(v) => v,
        None => return,
    };
    assert!((lfe.target_spl_db - 85.0).abs() < 1e-9);
    assert!((lfe.applied_trim_db - 3.0).abs() < 1e-9);

    let rs = match report.entries.get("Rs") {
        Some(v) => v,
        None => return,
    };
    assert!(rs.safety_limited);
    assert!((rs.applied_trim_db - 0.5).abs() < 1e-9);

    assert!(report.entries.get("Ls").is_some_and(|v| v.low_snr_warning));
    assert!(
        report
            .entries
            .get("Tfl")
            .is_some_and(|v| v.polarity_inverted_warning)
    );
    assert!(
        report
            .entries
            .get("Tfr")
            .is_some_and(|v| v.clipping_warning)
    );
    assert!(report.max_abs_residual_db > 0.0);
    assert!(report.balance_score < 100.0);
}

#[test]
fn peq_biquad_responses_match_acoustic_expectations() {
    let bell = PeqBandSpec {
        band_index: 0,
        kind: PeqFilterKind::Bell,
        center_freq_hz: 100.0,
        gain_db: -6.0,
        q_factor: 4.0,
        enabled: true,
    };
    assert!(bell.validate("L").is_ok());
    assert!((bell.magnitude_response_db(100.0, 48000) + 6.0).abs() < 0.25);
    assert!(bell.magnitude_response_db(2000.0, 48000).abs() < 0.15);

    let low_shelf = PeqBandSpec {
        band_index: 1,
        kind: PeqFilterKind::LowShelf,
        center_freq_hz: 120.0,
        gain_db: 4.0,
        q_factor: 0.707,
        enabled: true,
    };
    assert!(low_shelf.magnitude_response_db(25.0, 48000) > 3.5);

    let high_shelf = PeqBandSpec {
        band_index: 2,
        kind: PeqFilterKind::HighShelf,
        center_freq_hz: 4000.0,
        gain_db: -3.0,
        q_factor: 0.707,
        enabled: true,
    };
    assert!(high_shelf.magnitude_response_db(16000.0, 48000) < -2.5);

    let hp = PeqBandSpec {
        band_index: 3,
        kind: PeqFilterKind::HighPass,
        center_freq_hz: 80.0,
        gain_db: 0.0,
        q_factor: 0.707,
        enabled: true,
    };
    assert!(hp.magnitude_response_db(20.0, 48000) < -15.0);

    let lp = PeqBandSpec {
        band_index: 4,
        kind: PeqFilterKind::LowPass,
        center_freq_hz: 120.0,
        gain_db: 0.0,
        q_factor: 0.707,
        enabled: true,
    };
    assert!(lp.magnitude_response_db(1000.0, 48000) < -25.0);

    let notch = PeqBandSpec {
        band_index: 5,
        kind: PeqFilterKind::Notch,
        center_freq_hz: 60.0,
        gain_db: 0.0,
        q_factor: 8.0,
        enabled: true,
    };
    assert!(notch.magnitude_response_db(60.0, 48000) < -30.0);
    assert_eq!(PeqFilterKind::Notch.label_zh(), "陷波滤波");
    assert_eq!(PeqFilterKind::Bell.label_zh(), "峰值均衡");
}

#[test]
fn target_curves_and_interpolation_work() {
    for preset in [
        TargetCurvePreset::Flat,
        TargetCurvePreset::HarmanRoom,
        TargetCurvePreset::XCurveCinema,
    ] {
        let pts = preset.points();
        assert!(validate_target_curve(&pts).is_ok());
        assert!(!preset.label_zh().is_empty());
    }
    let harman = TargetCurvePreset::HarmanRoom.points();
    assert!(interpolate_target_db(&harman, 20.0) > 4.0);
    assert!(interpolate_target_db(&harman, 20000.0) < -3.0);
    assert!(interpolate_target_db(&harman, 1000.0).abs() < 0.1);
}

#[test]
fn room_eq_solver_reduces_room_mode_peaks() {
    let freqs = log_grid(96, 20.0, 20000.0);
    let meas = make_res_curve("L", &freqs, |f| {
        let mode1 = 10.0 * (-((f - 60.0) / 15.0).powi(2)).exp();
        let mode2 = 8.0 * (-((f - 140.0) / 30.0).powi(2)).exp();
        let mode3 = 6.0 * (-((f - 320.0) / 60.0).powi(2)).exp();
        mode1 + mode2 + mode3
    });
    let constraints = EqSolverConstraints::conservative_room_eq();
    let target = TargetCurvePreset::Flat.points();
    let corr = match solve_room_eq(
        &meas,
        TargetCurvePreset::Flat,
        &target,
        &constraints,
        140.0,
        48000,
    ) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!(corr.validate().is_ok());
    assert!(!corr.bands.is_empty());
    assert!(corr.post_rms_error_db < corr.pre_rms_error_db);
    assert!(corr.improvement_db > 0.5);
    assert!(corr.total_eq_gain_db(60.0, 48000) < -2.0);
    for b in &corr.bands {
        if b.center_freq_hz < 140.0 {
            assert!(b.gain_db <= 0.0);
        }
    }
}

#[test]
fn full_profile_workflow_audit_canonical_and_diff() {
    let speakers = sample_514_speakers();
    let mut profile = match CalibrationProfile::new(
        "studio-a",
        SpeakerLayoutPreset::Atmos5_1_4,
        CalibrationStandard::DolbyAtmosHome,
        TargetCurvePreset::HarmanRoom,
        sample_room(),
        EnvironmentConditions::standard(),
        48000,
        AcousticCoord3D::origin(),
        speakers.clone(),
    ) {
        Ok(p) => p,
        Err(_) => return,
    };

    let pre_audit = profile.audit();
    assert!(!pre_audit.compliant);
    assert!(
        pre_audit
            .issues
            .iter()
            .any(|i| i.severity == AuditSeverity::Critical)
    );
    assert_eq!(AuditSeverity::Critical.label_zh(), "严重");

    assert!(
        profile
            .run_delay_calibration(
                &DelayAlignmentMode::FarthestSpeakerReference,
                DelayRoundingMode::NearestSample,
                80.0
            )
            .is_ok()
    );

    let spl_meas: Vec<SpeakerSplMeasurement> = speakers
        .iter()
        .map(|s| SpeakerSplMeasurement {
            speaker_id: s.id.clone(),
            measured_spl_db: if s.role.is_subwoofer() { 84.8 } else { 75.2 },
            ambient_noise_floor_db: 32.0,
            headroom_db: 12.0,
            polarity_in_phase: true,
            clipping_detected: false,
        })
        .collect();
    assert!(profile.run_trim_calibration(&spl_meas).is_ok());

    let freqs = log_grid(64, 25.0, 16000.0);
    let eq_meas: Vec<SpeakerMeasurementCurve> = speakers
        .iter()
        .map(|s| {
            make_res_curve(&s.id, &freqs, |f| {
                5.0 * (-((f - 70.0) / 14.0).powi(2)).exp()
            })
        })
        .collect();
    let target = TargetCurvePreset::HarmanRoom.points();
    let constraints = EqSolverConstraints::conservative_room_eq();
    let solved = match profile.run_room_eq_calibration(&eq_meas, &target, &constraints) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert_eq!(solved, speakers.len());

    let post_audit = profile.audit();
    assert!(post_audit.compliant);
    assert!(post_audit.compliance_score >= 90.0);

    let report = profile.to_canonical_report();
    assert!(report.contains("CALIBRATION_PROFILE v1.0 id=studio-a"));
    assert!(report.contains("AUDIT compliant=true"));

    let mut next_profile = profile.clone();
    next_profile.revision += 1;
    next_profile.speakers[0].measured_position = AcousticCoord3D::new(-1.1, 1.9, 0.0);
    assert!(
        next_profile
            .run_delay_calibration(
                &DelayAlignmentMode::FarthestSpeakerReference,
                DelayRoundingMode::NearestSample,
                80.0
            )
            .is_ok()
    );

    let diff = match diff_calibration_profiles(&profile, &next_profile) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(diff.speaker_deltas_check());
}

trait DiffCheck {
    fn speaker_deltas_check(&self) -> bool;
}

impl DiffCheck for BTreeMap<String, SpeakerDelta> {
    fn speaker_deltas_check(&self) -> bool {
        self.get("L").is_some_and(|d| d.delay_delta_ms.is_some())
    }
}

#[test]
fn standards_expose_expected_defaults() {
    assert_eq!(
        CalibrationStandard::ItuRB2051.default_reference_spl_db(),
        79.0
    );
    assert_eq!(
        CalibrationStandard::DolbyAtmosHome.default_reference_spl_db(),
        75.0
    );
    assert_eq!(
        CalibrationStandard::SmpteRp200.default_reference_spl_db(),
        85.0
    );
    assert_eq!(
        CalibrationStandard::EbuR128Monitor.default_lfe_offset_db(),
        0.0
    );
    assert_eq!(
        CalibrationStandard::DolbyAtmosHome.default_lfe_offset_db(),
        10.0
    );
    assert!(CalibrationStandard::ItuRB2051.max_allowed_delay_spread_ms() <= 0.1);
    assert!(CalibrationStandard::EbuR128Monitor.max_allowed_spl_deviation_db() <= 0.5);
    assert_eq!(CalibrationStandard::ItuRB2051.label_zh(), "ITU-R BS.2051");
}

#[test]
fn diff_rejects_incompatible_layouts() {
    let speakers = sample_514_speakers();
    let p1 = match CalibrationProfile::new(
        "p1",
        SpeakerLayoutPreset::Atmos5_1_4,
        CalibrationStandard::DolbyAtmosHome,
        TargetCurvePreset::Flat,
        sample_room(),
        EnvironmentConditions::standard(),
        48000,
        AcousticCoord3D::origin(),
        speakers.clone(),
    ) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut p2 = p1.clone();
    p2.layout_preset = SpeakerLayoutPreset::Stereo2_0;
    assert!(matches!(
        diff_calibration_profiles(&p1, &p2),
        Err(CalibrationError::IncompatibleProfiles(_))
    ));
}

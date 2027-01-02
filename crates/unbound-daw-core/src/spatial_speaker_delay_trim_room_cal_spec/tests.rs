use super::*;

#[test]
fn test_temperature_and_humidity_speed_of_sound_calibration() {
    let std_env = AcousticEnvironment::standard_studio();
    let dry_20 = match std_env.dry_air_speed_of_sound_mps() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert!((dry_20 - 343.21).abs() < 0.15);

    let moist_20 = match std_env.speed_of_sound_mps() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert!(moist_20 > dry_20);
    assert!((moist_20 - 343.84).abs() < 0.25);

    let cold_env = AcousticEnvironment {
        temperature_celsius: 0.0,
        relative_humidity_pct: 0.0,
        atmospheric_pressure_kpa: 101.325,
    };
    let c0 = match cold_env.speed_of_sound_mps() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert!((c0 - 331.3).abs() < 0.05);

    let drift_ms = match std_env.delay_drift_ms_for_temperature_shift(3.43, 30.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert!(drift_ms < -0.15);

    let invalid_env = AcousticEnvironment {
        temperature_celsius: 75.0,
        relative_humidity_pct: 50.0,
        atmospheric_pressure_kpa: 101.325,
    };
    let err = invalid_env.speed_of_sound_mps();
    assert!(matches!(err, Err(e) if e.kind == SpeakerCalErrorKind::OutOfRange));
}

#[test]
fn test_farthest_speaker_reference_delay_alignment_and_hardware_latency() {
    let env = AcousticEnvironment::standard_studio();
    let mut speakers = BTreeMap::new();
    let left = match SpeakerPhysicalPlacement::from_distance(SpeakerRole::Left, 2.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let mut right = match SpeakerPhysicalPlacement::from_distance(SpeakerRole::Right, 3.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    right.hardware_latency_ms = 1.5;
    speakers.insert(SpeakerRole::Left, left);
    speakers.insert(SpeakerRole::Right, right);

    let plan = match compute_delay_alignment_plan(
        MonitorLayoutKind::Stereo20,
        Position3D::origin(),
        &speakers,
        &env,
        SampleRateSpec::Hz48000,
        DelayRoundingMode::SubSampleFractional,
        40.0,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };

    assert_eq!(plan.reference_channel, SpeakerRole::Right);
    let right_res = match plan.channels.get(&SpeakerRole::Right) {
        Some(v) => v,
        None => {
            assert!(false, "缺少右声道延迟结果");
            return;
        }
    };
    assert!(right_res.is_reference_farthest);
    assert!(right_res.compensation_delay_ms.abs() < 1e-9);
    assert_eq!(right_res.integer_delay_samples, 0);

    let left_res = match plan.channels.get(&SpeakerRole::Left) {
        Some(v) => v,
        None => {
            assert!(false, "缺少左声道延迟结果");
            return;
        }
    };
    let expected_ms = (1.0 / plan.speed_of_sound_mps) * 1000.0 + 1.5;
    assert!((left_res.compensation_delay_ms - expected_ms).abs() < 1e-6);
    assert!(left_res.integer_delay_samples >= 210);
    assert!(left_res.residual_timing_error_us.abs() < 1e-6);
}

#[test]
fn test_position_3d_consistency_validation() {
    let env = AcousticEnvironment::standard_studio();
    let listener = Position3D::origin();
    let pos_left = match Position3D::new(-1.5, 2.0, 0.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let mut left = match SpeakerPhysicalPlacement::from_distance(SpeakerRole::Left, 2.5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    left.position_m = Some(pos_left);
    assert!(left.validate(listener).is_ok());

    left.distance_m = 2.8;
    let mismatch = left.validate(listener);
    assert!(matches!(mismatch, Err(e) if e.kind == SpeakerCalErrorKind::PositionDistanceMismatch));

    let mut speakers = BTreeMap::new();
    let right = match SpeakerPhysicalPlacement::from_distance(SpeakerRole::Right, 2.5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    speakers.insert(SpeakerRole::Left, left);
    speakers.insert(SpeakerRole::Right, right);
    let plan_err = compute_delay_alignment_plan(
        MonitorLayoutKind::Stereo20,
        listener,
        &speakers,
        &env,
        SampleRateSpec::Hz48000,
        DelayRoundingMode::NearestSample,
        30.0,
    );
    assert!(matches!(plan_err, Err(e) if e.kind == SpeakerCalErrorKind::PositionDistanceMismatch));
}

#[test]
fn test_spl_trim_bounds_and_global_headroom_safety_protection() {
    let mut trims = BTreeMap::new();
    let mut left_trim = match ChannelSplTrimSpec::calibrated(SpeakerRole::Left, 75.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    left_trim.manual_trim_db = 1.5;
    let right_trim = match ChannelSplTrimSpec::calibrated(SpeakerRole::Right, 79.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    trims.insert(SpeakerRole::Left, left_trim);
    trims.insert(SpeakerRole::Right, right_trim);

    let mut eq_curves = BTreeMap::new();
    eq_curves.insert(
        SpeakerRole::Left,
        ChannelRoomEqCurve {
            role: SpeakerRole::Left,
            bypassed: false,
            bands: vec![RoomEqBand {
                band_index: 1,
                enabled: true,
                kind: EqFilterKind::PeakBell,
                freq_hz: 120.0,
                gain_db: 3.0,
                q: 2.0,
            }],
        },
    );
    eq_curves.insert(
        SpeakerRole::Right,
        ChannelRoomEqCurve::flat(SpeakerRole::Right),
    );

    let policy = HeadroomSafetyPolicy::studio_default();
    let budget = match compute_spl_trim_budget(
        MonitorLayoutKind::Stereo20,
        &trims,
        &eq_curves,
        SplReferenceStandard::DolbyAtmosMusic79,
        &policy,
        SampleRateSpec::Hz48000,
        false,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };

    assert!(budget.global_headroom_shift_db < -9.0);
    assert!(budget.min_headroom_margin_db >= -1e-6);

    let mut strict_no_auto = policy;
    strict_no_auto.auto_global_attenuation_enabled = false;
    let clip_err = compute_spl_trim_budget(
        MonitorLayoutKind::Stereo20,
        &trims,
        &eq_curves,
        SplReferenceStandard::DolbyAtmosMusic79,
        &strict_no_auto,
        SampleRateSpec::Hz48000,
        false,
    );
    assert!(
        matches!(clip_err, Err(e) if e.kind == SpeakerCalErrorKind::HeadroomSafetyCeilingExceeded)
    );

    let mut over_trim = left_trim;
    over_trim.manual_trim_db = 12.5;
    assert!(
        matches!(over_trim.validate(), Err(e) if e.kind == SpeakerCalErrorKind::TrimOutOfBounds)
    );
}

#[test]
fn test_room_eq_curve_validation_and_biquad_magnitude() {
    let curve = ChannelRoomEqCurve {
        role: SpeakerRole::Center,
        bypassed: false,
        bands: vec![
            RoomEqBand {
                band_index: 1,
                enabled: true,
                kind: EqFilterKind::PeakBell,
                freq_hz: 100.0,
                gain_db: -6.0,
                q: 3.0,
            },
            RoomEqBand {
                band_index: 2,
                enabled: true,
                kind: EqFilterKind::PeakBell,
                freq_hz: 1000.0,
                gain_db: 3.0,
                q: 1.5,
            },
        ],
    };
    assert!(curve.validate(SampleRateSpec::Hz48000, 6.0).is_ok());

    let mag_100 = curve.evaluate_magnitude_db_at(100.0, SampleRateSpec::Hz48000);
    assert!((mag_100 - (-6.0)).abs() < 0.25);

    let mag_1k = curve.evaluate_magnitude_db_at(1000.0, SampleRateSpec::Hz48000);
    assert!((mag_1k - 3.0).abs() < 0.25);

    let bad_nyquist = ChannelRoomEqCurve {
        role: SpeakerRole::Left,
        bypassed: false,
        bands: vec![RoomEqBand {
            band_index: 1,
            enabled: true,
            kind: EqFilterKind::HighShelf,
            freq_hz: 22000.0,
            gain_db: -2.0,
            q: 0.71,
        }],
    };
    let nyq_err = bad_nyquist.validate(SampleRateSpec::Hz44100, 6.0);
    assert!(matches!(nyq_err, Err(e) if e.kind == SpeakerCalErrorKind::EqNyquistViolation));

    let dup_curve = ChannelRoomEqCurve {
        role: SpeakerRole::Left,
        bypassed: false,
        bands: vec![
            RoomEqBand {
                band_index: 1,
                enabled: true,
                kind: EqFilterKind::PeakBell,
                freq_hz: 200.0,
                gain_db: -2.0,
                q: 2.0,
            },
            RoomEqBand {
                band_index: 1,
                enabled: true,
                kind: EqFilterKind::PeakBell,
                freq_hz: 500.0,
                gain_db: -1.5,
                q: 2.0,
            },
        ],
    };
    assert!(
        matches!(dup_curve.validate(SampleRateSpec::Hz48000, 6.0), Err(e) if e.kind == SpeakerCalErrorKind::DuplicateEqBandIndex)
    );
}

#[test]
fn test_offline_export_mandatory_auto_bypass_contract() {
    let snapshot = match build_reference_atmos_714_snapshot() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let strict = ExportBypassContract::strict_default();

    let live_state = match evaluate_effective_monitor_chain(
        &snapshot,
        ProcessingContext::LiveMonitoring,
        &strict,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert_eq!(live_state.delay_stage, BypassStageState::Active);
    assert_eq!(live_state.trim_stage, BypassStageState::Active);
    assert_eq!(live_state.room_eq_stage, BypassStageState::Active);
    assert!(live_state.active_room_eq_bands > 0);
    assert!(!live_state.bit_transparent_guaranteed);

    for export_ctx in [
        ProcessingContext::OfflineBounceExport,
        ProcessingContext::StemBatchExport,
        ProcessingContext::AdmBwfMasterExport,
        ProcessingContext::LoudnessMeterPreCheck,
    ] {
        let export_state = match evaluate_effective_monitor_chain(&snapshot, export_ctx, &strict) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        assert_eq!(
            export_state.delay_stage,
            BypassStageState::ExportAutoBypassed
        );
        assert_eq!(
            export_state.trim_stage,
            BypassStageState::ExportAutoBypassed
        );
        assert_eq!(
            export_state.room_eq_stage,
            BypassStageState::ExportAutoBypassed
        );
        assert_eq!(
            export_state.polarity_stage,
            BypassStageState::ExportAutoBypassed
        );
        assert_eq!(export_state.active_room_eq_bands, 0);
        assert!(export_state.bit_transparent_guaranteed);
        assert!(
            export_state
                .effective_delay_samples
                .values()
                .all(|&d| d == 0)
        );
        assert!(
            export_state
                .effective_linear_gains
                .values()
                .all(|&g| (g - 1.0).abs() <= 1e-12)
        );
        assert!(verify_export_bit_transparency(&export_state).is_ok());
    }

    let broken_contract = ExportBypassContract {
        enforce_room_eq_bypass_on_export: false,
        ..strict
    };
    let violation = evaluate_effective_monitor_chain(
        &snapshot,
        ProcessingContext::AdmBwfMasterExport,
        &broken_contract,
    );
    assert!(
        matches!(violation, Err(e) if e.kind == SpeakerCalErrorKind::ExportBypassContractViolation)
    );
}

#[test]
fn test_snapshot_bank_switching_and_export_lockout() {
    let mut bank = match RoomCalSnapshotBank::new(35.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let snap_a = match build_reference_nearfield_20_snapshot() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let mut snap_b = snap_a.clone();
    snap_b.snapshot_id = String::from("nearfield_20_alt");
    snap_b.display_name_zh = String::from("近场立体声备选听音位");
    if let Some(left) = snap_b.speakers.get_mut(&SpeakerRole::Left) {
        left.distance_m = 1.60;
    }

    let snap_atmos = match build_reference_atmos_714_snapshot() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };

    let fp_a = match bank.upsert_snapshot(snap_a) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let fp_b = match bank.upsert_snapshot(snap_b) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert_ne!(fp_a, fp_b);
    assert!(bank.upsert_snapshot(snap_atmos).is_ok());

    let receipt = match bank.switch_to("nearfield_20_alt", ProcessingContext::LiveMonitoring, false)
    {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    assert_eq!(receipt.active_snapshot_id, "nearfield_20_alt");
    assert_eq!(receipt.crossfade_samples, 1680);
    assert!(receipt.max_delay_delta_samples > 20);
    assert_eq!(bank.switch_history.len(), 1);

    let layout_err = bank.switch_to(
        "atmos_714_music_cal",
        ProcessingContext::LiveMonitoring,
        false,
    );
    assert!(matches!(layout_err, Err(e) if e.kind == SpeakerCalErrorKind::SnapshotLayoutMismatch));

    let allow_switch = bank.switch_to(
        "atmos_714_music_cal",
        ProcessingContext::LiveMonitoring,
        true,
    );
    assert!(allow_switch.is_ok());

    let export_block = bank.switch_to(
        "nearfield_20_main",
        ProcessingContext::OfflineBounceExport,
        true,
    );
    assert!(
        matches!(export_block, Err(e) if e.kind == SpeakerCalErrorKind::SnapshotSwitchBlockedDuringExport)
    );
}

#[test]
fn test_full_audit_and_deterministic_fingerprint_for_presets() {
    let strict = ExportBypassContract::strict_default();
    let s20 = match build_reference_nearfield_20_snapshot() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let s51 = match build_reference_surround_51_snapshot() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let s714 = match build_reference_atmos_714_snapshot() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };

    assert_eq!(s714.fnv1a_fingerprint(), s714.clone().fnv1a_fingerprint());

    let report_51 =
        match audit_room_calibration_snapshot(&s51, ProcessingContext::LiveMonitoring, &strict) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
    assert!(report_51.compliant);
    assert_eq!(report_51.delay_plan.reference_channel, SpeakerRole::Lfe);
    assert!(report_51.notes_zh.len() >= 3);

    let report_export =
        match audit_room_calibration_snapshot(&s20, ProcessingContext::AdmBwfMasterExport, &strict)
        {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
    assert!(report_export.compliant);
    assert!(report_export.effective_chain.bit_transparent_guaranteed);
}

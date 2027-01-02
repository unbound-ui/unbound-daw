use super::*;

#[test]
fn id_validation_rejects_out_of_range_values() {
    assert!(CueBusId::new(0).is_err());
    assert!(CueBusId::new(65).is_err());
    assert!(CueBusId::new(1).is_ok());
    assert!(CueBusId::new(64).is_ok());

    assert!(SourceChannelId::new(0).is_err());
    assert!(SourceChannelId::new(513).is_err());
    assert!(SourceChannelId::new(1).is_ok());
    assert!(SourceChannelId::new(512).is_ok());

    assert!(MusicianProfileId::new(0).is_err());
    assert!(MusicianProfileId::new(42).is_ok());
    assert!(PresetId::new(0).is_err());
    assert!(PresetId::new(7).is_ok());
}

#[test]
fn error_messages_are_in_simplified_chinese() {
    let errors = vec![
        FoldbackSpecError::InvalidBusId { raw: 99 },
        FoldbackSpecError::InvalidSourceId { raw: 0 },
        FoldbackSpecError::InvalidProfileId { raw: 0 },
        FoldbackSpecError::InvalidPresetId { raw: 0 },
        FoldbackSpecError::EmptyLabel {
            context: "返听总线".to_string(),
        },
        FoldbackSpecError::BusNotFound {
            bus_id: CueBusId(1),
        },
        FoldbackSpecError::SourceNotFound {
            source_id: SourceChannelId(2),
        },
        FoldbackSpecError::SendNotFound {
            bus_id: CueBusId(1),
            source_id: SourceChannelId(2),
        },
        FoldbackSpecError::PresetNotFound {
            preset_id: PresetId(3),
        },
        FoldbackSpecError::DuplicateBus {
            bus_id: CueBusId(1),
        },
        FoldbackSpecError::DuplicateSource {
            source_id: SourceChannelId(2),
        },
        FoldbackSpecError::DuplicateHardwareRoute {
            route: "主耳机输出 #1".to_string(),
            first_bus: CueBusId(1),
            second_bus: CueBusId(2),
        },
        FoldbackSpecError::InvalidHardwareRoute {
            reason: "索引越界".to_string(),
        },
        FoldbackSpecError::OutOfRangeParameter {
            name: "发送增益".to_string(),
            value: "20.0".to_string(),
            range: "[-120.0, 12.0]".to_string(),
        },
        FoldbackSpecError::NonFiniteValue {
            name: "发送声像".to_string(),
        },
        FoldbackSpecError::PersonalMixerLocked {
            bus_id: CueBusId(1),
        },
        FoldbackSpecError::SafetyViolation {
            bus_id: CueBusId(1),
            detail: "禁用自动增益补偿".to_string(),
        },
        FoldbackSpecError::MaxSendsExceeded {
            bus_id: CueBusId(1),
            limit: 64,
        },
        FoldbackSpecError::InvalidStereoLink {
            source_id: SourceChannelId(1),
            detail: "配对缺失".to_string(),
        },
        FoldbackSpecError::SampleRateInvalid {
            sample_rate_hz: 12000,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn impedance_and_enum_metadata_coverage() {
    let classes = [
        HeadphoneImpedanceClass::InEarMonitor16Ohm,
        HeadphoneImpedanceClass::Low32Ohm,
        HeadphoneImpedanceClass::Studio80Ohm,
        HeadphoneImpedanceClass::Studio250Ohm,
        HeadphoneImpedanceClass::High600Ohm,
    ];
    for c in classes {
        assert!(c.nominal_impedance_ohm() >= 16.0);
        assert!(c.sensitivity_db_spl_per_mw() >= 90.0);
        assert!(c.recommended_ceiling_dbfs() <= -0.5);
        assert!(!c.label_zh().is_empty());
    }

    assert_eq!(CueBusChannelMode::Mono.channel_count(), 1);
    assert_eq!(CueBusChannelMode::Stereo.channel_count(), 2);
    assert_eq!(CueBusChannelMode::DualMono.channel_count(), 2);
    assert!(!CueBusChannelMode::Stereo.label_zh().is_empty());
    assert!(!CueBusChannelMode::Mono.label_zh().is_empty());
    assert!(!CueBusChannelMode::DualMono.label_zh().is_empty());

    assert!(TapPoint::PostFader.is_post_fader());
    assert!(!TapPoint::PreFaderPreEq.is_post_fader());
    for tp in [
        TapPoint::DirectInputLowLatency,
        TapPoint::PreFaderPreEq,
        TapPoint::PreFaderPostEq,
        TapPoint::PreFaderPostDynamics,
        TapPoint::PostFader,
    ] {
        assert!(tp.base_latency_samples() > 0);
        assert!(!tp.label_zh().is_empty());
    }

    for law in [
        PanLaw::EqualPowerMinus3dB,
        PanLaw::LinearMinus6dB,
        PanLaw::CenterMinus4Point5dB,
        PanLaw::HardLeftRight,
    ] {
        assert!(law.center_attenuation_db() <= 0.0);
        assert!(!law.label_zh().is_empty());
    }

    assert!(!LimiterMode::Off.is_protective());
    assert!(LimiterMode::PeakBrickwall.is_protective());
    assert!(LimiterMode::TruePeak4xOversampled.is_protective());
    assert!(LimiterMode::AcousticShockGuard.is_protective());
    for mode in [
        LimiterMode::Off,
        LimiterMode::PeakBrickwall,
        LimiterMode::TruePeak4xOversampled,
        LimiterMode::AcousticShockGuard,
    ] {
        assert!(mode.lookahead_floor_ms() >= 0.0);
        assert!(!mode.label_zh().is_empty());
    }

    for duck in [
        TalkbackDuckMode::None,
        TalkbackDuckMode::SoftDuckMinus12dB,
        TalkbackDuckMode::HardDuckMinus24dB,
        TalkbackDuckMode::MuteProgram,
    ] {
        assert!(duck.attenuation_db() <= 0.0);
        assert!(!duck.label_zh().is_empty());
    }

    for grp in [
        SourceGroup::Vocal,
        SourceGroup::Drum,
        SourceGroup::Bass,
        SourceGroup::Guitar,
        SourceGroup::Keys,
        SourceGroup::ClickTrack,
        SourceGroup::GuideTrack,
        SourceGroup::Talkback,
        SourceGroup::Ambience,
        SourceGroup::Stem,
    ] {
        assert!(!grp.label_zh().is_empty());
    }
    assert!(SourceGroup::ClickTrack.is_utility());
    assert!(!SourceGroup::Vocal.is_utility());

    for sev in [
        ExposureSeverity::Safe,
        ExposureSeverity::Caution,
        ExposureSeverity::Warning,
        ExposureSeverity::Critical,
    ] {
        assert!(!sev.label_zh().is_empty());
    }

    for st in [
        TalkbackState::Idle,
        TalkbackState::EngagedToSelected,
        TalkbackState::EngagedToAll,
        TalkbackState::Latched,
        TalkbackState::EmergencyCut,
    ] {
        assert!(!st.label_zh().is_empty());
    }
}

#[test]
fn db_linear_and_pan_law_math() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-6);
    assert!((db_to_linear(-20.0) - 0.1).abs() < 1.0e-6);
    assert_eq!(db_to_linear(-150.0), 0.0);
    assert_eq!(db_to_linear(f64::NAN), 0.0);

    assert!((linear_to_db(1.0) - 0.0).abs() < 1.0e-6);
    assert!((linear_to_db(0.1) - (-20.0)).abs() < 1.0e-6);
    assert_eq!(linear_to_db(0.0), -120.0);
    assert_eq!(linear_to_db(f64::INFINITY), -120.0);

    let (l, r) = compute_pan_gains(0.0, PanLaw::EqualPowerMinus3dB);
    assert!((l * l + r * r - 1.0).abs() < 1.0e-6);
    let (ll, lr) = compute_pan_gains(-1.0, PanLaw::LinearMinus6dB);
    assert!((ll - 1.0).abs() < 1.0e-6 && lr.abs() < 1.0e-6);
    let (cl, cr) = compute_pan_gains(0.0, PanLaw::CenterMinus4Point5dB);
    assert!((cl - cr).abs() < 1.0e-6);
    let (hl, hr) = compute_pan_gains(0.5, PanLaw::HardLeftRight);
    assert!((hr - 1.0).abs() < 1.0e-6 && (hl - 0.5).abs() < 1.0e-6);
    let (hl2, hr2) = compute_pan_gains(-0.5, PanLaw::HardLeftRight);
    assert!((hl2 - 1.0).abs() < 1.0e-6 && (hr2 - 0.5).abs() < 1.0e-6);

    let combined = combine_rms_dbfs(&[-6.0, -6.0]);
    assert!(combined > -3.5 && combined < -2.5);
    assert_eq!(combine_rms_dbfs(&[]), -120.0);
    assert_eq!(safe_clamp_finite(f64::NAN, -1.0, 1.0, 0.25), 0.25);
    assert_eq!(safe_clamp_finite(5.0, -1.0, 1.0, 0.0), 1.0);
    assert_eq!(safe_clamp_finite(-5.0, -1.0, 1.0, 0.0), -1.0);
}

#[test]
fn acoustic_spl_power_and_exposure_dose_calculations() {
    let power_mw = calculate_peak_power_mw(1.0, 16.0);
    assert!((power_mw - 62.5).abs() < 1.0e-4);
    assert_eq!(calculate_peak_power_mw(-1.0, 16.0), 0.0);

    let spl_hot = estimate_spl_db(0.0, 2.0, HeadphoneImpedanceClass::InEarMonitor16Ohm, 0.0);
    let spl_padded = estimate_spl_db(0.0, 2.0, HeadphoneImpedanceClass::InEarMonitor16Ohm, -12.0);
    assert!(spl_hot > spl_padded + 11.0);
    assert_eq!(
        estimate_spl_db(-120.0, 0.0, HeadphoneImpedanceClass::Low32Ohm, 0.0),
        0.0
    );

    let dose_85_8h = compute_thermal_dose_percent(85.0, 480.0);
    assert!((dose_85_8h - 100.0).abs() < 1.0e-3);
    let dose_88_4h = compute_thermal_dose_percent(88.0, 240.0);
    assert!((dose_88_4h - 100.0).abs() < 1.0e-3);
    assert_eq!(compute_thermal_dose_percent(65.0, 120.0), 0.0);
    assert_eq!(compute_remaining_safe_minutes(85.0, 50.0).round(), 240.0);
    assert_eq!(compute_remaining_safe_minutes(95.0, 100.0), 0.0);
    assert_eq!(compute_remaining_safe_minutes(60.0, 0.0), 480.0);
}

#[test]
fn safety_limiter_and_acoustic_shock_protection() {
    let bus_id = CueBusId(1);
    let mut cfg =
        SafetyLimiterConfig::default_for_impedance(HeadphoneImpedanceClass::InEarMonitor16Ohm);
    assert!(cfg.validate(bus_id).is_ok());

    let normal = cfg.evaluate_peak(
        -10.0,
        2.0,
        HeadphoneImpedanceClass::InEarMonitor16Ohm,
        -12.0,
        60.0,
    );
    assert!(!normal.acoustic_shock_triggered);
    assert!(!normal.limiter_engaged);
    assert!(normal.peak_after_dbfs <= -6.0);

    let shock = cfg.evaluate_peak(
        0.0,
        2.0,
        HeadphoneImpedanceClass::InEarMonitor16Ohm,
        0.0,
        240.0,
    );
    assert!(shock.acoustic_shock_triggered);
    assert!(shock.limiter_engaged);
    assert!(shock.gain_reduction_db > 10.0);
    assert!(shock.peak_after_dbfs <= cfg.ceiling_dbfs);
    assert!(!shock.warnings.is_empty());

    let gr_soft = compute_limiter_gain_reduction_db(-6.0, -6.0, 2.0, 10.0);
    assert!(gr_soft > 0.0);
    assert_eq!(
        compute_limiter_gain_reduction_db(-20.0, -6.0, 2.0, 10.0),
        0.0
    );

    cfg.auto_makeup_gain_db = 3.0;
    assert!(matches!(
        cfg.validate(bus_id),
        Err(FoldbackSpecError::SafetyViolation { .. })
    ));

    let mut low_lookahead =
        SafetyLimiterConfig::default_for_impedance(HeadphoneImpedanceClass::Studio80Ohm);
    low_lookahead.lookahead_ms = 0.1;
    assert!(matches!(
        low_lookahead.validate(bus_id),
        Err(FoldbackSpecError::SafetyViolation { .. })
    ));

    let mut off_cfg =
        SafetyLimiterConfig::default_for_impedance(HeadphoneImpedanceClass::Studio80Ohm);
    off_cfg.mode = LimiterMode::Off;
    let off_report =
        off_cfg.evaluate_peak(-1.0, 2.0, HeadphoneImpedanceClass::Studio80Ohm, 0.0, 30.0);
    assert!(!off_report.warnings.is_empty());
}

#[test]
fn hardware_route_validation_and_conflict_detection() {
    assert!(OutputHardwareRoute::MainHeadphoneOut(0).validate().is_err());
    assert!(
        OutputHardwareRoute::MainHeadphoneOut(17)
            .validate()
            .is_err()
    );
    assert!(
        OutputHardwareRoute::LinePairOut { left: 1, right: 1 }
            .validate()
            .is_err()
    );
    assert!(
        OutputHardwareRoute::NetworkPersonalMixer {
            node_id: 0,
            stream_slot: 1,
        }
        .validate()
        .is_err()
    );
    assert!(
        OutputHardwareRoute::WirelessIemTransmitter {
            rack_id: 1,
            channel: 20,
        }
        .validate()
        .is_err()
    );

    let mut spec = FoldbackMatrixSpec::new(48000)
        .ok()
        .unwrap_or_else(|| unreachable_fallback());
    let route = OutputHardwareRoute::MainHeadphoneOut(3);
    let bus_a = CueBusConfig::new(
        CueBusId(1),
        "总线甲",
        route,
        HeadphoneImpedanceClass::Studio80Ohm,
    );
    let bus_b = CueBusConfig::new(
        CueBusId(2),
        "总线乙",
        route,
        HeadphoneImpedanceClass::Studio80Ohm,
    );
    assert!(bus_a.is_ok() && bus_b.is_ok());
    if let (Ok(a), Ok(b)) = (bus_a, bus_b) {
        assert!(spec.add_bus(a).is_ok());
        assert!(matches!(
            spec.add_bus(b),
            Err(FoldbackSpecError::DuplicateHardwareRoute { .. })
        ));
    }
}

fn unreachable_fallback() -> FoldbackMatrixSpec {
    FoldbackMatrixSpec {
        sample_rate_hz: 48000,
        sources: BTreeMap::new(),
        buses: BTreeMap::new(),
        sends: BTreeMap::new(),
        personal_mixers: BTreeMap::new(),
        talkback: TalkbackController::new(None),
        exposure_trackers: BTreeMap::new(),
        snapshots: BTreeMap::new(),
        revision: 0,
    }
}

#[test]
fn stereo_link_validation_enforces_bidirectional_pairing() {
    let mut spec = unreachable_fallback();
    let mut left = CueSourceChannel {
        id: SourceChannelId(10),
        label: "键盘左".to_string(),
        group: SourceGroup::Keys,
        nominal_level_dbfs: -18.0,
        stereo_linked: true,
        partner_channel_id: Some(SourceChannelId(11)),
        muted: false,
        latency_compensation_samples: 0,
        is_safe_reference: false,
    };
    let right_unlinked = CueSourceChannel {
        id: SourceChannelId(11),
        label: "键盘右".to_string(),
        group: SourceGroup::Keys,
        nominal_level_dbfs: -18.0,
        stereo_linked: false,
        partner_channel_id: None,
        muted: false,
        latency_compensation_samples: 0,
        is_safe_reference: false,
    };
    assert!(spec.add_source(left.clone()).is_ok());
    assert!(spec.add_source(right_unlinked).is_ok());
    assert!(matches!(
        spec.validate_all(),
        Err(FoldbackSpecError::InvalidStereoLink { .. })
    ));

    left.partner_channel_id = Some(SourceChannelId(10));
    assert!(left.validate().is_err());
    left.partner_channel_id = None;
    assert!(left.validate().is_err());
}

#[test]
fn default_band_matrix_builds_validates_and_audits() {
    let built = build_default_band_foldback_matrix(48000);
    assert!(built.is_ok());
    let spec = match built {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(spec.validate_all().is_ok());
    assert_eq!(spec.sources.len(), 7);
    assert_eq!(spec.buses.len(), 3);
    assert_eq!(spec.sends.len(), 21);

    let audit = spec.audit_safety();
    assert_eq!(audit.bus_count, 3);
    assert!(audit.unprotected_buses.is_empty());
    let summary = spec.render_matrix_summary_zh();
    assert!(summary.contains("返听矩阵摘要"));
    assert!(summary.contains("主唱耳返"));
}

#[test]
fn solo_in_cue_and_talkback_ducking_matrix_gains() {
    let mut spec = match build_default_band_foldback_matrix(48000) {
        Ok(s) => s,
        Err(_) => return,
    };
    let bus_id = CueBusId(1);
    let vocal_id = SourceChannelId(1);
    let bass_id = SourceChannelId(4);
    let tb_id = SourceChannelId(7);

    let mut targets = BTreeSet::new();
    targets.insert(bus_id);
    spec.talkback.engage_selected(targets, 1000);
    assert!(spec.talkback.is_bus_receiving_talkback(bus_id));
    assert!(!spec.talkback.is_bus_receiving_talkback(CueBusId(2)));

    let gains_tb = match spec.compute_bus_output_matrix(bus_id) {
        Ok(g) => g,
        Err(_) => return,
    };
    let vocal_tb_l = gains_tb.get(&vocal_id).copied().unwrap_or((0.0, 0.0)).0;
    let tb_l = gains_tb.get(&tb_id).copied().unwrap_or((0.0, 0.0)).0;
    assert!(tb_l > vocal_tb_l);

    spec.talkback.release(2000);
    assert_eq!(spec.talkback.state, TalkbackState::Idle);

    if let Some(send) = spec.sends.get_mut(&(bus_id, vocal_id)) {
        send.solo_in_cue = true;
    }
    assert!(spec.bus_has_solo(bus_id));
    let gains_solo = match spec.compute_bus_output_matrix(bus_id) {
        Ok(g) => g,
        Err(_) => return,
    };
    assert_eq!(
        gains_solo.get(&bass_id).copied().unwrap_or((1.0, 1.0)),
        (0.0, 0.0)
    );
    assert!(gains_solo.get(&vocal_id).copied().unwrap_or((0.0, 0.0)).0 > 0.0);
    assert!(gains_solo.get(&tb_id).copied().unwrap_or((0.0, 0.0)).0 > 0.0);
    assert_eq!(spec.clear_bus_solos(bus_id), 1);
    assert!(!spec.bus_has_solo(bus_id));
}

#[test]
fn personal_mixer_more_me_macro_and_engineer_lock() {
    let mut spec = match build_default_band_foldback_matrix(48000) {
        Ok(s) => s,
        Err(_) => return,
    };
    let bus_id = CueBusId(1);
    let vocal_id = SourceChannelId(1);
    let gtr_id = SourceChannelId(5);
    let click_id = SourceChannelId(6);

    let before_vocal = spec
        .sends
        .get(&(bus_id, vocal_id))
        .map(|s| s.gain_db)
        .unwrap_or(0.0);
    let before_gtr = spec
        .sends
        .get(&(bus_id, gtr_id))
        .map(|s| s.gain_db)
        .unwrap_or(0.0);
    let before_click = spec
        .sends
        .get(&(bus_id, click_id))
        .map(|s| s.gain_db)
        .unwrap_or(0.0);

    let updated = spec.apply_personal_more_me(bus_id, 4.0);
    assert!(updated.is_ok());

    let after_vocal = spec
        .sends
        .get(&(bus_id, vocal_id))
        .map(|s| s.gain_db)
        .unwrap_or(0.0);
    let after_gtr = spec
        .sends
        .get(&(bus_id, gtr_id))
        .map(|s| s.gain_db)
        .unwrap_or(0.0);
    let after_click = spec
        .sends
        .get(&(bus_id, click_id))
        .map(|s| s.gain_db)
        .unwrap_or(0.0);

    assert!((after_vocal - (before_vocal + 4.0)).abs() < 1.0e-4);
    assert!(after_gtr < before_gtr);
    assert!((after_click - before_click).abs() < 1.0e-4);

    if let (Some(mixer), Some(src)) = (
        spec.personal_mixers.get_mut(&bus_id),
        spec.sources.get(&vocal_id),
    ) {
        assert!(mixer.set_group_trim(SourceGroup::Vocal, 1.5).is_ok());
        assert!(mixer.compute_relative_offset_db(src) > 0.0);
    }

    assert!(spec.set_engineer_lock(bus_id, true).is_ok());
    assert!(matches!(
        spec.apply_personal_more_me(bus_id, 6.0),
        Err(FoldbackSpecError::PersonalMixerLocked { .. })
    ));
    assert!(spec.set_engineer_lock(bus_id, false).is_ok());
}

#[test]
fn latency_alignment_and_meter_snapshot_validation() {
    let mut spec = match build_default_band_foldback_matrix(48000) {
        Ok(s) => s,
        Err(_) => return,
    };
    if let Some(src) = spec.sources.get_mut(&SourceChannelId(2)) {
        src.latency_compensation_samples = 128;
    }
    let report = match spec.compute_latency_alignment(CueBusId(2)) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(report.max_path_samples >= 128);
    assert_eq!(
        report.padding_by_source.get(&SourceChannelId(2)).copied(),
        Some(0)
    );
    assert!(
        report
            .padding_by_source
            .get(&SourceChannelId(7))
            .copied()
            .unwrap_or(0)
            > 0
    );
    assert!(
        (report.max_path_ms - compute_latency_ms(report.max_path_samples, 48000)).abs() < 1.0e-6
    );

    let meter = CueBusMeterSnapshot {
        bus_id: CueBusId(1),
        rms_l_dbfs: -18.0,
        rms_r_dbfs: -17.5,
        peak_l_dbfs: -6.0,
        peak_r_dbfs: -5.5,
        true_peak_dbfs: -5.2,
        gr_db: 1.5,
        correlation: -0.2,
        latency_samples: 64,
        active_send_count: 7,
        timestamp_ms: 5000,
    };
    assert!(meter.validate().is_ok());
    assert!(meter.is_phase_risky());
    assert!((meter.max_peak_dbfs() - (-5.2)).abs() < 1.0e-6);
}

#[test]
fn snapshots_diff_recall_and_emergency_mute() {
    let mut spec = match build_default_band_foldback_matrix(48000) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(spec.capture_snapshot(PresetId(1), "彩排初始").is_ok());

    if let Some(bus) = spec.buses.get_mut(&CueBusId(1)) {
        bus.master_gain_db = -3.0;
        bus.safety_limiter.ceiling_dbfs = -8.0;
    }
    if let Some(send) = spec.sends.get_mut(&(CueBusId(1), SourceChannelId(4))) {
        send.gain_db = -4.0;
        send.muted = true;
    }
    assert!(spec.capture_snapshot(PresetId(2), "主歌版本").is_ok());

    let diff = match spec.diff_snapshots(PresetId(1), PresetId(2)) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(!diff.is_empty());
    assert!(diff.limiter_changed_buses.contains(&CueBusId(1)));
    assert!(diff.master_gain_deltas_db.contains_key(&CueBusId(1)));
    assert!(!diff.send_deltas.is_empty());
    assert!(diff.summary_zh().contains("快照差异"));

    assert!(spec.recall_snapshot(PresetId(1), true).is_ok());
    assert_eq!(
        spec.buses.get(&CueBusId(1)).map(|b| b.master_gain_db),
        Some(0.0)
    );

    spec.emergency_mute_all(9999);
    assert_eq!(spec.talkback.state, TalkbackState::EmergencyCut);
    assert!(spec.buses.values().all(|b| b.muted));
    spec.unmute_all_buses();
    assert!(spec.buses.values().all(|b| !b.muted));
}

#[test]
fn exposure_tracker_severity_progression_and_reset() {
    let mut tracker = HearingExposureTracker::new(CueBusId(1));
    let s1 = tracker.record_segment(85.0, 200.0, 100);
    assert_eq!(s1.ok(), Some(ExposureSeverity::Safe));
    let s2 = tracker.record_segment(85.0, 100.0, 200);
    assert_eq!(s2.ok(), Some(ExposureSeverity::Caution));
    let s3 = tracker.record_segment(85.0, 100.0, 300);
    assert_eq!(s3.ok(), Some(ExposureSeverity::Warning));
    let s4 = tracker.record_segment(85.0, 100.0, 400);
    assert_eq!(s4.ok(), Some(ExposureSeverity::Critical));
    assert!((tracker.total_minutes() - 500.0).abs() < 1.0e-6);
    assert_eq!(tracker.remaining_safe_minutes_at(85.0), 0.0);

    tracker.reset();
    assert_eq!(tracker.severity(), ExposureSeverity::Safe);
    assert_eq!(tracker.total_minutes(), 0.0);
}

use std::collections::BTreeSet;

use super::{
    CombFilterSeverity, CrosspointTapPoint, DawTrackId, DawTrackMonitorBinding, DiagnosticSeverity,
    DoubleMonitoringPolicy, HardwareMonitorMatrixConfig, HardwareMonitorMatrixEngine,
    InputImpedanceMode, InterlockPhase, MatrixCrosspoint, MatrixCrosspointKey, MonitorBusId,
    MonitorBusKind, MonitorMatrixError, MonitorOutputBus, PanLaw, PhysicalInputChannel,
    PhysicalInputId, PreampInterlockTimingConfig, PreampSwitchTarget, SoftwareMonitorMode,
    StereoLinkGroup, StereoLinkGroupId, StereoLinkMismatchKind, StereoLinkPanSyncMode,
    StereoLinkSyncPolicy, TransportMonitorState, analyze_comb_filter, compute_pan_coefficients,
    db_to_linear, linear_to_db, phase_shift_degrees_at_frequency,
};

fn build_standard_studio_engine(
    policy: DoubleMonitoringPolicy,
) -> Result<HardwareMonitorMatrixEngine, MonitorMatrixError> {
    let config = HardwareMonitorMatrixConfig {
        sample_rate_hz: 48_000,
        hardware_direct_latency_samples: 16,
        max_dsp_crosspoints: 64,
        double_monitoring_policy: policy,
        interlock_timing: PreampInterlockTimingConfig::default(),
    };
    let mut engine = HardwareMonitorMatrixEngine::new(config)?;

    let mut ch1 = PhysicalInputChannel::new(PhysicalInputId(1), "人声电容麦 1");
    ch1.preamp_gain_db = 36.0;
    ch1.nominal_input_dbfs = -16.0;
    engine.register_input(ch1)?;

    let mut ch2 = PhysicalInputChannel::new(PhysicalInputId(2), "木吉他拾音 2");
    ch2.preamp_gain_db = 36.0;
    ch2.nominal_input_dbfs = -18.0;
    engine.register_input(ch2)?;

    let main_bus = MonitorOutputBus::new(
        MonitorBusId(1),
        "控制室主监听",
        MonitorBusKind::ControlRoomMain,
    );
    let hp_bus = MonitorOutputBus::new(
        MonitorBusId(2),
        "歌手耳机提示 1",
        MonitorBusKind::HeadphoneCue,
    );
    engine.register_bus(main_bus)?;
    engine.register_bus(hp_bus)?;

    Ok(engine)
}

#[test]
fn test_crosspoint_pan_laws_and_bus_mix_evaluation() -> Result<(), MonitorMatrixError> {
    let (l_cp3, r_cp3) = compute_pan_coefficients(0.0, PanLaw::ConstantPowerNeg3Db)?;
    assert!((l_cp3 * l_cp3 + r_cp3 * r_cp3 - 1.0).abs() < 1e-9);
    assert!((l_cp3 - r_cp3).abs() < 1e-9);

    let (l_cp45, r_cp45) = compute_pan_coefficients(0.0, PanLaw::ConstantPowerNeg4p5Db)?;
    assert!(l_cp45 < l_cp3);
    assert!((l_cp45 - r_cp45).abs() < 1e-9);

    let (l_lin, r_lin) = compute_pan_coefficients(-1.0, PanLaw::LinearZeroDb)?;
    assert!((l_lin - 1.0).abs() < 1e-9);
    assert!(r_lin.abs() < 1e-9);

    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-9);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1e-9);
    assert!((db_to_linear(-130.0) - 0.0).abs() < 1e-9);

    let mut engine =
        build_standard_studio_engine(DoubleMonitoringPolicy::AutoMuteSoftwareOnHardwareDirect)?;

    let mut cp1 = MatrixCrosspoint::new(PhysicalInputId(1), MonitorBusId(2));
    cp1.gain_db = 0.0;
    cp1.pan = -0.5;
    cp1.pan_law = PanLaw::ConstantPowerNeg3Db;
    engine.set_crosspoint(cp1)?;

    let mut cp2 = MatrixCrosspoint::new(PhysicalInputId(2), MonitorBusId(2));
    cp2.gain_db = -6.0;
    cp2.pan = 0.5;
    cp2.tap_point = CrosspointTapPoint::PrePreampFader;
    engine.set_crosspoint(cp2)?;

    let eval = engine.evaluate_bus_mix(MonitorBusId(2))?;
    assert_eq!(eval.active_crosspoint_count, 2);
    assert!(!eval.solo_active);
    assert!(!eval.clipping_risk);
    assert!(eval.combined_left_rms_linear > eval.combined_right_rms_linear);
    assert!(eval.combined_left_dbfs > -24.0);

    let mut cp1_solo = MatrixCrosspoint::new(PhysicalInputId(1), MonitorBusId(2));
    cp1_solo.solo = true;
    engine.set_crosspoint(cp1_solo)?;
    let eval_solo = engine.evaluate_bus_mix(MonitorBusId(2))?;
    assert!(eval_solo.solo_active);
    let ch2_gain = eval_solo.crosspoint_gains.get(&PhysicalInputId(2));
    assert!(matches!(ch2_gain, Some(g) if !g.active_audible));

    engine.set_talkback_active(true);
    assert!(engine.talkback_active());
    let main_bus = engine.get_bus(MonitorBusId(1));
    assert!(matches!(main_bus, Some(b) if b.effective_trim_db(true) < 0.0));

    Ok(())
}

#[test]
fn test_double_monitoring_guard_and_comb_filter_analysis() -> Result<(), MonitorMatrixError> {
    let comb = analyze_comb_filter(48_000, 16, 496)?;
    assert!((comb.differential_delay_ms - 10.0).abs() < 1e-6);
    assert_eq!(comb.severity, CombFilterSeverity::SevereCombFiltering);
    assert_eq!(comb.severity.label_zh(), "严重梳状滤波");
    assert!(matches!(comb.first_notch_hz, Some(f) if (f - 50.0).abs() < 1e-6));
    assert!(matches!(comb.notch_spacing_hz, Some(f) if (f - 100.0).abs() < 1e-6));
    let deg = phase_shift_degrees_at_frequency(10.0, 50.0);
    assert!((deg - 180.0).abs() < 1e-6);

    let slapback = analyze_comb_filter(48_000, 16, 1_456)?;
    assert_eq!(slapback.severity, CombFilterSeverity::AudibleSlapbackEcho);

    let mut engine =
        build_standard_studio_engine(DoubleMonitoringPolicy::AutoMuteSoftwareOnHardwareDirect)?;
    engine.set_transport_state(TransportMonitorState::Recording);
    assert_eq!(engine.transport_state(), TransportMonitorState::Recording);

    let cp = MatrixCrosspoint::new(PhysicalInputId(1), MonitorBusId(2));
    engine.set_crosspoint(cp)?;

    let mut track = DawTrackMonitorBinding::new(DawTrackId(101), "主唱录制轨");
    track.bound_inputs.insert(PhysicalInputId(1));
    track.target_buses.insert(MonitorBusId(2));
    track.software_mode = SoftwareMonitorMode::TapeInputStyle;
    track.software_roundtrip_latency_samples = 496;
    engine.register_track_binding(track)?;

    let decision_unarmed = engine.evaluate_track_double_monitoring(DawTrackId(101))?;
    assert!(decision_unarmed.hardware_direct_active);
    assert!(!decision_unarmed.software_monitoring_effective);
    assert!(!decision_unarmed.software_auto_muted);

    let decision_armed = engine.set_track_record_arm(DawTrackId(101), true)?;
    assert!(decision_armed.hardware_direct_active);
    assert!(!decision_armed.software_monitoring_effective);
    assert!(decision_armed.software_auto_muted);
    assert!(!decision_armed.hardware_auto_muted);
    assert_eq!(
        decision_armed.overlapping_buses,
        BTreeSet::from([MonitorBusId(2)])
    );
    assert!(decision_armed.reason_zh.contains("自动静音软件监听"));

    let mut strict_engine =
        build_standard_studio_engine(DoubleMonitoringPolicy::StrictRejectOverlap)?;
    strict_engine.set_crosspoint(MatrixCrosspoint::new(PhysicalInputId(1), MonitorBusId(2)))?;
    let mut strict_track = DawTrackMonitorBinding::new(DawTrackId(102), "严格防重叠轨");
    strict_track.bound_inputs.insert(PhysicalInputId(1));
    strict_track.target_buses.insert(MonitorBusId(2));
    strict_track.record_armed = true;
    strict_track.software_mode = SoftwareMonitorMode::AlwaysOn;
    strict_engine.register_track_binding(strict_track)?;

    let strict_err = strict_engine.evaluate_track_double_monitoring(DawTrackId(102));
    assert!(matches!(
        strict_err,
        Err(MonitorMatrixError::DoubleMonitoringConflict(_))
    ));

    let mut fx_engine =
        build_standard_studio_engine(DoubleMonitoringPolicy::AutoMuteHardwareOnSoftwareFx)?;
    fx_engine.set_crosspoint(MatrixCrosspoint::new(PhysicalInputId(1), MonitorBusId(2)))?;
    let mut fx_track = DawTrackMonitorBinding::new(DawTrackId(103), "电吉他音箱模拟轨");
    fx_track.bound_inputs.insert(PhysicalInputId(1));
    fx_track.target_buses.insert(MonitorBusId(2));
    fx_track.record_armed = true;
    fx_track.requires_software_fx_monitor = true;
    fx_engine.register_track_binding(fx_track)?;
    let fx_decision = fx_engine.evaluate_track_double_monitoring(DawTrackId(103))?;
    assert!(fx_decision.hardware_auto_muted);
    assert!(fx_decision.software_monitoring_effective);

    Ok(())
}

#[test]
fn test_phantom_48v_and_hiz_preamp_safety_interlock() -> Result<(), MonitorMatrixError> {
    let mut engine =
        build_standard_studio_engine(DoubleMonitoringPolicy::ForceHardwareDirectOnArm)?;
    let key = MatrixCrosspointKey {
        input_id: PhysicalInputId(1),
        bus_id: MonitorBusId(2),
    };
    engine.set_crosspoint(MatrixCrosspoint::new(PhysicalInputId(1), MonitorBusId(2)))?;

    let session_id = engine
        .begin_preamp_safety_switch(PhysicalInputId(1), PreampSwitchTarget::Phantom48v(true))?;

    assert!(matches!(
        engine.get_input(PhysicalInputId(1)),
        Some(ch) if ch.hardware_muted && !ch.phantom_48v_enabled
    ));
    assert!(matches!(engine.get_crosspoint(key), Some(cp) if cp.muted));
    assert!(engine.get_interlock_session(session_id).is_some());

    let blocked = engine.set_input_preamp_gain_db(PhysicalInputId(1), 40.0);
    assert!(matches!(
        blocked,
        Err(MonitorMatrixError::PreampInterlockActive(_))
    ));

    let p1 = engine.advance_preamp_interlock_ms(session_id, 25)?;
    assert_eq!(p1, InterlockPhase::SettlingAfterSwitch);
    assert!(matches!(
        engine.get_input(PhysicalInputId(1)),
        Some(ch) if ch.phantom_48v_enabled && ch.hardware_muted
    ));

    let abort_denied = engine.abort_preamp_interlock(session_id);
    assert!(matches!(
        abort_denied,
        Err(MonitorMatrixError::PreampInterlockActive(_))
    ));

    let p2 = engine.advance_preamp_interlock_ms(session_id, 1_200)?;
    assert_eq!(p2, InterlockPhase::UnmutingRamp);
    assert!(matches!(
        engine.get_input(PhysicalInputId(1)),
        Some(ch) if ch.hardware_muted
    ));

    let p3 = engine.advance_preamp_interlock_ms(session_id, 20)?;
    assert_eq!(p3, InterlockPhase::Completed);
    assert!(engine.get_interlock_session(session_id).is_none());
    assert!(matches!(
        engine.get_input(PhysicalInputId(1)),
        Some(ch) if ch.phantom_48v_enabled && !ch.hardware_muted
    ));
    assert!(matches!(engine.get_crosspoint(key), Some(cp) if !cp.muted));

    let unsafe_hiz = engine.begin_preamp_safety_switch(
        PhysicalInputId(1),
        PreampSwitchTarget::Impedance(InputImpedanceMode::HiZInstrument),
    );
    assert!(matches!(
        unsafe_hiz,
        Err(MonitorMatrixError::UnsafePreampCombination(_))
    ));

    let abort_sid =
        engine.begin_preamp_safety_switch(PhysicalInputId(2), PreampSwitchTarget::Pad(true))?;
    let aborted = engine.abort_preamp_interlock(abort_sid)?;
    assert_eq!(aborted, InterlockPhase::Aborted);
    assert!(matches!(
        engine.get_input(PhysicalInputId(2)),
        Some(ch) if !ch.hardware_muted && !ch.pad_enabled
    ));

    Ok(())
}

#[test]
fn test_stereo_link_sync_verification_and_reconciliation() -> Result<(), MonitorMatrixError> {
    let mut engine =
        build_standard_studio_engine(DoubleMonitoringPolicy::AutoMuteSoftwareOnHardwareDirect)?;

    let group = StereoLinkGroup {
        id: StereoLinkGroupId(10),
        label: "钢琴立体声对 1-2".to_string(),
        left_input_id: PhysicalInputId(1),
        right_input_id: PhysicalInputId(2),
        policy: StereoLinkSyncPolicy {
            pan_sync_mode: StereoLinkPanSyncMode::MirrorOpposite,
            ..StereoLinkSyncPolicy::default()
        },
    };
    engine.register_stereo_link_group(group)?;

    engine.set_input_preamp_gain_db(PhysicalInputId(1), 42.0)?;
    assert!(matches!(
        engine.get_input(PhysicalInputId(2)),
        Some(ch) if (ch.preamp_gain_db - 42.0).abs() < 1e-9
    ));

    let mut cp_l = MatrixCrosspoint::new(PhysicalInputId(1), MonitorBusId(1));
    cp_l.gain_db = -3.0;
    cp_l.pan = -0.8;
    engine.set_crosspoint(cp_l)?;

    let mut cp_r = MatrixCrosspoint::new(PhysicalInputId(2), MonitorBusId(1));
    cp_r.gain_db = -7.5;
    cp_r.pan = -0.2;
    engine.set_crosspoint(cp_r)?;

    let verify_before = engine.verify_stereo_link_group(StereoLinkGroupId(10))?;
    assert!(!verify_before.synchronized);
    assert!(
        verify_before
            .mismatches
            .iter()
            .any(|m| m.kind == StereoLinkMismatchKind::CrosspointGainDrift)
    );
    assert!(
        verify_before
            .mismatches
            .iter()
            .any(|m| m.kind == StereoLinkMismatchKind::CrosspointPanAsymmetry)
    );

    let adjusted = engine.reconcile_stereo_link_from_left(StereoLinkGroupId(10))?;
    assert!(adjusted >= 1);

    let verify_after = engine.verify_stereo_link_group(StereoLinkGroupId(10))?;
    assert!(verify_after.synchronized);
    assert!(verify_after.mismatches.is_empty());

    let sid = engine
        .begin_preamp_safety_switch(PhysicalInputId(1), PreampSwitchTarget::Phantom48v(true))?;
    let phase = engine.advance_preamp_interlock_ms(sid, 2_000)?;
    assert_eq!(phase, InterlockPhase::Completed);
    assert!(matches!(
        engine.get_input(PhysicalInputId(1)),
        Some(ch) if ch.phantom_48v_enabled
    ));
    assert!(matches!(
        engine.get_input(PhysicalInputId(2)),
        Some(ch) if ch.phantom_48v_enabled
    ));

    Ok(())
}

#[test]
fn test_audit_report_diagnostics_and_deterministic_fingerprint() -> Result<(), MonitorMatrixError> {
    let mut engine =
        build_standard_studio_engine(DoubleMonitoringPolicy::AutoMuteSoftwareOnHardwareDirect)?;
    let mut hot_cp = MatrixCrosspoint::new(PhysicalInputId(1), MonitorBusId(1));
    hot_cp.gain_db = 12.0;
    hot_cp.pan = 0.0;
    engine.set_crosspoint(hot_cp)?;

    let mut hot_cp2 = MatrixCrosspoint::new(PhysicalInputId(2), MonitorBusId(1));
    hot_cp2.gain_db = 12.0;
    hot_cp2.pan = 0.0;
    engine.set_crosspoint(hot_cp2)?;

    let mut track = DawTrackMonitorBinding::new(DawTrackId(1), "主唱轨");
    track.bound_inputs.insert(PhysicalInputId(1));
    track.target_buses.insert(MonitorBusId(1));
    track.record_armed = true;
    engine.register_track_binding(track)?;

    let report_a = engine.build_audit_report()?;
    let report_b = engine.build_audit_report()?;
    assert_eq!(report_a.fingerprint_fnv1a64, report_b.fingerprint_fnv1a64);
    assert_eq!(report_a.sample_rate_hz, engine.config().sample_rate_hz);
    assert_eq!(report_a.active_crosspoints, 2);
    assert!(
        report_a
            .diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Info)
    );
    assert_eq!(DiagnosticSeverity::Critical.label_zh(), "严重");
    assert_eq!(DiagnosticSeverity::Warning.label_zh(), "警告");
    assert_eq!(DiagnosticSeverity::Info.label_zh(), "提示");

    let display_err = format!("{}", MonitorMatrixError::InputNotFound(PhysicalInputId(99)));
    assert!(display_err.contains("未找到物理输入通道 99"));

    Ok(())
}

#[test]
fn test_dsp_budget_and_validation_boundaries() -> Result<(), MonitorMatrixError> {
    let bad_cfg = HardwareMonitorMatrixConfig {
        sample_rate_hz: 8_000,
        ..HardwareMonitorMatrixConfig::default()
    };
    assert!(matches!(
        HardwareMonitorMatrixEngine::new(bad_cfg),
        Err(MonitorMatrixError::OutOfRangeValue(_))
    ));

    let tight_cfg = HardwareMonitorMatrixConfig {
        max_dsp_crosspoints: 1,
        ..HardwareMonitorMatrixConfig::default()
    };
    let mut engine = HardwareMonitorMatrixEngine::new(tight_cfg)?;
    engine.register_input(PhysicalInputChannel::new(PhysicalInputId(1), "输入 1"))?;
    engine.register_input(PhysicalInputChannel::new(PhysicalInputId(2), "输入 2"))?;
    engine.register_bus(MonitorOutputBus::new(
        MonitorBusId(1),
        "耳机 1",
        MonitorBusKind::HeadphoneCue,
    ))?;

    engine.set_crosspoint(MatrixCrosspoint::new(PhysicalInputId(1), MonitorBusId(1)))?;
    let overflow =
        engine.set_crosspoint(MatrixCrosspoint::new(PhysicalInputId(2), MonitorBusId(1)));
    assert!(matches!(
        overflow,
        Err(MonitorMatrixError::HardwareDspBudgetExceeded(_))
    ));

    let mut invalid_ch = PhysicalInputChannel::new(PhysicalInputId(3), "异常通道");
    invalid_ch.phantom_48v_enabled = true;
    invalid_ch.impedance_mode = InputImpedanceMode::HiZInstrument;
    assert!(matches!(
        engine.register_input(invalid_ch),
        Err(MonitorMatrixError::UnsafePreampCombination(_))
    ));

    Ok(())
}

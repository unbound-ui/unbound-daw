use super::*;

fn sample_capabilities() -> AsioHardwareCapabilities {
    let mut rates = BTreeSet::new();
    rates.insert(44_100);
    rates.insert(48_000);
    rates.insert(96_000);
    AsioHardwareCapabilities {
        device_name: "ProAudio USB 8x8".to_string(),
        max_input_channels: 8,
        max_output_channels: 8,
        supports_input_monitor: true,
        supports_gain_control: true,
        supports_pan_control: true,
        supports_phase_invert: true,
        supports_hardware_mute: true,
        min_gain_db: -96.0,
        max_gain_db: 12.0,
        supported_sample_rates: rates,
        min_buffer_frames: 32,
        max_buffer_frames: 1024,
        max_dsp_ops_per_frame: 128,
    }
}

fn build_basic_matrix() -> Result<DirectMonitorMatrix, AsioMonitorError> {
    let mut matrix = DirectMonitorMatrix::new(sample_capabilities(), 48_000, 64)?;
    matrix.register_input(InputChannelSpec {
        channel_index: 0,
        label: "人声话筒 1".to_string(),
        is_stereo_linked: false,
        partner_index: None,
        record_armed: true,
        mode: DirectMonitorMode::AutoOnRecord,
    })?;
    matrix.register_input(InputChannelSpec {
        channel_index: 1,
        label: "吉他直入 2".to_string(),
        is_stereo_linked: false,
        partner_index: None,
        record_armed: false,
        mode: DirectMonitorMode::AlwaysOn,
    })?;
    matrix.register_output(OutputBusSpec {
        output_index: 0,
        label: "主监听输出 1-2".to_string(),
        is_stereo_bus: true,
        trim_db: 0.0,
        master_mute: false,
        headphone_cue: false,
    })?;
    matrix.register_output(OutputBusSpec {
        output_index: 1,
        label: "歌手耳机返送 3-4".to_string(),
        is_stereo_bus: true,
        trim_db: -3.0,
        master_mute: false,
        headphone_cue: true,
    })?;
    Ok(matrix)
}

#[test]
fn test_capabilities_validation_rejects_bad_configs() {
    let mut caps = sample_capabilities();
    caps.device_name = "   ".to_string();
    assert!(matches!(
        DirectMonitorMatrix::new(caps, 48_000, 64),
        Err(AsioMonitorError::EmptyName(_))
    ));

    let mut caps2 = sample_capabilities();
    caps2.min_gain_db = 6.0;
    caps2.max_gain_db = 6.0;
    assert!(matches!(
        DirectMonitorMatrix::new(caps2, 48_000, 64),
        Err(AsioMonitorError::InvalidGainBounds { .. })
    ));

    let mut caps3 = sample_capabilities();
    caps3.supported_sample_rates.clear();
    assert!(matches!(
        DirectMonitorMatrix::new(caps3, 48_000, 64),
        Err(AsioMonitorError::EmptySampleRateSet)
    ));

    assert!(matches!(
        DirectMonitorMatrix::new(sample_capabilities(), 192_000, 64),
        Err(AsioMonitorError::UnsupportedSampleRate(192_000))
    ));

    assert!(matches!(
        DirectMonitorMatrix::new(sample_capabilities(), 48_000, 16),
        Err(AsioMonitorError::HardwareBufferNotSupported { .. })
    ));
}

#[test]
fn test_db_and_linear_roundtrip() -> Result<(), AsioMonitorError> {
    let lin = db_to_linear(0.0)?;
    assert!((lin - 1.0).abs() < 1e-12);
    let back = linear_to_db(lin)?;
    assert!(back.abs() < 1e-12);

    let quiet = db_to_linear(-120.0)?;
    assert_eq!(quiet, 0.0);
    let floor_db = linear_to_db(0.0)?;
    assert_eq!(floor_db, -120.0);

    assert!(matches!(
        db_to_linear(f64::NAN),
        Err(AsioMonitorError::InvalidGainDb(_))
    ));
    assert!(matches!(
        linear_to_db(-0.5),
        Err(AsioMonitorError::InvalidLinearGain(_))
    ));
    Ok(())
}

#[test]
fn test_pan_laws_center_and_extremes() -> Result<(), AsioMonitorError> {
    let (l_lin, r_lin) = compute_pan_coefficients(0.0, PanLaw::Linear)?;
    assert!((l_lin - 0.5).abs() < 1e-12);
    assert!((r_lin - 0.5).abs() < 1e-12);

    let (l_eq, r_eq) = compute_pan_coefficients(0.0, PanLaw::EqualPowerMinus3Db)?;
    assert!((l_eq * l_eq + r_eq * r_eq - 1.0).abs() < 1e-12);
    assert!((l_eq - r_eq).abs() < 1e-12);

    let (l_hard, r_hard) = compute_pan_coefficients(-1.0, PanLaw::EqualPowerMinus3Db)?;
    assert!((l_hard - 1.0).abs() < 1e-12);
    assert!(r_hard.abs() < 1e-12);

    let (l_cp, r_cp) = compute_pan_coefficients(0.0, PanLaw::ConstantPowerMinus4_5Db)?;
    assert!((l_cp - r_cp).abs() < 1e-12);

    let (l_bal, r_bal) = compute_pan_coefficients(1.0, PanLaw::BalancedMinus6Db)?;
    assert!(l_bal.abs() < 1e-12);
    assert!((r_bal - 1.0).abs() < 1e-12);

    assert!(matches!(
        compute_pan_coefficients(1.25, PanLaw::Linear),
        Err(AsioMonitorError::InvalidPan(_))
    ));
    Ok(())
}

#[test]
fn test_auto_on_record_and_solo_isolation() -> Result<(), AsioMonitorError> {
    let mut matrix = build_basic_matrix()?;
    let route_vocal = CrosspointId::new(0, 0);
    let route_guitar = CrosspointId::new(1, 0);

    matrix.set_crosspoint(
        route_vocal,
        CrosspointState {
            gain_db: 0.0,
            pan: 0.0,
            pan_law: PanLaw::Linear,
            polarity: ChannelPolarity::Normal,
            muted: false,
            solo: false,
            enabled: true,
        },
    )?;
    matrix.set_crosspoint(
        route_guitar,
        CrosspointState {
            gain_db: 0.0,
            pan: -1.0,
            pan_law: PanLaw::Linear,
            polarity: ChannelPolarity::Inverted,
            muted: false,
            solo: false,
            enabled: true,
        },
    )?;

    let v_on = matrix.evaluate_route(route_vocal)?;
    assert!(!v_on.is_silent());

    matrix.set_record_armed(0, false)?;
    let v_off = matrix.evaluate_route(route_vocal)?;
    assert!(v_off.is_silent());

    matrix.set_record_armed(0, true)?;
    let mut solo_state = CrosspointState::default();
    solo_state.solo = true;
    solo_state.pan_law = PanLaw::Linear;
    matrix.set_crosspoint(route_vocal, solo_state)?;

    let g_muted_by_solo = matrix.evaluate_route(route_guitar)?;
    assert!(g_muted_by_solo.is_silent());
    assert_eq!(matrix.active_solo_inputs().len(), 1);

    matrix.clear_all_solo();
    assert!(matrix.active_solo_inputs().is_empty());
    let g_restored = matrix.evaluate_route(route_guitar)?;
    assert!((g_restored.left_linear + 1.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn test_stereo_frame_mixdown_and_output_mute() -> Result<(), AsioMonitorError> {
    let mut matrix = build_basic_matrix()?;
    matrix.set_crosspoint(
        CrosspointId::new(0, 0),
        CrosspointState {
            enabled: true,
            gain_db: 0.0,
            pan: -1.0,
            pan_law: PanLaw::Linear,
            polarity: ChannelPolarity::Normal,
            muted: false,
            solo: false,
        },
    )?;
    matrix.set_crosspoint(
        CrosspointId::new(1, 0),
        CrosspointState {
            enabled: true,
            gain_db: 0.0,
            pan: 1.0,
            pan_law: PanLaw::Linear,
            polarity: ChannelPolarity::Normal,
            muted: false,
            solo: false,
        },
    )?;

    let mut samples = BTreeMap::new();
    samples.insert(0, 0.75);
    samples.insert(1, -0.25);

    let (l, r) = matrix.mix_frame_stereo(0, &samples)?;
    assert!((l - 0.75).abs() < 1e-12);
    assert!((r + 0.25).abs() < 1e-12);

    matrix.set_output_mute(0, true)?;
    let (lm, rm) = matrix.mix_frame_stereo(0, &samples)?;
    assert_eq!(lm, 0.0);
    assert_eq!(rm, 0.0);
    Ok(())
}

#[test]
fn test_hardware_budget_and_feature_guards() -> Result<(), AsioMonitorError> {
    let mut matrix = build_basic_matrix()?;
    matrix.set_crosspoint(
        CrosspointId::new(0, 0),
        CrosspointState {
            pan: 0.5,
            polarity: ChannelPolarity::Inverted,
            ..CrosspointState::default()
        },
    )?;
    let report = matrix.validate_budget()?;
    assert!(report.within_budget);
    assert_eq!(report.active_crosspoints, 1);
    assert_eq!(report.estimated_ops_per_frame, 11);

    let mut tight_caps = sample_capabilities();
    tight_caps.max_dsp_ops_per_frame = 5;
    tight_caps.supports_phase_invert = false;
    let mut tight_matrix = DirectMonitorMatrix::new(tight_caps, 48_000, 64)?;
    tight_matrix.register_input(InputChannelSpec {
        channel_index: 0,
        label: "输入 1".to_string(),
        is_stereo_linked: false,
        partner_index: None,
        record_armed: true,
        mode: DirectMonitorMode::AlwaysOn,
    })?;
    tight_matrix.register_output(OutputBusSpec {
        output_index: 0,
        label: "输出 1".to_string(),
        is_stereo_bus: true,
        trim_db: 0.0,
        master_mute: false,
        headphone_cue: false,
    })?;

    assert!(matches!(
        tight_matrix.set_crosspoint(
            CrosspointId::new(0, 0),
            CrosspointState {
                polarity: ChannelPolarity::Inverted,
                ..CrosspointState::default()
            }
        ),
        Err(AsioMonitorError::UnsupportedFeature(_))
    ));

    tight_matrix.set_crosspoint(CrosspointId::new(0, 0), CrosspointState::default())?;
    assert!(matches!(
        tight_matrix.validate_budget(),
        Err(AsioMonitorError::HardwareBudgetExceeded { .. })
    ));
    Ok(())
}

#[test]
fn test_stereo_link_alignment_and_snapshot_restore() -> Result<(), AsioMonitorError> {
    let mut matrix = build_basic_matrix()?;
    assert!(matches!(
        matrix.register_input(InputChannelSpec {
            channel_index: 2,
            label: "非法配对输入".to_string(),
            is_stereo_linked: true,
            partner_index: Some(5),
            record_armed: false,
            mode: DirectMonitorMode::AlwaysOn,
        }),
        Err(AsioMonitorError::StereoPairMisaligned { left: 2, right: 5 })
    ));

    matrix.register_input(InputChannelSpec {
        channel_index: 2,
        label: "合成器左".to_string(),
        is_stereo_linked: true,
        partner_index: Some(3),
        record_armed: false,
        mode: DirectMonitorMode::AlwaysOn,
    })?;
    matrix.set_crosspoint(CrosspointId::new(2, 1), CrosspointState::default())?;

    let snapshot = matrix.capture_snapshot();
    matrix.remove_crosspoint(CrosspointId::new(2, 1))?;
    assert_eq!(matrix.summary().crosspoint_count, 0);

    matrix.restore_snapshot(&snapshot)?;
    assert_eq!(matrix.summary().crosspoint_count, 1);

    let mut bad_snapshot = snapshot;
    bad_snapshot.schema_version = 99;
    assert!(matches!(
        matrix.restore_snapshot(&bad_snapshot),
        Err(AsioMonitorError::SnapshotVersionMismatch {
            expected: 1,
            actual: 99
        })
    ));
    Ok(())
}

#[test]
fn test_error_messages_are_chinese() {
    let err = AsioMonitorError::UnknownInputChannel(7);
    let msg = err.to_string();
    assert!(msg.contains("未找到输入通道"));
    let err2 = AsioMonitorError::HardwareBudgetExceeded {
        required_ops: 200,
        max_ops: 128,
    };
    assert!(err2.to_string().contains("算力预算超限"));
}

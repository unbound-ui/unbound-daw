use super::{
    CalibrationPolicy, PolarityState, RoomDelayTrimError, RoomEnvironmentSpec, RoomLayoutSpec,
    SpeakerChannelId, SpeakerChannelSpec, SpeakerPosition, SplCalibrationTarget,
};

fn default_env(target: SplCalibrationTarget) -> RoomEnvironmentSpec {
    RoomEnvironmentSpec {
        temperature_c: 20.0,
        relative_humidity_pct: 50.0,
        sample_rate_hz: 48_000,
        reference_spl_target: target,
        max_delay_samples: 4_800,
        max_trim_db: 12.0,
    }
}

fn sample_surround_layout() -> RoomLayoutSpec {
    RoomLayoutSpec {
        environment: default_env(SplCalibrationTarget::Standard79Dbc),
        policy: CalibrationPolicy::default(),
        channels: vec![
            SpeakerChannelSpec {
                channel: SpeakerChannelId::Left,
                position: SpeakerPosition::new(-1.5, 2.598, 0.0),
                measured_spl_dbc: 79.0,
                polarity: PolarityState::Normal,
                enabled: true,
            },
            SpeakerChannelSpec {
                channel: SpeakerChannelId::Right,
                position: SpeakerPosition::new(1.5, 2.598, 0.0),
                measured_spl_dbc: 78.0,
                polarity: PolarityState::Normal,
                enabled: true,
            },
            SpeakerChannelSpec {
                channel: SpeakerChannelId::Center,
                position: SpeakerPosition::new(0.0, 2.8, 0.0),
                measured_spl_dbc: 79.2,
                polarity: PolarityState::Normal,
                enabled: true,
            },
            SpeakerChannelSpec {
                channel: SpeakerChannelId::Lfe,
                position: SpeakerPosition::new(0.5, 2.2, -0.5),
                measured_spl_dbc: 88.5,
                polarity: PolarityState::Normal,
                enabled: true,
            },
            SpeakerChannelSpec {
                channel: SpeakerChannelId::LeftSurround,
                position: SpeakerPosition::new(-1.8, -0.8, 0.2),
                measured_spl_dbc: 77.5,
                polarity: PolarityState::Normal,
                enabled: true,
            },
            SpeakerChannelSpec {
                channel: SpeakerChannelId::RightSurround,
                position: SpeakerPosition::new(1.8, -0.8, 0.2),
                measured_spl_dbc: 77.5,
                polarity: PolarityState::Normal,
                enabled: true,
            },
        ],
    }
}

#[test]
fn speed_of_sound_and_temperature_drift() -> Result<(), RoomDelayTrimError> {
    let env_20 = default_env(SplCalibrationTarget::Standard79Dbc);
    let c20 = env_20.speed_of_sound_mps()?;
    assert!((c20 - 343.21).abs() < 0.05);

    let env_0 = RoomEnvironmentSpec {
        temperature_c: 0.0,
        ..env_20
    };
    let c0 = env_0.speed_of_sound_mps()?;
    assert!((c0 - 331.3).abs() < 1e-6);

    let drift_ms = env_0.delay_drift_ms_for_temperature_shift(3.0, 20.0)?;
    assert!(drift_ms < 0.0);
    let lambda_1k = env_20.wavelength_m(1000.0)?;
    assert!((lambda_1k - c20 / 1000.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn arrival_time_delay_alignment_and_spl_79_trim() -> Result<(), RoomDelayTrimError> {
    let layout = sample_surround_layout();
    let matrix = layout.build_matrix()?;

    assert_eq!(matrix.total_active_channels, 6);
    assert!(matrix.reference_distance_m > 2.9);

    let left = matrix
        .entry(SpeakerChannelId::Left)
        .ok_or(RoomDelayTrimError::ChannelNotFound(SpeakerChannelId::Left))?;
    assert_eq!(left.delay_samples, 0);
    assert!(left.within_spl_tolerance);
    assert!(left.trim_db.abs() < 1e-9);

    let right = matrix
        .entry(SpeakerChannelId::Right)
        .ok_or(RoomDelayTrimError::ChannelNotFound(SpeakerChannelId::Right))?;
    assert!((right.trim_db - 1.0).abs() < 1e-9);
    assert!(!right.within_spl_tolerance);

    let center =
        matrix
            .entry(SpeakerChannelId::Center)
            .ok_or(RoomDelayTrimError::ChannelNotFound(
                SpeakerChannelId::Center,
            ))?;
    assert!(center.delay_samples > 0);
    assert!(center.delay_ms > 0.0);

    let lfe = matrix
        .entry(SpeakerChannelId::Lfe)
        .ok_or(RoomDelayTrimError::ChannelNotFound(SpeakerChannelId::Lfe))?;
    assert!((lfe.target_spl_dbc - 89.0).abs() < 1e-9);
    assert!((lfe.trim_db - 0.5).abs() < 1e-9);
    assert!(lfe.within_spl_tolerance);

    assert!(
        matrix
            .out_of_tolerance_channels()
            .contains(&SpeakerChannelId::Right)
    );
    assert!(
        matrix
            .out_of_tolerance_channels()
            .contains(&SpeakerChannelId::LeftSurround)
    );
    assert!(matrix.verify_invariants().is_ok());
    Ok(())
}

#[test]
fn theatrical_85_dbc_target_and_gain_application() -> Result<(), RoomDelayTrimError> {
    let mut layout = sample_surround_layout();
    layout.environment.reference_spl_target = SplCalibrationTarget::Theatrical85Dbc;
    for spec in &mut layout.channels {
        spec.measured_spl_dbc = if spec.channel.is_lfe() { 95.0 } else { 85.0 };
    }
    let matrix = layout.build_matrix()?;
    assert!(matrix.out_of_tolerance_channels().is_empty());

    let out = matrix.apply_gain_and_polarity(SpeakerChannelId::Left, 0.5)?;
    assert!((out - 0.5).abs() < 1e-9);

    let warmer = matrix.recalculate_for_temperature(&layout, 30.0)?;
    assert!(warmer.speed_of_sound_mps > matrix.speed_of_sound_mps);
    assert!(warmer.summary_report().contains("环境温度 30.0℃"));
    Ok(())
}

#[test]
fn polarity_inversion_detection_and_policy_enforcement() -> Result<(), RoomDelayTrimError> {
    let mut layout = sample_surround_layout();
    layout.channels[0].polarity = PolarityState::Inverted;

    let matrix = layout.build_matrix()?;
    assert!(matrix.inverted_channels().contains(&SpeakerChannelId::Left));
    assert!(matrix.polarity_report.has_issues());
    assert_eq!(
        matrix.polarity_report.mismatched_pairs,
        vec![(SpeakerChannelId::Left, SpeakerChannelId::Right)]
    );

    let inverted_out = matrix.apply_gain_and_polarity(SpeakerChannelId::Left, 0.25)?;
    assert!((inverted_out + 0.25).abs() < 1e-9);

    layout.policy.require_normal_polarity = true;
    let err = layout.build_matrix();
    assert!(matches!(
        err,
        Err(RoomDelayTrimError::PolarityInvertedForbidden { .. })
    ));
    Ok(())
}

#[test]
fn disabled_channel_and_lfe_delay_bypass() -> Result<(), RoomDelayTrimError> {
    let mut layout = sample_surround_layout();
    layout.policy.align_lfe_delay = false;
    layout.channels[4].enabled = false;

    let matrix = layout.build_matrix()?;
    assert_eq!(matrix.total_active_channels, 5);
    assert!(
        matrix
            .disabled_channels
            .contains(&SpeakerChannelId::LeftSurround)
    );

    let lfe = matrix
        .entry(SpeakerChannelId::Lfe)
        .ok_or(RoomDelayTrimError::ChannelNotFound(SpeakerChannelId::Lfe))?;
    assert_eq!(lfe.delay_samples, 0);
    assert_eq!(lfe.delay_ms, 0.0);

    let err = matrix.apply_gain_and_polarity(SpeakerChannelId::LeftSurround, 0.1);
    assert!(matches!(
        err,
        Err(RoomDelayTrimError::ChannelDisabled(
            SpeakerChannelId::LeftSurround
        ))
    ));
    Ok(())
}

#[test]
fn validation_errors_are_chinese_and_exhaustive() {
    let mut layout = sample_surround_layout();
    layout.environment.temperature_c = 100.0;
    let err = layout.build_matrix();
    assert!(matches!(
        err,
        Err(RoomDelayTrimError::InvalidTemperature(_))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("环境温度超出合法范围"));
    }

    let mut dup_layout = sample_surround_layout();
    let cloned = dup_layout.channels[0].clone();
    dup_layout.channels.push(cloned);
    let err = dup_layout.build_matrix();
    assert!(matches!(
        err,
        Err(RoomDelayTrimError::DuplicateChannel(SpeakerChannelId::Left))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("重复声道"));
    }

    let mut overflow_layout = sample_surround_layout();
    overflow_layout.environment.max_delay_samples = 2;
    let err = overflow_layout.build_matrix();
    assert!(matches!(err, Err(RoomDelayTrimError::DelayOverflow { .. })));

    let mut trim_layout = sample_surround_layout();
    trim_layout.channels[1].measured_spl_dbc = 60.0;
    let err = trim_layout.build_matrix();
    assert!(matches!(
        err,
        Err(RoomDelayTrimError::TrimOutOfRange { .. })
    ));

    let empty = RoomLayoutSpec {
        environment: default_env(SplCalibrationTarget::Standard79Dbc),
        policy: CalibrationPolicy::default(),
        channels: Vec::new(),
    };
    assert!(matches!(
        empty.build_matrix(),
        Err(RoomDelayTrimError::EmptyLayout)
    ));
}

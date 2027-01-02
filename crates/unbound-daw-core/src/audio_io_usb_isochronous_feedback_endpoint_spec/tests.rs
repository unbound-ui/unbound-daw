use super::*;

fn hs_cfg(raw_id: u16, rate_hz: u32) -> FeedbackResult<AudioStreamConfig> {
    let stream_id = StreamId::new(raw_id)?;
    let data_ep = EndpointAddress::new(
        1,
        EndpointDirection::HostToDeviceOut,
        1,
        UsbBusSpeed::HighSpeed,
    )?;
    let exp_ep = EndpointAddress::new(
        1,
        EndpointDirection::DeviceToHostIn,
        1,
        UsbBusSpeed::HighSpeed,
    )?;
    let imp_ep = EndpointAddress::new(
        2,
        EndpointDirection::DeviceToHostIn,
        1,
        UsbBusSpeed::HighSpeed,
    )?;
    let nominal = FeedbackValueQ16_16::from_sample_rate_hz(rate_hz, UsbBusSpeed::HighSpeed)?;
    let max_packet_bytes =
        (nominal.ceil_samples() + 2) * 2 * SampleFormat::Pcm24In32.bytes_per_sample();
    Ok(AudioStreamConfig {
        stream_id,
        uac_version: UacVersion::Uac2,
        bus_speed: UsbBusSpeed::HighSpeed,
        sync_mode: SyncMode::Asynchronous,
        nominal_sample_rate_hz: rate_hz,
        channels: 2,
        sample_format: SampleFormat::Pcm24In32,
        max_packet_bytes,
        b_refresh: 3,
        data_endpoint: data_ep,
        explicit_feedback_endpoint: Some(exp_ep),
        implicit_feedback_endpoint: Some(imp_ep),
        max_deviation_ppm: 500,
        preferred_mode: FeedbackMode::ExplicitEndpoint,
    })
}

fn fs_cfg(raw_id: u16, rate_hz: u32) -> FeedbackResult<AudioStreamConfig> {
    let stream_id = StreamId::new(raw_id)?;
    let data_ep = EndpointAddress::new(
        3,
        EndpointDirection::HostToDeviceOut,
        1,
        UsbBusSpeed::FullSpeed,
    )?;
    let exp_ep = EndpointAddress::new(
        3,
        EndpointDirection::DeviceToHostIn,
        1,
        UsbBusSpeed::FullSpeed,
    )?;
    let nominal = FeedbackValueQ16_16::from_sample_rate_hz(rate_hz, UsbBusSpeed::FullSpeed)?;
    let max_packet_bytes =
        (nominal.ceil_samples() + 2) * 2 * SampleFormat::Pcm16.bytes_per_sample();
    Ok(AudioStreamConfig {
        stream_id,
        uac_version: UacVersion::Uac3,
        bus_speed: UsbBusSpeed::FullSpeed,
        sync_mode: SyncMode::Asynchronous,
        nominal_sample_rate_hz: rate_hz,
        channels: 2,
        sample_format: SampleFormat::Pcm16,
        max_packet_bytes,
        b_refresh: 1,
        data_endpoint: data_ep,
        explicit_feedback_endpoint: Some(exp_ep),
        implicit_feedback_endpoint: None,
        max_deviation_ppm: 500,
        preferred_mode: FeedbackMode::ExplicitEndpoint,
    })
}

#[test]
fn metadata_and_wire_constants() {
    assert_eq!(UacVersion::Uac2.display_name(), "UAC 2.0");
    assert_eq!(UacVersion::Uac3.display_name(), "UAC 3.0");
    assert_eq!(UsbBusSpeed::FullSpeed.frames_per_second(), 1_000);
    assert_eq!(UsbBusSpeed::HighSpeed.frames_per_second(), 8_000);
    assert_eq!(UsbBusSpeed::SuperSpeed.frames_per_second(), 8_000);
    assert_eq!(UsbBusSpeed::FullSpeed.nominal_interval_ns(), 1_000_000);
    assert_eq!(UsbBusSpeed::HighSpeed.nominal_interval_ns(), 125_000);
    assert_eq!(UsbBusSpeed::FullSpeed.feedback_wire_bytes(), 3);
    assert_eq!(UsbBusSpeed::HighSpeed.feedback_wire_bytes(), 4);
    assert_eq!(SampleFormat::Pcm16.bytes_per_sample(), 2);
    assert_eq!(SampleFormat::Pcm24Packed.bytes_per_sample(), 3);
    assert_eq!(SampleFormat::Pcm24In32.bytes_per_sample(), 4);
    assert_eq!(SampleFormat::Pcm32.bytes_per_sample(), 4);
    assert_eq!(SampleFormat::Float32.bytes_per_sample(), 4);
    assert!(FeedbackPacketQuality::Nominal.is_acceptable());
    assert!(FeedbackPacketQuality::SlightDrift.is_acceptable());
    assert!(!FeedbackPacketQuality::OutOfSpecRejected.is_acceptable());
    assert!(!FeedbackPacketQuality::StepJumpRejected.is_acceptable());
    assert!(!FeedbackPacketQuality::BusErrorCorrupted.is_acceptable());
}

#[test]
fn stream_config_and_endpoint_validation() -> FeedbackResult<()> {
    assert!(StreamId::new(0).is_err());
    assert!(
        EndpointAddress::new(
            0,
            EndpointDirection::HostToDeviceOut,
            1,
            UsbBusSpeed::HighSpeed
        )
        .is_err()
    );
    assert!(
        EndpointAddress::new(
            16,
            EndpointDirection::DeviceToHostIn,
            1,
            UsbBusSpeed::HighSpeed
        )
        .is_err()
    );
    assert!(
        EndpointAddress::new(
            1,
            EndpointDirection::DeviceToHostIn,
            2,
            UsbBusSpeed::FullSpeed
        )
        .is_err()
    );
    assert!(
        EndpointAddress::new(
            1,
            EndpointDirection::DeviceToHostIn,
            5,
            UsbBusSpeed::HighSpeed
        )
        .is_err()
    );
    let ep_in = EndpointAddress::new(
        2,
        EndpointDirection::DeviceToHostIn,
        1,
        UsbBusSpeed::HighSpeed,
    )?;
    assert_eq!(ep_in.encoded_address(), 0x82);
    assert_eq!(ep_in.endpoint_number(), 2);
    assert_eq!(ep_in.b_interval(), 1);

    let cfg = hs_cfg(1, 48_000)?;
    cfg.validate()?;
    assert_eq!(cfg.refresh_interval_microframes(), 8);
    let (lo, hi) = cfg.allowed_feedback_bounds()?;
    assert!(lo.raw() < hi.raw());

    let mut bad_rate = cfg.clone();
    bad_rate.nominal_sample_rate_hz = 12_345;
    assert!(bad_rate.validate().is_err());

    let mut bad_ch = cfg.clone();
    bad_ch.channels = 0;
    assert!(bad_ch.validate().is_err());

    let mut bad_refresh = cfg.clone();
    bad_refresh.b_refresh = 10;
    assert!(bad_refresh.validate().is_err());

    let mut bad_ppm = cfg.clone();
    bad_ppm.max_deviation_ppm = 9_999;
    assert!(bad_ppm.validate().is_err());

    let mut bad_sync = cfg.clone();
    bad_sync.sync_mode = SyncMode::Synchronous;
    assert!(bad_sync.validate().is_err());

    let mut bad_pkt = cfg.clone();
    bad_pkt.max_packet_bytes = 8;
    assert!(bad_pkt.validate().is_err());

    let mut no_fb = cfg.clone();
    no_fb.explicit_feedback_endpoint = None;
    no_fb.implicit_feedback_endpoint = None;
    assert!(no_fb.validate().is_err());
    no_fb.preferred_mode = FeedbackMode::HoldoverFreeRun;
    no_fb.validate()?;
    Ok(())
}

#[test]
fn q16_16_and_q10_14_codec_round_trip() -> FeedbackResult<()> {
    let q_48k = FeedbackValueQ16_16::from_sample_rate_hz(48_000, UsbBusSpeed::HighSpeed)?;
    assert_eq!(q_48k.integer_part(), 6);
    assert_eq!(q_48k.fractional_part(), 0);
    assert_eq!(q_48k.to_sample_rate_hz(UsbBusSpeed::HighSpeed)?, 48_000);
    assert_eq!(
        FeedbackValueQ16_16::from_le_bytes_uac23(&q_48k.to_le_bytes_uac23())?,
        q_48k
    );
    assert!(FeedbackValueQ16_16::from_le_bytes_uac23(&[0, 1]).is_err());
    assert!(FeedbackValueQ16_16::from_raw(0).is_err());

    let q_44k1 = FeedbackValueQ16_16::from_sample_rate_hz(44_100, UsbBusSpeed::HighSpeed)?;
    assert_eq!(q_44k1.integer_part(), 5);
    assert_eq!(q_44k1.ceil_samples(), 6);
    let est = q_44k1.to_sample_rate_hz(UsbBusSpeed::HighSpeed)?;
    assert!((44_099..=44_101).contains(&est));

    let shifted = q_48k.apply_ppm_offset(250)?;
    assert!((240..=260).contains(&shifted.deviation_ppm(q_48k)));
    assert!(shifted.validate_against_nominal(q_48k, 500).is_ok());
    assert!(shifted.validate_against_nominal(q_48k, 100).is_err());

    let q_fs = FeedbackValueQ16_16::from_sample_rate_hz(48_000, UsbBusSpeed::FullSpeed)?;
    let fs_decoded = FeedbackValueQ16_16::from_le_bytes_fs_q10_14(&q_fs.to_le_bytes_fs_q10_14())?;
    assert_eq!(
        fs_decoded.to_sample_rate_hz(UsbBusSpeed::FullSpeed)?,
        48_000
    );
    assert!(FeedbackValueQ16_16::from_le_bytes_fs_q10_14(&[0, 0]).is_err());
    assert!(FeedbackValueQ16_16::from_le_bytes_fs_q10_14(&[0, 0, 0]).is_err());
    Ok(())
}

#[test]
fn microframe_scheduler_fractional_and_clamping() -> FeedbackResult<()> {
    let cfg_44 = hs_cfg(2, 44_100)?;
    let mut sched = MicroframeScheduler::new(&cfg_44)?;
    let (packets, summary) = sched.build_schedule_window(800, FeedbackMode::ExplicitEndpoint)?;
    assert_eq!(packets.len(), 800);
    assert_eq!(summary.min_samples_per_packet, 5);
    assert_eq!(summary.max_samples_per_packet, 6);
    assert!(summary.nominal_plus_one_count > 0);
    assert!((44_090..=44_110).contains(&summary.effective_rate_hz));
    assert_eq!(sched.total_packets_scheduled(), 800);
    assert_eq!(sched.total_samples_scheduled(), summary.total_samples);
    assert_eq!(sched.total_bytes_scheduled(), summary.total_bytes);
    assert_eq!(
        sched
            .schedule_frame_bundle_1ms(FeedbackMode::ExplicitEndpoint)
            .len(),
        8
    );

    let mut cfg_tight = hs_cfg(3, 48_000)?;
    cfg_tight.max_packet_bytes = 6 * cfg_tight.bytes_per_frame();
    let mut tight = MicroframeScheduler::new(&cfg_tight)?;
    tight.set_active_feedback(FeedbackValueQ16_16::from_sample_rate_hz(
        56_000,
        UsbBusSpeed::HighSpeed,
    )?);
    let (_pkts, sum) = tight.build_schedule_window(16, FeedbackMode::ExplicitEndpoint)?;
    assert!(sum.clamped_packet_count > 0);
    assert_eq!(
        tight.clamped_packets_total(),
        sum.clamped_packet_count as u64
    );
    assert!(
        tight
            .build_schedule_window(0, FeedbackMode::ExplicitEndpoint)
            .is_err()
    );

    tight.reset(cfg_tight.nominal_feedback_q16()?);
    assert_eq!(tight.next_microframe_index(), 0);
    Ok(())
}

#[test]
fn implicit_estimator_and_mode_switcher() -> FeedbackResult<()> {
    assert!(ImplicitFeedbackEstimator::new(0).is_err());
    let mut est = ImplicitFeedbackEstimator::new(4)?;
    assert!(est.observe_in_packet(0, 1).is_err());
    for i in 1..=4u64 {
        let _ = est.observe_in_packet(6, i)?;
    }
    assert!(est.is_window_full());
    assert_eq!(est.sample_count_in_window(), 4);
    assert_eq!(est.last_update_microframe(), Some(4));
    est.reset();
    assert!(est.current_estimate().is_none());

    assert!(SwitchPolicy::new(FeedbackMode::ExplicitEndpoint, 0, 10, 2, 2, 4).is_err());
    let policy = SwitchPolicy::new(FeedbackMode::ExplicitEndpoint, 20, 20, 3, 2, 10)?;
    let mut ctrl = FeedbackSwitchController::new(policy, true, true);
    assert_eq!(ctrl.active_mode(), FeedbackMode::ExplicitEndpoint);
    assert!(ctrl.record_implicit_result(1, true).is_none());
    assert!(ctrl.record_explicit_result(2, false).is_none());
    let fallback = ctrl.record_explicit_result(3, false);
    assert!(matches!(
        fallback.map(|t| (t.to_mode, t.reason)),
        Some((
            FeedbackMode::ImplicitFeedback,
            SwitchReason::ExplicitOutOfSpecFallback
        ))
    ));
    assert!(ctrl.record_explicit_result(10, true).is_none());
    assert!(ctrl.record_explicit_result(11, true).is_none());
    let recover = ctrl.record_explicit_result(15, true);
    assert!(matches!(
        recover.map(|t| (t.to_mode, t.reason)),
        Some((
            FeedbackMode::ExplicitEndpoint,
            SwitchReason::RecoveredToPreferred
        ))
    ));
    let hold = ctrl.tick_timeouts(100);
    assert!(matches!(
        hold.map(|t| (t.to_mode, t.reason)),
        Some((
            FeedbackMode::HoldoverFreeRun,
            SwitchReason::BothLostHoldover
        ))
    ));
    assert!(ctrl.transition_count() >= 3);
    assert!(!ctrl.mode_counters().is_empty());
    assert!(
        ctrl.set_preferred_mode(FeedbackMode::ImplicitFeedback, 110)
            .is_some()
    );
    ctrl.reset(FeedbackMode::ExplicitEndpoint);
    assert_eq!(ctrl.transition_count(), 0);
    Ok(())
}

#[test]
fn fifo_loop_filter_underrun_and_overrun() -> FeedbackResult<()> {
    let cfg = LoopFilterConfig::standard_for_rate(48_000)?;
    cfg.validate()?;
    let mut bad = cfg;
    bad.capacity_samples = 8;
    assert!(bad.validate().is_err());

    let base_fb = FeedbackValueQ16_16::from_sample_rate_hz(48_000, UsbBusSpeed::HighSpeed)?;
    let mut fifo = FifoWatermarkController::new(cfg)?;
    let mut out = fifo.step(6, 6, base_fb)?;
    assert_eq!(out.health_state, FifoHealthState::Healthy);

    for _ in 0..45 {
        out = fifo.step(4, 12, base_fb)?;
    }
    assert!(out.correction_ppm > 0);
    assert!(fifo.underrun_count() > 0);

    fifo.reset();
    assert_eq!(fifo.integral_ppm(), 0);
    for _ in 0..60 {
        out = fifo.step(14, 4, base_fb)?;
    }
    assert!(out.correction_ppm < 0);
    assert!(fifo.overrun_count() > 0);
    assert_eq!(out.health_state, FifoHealthState::OverrunOccurred);
    Ok(())
}

#[test]
fn jitter_monitor_stats_and_alerts() -> FeedbackResult<()> {
    assert!(JitterOverloadMonitor::new(UsbBusSpeed::HighSpeed, 0, 10_000, 4).is_err());
    let mut mon = JitterOverloadMonitor::new(UsbBusSpeed::HighSpeed, 5_000, 20_000, 4)?;
    assert!(mon.observe_timestamp(0, 0).is_none());
    assert!(mon.observe_timestamp(1, 125_000).is_none());
    assert!(matches!(
        mon.observe_timestamp(2, 257_000).as_ref().map(|a| a.kind),
        Some(AlertKind::JitterWarning)
    ));
    assert!(mon.observe_timestamp(3, 390_000).is_none());
    assert!(matches!(
        mon.observe_timestamp(4, 550_000).as_ref().map(|a| a.kind),
        Some(AlertKind::JitterCritical)
    ));
    let stats = mon.stats();
    assert_eq!(stats.sample_count, 4);
    assert!(stats.rms_jitter_ns > 0);
    assert!(mon.active_severities().contains(&AlertSeverity::Critical));
    mon.clear_active_severities();
    assert!(mon.active_severities().is_empty());
    mon.reset();
    assert!(mon.alerts().is_empty());
    Ok(())
}

#[test]
fn engine_end_to_end_and_error_localization() -> FeedbackResult<()> {
    let mut engine = UsbIsochronousFeedbackEngine::new();
    let cfg_hs = hs_cfg(1, 48_000)?;
    let cfg_fs = fs_cfg(2, 48_000)?;
    let loop_cfg = LoopFilterConfig::standard_for_rate(48_000)?;

    engine.register_stream(
        cfg_hs.clone(),
        loop_cfg,
        SwitchPolicy::standard(FeedbackMode::ExplicitEndpoint),
        8,
        300,
        5_000,
        20_000,
    )?;
    assert!(
        engine
            .register_stream(
                cfg_hs.clone(),
                loop_cfg,
                SwitchPolicy::standard(FeedbackMode::ExplicitEndpoint),
                8,
                300,
                5_000,
                20_000
            )
            .is_err()
    );
    engine.register_stream(
        cfg_fs.clone(),
        loop_cfg,
        SwitchPolicy::standard(FeedbackMode::ExplicitEndpoint),
        4,
        300,
        20_000,
        80_000,
    )?;
    assert_eq!(engine.stream_count(), 2);
    assert_eq!(engine.list_stream_ids().len(), 2);
    engine.select_active_stream(cfg_fs.stream_id)?;
    assert_eq!(engine.active_stream_id(), Some(cfg_fs.stream_id));

    let fs_nom = cfg_fs.nominal_feedback_q16()?;
    assert_eq!(
        engine
            .process_explicit_feedback_bytes(cfg_fs.stream_id, &fs_nom.to_le_bytes_fs_q10_14(), 0)?
            .quality,
        FeedbackPacketQuality::Nominal
    );

    let hs_nom = cfg_hs.nominal_feedback_q16()?;
    assert_eq!(
        engine
            .process_explicit_feedback_bytes(
                cfg_hs.stream_id,
                &hs_nom.apply_ppm_offset(80)?.to_le_bytes_uac23(),
                1
            )?
            .quality,
        FeedbackPacketQuality::SlightDrift
    );
    assert_eq!(
        engine
            .process_explicit_feedback_bytes(
                cfg_hs.stream_id,
                &hs_nom.apply_ppm_offset(450)?.to_le_bytes_uac23(),
                2
            )?
            .quality,
        FeedbackPacketQuality::StepJumpRejected
    );
    assert_eq!(
        engine
            .process_explicit_feedback_bytes(
                cfg_hs.stream_id,
                &hs_nom.apply_ppm_offset(1_200)?.to_le_bytes_uac23(),
                3
            )?
            .quality,
        FeedbackPacketQuality::OutOfSpecRejected
    );
    assert_eq!(
        engine
            .process_explicit_feedback_bytes(cfg_hs.stream_id, &[1, 2], 4)?
            .quality,
        FeedbackPacketQuality::BusErrorCorrupted
    );
    assert_eq!(engine.accepted_feedback_count(cfg_hs.stream_id)?, 1);
    assert_eq!(engine.rejected_feedback_count(cfg_hs.stream_id)?, 3);

    for i in 0..8u64 {
        let _ = engine.process_implicit_in_packet(cfg_hs.stream_id, 6, i + 5)?;
        let _ = engine.tick_microframe(cfg_hs.stream_id, i * 125_000, 6, 6)?;
    }
    let (_p, sum) = engine.build_schedule_window(cfg_hs.stream_id, 64)?;
    assert_eq!(sum.packet_count, 64);
    assert_eq!(
        engine
            .snapshot_telemetry(cfg_hs.stream_id)?
            .total_packets_scheduled,
        72
    );
    assert_eq!(engine.export_diagnostic_lines(cfg_hs.stream_id)?.len(), 9);
    let _ = engine.set_preferred_mode(cfg_hs.stream_id, FeedbackMode::ImplicitFeedback, 100)?;
    engine.reset_stream(cfg_hs.stream_id)?;
    engine.unregister_stream(cfg_fs.stream_id)?;
    assert_eq!(engine.stream_count(), 1);

    let errs = vec![
        FeedbackError::InvalidStreamId(0),
        FeedbackError::InvalidEndpoint {
            ep_num: 20,
            interval: 9,
        },
        FeedbackError::UnsupportedSampleRate(11_025),
        FeedbackError::InvalidConfig("配置异常".to_string()),
        FeedbackError::ZeroFeedbackValue,
        FeedbackError::FeedbackOutOfRange {
            raw_q16: 1,
            deviation_ppm: -900,
        },
        FeedbackError::ByteLengthMismatch {
            expected: 4,
            actual: 2,
        },
        FeedbackError::InvalidFifoConfig("容量不足".to_string()),
        FeedbackError::InvalidHysteresis("阈值错误".to_string()),
        FeedbackError::InvalidJitterThresholds {
            warn_ns: 10,
            critical_ns: 5,
        },
        FeedbackError::DuplicateStreamId(1),
        FeedbackError::StreamNotFound(2),
        FeedbackError::ArithmeticOverflow("溢出"),
        FeedbackError::EmptyScheduleWindow,
    ];
    for e in errs {
        assert!(
            e.to_string()
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
    Ok(())
}

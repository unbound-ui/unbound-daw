use super::{
    BypassMode, ControlEventKind, ControlEventRecord, DeadlinePolicy, FrameAcceptDecision,
    HandshakeMachine, HandshakeState, IpcSpecError, OutputDisposition, RealtimeCircuitBreaker,
    RegionSection, SandboxHelloAck, SandboxSessionSupervisor, ShmLayoutConfig, ShmRegionLayout,
    SupervisorHealth, build_verified_frame_header, cache_line_bytes, fill_fail_safe_silence,
    frame_magic, shm_magic, spec_abi_version, verify_frame_header,
};

fn build_ready_supervisor(
    max_restarts: u32,
) -> Result<(SandboxSessionSupervisor, ShmRegionLayout), IpcSpecError> {
    let layout = ShmRegionLayout::compute(ShmLayoutConfig::default_stereo())?;
    let policy = DeadlinePolicy {
        sample_rate_hz: 48_000,
        block_frames: 256,
        budget_ratio_percent: 75,
        consecutive_timeout_trip: 2,
        recovery_probe_blocks: 2,
    };
    let mut supervisor = SandboxSessionSupervisor::new(layout.clone(), policy, max_restarts)?;
    supervisor.handshake_mut().begin_launch()?;
    let hello = supervisor.handshake_mut().mark_process_started()?;
    supervisor.handshake_mut().receive_ack(SandboxHelloAck {
        magic: hello.magic,
        abi_version: hello.abi_version,
        restart_epoch: hello.restart_epoch,
        layout_fingerprint: hello.layout_fingerprint,
        total_bytes: hello.total_bytes,
    })?;
    supervisor.handshake_mut().confirm_ready()?;
    Ok((supervisor, layout))
}

#[test]
fn layout_computes_cache_line_aligned_non_overlapping_sections() -> Result<(), IpcSpecError> {
    let layout = ShmRegionLayout::compute(ShmLayoutConfig::default_stereo())?;
    assert_eq!(layout.magic(), shm_magic());
    assert_eq!(layout.abi_version(), spec_abi_version());
    assert_eq!(layout.cache_line_bytes(), cache_line_bytes());
    assert_eq!(layout.cache_line_bytes(), 64);
    assert_eq!(layout.sections().len(), 6);
    assert!(layout.verify_non_overlapping_aligned().is_ok());

    for span in layout.sections().values() {
        assert_eq!(span.offset % 64, 0);
        assert!(span.size > 0);
    }

    let in_slot0_ch0 = layout.audio_input_plane_offset(0, 0)?;
    let in_slot0_ch1 = layout.audio_input_plane_offset(0, 1)?;
    let out_slot1_ch1 = layout.audio_output_plane_offset(1, 1)?;
    let midi_slot0 = layout.control_slot_offset(RegionSection::MidiInputRing, 0)?;
    let param_slot3 = layout.control_slot_offset(RegionSection::ParamOutputRing, 3)?;

    assert_eq!(in_slot0_ch0 % 64, 0);
    assert_eq!(in_slot0_ch1 % 64, 0);
    assert!(in_slot0_ch1 > in_slot0_ch0);
    assert_eq!(out_slot1_ch1 % 64, 0);
    assert!(midi_slot0 < param_slot3);
    assert!(layout.section_span(RegionSection::Header).is_some());
    Ok(())
}

#[test]
fn layout_rejects_invalid_power_of_two_and_bounds_overflow() -> Result<(), IpcSpecError> {
    let bad_slots = ShmLayoutConfig {
        audio_ring_slots: 3,
        ..ShmLayoutConfig::default_stereo()
    };
    assert!(matches!(
        ShmRegionLayout::compute(bad_slots),
        Err(IpcSpecError::InvalidRingSlotCount { slots: 3, .. })
    ));

    let bad_channels = ShmLayoutConfig {
        input_channels: 0,
        ..ShmLayoutConfig::default_stereo()
    };
    assert!(matches!(
        ShmRegionLayout::compute(bad_channels),
        Err(IpcSpecError::InvalidChannelCount { channels: 0, .. })
    ));

    let bad_limit = ShmLayoutConfig {
        max_region_bytes: 256,
        ..ShmLayoutConfig::default_stereo()
    };
    let limit_err = ShmRegionLayout::compute(bad_limit);
    assert!(matches!(
        limit_err,
        Err(IpcSpecError::RegionExceedsLimit { .. })
    ));
    if let Err(err) = limit_err {
        assert!(err.to_string().contains("共享内存区总大小"));
    }

    let layout = ShmRegionLayout::compute(ShmLayoutConfig::default_stereo())?;
    assert!(matches!(
        layout.validate_slice_bounds(layout.total_bytes(), 16),
        Err(IpcSpecError::SliceOutOfBounds { .. })
    ));
    assert!(matches!(
        layout.audio_input_plane_offset(4, 0),
        Err(IpcSpecError::SlotIndexOutOfRange {
            slot: 4,
            slot_count: 4
        })
    ));
    assert!(matches!(
        layout.audio_output_plane_offset(0, 2),
        Err(IpcSpecError::ChannelIndexOutOfRange {
            channel: 2,
            channel_count: 2
        })
    ));
    assert!(matches!(
        layout.control_slot_offset(RegionSection::Header, 0),
        Err(IpcSpecError::InvalidControlSection)
    ));
    Ok(())
}

#[test]
fn handshake_state_machine_transitions_and_mismatch_rejection() -> Result<(), IpcSpecError> {
    let layout = ShmRegionLayout::compute(ShmLayoutConfig::default_stereo())?;
    let mut machine = HandshakeMachine::new(&layout, 1);
    assert_eq!(machine.state(), HandshakeState::Disconnected);
    assert!(matches!(
        machine.confirm_ready(),
        Err(IpcSpecError::InvalidHandshakeTransition { .. })
    ));

    machine.begin_launch()?;
    assert_eq!(machine.state(), HandshakeState::Launching);
    let hello = machine.mark_process_started()?;
    assert_eq!(machine.state(), HandshakeState::AwaitingHello);

    let bad_ack = SandboxHelloAck {
        magic: *b"BADMAGIC",
        abi_version: hello.abi_version,
        restart_epoch: hello.restart_epoch,
        layout_fingerprint: hello.layout_fingerprint,
        total_bytes: hello.total_bytes,
    };
    assert!(matches!(
        machine.receive_ack(bad_ack),
        Err(IpcSpecError::MagicMismatch)
    ));
    assert_eq!(machine.state(), HandshakeState::Faulted);

    machine.begin_restart(2)?;
    assert_eq!(machine.state(), HandshakeState::Restarting);
    machine.begin_launch()?;
    let next_hello = machine.mark_process_started()?;
    assert_eq!(next_hello.restart_epoch, 2);
    machine.receive_ack(SandboxHelloAck {
        magic: next_hello.magic,
        abi_version: next_hello.abi_version,
        restart_epoch: 2,
        layout_fingerprint: next_hello.layout_fingerprint,
        total_bytes: next_hello.total_bytes,
    })?;
    assert_eq!(machine.state(), HandshakeState::NegotiatingLayout);
    machine.confirm_ready()?;
    assert_eq!(machine.state(), HandshakeState::Ready);
    Ok(())
}

#[test]
fn frame_header_checksum_and_sequence_detect_corruption() -> Result<(), IpcSpecError> {
    let (mut supervisor, layout) = build_ready_supervisor(3)?;
    let samples = [0.25f32, -0.5f32, 0.75f32, -0.125f32];
    let events = [
        ControlEventRecord {
            sample_offset: 0,
            channel_or_param: 1,
            value_a: 60,
            value_b: 100,
            kind: ControlEventKind::MidiNoteOn,
        },
        ControlEventRecord {
            sample_offset: 1,
            channel_or_param: 7,
            value_a: 127,
            value_b: 0,
            kind: ControlEventKind::ParamAutomation,
        },
    ];

    let header = build_verified_frame_header(1, 0, 2, 2, &samples, &events);
    assert_eq!(header.frame_magic, frame_magic());
    assert!(verify_frame_header(&header, &layout, &samples, &events).is_ok());

    let mut tampered_header = header;
    tampered_header.sequence = 99;
    assert!(matches!(
        verify_frame_header(&tampered_header, &layout, &samples, &events),
        Err(IpcSpecError::FrameHeaderChecksumMismatch { .. })
    ));

    let tampered_samples = [0.25f32, -0.5f32, 0.99f32, -0.125f32];
    assert!(matches!(
        verify_frame_header(&header, &layout, &tampered_samples, &events),
        Err(IpcSpecError::FramePayloadChecksumMismatch { .. })
    ));

    let mut out = [1.0f32; 4];
    let accepted = supervisor.ingest_frame(&header, &samples, &events, 1000, &mut out)?;
    assert_eq!(accepted, FrameAcceptDecision::Accept { sequence: 0 });
    assert_eq!(out, samples);

    let skipped_header = build_verified_frame_header(1, 2, 2, 2, &samples, &events);
    let mut skipped_out = [1.0f32; 4];
    let seq_err =
        supervisor.ingest_frame(&skipped_header, &samples, &events, 1000, &mut skipped_out);
    assert!(matches!(
        seq_err,
        Err(IpcSpecError::SequenceDiscontinuity {
            target: 1,
            actual: 2
        })
    ));
    assert_eq!(skipped_out, [0.0f32; 4]);
    Ok(())
}

#[test]
fn deadline_timeout_trips_circuit_breaker_into_silence_bypass() -> Result<(), IpcSpecError> {
    let policy = DeadlinePolicy {
        sample_rate_hz: 48_000,
        block_frames: 256,
        budget_ratio_percent: 75,
        consecutive_timeout_trip: 2,
        recovery_probe_blocks: 2,
    };
    let mut breaker = RealtimeCircuitBreaker::new(policy)?;
    assert_eq!(breaker.deadline_us(), 4000);
    assert_eq!(breaker.mode(), BypassMode::ActiveProcessing);

    assert_eq!(
        breaker.record_block_timing(3500),
        OutputDisposition::UseSandboxOutput
    );
    assert_eq!(breaker.consecutive_timeouts(), 0);

    assert_eq!(
        breaker.record_block_timing(4500),
        OutputDisposition::SilenceBypass
    );
    assert_eq!(breaker.consecutive_timeouts(), 1);
    assert_eq!(breaker.mode(), BypassMode::ActiveProcessing);

    assert_eq!(
        breaker.record_block_timing(4600),
        OutputDisposition::SilenceBypass
    );
    assert_eq!(breaker.mode(), BypassMode::SilentFailSafeBypass);
    assert_eq!(breaker.total_timeouts(), 2);

    let mut audio_out = [0.5f32, -0.5f32, 0.25f32, -0.25f32];
    fill_fail_safe_silence(&mut audio_out);
    assert_eq!(audio_out, [0.0f32; 4]);
    Ok(())
}

#[test]
fn circuit_breaker_half_open_probe_recovers_and_retrips() -> Result<(), IpcSpecError> {
    let policy = DeadlinePolicy {
        sample_rate_hz: 48_000,
        block_frames: 256,
        budget_ratio_percent: 75,
        consecutive_timeout_trip: 1,
        recovery_probe_blocks: 2,
    };
    let mut breaker = RealtimeCircuitBreaker::new(policy)?;
    assert!(!breaker.begin_half_open_probe());

    assert_eq!(
        breaker.record_block_timing(5000),
        OutputDisposition::SilenceBypass
    );
    assert_eq!(breaker.mode(), BypassMode::SilentFailSafeBypass);

    assert!(breaker.begin_half_open_probe());
    assert_eq!(breaker.mode(), BypassMode::HalfOpenProbe);
    assert_eq!(
        breaker.record_block_timing(2000),
        OutputDisposition::SilenceBypass
    );
    assert_eq!(
        breaker.record_block_timing(5000),
        OutputDisposition::SilenceBypass
    );
    assert_eq!(breaker.mode(), BypassMode::SilentFailSafeBypass);

    assert!(breaker.begin_half_open_probe());
    assert_eq!(
        breaker.record_block_timing(1800),
        OutputDisposition::SilenceBypass
    );
    assert_eq!(
        breaker.record_block_timing(1900),
        OutputDisposition::UseSandboxOutput
    );
    assert_eq!(breaker.mode(), BypassMode::ActiveProcessing);
    assert_eq!(breaker.consecutive_timeouts(), 0);
    Ok(())
}

#[test]
fn hot_restart_increments_epoch_drops_stale_frames_and_resumes() -> Result<(), IpcSpecError> {
    let (mut supervisor, layout) = build_ready_supervisor(3)?;
    let samples = [0.2f32, 0.4f32, 0.6f32, 0.8f32];
    let events = [ControlEventRecord {
        sample_offset: 0,
        channel_or_param: 2,
        value_a: 64,
        value_b: 0,
        kind: ControlEventKind::MidiControlChange,
    }];

    let next_epoch = supervisor.handle_sandbox_crash()?;
    assert_eq!(next_epoch, 2);
    assert_eq!(supervisor.active_epoch(), 2);
    assert_eq!(supervisor.health(), SupervisorHealth::Restarting);
    assert_eq!(
        supervisor.breaker().mode(),
        BypassMode::SilentFailSafeBypass
    );
    assert!(supervisor.retired_epochs().contains(&1));

    let stale_header = build_verified_frame_header(1, 0, 2, 2, &samples, &events);
    let mut out = [0.9f32; 4];
    let decision = supervisor.ingest_frame(&stale_header, &samples, &events, 1000, &mut out)?;
    assert_eq!(
        decision,
        FrameAcceptDecision::DropStaleEpoch {
            frame_epoch: 1,
            active_epoch: 2
        }
    );
    assert_eq!(out, [0.0f32; 4]);
    assert_eq!(supervisor.dropped_stale_by_epoch().get(&1), Some(&1));

    let future_header = build_verified_frame_header(3, 0, 2, 2, &samples, &events);
    assert!(matches!(
        supervisor.ingest_frame(&future_header, &samples, &events, 1000, &mut out),
        Err(IpcSpecError::FutureEpochRejected {
            current: 2,
            frame_epoch: 3
        })
    ));

    supervisor.complete_hot_restart(SandboxHelloAck {
        magic: layout.magic(),
        abi_version: layout.abi_version(),
        restart_epoch: 2,
        layout_fingerprint: layout.fingerprint(),
        total_bytes: layout.total_bytes(),
    })?;
    assert_eq!(supervisor.health(), SupervisorHealth::Operational);
    assert_eq!(supervisor.handshake().state(), HandshakeState::Ready);

    let fresh_header = build_verified_frame_header(2, 0, 2, 2, &samples, &events);
    let mut resumed_out = [0.0f32; 4];
    let resumed =
        supervisor.ingest_frame(&fresh_header, &samples, &events, 1500, &mut resumed_out)?;
    assert_eq!(resumed, FrameAcceptDecision::Accept { sequence: 0 });
    assert_eq!(resumed_out, samples);
    Ok(())
}

#[test]
fn repeated_crashes_exceeding_limit_enter_quarantine_bypass() -> Result<(), IpcSpecError> {
    let (mut supervisor, layout) = build_ready_supervisor(1)?;
    let samples = [0.3f32, -0.3f32, 0.3f32, -0.3f32];
    let events = [ControlEventRecord {
        sample_offset: 0,
        channel_or_param: 1,
        value_a: 60,
        value_b: 0,
        kind: ControlEventKind::MidiNoteOff,
    }];

    assert_eq!(supervisor.handle_sandbox_crash()?, 2);
    supervisor.complete_hot_restart(SandboxHelloAck {
        magic: layout.magic(),
        abi_version: layout.abi_version(),
        restart_epoch: 2,
        layout_fingerprint: layout.fingerprint(),
        total_bytes: layout.total_bytes(),
    })?;

    let quarantine_err = supervisor.handle_sandbox_crash();
    assert!(matches!(
        quarantine_err,
        Err(IpcSpecError::RestartQuarantined { max_restarts: 1 })
    ));
    assert_eq!(supervisor.health(), SupervisorHealth::Quarantined);

    let header = build_verified_frame_header(2, 0, 2, 2, &samples, &events);
    let mut out = [0.75f32; 4];
    let decision = supervisor.ingest_frame(&header, &samples, &events, 500, &mut out)?;
    assert_eq!(decision, FrameAcceptDecision::BypassSilent);
    assert_eq!(out, [0.0f32; 4]);
    Ok(())
}

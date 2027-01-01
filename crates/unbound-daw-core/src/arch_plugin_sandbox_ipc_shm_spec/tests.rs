use std::collections::BTreeMap;

use super::{
    BufferSlotIndex, BypassReason, CircuitBreakerState, ControlEnvelope, ControlPayload,
    DoubleBufferState, ProtocolVersion, SampleFormat, SandboxIpcErrorKind, SandboxLifecycleState,
    SandboxSessionCoordinator, ShmLayoutConfig, ShmRegionLayout, SlotOwnership,
    TimeoutCircuitBreakerConfig, current_protocol_version, default_breaker_config,
    shm_header_magic,
};

fn valid_layout_config() -> ShmLayoutConfig {
    ShmLayoutConfig {
        header_magic: shm_header_magic(),
        protocol_version: current_protocol_version(),
        input_channels: 2,
        output_channels: 2,
        frame_capacity: 512,
        sample_rate_hz: 48_000,
        sample_format: SampleFormat::Float32Planar,
        alignment_bytes: 64,
        parameter_slot_capacity: 64,
    }
}

fn make_envelope(
    generation: u64,
    sequence_id: u64,
    timestamp_ms: u64,
    deadline_ms: u64,
    payload: ControlPayload,
) -> ControlEnvelope {
    ControlEnvelope {
        protocol_version: current_protocol_version(),
        generation,
        sequence_id,
        timestamp_ms,
        deadline_ms,
        payload,
    }
}

#[test]
fn shm_layout_computes_aligned_non_overlapping_regions() {
    let config = valid_layout_config();
    let layout = match ShmRegionLayout::compute(&config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "有效布局不应失败：{}", err);
            return;
        }
    };
    assert_eq!(layout.header.offset_bytes, 0);
    assert_eq!(layout.header.offset_bytes % config.alignment_bytes, 0);
    assert_eq!(layout.control_ring.offset_bytes % config.alignment_bytes, 0);
    assert!(layout.control_ring.offset_bytes >= layout.header.aligned_end_bytes);

    let front = layout.slot(BufferSlotIndex::Front);
    let back = layout.slot(BufferSlotIndex::Back);
    assert_eq!(front.input_audio.offset_bytes % config.alignment_bytes, 0);
    assert_eq!(front.output_audio.offset_bytes % config.alignment_bytes, 0);
    assert_eq!(
        front.parameter_delta.offset_bytes % config.alignment_bytes,
        0
    );
    assert!(front.input_audio.offset_bytes >= layout.control_ring.aligned_end_bytes);
    assert!(back.input_audio.offset_bytes >= front.parameter_delta.aligned_end_bytes);
    assert_eq!(front.total_slot_bytes, back.total_slot_bytes);
    assert_eq!(layout.total_bytes, back.parameter_delta.aligned_end_bytes);
    assert_eq!(front.input_audio.size_bytes, 2 * 512 * 4);
    assert_eq!(front.output_audio.size_bytes, 2 * 512 * 4);
    assert_eq!(front.parameter_delta.size_bytes, 64 * 16);
}

#[test]
fn shm_layout_supports_float64_and_rejects_invalid_constraints() {
    let mut f64_config = valid_layout_config();
    f64_config.sample_format = SampleFormat::Float64Planar;
    f64_config.alignment_bytes = 256;
    let f64_layout = match ShmRegionLayout::compute(&f64_config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "双精度布局不应失败：{}", err);
            return;
        }
    };
    assert_eq!(f64_layout.slot_front.input_audio.size_bytes, 2 * 512 * 8);
    assert_eq!(f64_layout.slot_back.input_audio.offset_bytes % 256, 0);

    let mut bad_magic = valid_layout_config();
    bad_magic.header_magic = *b"BADMAGIC";
    let magic_err = ShmRegionLayout::compute(&bad_magic);
    assert!(matches!(
        magic_err,
        Err(ref err) if err.kind() == SandboxIpcErrorKind::InvalidShmHeader && !err.is_recoverable()
    ));

    let mut bad_align = valid_layout_config();
    bad_align.alignment_bytes = 96;
    let align_err = ShmRegionLayout::compute(&bad_align);
    assert!(matches!(
        align_err,
        Err(ref err) if err.kind() == SandboxIpcErrorKind::LayoutConstraintViolation
    ));

    let mut zero_channels = valid_layout_config();
    zero_channels.input_channels = 0;
    zero_channels.output_channels = 0;
    let zero_err = ShmRegionLayout::compute(&zero_channels);
    assert!(matches!(
        zero_err,
        Err(ref err) if err.kind() == SandboxIpcErrorKind::LayoutConstraintViolation
    ));

    let mut bad_version = valid_layout_config();
    bad_version.protocol_version = ProtocolVersion::new(2, 0);
    let ver_err = ShmRegionLayout::compute(&bad_version);
    assert!(matches!(
        ver_err,
        Err(ref err) if err.kind() == SandboxIpcErrorKind::ProtocolVersionIncompatible && err.code() == 1004
    ));
}

#[test]
fn double_buffer_index_semantics_enforce_ownership_and_generation() {
    let mut db = DoubleBufferState::new(3);
    assert_eq!(db.active_generation(), 3);
    assert_eq!(db.host_write_slot(), BufferSlotIndex::Front);

    let begin_front = db.host_begin_write(3);
    assert_eq!(begin_front, Ok((BufferSlotIndex::Front, 1)));
    assert_eq!(
        db.ownership(BufferSlotIndex::Front),
        SlotOwnership::HostWriting
    );

    let commit_front = db.host_commit_and_swap(3, 256, 512);
    assert_eq!(commit_front, Ok((BufferSlotIndex::Front, 1)));
    assert_eq!(
        db.ownership(BufferSlotIndex::Front),
        SlotOwnership::PluginProcessing
    );
    assert_eq!(db.host_write_slot(), BufferSlotIndex::Back);
    assert_eq!(db.published_sequence(), 1);

    let begin_back = db.host_begin_write(3);
    assert_eq!(begin_back, Ok((BufferSlotIndex::Back, 2)));
    let commit_back = db.host_commit_and_swap(3, 512, 512);
    assert_eq!(commit_back, Ok((BufferSlotIndex::Back, 2)));
    assert_eq!(db.host_write_slot(), BufferSlotIndex::Front);

    let conflict_write = db.host_begin_write(3);
    assert!(matches!(
        conflict_write,
        Err(ref err) if err.kind() == SandboxIpcErrorKind::DoubleBufferSlotConflict
    ));

    let stale_complete = db.plugin_complete_slot(BufferSlotIndex::Front, 2, 1);
    assert!(matches!(
        stale_complete,
        Err(ref err) if err.kind() == SandboxIpcErrorKind::GenerationMismatch
    ));

    let wrong_seq = db.plugin_complete_slot(BufferSlotIndex::Front, 3, 99);
    assert!(matches!(
        wrong_seq,
        Err(ref err) if err.kind() == SandboxIpcErrorKind::DoubleBufferSlotConflict
    ));

    assert_eq!(
        db.plugin_complete_slot(BufferSlotIndex::Front, 3, 1),
        Ok(())
    );
    assert_eq!(db.completed_sequence(), 1);
    assert_eq!(
        db.ownership(BufferSlotIndex::Front),
        SlotOwnership::ReadyForHostRead
    );
    assert_eq!(db.host_consume_output(BufferSlotIndex::Front, 3), Ok(1));
    assert_eq!(db.ownership(BufferSlotIndex::Front), SlotOwnership::Idle);

    db.reset_for_generation(4);
    assert_eq!(db.active_generation(), 4);
    assert_eq!(db.published_sequence(), 0);
    assert_eq!(db.completed_sequence(), 0);
}

#[test]
fn control_envelope_lifecycle_parameter_sync_and_heartbeat() {
    let mut coord = match SandboxSessionCoordinator::new(default_breaker_config(), 1_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化协调器失败：{}", err);
            return;
        }
    };

    let load_env = make_envelope(
        1,
        1,
        1_010,
        1_500,
        ControlPayload::LoadPlugin {
            plugin_id: String::from("unbound.eq.v1"),
            layout_config: valid_layout_config(),
        },
    );
    let load_out = coord.process_envelope(&load_env, 1_020);
    assert!(matches!(
        load_out,
        Ok(ref out) if out.lifecycle == SandboxLifecycleState::Loaded && out.generation == 1
    ));
    assert_eq!(coord.loaded_plugin_id(), Some("unbound.eq.v1"));
    assert!(coord.active_layout().is_some());

    let act_env = make_envelope(
        1,
        2,
        1_030,
        1_500,
        ControlPayload::Activate {
            sample_rate_hz: 48_000,
            max_block_size: 256,
        },
    );
    let act_out = coord.process_envelope(&act_env, 1_040);
    assert!(matches!(
        act_out,
        Ok(ref out) if out.lifecycle == SandboxLifecycleState::Active
    ));

    let mut params = BTreeMap::new();
    params.insert(10, 440_000);
    params.insert(20, -6_500);
    let sync_env = make_envelope(
        1,
        3,
        1_050,
        1_500,
        ControlPayload::SyncParameters {
            changes: params,
            sample_offset: 128,
        },
    );
    let sync_out = coord.process_envelope(&sync_env, 1_060);
    assert!(matches!(
        sync_out,
        Ok(ref out) if out.applied_parameter_count == 2
    ));
    assert_eq!(coord.synced_parameters().get(&10), Some(&440_000));
    assert_eq!(coord.synced_parameters().get(&20), Some(&-6_500));

    let hb_env = make_envelope(
        1,
        4,
        1_500,
        2_000,
        ControlPayload::Heartbeat {
            sent_at_ms: 1_500,
            processed_frames: 2_048,
        },
    );
    assert!(coord.process_envelope(&hb_env, 1_510).is_ok());
    assert!(coord.check_heartbeat_liveness(2_800).is_ok());

    let stale_epoch_env = make_envelope(
        0,
        5,
        2_810,
        3_200,
        ControlPayload::Heartbeat {
            sent_at_ms: 2_810,
            processed_frames: 4_096,
        },
    );
    assert!(matches!(
        coord.process_envelope(&stale_epoch_env, 2_820),
        Err(ref err) if err.kind() == SandboxIpcErrorKind::GenerationMismatch
    ));

    let replay_seq_env = make_envelope(
        1,
        4,
        2_820,
        3_200,
        ControlPayload::Heartbeat {
            sent_at_ms: 2_820,
            processed_frames: 4_096,
        },
    );
    assert!(matches!(
        coord.process_envelope(&replay_seq_env, 2_830),
        Err(ref err) if err.kind() == SandboxIpcErrorKind::EnvelopeValidationFailed
    ));
}

#[test]
fn timeout_circuit_breaker_crash_isolation_and_generation_recovery() {
    let cfg = TimeoutCircuitBreakerConfig {
        heartbeat_timeout_ms: 500,
        control_timeout_ms: 200,
        failure_threshold: 2,
        cooldown_ms: 1_000,
    };
    let mut coord = match SandboxSessionCoordinator::new(cfg, 100) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化协调器失败：{}", err);
            return;
        }
    };

    let load_env = make_envelope(
        1,
        1,
        110,
        300,
        ControlPayload::LoadPlugin {
            plugin_id: String::from("unbound.comp.v1"),
            layout_config: valid_layout_config(),
        },
    );
    assert!(coord.process_envelope(&load_env, 120).is_ok());

    let act_env = make_envelope(
        1,
        2,
        130,
        300,
        ControlPayload::Activate {
            sample_rate_hz: 48_000,
            max_block_size: 512,
        },
    );
    assert!(coord.process_envelope(&act_env, 140).is_ok());

    let hb_timeout = coord.check_heartbeat_liveness(900);
    assert!(matches!(
        hb_timeout,
        Err(ref err) if err.kind() == SandboxIpcErrorKind::HeartbeatTimeout
    ));
    assert_eq!(coord.lifecycle(), SandboxLifecycleState::Bypassed);
    assert_eq!(
        coord.active_bypass_reason(),
        Some(BypassReason::HeartbeatTimeout)
    );
    assert_eq!(coord.consecutive_failures(), 1);

    let bypass_sync = make_envelope(
        1,
        3,
        910,
        1_100,
        ControlPayload::SyncParameters {
            changes: BTreeMap::new(),
            sample_offset: 0,
        },
    );
    assert!(matches!(
        coord.process_envelope(&bypass_sync, 920),
        Err(ref err) if err.kind() == SandboxIpcErrorKind::BypassFallbackActive
    ));

    let crash_env = make_envelope(
        1,
        4,
        950,
        1_200,
        ControlPayload::CrashIsolate {
            exit_code: -11,
            fault_detail: String::from("插件工作线程段错误"),
        },
    );
    let crash_out = coord.process_envelope(&crash_env, 960);
    assert!(matches!(
        crash_out,
        Ok(ref out)
            if out.lifecycle == SandboxLifecycleState::CrashedIsolated
                && out.breaker_state == CircuitBreakerState::Open { opened_at_ms: 960 }
    ));
    assert!(coord.isolated_fault_codes().contains(&-11));

    let early_recover = coord.recover_next_generation(1_500);
    assert!(matches!(
        early_recover,
        Err(ref err) if err.kind() == SandboxIpcErrorKind::CircuitBreakerOpen
    ));

    let recovered = coord.recover_next_generation(2_000);
    assert_eq!(recovered, Ok(2));
    assert_eq!(coord.generation(), 2);
    assert_eq!(coord.lifecycle(), SandboxLifecycleState::Unloaded);
    assert_eq!(coord.breaker_state(), CircuitBreakerState::HalfOpen);
    assert_eq!(coord.double_buffer().active_generation(), 2);

    let reload_env = make_envelope(
        2,
        1,
        2_010,
        2_300,
        ControlPayload::LoadPlugin {
            plugin_id: String::from("unbound.comp.v1"),
            layout_config: valid_layout_config(),
        },
    );
    assert!(coord.process_envelope(&reload_env, 2_020).is_ok());
    let reactivate_env = make_envelope(
        2,
        2,
        2_030,
        2_300,
        ControlPayload::Activate {
            sample_rate_hz: 48_000,
            max_block_size: 256,
        },
    );
    let reactivate_out = coord.process_envelope(&reactivate_env, 2_040);
    assert!(matches!(
        reactivate_out,
        Ok(ref out)
            if out.lifecycle == SandboxLifecycleState::Active
                && out.breaker_state == CircuitBreakerState::Closed
    ));
    assert_eq!(coord.consecutive_failures(), 0);
}

#[test]
fn manual_bypass_toggle_and_expired_envelope_handling() {
    let mut coord = match SandboxSessionCoordinator::new(default_breaker_config(), 0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化协调器失败：{}", err);
            return;
        }
    };

    let load_env = make_envelope(
        1,
        1,
        10,
        500,
        ControlPayload::LoadPlugin {
            plugin_id: String::from("unbound.reverb.v1"),
            layout_config: valid_layout_config(),
        },
    );
    assert!(coord.process_envelope(&load_env, 20).is_ok());

    let act_env = make_envelope(
        1,
        2,
        30,
        500,
        ControlPayload::Activate {
            sample_rate_hz: 48_000,
            max_block_size: 256,
        },
    );
    assert!(coord.process_envelope(&act_env, 40).is_ok());

    let enable_bypass = make_envelope(
        1,
        3,
        50,
        500,
        ControlPayload::BypassFallback {
            enabled: true,
            reason: BypassReason::ManualRequest,
        },
    );
    assert!(matches!(
        coord.process_envelope(&enable_bypass, 60),
        Ok(ref out)
            if out.lifecycle == SandboxLifecycleState::Bypassed
                && out.bypass_reason == Some(BypassReason::ManualRequest)
    ));

    let disable_bypass = make_envelope(
        1,
        4,
        70,
        500,
        ControlPayload::BypassFallback {
            enabled: false,
            reason: BypassReason::ManualRequest,
        },
    );
    assert!(matches!(
        coord.process_envelope(&disable_bypass, 80),
        Ok(ref out)
            if out.lifecycle == SandboxLifecycleState::Active && out.bypass_reason.is_none()
    ));

    let expired_env = make_envelope(
        1,
        5,
        100,
        200,
        ControlPayload::Heartbeat {
            sent_at_ms: 100,
            processed_frames: 100,
        },
    );
    let expired_err = coord.process_envelope(&expired_env, 250);
    assert!(matches!(
        expired_err,
        Err(ref err) if err.kind() == SandboxIpcErrorKind::ControlCommandTimeout
    ));
    let timeout_err = coord.record_control_timeout(260);
    assert!(matches!(
        timeout_err,
        Err(ref err) if err.kind() == SandboxIpcErrorKind::ControlCommandTimeout
    ));
    assert_eq!(coord.consecutive_failures(), 2);

    let db_slot = coord.double_buffer_mut().host_begin_write(1);
    assert_eq!(db_slot, Ok((BufferSlotIndex::Front, 1)));
}

#[test]
fn error_messages_are_chinese_and_codes_are_deterministic() {
    let bad_cfg = TimeoutCircuitBreakerConfig {
        heartbeat_timeout_ms: 0,
        control_timeout_ms: 100,
        failure_threshold: 1,
        cooldown_ms: 100,
    };
    let err = match SandboxSessionCoordinator::new(bad_cfg, 0) {
        Ok(_) => {
            assert!(false, "零超时配置不应通过校验");
            return;
        }
        Err(value) => value,
    };
    assert_eq!(err.code(), 1006);
    assert!(err.is_recoverable());
    assert!(err.message().contains("必须大于零"));
    assert!(format!("{}", err).contains("错误码 1006"));
}

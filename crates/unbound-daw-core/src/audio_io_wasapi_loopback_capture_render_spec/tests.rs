use super::{
    ChannelLayout, FeedbackDecision, FeedbackEndpointDescriptor, FeedbackGuardConfig,
    LoopbackPacketFlags, LoopbackSessionState, LoopbackSpecError, MixFormatAlignmentKind,
    SilenceFillMode, SilenceFillPolicy, WasapiLoopbackSession, WasapiMixFormat, WasapiSampleFormat,
    WasapiShareMode, align_mix_format, apply_silence_fill_interleaved_f32,
    compute_silence_fill_plan, decode_packet_to_interleaved_f32, evaluate_feedback_loop,
};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn silence_fill_zero_fills_on_silent_flag() -> Result<(), LoopbackSpecError> {
    let policy = SilenceFillPolicy::default();
    let flags = LoopbackPacketFlags::from_raw(LoopbackPacketFlags::flag_silent_bit());
    let plan = compute_silence_fill_plan(flags, 4, 0, 0, 48_000, &policy)?;
    assert_eq!(plan.mode, SilenceFillMode::ZeroFill);
    assert_eq!(plan.fill_frames, 4);
    assert_eq!(plan.fade_in_frames, 0);

    let mut buf = vec![0.5f32; 8];
    let (filled, sanitized) = apply_silence_fill_interleaved_f32(&mut buf, 2, &plan, true)?;
    assert_eq!(filled, 4);
    assert_eq!(sanitized, 0);
    assert!(buf.iter().all(|&s| s == 0.0));
    Ok(())
}

#[test]
fn silence_fill_handles_idle_starvation_clamped_by_policy() -> Result<(), LoopbackSpecError> {
    let policy = SilenceFillPolicy {
        max_synthetic_frames_per_tick: 512,
        discontinuity_fade_frames: 32,
        treat_timestamp_error_as_discontinuity: true,
        sanitize_denormals: true,
    };
    let flags = LoopbackPacketFlags::from_raw(0);
    let plan = compute_silence_fill_plan(flags, 0, 10_000_000, 10_000_000, 48_000, &policy)?;
    assert_eq!(plan.mode, SilenceFillMode::IdleStarvationPad);
    assert_eq!(plan.fill_frames, 512);
    assert_eq!(plan.fade_in_frames, 32);
    Ok(())
}

#[test]
fn discontinuity_and_timestamp_error_apply_fade_in_and_sanitize() -> Result<(), LoopbackSpecError> {
    let policy = SilenceFillPolicy {
        max_synthetic_frames_per_tick: 1_024,
        discontinuity_fade_frames: 4,
        treat_timestamp_error_as_discontinuity: true,
        sanitize_denormals: true,
    };
    let flags = LoopbackPacketFlags::from_raw(LoopbackPacketFlags::flag_timestamp_error_bit());
    let plan = compute_silence_fill_plan(flags, 4, 0, 0, 48_000, &policy)?;
    assert_eq!(plan.mode, SilenceFillMode::DiscontinuityFadeIn);
    assert!(plan.discontinuity_flagged);
    assert!(plan.timestamp_error_flagged);
    assert_eq!(plan.fade_in_frames, 4);

    let mut buf = vec![f32::NAN, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
    let (filled, sanitized) = apply_silence_fill_interleaved_f32(&mut buf, 2, &plan, true)?;
    assert_eq!(filled, 0);
    assert_eq!(sanitized, 1);
    assert_eq!(buf[0], 0.0);
    assert_eq!(buf[1], 0.0);
    assert!((buf[2] - 0.25).abs() < 1e-6);
    assert!((buf[4] - 0.50).abs() < 1e-6);
    assert!((buf[6] - 0.75).abs() < 1e-6);
    Ok(())
}

#[test]
fn mix_format_alignment_covers_passthrough_convert_and_resample() -> Result<(), LoopbackSpecError> {
    let f32_48k_st = WasapiMixFormat::new(
        48_000,
        2,
        WasapiSampleFormat::Float32,
        WasapiShareMode::Shared,
    )?;
    let p16_48k_st = WasapiMixFormat::new(
        48_000,
        2,
        WasapiSampleFormat::Pcm16,
        WasapiShareMode::Shared,
    )?;
    let f32_44k_st = WasapiMixFormat::new(
        44_100,
        2,
        WasapiSampleFormat::Float32,
        WasapiShareMode::Shared,
    )?;
    let f32_48k_51 = WasapiMixFormat::new(
        48_000,
        6,
        WasapiSampleFormat::Float32,
        WasapiShareMode::Shared,
    )?;

    assert_eq!(
        align_mix_format(&f32_48k_st, &f32_48k_st)?.kind,
        MixFormatAlignmentKind::DirectPassThrough
    );
    assert_eq!(
        align_mix_format(&p16_48k_st, &f32_48k_st)?.kind,
        MixFormatAlignmentKind::BitDepthConvertOnly
    );
    assert_eq!(
        align_mix_format(&f32_48k_51, &f32_48k_st)?.kind,
        MixFormatAlignmentKind::ChannelRemapOnly
    );
    let resample = align_mix_format(&f32_44k_st, &f32_48k_st)?;
    assert_eq!(resample.kind, MixFormatAlignmentKind::ResampleRequired);
    assert_eq!(resample.rate_ratio_num, 147);
    assert_eq!(resample.rate_ratio_den, 160);
    assert_eq!(
        ChannelLayout::default_mask(6).speaker_mask(),
        ChannelLayout::Surround51.speaker_mask()
    );
    Ok(())
}

#[test]
fn mix_format_rejects_bad_block_align_and_sample_rate() {
    let bad_rate =
        WasapiMixFormat::new(100, 2, WasapiSampleFormat::Float32, WasapiShareMode::Shared);
    assert!(matches!(
        bad_rate,
        Err(LoopbackSpecError::InvalidSampleRate { rate_hz: 100 })
    ));

    let mut fmt = match WasapiMixFormat::new(
        48_000,
        2,
        WasapiSampleFormat::Pcm16,
        WasapiShareMode::Shared,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    fmt.block_align = 2;
    assert!(matches!(
        fmt.validate(),
        Err(LoopbackSpecError::InvalidBlockAlign {
            expected: 4,
            actual: 2
        })
    ));
}

#[test]
fn decode_pcm16_pcm24_packed_and_float32_packets() -> Result<(), LoopbackSpecError> {
    let p16 = WasapiMixFormat::new(
        48_000,
        1,
        WasapiSampleFormat::Pcm16,
        WasapiShareMode::Exclusive,
    )?;
    let mut raw16 = Vec::new();
    raw16.extend_from_slice(&16_384i16.to_le_bytes());
    raw16.extend_from_slice(&(-16_384i16).to_le_bytes());
    let mut out = [0.0f32; 2];
    let (frames, sanitized) = decode_packet_to_interleaved_f32(&raw16, &p16, &mut out, true)?;
    assert_eq!(frames, 2);
    assert_eq!(sanitized, 0);
    assert!((out[0] - 0.5).abs() < 1e-4);
    assert!((out[1] + 0.5).abs() < 1e-4);

    let p24 = WasapiMixFormat::new(
        48_000,
        1,
        WasapiSampleFormat::Pcm24Packed,
        WasapiShareMode::Exclusive,
    )?;
    let raw24 = [0x00u8, 0x00, 0x40];
    let mut out24 = [0.0f32; 1];
    let (frames24, _) = decode_packet_to_interleaved_f32(&raw24, &p24, &mut out24, true)?;
    assert_eq!(frames24, 1);
    assert!((out24[0] - 0.5).abs() < 1e-4);

    let f32_fmt = WasapiMixFormat::new(
        48_000,
        1,
        WasapiSampleFormat::Float32,
        WasapiShareMode::Shared,
    )?;
    let mut raw_f32 = Vec::new();
    raw_f32.extend_from_slice(&1.0e-35f32.to_le_bytes());
    let mut out_f32 = [0.0f32; 1];
    let (_, sanitized_f32) =
        decode_packet_to_interleaved_f32(&raw_f32, &f32_fmt, &mut out_f32, true)?;
    assert_eq!(sanitized_f32, 1);
    assert_eq!(out_f32[0], 0.0);
    Ok(())
}

#[test]
fn feedback_guard_detects_direct_loop_multihop_and_shared_container()
-> Result<(), LoopbackSpecError> {
    let capture = FeedbackEndpointDescriptor {
        endpoint_id: " {RENDER-001} ".to_string(),
        container_id: Some("CONTAINER-A".to_string()),
        monitor_enabled: false,
    };
    let direct_out = FeedbackEndpointDescriptor {
        endpoint_id: "{render-001}".to_string(),
        container_id: Some("container-a".to_string()),
        monitor_enabled: true,
    };
    let report = evaluate_feedback_loop(
        &capture,
        &[direct_out],
        &BTreeMap::new(),
        &FeedbackGuardConfig::default(),
    )?;
    assert_eq!(report.decision, FeedbackDecision::MuteMonitor);
    assert_eq!(report.detected_cycle.len(), 2);

    let other_out = FeedbackEndpointDescriptor {
        endpoint_id: "{render-002}".to_string(),
        container_id: Some("container-b".to_string()),
        monitor_enabled: true,
    };
    let mut graph = BTreeMap::new();
    graph.insert(
        "{render-001}".to_string(),
        BTreeSet::from(["bus-fx".to_string()]),
    );
    graph.insert(
        "bus-fx".to_string(),
        BTreeSet::from(["{render-002}".to_string()]),
    );
    let attenuated_cfg = FeedbackGuardConfig {
        allow_attenuated_monitoring: true,
        attenuation_db_limit: -18.0,
        ..FeedbackGuardConfig::default()
    };
    let hop_report = evaluate_feedback_loop(&capture, &[other_out], &graph, &attenuated_cfg)?;
    assert_eq!(hop_report.decision, FeedbackDecision::InsertAttenuation);
    assert_eq!(hop_report.applied_attenuation_db, Some(-18.0));
    assert_eq!(hop_report.detected_cycle.len(), 3);

    let shared_out = FeedbackEndpointDescriptor {
        endpoint_id: "{render-009}".to_string(),
        container_id: Some("container-a".to_string()),
        monitor_enabled: true,
    };
    let shared_cfg = FeedbackGuardConfig {
        block_shared_device_container: true,
        ..FeedbackGuardConfig::default()
    };
    let shared_report =
        evaluate_feedback_loop(&capture, &[shared_out], &BTreeMap::new(), &shared_cfg)?;
    assert_eq!(shared_report.decision, FeedbackDecision::MuteMonitor);
    assert!(shared_report.violated_endpoints.contains("{render-009}"));
    Ok(())
}

#[test]
fn session_lifecycle_enforces_feedback_block_and_tracks_telemetry() -> Result<(), LoopbackSpecError>
{
    let fmt = WasapiMixFormat::new(
        48_000,
        2,
        WasapiSampleFormat::Float32,
        WasapiShareMode::Shared,
    )?;
    let capture = FeedbackEndpointDescriptor {
        endpoint_id: "{render-main}".to_string(),
        container_id: None,
        monitor_enabled: false,
    };
    let safe_out = FeedbackEndpointDescriptor {
        endpoint_id: "{render-cue}".to_string(),
        container_id: None,
        monitor_enabled: true,
    };
    let block_cfg = FeedbackGuardConfig {
        auto_mute_on_cycle: false,
        ..FeedbackGuardConfig::default()
    };

    let mut session = WasapiLoopbackSession::new(SilenceFillPolicy::default(), block_cfg);
    assert_eq!(session.state(), LoopbackSessionState::Idle);
    session.configure(fmt, fmt, capture, vec![safe_out], BTreeMap::new())?;
    assert_eq!(session.state(), LoopbackSessionState::Configured);

    let start_report = session.start()?;
    assert_eq!(start_report.decision, FeedbackDecision::Allow);
    assert_eq!(session.state(), LoopbackSessionState::Capturing);

    let mut raw = Vec::new();
    for v in [0.25f32, -0.5, 0.5, -0.25] {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    let mut out = [0.0f32; 4];
    session.process_capture_packet(&raw, LoopbackPacketFlags::from_raw(0), 2, &mut out)?;
    assert_eq!(session.telemetry().total_frames_captured, 2);
    assert!((session.telemetry().peak_abs_level - 0.5).abs() < 1e-6);

    let mut pad = [1.0f32; 16];
    session.tick_idle_silence(1_000_000, 10_000_000, &mut pad)?;
    assert_eq!(session.state(), LoopbackSessionState::StarvingSilenceFill);
    assert!(session.telemetry().total_silent_frames_filled > 0);
    assert!(pad.iter().all(|&s| s == 0.0));

    let mut bad_edges = BTreeMap::new();
    bad_edges.insert(
        "{render-main}".to_string(),
        BTreeSet::from(["{render-cue}".to_string()]),
    );
    let err = session.update_routing_edges(bad_edges);
    assert!(matches!(
        err,
        Err(LoopbackSpecError::FeedbackLoopDetected { .. })
    ));
    assert_eq!(session.state(), LoopbackSessionState::BlockedFeedback);
    assert_eq!(session.telemetry().feedback_interception_count, 1);

    session.stop();
    assert_eq!(session.state(), LoopbackSessionState::Stopped);
    Ok(())
}

use std::collections::BTreeSet;

use super::{
    ChannelLayoutKind, PipewireChannelMap, PipewireChannelPosition, PipewireNegotiationRequest,
    PipewirePodSpecError, PipewireResamplePolicy, PipewireResampleQuality, PipewireSampleFormat,
    SpaPodFormatOffer, SpaPodPropertyKey, build_spa_pod_summary, negotiate_pipewire_stream_format,
};

fn build_offer(
    formats: &[PipewireSampleFormat],
    rates: &[u32],
    layout: ChannelLayoutKind,
    min_q: u32,
    pref_q: u32,
    max_q: u32,
) -> Result<SpaPodFormatOffer, PipewirePodSpecError> {
    let mut fmt_set = BTreeSet::new();
    for fmt in formats {
        fmt_set.insert(*fmt);
    }
    let mut rate_set = BTreeSet::new();
    for rate in rates {
        rate_set.insert(*rate);
    }
    Ok(SpaPodFormatOffer {
        formats: fmt_set,
        sample_rates_hz: rate_set,
        channel_map: PipewireChannelMap::from_preset(layout)?,
        preferred_quantum_frames: pref_q,
        min_quantum_frames: min_q,
        max_quantum_frames: max_q,
    })
}

#[test]
fn test_negotiate_prefers_planar_float_and_common_rate() -> Result<(), PipewirePodSpecError> {
    let client = build_offer(
        &[
            PipewireSampleFormat::S16Le,
            PipewireSampleFormat::F32Le,
            PipewireSampleFormat::F32Planar,
        ],
        &[44_100, 48_000],
        ChannelLayoutKind::Stereo,
        64,
        128,
        512,
    )?;
    let graph = build_offer(
        &[
            PipewireSampleFormat::S32Le,
            PipewireSampleFormat::F32Le,
            PipewireSampleFormat::F32Planar,
        ],
        &[48_000, 96_000],
        ChannelLayoutKind::Stereo,
        64,
        256,
        1024,
    )?;
    let req = PipewireNegotiationRequest {
        client_offer: client,
        graph_offer: graph,
        resample_policy: PipewireResamplePolicy::AllowNone,
        prefer_planar: true,
        allow_channel_remix: false,
        max_round_trip_us: 10_000,
    };

    let result = negotiate_pipewire_stream_format(&req)?;
    assert_eq!(result.sample_format, PipewireSampleFormat::F32Planar);
    assert_eq!(result.sample_rate_hz, 48_000);
    assert_eq!(result.device_rate_hz, 48_000);
    assert_eq!(result.quantum_frames, 128);
    assert!(!result.resample_required);
    assert_eq!(result.resample_quality, PipewireResampleQuality::Off);
    assert!(!result.remix_required);
    assert_eq!(result.frame_bytes, 8);
    assert_eq!(result.estimated_latency_us, 5_333);

    let summary = build_spa_pod_summary(&result);
    assert!(summary.contains("audio.format=F32P"));
    assert!(summary.contains("audio.position=FL,FR"));
    Ok(())
}

#[test]
fn test_negotiate_interleaved_preference() -> Result<(), PipewirePodSpecError> {
    let client = build_offer(
        &[
            PipewireSampleFormat::F32Planar,
            PipewireSampleFormat::F32Le,
            PipewireSampleFormat::S24Le,
        ],
        &[48_000],
        ChannelLayoutKind::Surround51,
        128,
        128,
        256,
    )?;
    let graph = build_offer(
        &[PipewireSampleFormat::F32Planar, PipewireSampleFormat::F32Le],
        &[48_000],
        ChannelLayoutKind::Surround51,
        64,
        128,
        512,
    )?;
    let req = PipewireNegotiationRequest {
        client_offer: client,
        graph_offer: graph,
        resample_policy: PipewireResamplePolicy::AllowNone,
        prefer_planar: false,
        allow_channel_remix: false,
        max_round_trip_us: 0,
    };
    let result = negotiate_pipewire_stream_format(&req)?;
    assert_eq!(result.sample_format, PipewireSampleFormat::F32Le);
    assert_eq!(result.channel_map.channel_count(), 6);
    assert_eq!(result.frame_bytes, 24);
    assert!(result.sample_format.is_interleaved());
    assert!(result.sample_format.is_float());
    Ok(())
}

#[test]
fn test_negotiate_resample_match_device_and_remix() -> Result<(), PipewirePodSpecError> {
    let client = build_offer(
        &[PipewireSampleFormat::S32Le],
        &[44_100],
        ChannelLayoutKind::Stereo,
        64,
        128,
        512,
    )?;
    let graph = build_offer(
        &[PipewireSampleFormat::S32Le],
        &[48_000, 96_000],
        ChannelLayoutKind::Surround51,
        64,
        256,
        1024,
    )?;
    let req = PipewireNegotiationRequest {
        client_offer: client,
        graph_offer: graph,
        resample_policy: PipewireResamplePolicy::MatchDeviceRate {
            quality: PipewireResampleQuality::High,
        },
        prefer_planar: true,
        allow_channel_remix: true,
        max_round_trip_us: 5_000,
    };
    let result = negotiate_pipewire_stream_format(&req)?;
    assert!(result.resample_required);
    assert_eq!(result.sample_rate_hz, 44_100);
    assert_eq!(result.device_rate_hz, 96_000);
    assert_eq!(result.resample_quality, PipewireResampleQuality::High);
    assert_eq!(result.resample_quality.spa_quality_level(), 7);
    assert_eq!(result.resample_quality.min_taps(), 96);
    assert!(result.remix_required);
    assert_eq!(result.channel_map.kind(), ChannelLayoutKind::Surround51);
    Ok(())
}

#[test]
fn test_negotiate_fixed_target_rate_and_adaptive_drift() -> Result<(), PipewirePodSpecError> {
    let client = build_offer(
        &[PipewireSampleFormat::F64Le],
        &[44_100],
        ChannelLayoutKind::Mono,
        64,
        64,
        256,
    )?;
    let graph = build_offer(
        &[PipewireSampleFormat::F64Le],
        &[48_000, 96_000],
        ChannelLayoutKind::Mono,
        64,
        128,
        512,
    )?;

    let fixed_req = PipewireNegotiationRequest {
        client_offer: client.clone(),
        graph_offer: graph.clone(),
        resample_policy: PipewireResamplePolicy::FixedTargetRate {
            target_hz: 48_000,
            quality: PipewireResampleQuality::Mastering,
        },
        prefer_planar: false,
        allow_channel_remix: false,
        max_round_trip_us: 4_000,
    };
    let fixed_res = negotiate_pipewire_stream_format(&fixed_req)?;
    assert_eq!(fixed_res.device_rate_hz, 48_000);
    assert!(fixed_res.resample_required);
    assert_eq!(fixed_res.resample_quality.cpu_budget_percent(), 18);

    let bad_drift_req = PipewireNegotiationRequest {
        client_offer: client,
        graph_offer: graph,
        resample_policy: PipewireResamplePolicy::AdaptiveLowLatency {
            max_drift_ppm: 9_000,
            quality: PipewireResampleQuality::Fast,
        },
        prefer_planar: false,
        allow_channel_remix: false,
        max_round_trip_us: 0,
    };
    let err = negotiate_pipewire_stream_format(&bad_drift_req);
    assert!(matches!(
        err,
        Err(PipewirePodSpecError::InvalidResampleDrift { .. })
    ));
    Ok(())
}

#[test]
fn test_error_paths_and_chinese_messages() -> Result<(), PipewirePodSpecError> {
    let dup = PipewireChannelMap::new(
        ChannelLayoutKind::Stereo,
        vec![
            PipewireChannelPosition::FrontLeft,
            PipewireChannelPosition::FrontLeft,
        ],
    );
    assert!(matches!(
        dup,
        Err(PipewirePodSpecError::DuplicateChannelPosition { .. })
    ));
    if let Err(err) = dup {
        assert!(err.to_string().contains("重复声道位置"));
    }

    let client = build_offer(
        &[PipewireSampleFormat::S16Le],
        &[44_100],
        ChannelLayoutKind::Stereo,
        64,
        128,
        256,
    )?;
    let graph = build_offer(
        &[PipewireSampleFormat::S24Le],
        &[48_000],
        ChannelLayoutKind::Quad,
        512,
        512,
        1024,
    )?;
    let req = PipewireNegotiationRequest {
        client_offer: client.clone(),
        graph_offer: graph.clone(),
        resample_policy: PipewireResamplePolicy::AllowNone,
        prefer_planar: false,
        allow_channel_remix: false,
        max_round_trip_us: 100,
    };
    let err = negotiate_pipewire_stream_format(&req);
    assert!(matches!(
        err,
        Err(PipewirePodSpecError::NoCommonSampleFormat)
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("无可用公共采样格式"));
    }

    assert_eq!(SpaPodPropertyKey::Format.name(), "audio.format");
    assert_eq!(SpaPodPropertyKey::Quantum.spa_key_id(), 0x0002_0001);
    assert_eq!(PipewireChannelPosition::LowFreq.spa_id(), 6);
    assert_eq!(PipewireSampleFormat::S24_32Le.bit_depth(), 24);
    assert_eq!(PipewireSampleFormat::S24_32Le.byte_width(), 4);
    Ok(())
}

#[test]
fn test_latency_budget_and_disallowed_remix() -> Result<(), PipewirePodSpecError> {
    let client = build_offer(
        &[PipewireSampleFormat::F32Le],
        &[48_000],
        ChannelLayoutKind::Stereo,
        256,
        256,
        512,
    )?;
    let graph = build_offer(
        &[PipewireSampleFormat::F32Le],
        &[48_000],
        ChannelLayoutKind::Stereo,
        256,
        256,
        512,
    )?;
    let tight_req = PipewireNegotiationRequest {
        client_offer: client.clone(),
        graph_offer: graph,
        resample_policy: PipewireResamplePolicy::AllowNone,
        prefer_planar: false,
        allow_channel_remix: false,
        max_round_trip_us: 2_000,
    };
    assert!(matches!(
        negotiate_pipewire_stream_format(&tight_req),
        Err(PipewirePodSpecError::LatencyBudgetExceeded { .. })
    ));

    let atmos_graph = build_offer(
        &[PipewireSampleFormat::F32Le],
        &[48_000],
        ChannelLayoutKind::Atmos714,
        128,
        256,
        512,
    )?;
    let remix_req = PipewireNegotiationRequest {
        client_offer: client,
        graph_offer: atmos_graph,
        resample_policy: PipewireResamplePolicy::AllowNone,
        prefer_planar: false,
        allow_channel_remix: false,
        max_round_trip_us: 0,
    };
    assert!(matches!(
        negotiate_pipewire_stream_format(&remix_req),
        Err(PipewirePodSpecError::ChannelRemixDisallowed { .. })
    ));
    Ok(())
}

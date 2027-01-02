use super::{
    ChannelMask, ChannelRouteKind, DownmixPolicy, DriftPolicy, Guid128, MixFormatProfile,
    ResamplerQuality, ResamplerTriggerReason, SampleEncoding, SpeakerBit, WasapiMixProfileRegistry,
    WasapiMixSpecError, WaveFormatExtensible, build_channel_mapping_plan,
    evaluate_resampler_trigger, gain_q15_unity,
};

fn stereo_mask() -> ChannelMask {
    ChannelMask::from_speakers(&[SpeakerBit::FrontLeft, SpeakerBit::FrontRight])
}

fn surround_5_1_mask() -> ChannelMask {
    ChannelMask::from_speakers(&[
        SpeakerBit::FrontLeft,
        SpeakerBit::FrontRight,
        SpeakerBit::FrontCenter,
        SpeakerBit::LowFrequency,
        SpeakerBit::BackLeft,
        SpeakerBit::BackRight,
    ])
}

#[test]
fn guid_round_trip_bytes() {
    let guid = Guid128::ieee_float();
    let encoded = guid.to_le_bytes();
    let decoded = Guid128::from_le_bytes(encoded);
    assert_eq!(guid, decoded);
}

#[test]
fn validate_extensible_float_stereo_and_surround() {
    let mask = surround_5_1_mask();
    let fmt = WaveFormatExtensible::new_extensible_ieee_float(48_000, mask);
    let validated = fmt.validate();
    assert!(validated.is_ok());
    if let Ok(info) = validated {
        assert_eq!(info.sample_rate_hz, 48_000);
        assert_eq!(info.channels, 6);
        assert_eq!(info.encoding, SampleEncoding::IeeeFloat32);
        assert_eq!(info.block_align, 24);
        assert_eq!(info.avg_bytes_per_sec, 1_152_000);
        assert_eq!(
            info.channel_mask.standard_layout_name_zh(),
            "5.1 环绕声（后置）"
        );
        assert_eq!(info.speakers[0], SpeakerBit::FrontLeft);
        assert_eq!(info.speakers[5], SpeakerBit::BackRight);
    }
}

#[test]
fn validate_extensible_pcm_24_in_32() {
    let fmt = WaveFormatExtensible::new_extensible_pcm(96_000, stereo_mask(), 32, 24);
    let validated = fmt.validate();
    assert!(validated.is_ok());
    if let Ok(info) = validated {
        assert_eq!(info.encoding, SampleEncoding::PcmInt24In32);
        assert_eq!(info.block_align, 8);
        assert_eq!(info.avg_bytes_per_sec, 768_000);
    }
}

#[test]
fn validate_rejects_invalid_headers_with_zh_messages() {
    let mut bad_cb = WaveFormatExtensible::new_extensible_ieee_float(48_000, stereo_mask());
    bad_cb.cb_size = 18;
    let err = bad_cb.validate();
    assert!(matches!(
        err,
        Err(WasapiMixSpecError::CbSizeTooSmall { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("扩展格式头大小不足"));
    }

    let mut bad_mask = WaveFormatExtensible::new_extensible_ieee_float(48_000, stereo_mask());
    bad_mask.channel_mask = 0x0000_0007;
    assert!(matches!(
        bad_mask.validate(),
        Err(WasapiMixSpecError::ChannelMaskCountMismatch {
            channels: 2,
            mask_bits: 3
        })
    ));

    assert!(matches!(
        ChannelMask::new(0x0010_0000),
        Err(WasapiMixSpecError::ChannelMaskBitOverflow(0x0010_0000))
    ));
}

#[test]
fn channel_mapping_fold_5_1_to_stereo_and_mono_upmix() {
    let plan = build_channel_mapping_plan(
        surround_5_1_mask(),
        stereo_mask(),
        DownmixPolicy::FoldToStereo,
    );
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert!(p.requires_matrix);
        assert_eq!(p.source_channels, 6);
        assert_eq!(p.target_channels, 2);
        assert!(p.unmapped_source.is_empty());
        assert!(p.unmapped_target.is_empty());
        assert!(
            p.entries
                .iter()
                .any(|entry| matches!(entry.kind, ChannelRouteKind::LfeDrop))
        );
        assert!(
            p.entries
                .iter()
                .any(|entry| matches!(entry.kind, ChannelRouteKind::DirectCopy))
        );
    }

    let mono_mask = ChannelMask::from_speakers(&[SpeakerBit::FrontCenter]);
    let upmix = build_channel_mapping_plan(mono_mask, stereo_mask(), DownmixPolicy::FoldToStereo);
    assert!(upmix.is_ok());
    if let Ok(p) = upmix {
        assert_eq!(p.entries.len(), 2);
        assert!(
            p.entries
                .iter()
                .all(|entry| entry.kind == ChannelRouteKind::UpmixDuplicate)
        );
    }

    let strict_err = build_channel_mapping_plan(
        surround_5_1_mask(),
        stereo_mask(),
        DownmixPolicy::StrictExactMatch,
    );
    assert!(matches!(
        strict_err,
        Err(WasapiMixSpecError::UnmatchedChannelStrict {
            source_channels: 6,
            target_channels: 2
        })
    ));
}

#[test]
fn resampler_trigger_bypass_rate_mismatch_and_drift() {
    let bypass = evaluate_resampler_trigger(
        48_000,
        48_000,
        5,
        DriftPolicy::IgnoreBelowPpm(20),
        ResamplerQuality::BalancedSinc,
        false,
    );
    assert!(bypass.is_ok());
    if let Ok(decision) = bypass {
        assert!(!decision.triggered);
        assert_eq!(decision.reason, ResamplerTriggerReason::NoneMatched);
        assert_eq!(decision.quality, ResamplerQuality::Bypass);
        assert_eq!(decision.estimated_latency_frames, 0);
    }

    let mismatch = evaluate_resampler_trigger(
        44_100,
        48_000,
        0,
        DriftPolicy::IgnoreBelowPpm(10),
        ResamplerQuality::HighPrecisionSinc,
        false,
    );
    assert!(mismatch.is_ok());
    if let Ok(decision) = mismatch {
        assert!(decision.triggered);
        assert_eq!(decision.reason, ResamplerTriggerReason::RateMismatch);
        assert_eq!(decision.ratio_num, 160);
        assert_eq!(decision.ratio_den, 147);
        assert_eq!(decision.estimated_latency_frames, 128);
    }

    let drift = evaluate_resampler_trigger(
        48_000,
        48_000,
        150,
        DriftPolicy::HardResetOnExceed(100),
        ResamplerQuality::FastLinear,
        false,
    );
    assert!(drift.is_ok());
    if let Ok(decision) = drift {
        assert!(decision.triggered);
        assert_eq!(decision.reason, ResamplerTriggerReason::ClockDriftExceeded);
        assert!(decision.requires_stream_reset);
    }
}

#[test]
fn registry_lock_protection_and_switch_plan() {
    let mut registry = WasapiMixProfileRegistry::new();
    let src_fmt =
        WaveFormatExtensible::new_extensible_ieee_float(44_100, surround_5_1_mask()).validate();
    let tgt_fmt = WaveFormatExtensible::new_extensible_ieee_float(48_000, stereo_mask()).validate();
    assert!(src_fmt.is_ok());
    assert!(tgt_fmt.is_ok());
    if let (Ok(sf), Ok(tf)) = (src_fmt, tgt_fmt) {
        assert!(
            registry
                .register(MixFormatProfile {
                    id: "engine-51".to_string(),
                    format: sf,
                    downmix_policy: DownmixPolicy::FoldToStereo,
                    drift_policy: DriftPolicy::IgnoreBelowPpm(15),
                    preferred_quality: ResamplerQuality::BalancedSinc,
                })
                .is_ok()
        );
        assert!(
            registry
                .register(MixFormatProfile {
                    id: "device-20".to_string(),
                    format: tf,
                    downmix_policy: DownmixPolicy::FoldToStereo,
                    drift_policy: DriftPolicy::IgnoreBelowPpm(15),
                    preferred_quality: ResamplerQuality::BalancedSinc,
                })
                .is_ok()
        );
    }

    assert!(registry.lock("device-20").is_ok());
    assert!(registry.is_locked("device-20"));
    assert!(matches!(
        registry.remove("device-20"),
        Err(WasapiMixSpecError::ProfileLocked(_))
    ));
    let plan = registry.evaluate_switch_plan("engine-51", "device-20", 0, false);
    assert!(plan.is_ok());
    if let Ok(sw) = plan {
        assert!(sw.resampler.triggered);
        assert!(sw.mapping.requires_matrix);
        assert_eq!(sw.total_latency_frames, 32);
    }
    assert_eq!(gain_q15_unity(), 32_768);
    assert_ne!(registry.registry_fingerprint(), 0);
}

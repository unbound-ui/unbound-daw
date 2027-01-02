use super::{
    BitContainerProfile, DevicePeriodConstraints, ExclusiveFormatCandidate, PeriodAlignMode,
    SpeakerBit, SpeakerLayoutPreset, SubFormatGuid, WasapiExclusiveFormatError,
    WasapiExclusivePolicy, WaveFormatExtensible, align_event_period_plan, analyze_channel_mask,
    build_exclusive_fallback_chain, compute_dma_frame_quantum, validate_exclusive_device_matrix,
    validate_wave_format_extensible,
};

#[test]
fn stereo_pcm24_in_32_roundtrip_wire_and_validation() {
    let policy = WasapiExclusivePolicy::default();
    let format = match WaveFormatExtensible::from_profile(
        48_000,
        2,
        SpeakerLayoutPreset::Stereo.channel_mask(),
        BitContainerProfile::Pcm24In32,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构造合法格式失败: {}", err);
            return;
        }
    };

    assert_eq!(format.format_tag, 0xFFFE);
    assert_eq!(format.cb_size, 22);
    assert_eq!(format.bits_per_sample, 32);
    assert_eq!(format.valid_bits_per_sample, 24);
    assert_eq!(format.block_align, 8);
    assert_eq!(format.avg_bytes_per_sec, 384_000);

    let encoded = format.encode_le_bytes();
    let decoded = match WaveFormatExtensible::decode_le_bytes(&encoded) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "解码 40 字节格式头失败: {}", err);
            return;
        }
    };
    assert_eq!(decoded, format);

    let validated = match validate_wave_format_extensible(&decoded, &policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "校验合法格式失败: {}", err);
            return;
        }
    };
    assert_eq!(validated.profile, Some(BitContainerProfile::Pcm24In32));
    assert_eq!(validated.padding_bits, 8);
    assert_eq!(validated.frame_quantum_for_dma, 16);
    assert_eq!(
        validated.channel_analysis.ordered_speakers,
        vec![SpeakerBit::FrontLeft, SpeakerBit::FrontRight]
    );
}

#[test]
fn channel_mask_surround_and_error_checks() {
    let analysis =
        match analyze_channel_mask(6, SpeakerLayoutPreset::Surround51Side.channel_mask(), false) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "5.1 声道掩码解析失败: {}", err);
                return;
            }
        };
    assert!(!analysis.is_direct_out);
    assert_eq!(analysis.ordered_speakers.len(), 6);
    assert_eq!(
        analysis.index_to_speaker.get(&0),
        Some(&SpeakerBit::FrontLeft)
    );
    assert_eq!(
        analysis.index_to_speaker.get(&3),
        Some(&SpeakerBit::LowFrequency)
    );
    assert_eq!(
        analysis.index_to_speaker.get(&5),
        Some(&SpeakerBit::SideRight)
    );

    let reserved_err = analyze_channel_mask(2, 0x0004_0001, true);
    assert!(matches!(
        reserved_err,
        Err(WasapiExclusiveFormatError::ReservedSpeakerBitsSet {
            reserved_bits: 0x0004_0000
        })
    ));

    let mismatch_err = analyze_channel_mask(4, SpeakerLayoutPreset::Stereo.channel_mask(), true);
    assert!(matches!(
        mismatch_err,
        Err(WasapiExclusiveFormatError::ChannelMaskBitCountMismatch {
            mask_bits: 2,
            channels: 4
        })
    ));

    let zero_disallowed = analyze_channel_mask(8, 0, false);
    assert!(matches!(
        zero_disallowed,
        Err(WasapiExclusiveFormatError::ZeroChannelMaskDisallowed)
    ));

    let zero_allowed = match analyze_channel_mask(8, 0, true) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "直出零掩码校验失败: {}", err);
            return;
        }
    };
    assert!(zero_allowed.is_direct_out);
    assert!(zero_allowed.ordered_speakers.is_empty());
}

#[test]
fn packed_24bit_and_ieee_float_policy_guards() {
    let mut policy = WasapiExclusivePolicy::default();
    let packed = match WaveFormatExtensible::from_profile(
        48_000,
        2,
        SpeakerLayoutPreset::Stereo.channel_mask(),
        BitContainerProfile::Pcm24In24,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构造 24 位紧凑格式失败: {}", err);
            return;
        }
    };

    assert!(matches!(
        validate_wave_format_extensible(&packed, &policy),
        Err(WasapiExclusiveFormatError::Packed24BitDisallowed)
    ));

    policy.allow_packed_24bit = true;
    let validated = match validate_wave_format_extensible(&packed, &policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "开启策略后 24 位紧凑格式应通过: {}", err);
            return;
        }
    };
    assert_eq!(validated.frame_quantum_for_dma, 64);

    let mut bad_float = packed;
    bad_float.sub_format = SubFormatGuid::IeeeFloat;
    assert!(matches!(
        validate_wave_format_extensible(&bad_float, &policy),
        Err(WasapiExclusiveFormatError::UnsupportedIeeeFloatBitDepth {
            container_bits: 24,
            valid_bits: 24
        })
    ));
}

#[test]
fn event_period_dma_alignment_up_nearest_and_strict() {
    let format = match WaveFormatExtensible::from_profile(
        44_100,
        2,
        SpeakerLayoutPreset::Stereo.channel_mask(),
        BitContainerProfile::Pcm24In32,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构造 44.1k 格式失败: {}", err);
            return;
        }
    };
    let constraints = DevicePeriodConstraints {
        default_period_hns: 100_000,
        min_period_hns: 30_000,
        max_period_hns: 1_000_000,
        dma_alignment_bytes: 128,
    };

    let asym = align_event_period_plan(
        &format,
        100_000,
        50_000,
        &constraints,
        PeriodAlignMode::AlignUp,
    );
    assert!(matches!(
        asym,
        Err(WasapiExclusiveFormatError::EventPeriodAsymmetric {
            buffer_duration_hns: 100_000,
            periodicity_hns: 50_000
        })
    ));

    let strict_err = align_event_period_plan(
        &format,
        100_000,
        100_000,
        &constraints,
        PeriodAlignMode::StrictExact,
    );
    assert!(matches!(
        strict_err,
        Err(WasapiExclusiveFormatError::PeriodNotDmaAligned { .. })
    ));

    let plan_up = match align_event_period_plan(
        &format,
        100_000,
        100_000,
        &constraints,
        PeriodAlignMode::AlignUp,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "向上对齐失败: {}", err);
            return;
        }
    };
    assert_eq!(plan_up.aligned_frames, 448);
    assert_eq!(plan_up.buffer_bytes, 448 * 8);
    assert_eq!(plan_up.buffer_bytes % 128, 0);
    assert!(plan_up.was_adjusted);
    assert_eq!(plan_up.buffer_duration_hns, plan_up.aligned_period_hns);
    assert_eq!(
        plan_up.round_trip_latency_us,
        plan_up.single_buffer_latency_us * 2
    );

    let plan_nearest = match align_event_period_plan(
        &format,
        100_000,
        100_000,
        &constraints,
        PeriodAlignMode::AlignNearest,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "就近对齐失败: {}", err);
            return;
        }
    };
    assert_eq!(plan_nearest.aligned_frames, 448);
    assert_eq!(plan_nearest.buffer_bytes % 128, 0);

    let strict_ok = match align_event_period_plan(
        &format,
        plan_up.aligned_period_hns,
        plan_up.aligned_period_hns,
        &constraints,
        PeriodAlignMode::StrictExact,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "已对齐周期在严格模式下应通过: {}", err);
            return;
        }
    };
    assert!(!strict_ok.was_adjusted);
    assert_eq!(strict_ok.aligned_frames, 448);
}

#[test]
fn dma_frame_quantum_and_fallback_chain() {
    assert_eq!(compute_dma_frame_quantum(4, 128), Ok(32));
    assert_eq!(compute_dma_frame_quantum(6, 128), Ok(64));
    assert_eq!(compute_dma_frame_quantum(8, 128), Ok(16));
    assert_eq!(compute_dma_frame_quantum(32, 128), Ok(4));
    assert!(matches!(
        compute_dma_frame_quantum(8, 100),
        Err(WasapiExclusiveFormatError::InvalidDmaAlignment {
            alignment_bytes: 100
        })
    ));

    let chain_no_packed = build_exclusive_fallback_chain(BitContainerProfile::Pcm24In32, false);
    assert_eq!(
        chain_no_packed,
        vec![
            BitContainerProfile::Pcm24In32,
            BitContainerProfile::IeeeFloat32,
            BitContainerProfile::Pcm32In32,
            BitContainerProfile::Pcm16In16,
        ]
    );

    let chain_with_packed = build_exclusive_fallback_chain(BitContainerProfile::IeeeFloat32, true);
    assert_eq!(chain_with_packed.len(), 5);
    assert_eq!(chain_with_packed[0], BitContainerProfile::IeeeFloat32);
    assert_eq!(chain_with_packed[3], BitContainerProfile::Pcm24In24);
}

#[test]
fn wire_corruption_and_header_invariants() {
    assert!(matches!(
        WaveFormatExtensible::decode_le_bytes(&[0u8; 39]),
        Err(WasapiExclusiveFormatError::InvalidWireLength {
            actual: 39,
            required: 40
        })
    ));

    let policy = WasapiExclusivePolicy::default();
    let mut fmt = match WaveFormatExtensible::from_profile(
        48_000,
        2,
        SpeakerLayoutPreset::Stereo.channel_mask(),
        BitContainerProfile::IeeeFloat32,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "构造浮点格式失败: {}", err);
            return;
        }
    };
    fmt.format_tag = 0x0001;
    assert!(matches!(
        validate_wave_format_extensible(&fmt, &policy),
        Err(WasapiExclusiveFormatError::InvalidFormatTag {
            actual: 0x0001,
            required: 0xFFFE
        })
    ));

    fmt.format_tag = 0xFFFE;
    fmt.cb_size = 18;
    assert!(matches!(
        validate_wave_format_extensible(&fmt, &policy),
        Err(WasapiExclusiveFormatError::InvalidExtensionSize {
            actual: 18,
            required: 22
        })
    ));

    fmt.cb_size = 22;
    fmt.block_align = 4;
    assert!(matches!(
        validate_wave_format_extensible(&fmt, &policy),
        Err(WasapiExclusiveFormatError::BlockAlignMismatch {
            actual: 4,
            required: 8
        })
    ));

    fmt.block_align = 8;
    fmt.avg_bytes_per_sec = 100;
    assert!(matches!(
        validate_wave_format_extensible(&fmt, &policy),
        Err(WasapiExclusiveFormatError::AvgBytesPerSecMismatch {
            actual: 100,
            required: 384_000
        })
    ));
}

#[test]
fn matrix_validation_and_chinese_error_messages() {
    let policy = WasapiExclusivePolicy::default();
    let constraints = DevicePeriodConstraints::default();
    let candidates = [
        ExclusiveFormatCandidate {
            sample_rate: 48_000,
            channels: 2,
            channel_mask: SpeakerLayoutPreset::Stereo.channel_mask(),
            profile: BitContainerProfile::Pcm24In32,
            requested_period_hns: 100_000,
        },
        ExclusiveFormatCandidate {
            sample_rate: 96_000,
            channels: 8,
            channel_mask: 0,
            profile: BitContainerProfile::IeeeFloat32,
            requested_period_hns: 50_000,
        },
        ExclusiveFormatCandidate {
            sample_rate: 48_000,
            channels: 2,
            channel_mask: SpeakerLayoutPreset::Stereo.channel_mask(),
            profile: BitContainerProfile::Pcm24In24,
            requested_period_hns: 100_000,
        },
        ExclusiveFormatCandidate {
            sample_rate: 50_000,
            channels: 2,
            channel_mask: SpeakerLayoutPreset::Stereo.channel_mask(),
            profile: BitContainerProfile::Pcm16In16,
            requested_period_hns: 100_000,
        },
        ExclusiveFormatCandidate {
            sample_rate: 48_000,
            channels: 2,
            channel_mask: SpeakerLayoutPreset::Stereo.channel_mask(),
            profile: BitContainerProfile::Pcm32In32,
            requested_period_hns: 10_000,
        },
    ];

    let report = validate_exclusive_device_matrix(
        &candidates,
        &policy,
        &constraints,
        PeriodAlignMode::AlignUp,
    );
    assert_eq!(report.accepted.len(), 2);
    assert_eq!(report.rejected.len(), 3);
    assert!(report.supported_sample_rates.contains(&48_000));
    assert!(report.supported_sample_rates.contains(&96_000));
    assert_eq!(report.error_counts_by_code.get("PACKED_24BIT"), Some(&1));
    assert_eq!(
        report.error_counts_by_code.get("SAMPLE_RATE_POLICY"),
        Some(&1)
    );
    assert_eq!(
        report.error_counts_by_code.get("PERIOD_OUT_OF_RANGE"),
        Some(&1)
    );

    for entry in &report.rejected {
        let msg = entry.error.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

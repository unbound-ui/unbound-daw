use super::{
    IsFormatSupportedResult, WasapiPeriodSpec, WasapiProbeError, WasapiProbePolicy,
    WasapiRateFamily, WasapiSampleFormat, WasapiWaveFormat, compute_period_alignment,
    default_channel_mask, probe_exclusive_format,
};

#[test]
fn format_validation_and_block_align() {
    let f32_stereo = WasapiWaveFormat::new(48_000, 2, WasapiSampleFormat::Float32);
    assert!(f32_stereo.is_ok());
    if let Ok(fmt) = f32_stereo {
        assert_eq!(fmt.block_align_bytes(), Ok(8));
        assert_eq!(fmt.avg_bytes_per_sec(), Ok(384_000));
        assert!(!fmt.is_extensible_required());
        assert_eq!(fmt.rate_family(), WasapiRateFamily::Base48k);
        assert_eq!(fmt.channel_mask, default_channel_mask(2));
    }

    let i24_in32 = WasapiWaveFormat::new(96_000, 2, WasapiSampleFormat::Int24In32);
    assert!(i24_in32.is_ok());
    if let Ok(fmt) = i24_in32 {
        assert_eq!(fmt.format.container_bits(), 32);
        assert_eq!(fmt.format.valid_bits(), 24);
        assert_eq!(fmt.block_align_bytes(), Ok(8));
        assert!(fmt.is_extensible_required());
    }

    let i24_packed = WasapiWaveFormat::new(44_100, 2, WasapiSampleFormat::Int24Packed);
    assert!(i24_packed.is_ok());
    if let Ok(fmt) = i24_packed {
        assert_eq!(fmt.block_align_bytes(), Ok(6));
        assert_eq!(fmt.avg_bytes_per_sec(), Ok(264_600));
        assert_eq!(fmt.rate_family(), WasapiRateFamily::Base44k1);
    }

    assert!(matches!(
        WasapiWaveFormat::new(1_000, 2, WasapiSampleFormat::Int32),
        Err(WasapiProbeError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        WasapiWaveFormat::new(48_000, 0, WasapiSampleFormat::Int32),
        Err(WasapiProbeError::InvalidChannelCount { .. })
    ));
    assert!(matches!(
        WasapiWaveFormat::with_channel_mask(48_000, 2, WasapiSampleFormat::Int32, 0x01),
        Err(WasapiProbeError::InvalidChannelMask { .. })
    ));
}

#[test]
fn probe_plan_priority_and_family_filter() {
    let Ok(mut policy) =
        WasapiProbePolicy::standard_exclusive(96_000, WasapiSampleFormat::Float32, 2)
    else {
        return assert!(false, "策略构造失败");
    };
    policy.fallback_rates_hz = vec![96_000, 88_200, 48_000, 44_100];
    policy.fallback_formats = vec![
        WasapiSampleFormat::Int32,
        WasapiSampleFormat::Int24In32,
        WasapiSampleFormat::Int24Packed,
    ];
    policy.allow_rate_family_switch = false;
    policy.rate_before_bit_depth = false;

    let Ok(plan) = policy.build_probe_plan() else {
        return assert!(false, "探测计划构造失败");
    };
    assert_eq!(plan.len(), 8);
    assert_eq!(plan[0].sample_rate_hz, 96_000);
    assert_eq!(plan[0].format, WasapiSampleFormat::Float32);
    assert_eq!(plan[1].sample_rate_hz, 96_000);
    assert_eq!(plan[1].format, WasapiSampleFormat::Int32);
    assert_eq!(plan[4].sample_rate_hz, 48_000);
    assert_eq!(plan[4].format, WasapiSampleFormat::Float32);
    assert!(
        plan.iter()
            .all(|c| c.sample_rate_hz != 44_100 && c.sample_rate_hz != 88_200)
    );

    policy.rate_before_bit_depth = true;
    let Ok(plan_rate_first) = policy.build_probe_plan() else {
        return assert!(false, "采样率优先探测计划构造失败");
    };
    assert_eq!(plan_rate_first[0].sample_rate_hz, 96_000);
    assert_eq!(plan_rate_first[0].format, WasapiSampleFormat::Float32);
    assert_eq!(plan_rate_first[1].sample_rate_hz, 48_000);
    assert_eq!(plan_rate_first[1].format, WasapiSampleFormat::Float32);
    assert_eq!(plan_rate_first[2].sample_rate_hz, 96_000);
    assert_eq!(plan_rate_first[2].format, WasapiSampleFormat::Int32);
}

#[test]
fn probe_fallback_to_int24_packed_succeeds() {
    let Ok(mut policy) =
        WasapiProbePolicy::standard_exclusive(48_000, WasapiSampleFormat::Float32, 2)
    else {
        return assert!(false, "策略构造失败");
    };
    policy.fallback_rates_hz = vec![48_000, 44_100];
    let Ok(period_spec) = WasapiPeriodSpec::hd_audio_default(53_333) else {
        return assert!(false, "周期参数构造失败");
    };

    let outcome = probe_exclusive_format(&policy, period_spec, |fmt| {
        if fmt.sample_rate_hz == 48_000 && fmt.format == WasapiSampleFormat::Int24Packed {
            IsFormatSupportedResult::SupportedExact
        } else {
            IsFormatSupportedResult::UnsupportedFormat
        }
    });
    assert!(outcome.is_ok());
    if let Ok(done) = outcome {
        assert_eq!(done.selected_format.sample_rate_hz, 48_000);
        assert_eq!(done.selected_format.format, WasapiSampleFormat::Int24Packed);
        assert!(!done.used_fallback_rate);
        assert!(done.used_fallback_format);
        assert!(!done.used_closest_match);
        assert_eq!(done.attempts.len(), 4);
        assert_eq!(done.attempts_by_rate.get(&48_000), Some(&4));
        assert_eq!(
            done.attempts_by_format.get(&WasapiSampleFormat::Float32),
            Some(&1)
        );
        assert_eq!(done.alignment.buffer_bytes % 128, 0);
    }
}

#[test]
fn probe_rejects_closest_match_unless_allowed() {
    let Ok(mut policy) =
        WasapiProbePolicy::standard_exclusive(48_000, WasapiSampleFormat::Float32, 2)
    else {
        return assert!(false, "策略构造失败");
    };
    policy.fallback_rates_hz = vec![48_000];
    policy.fallback_formats = vec![WasapiSampleFormat::Float32];
    let Ok(suggested) = WasapiWaveFormat::new(44_100, 2, WasapiSampleFormat::Int32) else {
        return assert!(false, "建议格式构造失败");
    };
    let Ok(period_spec) = WasapiPeriodSpec::hd_audio_default(50_000) else {
        return assert!(false, "周期参数构造失败");
    };

    let rejected = probe_exclusive_format(&policy, period_spec, |_| {
        IsFormatSupportedResult::SupportedClosestMatch(suggested)
    });
    assert!(matches!(
        rejected,
        Err(WasapiProbeError::NoSupportedFormat { attempts: 1 })
    ));

    policy.allow_closest_match_in_exclusive = true;
    let accepted = probe_exclusive_format(&policy, period_spec, |_| {
        IsFormatSupportedResult::SupportedClosestMatch(suggested)
    });
    assert!(accepted.is_ok());
    if let Ok(done) = accepted {
        assert_eq!(done.selected_format, suggested);
        assert!(done.used_closest_match);
        assert!(done.used_fallback_rate);
        assert!(done.used_fallback_format);
    }
}

#[test]
fn probe_aborts_on_fatal_hresult_with_chinese_error() {
    let Ok(policy) = WasapiProbePolicy::standard_exclusive(48_000, WasapiSampleFormat::Float32, 2)
    else {
        return assert!(false, "策略构造失败");
    };
    let Ok(period_spec) = WasapiPeriodSpec::hd_audio_default(100_000) else {
        return assert!(false, "周期参数构造失败");
    };

    let err = probe_exclusive_format(&policy, period_spec, |_| {
        IsFormatSupportedResult::ExclusiveModeNotAllowed
    });
    assert!(err.is_err());
    if let Err(detail) = err {
        let msg = detail.to_string();
        assert!(msg.contains("禁止独占模式"));
        assert!(msg.contains("0x8889000E"));
    }
}

#[test]
fn period_alignment_handles_int24_packed_and_realign_flag() {
    let Ok(fmt) = WasapiWaveFormat::new(44_100, 2, WasapiSampleFormat::Int24Packed) else {
        return assert!(false, "格式构造失败");
    };
    let Ok(spec) = WasapiPeriodSpec::hd_audio_default(20_000) else {
        return assert!(false, "周期参数构造失败");
    };
    let Ok(aligned) = compute_period_alignment(fmt, spec) else {
        return assert!(false, "周期对齐计算失败");
    };
    assert_eq!(aligned.clamped_period_100ns, 30_000);
    assert_eq!(aligned.block_align_bytes, 6);
    assert_eq!(aligned.frame_quantum, 64);
    assert_eq!(aligned.buffer_bytes % 128, 0);
    assert!(aligned.aligned_frames >= aligned.raw_frames);
    assert_eq!(aligned.aligned_frames % aligned.frame_quantum, 0);
    assert!(aligned.requires_realign);
    assert_eq!(
        aligned.double_buffer_latency_us,
        aligned.single_buffer_us * 2
    );

    let Ok(policy) =
        WasapiProbePolicy::standard_exclusive(44_100, WasapiSampleFormat::Int24Packed, 2)
    else {
        return assert!(false, "策略构造失败");
    };
    let outcome = probe_exclusive_format(&policy, spec, |_| {
        IsFormatSupportedResult::BufferSizeNotAligned
    });
    assert!(outcome.is_ok());
    if let Ok(done) = outcome {
        assert!(done.realign_triggered);
        assert_eq!(done.alignment.buffer_bytes % 128, 0);
    }
}

#[test]
fn period_spec_validation_rejects_zero_alignment() {
    let err = WasapiPeriodSpec::new(100_000, 30_000, 50_000, 0);
    assert!(matches!(err, Err(WasapiProbeError::InvalidPeriod { .. })));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("对齐粒度"));
    }
}

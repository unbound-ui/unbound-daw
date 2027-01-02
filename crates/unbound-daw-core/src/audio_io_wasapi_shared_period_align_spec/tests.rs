use super::{
    DevicePeriodPair, FrameRoundingMode, PcmFrameFormat, PeriodAlignPolicy, ReferenceTimeTicks,
    SharedModeEndpointSpec, SharedModeEnginePeriod, WasapiPeriodError, WasapiPeriodRegistry,
    common_alignment_candidates, convert_frames_between_rates, frames_to_ticks, gcd_u32,
    is_standard_sample_rate, lcm_u32, round_down_multiple, round_up_multiple, ticks_to_frames,
};

fn sample_48k_spec() -> Result<SharedModeEndpointSpec, WasapiPeriodError> {
    Ok(SharedModeEndpointSpec {
        endpoint_id: "wasapi-shared-main-48k".to_owned(),
        format: PcmFrameFormat::new(48_000, 2, 4)?,
        device_periods: DevicePeriodPair::new(
            ReferenceTimeTicks::from_millis_exact(10)?,
            ReferenceTimeTicks::from_millis_exact(3)?,
        )?,
        engine_period: SharedModeEnginePeriod::new(48_000, 480, 16, 128, 960)?,
    })
}

#[test]
fn reference_time_ticks_conversions() -> Result<(), WasapiPeriodError> {
    let ten_ms = ReferenceTimeTicks::from_millis_exact(10)?;
    assert_eq!(ten_ms.as_ticks(), 100_000);
    assert_eq!(ten_ms.as_micros_floor(), 10_000);
    assert_eq!(ten_ms.as_micros_ceil(), 10_000);
    assert!((ten_ms.as_millis_f64() - 10.0).abs() < 1e-9);

    let sub_us = ReferenceTimeTicks::new(25)?;
    assert_eq!(sub_us.as_micros_floor(), 2);
    assert_eq!(sub_us.as_micros_ceil(), 3);

    assert_eq!(
        ReferenceTimeTicks::new(0),
        Err(WasapiPeriodError::ZeroPeriodTicks { field: "ticks" })
    );
    Ok(())
}

#[test]
fn device_period_pair_validation_and_frames() -> Result<(), WasapiPeriodError> {
    let pair = DevicePeriodPair::new(
        ReferenceTimeTicks::from_millis_exact(10)?,
        ReferenceTimeTicks::from_millis_exact(3)?,
    )?;
    assert_eq!(pair.default_frames(48_000, FrameRoundingMode::Floor)?, 480);
    assert_eq!(pair.minimum_frames(48_000, FrameRoundingMode::Floor)?, 144);
    assert_eq!(
        pair.default_frames(44_100, FrameRoundingMode::NearestHalfUp)?,
        441
    );
    assert_eq!(pair.minimum_frames(44_100, FrameRoundingMode::Floor)?, 132);
    assert_eq!(pair.minimum_frames(44_100, FrameRoundingMode::Ceil)?, 133);

    let bad = DevicePeriodPair::new(
        ReferenceTimeTicks::from_millis_exact(3)?,
        ReferenceTimeTicks::from_millis_exact(10)?,
    );
    assert_eq!(
        bad,
        Err(WasapiPeriodError::MinExceedsDefault {
            min_ticks: 100_000,
            default_ticks: 30_000,
        })
    );
    Ok(())
}

#[test]
fn engine_period_alignment_policies() -> Result<(), WasapiPeriodError> {
    let engine = SharedModeEnginePeriod::new(48_000, 480, 16, 128, 960)?;
    assert!(engine.is_aligned(256));
    assert!(!engine.is_aligned(250));
    assert!(engine.is_in_bounds(128));
    assert!(!engine.is_in_bounds(112));

    assert_eq!(
        engine.align_period_frames(256, PeriodAlignPolicy::StrictExact)?,
        256
    );
    assert_eq!(
        engine.align_period_frames(250, PeriodAlignPolicy::StrictExact),
        Err(WasapiPeriodError::UnalignedFrameCount {
            requested: 250,
            fundamental: 16,
        })
    );
    assert_eq!(
        engine.align_period_frames(250, PeriodAlignPolicy::RoundUpClamped)?,
        256
    );
    assert_eq!(
        engine.align_period_frames(250, PeriodAlignPolicy::RoundDownClamped)?,
        240
    );
    assert_eq!(
        engine.align_period_frames(248, PeriodAlignPolicy::RoundNearestClamped)?,
        256
    );
    assert_eq!(
        engine.align_period_frames(247, PeriodAlignPolicy::RoundNearestClamped)?,
        240
    );
    assert_eq!(
        engine.align_period_frames(64, PeriodAlignPolicy::RoundUpClamped)?,
        128
    );
    assert_eq!(
        engine.align_period_frames(2048, PeriodAlignPolicy::RoundDownClamped)?,
        960
    );
    Ok(())
}

#[test]
fn engine_period_rejects_invalid_definitions() {
    assert_eq!(
        SharedModeEnginePeriod::new(48_000, 480, 0, 128, 960),
        Err(WasapiPeriodError::FundamentalPeriodZero)
    );
    assert_eq!(
        SharedModeEnginePeriod::new(48_000, 100, 16, 128, 960),
        Err(WasapiPeriodError::InvalidPeriodOrdering {
            min_frames: 128,
            default_frames: 100,
            max_frames: 960,
        })
    );
    assert_eq!(
        SharedModeEnginePeriod::new(48_000, 481, 16, 128, 960),
        Err(WasapiPeriodError::PeriodNotMultipleOfFundamental {
            field: "default_period_frames",
            frames: 481,
            fundamental: 16,
        })
    );
}

#[test]
fn pcm_frame_format_and_byte_conversions() -> Result<(), WasapiPeriodError> {
    let fmt = PcmFrameFormat::new(48_000, 2, 4)?;
    assert_eq!(fmt.block_align, 8);
    assert_eq!(fmt.frames_to_bytes(480)?, 3_840);
    assert_eq!(fmt.bytes_to_frames_exact(3_840)?, 480);
    assert_eq!(fmt.avg_bytes_per_sec()?, 384_000);
    assert_eq!(
        fmt.bytes_to_frames_exact(3_841),
        Err(WasapiPeriodError::UnalignedByteCount {
            bytes: 3_841,
            block_align: 8,
        })
    );

    assert_eq!(
        PcmFrameFormat::new(48_000, 0, 4),
        Err(WasapiPeriodError::ZeroChannels)
    );
    assert_eq!(
        PcmFrameFormat::new(48_000, 2, 8),
        Err(WasapiPeriodError::InvalidBytesPerSample {
            bytes_per_sample: 8
        })
    );
    let bad_align = PcmFrameFormat {
        sample_rate_hz: 48_000,
        channels: 2,
        bytes_per_sample: 4,
        block_align: 6,
    };
    assert_eq!(
        bad_align.validate(),
        Err(WasapiPeriodError::InvalidBlockAlign {
            block_align: 6,
            expected: 8,
        })
    );
    Ok(())
}

#[test]
fn endpoint_evaluation_matrix_and_capacity() -> Result<(), WasapiPeriodError> {
    let spec = sample_48k_spec()?;
    let report = spec.evaluate_alignment(130, PeriodAlignPolicy::RoundUpClamped)?;
    assert_eq!(report.aligned_frames, 144);
    assert_eq!(report.delta_frames, 14);
    assert!(report.was_adjusted);
    assert!(report.within_legacy_default);
    assert!(report.within_legacy_minimum);
    assert_eq!(report.buffer_bytes, 1_152);
    assert_eq!(report.effective_ticks.as_ticks(), 30_000);

    let matrix =
        spec.build_alignment_matrix(&[128, 250, 480], PeriodAlignPolicy::RoundUpClamped)?;
    assert_eq!(matrix.len(), 3);
    assert_eq!(matrix.get(&250).map(|r| r.aligned_frames), Some(256));

    let low = spec.recommend_low_latency_frames(ReferenceTimeTicks::from_millis_exact(4)?)?;
    assert_eq!(low, 192);
    assert_eq!(
        spec.recommend_low_latency_frames(ReferenceTimeTicks::from_millis_exact(2)?),
        Err(WasapiPeriodError::RequestedPeriodTooShort {
            requested_ticks: 20_000,
            min_ticks: 30_000,
        })
    );

    spec.verify_buffer_capacity(960, 480, 2)?;
    assert_eq!(
        spec.verify_buffer_capacity(512, 480, 2),
        Err(WasapiPeriodError::BufferCapacityTooSmall {
            buffer_frames: 512,
            required_frames: 960,
        })
    );
    Ok(())
}

#[test]
fn registry_and_audit_summary() -> Result<(), WasapiPeriodError> {
    let mut registry = WasapiPeriodRegistry::new();
    assert!(registry.is_empty());

    let spec = sample_48k_spec()?;
    let id = spec.endpoint_id.clone();
    registry.register(spec.clone())?;
    assert_eq!(registry.len(), 1);
    assert!(registry.endpoint_ids().contains(&id));
    assert!(registry.get(&id).is_some());

    assert_eq!(
        registry.register(spec),
        Err(WasapiPeriodError::DuplicateEndpointId {
            endpoint_id: id.clone(),
        })
    );

    registry.validate_all()?;
    let summary = registry.audit_default_periods()?;
    assert_eq!(summary.get(&id).map(|r| r.aligned_frames), Some(480));

    let removed = registry.remove(&id)?;
    assert_eq!(removed.endpoint_id, id);
    assert!(registry.is_empty());
    assert_eq!(
        registry.remove("absent"),
        Err(WasapiPeriodError::MissingEndpointId {
            endpoint_id: "absent".to_owned(),
        })
    );
    Ok(())
}

#[test]
fn math_helpers_and_rate_conversion() -> Result<(), WasapiPeriodError> {
    assert!(is_standard_sample_rate(48_000));
    assert!(!is_standard_sample_rate(47_999));

    assert_eq!(
        ticks_to_frames(100_000, 96_000, FrameRoundingMode::Floor)?,
        960
    );
    assert_eq!(
        frames_to_ticks(480, 48_000, FrameRoundingMode::Floor)?,
        100_000
    );
    assert_eq!(
        convert_frames_between_rates(480, 48_000, 96_000, FrameRoundingMode::NearestHalfUp)?,
        960
    );
    assert_eq!(
        convert_frames_between_rates(480, 48_000, 44_100, FrameRoundingMode::Floor)?,
        441
    );

    assert_eq!(round_up_multiple(130, 16)?, 144);
    assert_eq!(round_up_multiple(128, 16)?, 128);
    assert_eq!(round_down_multiple(130, 16)?, 128);
    assert_eq!(gcd_u32(480, 441), 3);
    assert_eq!(lcm_u32(16, 48)?, 48);

    let engine = SharedModeEnginePeriod::new(48_000, 480, 16, 128, 960)?;
    let candidates = common_alignment_candidates(&engine);
    assert!(candidates.contains(&128));
    assert!(candidates.contains(&480));
    assert!(candidates.contains(&960));
    assert!(candidates.contains(&256));
    assert!(!candidates.contains(&64));

    let err_msg = WasapiPeriodError::FundamentalPeriodZero.to_string();
    assert!(err_msg.contains("基础粒度"));
    Ok(())
}

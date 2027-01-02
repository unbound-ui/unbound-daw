use std::collections::BTreeSet;

use super::{
    AlsaHwAccessMode, AlsaHwConstraintProfile, AlsaHwRequest, AlsaHwSpecError, AlsaSampleFormat,
    align_down_u32, align_period_and_buffer, align_up_u32, build_downgrade_matrix,
    compute_duration_micros, compute_frame_bytes, negotiate_alsa_hw_params,
    negotiate_sample_format, sample_format_rank_table, verify_negotiated_invariants,
};

fn base_profile() -> AlsaHwConstraintProfile {
    let mut supported_formats = BTreeSet::new();
    supported_formats.insert(AlsaSampleFormat::S32Le);
    supported_formats.insert(AlsaSampleFormat::S24In32Le);
    supported_formats.insert(AlsaSampleFormat::S16Le);

    let mut supported_access_modes = BTreeSet::new();
    supported_access_modes.insert(AlsaHwAccessMode::MmapInterleaved);
    supported_access_modes.insert(AlsaHwAccessMode::RwInterleaved);

    AlsaHwConstraintProfile {
        min_rate_hz: 44_100,
        max_rate_hz: 192_000,
        min_channels: 1,
        max_channels: 8,
        min_period_frames: 64,
        max_period_frames: 4_096,
        min_periods: 2,
        max_periods: 16,
        min_buffer_frames: 512,
        max_buffer_frames: 32_768,
        period_frame_granularity: 64,
        buffer_must_be_period_multiple: true,
        supported_formats,
        supported_access_modes,
    }
}

#[test]
fn test_align_up_and_down_helpers() -> Result<(), AlsaHwSpecError> {
    assert_eq!(align_up_u32(128, 64)?, 128);
    assert_eq!(align_up_u32(130, 64)?, 192);
    assert_eq!(align_down_u32(190, 64)?, 128);
    assert_eq!(align_up_u32(0, 64)?, 0);
    assert!(matches!(
        align_up_u32(128, 0),
        Err(AlsaHwSpecError::InvalidProfile(_))
    ));
    assert!(matches!(
        align_down_u32(128, 0),
        Err(AlsaHwSpecError::InvalidProfile(_))
    ));
    Ok(())
}

#[test]
fn test_sample_format_downgrade_priority() -> Result<(), AlsaHwSpecError> {
    let mut supported = BTreeSet::new();
    supported.insert(AlsaSampleFormat::S24Packed3Le);
    supported.insert(AlsaSampleFormat::S16Le);

    let outcome = negotiate_sample_format(AlsaSampleFormat::F32Le, &supported, true)?;
    assert_eq!(outcome.selected, AlsaSampleFormat::S24Packed3Le);
    assert!(outcome.downgraded);
    assert_eq!(outcome.bit_loss, 8);
    assert!(outcome.reason_zh.contains("位宽降级"));

    let denied = negotiate_sample_format(AlsaSampleFormat::F32Le, &supported, false);
    assert!(matches!(
        denied,
        Err(AlsaHwSpecError::NoCompatibleSampleFormat {
            requested: AlsaSampleFormat::F32Le,
            downgrade_allowed: false
        })
    ));

    let mut only_float = BTreeSet::new();
    only_float.insert(AlsaSampleFormat::F32Le);
    let no_lower = negotiate_sample_format(AlsaSampleFormat::S16Le, &only_float, true);
    assert!(matches!(
        no_lower,
        Err(AlsaHwSpecError::NoCompatibleSampleFormat {
            requested: AlsaSampleFormat::S16Le,
            downgrade_allowed: true
        })
    ));
    Ok(())
}

#[test]
fn test_downgrade_matrix_and_rank_table() {
    let mut supported = BTreeSet::new();
    supported.insert(AlsaSampleFormat::S24In32Le);
    supported.insert(AlsaSampleFormat::S16Le);

    let matrix = build_downgrade_matrix(&supported);
    assert_eq!(
        matrix.get(&AlsaSampleFormat::F32Le),
        Some(&Some(AlsaSampleFormat::S24In32Le))
    );
    assert_eq!(
        matrix.get(&AlsaSampleFormat::S32Le),
        Some(&Some(AlsaSampleFormat::S24In32Le))
    );
    assert_eq!(
        matrix.get(&AlsaSampleFormat::S24In32Le),
        Some(&Some(AlsaSampleFormat::S24In32Le))
    );
    assert_eq!(
        matrix.get(&AlsaSampleFormat::S24Packed3Le),
        Some(&Some(AlsaSampleFormat::S16Le))
    );
    assert_eq!(
        matrix.get(&AlsaSampleFormat::S16Le),
        Some(&Some(AlsaSampleFormat::S16Le))
    );

    let ranks = sample_format_rank_table();
    assert_eq!(ranks.len(), 5);
    assert_eq!(ranks.get(&AlsaSampleFormat::F32Le), Some(&5));
    assert_eq!(ranks.get(&AlsaSampleFormat::S16Le), Some(&1));
}

#[test]
fn test_negotiate_full_aligns_period_downgrades_format_and_raises_buffer()
-> Result<(), AlsaHwSpecError> {
    let profile = base_profile();
    let request = AlsaHwRequest {
        desired_rate_hz: 48_000,
        desired_channels: 2,
        desired_format: AlsaSampleFormat::F32Le,
        desired_access: AlsaHwAccessMode::MmapInterleaved,
        desired_period_frames: 100,
        desired_periods: 2,
        allow_format_downgrade: true,
        allow_period_align_up: true,
        minimum_latency_guard_frames: 600,
    };

    let params = negotiate_alsa_hw_params(&profile, &request)?;
    assert_eq!(params.format, AlsaSampleFormat::S32Le);
    assert!(params.format_outcome.downgraded);
    assert_eq!(params.period_frames, 128);
    assert_eq!(params.periods, 5);
    assert_eq!(params.buffer_frames, 640);
    assert!(params.raised_for_min_buffer);
    assert!(params.is_period_buffer_aligned());
    assert!(params.meets_min_buffer(&profile));
    assert_eq!(params.period_bytes, 128 * 2 * 4);
    assert_eq!(params.buffer_bytes, 640 * 2 * 4);
    assert_eq!(params.period_duration_us, 2_666);
    assert_eq!(params.buffer_duration_us, 13_333);

    let snapshot = params.to_kv_snapshot();
    assert_eq!(snapshot.get("format").map(String::as_str), Some("S32_LE"));
    assert_eq!(
        snapshot.get("period_frames").map(String::as_str),
        Some("128")
    );
    assert_eq!(
        snapshot.get("buffer_frames").map(String::as_str),
        Some("640")
    );
    assert_eq!(
        snapshot.get("raised_for_min_buffer").map(String::as_str),
        Some("true")
    );
    Ok(())
}

#[test]
fn test_reject_min_buffer_when_align_up_disabled() {
    let profile = base_profile();
    let err = align_period_and_buffer(128, 2, &profile, false, 0);
    assert!(matches!(
        err,
        Err(AlsaHwSpecError::BufferBelowMinimumConstraint {
            buffer_frames: 256,
            required_min: 512
        })
    ));
}

#[test]
fn test_reject_period_or_buffer_out_of_range() {
    let profile = base_profile();
    assert!(matches!(
        align_period_and_buffer(0, 2, &profile, true, 0),
        Err(AlsaHwSpecError::ZeroPeriodOrCount)
    ));
    assert!(matches!(
        align_period_and_buffer(4_096, 10, &profile, true, 0),
        Err(AlsaHwSpecError::BufferExceedsMaximumConstraint { .. })
    ));
    assert!(matches!(
        align_period_and_buffer(64, 2, &profile, true, 2_048),
        Err(AlsaHwSpecError::PeriodCountOutOfRange { .. })
    ));
}

#[test]
fn test_verify_invariants_detects_unaligned_buffer() -> Result<(), AlsaHwSpecError> {
    let profile = base_profile();
    let request = AlsaHwRequest {
        desired_rate_hz: 96_000,
        desired_channels: 4,
        desired_format: AlsaSampleFormat::S24In32Le,
        desired_access: AlsaHwAccessMode::RwInterleaved,
        desired_period_frames: 256,
        desired_periods: 4,
        allow_format_downgrade: false,
        allow_period_align_up: false,
        minimum_latency_guard_frames: 0,
    };

    let mut params = negotiate_alsa_hw_params(&profile, &request)?;
    verify_negotiated_invariants(&profile, &params)?;

    params.buffer_frames = 1_000;
    let err = verify_negotiated_invariants(&profile, &params);
    assert!(matches!(
        err,
        Err(AlsaHwSpecError::BufferNotPeriodMultiple {
            buffer_frames: 1_000,
            period_frames: 256
        })
    ));
    Ok(())
}

#[test]
fn test_frame_bytes_and_duration_calculations() -> Result<(), AlsaHwSpecError> {
    assert_eq!(compute_frame_bytes(2, AlsaSampleFormat::S24Packed3Le)?, 6);
    assert_eq!(compute_frame_bytes(8, AlsaSampleFormat::F32Le)?, 32);
    assert_eq!(compute_duration_micros(480, 48_000)?, 10_000);
    assert!(matches!(
        compute_frame_bytes(0, AlsaSampleFormat::S16Le),
        Err(AlsaHwSpecError::InvalidProfile(_))
    ));
    assert!(matches!(
        compute_duration_micros(480, 0),
        Err(AlsaHwSpecError::InvalidProfile(_))
    ));
    Ok(())
}

use super::{
    AlsaAccessMode, AlsaHwParamsError, AlsaSampleFormat, AlsaStreamDirection, align_period_frames,
    compute_frame_bytes, default_low_latency_request, default_realtime_capabilities,
    negotiate_access_mode, negotiate_hw_params, negotiate_sample_rate, validate_capabilities,
    validate_request, verify_config_invariants,
};
use std::collections::BTreeSet;

#[test]
fn test_default_negotiation_exact_match() -> Result<(), AlsaHwParamsError> {
    let caps = default_realtime_capabilities("hw:0,0");
    let req = default_low_latency_request();
    let res = negotiate_hw_params(&caps, &req)?;

    assert!(res.exact_period_match);
    assert!(res.exact_periods_match);
    assert!(res.exact_rate_match);
    assert!(!res.used_fallback_access);
    assert_eq!(res.config.access_mode, AlsaAccessMode::MmapNonInterleaved);
    assert_eq!(res.config.sample_rate_hz, 48_000);
    assert_eq!(res.config.period_frames, 128);
    assert_eq!(res.config.periods, 3);
    assert_eq!(res.config.buffer_frames, 384);
    assert_eq!(res.config.frame_bytes, 8);
    assert_eq!(res.config.period_bytes, 1024);
    assert_eq!(res.config.buffer_bytes, 3072);
    assert!(res.config.disable_period_wakeup);
    assert_eq!(res.config.avail_min_frames, 128);
    assert_eq!(res.config.start_threshold_frames, 256);
    assert_eq!(res.config.stop_threshold_frames, 384);
    assert!(res.notes.is_empty());
    verify_config_invariants(&caps, &res.config)?;
    Ok(())
}

#[test]
fn test_access_mode_fallback_to_rw_interleaved() -> Result<(), AlsaHwParamsError> {
    let mut caps = default_realtime_capabilities("hw:1,0");
    let mut modes = BTreeSet::new();
    modes.insert(AlsaAccessMode::RwInterleaved);
    caps.supported_access_modes = modes;
    let req = default_low_latency_request();

    let (mode, used_fallback) = negotiate_access_mode(&caps, true, true)?;
    assert_eq!(mode, AlsaAccessMode::RwInterleaved);
    assert!(used_fallback);

    let res = negotiate_hw_params(&caps, &req)?;
    assert!(res.used_fallback_access);
    assert!(!res.config.disable_period_wakeup);
    assert!(res.notes.iter().any(|note| note.code == "ACCESS_FALLBACK"));
    assert!(
        res.notes
            .iter()
            .any(|note| note.code == "PERIOD_WAKEUP_KEPT")
    );
    Ok(())
}

#[test]
fn test_period_alignment_rounds_to_nearest_step() -> Result<(), AlsaHwParamsError> {
    assert_eq!(align_period_frames(130, 32, 4096, 16)?, 128);
    assert_eq!(align_period_frames(140, 32, 4096, 16)?, 144);
    assert_eq!(align_period_frames(10, 32, 4096, 16)?, 32);
    assert_eq!(align_period_frames(5000, 32, 4096, 16)?, 4096);
    Ok(())
}

#[test]
fn test_sample_rate_fallback_order() -> Result<(), AlsaHwParamsError> {
    let mut caps = default_realtime_capabilities("hw:0,1");
    caps.supported_sample_rates_hz.remove(&48_000);
    let (rate, exact) = negotiate_sample_rate(&caps, 48_000, &[44_100, 96_000])?;
    assert_eq!(rate, 44_100);
    assert!(!exact);

    caps.supported_sample_rates_hz.remove(&44_100);
    let (rate_next, exact_next) = negotiate_sample_rate(&caps, 48_000, &[44_100, 96_000])?;
    assert_eq!(rate_next, 96_000);
    assert!(!exact_next);
    Ok(())
}

#[test]
fn test_latency_budget_exceeded_error() {
    let caps = default_realtime_capabilities("hw:0,0");
    let mut req = default_low_latency_request();
    req.max_roundtrip_latency_ms = 0.5;
    let err = negotiate_hw_params(&caps, &req);
    assert!(matches!(
        err,
        Err(AlsaHwParamsError::LatencyBudgetExceeded { .. })
    ));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("协商结果延迟超出预算"));
    }
}

#[test]
fn test_channel_count_and_direction_validation() {
    let mut caps = default_realtime_capabilities("hw:0,0");
    caps.direction = AlsaStreamDirection::Playback;
    let mut req = default_low_latency_request();
    req.direction = AlsaStreamDirection::Capture;
    assert!(matches!(
        negotiate_hw_params(&caps, &req),
        Err(AlsaHwParamsError::InvalidRequest(_))
    ));

    caps.direction = AlsaStreamDirection::Duplex;
    req.direction = AlsaStreamDirection::Duplex;
    req.channels = 64;
    assert!(matches!(
        negotiate_hw_params(&caps, &req),
        Err(AlsaHwParamsError::ChannelCountOutOfRange { .. })
    ));
}

#[test]
fn test_buffer_bytes_limit_forces_smaller_period_count() -> Result<(), AlsaHwParamsError> {
    let mut caps = default_realtime_capabilities("hw:0,0");
    caps.max_buffer_bytes = 2048;
    let req = default_low_latency_request();
    let res = negotiate_hw_params(&caps, &req)?;
    assert_eq!(res.config.period_frames, 128);
    assert_eq!(res.config.periods, 2);
    assert_eq!(res.config.buffer_bytes, 2048);
    assert!(!res.exact_periods_match);
    Ok(())
}

#[test]
fn test_format_fallback_and_frame_bytes() -> Result<(), AlsaHwParamsError> {
    let mut caps = default_realtime_capabilities("hw:0,0");
    caps.supported_formats.remove(&AlsaSampleFormat::F32Le);
    let req = default_low_latency_request();
    let res = negotiate_hw_params(&caps, &req)?;
    assert_eq!(res.config.format, AlsaSampleFormat::S32Le);
    assert_eq!(compute_frame_bytes(AlsaSampleFormat::S24PackedLe, 2)?, 6);
    assert_eq!(compute_frame_bytes(AlsaSampleFormat::S16Le, 4)?, 8);
    assert!(res.notes.iter().any(|note| note.code == "FORMAT_FALLBACK"));
    Ok(())
}

#[test]
fn test_invalid_capabilities_and_request_rejected() {
    let mut caps = default_realtime_capabilities("  ");
    assert!(matches!(
        validate_capabilities(&caps),
        Err(AlsaHwParamsError::InvalidCapabilities(_))
    ));
    caps.device_id = "hw:0,0".to_string();
    caps.period_frames_step = 0;
    assert!(matches!(
        validate_capabilities(&caps),
        Err(AlsaHwParamsError::InvalidCapabilities(_))
    ));

    let mut req = default_low_latency_request();
    req.max_roundtrip_latency_ms = f64::NAN;
    assert!(matches!(
        validate_request(&req),
        Err(AlsaHwParamsError::InvalidRequest(_))
    ));
}

#[test]
fn test_capture_start_threshold_and_snapshot() -> Result<(), AlsaHwParamsError> {
    let caps = default_realtime_capabilities("hw:2,0");
    let mut req = default_low_latency_request();
    req.direction = AlsaStreamDirection::Capture;
    let res = negotiate_hw_params(&caps, &req)?;
    assert_eq!(res.config.start_threshold_frames, 1);
    assert_eq!(
        res.hardware_snapshot.get("device_id").map(String::as_str),
        Some("hw:2,0")
    );
    assert_eq!(
        res.hardware_snapshot.get("direction").map(String::as_str),
        Some("采集")
    );
    Ok(())
}

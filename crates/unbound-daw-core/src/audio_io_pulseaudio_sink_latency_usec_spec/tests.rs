use super::{
    BackfillPolicy, PulseAudioLatencyAttr, PulseAudioLatencyError, PulseAudioNegotiationRequest,
    PulseAudioSampleFormat, audit_pulseaudio_candidates, bytes_to_usec, frame_bytes,
    negotiate_sample_rate, recommended_backfill_bytes, usec_to_bytes_aligned,
    validate_pulseaudio_sink_latency,
};
use std::collections::{BTreeMap, BTreeSet};

fn base_supported_rates() -> BTreeSet<u32> {
    let mut set = BTreeSet::new();
    set.insert(44_100);
    set.insert(48_000);
    set.insert(96_000);
    set
}

fn base_request() -> PulseAudioNegotiationRequest {
    PulseAudioNegotiationRequest {
        requested_rate_hz: 48_000,
        channels: 2,
        sample_format: PulseAudioSampleFormat::F32Le,
        attr: PulseAudioLatencyAttr {
            maxlength_bytes: 32_768,
            tlength_bytes: 8_192,
            prebuf_bytes: 8_192,
            minreq_bytes: 2_048,
            reported_sink_latency_usec: 21_000,
            configured_latency_usec: 20_000,
        },
        backfill_policy: BackfillPolicy::StrictPrebuf,
        supported_rates_hz: base_supported_rates(),
        default_rate_hz: 48_000,
        alt_rate_hz: Some(44_100),
        max_latency_overhead_usec: 5_000,
        max_resample_ratio_milli: 2_000,
    }
}

#[test]
fn valid_strict_prebuf_request_passes() {
    let req = base_request();
    let result = validate_pulseaudio_sink_latency(&req);
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert_eq!(report.negotiated_rate_hz, 48_000);
        assert!(!report.used_fallback_rate);
        assert!(!report.requires_resample);
        assert_eq!(report.resample_ratio_milli, 1_000);
        assert_eq!(report.frame_bytes, 8);
        assert_eq!(report.bytes_per_sec, 384_000);
        assert_eq!(report.backfill_threshold_bytes, 8_192);
        assert_eq!(report.drift_usec, 1_000);
        assert!(report.safety_margin_usec > 0);
        assert!(report.effective_latency_usec >= report.tlength_usec);
    }
}

#[test]
fn frame_bytes_and_sample_formats_match_expected() {
    assert_eq!(frame_bytes(2, PulseAudioSampleFormat::U8), Ok(2));
    assert_eq!(frame_bytes(2, PulseAudioSampleFormat::S16Le), Ok(4));
    assert_eq!(frame_bytes(2, PulseAudioSampleFormat::S24Le), Ok(6));
    assert_eq!(frame_bytes(4, PulseAudioSampleFormat::S32Le), Ok(16));
    assert_eq!(frame_bytes(8, PulseAudioSampleFormat::F32Le), Ok(32));
    assert_eq!(PulseAudioSampleFormat::F32Le.label(), "f32le");
    assert_eq!(
        frame_bytes(0, PulseAudioSampleFormat::F32Le),
        Err(PulseAudioLatencyError::InvalidChannelCount(0))
    );
    assert_eq!(
        frame_bytes(33, PulseAudioSampleFormat::S16Le),
        Err(PulseAudioLatencyError::InvalidChannelCount(33))
    );
}

#[test]
fn unit_conversions_round_trip_with_alignment() {
    let bytes = usec_to_bytes_aligned(10_000, 48_000, 8);
    assert_eq!(bytes, Ok(3_840));
    let usec = bytes_to_usec(3_840, 48_000, 8);
    assert_eq!(usec, Ok(10_000));
    assert_eq!(
        bytes_to_usec(100, 4_000, 8),
        Err(PulseAudioLatencyError::InvalidSampleRate {
            field: "sample_rate_hz",
            rate_hz: 4_000,
        })
    );
    assert_eq!(
        usec_to_bytes_aligned(1_000, 48_000, 0),
        Err(PulseAudioLatencyError::ZeroBufferField("frame_bytes"))
    );
}

#[test]
fn sample_rate_negotiation_uses_alt_and_default_fallback() {
    let rates = base_supported_rates();
    let direct = negotiate_sample_rate(96_000, 48_000, Some(44_100), &rates, 2_000);
    assert_eq!(direct, Ok((96_000, false, false, 1_000)));

    let via_alt = negotiate_sample_rate(88_200, 48_000, Some(44_100), &rates, 2_000);
    assert_eq!(via_alt, Ok((44_100, true, true, 2_000)));

    let via_default = negotiate_sample_rate(32_000, 48_000, None, &rates, 2_000);
    assert_eq!(via_default, Ok((48_000, true, true, 1_500)));

    let ratio_exceeded = negotiate_sample_rate(192_000, 48_000, None, &rates, 2_000);
    assert_eq!(
        ratio_exceeded,
        Err(PulseAudioLatencyError::ResampleRatioExceeded {
            actual_milli: 4_000,
            limit_milli: 2_000,
        })
    );

    let empty = BTreeSet::new();
    assert_eq!(
        negotiate_sample_rate(48_000, 48_000, None, &empty, 2_000),
        Err(PulseAudioLatencyError::EmptySupportedRates)
    );
}

#[test]
fn buffer_order_and_alignment_errors_reported_in_chinese() {
    let mut unaligned = base_request();
    unaligned.attr.prebuf_bytes = 8_190;
    let err = validate_pulseaudio_sink_latency(&unaligned);
    assert_eq!(
        err,
        Err(PulseAudioLatencyError::UnalignedBufferField {
            field: "prebuf_bytes",
            bytes: 8_190,
            frame_bytes: 8,
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("未按帧大小对齐"));
    }

    let mut bad_order = base_request();
    bad_order.attr.tlength_bytes = 40_960;
    let err = validate_pulseaudio_sink_latency(&bad_order);
    assert_eq!(
        err,
        Err(PulseAudioLatencyError::InvalidBufferOrder {
            detail: "tlength_bytes 不得大于 maxlength_bytes",
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("缓冲属性大小关系非法"));
    }
}

#[test]
fn backfill_policies_and_latency_drift_are_enforced() {
    assert_eq!(
        recommended_backfill_bytes(BackfillPolicy::LowLatencyBurst, 8_192, 1_024, 8),
        Ok(2_048)
    );
    assert_eq!(
        recommended_backfill_bytes(BackfillPolicy::UnderrunGuard, 8_192, 1_024, 8),
        Ok(4_096)
    );

    let mut low_prebuf = base_request();
    low_prebuf.backfill_policy = BackfillPolicy::UnderrunGuard;
    low_prebuf.attr.prebuf_bytes = 2_048;
    low_prebuf.attr.minreq_bytes = 1_024;
    assert_eq!(
        validate_pulseaudio_sink_latency(&low_prebuf),
        Err(PulseAudioLatencyError::BackfillThresholdViolation {
            prebuf_bytes: 2_048,
            required_bytes: 4_096,
        })
    );

    let mut drift = base_request();
    drift.attr.reported_sink_latency_usec = 30_000;
    assert_eq!(
        validate_pulseaudio_sink_latency(&drift),
        Err(PulseAudioLatencyError::LatencyOverheadExceeded {
            drift_usec: 10_000,
            limit_usec: 5_000,
        })
    );
}

#[test]
fn audit_summarizes_valid_and_invalid_candidates() {
    let mut candidates = BTreeMap::new();
    candidates.insert("ok_48k".to_string(), base_request());

    let mut ok_alt = base_request();
    ok_alt.requested_rate_hz = 88_200;
    ok_alt.backfill_policy = BackfillPolicy::LowLatencyBurst;
    ok_alt.attr.prebuf_bytes = 4_096;
    candidates.insert("ok_fallback_44k".to_string(), ok_alt);

    let mut bad = base_request();
    bad.attr.configured_latency_usec = 100;
    candidates.insert("bad_latency".to_string(), bad);

    let audit = audit_pulseaudio_candidates(&candidates);
    assert_eq!(audit.total_candidates, 3);
    assert_eq!(audit.valid_candidates, 2);
    assert_eq!(audit.invalid_candidates, 1);
    assert!(audit.errors_by_name.contains_key("bad_latency"));
    assert!(audit.accepted_rates_hz.contains(&48_000));
    assert!(audit.accepted_rates_hz.contains(&44_100));
}

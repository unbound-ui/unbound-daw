use super::*;
use std::collections::BTreeSet;

fn make_pow2_caps() -> AsioBufferCapabilities {
    let mut rates = BTreeSet::new();
    rates.insert(44_100);
    rates.insert(48_000);
    rates.insert(96_000);
    AsioBufferCapabilities {
        driver_name: String::from("Unbound ASIO Pro"),
        min_samples: 64,
        max_samples: 2048,
        preferred_samples: 256,
        granularity: AsioGranularityKind::PowerOfTwo,
        supported_sample_rates_hz: rates,
        output_ready_supported: true,
        input_latency_samples: 32,
        output_latency_samples: 48,
    }
}

fn make_linear_caps() -> AsioBufferCapabilities {
    let mut rates = BTreeSet::new();
    rates.insert(48_000);
    rates.insert(96_000);
    AsioBufferCapabilities {
        driver_name: String::from("Studio Linear ASIO"),
        min_samples: 128,
        max_samples: 512,
        preferred_samples: 256,
        granularity: AsioGranularityKind::LinearStep(64),
        supported_sample_rates_hz: rates,
        output_ready_supported: false,
        input_latency_samples: 16,
        output_latency_samples: 24,
    }
}

#[test]
fn validate_rejects_invalid_capabilities() {
    let mut caps = make_pow2_caps();
    caps.driver_name = String::from("   ");
    assert_eq!(
        validate_capabilities(&caps),
        Err(AsioBufferSpecError::EmptyDriverName)
    );

    let mut caps2 = make_linear_caps();
    caps2.preferred_samples = 200;
    assert_eq!(
        validate_capabilities(&caps2),
        Err(AsioBufferSpecError::PreferredNotAligned {
            preferred: 200,
            min_samples: 128,
            granularity: AsioGranularityKind::LinearStep(64),
        })
    );

    let mut caps3 = make_pow2_caps();
    caps3.granularity = AsioGranularityKind::Fixed;
    assert_eq!(
        validate_capabilities(&caps3),
        Err(AsioBufferSpecError::FixedBoundsNotEqual {
            min_samples: 64,
            max_samples: 2048,
            preferred: 256,
        })
    );
}

#[test]
fn enumerate_power_of_two_and_linear_sizes() {
    let pow2 = enumerate_legal_sizes(&make_pow2_caps(), 16);
    assert_eq!(pow2, Ok(vec![64, 128, 256, 512, 1024, 2048]));

    let linear = enumerate_legal_sizes(&make_linear_caps(), 16);
    assert_eq!(linear, Ok(vec![128, 192, 256, 320, 384, 448, 512]));
}

#[test]
fn negotiate_exact_and_misaligned() {
    let caps = make_pow2_caps();
    let ok_req = AsioBufferRequest {
        requested_samples: 256,
        sample_rate_hz: 48_000,
        mode: AsioNegotiationMode::Exact,
        max_round_trip_latency_ms: Some(10.0),
        panel_opened_by_user: false,
        allow_sample_rate_fallback: false,
        fallback_sample_rate_hz: None,
    };
    let res = negotiate_buffer_size(&caps, &ok_req);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.negotiated_samples, 256);
        assert_eq!(r.round_trip_latency_samples, 336);
        assert!(!r.adjusted_from_request);
    }

    let bad_req = AsioBufferRequest {
        requested_samples: 300,
        ..ok_req
    };
    assert_eq!(
        negotiate_buffer_size(&caps, &bad_req),
        Err(AsioBufferSpecError::RequestedNotAligned {
            requested: 300,
            granularity: AsioGranularityKind::PowerOfTwo,
        })
    );
}

#[test]
fn negotiate_nearest_round_down_and_round_up() {
    let caps = make_linear_caps();
    let base_req = AsioBufferRequest {
        requested_samples: 224,
        sample_rate_hz: 48_000,
        mode: AsioNegotiationMode::Nearest,
        max_round_trip_latency_ms: None,
        panel_opened_by_user: false,
        allow_sample_rate_fallback: false,
        fallback_sample_rate_hz: None,
    };
    let nearest = negotiate_buffer_size(&caps, &base_req);
    assert!(matches!(nearest, Ok(ref r) if r.negotiated_samples == 192 && r.adjusted_from_request));

    let up_req = AsioBufferRequest {
        mode: AsioNegotiationMode::RoundUp,
        ..base_req.clone()
    };
    let up = negotiate_buffer_size(&caps, &up_req);
    assert!(matches!(up, Ok(ref r) if r.negotiated_samples == 256));

    let down_req = AsioBufferRequest {
        mode: AsioNegotiationMode::RoundDown,
        ..base_req
    };
    let down = negotiate_buffer_size(&caps, &down_req);
    assert!(matches!(down, Ok(ref r) if r.negotiated_samples == 192));
}

#[test]
fn negotiate_sample_rate_fallback_and_latency_budget() {
    let caps = make_pow2_caps();
    let req = AsioBufferRequest {
        requested_samples: 1024,
        sample_rate_hz: 88_200,
        mode: AsioNegotiationMode::Exact,
        max_round_trip_latency_ms: Some(10.0),
        panel_opened_by_user: true,
        allow_sample_rate_fallback: true,
        fallback_sample_rate_hz: Some(96_000),
    };
    assert!(matches!(
        negotiate_buffer_size(&caps, &req),
        Err(AsioBufferSpecError::LatencyBudgetExceeded { .. })
    ));

    let relaxed = AsioBufferRequest {
        max_round_trip_latency_ms: Some(20.0),
        ..req
    };
    let res = negotiate_buffer_size(&caps, &relaxed);
    assert!(matches!(
        res,
        Ok(ref r) if r.used_rate_fallback && r.negotiated_sample_rate_hz == 96_000 && r.warnings.len() == 2
    ));
}

#[test]
fn plan_panel_change_and_audit_report() {
    let caps = make_pow2_caps();
    let event = AsioPanelChangeEvent {
        event_id: 7,
        previous_samples: 256,
        new_samples: 128,
        previous_sample_rate_hz: 48_000,
        new_sample_rate_hz: 96_000,
        reset_requested: false,
    };
    let plan = plan_panel_change(&caps, &event);
    assert!(matches!(
        plan,
        Ok(ref p)
            if p.requires_stream_restart
                && p.requires_buffer_reallocation
                && p.delta_samples == -128
                && p.warnings.len() == 2
    ));

    let req = AsioBufferRequest {
        requested_samples: 0,
        sample_rate_hz: 48_000,
        mode: AsioNegotiationMode::UsePreferred,
        max_round_trip_latency_ms: None,
        panel_opened_by_user: false,
        allow_sample_rate_fallback: false,
        fallback_sample_rate_hz: None,
    };
    let report = audit_driver_buffer_spec(&caps, &req, 16);
    assert!(matches!(
        report,
        Ok(ref r)
            if r.legal_candidate_count == 6
                && r.latency_table_ms.contains_key(&256)
                && r.negotiated_result.negotiated_samples == 256
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let err = AsioBufferSpecError::EmptyDriverName;
    let msg = format!("{err}");
    assert!(msg.contains("驱动名称"));
    assert!(!msg.is_empty());
}

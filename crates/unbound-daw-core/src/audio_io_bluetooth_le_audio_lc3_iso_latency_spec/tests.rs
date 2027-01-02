use super::*;

fn sample_cis_endpoint(
    id: &str,
    group_id: u8,
    frame_duration: Lc3FrameDuration,
    pd_us: u32,
) -> IsoEndpointSpec {
    IsoEndpointSpec {
        endpoint_id: id.to_owned(),
        group_id,
        codec: Lc3CodecConfig {
            sample_rate_hz: 48_000,
            frame_duration,
            octets_per_codec_frame: 100,
            codec_frames_per_sdu: 1,
            channel_count: 2,
        },
        link: IsoLinkConfig {
            transport_mode: IsoTransportMode::CisUnicast,
            framing_mode: IsoFramingMode::Unframed,
            phy_mode: PhyMode::Le2M,
            iso_interval_us: 10_000,
            burst_number: 1,
            flush_timeout: 2,
            retransmission_number: 2,
            max_transport_latency_us: 12_000,
            presentation_delay_us: pd_us,
            controller_processing_us: 800,
            host_ipc_us: 500,
        },
        clock_drift_ppm: 20.0,
    }
}

fn sample_bis_endpoint(id: &str, group_id: u8, pd_us: u32) -> IsoEndpointSpec {
    IsoEndpointSpec {
        endpoint_id: id.to_owned(),
        group_id,
        codec: Lc3CodecConfig {
            sample_rate_hz: 48_000,
            frame_duration: Lc3FrameDuration::Ms10,
            octets_per_codec_frame: 120,
            codec_frames_per_sdu: 1,
            channel_count: 2,
        },
        link: IsoLinkConfig {
            transport_mode: IsoTransportMode::BisBroadcast,
            framing_mode: IsoFramingMode::Framed,
            phy_mode: PhyMode::Le2M,
            iso_interval_us: 10_000,
            burst_number: 1,
            flush_timeout: 3,
            retransmission_number: 0,
            max_transport_latency_us: 25_000,
            presentation_delay_us: pd_us,
            controller_processing_us: 1_000,
            host_ipc_us: 600,
        },
        clock_drift_ppm: 35.0,
    }
}

#[test]
fn lc3_frame_samples_at_48khz() {
    assert_eq!(Lc3FrameDuration::Ms7_5.samples_per_frame(48_000), Ok(360));
    assert_eq!(Lc3FrameDuration::Ms10.samples_per_frame(48_000), Ok(480));
}

#[test]
fn lc3_rejects_non_integer_frame_samples_at_44k1() {
    let err = Lc3FrameDuration::Ms7_5.samples_per_frame(44_100);
    assert_eq!(
        err,
        Err(LeAudioIsoError::InvalidFrameSampleCount {
            sample_rate_hz: 44_100,
            frame_duration_us: 7_500,
        })
    );
    assert_eq!(Lc3FrameDuration::Ms10.samples_per_frame(44_100), Ok(441));
}

#[test]
fn lc3_bitrate_calculation() {
    let cfg = Lc3CodecConfig {
        sample_rate_hz: 48_000,
        frame_duration: Lc3FrameDuration::Ms10,
        octets_per_codec_frame: 100,
        codec_frames_per_sdu: 1,
        channel_count: 2,
    };
    assert_eq!(cfg.bitrate_bps(), Ok(160_000));
}

#[test]
fn cis_group_sync_and_compensation_plan() {
    let planner_res = LeAudioIsoLatencyPlanner::new(48_000, 128, 20_000);
    assert!(planner_res.is_ok());
    let mut planner = match planner_res {
        Ok(p) => p,
        Err(_) => return,
    };

    assert_eq!(
        planner.register_endpoint(sample_cis_endpoint(
            "ear-left",
            1,
            Lc3FrameDuration::Ms7_5,
            20_000
        )),
        Ok(())
    );
    assert_eq!(
        planner.register_endpoint(sample_cis_endpoint(
            "ear-right",
            1,
            Lc3FrameDuration::Ms10,
            22_000
        )),
        Ok(())
    );
    assert_eq!(planner.endpoint_count(), 2);

    let report_res = planner.build_group_sync_report(1);
    assert!(report_res.is_ok());
    let report = match report_res {
        Ok(r) => r,
        Err(_) => return,
    };

    assert_eq!(report.group_id, 1);
    assert_eq!(report.transport_mode, IsoTransportMode::CisUnicast);
    assert_eq!(report.participating_endpoints.len(), 2);
    assert!(report.max_endpoint_latency_us >= report.min_endpoint_latency_us);
    assert_eq!(
        report.inter_endpoint_skew_us,
        report.max_endpoint_latency_us - report.min_endpoint_latency_us
    );

    let left_plan = report.compensation_plans.get("ear-left");
    let right_plan = report.compensation_plans.get("ear-right");
    assert!(left_plan.is_some());
    assert!(right_plan.is_some());
    if let (Some(lp), Some(rp)) = (left_plan, right_plan) {
        assert_eq!(rp.compensation_delay_us, 0);
        assert!(lp.compensation_delay_us > 0);
        assert_eq!(lp.aligned_to_reference_us, report.reference_latency_us);
        assert_eq!(rp.aligned_to_reference_us, report.reference_latency_us);
    }
}

#[test]
fn bis_broadcast_validation_and_zero_round_trip() {
    let mut planner = match LeAudioIsoLatencyPlanner::new(48_000, 256, 30_000) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut bad_bis = sample_bis_endpoint("spk-bad", 2, 32_000);
    bad_bis.link.retransmission_number = 1;
    let err = planner.register_endpoint(bad_bis);
    assert_eq!(
        err,
        Err(LeAudioIsoError::BroadcastRetransmissionUnsupported(1))
    );

    assert_eq!(
        planner.register_endpoint(sample_bis_endpoint("spk-1", 2, 32_000)),
        Ok(())
    );
    let budget = match planner.compute_endpoint_budget("spk-1") {
        Ok(b) => b,
        Err(_) => return,
    };
    assert_eq!(budget.round_trip_us, 0);
    assert_eq!(budget.risk_level, SyncRiskLevel::Elevated);
}

#[test]
fn drift_estimation_and_resync_interval() {
    let mut planner = match LeAudioIsoLatencyPlanner::new(48_000, 128, 25_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(
        planner.register_endpoint(sample_cis_endpoint(
            "headset",
            3,
            Lc3FrameDuration::Ms10,
            20_000
        )),
        Ok(())
    );
    let samples = match planner.estimate_drift_samples_over_sec("headset", 100) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((samples - 96.0).abs() < 1e-6);

    let interval = planner.recommended_resync_interval_sec("headset", 500);
    assert_eq!(interval, Ok(25));
}

#[test]
fn skew_limit_and_error_messages_are_chinese() {
    let mut planner = match LeAudioIsoLatencyPlanner::new(48_000, 128, 1_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(
        planner.register_endpoint(sample_cis_endpoint("a", 4, Lc3FrameDuration::Ms10, 20_000)),
        Ok(())
    );
    assert_eq!(
        planner.register_endpoint(sample_cis_endpoint("b", 4, Lc3FrameDuration::Ms10, 30_000)),
        Ok(())
    );
    let err = planner.build_group_sync_report(4);
    assert!(matches!(
        err,
        Err(LeAudioIsoError::ExcessiveInterEndpointSkew { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("超过上限"));
    }
}

#[test]
fn duplicate_and_missing_endpoint_errors() {
    let mut planner = match LeAudioIsoLatencyPlanner::new(48_000, 128, 15_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    let spec = sample_cis_endpoint("dup", 5, Lc3FrameDuration::Ms10, 20_000);
    assert_eq!(planner.register_endpoint(spec.clone()), Ok(()));
    assert_eq!(
        planner.register_endpoint(spec),
        Err(LeAudioIsoError::DuplicateEndpointId("dup".to_owned()))
    );
    assert_eq!(
        planner.remove_endpoint("nonexistent"),
        Err(LeAudioIsoError::EndpointNotFound("nonexistent".to_owned()))
    );
    assert!(planner.remove_endpoint("dup").is_ok());
    assert_eq!(planner.endpoint_count(), 0);
}

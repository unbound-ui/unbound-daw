use super::{
    AvbMilanError, AvbMilanSrpDomain, LinkBandwidthBudget, ListenerDeclaration,
    MilanAafStreamFormat, MilanPcmFormat, MilanSampleRate, PathHealthState, PresentationTimePlan,
    PresentationWindowStatus, RedundancyPacketOutcome, RedundancyPath, SrClass, SrpFailureCode,
    StreamId, TalkerDeclaration, verify_multi_stream_presentation_alignment,
};

fn sample_stream_id(unique_id: u16) -> StreamId {
    StreamId::new([0x00, 0x1B, 0xC5, 0x0A, 0x10, 0x20], unique_id)
}

#[test]
fn class_a_and_class_b_frame_size_and_gigabit_budget_math() {
    let class_a_48k_8ch = MilanAafStreamFormat::new(
        SrClass::ClassA,
        MilanSampleRate::Rate48k,
        MilanPcmFormat::Pcm24In32,
        8,
        1,
    );
    assert!(class_a_48k_8ch.is_ok());
    let fmt_a = match class_a_48k_8ch {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    let budget_a = match fmt_a.compute_frame_budget() {
        Ok(b) => b,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    assert_eq!(budget_a.samples_per_frame, 6);
    assert_eq!(budget_a.avtp_header_bytes, 24);
    assert_eq!(budget_a.audio_payload_bytes, 192);
    assert_eq!(budget_a.max_frame_size_bytes, 216);
    assert_eq!(budget_a.l2_frame_bytes, 238);
    assert_eq!(budget_a.wire_frame_bytes, 258);
    assert_eq!(budget_a.idle_slope_bps, 258 * 8 * 8_000);

    let class_b_96k_4ch = MilanAafStreamFormat::new(
        SrClass::ClassB,
        MilanSampleRate::Rate96k,
        MilanPcmFormat::Float32,
        4,
        1,
    );
    let fmt_b = match class_b_96k_4ch {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    let budget_b = match fmt_b.compute_frame_budget() {
        Ok(b) => b,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    assert_eq!(budget_b.samples_per_frame, 24);
    assert_eq!(budget_b.audio_payload_bytes, 384);
    assert_eq!(budget_b.max_frame_size_bytes, 408);
    assert_eq!(budget_b.wire_frame_bytes, 450);
    assert_eq!(budget_b.idle_slope_bps, 450 * 8 * 4_000);

    assert_eq!(SrClass::ClassA.observation_interval_ns(), 125_000);
    assert_eq!(SrClass::ClassB.observation_interval_ns(), 250_000);
    assert_eq!(SrClass::ClassA.max_transit_time_ns(), 2_000_000);
    assert_eq!(SrClass::ClassB.max_transit_time_ns(), 50_000_000);
    assert_eq!(SrClass::ClassA.default_pcp_priority(), 3);
    assert_eq!(SrClass::ClassB.default_pcp_priority(), 2);

    let link = LinkBandwidthBudget::gigabit_default();
    assert_eq!(link.total_sr_limit_bps(), 750_000_000);
    assert_eq!(link.class_limit_bps(SrClass::ClassA), 500_000_000);
    assert_eq!(link.class_limit_bps(SrClass::ClassB), 250_000_000);
}

#[test]
fn bandwidth_overcommit_rejects_and_records_asking_failed() {
    let budget = match LinkBandwidthBudget::new(100_000_000, 75, 40, 35) {
        Ok(b) => b,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    let mut domain = AvbMilanSrpDomain::new(budget);
    let fmt = match MilanAafStreamFormat::new(
        SrClass::ClassA,
        MilanSampleRate::Rate192k,
        MilanPcmFormat::Pcm24In32,
        4,
        1,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    let s1 = sample_stream_id(1);
    let s2 = sample_stream_id(2);
    assert!(domain.advertise_talker_stream(s1, 2, false, fmt).is_ok());
    assert!(domain.advertise_talker_stream(s2, 2, false, fmt).is_ok());

    let res1 = domain.register_listener(s1, "stagebox-a", true);
    assert_eq!(res1, Ok(ListenerDeclaration::ListenerReady));
    let reserved_after_first = domain.bandwidth_budget.class_a_reserved_bps;
    assert!(reserved_after_first > 0);

    let res2 = domain.register_listener(s2, "stagebox-b", true);
    match res2 {
        Err(AvbMilanError::BandwidthExceeded {
            stream_id,
            sr_class,
            required_bps,
            available_bps,
        }) => {
            assert_eq!(stream_id, s2);
            assert_eq!(sr_class, SrClass::ClassA);
            assert!(required_bps > available_bps);
        }
        other => assert_eq!(format!("{:?}", other), "BandwidthExceeded"),
    }
    assert_eq!(
        domain.bandwidth_budget.class_a_reserved_bps,
        reserved_after_first
    );
    let rec2 = domain.streams.get(&s2);
    assert!(rec2.is_some());
    if let Some(rec) = rec2 {
        assert_eq!(
            rec.aggregate_listener_state(),
            ListenerDeclaration::ListenerAskingFailed(
                SrpFailureCode::InsufficientBandwidthForTrafficClass
            )
        );
        assert!(!rec.is_streaming_active());
    }
}

#[test]
fn srp_talker_listener_lifecycle_and_bandwidth_release() {
    let mut domain = AvbMilanSrpDomain::new(LinkBandwidthBudget::gigabit_default());
    let fmt = match MilanAafStreamFormat::new(
        SrClass::ClassA,
        MilanSampleRate::Rate48k,
        MilanPcmFormat::Pcm24In32,
        16,
        1,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    let sid = sample_stream_id(0x0010);
    assert_eq!(sid.to_u64(), 0x001B_C50A_1020_0010);
    assert_eq!(format!("{}", sid), "00-1B-C5-0A-10-20:0010");

    let fb = match domain.advertise_talker_stream(sid, 10, true, fmt) {
        Ok(b) => b,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    assert_eq!(
        domain.register_listener(sid, "console-main", true),
        Ok(ListenerDeclaration::ListenerReady)
    );
    assert_eq!(
        domain.register_listener(sid, "legacy-port", false),
        Ok(ListenerDeclaration::ListenerReadyFailed)
    );
    assert_eq!(
        domain.bandwidth_budget.class_a_reserved_bps,
        fb.idle_slope_bps
    );

    assert_eq!(
        domain.withdraw_listener(sid, "console-main"),
        Ok(ListenerDeclaration::ListenerAskingFailed(
            SrpFailureCode::EgressPortNotAvbCapable
        ))
    );
    assert_eq!(domain.bandwidth_budget.class_a_reserved_bps, 0);

    assert_eq!(
        domain.register_listener(sid, "console-backup", true),
        Ok(ListenerDeclaration::ListenerReadyFailed)
    );
    assert_eq!(
        domain.bandwidth_budget.class_a_reserved_bps,
        fb.idle_slope_bps
    );

    assert!(
        domain
            .mark_talker_failed(sid, SrpFailureCode::ReportedLatencyHasChanged, 0xABCD_0001)
            .is_ok()
    );
    assert_eq!(domain.bandwidth_budget.class_a_reserved_bps, 0);
    if let Some(rec) = domain.streams.get(&sid) {
        assert_eq!(
            rec.talker,
            TalkerDeclaration::TalkerFailed {
                failure_code: SrpFailureCode::ReportedLatencyHasChanged,
                bridge_id: 0xABCD_0001,
            }
        );
    }
    assert_eq!(
        domain.register_listener(sid, "late-joiner", true),
        Err(AvbMilanError::TalkerNotAdvertising(sid))
    );

    let sid2 = sample_stream_id(0x0011);
    assert!(domain.advertise_talker_stream(sid2, 10, false, fmt).is_ok());
    assert!(domain.register_listener(sid2, "recorder", true).is_ok());
    assert!(domain.withdraw_talker(sid2).is_ok());
    assert_eq!(domain.bandwidth_budget.class_a_reserved_bps, 0);
}

#[test]
fn presentation_time_alignment_and_arrival_windows() {
    let plan_a = match PresentationTimePlan::compute(
        SrClass::ClassA,
        MilanSampleRate::Rate48k,
        1_000_000_123,
        150_000,
        250_000,
    ) {
        Ok(p) => p,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    let period_48k = MilanSampleRate::Rate48k.sample_period_ns();
    assert_eq!(plan_a.aligned_presentation_time_ns % period_48k, 0);
    assert_eq!(
        plan_a.avtp_timestamp_u32,
        (plan_a.aligned_presentation_time_ns & 0xFFFF_FFFF) as u32
    );
    assert!(plan_a.end_to_end_latency_ns >= 2_400_000);

    let on_time = plan_a.evaluate_arrival(plan_a.aligned_presentation_time_ns - 500_000);
    assert_eq!(
        on_time,
        PresentationWindowStatus::OnTime {
            headroom_ns: 500_000
        }
    );

    let early = plan_a.evaluate_arrival(plan_a.aligned_presentation_time_ns - 3_000_000);
    assert!(matches!(early, PresentationWindowStatus::Early { .. }));

    let late = plan_a.evaluate_arrival(plan_a.aligned_presentation_time_ns + 10_000);
    assert_eq!(late, PresentationWindowStatus::Late { overrun_ns: 10_000 });

    let plan_b = match PresentationTimePlan::compute(
        SrClass::ClassA,
        MilanSampleRate::Rate48k,
        1_000_000_123,
        155_000,
        250_000,
    ) {
        Ok(p) => p,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    let aligned_delta = verify_multi_stream_presentation_alignment(&[plan_a, plan_b], period_48k);
    assert!(aligned_delta.is_ok());

    let misaligned = verify_multi_stream_presentation_alignment(&[plan_a, plan_b], 0);
    if let Ok(d) = aligned_delta {
        if d > 0 {
            assert!(matches!(
                misaligned,
                Err(AvbMilanError::PresentationAlignmentOutOfTolerance { .. })
            ));
        }
    }
    assert_eq!(
        verify_multi_stream_presentation_alignment(&[], 1_000),
        Err(AvbMilanError::EmptyAlignmentGroup)
    );
}

#[test]
fn seamless_redundancy_failover_dedup_and_switchback() {
    let mut domain = AvbMilanSrpDomain::new(LinkBandwidthBudget::gigabit_default());
    let fmt = match MilanAafStreamFormat::new(
        SrClass::ClassA,
        MilanSampleRate::Rate96k,
        MilanPcmFormat::Pcm24In32,
        8,
        1,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    let primary_id = sample_stream_id(101);
    let secondary_id = sample_stream_id(102);
    assert!(
        domain
            .advertise_talker_stream(primary_id, 100, false, fmt)
            .is_ok()
    );
    assert!(
        domain
            .advertise_talker_stream(secondary_id, 200, false, fmt)
            .is_ok()
    );
    assert!(
        domain
            .create_redundancy_pair("foh-main-lr", primary_id, secondary_id, 2, 3)
            .is_ok()
    );

    let pair = match domain.redundancy_pair_mut("foh-main-lr") {
        Ok(p) => p,
        Err(e) => {
            assert_eq!(format!("{}", e), "");
            return;
        }
    };
    let on_time = PresentationWindowStatus::OnTime {
        headroom_ns: 400_000,
    };

    assert_eq!(
        pair.ingest_packet(RedundancyPath::Primary, 1, on_time),
        RedundancyPacketOutcome::AcceptedActivePath(RedundancyPath::Primary)
    );
    assert_eq!(
        pair.ingest_packet(RedundancyPath::Secondary, 1, on_time),
        RedundancyPacketOutcome::DuplicateDropped(RedundancyPath::Secondary)
    );

    assert_eq!(
        pair.ingest_packet(RedundancyPath::Secondary, 2, on_time),
        RedundancyPacketOutcome::SeamlessFailoverHit {
            recovered_by: RedundancyPath::Secondary,
            active_switched: false,
        }
    );
    assert_eq!(pair.primary_telemetry.health, PathHealthState::Degraded);
    assert_eq!(pair.active_path, RedundancyPath::Primary);

    assert_eq!(
        pair.ingest_packet(RedundancyPath::Secondary, 3, on_time),
        RedundancyPacketOutcome::SeamlessFailoverHit {
            recovered_by: RedundancyPath::Secondary,
            active_switched: true,
        }
    );
    assert_eq!(pair.primary_telemetry.health, PathHealthState::Failed);
    assert_eq!(pair.active_path, RedundancyPath::Secondary);
    assert_eq!(pair.active_path_switch_count, 1);

    assert_eq!(
        pair.ingest_packet(
            RedundancyPath::Primary,
            4,
            PresentationWindowStatus::Late { overrun_ns: 500 }
        ),
        RedundancyPacketOutcome::RejectedLatePacket(RedundancyPath::Primary)
    );
    assert_eq!(pair.primary_telemetry.late_packets, 1);

    for seq in 5..=7 {
        assert_eq!(
            pair.ingest_packet(RedundancyPath::Secondary, seq, on_time),
            RedundancyPacketOutcome::AcceptedActivePath(RedundancyPath::Secondary)
        );
        assert_eq!(
            pair.ingest_packet(RedundancyPath::Primary, seq, on_time),
            RedundancyPacketOutcome::DuplicateDropped(RedundancyPath::Primary)
        );
    }
    assert_eq!(pair.active_path, RedundancyPath::Primary);
    assert_eq!(pair.active_path_switch_count, 2);

    assert_eq!(
        pair.report_dual_path_loss(8),
        RedundancyPacketOutcome::DualPathUnderrun { lost_sequence: 8 }
    );
    assert_eq!(pair.dual_path_underrun_count, 1);
}

#[test]
fn invalid_parameters_return_simplified_chinese_errors() {
    let cases: Vec<AvbMilanError> = vec![
        match LinkBandwidthBudget::new(0, 75, 50, 25) {
            Err(e) => e,
            Ok(_) => AvbMilanError::EmptyEndpointName,
        },
        match LinkBandwidthBudget::new(1_000_000_000, 80, 50, 25) {
            Err(e) => e,
            Ok(_) => AvbMilanError::EmptyEndpointName,
        },
        match LinkBandwidthBudget::new(1_000_000_000, 75, 50, 30) {
            Err(e) => e,
            Ok(_) => AvbMilanError::EmptyEndpointName,
        },
        match MilanAafStreamFormat::new(
            SrClass::ClassA,
            MilanSampleRate::Rate48k,
            MilanPcmFormat::Pcm24In32,
            0,
            1,
        ) {
            Err(e) => e,
            Ok(_) => AvbMilanError::EmptyEndpointName,
        },
        match MilanAafStreamFormat::new(
            SrClass::ClassA,
            MilanSampleRate::Rate48k,
            MilanPcmFormat::Pcm24In32,
            8,
            0,
        ) {
            Err(e) => e,
            Ok(_) => AvbMilanError::EmptyEndpointName,
        },
        match MilanAafStreamFormat::new(
            SrClass::ClassB,
            MilanSampleRate::Rate192k,
            MilanPcmFormat::Pcm24In32,
            16,
            1,
        ) {
            Err(e) => e,
            Ok(_) => AvbMilanError::EmptyEndpointName,
        },
        match PresentationTimePlan::compute(
            SrClass::ClassA,
            MilanSampleRate::Rate48k,
            1000,
            3_000_000,
            0,
        ) {
            Err(e) => e,
            Ok(_) => AvbMilanError::EmptyEndpointName,
        },
    ];

    for err in cases {
        let msg = format!("{}", err);
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }

    let mut domain = AvbMilanSrpDomain::new(LinkBandwidthBudget::gigabit_default());
    let fmt = match MilanAafStreamFormat::new(
        SrClass::ClassA,
        MilanSampleRate::Rate48k,
        MilanPcmFormat::Pcm24In32,
        8,
        1,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    let s1 = sample_stream_id(1);
    let s2 = sample_stream_id(2);
    assert!(matches!(
        domain.advertise_talker_stream(s1, 0, false, fmt),
        Err(AvbMilanError::InvalidVlanId(0))
    ));
    assert!(domain.advertise_talker_stream(s1, 10, false, fmt).is_ok());
    assert!(matches!(
        domain.advertise_talker_stream(s1, 10, false, fmt),
        Err(AvbMilanError::DuplicateStreamId(_))
    ));
    assert!(domain.advertise_talker_stream(s2, 10, false, fmt).is_ok());
    assert!(matches!(
        domain.create_redundancy_pair("bad-same-vlan", s1, s2, 2, 2),
        Err(AvbMilanError::RedundancyPairMismatch(_))
    ));
    assert!(matches!(
        domain.register_listener(s1, "   ", true),
        Err(AvbMilanError::EmptyEndpointName)
    ));
    assert!(matches!(
        domain.redundancy_pair_mut("missing"),
        Err(AvbMilanError::RedundancyPairNotFound(_))
    ));
}

#[test]
fn diagnostic_report_aggregates_bandwidth_srp_and_redundancy() {
    let budget = match LinkBandwidthBudget::new(100_000_000, 75, 50, 25) {
        Ok(b) => b,
        Err(_) => return,
    };
    let mut domain = AvbMilanSrpDomain::new(budget);
    let fmt_a = match MilanAafStreamFormat::new(
        SrClass::ClassA,
        MilanSampleRate::Rate96k,
        MilanPcmFormat::Pcm24In32,
        8,
        1,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    let fmt_b = match MilanAafStreamFormat::new(
        SrClass::ClassB,
        MilanSampleRate::Rate48k,
        MilanPcmFormat::Float32,
        8,
        1,
    ) {
        Ok(v) => v,
        Err(_) => return,
    };

    let s1 = sample_stream_id(1);
    let s2 = sample_stream_id(2);
    let s3 = sample_stream_id(3);
    assert!(domain.advertise_talker_stream(s1, 10, false, fmt_a).is_ok());
    assert!(domain.advertise_talker_stream(s2, 20, false, fmt_a).is_ok());
    assert!(domain.advertise_talker_stream(s3, 30, false, fmt_b).is_ok());

    assert!(domain.register_listener(s1, "amp-1", true).is_ok());
    let _ = domain.register_listener(s2, "amp-2", true);
    assert!(domain.register_listener(s3, "monitor-b", true).is_ok());
    assert!(
        domain
            .create_redundancy_pair("main-bus", s1, s2, 1, 2)
            .is_ok()
    );
    if let Ok(pair) = domain.redundancy_pair_mut("main-bus") {
        let on_time = PresentationWindowStatus::OnTime {
            headroom_ns: 200_000,
        };
        let _ = pair.ingest_packet(RedundancyPath::Secondary, 10, on_time);
    }

    let report = domain.build_diagnostic_report();
    assert_eq!(report.total_streams, 3);
    assert_eq!(report.active_streams, 2);
    assert_eq!(report.redundancy_pair_count, 1);
    assert_eq!(report.total_seamless_failover_packets, 1);
    assert_eq!(report.total_active_path_switches, 1);
    assert!(report.class_a_reserved_bps > 0);
    assert!(report.class_b_reserved_bps > 0);
    assert!(!report.warnings.is_empty());

    let summary = report.render_summary();
    assert!(summary.contains("AVB/Milan 链路诊断"));
    assert!(summary.contains("主备双网冗余"));
    assert!(summary.contains("告警："));
}

#[test]
fn srp_failure_code_descriptions_are_all_populated_in_chinese() {
    let all_codes = [
        SrpFailureCode::InsufficientBandwidth,
        SrpFailureCode::InsufficientBridgeResources,
        SrpFailureCode::InsufficientBandwidthForTrafficClass,
        SrpFailureCode::StreamIdInUse,
        SrpFailureCode::StreamDestinationAddressInUse,
        SrpFailureCode::StreamPreemptedByHigherRank,
        SrpFailureCode::ReportedLatencyHasChanged,
        SrpFailureCode::EgressPortNotAvbCapable,
    ];
    for code in all_codes {
        let desc = code.description();
        assert!(!desc.is_empty());
        assert!(desc.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

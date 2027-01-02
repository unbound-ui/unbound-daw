use super::*;

fn sample_low_latency_session() -> Lc3SessionSpec {
    let codec = Lc3CodecProfile {
        sample_rate: Lc3SampleRate::Hz48000,
        frame_duration: Lc3FrameDuration::Us7500,
        octets_per_frame: 90,
        frame_blocks_per_sdu: 1,
        channel_layout: Lc3ChannelLayout::StereoSplitCis,
    };
    let iso = IsoTimingConfig {
        framing: IsoFramingMode::Unframed,
        phy: BlePhyMode::Le2M,
        direction: IsoDirection::HostToSink,
        iso_interval_us: 7_500,
        max_sdu_bytes: 90,
        burst_number: 1,
        flush_timeout: 1,
        retransmission_number: 1,
        subevent_count: 2,
        max_transport_latency_us: 12_000,
        encrypted: true,
    };
    let host = HostPipelineBudget {
        input_capture_us: 1_000,
        dsp_graph_us: 800,
        output_buffer_frames: 64,
        encode_cpu_us: 300,
        decode_cpu_us: 250,
        sink_dac_output_us: 500,
        presentation_delay_us: 4_000,
    };
    Lc3SessionSpec {
        session_name: "daw_monitor_48k".to_string(),
        codec,
        iso,
        host,
        target_tier: MonitoringTargetTier::InteractiveTracking,
        plc: PlcStrategy::PitchExtrapolate,
    }
}

#[test]
fn lc3_codec_rates_and_frame_math() {
    assert_eq!(Lc3SampleRate::from_hz(48_000), Ok(Lc3SampleRate::Hz48000));
    assert!(Lc3SampleRate::from_hz(96_000).is_err());

    let rate48 = Lc3SampleRate::Hz48000;
    assert_eq!(Lc3FrameDuration::Us10000.samples_per_frame(rate48), 480);
    assert_eq!(Lc3FrameDuration::Us7500.samples_per_frame(rate48), 360);
    assert_eq!(
        Lc3FrameDuration::Us10000.algorithmic_delay_us(rate48),
        2_500
    );
    assert_eq!(Lc3FrameDuration::Us7500.algorithmic_delay_us(rate48), 4_000);

    let rate441 = Lc3SampleRate::Hz44100;
    assert!(rate441.is_scaled_44k1());
    assert_eq!(Lc3FrameDuration::Us10000.samples_per_frame(rate441), 480);
    assert!(Lc3FrameDuration::Us10000.actual_duration_us(rate441) > 10_800);

    let session = sample_low_latency_session();
    assert_eq!(session.codec.sdu_payload_bytes(), 90);
    assert_eq!(session.codec.bitrate_bps_per_channel(), 96_000);
    assert_eq!(session.codec.total_bitrate_bps(), 192_000);
    assert!(session.codec.compression_ratio_vs_pcm24() > 11.0);
}

#[test]
fn bap_presets_catalog_and_validation() {
    let presets = builtin_bap_presets();
    assert!(presets.len() >= 8);
    let p = lookup_bap_preset("48_3_1");
    assert!(p.is_ok());
    if let Ok(preset) = p {
        assert_eq!(preset.profile.octets_per_frame, 90);
        assert_eq!(preset.iso_interval_us, 7_500);
    }
    let missing = lookup_bap_preset("unknown_preset");
    assert!(missing.is_err());
    if let Err(err) = missing {
        assert!(err.to_string().contains("未找到"));
    }
}

#[test]
fn iso_timing_validation_and_error_messages() {
    let session = sample_low_latency_session();
    assert!(session.iso.validate(&session.codec).is_ok());
    assert!(session.iso.radio_utilization_bps() > 0);
    assert!(session.iso.radio_utilization_bps() < 10_000);

    let mut bad_align = session.iso.clone();
    bad_align.iso_interval_us = 10_000;
    assert!(bad_align.validate(&session.codec).is_err());

    let mut bad_step = session.iso.clone();
    bad_step.iso_interval_us = 7_000;
    let err_step = bad_step.validate(&session.codec);
    assert!(err_step.is_err());
    if let Err(err) = err_step {
        assert!(err.to_string().contains("1250"));
    }

    let mut small_sdu = session.iso.clone();
    small_sdu.max_sdu_bytes = 40;
    assert!(small_sdu.validate(&session.codec).is_err());

    let mut low_mtl = session.iso.clone();
    low_mtl.max_transport_latency_us = 1_000;
    assert!(low_mtl.validate(&session.codec).is_err());
}

#[test]
fn cig_schedule_packing_and_overlap_guard() {
    let session = sample_low_latency_session();
    let streams = vec![
        ("cis_left".to_string(), session.iso.clone()),
        ("cis_right".to_string(), session.iso.clone()),
    ];
    let plan = build_cig_schedule(7_500, &streams);
    assert!(plan.is_ok());
    if let Ok(mut ok_plan) = plan {
        assert_eq!(ok_plan.entries.len(), 2);
        assert!(verify_cig_no_overlap(&ok_plan).is_ok());
        ok_plan.entries[1].offset_us = ok_plan.entries[0].offset_us + 100;
        assert!(verify_cig_no_overlap(&ok_plan).is_err());
    }

    assert!(build_cig_schedule(7_500, &[]).is_err());
    let dup = vec![
        ("cis_dup".to_string(), session.iso.clone()),
        ("cis_dup".to_string(), session.iso.clone()),
    ];
    assert!(build_cig_schedule(7_500, &dup).is_err());
}

#[test]
fn latency_budget_evaluation_and_recommendations() {
    let session = sample_low_latency_session();
    let report = evaluate_latency_budget(
        &session.codec,
        &session.iso,
        &session.host,
        MonitoringTargetTier::InteractiveTracking,
    );
    assert!(report.is_ok());
    if let Ok(ok_report) = report {
        assert!(ok_report.meets_target);
        assert!(ok_report.margin_us >= 0);
        assert_eq!(ok_report.stages_us.len(), 10);
        assert!(ok_report.estimated_round_trip_us > ok_report.total_one_way_us);
    }

    let mut slow_session = session;
    slow_session.codec.frame_duration = Lc3FrameDuration::Us10000;
    slow_session.iso.framing = IsoFramingMode::Framed;
    slow_session.iso.phy = BlePhyMode::Le1M;
    slow_session.iso.iso_interval_us = 10_000;
    slow_session.iso.max_transport_latency_us = 35_000;
    slow_session.host.output_buffer_frames = 256;
    slow_session.host.presentation_delay_us = 20_000;

    let slow_report = evaluate_latency_budget(
        &slow_session.codec,
        &slow_session.iso,
        &slow_session.host,
        MonitoringTargetTier::UltraLowLiveMonitor,
    );
    assert!(slow_report.is_ok());
    if let Ok(sr) = slow_report {
        assert!(!sr.meets_target);
        assert!(sr.margin_us < 0);
        assert!(sr.recommendations_zh.len() >= 3);
    }
}

#[test]
fn clock_drift_and_link_simulation() {
    let drift = ClockDriftSpec {
        central_ppm: 40,
        peripheral_ppm: -40,
        jitter_buffer_frames: 4,
        sample_rate: Lc3SampleRate::Hz48000,
        frame_duration: Lc3FrameDuration::Us7500,
    };
    assert!(drift.validate().is_ok());
    assert_eq!(drift.relative_drift_ppm(), 80);
    assert!(drift.samples_slipped_per_minute() > 200.0);
    assert!(drift.seconds_until_one_frame_slip().is_some());

    let zero_drift = ClockDriftSpec {
        central_ppm: 0,
        peripheral_ppm: 0,
        ..drift
    };
    assert!(zero_drift.seconds_until_one_frame_slip().is_none());

    let session = sample_low_latency_session();
    let events = [
        false, true, false, true, true, true, true, true, false, false,
    ];
    let sim = simulate_iso_link_health(
        &session.iso,
        &drift,
        PlcStrategy::PitchExtrapolate,
        2,
        &events,
    );
    assert!(sim.is_ok());
    if let Ok(res) = sim {
        assert_eq!(res.total_events, events.len());
        assert!(res.concealed_frames > 0);
        assert!(res.continuity_score_bps <= 10_000);
    }
}

#[test]
fn manifest_round_trip_and_tamper_detection() {
    let session = sample_low_latency_session();
    let encoded = session.encode_manifest();
    assert!(encoded.is_ok());
    if let Ok(text) = encoded {
        let decoded = Lc3SessionSpec::decode_manifest(&text);
        assert!(decoded.is_ok());
        if let Ok(round_trip) = decoded {
            assert_eq!(round_trip, session);
            let summary = round_trip.format_summary_zh();
            assert!(summary.is_ok());
            if let Ok(s) = summary {
                assert!(s.contains("48kHz"));
                assert!(s.contains("7.5ms"));
            }
        }

        let tampered = text.replace("octets_per_frame=90", "octets_per_frame=100");
        let err = Lc3SessionSpec::decode_manifest(&tampered);
        assert!(matches!(
            err,
            Err(Lc3LatencyError::ManifestChecksumMismatch { .. })
        ));
    }
}

use super::*;

fn make_device(
    id: &str,
    domain: &str,
    sample_rate_hz: u32,
    buffer_frames: u32,
    safety_offset_frames: u32,
    input_channels: u32,
    output_channels: u32,
    clock_stability_ppm: u32,
    order_index: u32,
) -> AggregateSubDeviceConfig {
    AggregateSubDeviceConfig {
        device_id: id.to_string(),
        display_name: format!("设备-{id}"),
        clock_domain_id: domain.to_string(),
        sample_rate_hz,
        buffer_frames,
        safety_offset_frames,
        input_channels,
        output_channels,
        clock_stability_ppm,
        supports_drift_correction: true,
        requested_drift_correction: false,
        requested_asrc_tier: None,
        channel_order_index: order_index,
    }
}

#[test]
fn single_clock_domain_disables_all_drift_correction() -> Result<(), AggregateSpecError> {
    let mut dev_b = make_device("dev-b", "wc-main", 48_000, 128, 32, 4, 4, 2, 1);
    dev_b.requested_drift_correction = true;
    let request = AggregateDevicePlanRequest {
        aggregate_uid: "agg-single".to_string(),
        aggregate_name: "同源字时钟聚合".to_string(),
        preferred_master_device_id: None,
        policy: ClockSelectionPolicy::PreferExplicitThenStability,
        default_asrc_tier: AsrcQualityTier::Balanced,
        master_first_in_channel_map: true,
        sub_devices: vec![
            make_device("dev-a", "wc-main", 48_000, 128, 24, 8, 8, 1, 0),
            dev_b,
        ],
    };

    let plan = build_aggregate_device_plan(&request)?;
    assert!(plan.topology.is_single_clock_domain);
    assert_eq!(plan.topology.domain_count, 1);
    assert_eq!(plan.master_device_id, "dev-a");
    assert_eq!(plan.drift_compensated_device_count, 0);
    assert_eq!(plan.total_asrc_cpu_cost_x100, 0);
    assert!(!plan.drift_decisions[0].drift_correction_enabled);
    assert!(!plan.drift_decisions[1].drift_correction_enabled);
    assert!(plan.drift_decisions[1].redundant_drift_cleared);
    assert_eq!(plan.max_base_safety_offset_frames, 32);
    assert_eq!(plan.aggregate_safety_offset_frames, 32);
    assert_eq!(plan.safety_alignments[0].alignment_padding_frames, 8);
    assert_eq!(plan.safety_alignments[1].alignment_padding_frames, 0);
    Ok(())
}

#[test]
fn multi_domain_forces_drift_correction_and_asrc_latency_alignment()
-> Result<(), AggregateSpecError> {
    let mut usb_mic = make_device("usb-mic", "usb-clk", 48_000, 256, 40, 2, 0, 25, 2);
    usb_mic.requested_asrc_tier = Some(AsrcQualityTier::HighQualityMastering);
    let request = AggregateDevicePlanRequest {
        aggregate_uid: "agg-multi".to_string(),
        aggregate_name: "跨时钟域录音聚合".to_string(),
        preferred_master_device_id: Some("thunderbolt-main".to_string()),
        policy: ClockSelectionPolicy::PreferExplicitThenStability,
        default_asrc_tier: AsrcQualityTier::Balanced,
        master_first_in_channel_map: true,
        sub_devices: vec![
            make_device("spdif-sub", "spdif-clk", 48_000, 128, 64, 2, 2, 8, 1),
            usb_mic,
            make_device("thunderbolt-main", "tb-clk", 48_000, 128, 16, 8, 8, 1, 5),
        ],
    };

    let plan = build_aggregate_device_plan(&request)?;
    assert!(!plan.topology.is_single_clock_domain);
    assert_eq!(plan.topology.domain_count, 3);
    assert_eq!(plan.master_device_id, "thunderbolt-main");
    assert_eq!(plan.common_buffer_frames, 256);
    assert_eq!(plan.drift_compensated_device_count, 2);
    assert_eq!(plan.total_asrc_cpu_cost_x100, 165 + 290);

    let spdif = &plan.drift_decisions[0];
    assert!(spdif.drift_correction_enabled);
    assert!(spdif.forced_drift_correction);
    assert_eq!(spdif.asrc_tier, Some(AsrcQualityTier::Balanced));
    assert_eq!(spdif.asrc_latency_frames, 48);

    let mic = &plan.drift_decisions[1];
    assert!(mic.drift_correction_enabled);
    assert!(mic.forced_drift_correction);
    assert_eq!(mic.asrc_tier, Some(AsrcQualityTier::HighQualityMastering));
    assert_eq!(mic.asrc_latency_frames, 128);

    assert_eq!(plan.max_base_safety_offset_frames, 64);
    assert_eq!(plan.aggregate_safety_offset_frames, 168);
    assert_eq!(
        plan.safety_alignments[0].effective_safety_offset_frames,
        112
    );
    assert_eq!(plan.safety_alignments[0].alignment_padding_frames, 56);
    assert_eq!(
        plan.safety_alignments[1].effective_safety_offset_frames,
        168
    );
    assert_eq!(plan.safety_alignments[1].alignment_padding_frames, 0);
    assert_eq!(plan.safety_alignments[2].effective_safety_offset_frames, 16);
    assert_eq!(plan.safety_alignments[2].alignment_padding_frames, 152);

    assert_eq!(plan.channel_maps[0].device_id, "thunderbolt-main");
    assert_eq!(plan.channel_maps[0].input_range.start, 0);
    assert_eq!(plan.channel_maps[0].input_range.end_exclusive, 8);
    assert_eq!(plan.channel_maps[1].device_id, "spdif-sub");
    assert_eq!(plan.channel_maps[1].input_range.start, 8);
    assert_eq!(plan.channel_maps[1].input_range.end_exclusive, 10);
    assert_eq!(plan.channel_maps[2].device_id, "usb-mic");
    assert_eq!(plan.channel_maps[2].input_range.start, 10);
    assert_eq!(plan.channel_maps[2].input_range.end_exclusive, 12);
    assert_eq!(plan.total_input_channels, 12);
    assert_eq!(plan.total_output_channels, 10);
    Ok(())
}

#[test]
fn clock_selection_policies_choose_target_master() -> Result<(), AggregateSpecError> {
    let devices = vec![
        make_device("z-stable", "d1", 96_000, 128, 48, 2, 2, 1, 0),
        make_device("a-low-offset", "d2", 96_000, 128, 12, 4, 4, 10, 1),
        make_device("m-wide", "d3", 96_000, 128, 30, 16, 16, 5, 2),
    ];

    let req_offset = AggregateDevicePlanRequest {
        aggregate_uid: "agg-p1".to_string(),
        aggregate_name: "策略测试-最小偏移".to_string(),
        preferred_master_device_id: None,
        policy: ClockSelectionPolicy::LowestSafetyOffset,
        default_asrc_tier: AsrcQualityTier::UltraTransparent,
        master_first_in_channel_map: false,
        sub_devices: devices.clone(),
    };
    assert_eq!(
        build_aggregate_device_plan(&req_offset)?.master_device_id,
        "a-low-offset"
    );

    let req_channels = AggregateDevicePlanRequest {
        policy: ClockSelectionPolicy::HighestChannelCount,
        ..req_offset.clone()
    };
    assert_eq!(
        build_aggregate_device_plan(&req_channels)?.master_device_id,
        "m-wide"
    );

    let req_lex = AggregateDevicePlanRequest {
        policy: ClockSelectionPolicy::LexicographicalFirst,
        ..req_offset
    };
    assert_eq!(
        build_aggregate_device_plan(&req_lex)?.master_device_id,
        "a-low-offset"
    );
    Ok(())
}

#[test]
fn rejects_unsupported_drift_correction_on_foreign_clock_domain() {
    let mut bad_sub = make_device("old-usb", "usb-clk", 48_000, 128, 20, 2, 0, 30, 1);
    bad_sub.supports_drift_correction = false;
    let request = AggregateDevicePlanRequest {
        aggregate_uid: "agg-err".to_string(),
        aggregate_name: "不支持漂移补偿测试".to_string(),
        preferred_master_device_id: Some("main-if".to_string()),
        policy: ClockSelectionPolicy::PreferExplicitThenStability,
        default_asrc_tier: AsrcQualityTier::Balanced,
        master_first_in_channel_map: true,
        sub_devices: vec![
            make_device("main-if", "tb-clk", 48_000, 128, 16, 4, 4, 1, 0),
            bad_sub,
        ],
    };

    let err = build_aggregate_device_plan(&request);
    assert_eq!(
        err,
        Err(AggregateSpecError::DriftCorrectionUnsupported {
            device_id: "old-usb".to_string(),
            clock_domain_id: "usb-clk".to_string(),
            master_domain_id: "tb-clk".to_string(),
        })
    );
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("不支持漂移补偿"));
    }
}

#[test]
fn validates_topology_errors_with_chinese_messages() {
    let empty_err = validate_clock_domain_topology(&[]);
    assert_eq!(empty_err, Err(AggregateSpecError::NoSubDevices));

    let dup_err = validate_clock_domain_topology(&[
        make_device("dup", "d1", 48_000, 128, 16, 2, 2, 1, 0),
        make_device("dup", "d2", 48_000, 128, 16, 2, 2, 1, 1),
    ]);
    assert_eq!(
        dup_err,
        Err(AggregateSpecError::DuplicateDeviceId("dup".to_string()))
    );

    let sr_err = validate_clock_domain_topology(&[
        make_device("d-48k", "d1", 48_000, 128, 16, 2, 2, 1, 0),
        make_device("d-96k", "d2", 96_000, 128, 16, 2, 2, 1, 1),
    ]);
    assert_eq!(
        sr_err,
        Err(AggregateSpecError::SampleRateMismatch {
            target_hz: 48_000,
            device_id: "d-96k".to_string(),
            actual_hz: 96_000,
        })
    );

    let no_ch_err =
        validate_clock_domain_topology(&[make_device("silent", "d1", 48_000, 128, 16, 0, 0, 1, 0)]);
    assert_eq!(no_ch_err, Err(AggregateSpecError::NoAudioChannels));
}

#[test]
fn asrc_latency_scales_with_sample_rate() {
    assert_eq!(AsrcQualityTier::LowLatencyDraft.latency_frames(48_000), 16);
    assert_eq!(AsrcQualityTier::LowLatencyDraft.latency_frames(96_000), 32);
    assert_eq!(
        AsrcQualityTier::UltraTransparent.latency_frames(48_000),
        256
    );
    assert_eq!(
        AsrcQualityTier::UltraTransparent.latency_frames(96_000),
        512
    );
    assert!(
        AsrcQualityTier::UltraTransparent.passband_ripple_mdbg()
            < AsrcQualityTier::Balanced.passband_ripple_mdbg()
    );
}

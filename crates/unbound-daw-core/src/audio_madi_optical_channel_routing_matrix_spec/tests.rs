use super::*;

fn sample_port(
    port_id: u16,
    label: &str,
    mode: MadiChannelMode,
    smux: MadiSmuxMode,
    rate_hz: u32,
    latency: u32,
) -> Result<MadiPortSpec, MadiSpecError> {
    let format =
        MadiLinkFormatSpec::new(MadiPhysicalMedium::OpticalMultimode, mode, smux, rate_hz, 0)?;
    Ok(MadiPortSpec {
        port_id,
        label: String::from(label),
        format,
        input_enabled: true,
        output_enabled: true,
        intrinsic_latency_samples: latency,
    })
}

#[test]
fn test_madi_frame_format_56_and_64_smux_halving_rules() -> Result<(), MadiSpecError> {
    let f56_1x = MadiLinkFormatSpec::new(
        MadiPhysicalMedium::OpticalMultimode,
        MadiChannelMode::Mode56,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        0,
    )?;
    assert_eq!(f56_1x.effective_channel_count(), 56);
    assert_eq!(f56_1x.subframe_bits(), 32);
    assert_eq!(f56_1x.frame_total_bits(), 56 * 32);

    let f56_2x = MadiLinkFormatSpec::new(
        MadiPhysicalMedium::OpticalSinglemode,
        MadiChannelMode::Mode56,
        MadiSmuxMode::DoubleSpeed2x,
        96_000,
        0,
    )?;
    assert_eq!(f56_2x.effective_channel_count(), 28);

    let f56_4x = MadiLinkFormatSpec::new(
        MadiPhysicalMedium::CoaxialBnc,
        MadiChannelMode::Mode56,
        MadiSmuxMode::QuadSpeed4x,
        192_000,
        0,
    )?;
    assert_eq!(f56_4x.effective_channel_count(), 14);

    let f64_1x = MadiLinkFormatSpec::new(
        MadiPhysicalMedium::OpticalMultimode,
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        0,
    )?;
    assert_eq!(f64_1x.effective_channel_count(), 64);
    assert_eq!(f64_1x.frame_total_bits(), 64 * 32);

    let f64_2x = MadiLinkFormatSpec::new(
        MadiPhysicalMedium::OpticalSinglemode,
        MadiChannelMode::Mode64,
        MadiSmuxMode::DoubleSpeed2x,
        96_000,
        0,
    )?;
    assert_eq!(f64_2x.effective_channel_count(), 32);

    let f64_4x = MadiLinkFormatSpec::new(
        MadiPhysicalMedium::CoaxialBnc,
        MadiChannelMode::Mode64,
        MadiSmuxMode::QuadSpeed4x,
        192_000,
        0,
    )?;
    assert_eq!(f64_4x.effective_channel_count(), 16);

    assert_eq!(MadiPhysicalMedium::OpticalMultimode.label_zh(), "多模光纤");
    assert_eq!(MadiPhysicalMedium::OpticalSinglemode.label_zh(), "单模光纤");
    assert_eq!(MadiPhysicalMedium::CoaxialBnc.label_zh(), "同轴电缆");
    Ok(())
}

#[test]
fn test_madi_sample_rate_and_varispeed_validation() -> Result<(), MadiSpecError> {
    let min_varispeed = MadiLinkFormatSpec::new(
        MadiPhysicalMedium::OpticalMultimode,
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        -1250,
    )?;
    assert_eq!(min_varispeed.effective_sample_rate_hz(), 42_000);

    let max_varispeed = MadiLinkFormatSpec::new(
        MadiPhysicalMedium::OpticalMultimode,
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        1250,
    )?;
    assert_eq!(max_varispeed.effective_sample_rate_hz(), 54_000);

    let bad_rate = MadiLinkFormatSpec::new(
        MadiPhysicalMedium::OpticalMultimode,
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        44_100,
        0,
    );
    match bad_rate {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("非法的 MADI 标称采样率"));
        }
        Ok(_) => return Err(MadiSpecError::InvalidSampleRate { rate_hz: 44_100 }),
    }

    let bad_smux = MadiLinkFormatSpec::new(
        MadiPhysicalMedium::OpticalMultimode,
        MadiChannelMode::Mode64,
        MadiSmuxMode::DoubleSpeed2x,
        48_000,
        0,
    );
    match bad_smux {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("不匹配"));
        }
        Ok(_) => {
            return Err(MadiSpecError::SmuxRateMismatch {
                smux_mode: MadiSmuxMode::DoubleSpeed2x,
                rate_hz: 48_000,
                required_hz: 96_000,
            });
        }
    }

    let bad_varispeed = MadiLinkFormatSpec::new(
        MadiPhysicalMedium::OpticalMultimode,
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        1251,
    );
    match bad_varispeed {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("超出 MADI 规范允许范围"));
        }
        Ok(_) => {
            return Err(MadiSpecError::VarispeedOutOfRange {
                varispeed_bps: 1251,
            });
        }
    }
    Ok(())
}

#[test]
fn test_crosspoint_broadcast_fanout_and_conflict_rejection() -> Result<(), MadiSpecError> {
    let mut matrix = MadiRoutingMatrix::new(512)?;
    matrix.register_port(sample_port(
        1,
        "舞台接口箱A",
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        16,
    )?)?;
    matrix.register_port(sample_port(
        2,
        "主调音台B",
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        24,
    )?)?;

    let src_1 = MadiChannelEndpoint::new(1, 1);
    let src_2 = MadiChannelEndpoint::new(1, 2);
    let dst_1 = MadiChannelEndpoint::new(2, 1);
    let dst_2 = MadiChannelEndpoint::new(2, 2);

    matrix.add_route(MadiCrosspointRoute::unity(src_1, dst_1))?;
    matrix.add_route(MadiCrosspointRoute::unity(src_1, dst_2))?;

    let fanout = matrix.broadcast_fanout(src_1);
    assert_eq!(fanout, vec![dst_1, dst_2]);

    let conflict = matrix.add_route(MadiCrosspointRoute::unity(src_2, dst_1));
    match conflict {
        Err(MadiSpecError::DestinationConflict {
            destination,
            existing_source,
            attempted_source,
        }) => {
            assert_eq!(destination, dst_1);
            assert_eq!(existing_source, src_1);
            assert_eq!(attempted_source, src_2);
        }
        _ => {
            return Err(MadiSpecError::DestinationConflict {
                destination: dst_1,
                existing_source: src_1,
                attempted_source: src_2,
            });
        }
    }

    assert_eq!(matrix.rejected_conflicts().len(), 1);
    assert!(
        matrix.rejected_conflicts()[0]
            .message_zh
            .contains("多对一冲突覆写")
    );

    let removed = matrix.remove_route(dst_1);
    assert!(removed.is_some());
    matrix.add_route(MadiCrosspointRoute::unity(src_2, dst_1))?;
    assert_eq!(matrix.active_routes().len(), 2);
    Ok(())
}

#[test]
fn test_crosspoint_feedback_loop_detection() -> Result<(), MadiSpecError> {
    let mut matrix = MadiRoutingMatrix::new(512)?;
    matrix.register_port(sample_port(
        1,
        "节点1",
        MadiChannelMode::Mode56,
        MadiSmuxMode::DoubleSpeed2x,
        96_000,
        10,
    )?)?;
    matrix.register_port(sample_port(
        2,
        "节点2",
        MadiChannelMode::Mode56,
        MadiSmuxMode::DoubleSpeed2x,
        96_000,
        12,
    )?)?;
    matrix.register_port(sample_port(
        3,
        "节点3",
        MadiChannelMode::Mode56,
        MadiSmuxMode::DoubleSpeed2x,
        96_000,
        14,
    )?)?;

    let ep1 = MadiChannelEndpoint::new(1, 1);
    let ep2 = MadiChannelEndpoint::new(2, 1);
    let ep3 = MadiChannelEndpoint::new(3, 1);

    let self_loop = matrix.add_route(MadiCrosspointRoute::unity(ep1, ep1));
    assert!(matches!(
        self_loop,
        Err(MadiSpecError::FeedbackLoopDetected { .. })
    ));

    matrix.add_route(MadiCrosspointRoute::unity(ep1, ep2))?;
    matrix.add_route(MadiCrosspointRoute::unity(ep2, ep3))?;

    let multi_hop_loop = matrix.add_route(MadiCrosspointRoute::unity(ep3, ep1));
    match multi_hop_loop {
        Err(MadiSpecError::FeedbackLoopDetected { cycle_path }) => {
            assert_eq!(cycle_path, vec![ep3, ep1, ep2, ep3]);
        }
        _ => {
            return Err(MadiSpecError::FeedbackLoopDetected {
                cycle_path: Vec::new(),
            });
        }
    }

    assert_eq!(matrix.rejected_conflicts().len(), 2);
    Ok(())
}

#[test]
fn test_delay_compensation_alignment_and_limit_check() -> Result<(), MadiSpecError> {
    let mut matrix = MadiRoutingMatrix::new(100)?;
    matrix.register_port(sample_port(
        1,
        "低延迟源",
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        10,
    )?)?;
    matrix.register_port(sample_port(
        2,
        "高延迟源",
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        45,
    )?)?;
    matrix.register_port(sample_port(
        3,
        "监听输出",
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        20,
    )?)?;

    let dst_fast = MadiChannelEndpoint::new(3, 1);
    let dst_slow = MadiChannelEndpoint::new(3, 2);

    matrix.add_route(MadiCrosspointRoute::unity(
        MadiChannelEndpoint::new(1, 1),
        dst_fast,
    ))?;
    matrix.add_route(MadiCrosspointRoute {
        source: MadiChannelEndpoint::new(2, 1),
        destination: dst_slow,
        gain_millidb: -3000,
        phase_inverted: true,
        manual_delay_samples: 5,
    })?;

    let plan = matrix.compute_delay_compensation_plan()?;
    assert_eq!(plan.target_aligned_latency_samples, 70);

    let fast_entry = plan.entries.get(&dst_fast);
    let slow_entry = plan.entries.get(&dst_slow);
    match (fast_entry, slow_entry) {
        (Some(fast), Some(slow)) => {
            assert_eq!(fast.raw_path_latency_samples, 30);
            assert_eq!(fast.compensation_delay_samples, 40);
            assert_eq!(fast.aligned_total_latency_samples, 70);
            assert_eq!(slow.raw_path_latency_samples, 70);
            assert_eq!(slow.compensation_delay_samples, 0);
            assert_eq!(slow.aligned_total_latency_samples, 70);
        }
        _ => {
            return Err(MadiSpecError::InvalidPortConfiguration {
                port_id: 3,
                detail: String::from("缺少延迟补偿条目"),
            });
        }
    }

    let mut tight_matrix = MadiRoutingMatrix::new(20)?;
    tight_matrix.register_port(sample_port(
        1,
        "源1",
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        10,
    )?)?;
    tight_matrix.register_port(sample_port(
        2,
        "源2",
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        50,
    )?)?;
    tight_matrix.register_port(sample_port(
        3,
        "目标",
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        10,
    )?)?;
    tight_matrix.add_route(MadiCrosspointRoute::unity(
        MadiChannelEndpoint::new(1, 1),
        MadiChannelEndpoint::new(3, 1),
    ))?;
    tight_matrix.add_route(MadiCrosspointRoute::unity(
        MadiChannelEndpoint::new(2, 1),
        MadiChannelEndpoint::new(3, 2),
    ))?;

    let exceeded = tight_matrix.compute_delay_compensation_plan();
    assert!(matches!(
        exceeded,
        Err(MadiSpecError::CompensationLimitExceeded {
            required_samples: 40,
            limit_samples: 20,
            ..
        })
    ));
    Ok(())
}

#[test]
fn test_redundancy_optical_health_switching_and_guard_window() -> Result<(), MadiSpecError> {
    let thresholds = MadiOpticalHealthThresholds {
        min_optical_power_tenth_dbm: -240,
        warn_optical_power_tenth_dbm: -180,
        max_optical_power_tenth_dbm: -30,
        warn_crc_error_rate_ppm: 50,
        max_crc_error_rate_ppm: 500,
        window_sample_capacity: 4,
        max_unlock_events_in_window: 1,
        glitch_free_guard_window_samples: 128,
        switch_holdoff_frames: 10,
    };
    let mut ctrl = MadiRedundancyController::new(thresholds)?;

    ctrl.ingest_telemetry(
        MadiRedundancyRole::Primary,
        MadiLinkTelemetrySample {
            frame_index: 1,
            optical_power_tenth_dbm: -110,
            locked: true,
            crc_errors: 0,
            frames_observed: 1000,
        },
    )?;
    ctrl.ingest_telemetry(
        MadiRedundancyRole::Secondary,
        MadiLinkTelemetrySample {
            frame_index: 1,
            optical_power_tenth_dbm: -120,
            locked: true,
            crc_errors: 0,
            frames_observed: 1000,
        },
    )?;
    assert_eq!(
        ctrl.evaluate_redundancy(1),
        MadiSwitchDecision::StayOnCurrent
    );
    assert_eq!(ctrl.active_role(), MadiRedundancyRole::Primary);

    ctrl.ingest_telemetry(
        MadiRedundancyRole::Primary,
        MadiLinkTelemetrySample {
            frame_index: 2,
            optical_power_tenth_dbm: -265,
            locked: false,
            crc_errors: 5,
            frames_observed: 1000,
        },
    )?;
    let decision = ctrl.evaluate_redundancy(2);
    match decision {
        MadiSwitchDecision::Switched(event) => {
            assert_eq!(event.from, MadiRedundancyRole::Primary);
            assert_eq!(event.to, MadiRedundancyRole::Secondary);
            assert_eq!(event.crossfade_samples, 128);
            assert_eq!(event.reason, MadiSwitchReason::ActiveLinkFailed);
        }
        _ => {
            return Err(MadiSpecError::InvalidTelemetrySample {
                detail: String::from("预期应触发主备光纤切换"),
            });
        }
    }
    assert_eq!(ctrl.active_role(), MadiRedundancyRole::Secondary);
    assert_eq!(ctrl.switch_count(), 1);

    for frame in 3..=6 {
        ctrl.ingest_telemetry(
            MadiRedundancyRole::Primary,
            MadiLinkTelemetrySample {
                frame_index: frame,
                optical_power_tenth_dbm: -105,
                locked: true,
                crc_errors: 0,
                frames_observed: 1000,
            },
        )?;
    }

    ctrl.ingest_telemetry(
        MadiRedundancyRole::Secondary,
        MadiLinkTelemetrySample {
            frame_index: 7,
            optical_power_tenth_dbm: -200,
            locked: true,
            crc_errors: 1,
            frames_observed: 1000,
        },
    )?;
    let held = ctrl.evaluate_redundancy(7);
    assert_eq!(
        held,
        MadiSwitchDecision::HeldByGuardWindow {
            remaining_frames: 5
        }
    );
    assert_eq!(ctrl.active_role(), MadiRedundancyRole::Secondary);

    let after_guard = ctrl.evaluate_redundancy(12);
    assert!(matches!(after_guard, MadiSwitchDecision::Switched(_)));
    assert_eq!(ctrl.active_role(), MadiRedundancyRole::Primary);
    assert_eq!(ctrl.switch_count(), 2);

    ctrl.ingest_telemetry(
        MadiRedundancyRole::Primary,
        MadiLinkTelemetrySample {
            frame_index: 13,
            optical_power_tenth_dbm: -270,
            locked: false,
            crc_errors: 10,
            frames_observed: 1000,
        },
    )?;
    ctrl.ingest_telemetry(
        MadiRedundancyRole::Secondary,
        MadiLinkTelemetrySample {
            frame_index: 13,
            optical_power_tenth_dbm: -280,
            locked: false,
            crc_errors: 10,
            frames_observed: 1000,
        },
    )?;
    assert_eq!(
        ctrl.evaluate_redundancy(13),
        MadiSwitchDecision::BothLinksFailed
    );
    Ok(())
}

#[test]
fn test_deterministic_fnv1a_fingerprint_and_chinese_diagnostic_report() -> Result<(), MadiSpecError>
{
    let thresholds = MadiOpticalHealthThresholds::default_optical_spec();
    let mut sys_a = MadiSystemSpec::new(256, thresholds)?;
    let mut sys_b = MadiSystemSpec::new(256, thresholds)?;

    let port1 = sample_port(
        1,
        "光纤主输入",
        MadiChannelMode::Mode64,
        MadiSmuxMode::DoubleSpeed2x,
        96_000,
        12,
    )?;
    let port2 = sample_port(
        2,
        "光纤主输出",
        MadiChannelMode::Mode64,
        MadiSmuxMode::DoubleSpeed2x,
        96_000,
        18,
    )?;

    sys_a.matrix.register_port(port1.clone())?;
    sys_a.matrix.register_port(port2.clone())?;
    sys_b.matrix.register_port(port2)?;
    sys_b.matrix.register_port(port1)?;

    let r1 = MadiCrosspointRoute::unity(
        MadiChannelEndpoint::new(1, 1),
        MadiChannelEndpoint::new(2, 1),
    );
    let r2 = MadiCrosspointRoute::unity(
        MadiChannelEndpoint::new(1, 1),
        MadiChannelEndpoint::new(2, 2),
    );

    sys_a.matrix.add_route(r1)?;
    sys_a.matrix.add_route(r2)?;
    sys_b.matrix.add_route(r2)?;
    sys_b.matrix.add_route(r1)?;

    let fp_a = sys_a.compute_snapshot_fingerprint()?;
    let fp_b = sys_b.compute_snapshot_fingerprint()?;
    assert_eq!(fp_a, fp_b);
    assert_eq!(fp_a.to_hex_string().len(), 16);
    sys_a.verify_snapshot_fingerprint(fp_b.value)?;

    let mismatch = sys_a.verify_snapshot_fingerprint(fp_b.value ^ 1);
    match mismatch {
        Err(err) => assert!(err.to_string().contains("配置快照指纹校验失败")),
        Ok(_) => {
            return Err(MadiSpecError::FingerprintMismatch {
                target: fp_b.value ^ 1,
                actual: fp_a.value,
            });
        }
    }

    let _ = sys_a.matrix.add_route(MadiCrosspointRoute::unity(
        MadiChannelEndpoint::new(1, 3),
        MadiChannelEndpoint::new(2, 1),
    ));

    sys_a.redundancy.ingest_telemetry(
        MadiRedundancyRole::Primary,
        MadiLinkTelemetrySample {
            frame_index: 10,
            optical_power_tenth_dbm: -260,
            locked: false,
            crc_errors: 4,
            frames_observed: 1000,
        },
    )?;
    sys_a.redundancy.ingest_telemetry(
        MadiRedundancyRole::Secondary,
        MadiLinkTelemetrySample {
            frame_index: 10,
            optical_power_tenth_dbm: -115,
            locked: true,
            crc_errors: 0,
            frames_observed: 1000,
        },
    )?;
    let _ = sys_a.redundancy.evaluate_redundancy(10);

    let report = sys_a.build_diagnostic_report()?;
    assert_eq!(report.occupancy.total_input_channels, 64);
    assert_eq!(report.occupancy.occupied_input_channels, 1);
    assert_eq!(report.occupancy.idle_input_channels, 63);
    assert_eq!(report.occupancy.total_output_channels, 64);
    assert_eq!(report.occupancy.occupied_output_channels, 2);
    assert_eq!(report.occupancy.idle_output_channels, 62);
    assert_eq!(report.occupancy.broadcast_source_count, 1);
    assert_eq!(report.rejected_conflict_count, 1);
    assert_eq!(report.redundancy_switch_count, 1);
    assert_eq!(report.active_redundancy_role, MadiRedundancyRole::Secondary);
    assert!(report.summary_zh.contains("MADI 链路与路由诊断报告"));
    assert!(report.summary_zh.contains("被拒路由冲突 1 次"));
    assert!(report.summary_zh.contains("累计冗余切换 1 次"));
    assert!(
        report
            .summary_zh
            .contains(&report.fingerprint.to_hex_string())
    );
    Ok(())
}

#[test]
fn test_routing_validation_edge_cases_and_multihop_latency() -> Result<(), MadiSpecError> {
    let mut matrix = MadiRoutingMatrix::new(512)?;
    let bad_empty_label = MadiPortSpec {
        port_id: 10,
        label: String::from("   "),
        format: MadiLinkFormatSpec::new(
            MadiPhysicalMedium::CoaxialBnc,
            MadiChannelMode::Mode56,
            MadiSmuxMode::QuadSpeed4x,
            192_000,
            0,
        )?,
        input_enabled: true,
        output_enabled: false,
        intrinsic_latency_samples: 8,
    };
    assert!(matches!(
        matrix.register_port(bad_empty_label),
        Err(MadiSpecError::InvalidPortConfiguration { .. })
    ));

    matrix.register_port(sample_port(
        1,
        "源48k",
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        10,
    )?)?;
    matrix.register_port(sample_port(
        2,
        "中继48k",
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        15,
    )?)?;
    matrix.register_port(sample_port(
        3,
        "目标48k",
        MadiChannelMode::Mode64,
        MadiSmuxMode::SingleSpeed1x,
        48_000,
        20,
    )?)?;
    matrix.register_port(sample_port(
        4,
        "异频96k",
        MadiChannelMode::Mode64,
        MadiSmuxMode::DoubleSpeed2x,
        96_000,
        10,
    )?)?;

    assert!(matches!(
        matrix.add_route(MadiCrosspointRoute::unity(
            MadiChannelEndpoint::new(1, 0),
            MadiChannelEndpoint::new(2, 1),
        )),
        Err(MadiSpecError::ChannelOutOfRange { .. })
    ));

    assert!(matches!(
        matrix.add_route(MadiCrosspointRoute {
            source: MadiChannelEndpoint::new(1, 1),
            destination: MadiChannelEndpoint::new(2, 1),
            gain_millidb: 20_000,
            phase_inverted: false,
            manual_delay_samples: 0,
        }),
        Err(MadiSpecError::GainOutOfRange { .. })
    ));

    assert!(matches!(
        matrix.add_route(MadiCrosspointRoute::unity(
            MadiChannelEndpoint::new(1, 1),
            MadiChannelEndpoint::new(4, 1),
        )),
        Err(MadiSpecError::SampleRateDomainMismatch { .. })
    ));
    assert_eq!(matrix.rejected_conflicts().len(), 1);

    matrix.add_route(MadiCrosspointRoute::unity(
        MadiChannelEndpoint::new(1, 1),
        MadiChannelEndpoint::new(2, 1),
    ))?;
    matrix.add_route(MadiCrosspointRoute::unity(
        MadiChannelEndpoint::new(2, 1),
        MadiChannelEndpoint::new(3, 1),
    ))?;
    matrix.add_route(MadiCrosspointRoute::unity(
        MadiChannelEndpoint::new(1, 2),
        MadiChannelEndpoint::new(3, 2),
    ))?;

    let plan = matrix.compute_delay_compensation_plan()?;
    assert_eq!(plan.target_aligned_latency_samples, 45);
    match plan.entries.get(&MadiChannelEndpoint::new(3, 2)) {
        Some(entry) => {
            assert_eq!(entry.raw_path_latency_samples, 30);
            assert_eq!(entry.compensation_delay_samples, 15);
            assert_eq!(entry.aligned_total_latency_samples, 45);
        }
        None => {
            return Err(MadiSpecError::UnknownPort { port_id: 3 });
        }
    }
    Ok(())
}

#[test]
fn test_optical_overload_crc_window_eviction_and_invalid_telemetry() -> Result<(), MadiSpecError> {
    let bad_thresholds = MadiOpticalHealthThresholds {
        min_optical_power_tenth_dbm: -100,
        warn_optical_power_tenth_dbm: -150,
        max_optical_power_tenth_dbm: -30,
        warn_crc_error_rate_ppm: 50,
        max_crc_error_rate_ppm: 500,
        window_sample_capacity: 4,
        max_unlock_events_in_window: 1,
        glitch_free_guard_window_samples: 64,
        switch_holdoff_frames: 4,
    };
    assert!(matches!(
        MadiRedundancyController::new(bad_thresholds),
        Err(MadiSpecError::InvalidThresholdConfiguration { .. })
    ));

    let thresholds = MadiOpticalHealthThresholds {
        window_sample_capacity: 2,
        ..MadiOpticalHealthThresholds::default_optical_spec()
    };
    let mut ctrl = MadiRedundancyController::new(thresholds)?;

    assert!(matches!(
        ctrl.ingest_telemetry(
            MadiRedundancyRole::Primary,
            MadiLinkTelemetrySample {
                frame_index: 1,
                optical_power_tenth_dbm: -100,
                locked: true,
                crc_errors: 0,
                frames_observed: 0,
            },
        ),
        Err(MadiSpecError::InvalidTelemetrySample { .. })
    ));

    let overload = ctrl.ingest_telemetry(
        MadiRedundancyRole::Primary,
        MadiLinkTelemetrySample {
            frame_index: 1,
            optical_power_tenth_dbm: -10,
            locked: true,
            crc_errors: 0,
            frames_observed: 1000,
        },
    )?;
    assert_eq!(overload.health_state, MadiLinkHealthState::Failed);

    let high_crc = ctrl.ingest_telemetry(
        MadiRedundancyRole::Primary,
        MadiLinkTelemetrySample {
            frame_index: 2,
            optical_power_tenth_dbm: -110,
            locked: true,
            crc_errors: 2,
            frames_observed: 1000,
        },
    )?;
    assert_eq!(high_crc.crc_error_rate_ppm, 1000);
    assert_eq!(high_crc.health_state, MadiLinkHealthState::Failed);

    let _ = ctrl.ingest_telemetry(
        MadiRedundancyRole::Primary,
        MadiLinkTelemetrySample {
            frame_index: 3,
            optical_power_tenth_dbm: -110,
            locked: true,
            crc_errors: 0,
            frames_observed: 1000,
        },
    )?;
    let recovered = ctrl.ingest_telemetry(
        MadiRedundancyRole::Primary,
        MadiLinkTelemetrySample {
            frame_index: 4,
            optical_power_tenth_dbm: -110,
            locked: true,
            crc_errors: 0,
            frames_observed: 1000,
        },
    )?;
    assert_eq!(recovered.crc_error_rate_ppm, 0);
    assert_eq!(recovered.health_state, MadiLinkHealthState::Healthy);
    Ok(())
}

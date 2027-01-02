use super::{
    AudioCallbackFrame, AudioCallbackSeq, AudioCpuSpikeProfiler, BlameAttributionMode, BlameCause,
    BusId, ExecutionStage, MitigationAction, OverflowPolicy, PluginDescriptor, PluginFormat,
    PluginInstanceId, ProfilerConfig, ProfilerError, SpikeSeverity, StageSpanRecord, TrackId,
    compute_ratio_bps,
};

fn make_plugin(
    id: u64,
    track: u64,
    name: &str,
    format: PluginFormat,
    oversampling: u8,
    sandboxed: bool,
    denormal_flush: bool,
) -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: PluginInstanceId(id),
        track_id: TrackId(track),
        bus_id: Some(BusId(1)),
        display_name: name.to_string(),
        vendor_name: "UnboundAudio".to_string(),
        format,
        reported_latency_samples: 64,
        supports_denormal_flush: denormal_flush,
        sandboxed,
        oversampling_factor: oversampling,
    }
}

fn make_span(
    span_id: u64,
    parent_span_id: Option<u64>,
    stage: ExecutionStage,
    plugin_id: Option<u64>,
    track_id: Option<u64>,
    start_ns: u64,
    end_ns: u64,
) -> StageSpanRecord {
    StageSpanRecord {
        span_id,
        parent_span_id,
        stage,
        plugin_id: plugin_id.map(PluginInstanceId),
        track_id: track_id.map(TrackId),
        start_offset_ns: start_ns,
        end_offset_ns: end_ns,
        lock_wait_ns: 0,
        alloc_count: 0,
        denormal_detected: false,
        simd_fallback_triggered: false,
        active_voices: 8,
        automation_events: 2,
    }
}

#[test]
fn test_presets_and_config_validation_zh_errors() {
    let studio = ProfilerConfig::studio_default();
    assert!(studio.validate().is_ok());
    assert_eq!(studio.budget_ns(), 5_333_333);

    let live = ProfilerConfig::live_ultra_low_latency();
    assert!(live.validate().is_ok());
    assert_eq!(live.budget_ns(), 666_666);

    let forensic = ProfilerConfig::offline_forensic_freeze();
    assert!(forensic.validate().is_ok());
    assert_eq!(forensic.overflow_policy, OverflowPolicy::FreezeOnFull);

    let mut bad_sr = studio.clone();
    bad_sr.sample_rate_hz = 1_000;
    let err = bad_sr.validate().err();
    assert!(matches!(err, Some(ProfilerError::InvalidSampleRate { .. })));
    if let Some(e) = err {
        assert!(e.message_zh().contains("采样率无效"));
    }

    let mut bad_cap = studio.clone();
    bad_cap.ring_capacity = 100;
    let err = bad_cap.validate().err();
    assert!(matches!(
        err,
        Some(ProfilerError::InvalidRingCapacity { .. })
    ));
    if let Some(e) = err {
        assert!(e.message_zh().contains("2 的幂"));
    }

    let mut bad_weights = studio.clone();
    bad_weights.jitter_weight_bps = 2_000;
    let err = bad_weights.validate().err();
    assert!(matches!(
        err,
        Some(ProfilerError::InvalidBlameWeights { .. })
    ));
    if let Some(e) = err {
        assert!(e.message_zh().contains("归责权重之和必须为 10000"));
    }

    let mut bad_order = studio;
    bad_order.warning_load_bps = 5_000;
    let err = bad_order.validate().err();
    assert!(matches!(
        err,
        Some(ProfilerError::InvalidThresholdOrder { .. })
    ));
}

#[test]
fn test_ring_overwrite_and_freeze_policies() {
    let mut cfg = ProfilerConfig::studio_default();
    cfg.ring_capacity = 8;
    cfg.overflow_policy = OverflowPolicy::OverwriteOldest;
    let profiler_res = AudioCpuSpikeProfiler::new(cfg);
    assert!(profiler_res.is_ok());
    let mut profiler = match profiler_res {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(
        profiler
            .register_plugin(make_plugin(
                1,
                10,
                "均衡器",
                PluginFormat::Vst3,
                1,
                true,
                true
            ))
            .is_ok()
    );

    for seq in 1..=12u64 {
        let frame = AudioCallbackFrame {
            seq: AudioCallbackSeq(seq),
            timestamp_ns: seq * 5_333_333,
            total_callback_ns: 1_000_000 + seq * 50_000,
            budget_ns_override: Some(5_000_000),
            os_preemption_ns: 0,
            spans: vec![make_span(
                1,
                None,
                ExecutionStage::PluginProcess,
                Some(1),
                Some(10),
                0,
                900_000,
            )],
        };
        let outcome = profiler.record_callback(frame);
        assert!(outcome.is_ok());
        if let Ok(ok) = outcome {
            assert_eq!(ok.overwrote_oldest, seq > 8);
        }
    }

    assert_eq!(profiler.ring().len(), 8);
    assert_eq!(profiler.ring().dropped_oldest_count(), 4);
    let entries = profiler.ring().chronological_entries();
    assert_eq!(entries.len(), 8);
    assert_eq!(entries[0].seq, AudioCallbackSeq(5));
    assert_eq!(entries[7].seq, AudioCallbackSeq(12));

    let mut freeze_cfg = ProfilerConfig::offline_forensic_freeze();
    freeze_cfg.ring_capacity = 8;
    let freeze_res = AudioCpuSpikeProfiler::new(freeze_cfg);
    assert!(freeze_res.is_ok());
    let mut freeze_profiler = match freeze_res {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(
        freeze_profiler
            .register_plugin(make_plugin(
                1,
                10,
                "混响器",
                PluginFormat::Clap,
                2,
                false,
                true
            ))
            .is_ok()
    );
    for seq in 1..=8u64 {
        let frame = AudioCallbackFrame {
            seq: AudioCallbackSeq(seq),
            timestamp_ns: seq * 2_000_000,
            total_callback_ns: 500_000,
            budget_ns_override: Some(2_000_000),
            os_preemption_ns: 0,
            spans: vec![make_span(
                1,
                None,
                ExecutionStage::PluginProcess,
                Some(1),
                Some(10),
                0,
                400_000,
            )],
        };
        assert!(freeze_profiler.record_callback(frame).is_ok());
    }
    assert!(freeze_profiler.ring().is_frozen());
    let ninth = AudioCallbackFrame {
        seq: AudioCallbackSeq(9),
        timestamp_ns: 18_000_000,
        total_callback_ns: 500_000,
        budget_ns_override: Some(2_000_000),
        os_preemption_ns: 0,
        spans: vec![make_span(
            1,
            None,
            ExecutionStage::PluginProcess,
            Some(1),
            Some(10),
            0,
            400_000,
        )],
    };
    let err = freeze_profiler.record_callback(ninth).err();
    assert!(matches!(
        err,
        Some(ProfilerError::RingFrozenFull { capacity: 8 })
    ));
}

#[test]
fn test_nested_spans_exclusive_inclusive_and_hybrid_blame() {
    let mut cfg = ProfilerConfig::studio_default();
    cfg.ring_capacity = 32;
    cfg.attribution_mode = BlameAttributionMode::WeightedHybrid;
    let profiler_res = AudioCpuSpikeProfiler::new(cfg);
    assert!(profiler_res.is_ok());
    let mut profiler = match profiler_res {
        Ok(p) => p,
        Err(_) => return,
    };

    assert!(
        profiler
            .register_plugin(make_plugin(
                101,
                1,
                "主控压缩器",
                PluginFormat::Vst3,
                4,
                false,
                true,
            ))
            .is_ok()
    );
    assert!(
        profiler
            .register_plugin(make_plugin(
                102,
                2,
                "卷积混响",
                PluginFormat::Clap,
                1,
                false,
                false,
            ))
            .is_ok()
    );

    for seq in 1..=3u64 {
        let warm = AudioCallbackFrame {
            seq: AudioCallbackSeq(seq),
            timestamp_ns: seq * 5_000_000,
            total_callback_ns: 1_500_000,
            budget_ns_override: Some(5_000_000),
            os_preemption_ns: 0,
            spans: vec![
                make_span(
                    1,
                    None,
                    ExecutionStage::PluginProcess,
                    Some(101),
                    Some(1),
                    0,
                    700_000,
                ),
                make_span(
                    2,
                    None,
                    ExecutionStage::PluginProcess,
                    Some(102),
                    Some(2),
                    700_000,
                    1_400_000,
                ),
            ],
        };
        let out = profiler.record_callback(warm);
        assert!(out.is_ok());
        if let Ok(ok) = out {
            assert_eq!(ok.severity, SpikeSeverity::Normal);
            assert!(ok.incident_id.is_none());
        }
    }

    let mut nested_child = make_span(
        20,
        Some(10),
        ExecutionStage::PluginProcess,
        Some(102),
        Some(2),
        500_000,
        4_500_000,
    );
    nested_child.denormal_detected = true;

    let parent_span = make_span(
        10,
        None,
        ExecutionStage::PluginProcess,
        Some(101),
        Some(1),
        0,
        4_800_000,
    );

    let spike_frame = AudioCallbackFrame {
        seq: AudioCallbackSeq(4),
        timestamp_ns: 20_000_000,
        total_callback_ns: 5_200_000,
        budget_ns_override: Some(5_000_000),
        os_preemption_ns: 100_000,
        spans: vec![parent_span, nested_child],
    };

    let outcome = profiler.record_callback(spike_frame);
    assert!(outcome.is_ok());
    let ok = match outcome {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(ok.severity, SpikeSeverity::XrunDropout);
    assert!(ok.xrun_occurred);
    assert_eq!(ok.load_bps, 10_400);
    assert!(ok.incident_id.is_some());

    let latest = profiler.ring().latest();
    assert!(latest.is_some());
    if let Some(entry) = latest {
        assert_eq!(
            entry
                .plugin_exclusive_ns
                .get(&PluginInstanceId(101))
                .copied(),
            Some(800_000)
        );
        assert_eq!(
            entry
                .plugin_inclusive_ns
                .get(&PluginInstanceId(101))
                .copied(),
            Some(4_800_000)
        );
        assert_eq!(
            entry
                .plugin_exclusive_ns
                .get(&PluginInstanceId(102))
                .copied(),
            Some(4_000_000)
        );
    }

    if let Some(inc_id) = ok.incident_id {
        let inc = profiler.incidents().get(&inc_id);
        assert!(inc.is_some());
        if let Some(report) = inc {
            assert_eq!(report.blamed_plugins.len(), 2);
            let total_bps: u32 = report.blamed_plugins.iter().map(|b| b.blame_bps).sum();
            assert_eq!(total_bps, 10_000);
            assert_eq!(report.blamed_plugins[0].plugin_id, PluginInstanceId(102));
            assert_eq!(
                report.blamed_plugins[0].primary_cause,
                BlameCause::DenormalFloatStall
            );
            assert_eq!(
                report.blamed_plugins[0].recommended_action,
                MitigationAction::EnableDenormalFlush
            );
            assert!(report.diagnostic_summary_zh.contains("卷积混响"));
        }
    }
}

#[test]
fn test_os_preemption_dominance_and_lock_alloc_mitigation() {
    let mut cfg = ProfilerConfig::live_ultra_low_latency();
    cfg.ring_capacity = 16;
    let profiler_res = AudioCpuSpikeProfiler::new(cfg);
    assert!(profiler_res.is_ok());
    let mut profiler = match profiler_res {
        Ok(p) => p,
        Err(_) => return,
    };

    assert!(
        profiler
            .register_plugin(make_plugin(
                201,
                3,
                "非沙盒合成器",
                PluginFormat::Vst3,
                1,
                false,
                true,
            ))
            .is_ok()
    );

    let os_frame = AudioCallbackFrame {
        seq: AudioCallbackSeq(1),
        timestamp_ns: 1_000_000,
        total_callback_ns: 700_000,
        budget_ns_override: Some(666_666),
        os_preemption_ns: 500_000,
        spans: vec![make_span(
            1,
            None,
            ExecutionStage::PluginProcess,
            Some(201),
            Some(3),
            0,
            180_000,
        )],
    };
    let out1 = profiler.record_callback(os_frame);
    assert!(out1.is_ok());
    if let Ok(ok) = out1 {
        if let Some(inc_id) = ok.incident_id {
            if let Some(rep) = profiler.incidents().get(&inc_id) {
                assert_eq!(rep.dominant_cause, BlameCause::ThreadPreemptionNoise);
                assert!(rep.os_preemption_bps >= 7_000);
            }
        }
    }

    let mut lock_span = make_span(
        2,
        None,
        ExecutionStage::PluginProcess,
        Some(201),
        Some(3),
        0,
        620_000,
    );
    lock_span.lock_wait_ns = 300_000;
    let lock_frame = AudioCallbackFrame {
        seq: AudioCallbackSeq(2),
        timestamp_ns: 2_000_000,
        total_callback_ns: 650_000,
        budget_ns_override: Some(666_666),
        os_preemption_ns: 0,
        spans: vec![lock_span],
    };
    let out2 = profiler.record_callback(lock_frame);
    assert!(out2.is_ok());
    if let Ok(ok) = out2 {
        assert_eq!(ok.severity, SpikeSeverity::Critical);
        if let Some(inc_id) = ok.incident_id {
            if let Some(rep) = profiler.incidents().get(&inc_id) {
                assert_eq!(rep.dominant_cause, BlameCause::LockContentionWait);
                assert_eq!(
                    rep.blamed_plugins[0].recommended_action,
                    MitigationAction::AutoBypassRecommended
                );
            }
        }
    }
}

#[test]
fn test_percentiles_leaderboard_breakdowns_and_audit_integrity() {
    let mut cfg = ProfilerConfig::studio_default();
    cfg.ring_capacity = 32;
    let profiler_res = AudioCpuSpikeProfiler::new(cfg);
    assert!(profiler_res.is_ok());
    let mut profiler = match profiler_res {
        Ok(p) => p,
        Err(_) => return,
    };

    assert!(
        profiler
            .register_plugin(make_plugin(
                10,
                1,
                "轨道一号合成器",
                PluginFormat::BuiltinSynth,
                2,
                true,
                true,
            ))
            .is_ok()
    );
    assert!(
        profiler
            .register_plugin(make_plugin(
                20,
                2,
                "轨道二号母带限幅",
                PluginFormat::InternalDsp,
                1,
                true,
                true,
            ))
            .is_ok()
    );

    let loads_ns = [
        1_000_000u64,
        2_000_000,
        3_000_000,
        4_200_000,
        5_500_000,
        1_500_000,
        2_500_000,
        4_800_000,
        5_100_000,
        1_200_000,
    ];

    for (idx, total_ns) in loads_ns.iter().enumerate() {
        let seq = (idx as u64) + 1;
        let synth_end = (*total_ns * 7) / 10;
        let limiter_end = *total_ns;
        let frame = AudioCallbackFrame {
            seq: AudioCallbackSeq(seq),
            timestamp_ns: seq * 5_000_000,
            total_callback_ns: *total_ns,
            budget_ns_override: Some(5_000_000),
            os_preemption_ns: 0,
            spans: vec![
                make_span(
                    1,
                    None,
                    ExecutionStage::PluginProcess,
                    Some(10),
                    Some(1),
                    0,
                    synth_end,
                ),
                make_span(
                    2,
                    None,
                    ExecutionStage::MasterLimiter,
                    Some(20),
                    Some(2),
                    synth_end,
                    limiter_end,
                ),
            ],
        };
        assert!(profiler.record_callback(frame).is_ok());
    }

    let pct_res = profiler.compute_load_percentiles();
    assert!(pct_res.is_ok());
    if let Ok(pct) = pct_res {
        assert_eq!(pct.sample_count, 10);
        assert_eq!(pct.min_load_bps, 2_000);
        assert_eq!(pct.max_load_bps, 11_000);
        assert_eq!(pct.xrun_count, 2);
        assert_eq!(pct.xrun_rate_bps, 2_000);
        assert!(pct.p50_load_bps <= pct.p90_load_bps);
        assert!(pct.p90_load_bps <= pct.p99_load_bps);
    }

    let q95 = profiler.query_load_percentile(9_500);
    assert!(q95.is_ok());
    let q_bad = profiler.query_load_percentile(0);
    assert!(matches!(
        q_bad,
        Err(ProfilerError::InvalidPercentile { .. })
    ));

    let board = profiler.compute_plugin_blame_leaderboard(5);
    assert_eq!(board.len(), 2);
    assert_eq!(board[0].plugin_id, PluginInstanceId(10));
    assert!(board[0].total_blame_bps_accum > board[1].total_blame_bps_accum);

    let track_map = profiler.compute_track_cpu_breakdown();
    assert_eq!(track_map.len(), 2);
    let t1 = track_map.get(&TrackId(1));
    let t2 = track_map.get(&TrackId(2));
    assert!(t1.is_some() && t2.is_some());
    if let (Some(s1), Some(s2)) = (t1, t2) {
        assert!(s1.total_exclusive_ns > s2.total_exclusive_ns);
    }

    let stage_map = profiler.compute_stage_breakdown();
    assert!(stage_map.contains_key(&ExecutionStage::PluginProcess));
    assert!(stage_map.contains_key(&ExecutionStage::MasterLimiter));

    let xrun_incidents = profiler.query_incidents_by_severity(SpikeSeverity::XrunDropout);
    assert_eq!(xrun_incidents.len(), 2);

    let plugin10_incidents = profiler.query_incidents_for_plugin(PluginInstanceId(10));
    assert_eq!(plugin10_incidents.len(), 4);

    let audit1 = profiler.verify_ring_integrity();
    let audit2 = profiler.verify_ring_integrity();
    assert!(audit1.is_ok() && audit2.is_ok());
    if let (Ok(a1), Ok(a2)) = (audit1, audit2) {
        assert_eq!(a1.ring_entries_checked, 10);
        assert_eq!(a1.snapshot_fingerprint_fnv1a, a2.snapshot_fingerprint_fnv1a);
    }
}

#[test]
fn test_validation_error_paths_and_span_cycle_rejection() {
    let cfg = ProfilerConfig::studio_default();
    let profiler_res = AudioCpuSpikeProfiler::new(cfg);
    assert!(profiler_res.is_ok());
    let mut profiler = match profiler_res {
        Ok(p) => p,
        Err(_) => return,
    };

    assert!(matches!(
        profiler.compute_load_percentiles(),
        Err(ProfilerError::EmptyRingBuffer)
    ));

    let mut bad_desc = make_plugin(1, 1, "  ", PluginFormat::Au, 1, true, true);
    assert!(matches!(
        profiler.register_plugin(bad_desc.clone()),
        Err(ProfilerError::InvalidPluginDescriptor { .. })
    ));
    bad_desc.display_name = "正常插件".to_string();
    assert!(profiler.register_plugin(bad_desc.clone()).is_ok());
    assert!(matches!(
        profiler.register_plugin(bad_desc),
        Err(ProfilerError::DuplicatePluginRegistration { .. })
    ));

    let cycle_frame = AudioCallbackFrame {
        seq: AudioCallbackSeq(1),
        timestamp_ns: 1_000_000,
        total_callback_ns: 1_000_000,
        budget_ns_override: Some(5_000_000),
        os_preemption_ns: 0,
        spans: vec![
            make_span(
                1,
                Some(2),
                ExecutionStage::PluginProcess,
                Some(1),
                Some(1),
                0,
                1_000_000,
            ),
            make_span(
                2,
                Some(1),
                ExecutionStage::PluginProcess,
                Some(1),
                Some(1),
                0,
                1_000_000,
            ),
        ],
    };
    let cycle_err = profiler.record_callback(cycle_frame).err();
    assert!(matches!(
        cycle_err,
        Some(ProfilerError::InvalidParentSpan { .. })
    ));

    let unknown_plugin_frame = AudioCallbackFrame {
        seq: AudioCallbackSeq(1),
        timestamp_ns: 1_000_000,
        total_callback_ns: 1_000_000,
        budget_ns_override: Some(5_000_000),
        os_preemption_ns: 0,
        spans: vec![make_span(
            1,
            None,
            ExecutionStage::PluginProcess,
            Some(999),
            Some(1),
            0,
            500_000,
        )],
    };
    assert!(matches!(
        profiler.record_callback(unknown_plugin_frame),
        Err(ProfilerError::UnknownPluginInstance { .. })
    ));

    let ok_frame = AudioCallbackFrame {
        seq: AudioCallbackSeq(5),
        timestamp_ns: 5_000_000,
        total_callback_ns: 1_000_000,
        budget_ns_override: Some(5_000_000),
        os_preemption_ns: 0,
        spans: vec![make_span(
            1,
            None,
            ExecutionStage::PluginProcess,
            Some(1),
            Some(1),
            0,
            500_000,
        )],
    };
    assert!(profiler.record_callback(ok_frame).is_ok());

    let non_mono = AudioCallbackFrame {
        seq: AudioCallbackSeq(5),
        timestamp_ns: 6_000_000,
        total_callback_ns: 1_000_000,
        budget_ns_override: Some(5_000_000),
        os_preemption_ns: 0,
        spans: vec![make_span(
            1,
            None,
            ExecutionStage::PluginProcess,
            Some(1),
            Some(1),
            0,
            500_000,
        )],
    };
    assert!(matches!(
        profiler.record_callback(non_mono),
        Err(ProfilerError::NonMonotonicCallbackSequence { .. })
    ));

    assert_eq!(compute_ratio_bps(1, 0), 0);
    assert!(profiler.unregister_plugin(PluginInstanceId(1)).is_ok());
    assert!(matches!(
        profiler.unregister_plugin(PluginInstanceId(1)),
        Err(ProfilerError::UnknownPluginInstance { .. })
    ));
}

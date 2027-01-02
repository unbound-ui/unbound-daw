use std::collections::{BTreeMap, BTreeSet};

use super::{
    AudioContainerFormat, BatchJobId, BitDepth, CollisionStrategy, ConcurrencyPolicy,
    ExportRangeFrames, ExportTaskId, ExportTaskSpec, ExportTaskStatus, NamingContext,
    NamingTemplateEngine, NamingTemplateSpec, RenderNodeId, RenderNodeKind, RenderNodeSnapshot,
    RenderTopologySnapshot, ResumeTaskAction, SampleRateHz, StemBatchExportQueue, StemExportError,
    TailAnalysisBlock, TailTrimAnalyzer, TailTrimOutcomeKind, TailTrimPolicy,
};

fn node(
    id: u64,
    name: &str,
    kind: RenderNodeKind,
    parent: Option<u64>,
    sends: &[u64],
    latency: u32,
    muted: bool,
) -> RenderNodeSnapshot {
    RenderNodeSnapshot {
        id: RenderNodeId(id),
        name: name.to_string(),
        kind,
        parent_bus: parent.map(RenderNodeId),
        send_targets: sends.iter().copied().map(RenderNodeId).collect(),
        channel_count: 2,
        plugin_latency_samples: latency,
        muted,
        soloed: false,
    }
}

fn default_tail_policy() -> TailTrimPolicy {
    TailTrimPolicy {
        enabled: true,
        silence_threshold_dbfs: -60.0,
        min_consecutive_silence_ms: 250,
        max_tail_ms: 12_000,
        fade_out_ms: 30,
        safety_pad_ms: 20,
    }
}

fn build_sample_topology() -> RenderTopologySnapshot {
    let range = ExportRangeFrames::new(0, 480_000)
        .ok()
        .unwrap_or(ExportRangeFrames {
            start_frame: 0,
            end_frame: 480_000,
        });
    let nodes = vec![
        node(
            1,
            "Master",
            RenderNodeKind::MasterBus,
            None,
            &[],
            256,
            false,
        ),
        node(
            2,
            "Drums Bus",
            RenderNodeKind::GroupBus,
            Some(1),
            &[],
            128,
            false,
        ),
        node(
            3,
            "Hall Reverb",
            RenderNodeKind::FxReturnBus,
            Some(1),
            &[],
            512,
            false,
        ),
        node(10, "Kick", RenderNodeKind::Track, Some(2), &[], 64, false),
        node(11, "Snare", RenderNodeKind::Track, Some(2), &[3], 96, false),
        node(
            12,
            "Muted Perc",
            RenderNodeKind::Track,
            Some(2),
            &[],
            2_048,
            true,
        ),
    ];
    RenderTopologySnapshot::build("Neon Night", SampleRateHz(48_000), range, nodes)
        .ok()
        .unwrap_or_else(|| RenderTopologySnapshot {
            project_name: String::new(),
            sample_rate: SampleRateHz(48_000),
            range,
            nodes: BTreeMap::new(),
            snapshot_digest: 0,
        })
}

fn make_task(
    id: u64,
    target: u64,
    label: &str,
    deps: &[u64],
    priority: u16,
    cost: u32,
    retries: u8,
    heavy: bool,
) -> ExportTaskSpec {
    ExportTaskSpec {
        id: ExportTaskId(id),
        target_node: RenderNodeId(target),
        stem_label: label.to_string(),
        depends_on: deps.iter().copied().map(ExportTaskId).collect(),
        bit_depth: BitDepth::Int24,
        format: AudioContainerFormat::Wav,
        priority,
        estimated_cost_units: cost,
        max_retries: retries,
        heavy_bus_render: heavy,
    }
}

#[test]
fn topology_snapshot_resolves_subgraph_latency_and_rejects_cycles() {
    let topo = build_sample_topology();
    assert_ne!(topo.snapshot_digest, 0);

    let sub = topo.resolve_render_subgraph(RenderNodeId(1));
    assert!(sub.is_ok());
    if let Ok(nodes) = sub {
        assert!(nodes.contains(&RenderNodeId(1)));
        assert!(nodes.contains(&RenderNodeId(2)));
        assert!(nodes.contains(&RenderNodeId(3)));
        assert!(nodes.contains(&RenderNodeId(10)));
        assert!(nodes.contains(&RenderNodeId(11)));
        assert!(!nodes.contains(&RenderNodeId(12)));
    }
    assert_eq!(
        topo.cumulative_latency_samples(RenderNodeId(1)),
        Ok(96 + 512 + 256)
    );

    let range = ExportRangeFrames {
        start_frame: 0,
        end_frame: 48_000,
    };
    let cyclic = RenderTopologySnapshot::build(
        "CycleProj",
        SampleRateHz(48_000),
        range,
        vec![
            node(1, "BusA", RenderNodeKind::GroupBus, Some(2), &[], 0, false),
            node(2, "BusB", RenderNodeKind::GroupBus, Some(1), &[], 0, false),
        ],
    );
    assert!(matches!(
        cyclic,
        Err(StemExportError::TopologyCycleDetected(_))
    ));
}

#[test]
fn tail_trim_detects_silence_and_clamps_infinite_tail() {
    let range = ExportRangeFrames {
        start_frame: 0,
        end_frame: 480_000,
    };
    let policy = TailTrimPolicy {
        enabled: true,
        silence_threshold_dbfs: -60.0,
        min_consecutive_silence_ms: 200,
        max_tail_ms: 1_000,
        fade_out_ms: 50,
        safety_pad_ms: 25,
    };
    let loud = TailTrimAnalyzer::dbfs_to_linear(-18.0);
    let quiet = TailTrimAnalyzer::dbfs_to_linear(-72.0);

    let blocks = vec![
        TailAnalysisBlock {
            start_frame: 480_000,
            frame_count: 12_000,
            peak_linear: loud,
            rms_linear: loud * 0.7,
        },
        TailAnalysisBlock {
            start_frame: 492_000,
            frame_count: 4_800,
            peak_linear: quiet,
            rms_linear: quiet,
        },
        TailAnalysisBlock {
            start_frame: 496_800,
            frame_count: 4_800,
            peak_linear: quiet,
            rms_linear: quiet,
        },
    ];
    let trimmed = TailTrimAnalyzer::analyze(range, SampleRateHz(48_000), &policy, &blocks);
    assert!(trimmed.is_ok());
    if let Ok(dec) = trimmed {
        assert_eq!(dec.outcome, TailTrimOutcomeKind::TrimmedAtSilence);
        assert_eq!(dec.detected_silence_start_frame, Some(492_000));
        assert_eq!(dec.final_end_frame, 492_000 + 1_200);
        assert_eq!(dec.fade_frames, 2_400);
        assert!(!dec.clamped_by_max_tail);
    }

    let endless = vec![
        TailAnalysisBlock {
            start_frame: 480_000,
            frame_count: 30_000,
            peak_linear: loud,
            rms_linear: loud,
        },
        TailAnalysisBlock {
            start_frame: 510_000,
            frame_count: 40_000,
            peak_linear: loud,
            rms_linear: loud,
        },
    ];
    let clamped = TailTrimAnalyzer::analyze(range, SampleRateHz(48_000), &policy, &endless);
    assert!(clamped.is_ok());
    if let Ok(dec) = clamped {
        assert_eq!(dec.outcome, TailTrimOutcomeKind::ClampedAtMaxTail);
        assert_eq!(dec.final_end_frame, 480_000 + 48_000);
        assert!(dec.clamped_by_max_tail);
    }

    let overlap = vec![TailAnalysisBlock {
        start_frame: 479_000,
        frame_count: 1_000,
        peak_linear: quiet,
        rms_linear: quiet,
    }];
    assert!(matches!(
        TailTrimAnalyzer::analyze(range, SampleRateHz(48_000), &policy, &overlap),
        Err(StemExportError::InvalidTailBlock { .. })
    ));
}

#[test]
fn naming_engine_sanitizes_reserved_names_and_resolves_collisions() {
    assert_eq!(
        NamingTemplateEngine::sanitize_component("CON", false),
        "CON_stem"
    );
    assert_eq!(
        NamingTemplateEngine::sanitize_component("Lead/Vox:Main*? ", true),
        "lead_vox_main"
    );

    let spec = NamingTemplateSpec::parse(
        "{project}_{stem}_{sr}_{bit}",
        CollisionStrategy::NumericSuffix,
        true,
        48,
    );
    assert!(spec.is_ok());
    if let Ok(spec) = spec {
        let mk = |id: u64, idx: usize| NamingContext {
            task_id: ExportTaskId(id),
            batch_index: idx,
            project_name: "Neon Night".to_string(),
            stem_name: "Kick".to_string(),
            node_kind: RenderNodeKind::Track,
            sample_rate: SampleRateHz(48_000),
            bit_depth: BitDepth::Int24,
            format: AudioContainerFormat::Wav,
        };
        let existing = BTreeSet::from(["neon_night_kick_48000hz_24bit.wav".to_string()]);
        let resolved = NamingTemplateEngine::resolve_batch(&spec, &[mk(1, 0), mk(2, 1)], &existing);
        assert!(resolved.is_ok());
        if let Ok(map) = resolved {
            assert_eq!(
                map.get(&ExportTaskId(1)).map(|r| r.final_filename.as_str()),
                Some("neon_night_kick_48000hz_24bit_01.wav")
            );
            assert_eq!(
                map.get(&ExportTaskId(2)).map(|r| r.final_filename.as_str()),
                Some("neon_night_kick_48000hz_24bit_02.wav")
            );
        }
    }

    let reject_spec = NamingTemplateSpec::parse("{stem}", CollisionStrategy::Reject, true, 32);
    assert!(reject_spec.is_ok());
    if let Ok(spec) = reject_spec {
        let ctx = vec![NamingContext {
            task_id: ExportTaskId(9),
            batch_index: 0,
            project_name: "P".to_string(),
            stem_name: "Bass".to_string(),
            node_kind: RenderNodeKind::Track,
            sample_rate: SampleRateHz(48_000),
            bit_depth: BitDepth::Int24,
            format: AudioContainerFormat::Wav,
        }];
        let existing = BTreeSet::from(["BASS.WAV".to_string()]);
        assert!(matches!(
            NamingTemplateEngine::resolve_batch(&spec, &ctx, &existing),
            Err(StemExportError::FilenameCollisionRejected(_))
        ));
    }
}

#[test]
fn dag_scheduler_enforces_concurrency_heavy_bus_and_cycle_rejection() {
    let topo = build_sample_topology();
    let naming =
        NamingTemplateSpec::parse("{index}_{stem}", CollisionStrategy::TaskIdSuffix, true, 64);
    assert!(naming.is_ok());
    let Ok(naming) = naming else { return };

    let conc = ConcurrencyPolicy {
        max_parallel_tasks: 2,
        max_heavy_bus_tasks: 1,
        max_consecutive_failures: 2,
        halt_on_circuit_break: true,
    };
    let cyclic = StemBatchExportQueue::new(
        BatchJobId(100),
        topo.clone(),
        &naming,
        default_tail_policy(),
        conc,
        vec![
            make_task(1, 10, "Kick", &[2], 10, 5, 1, false),
            make_task(2, 11, "Snare", &[1], 10, 5, 1, false),
        ],
        &BTreeSet::new(),
    );
    assert!(matches!(
        cyclic,
        Err(StemExportError::TaskDagCycleDetected(_))
    ));

    let tasks = vec![
        make_task(1, 10, "Kick", &[], 20, 4, 1, false),
        make_task(2, 2, "DrumsBus", &[], 30, 8, 1, true),
        make_task(3, 3, "ReverbBus", &[], 25, 9, 1, true),
        make_task(4, 1, "Master", &[1, 2, 3], 10, 6, 1, true),
    ];
    let queue_res = StemBatchExportQueue::new(
        BatchJobId(101),
        topo,
        &naming,
        default_tail_policy(),
        conc,
        tasks,
        &BTreeSet::new(),
    );
    assert!(queue_res.is_ok());
    let Ok(mut queue) = queue_res else { return };

    assert_eq!(queue.dag_plan().critical_path_cost, 15);
    assert_eq!(
        queue.next_dispatchable_tasks(),
        vec![ExportTaskId(2), ExportTaskId(1)]
    );

    assert_eq!(queue.start_task(ExportTaskId(2), 10), Ok(()));
    assert!(matches!(
        queue.start_task(ExportTaskId(3), 11),
        Err(StemExportError::ConcurrencyLimitReached {
            heavy_bus: true,
            ..
        })
    ));
    assert_eq!(queue.start_task(ExportTaskId(1), 12), Ok(()));
    assert!(matches!(
        queue.start_task(ExportTaskId(4), 13),
        Err(StemExportError::ConcurrencyLimitReached {
            heavy_bus: false,
            ..
        })
    ));
}

#[test]
fn failure_isolation_and_circuit_breaker_protect_independent_branches() {
    let topo = build_sample_topology();
    let naming =
        NamingTemplateSpec::parse("{stem}_{kind}", CollisionStrategy::NumericSuffix, true, 64);
    assert!(naming.is_ok());
    let Ok(naming) = naming else { return };

    let tasks = vec![
        make_task(1, 10, "Kick", &[], 30, 3, 1, false),
        make_task(2, 2, "DrumsBus", &[1], 20, 5, 0, true),
        make_task(3, 11, "Snare", &[], 25, 3, 0, false),
        make_task(4, 1, "Master", &[2], 10, 6, 0, true),
    ];
    let conc = ConcurrencyPolicy {
        max_parallel_tasks: 3,
        max_heavy_bus_tasks: 2,
        max_consecutive_failures: 2,
        halt_on_circuit_break: true,
    };
    let queue_res = StemBatchExportQueue::new(
        BatchJobId(200),
        topo,
        &naming,
        default_tail_policy(),
        conc,
        tasks,
        &BTreeSet::new(),
    );
    assert!(queue_res.is_ok());
    let Ok(mut queue) = queue_res else { return };

    assert_eq!(queue.start_task(ExportTaskId(1), 1), Ok(()));
    let retry_out = queue.fail_task(ExportTaskId(1), "插件渲染超时");
    assert!(retry_out.is_ok());
    if let Ok(out) = retry_out {
        assert!(out.retry_scheduled);
        assert!(!out.permanently_failed);
        assert!(out.isolated_dependents.is_empty());
    }

    assert_eq!(queue.start_task(ExportTaskId(1), 2), Ok(()));
    let fail_out = queue.fail_task(ExportTaskId(1), "磁盘写入错误");
    assert!(fail_out.is_ok());
    if let Ok(out) = fail_out {
        assert!(out.permanently_failed);
        assert_eq!(
            out.isolated_dependents,
            vec![ExportTaskId(2), ExportTaskId(4)]
        );
        assert!(!out.circuit_breaker_tripped);
    }

    assert_eq!(queue.next_dispatchable_tasks(), vec![ExportTaskId(3)]);
    assert_eq!(queue.start_task(ExportTaskId(3), 3), Ok(()));
    let trip_out = queue.fail_task(ExportTaskId(3), "编码器异常");
    assert!(trip_out.is_ok());
    if let Ok(out) = trip_out {
        assert!(out.circuit_breaker_tripped);
    }
    assert!(queue.is_circuit_breaker_open());
    assert!(queue.next_dispatchable_tasks().is_empty());

    queue.reset_circuit_breaker();
    assert!(!queue.is_circuit_breaker_open());
}

#[test]
fn checkpoint_resume_reuses_verified_files_and_resets_corrupted_outputs() {
    let topo = build_sample_topology();
    let naming = NamingTemplateSpec::parse(
        "{project}_{stem}",
        CollisionStrategy::NumericSuffix,
        true,
        64,
    );
    assert!(naming.is_ok());
    let Ok(naming) = naming else { return };

    let tasks = vec![
        make_task(1, 10, "Kick", &[], 30, 3, 1, false),
        make_task(2, 11, "Snare", &[], 20, 3, 1, false),
        make_task(3, 2, "DrumsBus", &[1, 2], 10, 5, 1, true),
    ];
    let conc = ConcurrencyPolicy {
        max_parallel_tasks: 2,
        max_heavy_bus_tasks: 1,
        max_consecutive_failures: 3,
        halt_on_circuit_break: true,
    };

    let q1_res = StemBatchExportQueue::new(
        BatchJobId(300),
        topo.clone(),
        &naming,
        default_tail_policy(),
        conc,
        tasks.clone(),
        &BTreeSet::new(),
    );
    assert!(q1_res.is_ok());
    let Ok(mut q1) = q1_res else { return };

    assert_eq!(q1.start_task(ExportTaskId(1), 100), Ok(()));
    assert_eq!(q1.start_task(ExportTaskId(2), 101), Ok(()));
    assert!(q1.complete_task(ExportTaskId(1), &[], 0xABCD_1111).is_ok());
    assert!(q1.complete_task(ExportTaskId(2), &[], 0xABCD_2222).is_ok());

    let mut cp = q1.export_checkpoint(200);
    assert!(cp.verify_checksum());

    let q2_res = StemBatchExportQueue::new(
        BatchJobId(300),
        topo,
        &naming,
        default_tail_policy(),
        conc,
        tasks,
        &BTreeSet::new(),
    );
    assert!(q2_res.is_ok());
    let Ok(mut q2) = q2_res else { return };

    let mut disk = BTreeMap::new();
    if let Some(rt1) = q1.task_runtime(ExportTaskId(1)) {
        disk.insert(rt1.resolved_filename.final_filename.clone(), 0xABCD_1111);
    }
    if let Some(rt2) = q1.task_runtime(ExportTaskId(2)) {
        disk.insert(rt2.resolved_filename.final_filename.clone(), 0xDEAD_BEEF);
    }

    let report_res = q2.verify_and_apply_resume(&cp, &disk);
    assert!(report_res.is_ok());
    if let Ok(report) = report_res {
        assert_eq!(report.reused_completed, 1);
        assert_eq!(report.reset_corrupted, 1);
        assert_eq!(report.replayed_pending, 1);
        assert_eq!(
            report.actions.get(&ExportTaskId(1)),
            Some(&ResumeTaskAction::ReuseCompleted)
        );
        assert!(matches!(
            report.actions.get(&ExportTaskId(2)),
            Some(ResumeTaskAction::ResetCorrupted(_))
        ));
    }
    assert!(matches!(
        q2.task_runtime(ExportTaskId(1)).map(|r| &r.status),
        Some(ExportTaskStatus::Completed { .. })
    ));
    assert_eq!(q2.next_dispatchable_tasks(), vec![ExportTaskId(2)]);

    cp.snapshot_checksum ^= 1;
    assert!(matches!(
        q2.verify_and_apply_resume(&cp, &disk),
        Err(StemExportError::CheckpointMismatch(_))
    ));
}

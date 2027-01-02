use std::collections::BTreeSet;

use super::*;

fn set_of(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn build_standard_job_spec() -> RenderJobSpec {
    RenderJobSpec {
        job_id: "job-master-2027-01".to_string(),
        timeline: TimelineWindow {
            start_frame: 0,
            end_frame: 144_000,
            sample_rate_hz: 48_000,
            chunk_frames: 48_000,
            overlap_frames: 1_024,
        },
        loudness: LoudnessTarget {
            target_lufs_milli: -14_000,
            true_peak_ceiling_milli_db: -1_000,
            max_lra_milli_lu: 7_000,
        },
        resample: ResampleSpec {
            source_sample_rate_hz: 48_000,
            target_sample_rate_hz: 44_100,
            target_bit_depth: 24,
            dither: DitherMode::Triangular,
        },
        exports: vec![
            FormatExportSpec {
                format: ExportAudioFormat::Wav,
                sample_rate_hz: 44_100,
                bit_depth: 24,
                channels: 2,
                bitrate_kbps: None,
                compression_level: 0,
                output_path: "/out/master.wav".to_string(),
                temp_part_path: "/tmp/master.wav.part".to_string(),
            },
            FormatExportSpec {
                format: ExportAudioFormat::Flac,
                sample_rate_hz: 44_100,
                bit_depth: 24,
                channels: 2,
                bitrate_kbps: None,
                compression_level: 6,
                output_path: "/out/master.flac".to_string(),
                temp_part_path: "/tmp/master.flac.part".to_string(),
            },
            FormatExportSpec {
                format: ExportAudioFormat::Ogg,
                sample_rate_hz: 44_100,
                bit_depth: 16,
                channels: 2,
                bitrate_kbps: Some(256),
                compression_level: 5,
                output_path: "/out/master.ogg".to_string(),
                temp_part_path: "/tmp/master.ogg.part".to_string(),
            },
            FormatExportSpec {
                format: ExportAudioFormat::Mp3,
                sample_rate_hz: 44_100,
                bit_depth: 16,
                channels: 2,
                bitrate_kbps: Some(320),
                compression_level: 2,
                output_path: "/out/master.mp3".to_string(),
                temp_part_path: "/tmp/master.mp3.part".to_string(),
            },
        ],
        stages: vec![
            RenderStageNode {
                stage_id: "decode_drums".to_string(),
                kind: RenderStageKind::SourceTrackDecode,
                dependencies: BTreeSet::new(),
                estimated_cpu_units: 2,
                max_retries: 2,
            },
            RenderStageNode {
                stage_id: "decode_vocal".to_string(),
                kind: RenderStageKind::SourceTrackDecode,
                dependencies: BTreeSet::new(),
                estimated_cpu_units: 2,
                max_retries: 2,
            },
            RenderStageNode {
                stage_id: "mix_master_bus".to_string(),
                kind: RenderStageKind::BusMixdown,
                dependencies: set_of(&["decode_drums", "decode_vocal"]),
                estimated_cpu_units: 4,
                max_retries: 2,
            },
            RenderStageNode {
                stage_id: "loudness_norm".to_string(),
                kind: RenderStageKind::LoudnessNormalize,
                dependencies: set_of(&["mix_master_bus"]),
                estimated_cpu_units: 3,
                max_retries: 1,
            },
            RenderStageNode {
                stage_id: "resample_dither".to_string(),
                kind: RenderStageKind::ResampleAndDither,
                dependencies: set_of(&["loudness_norm"]),
                estimated_cpu_units: 3,
                max_retries: 1,
            },
            RenderStageNode {
                stage_id: "encode_wav".to_string(),
                kind: RenderStageKind::MultiFormatEncode(ExportAudioFormat::Wav),
                dependencies: set_of(&["resample_dither"]),
                estimated_cpu_units: 2,
                max_retries: 2,
            },
            RenderStageNode {
                stage_id: "encode_flac".to_string(),
                kind: RenderStageKind::MultiFormatEncode(ExportAudioFormat::Flac),
                dependencies: set_of(&["resample_dither"]),
                estimated_cpu_units: 3,
                max_retries: 2,
            },
            RenderStageNode {
                stage_id: "encode_ogg".to_string(),
                kind: RenderStageKind::MultiFormatEncode(ExportAudioFormat::Ogg),
                dependencies: set_of(&["resample_dither"]),
                estimated_cpu_units: 3,
                max_retries: 2,
            },
            RenderStageNode {
                stage_id: "encode_mp3".to_string(),
                kind: RenderStageKind::MultiFormatEncode(ExportAudioFormat::Mp3),
                dependencies: set_of(&["resample_dither"]),
                estimated_cpu_units: 3,
                max_retries: 2,
            },
        ],
        worker_concurrency: 3,
        layer_cpu_budget: 8,
        safety_margin_percent: 20,
        retry_policy: RetryPolicy {
            default_max_retries: 2,
            base_backoff_ms: 100,
            max_backoff_ms: 1_000,
        },
    }
}

#[test]
fn dag_layered_schedule_and_multi_format_parallel_export() -> Result<(), String> {
    let spec = build_standard_job_spec();
    let schedule = RenderDagSchedule::build(&spec).map_err(|e| e.to_string())?;

    assert_eq!(schedule.layers.len(), 5);
    assert_eq!(
        schedule.layers[0].stage_ids,
        vec!["decode_drums".to_string(), "decode_vocal".to_string()]
    );
    assert_eq!(schedule.layers[0].effective_parallelism, 2);
    assert_eq!(
        schedule.layers[1].stage_ids,
        vec!["mix_master_bus".to_string()]
    );
    assert_eq!(
        schedule.layers[2].stage_ids,
        vec!["loudness_norm".to_string()]
    );
    assert_eq!(
        schedule.layers[3].stage_ids,
        vec!["resample_dither".to_string()]
    );
    assert_eq!(
        schedule.layers[4].stage_ids,
        vec![
            "encode_flac".to_string(),
            "encode_mp3".to_string(),
            "encode_ogg".to_string(),
            "encode_wav".to_string(),
        ]
    );
    assert_eq!(schedule.layers[4].effective_parallelism, 3);
    assert_eq!(
        ExportAudioFormat::from_tag("FLAC").map_err(|e| e.to_string())?,
        ExportAudioFormat::Flac
    );
    assert_eq!(ExportAudioFormat::Ogg.tag(), "OGG");
    Ok(())
}

#[test]
fn dag_cycle_detection_and_dependency_validation() {
    let mut cyclic_spec = build_standard_job_spec();
    cyclic_spec.stages.push(RenderStageNode {
        stage_id: "bus_a".to_string(),
        kind: RenderStageKind::BusMixdown,
        dependencies: set_of(&["bus_b"]),
        estimated_cpu_units: 2,
        max_retries: 1,
    });
    cyclic_spec.stages.push(RenderStageNode {
        stage_id: "bus_b".to_string(),
        kind: RenderStageKind::BusMixdown,
        dependencies: set_of(&["bus_a"]),
        estimated_cpu_units: 2,
        max_retries: 1,
    });

    let err = RenderDagSchedule::build(&cyclic_spec);
    match err {
        Err(RenderSpecError::CycleDetected { cycle_nodes }) => {
            assert_eq!(cycle_nodes.len(), 2);
            assert!(cycle_nodes.contains(&"bus_a".to_string()));
            assert!(cycle_nodes.contains(&"bus_b".to_string()));
        }
        other => assert!(false, "检测到环路失败：{other:?}"),
    }

    let mut missing_dep_spec = build_standard_job_spec();
    missing_dep_spec.stages[2]
        .dependencies
        .insert("ghost_track".to_string());
    let missing_res = RenderDagSchedule::build(&missing_dep_spec);
    assert!(matches!(
        missing_res,
        Err(RenderSpecError::MissingDependency { .. })
    ));
}

#[test]
fn chunk_partitioning_and_checkpoint_roundtrip_integrity() -> Result<(), String> {
    let spec = build_standard_job_spec();
    let chunks = spec
        .timeline
        .partition_chunks()
        .map_err(|e| e.to_string())?;
    assert_eq!(chunks.len(), 3);
    assert_eq!(chunks[0].core_frames(), 48_000);
    assert_eq!(chunks[0].pad_pre_frames, 0);
    assert_eq!(chunks[0].pad_post_frames, 1_024);
    assert_eq!(chunks[1].pad_pre_frames, 1_024);
    assert_eq!(chunks[1].pad_post_frames, 1_024);
    assert_eq!(chunks[2].pad_pre_frames, 1_024);
    assert_eq!(chunks[2].pad_post_frames, 0);

    let fp = spec.dag_fingerprint();
    let mut ledger = CheckpointLedger::new(spec.job_id.clone(), fp, 3);
    let payload_sum = fnv1a64_bytes(b"pcm-chunk-0-verified");
    let rec = ChunkCheckpointRecord::create(
        &spec.job_id,
        fp,
        "decode_drums".to_string(),
        0,
        48_000,
        384_000,
        payload_sum,
        1,
        42,
    );
    ledger.upsert(rec);

    let serialized = ledger.serialize();
    let restored = CheckpointLedger::deserialize(&serialized).map_err(|e| e.to_string())?;
    assert_eq!(restored, ledger);

    let tampered = serialized.replace("384000", "384001");
    let tamper_err = CheckpointLedger::deserialize(&tampered);
    assert!(matches!(
        tamper_err,
        Err(RenderSpecError::CheckpointCorrupted(_))
    ));
    Ok(())
}

#[test]
fn resume_after_interruption_skips_verified_and_invalidates_downstream() -> Result<(), String> {
    let spec = build_standard_job_spec();
    let (mut first_run, _) = OfflineRenderCoordinator::initialize(spec.clone(), 100_000_000)
        .map_err(|e| e.to_string())?;

    for stage in [
        "decode_drums",
        "decode_vocal",
        "mix_master_bus",
        "loudness_norm",
    ] {
        first_run.start_unit(stage, 0).map_err(|e| e.to_string())?;
        first_run
            .record_unit_success(
                stage,
                0,
                48_000,
                128_000,
                fnv1a64_bytes(stage.as_bytes()),
                30,
            )
            .map_err(|e| e.to_string())?;
    }
    first_run
        .start_unit("decode_drums", 1)
        .map_err(|e| e.to_string())?;
    first_run
        .record_unit_success("decode_drums", 1, 48_000, 128_000, fnv1a64_bytes(b"d1"), 25)
        .map_err(|e| e.to_string())?;
    first_run
        .start_unit("mix_master_bus", 1)
        .map_err(|e| e.to_string())?;
    first_run
        .record_unit_success(
            "mix_master_bus",
            1,
            48_000,
            128_000,
            fnv1a64_bytes(b"m1"),
            35,
        )
        .map_err(|e| e.to_string())?;

    let persisted_text = first_run.ledger().serialize();
    let persisted_ledger =
        CheckpointLedger::deserialize(&persisted_text).map_err(|e| e.to_string())?;

    let (mut resumed_run, _) =
        OfflineRenderCoordinator::initialize(spec, 100_000_000).map_err(|e| e.to_string())?;
    let resume_plan = resumed_run
        .plan_and_apply_resume(&persisted_ledger)
        .map_err(|e| e.to_string())?;

    assert!(resume_plan.skipped_verified.contains(&WorkUnitKey {
        stage_id: "loudness_norm".to_string(),
        chunk_index: 0,
    }));
    assert!(resume_plan.skipped_verified.contains(&WorkUnitKey {
        stage_id: "decode_drums".to_string(),
        chunk_index: 1,
    }));
    assert!(resume_plan.invalidated_downstream.contains(&WorkUnitKey {
        stage_id: "mix_master_bus".to_string(),
        chunk_index: 1,
    }));
    assert!(resume_plan.pending_execution.contains(&WorkUnitKey {
        stage_id: "mix_master_bus".to_string(),
        chunk_index: 1,
    }));
    assert_eq!(resumed_run.chunks().len(), 3);
    assert_eq!(resumed_run.schedule().layers.len(), 5);
    Ok(())
}

#[test]
fn retry_policy_backoff_and_terminal_failure_transition() -> Result<(), String> {
    let spec = build_standard_job_spec();
    let (mut coord, _) =
        OfflineRenderCoordinator::initialize(spec, 100_000_000).map_err(|e| e.to_string())?;

    assert_eq!(
        coord
            .start_unit("loudness_norm", 0)
            .map_err(|e| e.to_string())?,
        1
    );
    let state_1 = coord
        .record_unit_failure("loudness_norm", 0, 15, "临时缓冲区读取超时".to_string())
        .map_err(|e| e.to_string())?;
    assert_eq!(state_1, UnitExecutionState::FailedRetryable);
    let st1 = coord
        .unit_status("loudness_norm", 0)
        .ok_or_else(|| "缺少工作单元状态".to_string())?;
    assert_eq!(st1.next_backoff_ms, 100);

    assert_eq!(
        coord
            .start_unit("loudness_norm", 0)
            .map_err(|e| e.to_string())?,
        2
    );
    let state_2 = coord
        .record_unit_failure("loudness_norm", 0, 20, "磁盘写入持续超时".to_string())
        .map_err(|e| e.to_string())?;
    assert_eq!(state_2, UnitExecutionState::FailedTerminal);

    let restart_err = coord.start_unit("loudness_norm", 0);
    assert!(matches!(
        restart_err,
        Err(RenderSpecError::InvalidStateTransition(_))
    ));
    Ok(())
}

#[test]
fn disk_space_estimation_and_quota_enforcement() -> Result<(), String> {
    let spec = build_standard_job_spec();
    let estimate = DiskQuotaEstimate::compute(&spec).map_err(|e| e.to_string())?;

    assert!(
        estimate
            .per_format_bytes
            .contains_key(&ExportAudioFormat::Wav)
    );
    assert!(
        estimate
            .per_format_bytes
            .contains_key(&ExportAudioFormat::Flac)
    );
    assert!(
        estimate
            .per_format_bytes
            .contains_key(&ExportAudioFormat::Ogg)
    );
    assert!(
        estimate
            .per_format_bytes
            .contains_key(&ExportAudioFormat::Mp3)
    );
    assert!(estimate.total_required_bytes > estimate.staging_intermediate_bytes);

    let low_disk = estimate.total_required_bytes.saturating_sub(1);
    let err = OfflineRenderCoordinator::initialize(spec.clone(), low_disk);
    assert!(matches!(
        err,
        Err(RenderSpecError::InsufficientDiskSpace { .. })
    ));

    let ok_res = OfflineRenderCoordinator::initialize(spec, estimate.total_required_bytes);
    assert!(ok_res.is_ok());
    Ok(())
}

#[test]
fn cancel_cleanup_transaction_semantics_purge_and_pause() -> Result<(), String> {
    let spec = build_standard_job_spec();
    let (mut pause_coord, _) = OfflineRenderCoordinator::initialize(spec.clone(), 100_000_000)
        .map_err(|e| e.to_string())?;
    pause_coord.register_checkpoint_path("/tmp/job-master.ckpt".to_string());
    pause_coord.register_temp_artifact(TempArtifactEntry {
        temp_path: "/tmp/master.wav.part".to_string(),
        final_path: Some("/out/master.wav".to_string()),
        stage_id: "encode_wav".to_string(),
        chunk_index: 0,
        bytes: 512_000,
        committed: false,
    });
    pause_coord
        .start_unit("decode_drums", 0)
        .map_err(|e| e.to_string())?;
    let pause_manifest = pause_coord
        .cancel_and_cleanup(true)
        .map_err(|e| e.to_string())?;
    assert!(pause_manifest.preserve_checkpoints_for_resume);
    assert_eq!(pause_manifest.reclaimed_bytes, 512_000);
    assert_eq!(
        pause_manifest.preserved_checkpoint_paths,
        vec!["/tmp/job-master.ckpt".to_string()]
    );
    assert_eq!(
        pause_manifest.removed_temp_paths,
        vec!["/tmp/master.wav.part".to_string()]
    );
    assert!(matches!(
        pause_coord.start_unit("decode_vocal", 0),
        Err(RenderSpecError::JobCancelled(_))
    ));

    let (mut purge_coord, _) =
        OfflineRenderCoordinator::initialize(spec, 100_000_000).map_err(|e| e.to_string())?;
    purge_coord.register_checkpoint_path("/tmp/job-master.ckpt".to_string());
    purge_coord.register_temp_artifact(TempArtifactEntry {
        temp_path: "/tmp/master.mp3.part".to_string(),
        final_path: Some("/out/master.mp3".to_string()),
        stage_id: "encode_mp3".to_string(),
        chunk_index: 0,
        bytes: 120_000,
        committed: false,
    });
    let purge_manifest = purge_coord
        .cancel_and_cleanup(false)
        .map_err(|e| e.to_string())?;
    assert!(!purge_manifest.preserve_checkpoints_for_resume);
    assert!(purge_manifest.preserved_checkpoint_paths.is_empty());
    assert_eq!(purge_manifest.removed_temp_paths.len(), 2);
    Ok(())
}

#[test]
fn commit_all_outputs_and_progress_telemetry_accuracy() -> Result<(), String> {
    let spec = build_standard_job_spec();
    let (mut coord, _) = OfflineRenderCoordinator::initialize(spec.clone(), 100_000_000)
        .map_err(|e| e.to_string())?;
    coord.register_temp_artifact(TempArtifactEntry {
        temp_path: "/tmp/master.wav.part".to_string(),
        final_path: Some("/out/master.wav".to_string()),
        stage_id: "encode_wav".to_string(),
        chunk_index: 2,
        bytes: 800_000,
        committed: false,
    });

    assert!(matches!(
        coord.commit_all_outputs(),
        Err(RenderSpecError::InvalidStateTransition(_))
    ));

    let order = coord.schedule().topological_order.clone();
    for stage_id in &order {
        for chunk_idx in 0..3u32 {
            coord
                .start_unit(stage_id, chunk_idx)
                .map_err(|e| e.to_string())?;
            coord
                .record_unit_success(
                    stage_id,
                    chunk_idx,
                    48_000,
                    64_000,
                    fnv1a64_bytes(stage_id.as_bytes()),
                    20,
                )
                .map_err(|e| e.to_string())?;
        }
    }

    let telemetry = coord.telemetry();
    assert_eq!(telemetry.job_id, spec.job_id);
    assert_eq!(telemetry.total_units, 27);
    assert_eq!(telemetry.completed_units, 27);
    assert_eq!(telemetry.progress_basis_points, 10_000);
    assert_eq!(telemetry.estimated_remaining_ms, 0);
    assert_eq!(telemetry.total_elapsed_ms, 540);
    let wav_stage = telemetry
        .per_stage
        .get("encode_wav")
        .ok_or_else(|| "缺少编码阶段遥测".to_string())?;
    assert_eq!(wav_stage.avg_unit_ms, 20);
    assert_eq!(wav_stage.bytes_written, 192_000);

    let committed = coord.commit_all_outputs().map_err(|e| e.to_string())?;
    assert_eq!(committed, vec!["/out/master.wav".to_string()]);
    assert!(matches!(
        coord.cancel_and_cleanup(false),
        Err(RenderSpecError::InvalidStateTransition(_))
    ));
    Ok(())
}

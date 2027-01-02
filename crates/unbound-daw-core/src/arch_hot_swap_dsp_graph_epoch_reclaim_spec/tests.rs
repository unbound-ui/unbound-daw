use super::{
    AlignmentPolicy, AudioReaderId, CrossfadeCurve, CrossfadeWindowSpec, DspEdgeSpec,
    DspGraphBlueprint, DspGraphHotSwapEngine, DspNodeId, DspNodeKind, DspNodeSpec, EpochId,
    GraphVersion, HotSwapConfig, HotSwapPhase, HotSwapSpecError, ReclaimDisposition, RetireReason,
    compile_blueprint, validate_crossfade_alignment,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

fn default_config() -> HotSwapConfig {
    HotSwapConfig {
        grace_period_epochs: 2,
        max_readers: 4,
        retire_high_watermark_bytes: 8192,
    }
}

fn sample_blueprint(
    sample_rate_hz: u32,
    extra_latency: u32,
    mem_scale: usize,
) -> DspGraphBlueprint {
    DspGraphBlueprint {
        sample_rate_hz,
        max_block_size: 512,
        nodes: vec![
            DspNodeSpec {
                id: DspNodeId(1),
                kind: DspNodeKind::AudioInput,
                latency_samples: 0,
                memory_bytes: 1024 * mem_scale,
            },
            DspNodeSpec {
                id: DspNodeId(2),
                kind: DspNodeKind::Filter,
                latency_samples: 32 + extra_latency,
                memory_bytes: 2048 * mem_scale,
            },
            DspNodeSpec {
                id: DspNodeId(3),
                kind: DspNodeKind::Gain,
                latency_samples: 8,
                memory_bytes: 512 * mem_scale,
            },
            DspNodeSpec {
                id: DspNodeId(4),
                kind: DspNodeKind::AudioOutput,
                latency_samples: 0,
                memory_bytes: 1024 * mem_scale,
            },
        ],
        edges: vec![
            DspEdgeSpec {
                from: DspNodeId(1),
                to: DspNodeId(2),
            },
            DspEdgeSpec {
                from: DspNodeId(2),
                to: DspNodeId(3),
            },
            DspEdgeSpec {
                from: DspNodeId(3),
                to: DspNodeId(4),
            },
        ],
    }
}

fn assert_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "操作意外失败: {err}");
            loop {}
        }
    }
}

fn assert_err<T, E>(res: Result<T, E>) -> E {
    match res {
        Ok(_) => {
            assert!(false, "本应返回错误但实际成功");
            loop {}
        }
        Err(err) => err,
    }
}

#[test]
fn compile_blueprint_computes_deterministic_order_and_latency() {
    let bp = DspGraphBlueprint {
        sample_rate_hz: 48_000,
        max_block_size: 256,
        nodes: vec![
            DspNodeSpec {
                id: DspNodeId(10),
                kind: DspNodeKind::AudioInput,
                latency_samples: 0,
                memory_bytes: 256,
            },
            DspNodeSpec {
                id: DspNodeId(20),
                kind: DspNodeKind::Delay,
                latency_samples: 64,
                memory_bytes: 1024,
            },
            DspNodeSpec {
                id: DspNodeId(30),
                kind: DspNodeKind::Dynamics,
                latency_samples: 16,
                memory_bytes: 512,
            },
            DspNodeSpec {
                id: DspNodeId(40),
                kind: DspNodeKind::Mixer,
                latency_samples: 4,
                memory_bytes: 512,
            },
            DspNodeSpec {
                id: DspNodeId(50),
                kind: DspNodeKind::BusSend,
                latency_samples: 2,
                memory_bytes: 256,
            },
        ],
        edges: vec![
            DspEdgeSpec {
                from: DspNodeId(10),
                to: DspNodeId(20),
            },
            DspEdgeSpec {
                from: DspNodeId(10),
                to: DspNodeId(30),
            },
            DspEdgeSpec {
                from: DspNodeId(20),
                to: DspNodeId(40),
            },
            DspEdgeSpec {
                from: DspNodeId(30),
                to: DspNodeId(40),
            },
            DspEdgeSpec {
                from: DspNodeId(40),
                to: DspNodeId(50),
            },
        ],
    };

    let compiled = assert_ok(compile_blueprint(GraphVersion(7), &bp));
    assert_eq!(compiled.version, GraphVersion(7));
    assert_eq!(
        compiled.execution_order,
        vec![
            DspNodeId(10),
            DspNodeId(20),
            DspNodeId(30),
            DspNodeId(40),
            DspNodeId(50),
        ]
    );
    assert_eq!(compiled.total_latency_samples, 70);
    assert_eq!(compiled.memory_bytes, 2560);
    assert_eq!(compiled.node_count, 5);
}

#[test]
fn compile_blueprint_rejects_cycles_and_invalid_inputs() {
    let cyclic = DspGraphBlueprint {
        sample_rate_hz: 48_000,
        max_block_size: 256,
        nodes: vec![
            DspNodeSpec {
                id: DspNodeId(1),
                kind: DspNodeKind::Gain,
                latency_samples: 0,
                memory_bytes: 64,
            },
            DspNodeSpec {
                id: DspNodeId(2),
                kind: DspNodeKind::Filter,
                latency_samples: 0,
                memory_bytes: 64,
            },
        ],
        edges: vec![
            DspEdgeSpec {
                from: DspNodeId(1),
                to: DspNodeId(2),
            },
            DspEdgeSpec {
                from: DspNodeId(2),
                to: DspNodeId(1),
            },
        ],
    };
    let err = assert_err(compile_blueprint(GraphVersion(1), &cyclic));
    assert!(matches!(err, HotSwapSpecError::CyclicGraphDetected { .. }));
    assert!(err.to_string().contains("环路"));

    let zero_ver_err = assert_err(compile_blueprint(
        GraphVersion(0),
        &sample_blueprint(48_000, 0, 1),
    ));
    assert!(zero_ver_err.to_string().contains("版本号"));

    let empty_nodes = DspGraphBlueprint {
        sample_rate_hz: 48_000,
        max_block_size: 256,
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    let empty_err = assert_err(compile_blueprint(GraphVersion(1), &empty_nodes));
    assert!(empty_err.to_string().contains("不能为空"));
}

#[test]
fn config_validation_rejects_zero_parameters() {
    let bp = sample_blueprint(48_000, 0, 1);
    let bad_grace = HotSwapConfig {
        grace_period_epochs: 0,
        max_readers: 2,
        retire_high_watermark_bytes: 1024,
    };
    let err = assert_err(DspGraphHotSwapEngine::new(&bp, bad_grace));
    assert!(err.to_string().contains("宽限期"));

    let bad_readers = HotSwapConfig {
        grace_period_epochs: 1,
        max_readers: 0,
        retire_high_watermark_bytes: 1024,
    };
    assert!(DspGraphHotSwapEngine::new(&bp, bad_readers).is_err());

    let bad_watermark = HotSwapConfig {
        grace_period_epochs: 1,
        max_readers: 2,
        retire_high_watermark_bytes: 0,
    };
    assert!(DspGraphHotSwapEngine::new(&bp, bad_watermark).is_err());
}

#[test]
fn lock_free_publish_and_epoch_grace_period_reclamation() {
    let bp1 = sample_blueprint(48_000, 0, 1);
    let bp2 = sample_blueprint(48_000, 0, 2);
    let mut engine = assert_ok(DspGraphHotSwapEngine::new(&bp1, default_config()));

    let r1 = AudioReaderId(101);
    let r2 = AudioReaderId(102);
    assert_ok(engine.register_audio_reader(r1));
    assert_ok(engine.register_audio_reader(r2));

    let snap1 = assert_ok(engine.pin_audio_reader(r1));
    assert_eq!(snap1.active_version, GraphVersion(1));
    assert_eq!(snap1.observed_epoch, EpochId(1));
    assert_eq!(snap1.crossfade_outgoing, None);

    let v2 = assert_ok(engine.begin_background_compile());
    assert_eq!(v2, GraphVersion(2));
    assert_eq!(engine.phase(), HotSwapPhase::Compiling);

    let compiled_v2 = assert_ok(engine.stage_compiled_blueprint(v2, &bp2));
    assert_eq!(compiled_v2.version, GraphVersion(2));
    assert_eq!(engine.phase(), HotSwapPhase::Staged);

    let (pub_ver, pub_epoch) = assert_ok(engine.publish_staged_immediate());
    assert_eq!(pub_ver, GraphVersion(2));
    assert_eq!(pub_epoch, EpochId(2));
    assert_eq!(engine.active_version(), GraphVersion(2));
    assert_eq!(engine.phase(), HotSwapPhase::Idle);
    assert_eq!(engine.retired_pending_count(), 1);

    let snap2 = assert_ok(engine.pin_audio_reader(r2));
    assert_eq!(snap2.active_version, GraphVersion(2));
    assert_eq!(snap2.observed_epoch, EpochId(2));

    let eval_early = engine.evaluate_reclaim_eligibility();
    assert!(eval_early.reclaimed_versions.is_empty());
    assert_eq!(eval_early.pending_versions, vec![GraphVersion(1)]);
    assert_eq!(eval_early.blocking_readers, vec![r1, r2]);
    assert_eq!(eval_early.min_pinned_epoch, Some(EpochId(1)));
    assert_eq!(eval_early.active_reader_count, 2);

    let _ = engine.advance_epoch();
    let _ = engine.advance_epoch();
    let blocked_by_r1 = engine.reclaim_eligible_graphs();
    assert!(blocked_by_r1.reclaimed_versions.is_empty());
    assert_eq!(blocked_by_r1.blocking_readers, vec![r1, r2]);

    assert_ok(engine.unpin_audio_reader(r1));
    assert_ok(engine.unpin_audio_reader(r2));

    let reclaimed = engine.reclaim_eligible_graphs();
    assert_eq!(reclaimed.reclaimed_versions, vec![GraphVersion(1)]);
    assert_eq!(reclaimed.reclaimed_bytes, 4608);
    assert_eq!(engine.retired_pending_count(), 0);
    assert_eq!(engine.reclaimed_count(), 1);
    assert_eq!(engine.live_graph_count(), 1);

    let rec = match engine.retired_record(GraphVersion(1)) {
        Some(item) => item,
        None => {
            assert!(false, "已回收记录应当可查询");
            return;
        }
    };
    assert_eq!(rec.reason, RetireReason::ReplacedByPublish);
    assert_eq!(rec.disposition, ReclaimDisposition::Reclaimed);

    assert_ok(engine.unregister_audio_reader(r1));
    assert_ok(engine.unregister_audio_reader(r2));
}

#[test]
fn crossfade_alignment_validation_and_reclaim_protection() {
    let bp1 = sample_blueprint(48_000, 0, 1);
    let bp2 = sample_blueprint(48_000, 16, 1);
    let mut engine = assert_ok(DspGraphHotSwapEngine::new(&bp1, default_config()));

    let v2 = assert_ok(engine.begin_background_compile());
    let _ = assert_ok(engine.stage_compiled_blueprint(v2, &bp2));

    let misaligned_spec = CrossfadeWindowSpec {
        window_samples: 300,
        sample_rate_hz: 48_000,
        block_size_samples: 128,
        start_sample_offset: 64,
        curve: CrossfadeCurve::EqualPowerCosine,
        alignment_policy: AlignmentPolicy::BlockBoundaryAligned,
        max_latency_delta_samples: 32,
    };
    let align_err = assert_err(engine.publish_staged_with_crossfade(misaligned_spec));
    assert!(matches!(
        align_err,
        HotSwapSpecError::CrossfadeAlignmentViolation(_)
    ));
    assert_eq!(engine.phase(), HotSwapPhase::Staged);

    let high_latency_spec = CrossfadeWindowSpec {
        window_samples: 256,
        sample_rate_hz: 48_000,
        block_size_samples: 128,
        start_sample_offset: 256,
        curve: CrossfadeCurve::EqualPowerCosine,
        alignment_policy: AlignmentPolicy::BlockBoundaryAligned,
        max_latency_delta_samples: 8,
    };
    let latency_err = assert_err(engine.publish_staged_with_crossfade(high_latency_spec));
    assert!(latency_err.to_string().contains("延迟差"));

    let valid_spec = CrossfadeWindowSpec {
        window_samples: 256,
        sample_rate_hz: 48_000,
        block_size_samples: 128,
        start_sample_offset: 256,
        curve: CrossfadeCurve::EqualPowerCosine,
        alignment_policy: AlignmentPolicy::BlockBoundaryAligned,
        max_latency_delta_samples: 32,
    };
    let report = assert_ok(engine.publish_staged_with_crossfade(valid_spec));
    assert!(report.is_block_aligned);
    assert_eq!(report.total_blocks, 2);
    assert_eq!(report.latency_delta_samples, 16);
    assert_eq!(engine.phase(), HotSwapPhase::Crossfading);

    let reader = AudioReaderId(7);
    assert_ok(engine.register_audio_reader(reader));
    let snap = assert_ok(engine.pin_audio_reader(reader));
    assert_eq!(snap.active_version, GraphVersion(2));
    assert_eq!(snap.crossfade_outgoing, Some(GraphVersion(1)));
    assert_ok(engine.unpin_audio_reader(reader));

    let rollback_blocked = assert_err(engine.rollback_to_previous());
    assert!(matches!(
        rollback_blocked,
        HotSwapSpecError::CrossfadeInProgress { .. }
    ));

    let bad_step = assert_err(engine.advance_crossfade_block(64));
    assert!(bad_step.to_string().contains("块边界对齐"));

    let (mid_gains, done1) = assert_ok(engine.advance_crossfade_block(128));
    assert!(!done1);
    let power_sum = mid_gains.outgoing_gain.powi(2) + mid_gains.incoming_gain.powi(2);
    assert!((power_sum - 1.0).abs() < 1e-9);
    assert!((mid_gains.normalized_progress - 0.5).abs() < 1e-9);

    let active_cf = match engine.active_crossfade() {
        Some(cf) => cf,
        None => {
            assert!(false, "交叉淡变应仍处于进行中");
            return;
        }
    };
    assert_eq!(active_cf.elapsed_samples(), 128);
    assert_eq!(active_cf.incoming_version(), GraphVersion(2));

    let (end_gains, done2) = assert_ok(engine.advance_crossfade_block(128));
    assert!(done2);
    assert!(end_gains.outgoing_gain.abs() < 1e-9);
    assert!((end_gains.incoming_gain - 1.0).abs() < 1e-9);
    assert_eq!(engine.phase(), HotSwapPhase::Idle);
    assert_eq!(engine.retired_pending_count(), 1);

    let _ = engine.advance_epoch();
    let _ = engine.advance_epoch();
    let audit = engine.reclaim_eligible_graphs();
    assert_eq!(audit.reclaimed_versions, vec![GraphVersion(1)]);
}

#[test]
fn crossfade_curves_linear_and_smoothstep_and_sample_exact() {
    let g1 = assert_ok(compile_blueprint(
        GraphVersion(1),
        &sample_blueprint(48_000, 0, 1),
    ));
    let g2 = assert_ok(compile_blueprint(
        GraphVersion(2),
        &sample_blueprint(48_000, 0, 1),
    ));

    let exact_spec = CrossfadeWindowSpec {
        window_samples: 100,
        sample_rate_hz: 48_000,
        block_size_samples: 64,
        start_sample_offset: 13,
        curve: CrossfadeCurve::Linear,
        alignment_policy: AlignmentPolicy::SampleExact,
        max_latency_delta_samples: 0,
    };
    let report = assert_ok(validate_crossfade_alignment(&exact_spec, &g1, &g2));
    assert!(!report.is_block_aligned);
    assert_eq!(report.total_blocks, 2);

    let mut engine = assert_ok(DspGraphHotSwapEngine::new(
        &sample_blueprint(48_000, 0, 1),
        default_config(),
    ));
    let v2 = assert_ok(engine.begin_background_compile());
    let _ = assert_ok(engine.stage_compiled_blueprint(v2, &sample_blueprint(48_000, 0, 1)));
    let _ = assert_ok(engine.publish_staged_with_crossfade(exact_spec));

    let (g_half, done_half) = assert_ok(engine.advance_crossfade_block(50));
    assert!(!done_half);
    assert!((g_half.outgoing_gain + g_half.incoming_gain - 1.0).abs() < 1e-9);
    assert!((g_half.incoming_gain - 0.5).abs() < 1e-9);
    let (_, done_end) = assert_ok(engine.advance_crossfade_block(50));
    assert!(done_end);

    let v3 = assert_ok(engine.begin_background_compile());
    let _ = assert_ok(engine.stage_compiled_blueprint(v3, &sample_blueprint(48_000, 0, 1)));
    let smooth_spec = CrossfadeWindowSpec {
        window_samples: 256,
        sample_rate_hz: 48_000,
        block_size_samples: 64,
        start_sample_offset: 0,
        curve: CrossfadeCurve::Smoothstep,
        alignment_policy: AlignmentPolicy::BlockBoundaryAligned,
        max_latency_delta_samples: 0,
    };
    let _ = assert_ok(engine.publish_staged_with_crossfade(smooth_spec));
    let (s1, _) = assert_ok(engine.advance_crossfade_block(64));
    assert!((s1.incoming_gain - 0.15625).abs() < 1e-9);
    assert!((s1.outgoing_gain - 0.84375).abs() < 1e-9);
}

#[test]
fn abort_staging_rollback_and_watermark_pressure() {
    let bp1 = sample_blueprint(48_000, 0, 1);
    let bp2 = sample_blueprint(48_000, 0, 2);
    let mut engine = assert_ok(DspGraphHotSwapEngine::new(&bp1, default_config()));

    let v2 = assert_ok(engine.begin_background_compile());
    let cancelled = assert_ok(engine.abort_staging());
    assert_eq!(cancelled, Some(v2));
    assert_eq!(engine.phase(), HotSwapPhase::Idle);

    let v3 = assert_ok(engine.begin_background_compile());
    let sr_err = assert_err(engine.stage_compiled_blueprint(v3, &sample_blueprint(96_000, 0, 1)));
    assert!(matches!(
        sr_err,
        HotSwapSpecError::SampleRateMismatch { .. }
    ));

    let _ = assert_ok(engine.stage_compiled_blueprint(v3, &bp2));
    let discarded = assert_ok(engine.abort_staging());
    assert_eq!(discarded, Some(v3));
    assert!(engine.retire_queue_pressure_exceeded());

    let v4 = assert_ok(engine.begin_background_compile());
    let _ = assert_ok(engine.stage_compiled_blueprint(v4, &bp2));
    let _ = assert_ok(engine.publish_staged_immediate());
    assert_eq!(engine.active_version(), v4);

    let (rolled_ver, _) = assert_ok(engine.rollback_to_previous());
    assert_eq!(rolled_ver, GraphVersion(1));
    assert_eq!(engine.active_version(), GraphVersion(1));

    let second_rb = assert_err(engine.rollback_to_previous());
    assert!(matches!(second_rb, HotSwapSpecError::RollbackUnavailable));
}

#[test]
fn reader_lifecycle_and_multithreaded_lock_free_visibility() {
    let bp1 = sample_blueprint(48_000, 0, 1);
    let bp2 = sample_blueprint(48_000, 0, 1);
    let config = HotSwapConfig {
        grace_period_epochs: 1,
        max_readers: 2,
        retire_high_watermark_bytes: 16_384,
    };
    let mut engine = assert_ok(DspGraphHotSwapEngine::new(&bp1, config));

    let r1 = AudioReaderId(1);
    let r2 = AudioReaderId(2);
    let r3 = AudioReaderId(3);
    assert_ok(engine.register_audio_reader(r1));
    assert_ok(engine.register_audio_reader(r2));
    let cap_err = assert_err(engine.register_audio_reader(r3));
    assert!(matches!(
        cap_err,
        HotSwapSpecError::ReaderSlotCapacityExceeded { capacity: 2 }
    ));

    let dup_err = assert_err(engine.register_audio_reader(r1));
    assert!(matches!(
        dup_err,
        HotSwapSpecError::ReaderAlreadyRegistered(_)
    ));

    let handle = engine.reader_handle();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let observed_v2_count = Arc::new(AtomicUsize::new(0));
    let stop_clone = Arc::clone(&stop_flag);
    let count_clone = Arc::clone(&observed_v2_count);

    let audio_thread = thread::spawn(move || {
        let mut last_ver = GraphVersion(0);
        let mut last_epoch = EpochId(0);
        while !stop_clone.load(Ordering::Acquire) {
            let snap = match handle.pin_and_read_active(r1) {
                Ok(s) => s,
                Err(_) => break,
            };
            assert!(snap.active_version >= last_ver);
            assert!(snap.observed_epoch >= last_epoch);
            last_ver = snap.active_version;
            last_epoch = snap.observed_epoch;
            if snap.active_version == GraphVersion(2) {
                count_clone.fetch_add(1, Ordering::Relaxed);
            }
            let _ = handle.unpin(r1);
        }
        (handle.active_version(), handle.global_epoch())
    });

    let v2 = assert_ok(engine.begin_background_compile());
    let _ = assert_ok(engine.stage_compiled_blueprint(v2, &bp2));
    let _ = assert_ok(engine.publish_staged_immediate());

    for _ in 0..8 {
        let _ = engine.advance_epoch();
        thread::yield_now();
    }

    stop_flag.store(true, Ordering::Release);
    let (final_ver, final_epoch) = match audio_thread.join() {
        Ok(res) => res,
        Err(_) => {
            assert!(false, "音频线程执行异常");
            return;
        }
    };
    assert_eq!(final_ver, GraphVersion(2));
    assert!(final_epoch.0 >= 2);
    let _seen_v2 = observed_v2_count.load(Ordering::Relaxed);

    let audit = engine.reclaim_eligible_graphs();
    assert_eq!(audit.reclaimed_versions, vec![GraphVersion(1)]);
}

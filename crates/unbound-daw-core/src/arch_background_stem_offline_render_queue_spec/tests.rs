use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn must_ok<T, E: core::fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    match res {
        Ok(v) => Ok(v),
        Err(e) => Err(format!("预期成功但返回错误：{}", e)),
    }
}

fn must_some<T>(opt: Option<T>, label: &str) -> Result<T, String> {
    match opt {
        Some(v) => Ok(v),
        None => Err(format!("预期存在值但为空：{}", label)),
    }
}

fn make_spec(
    task_id: u64,
    stem_name: &str,
    priority: RenderPriority,
    total_frames: u64,
    chunk_frames: u64,
) -> RenderTaskSpec {
    let mut custom_tags = BTreeMap::new();
    custom_tags.insert("mix".to_string(), "final".to_string());
    RenderTaskSpec {
        task_id,
        project_name: "Symphony_2027".to_string(),
        stem_name: stem_name.to_string(),
        stem_index: task_id as u32,
        category: StemCategory::AudioTrack,
        sample_rate_hz: 48_000,
        channels: ChannelLayout::Stereo,
        format: AudioContainerFormat::WavPcm24,
        start_frame: 0,
        end_frame: total_frames,
        chunk_frames,
        priority,
        allow_preempt: true,
        tail_policy: TailPolicy::FixedTailMs(1_000),
        target_dir: "/renders/project_a".to_string(),
        naming_template: "{project}_{index:02}_{stem}_{sr}_{bit}.{ext}".to_string(),
        date_stamp: "20270101".to_string(),
        custom_tags,
        dependencies: BTreeSet::new(),
        estimated_cpu_weight: 250,
    }
}

fn make_volume(
    mount: &str,
    total: u64,
    available: u64,
    min_headroom: u64,
    warn: u64,
) -> DiskVolumeState {
    DiskVolumeState {
        mount_point: mount.to_string(),
        total_bytes: total,
        available_bytes: available,
        reserved_by_queue_bytes: 0,
        min_free_headroom_bytes: min_headroom,
        warning_free_bytes: warn,
        write_bandwidth_bytes_per_sec: 500_000_000,
        is_read_only: false,
    }
}

#[test]
fn test_spec_validation_enums_and_fingerprint_determinism() -> Result<(), String> {
    let spec = make_spec(1, "LeadVocal", RenderPriority::High, 480_000, 120_000);
    must_ok(spec.validate())?;
    assert_eq!(spec.total_frames(), 480_000);
    assert_eq!(spec.total_chunks(), 4);
    assert_eq!(spec.max_tail_frames(), 48_000);
    assert!(spec.estimate_output_bytes() > 3_000_000);

    let fp1 = spec.fingerprint();
    let fp2 = spec.fingerprint();
    assert_eq!(fp1, fp2);

    let mut modified = spec.clone();
    modified.sample_rate_hz = 96_000;
    assert_ne!(fp1, modified.fingerprint());

    let mut bad_id = spec.clone();
    bad_id.task_id = 0;
    assert!(matches!(
        bad_id.validate(),
        Err(RenderQueueError::InvalidTaskSpec(_))
    ));

    let mut bad_sr = spec.clone();
    bad_sr.sample_rate_hz = 1_000;
    assert!(matches!(
        bad_sr.validate(),
        Err(RenderQueueError::InvalidTaskSpec(_))
    ));

    let mut bad_range = spec.clone();
    bad_range.end_frame = 0;
    assert!(matches!(
        bad_range.validate(),
        Err(RenderQueueError::InvalidTaskSpec(_))
    ));

    let mut bad_chunk = spec.clone();
    bad_chunk.chunk_frames = 64;
    assert!(matches!(
        bad_chunk.validate(),
        Err(RenderQueueError::InvalidTaskSpec(_))
    ));

    let mut bad_weight = spec.clone();
    bad_weight.estimated_cpu_weight = 0;
    assert!(matches!(
        bad_weight.validate(),
        Err(RenderQueueError::InvalidTaskSpec(_))
    ));

    let mut self_dep = spec.clone();
    self_dep.dependencies.insert(1);
    assert!(matches!(
        self_dep.validate(),
        Err(RenderQueueError::DependencyCycle { .. })
    ));

    let bad_tail = TailPolicy::SilenceThreshold {
        threshold_db_tenths: -50,
        hold_ms: 500,
        max_tail_ms: 2_000,
    };
    assert!(bad_tail.validate().is_err());

    let ok_tail = TailPolicy::SilenceThreshold {
        threshold_db_tenths: -600,
        hold_ms: 500,
        max_tail_ms: 4_000,
    };
    must_ok(ok_tail.validate())?;
    assert_eq!(ok_tail.max_tail_ms(), 4_000);

    for p in [
        RenderPriority::Background,
        RenderPriority::Normal,
        RenderPriority::High,
        RenderPriority::UrgentDelivery,
        RenderPriority::CriticalMaster,
    ] {
        assert_eq!(RenderPriority::from_level(p.level()), p);
        assert!(!p.label_zh().is_empty());
        assert!(!p.token_name().is_empty());
    }
    assert_eq!(RenderPriority::Background.boost_by(2), RenderPriority::High);
    assert_eq!(
        RenderPriority::UrgentDelivery.boost_by(5),
        RenderPriority::CriticalMaster
    );

    for cat in [
        StemCategory::Master,
        StemCategory::SubmixBus,
        StemCategory::AudioTrack,
        StemCategory::InstrumentTrack,
        StemCategory::AuxReturn,
        StemCategory::ClickGuide,
    ] {
        assert!(!cat.label_zh().is_empty());
        assert!(!cat.token_name().is_empty());
    }

    for fmt_kind in [
        AudioContainerFormat::WavPcm16,
        AudioContainerFormat::WavPcm24,
        AudioContainerFormat::WavFloat32,
        AudioContainerFormat::Flac24,
        AudioContainerFormat::Aiff24,
        AudioContainerFormat::OggVorbis,
    ] {
        assert!(!fmt_kind.extension().is_empty());
        assert!(fmt_kind.bytes_per_sample() >= 1);
        assert!(fmt_kind.bit_depth() >= 16);
        assert!(fmt_kind.header_overhead_bytes() >= 4_096);
        assert!(fmt_kind.size_ratio_permille() > 0);
    }

    for ch in [
        ChannelLayout::Mono,
        ChannelLayout::Stereo,
        ChannelLayout::Lcr,
        ChannelLayout::Quad,
        ChannelLayout::Surround51,
        ChannelLayout::Surround71,
    ] {
        assert!(ch.channel_count() >= 1);
        assert!(!ch.token_name().is_empty());
    }

    let h = Fnv1a64::default();
    assert_ne!(h.finish(), 0);
    Ok(())
}

#[test]
fn test_naming_template_expansion_sanitization_and_collisions() -> Result<(), String> {
    let mut reg = must_ok(NamingRegistry::new(NamingSanitizePolicy::standard()))?;
    assert_eq!(reg.policy().max_filename_len, 180);

    let mut s1 = make_spec(10, "Kick:Top/Room?", RenderPriority::Normal, 96_000, 48_000);
    s1.naming_template =
        "{project}_{index:03}_{category}_{stem}_{ch}_{priority}_{date}_{tag:mix}".to_string();
    let p1 = must_ok(reg.reserve_unique_path(&s1))?;
    assert!(p1.ends_with("Symphony_2027_010_audio_Kick_Top_Room_stereo_normal_20270101_final.wav"));
    assert_eq!(reg.path_for_task(10), Some(p1.as_str()));
    assert_eq!(reg.occupied_count(), 1);

    let mut s2 = s1.clone();
    s2.task_id = 11;
    s2.stem_index = 10;
    let p2 = must_ok(reg.reserve_unique_path(&s2))?;
    assert!(p2.ends_with("_02.wav"));
    assert_ne!(p1.to_ascii_lowercase(), p2.to_ascii_lowercase());

    let mut reserved_spec = make_spec(12, "CON", RenderPriority::Normal, 96_000, 48_000);
    reserved_spec.naming_template = "{stem}".to_string();
    let reserved_path = must_ok(reg.reserve_unique_path(&reserved_spec))?;
    assert!(reserved_path.ends_with("/_CON.wav"));

    let mut bad_tpl = s1.clone();
    bad_tpl.task_id = 13;
    bad_tpl.naming_template = "{project}_{unknown_key}".to_string();
    assert!(matches!(
        reg.render_base_filename(&bad_tpl),
        Err(RenderQueueError::InvalidNamingTemplate(_))
    ));

    bad_tpl.naming_template = "{project}_{unclosed".to_string();
    assert!(matches!(
        reg.render_base_filename(&bad_tpl),
        Err(RenderQueueError::InvalidNamingTemplate(_))
    ));

    bad_tpl.naming_template = "bad}brace".to_string();
    assert!(matches!(
        reg.render_base_filename(&bad_tpl),
        Err(RenderQueueError::InvalidNamingTemplate(_))
    ));

    let released = reg.release_task_path(10);
    assert_eq!(released, Some(p1));
    assert_eq!(reg.occupied_count(), 2);

    let mut strict_policy = NamingSanitizePolicy::standard();
    strict_policy.collision_strategy = NamingCollisionStrategy::RejectOnCollision;
    let mut strict_reg = must_ok(NamingRegistry::new(strict_policy))?;
    let a = make_spec(20, "Bass", RenderPriority::Normal, 96_000, 48_000);
    let mut b = a.clone();
    b.task_id = 21;
    b.stem_index = 20;
    must_ok(strict_reg.reserve_unique_path(&a))?;
    assert!(matches!(
        strict_reg.reserve_unique_path(&b),
        Err(RenderQueueError::NamingCollision {
            existing_task_id: 20,
            ..
        })
    ));

    let mut tid_policy = NamingSanitizePolicy::standard();
    tid_policy.collision_strategy = NamingCollisionStrategy::AppendTaskId;
    let mut tid_reg = must_ok(NamingRegistry::new(tid_policy))?;
    must_ok(tid_reg.reserve_unique_path(&a))?;
    let b_path = must_ok(tid_reg.reserve_unique_path(&b))?;
    assert!(b_path.ends_with("_t21.wav"));
    Ok(())
}

#[test]
fn test_priority_preemption_protection_and_anti_starvation_aging() -> Result<(), String> {
    let mut pre_policy = PreemptionPolicy::standard();
    pre_policy.max_concurrent_workers = 1;
    pre_policy.min_priority_gap = 1;
    pre_policy.protect_near_completion_permille = 800;
    pre_policy.max_preempts_per_task = 2;
    pre_policy.aging_interval_ticks = 5;
    pre_policy.aging_boost_max_levels = 2;

    let mut engine = must_ok(BackgroundStemRenderQueueEngine::new(
        pre_policy,
        RetryPolicy::standard(),
        NamingSanitizePolicy::standard(),
    ))?;
    must_ok(engine.register_disk_volume(make_volume(
        "/renders",
        50_000_000_000,
        40_000_000_000,
        1_000_000_000,
        5_000_000_000,
    )))?;

    let low = make_spec(
        1,
        "PadAmbience",
        RenderPriority::Background,
        480_000,
        120_000,
    );
    must_ok(engine.enqueue_task(low, 1_000))?;
    let d1 = must_ok(engine.schedule_next(1_010))?;
    assert!(matches!(
        d1,
        ScheduleDecision::Dispatched {
            task_id: 1,
            worker_slot: 0,
            ..
        }
    ));

    let done = must_ok(engine.commit_chunk(1, 0, 720_000, 0x1111_2222, 1_500))?;
    assert!(!done);

    let urgent = make_spec(
        2,
        "MasterMix",
        RenderPriority::UrgentDelivery,
        240_000,
        120_000,
    );
    must_ok(engine.enqueue_task(urgent, 1_600))?;
    let d2 = must_ok(engine.schedule_next(1_610))?;
    assert!(matches!(
        d2,
        ScheduleDecision::PreemptedAndDispatched {
            victim_task_id: 1,
            incoming_task_id: 2,
            worker_slot: 0,
            victim_saved_progress_permille: 250,
            incoming_next_chunk_index: 0,
            ..
        }
    ));

    let t1 = must_some(engine.task(1), "任务1")?;
    assert_eq!(t1.state, TaskLifecycleState::Preempted);
    assert_eq!(t1.preempt_count, 1);

    assert!(!must_ok(engine.commit_chunk(
        2,
        0,
        720_000,
        0xaaaa_0001,
        2_000
    ))?);
    assert!(must_ok(engine.commit_chunk(
        2,
        1,
        720_000,
        0xaaaa_0002,
        2_500
    ))?);
    assert_eq!(
        must_some(engine.task(2), "任务2")?.state,
        TaskLifecycleState::Completed
    );

    engine.advance_aging_ticks(10);
    let t1_aged = must_some(engine.task(1), "任务1老化")?;
    assert_eq!(t1_aged.effective_priority, RenderPriority::High);

    let d3 = must_ok(engine.schedule_next(2_600))?;
    assert!(matches!(
        d3,
        ScheduleDecision::Dispatched {
            task_id: 1,
            next_chunk_index: 1,
            ..
        }
    ));

    must_ok(engine.commit_chunk(1, 1, 720_000, 0x1111_2223, 2_700))?;
    must_ok(engine.commit_chunk(1, 2, 720_000, 0x1111_2224, 2_800))?;
    must_ok(engine.commit_chunk(1, 3, 720_000, 0x1111_2225, 2_900))?;
    assert_eq!(
        must_some(engine.task(1), "任务1完成")?.state,
        TaskLifecycleState::Completed
    );

    let near_done = make_spec(3, "StringsBus", RenderPriority::Normal, 500_000, 100_000);
    must_ok(engine.enqueue_task(near_done, 3_000))?;
    must_ok(engine.schedule_next(3_010))?;
    for c in 0..4 {
        must_ok(engine.commit_chunk(3, c, 600_000, 0x5555_0001 + u64::from(c), 3_100))?;
    }
    let crit = make_spec(
        4,
        "CriticalMaster",
        RenderPriority::CriticalMaster,
        200_000,
        100_000,
    );
    must_ok(engine.enqueue_task(crit, 3_200))?;
    let d4 = must_ok(engine.schedule_next(3_210))?;
    assert!(matches!(d4, ScheduleDecision::NoRunnableTask { .. }));
    Ok(())
}

#[test]
fn test_checkpoint_manifest_integrity_and_chunk_resume_audit() -> Result<(), String> {
    let mut engine = must_ok(BackgroundStemRenderQueueEngine::new(
        PreemptionPolicy::standard(),
        RetryPolicy::standard(),
        NamingSanitizePolicy::standard(),
    ))?;
    must_ok(engine.register_disk_volume(make_volume(
        "/renders",
        50_000_000_000,
        40_000_000_000,
        1_000_000_000,
        5_000_000_000,
    )))?;

    let spec = make_spec(100, "DrumsFull", RenderPriority::High, 400_000, 100_000);
    must_ok(engine.enqueue_task(spec.clone(), 10_000))?;
    must_ok(engine.schedule_next(10_010))?;
    must_ok(engine.commit_chunk(100, 0, 600_000, 0xabcd_0001, 10_100))?;
    must_ok(engine.commit_chunk(100, 1, 600_000, 0xabcd_0002, 10_200))?;
    must_ok(engine.commit_chunk(100, 2, 600_000, 0xabcd_0003, 10_300))?;

    let mut manifest = must_ok(engine.export_checkpoint_manifest(100))?;
    must_ok(manifest.verify_integrity())?;
    assert_eq!(manifest.committed_chunk_count(), 3);
    assert_eq!(manifest.progress_permille(), 750);

    let mut tampered = manifest.clone();
    tampered.total_frames = 999_999;
    assert!(matches!(
        tampered.verify_integrity(),
        Err(RenderQueueError::CheckpointCorrupted(_))
    ));

    let mut obs = BTreeMap::new();
    obs.insert(
        0,
        DiskChunkObservation {
            chunk_index: 0,
            exists: true,
            actual_bytes: 600_000,
            actual_checksum_fnv64: 0xabcd_0001,
        },
    );
    obs.insert(
        1,
        DiskChunkObservation {
            chunk_index: 1,
            exists: true,
            actual_bytes: 600_000,
            actual_checksum_fnv64: 0xdead_beef,
        },
    );
    obs.insert(
        2,
        DiskChunkObservation {
            chunk_index: 2,
            exists: false,
            actual_bytes: 0,
            actual_checksum_fnv64: 0,
        },
    );

    let report = must_ok(engine.apply_checkpoint_resume(100, &manifest, &obs, 11_000))?;
    assert!(report.manifest_valid);
    assert!(report.spec_matched);
    assert!(report.reusable_chunks.contains(&0));
    assert!(report.corrupted_chunks.contains(&1));
    assert!(report.missing_chunks.contains(&2));
    assert!(report.pending_chunks.contains(&3));
    assert_eq!(report.next_resume_chunk, Some(1));
    assert_eq!(report.resume_progress_permille, 250);
    assert_eq!(report.reusable_bytes, 600_000);

    manifest.spec_fingerprint ^= 0xff;
    manifest.seal();
    assert!(matches!(
        audit_manifest_for_resume(&spec, &manifest, &obs),
        Err(RenderQueueError::SpecFingerprintMismatch { task_id: 100, .. })
    ));

    let d = must_ok(engine.schedule_next(11_010))?;
    assert!(matches!(
        d,
        ScheduleDecision::Dispatched {
            task_id: 100,
            next_chunk_index: 1,
            ..
        }
    ));
    assert!(!must_ok(engine.commit_chunk(
        100,
        1,
        600_000,
        0xbbbb_0002,
        11_100
    ))?);
    assert!(!must_ok(engine.commit_chunk(
        100,
        2,
        600_000,
        0xbbbb_0003,
        11_200
    ))?);
    assert!(must_ok(engine.commit_chunk(
        100,
        3,
        600_000,
        0xbbbb_0004,
        11_300
    ))?);
    assert_eq!(
        must_some(engine.task(100), "任务100")?.state,
        TaskLifecycleState::Completed
    );
    Ok(())
}

#[test]
fn test_disk_preflight_quota_reservation_and_pressure_pause() -> Result<(), String> {
    let mut engine = must_ok(BackgroundStemRenderQueueEngine::new(
        PreemptionPolicy::standard(),
        RetryPolicy::standard(),
        NamingSanitizePolicy::standard(),
    ))?;
    must_ok(engine.register_disk_volume(make_volume(
        "/renders",
        100_000_000,
        12_000_000,
        2_000_000,
        8_000_000,
    )))?;
    let mut ro = make_volume("/readonly", 100_000_000, 50_000_000, 1_000_000, 5_000_000);
    ro.is_read_only = true;
    must_ok(engine.register_disk_volume(ro))?;

    let ro_verdict = must_ok(engine.disk_guard().preflight("/readonly/out.wav", 1_000))?;
    assert!(matches!(
        ro_verdict,
        DiskPreflightVerdict::RejectedReadOnly { .. }
    ));

    let s1 = make_spec(201, "SynthLead", RenderPriority::High, 960_000, 480_000);
    must_ok(engine.enqueue_task(s1, 1_000))?;
    let d1 = must_ok(engine.schedule_next(1_010))?;
    assert!(matches!(
        d1,
        ScheduleDecision::Dispatched {
            task_id: 201,
            disk_warning: Some(_),
            ..
        }
    ));
    assert!(engine.disk_guard().total_reserved_bytes() > 0);

    let s2 = make_spec(202, "ChoirFull", RenderPriority::Normal, 1_920_000, 480_000);
    must_ok(engine.enqueue_task(s2, 1_020))?;
    let d2 = must_ok(engine.schedule_next(1_030))?;
    assert!(matches!(d2, ScheduleDecision::NoRunnableTask { .. }));
    assert_eq!(
        must_some(engine.task(202), "任务202")?.state,
        TaskLifecycleState::PausedByDisk
    );

    must_ok(engine.update_disk_available_bytes("/renders", 3_000_000))?;
    let paused = engine.pause_tasks_under_disk_pressure(1_100);
    assert_eq!(paused, vec![201]);
    assert_eq!(
        must_some(engine.task(201), "任务201")?.state,
        TaskLifecycleState::PausedByDisk
    );

    must_ok(engine.update_disk_available_bytes("/renders", 80_000_000))?;
    let woken = engine.wake_paused_disk_tasks(1_200);
    assert!(woken.contains(&201));
    assert!(woken.contains(&202));
    Ok(())
}

#[test]
fn test_failure_retry_backoff_circuit_breaker_and_dependency_cascade() -> Result<(), String> {
    let mut retry = RetryPolicy::standard();
    retry.max_attempts = 2;
    retry.base_backoff_ms = 500;
    retry.max_backoff_ms = 5_000;
    retry.jitter_span_ms = 100;
    retry.circuit_breaker_threshold = 2;
    retry.circuit_breaker_cooldown_ms = 3_000;

    let b1 = retry.compute_backoff_ms(301, 1);
    let b2 = retry.compute_backoff_ms(301, 2);
    assert!(b1 >= 500 && b1 <= 600);
    assert!(b2 >= 1_000 && b2 <= 1_100);

    let mut engine = must_ok(BackgroundStemRenderQueueEngine::new(
        PreemptionPolicy::standard(),
        retry,
        NamingSanitizePolicy::standard(),
    ))?;
    must_ok(engine.register_disk_volume(make_volume(
        "/renders",
        50_000_000_000,
        40_000_000_000,
        1_000_000_000,
        5_000_000_000,
    )))?;

    let root = make_spec(301, "DrumBus", RenderPriority::High, 240_000, 120_000);
    must_ok(engine.enqueue_task(root, 100))?;

    let mut child = make_spec(
        302,
        "MasterOut",
        RenderPriority::CriticalMaster,
        240_000,
        120_000,
    );
    child.dependencies.insert(301);
    must_ok(engine.enqueue_task(child, 110))?;

    let d1 = must_ok(engine.schedule_next(200))?;
    assert!(matches!(
        d1,
        ScheduleDecision::Dispatched { task_id: 301, .. }
    ));

    let f1 = must_ok(engine.report_task_failure(
        301,
        RenderFailureKind::TransientIo,
        "磁盘写入超时",
        Some(0),
        300,
    ))?;
    let retry_at = match f1 {
        FailureDecision::ScheduledRetry { retry_at_ms, .. } => retry_at_ms,
        other => return Err(format!("预期触发退避重试，实际：{:?}", other)),
    };
    assert_eq!(engine.circuit_state(), CircuitBreakerState::Closed);

    let d2 = must_ok(engine.schedule_next(retry_at))?;
    assert!(matches!(
        d2,
        ScheduleDecision::Dispatched { task_id: 301, .. }
    ));

    let f2 = must_ok(engine.report_task_failure(
        301,
        RenderFailureKind::WorkerCrashed,
        "子进程段错误",
        Some(0),
        retry_at + 100,
    ))?;
    match f2 {
        FailureDecision::TerminalFailure {
            task_id: 301,
            cascaded_dependents,
            ..
        } => {
            assert_eq!(cascaded_dependents, vec![302]);
        }
        other => return Err(format!("预期终态失败并级联子任务，实际：{:?}", other)),
    }

    assert!(matches!(
        engine.circuit_state(),
        CircuitBreakerState::Open { .. }
    ));
    let blocked = engine.schedule_next(retry_at + 200);
    assert!(matches!(
        blocked,
        Err(RenderQueueError::CircuitBreakerOpen { .. })
    ));

    let probe = make_spec(303, "ProbeStem", RenderPriority::Normal, 120_000, 120_000);
    must_ok(engine.enqueue_task(probe, retry_at + 300))?;
    let d3 = must_ok(engine.schedule_next(retry_at + 3_500))?;
    assert!(matches!(
        d3,
        ScheduleDecision::Dispatched { task_id: 303, .. }
    ));
    assert_eq!(engine.circuit_state(), CircuitBreakerState::HalfOpen);

    let completed = must_ok(engine.commit_chunk(303, 0, 720_000, 0x9999_0001, retry_at + 3_600))?;
    assert!(completed);
    assert_eq!(engine.circuit_state(), CircuitBreakerState::Closed);

    let cancel_target = make_spec(
        304,
        "CancelStem",
        RenderPriority::Background,
        120_000,
        120_000,
    );
    must_ok(engine.enqueue_task(cancel_target, retry_at + 3_700))?;
    let cancelled_deps = must_ok(engine.cancel_task(304, retry_at + 3_750))?;
    assert!(cancelled_deps.is_empty());
    assert_eq!(
        must_some(engine.task(304), "任务304")?.state,
        TaskLifecycleState::Cancelled
    );
    assert!(engine.naming_registry().path_for_task(304).is_none());

    let snap = engine.audit_snapshot(retry_at + 4_000);
    assert_eq!(snap.total_tasks, 4);
    assert_eq!(snap.completed_count, 1);
    assert_eq!(snap.failed_terminal_count, 2);
    assert_eq!(snap.cancelled_count, 1);
    assert_ne!(snap.state_digest_fnv64, 0);
    assert!(!engine.audit_events().is_empty());

    let err_text = format!("{}", RenderQueueError::TaskNotFound(999));
    assert!(err_text.contains("999"));
    assert!(err_text.contains("未找到"));
    Ok(())
}

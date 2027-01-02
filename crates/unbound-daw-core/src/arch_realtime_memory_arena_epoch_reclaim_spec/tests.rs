use super::*;

fn sample_arena_config(id: u32, class: SizeClass, slots: usize) -> ArenaConfig {
    ArenaConfig {
        arena_id: id,
        name: format!("测试竞技场-{id}"),
        size_class: class,
        slot_count: slots,
        alignment_bytes: 64,
        cache_line_pad_bytes: 64,
        guard_bytes: 0,
        enable_quarantine: false,
    }
}

#[test]
fn size_class_selection_and_labels() {
    assert_eq!(SizeClass::select_for_bytes(1), Some(SizeClass::Tiny64));
    assert_eq!(SizeClass::select_for_bytes(64), Some(SizeClass::Tiny64));
    assert_eq!(SizeClass::select_for_bytes(65), Some(SizeClass::Small256));
    assert_eq!(SizeClass::select_for_bytes(256), Some(SizeClass::Small256));
    assert_eq!(SizeClass::select_for_bytes(1024), Some(SizeClass::Medium1K));
    assert_eq!(SizeClass::select_for_bytes(4096), Some(SizeClass::Large4K));
    assert_eq!(
        SizeClass::select_for_bytes(16384),
        Some(SizeClass::Block16K)
    );
    assert_eq!(
        SizeClass::select_for_bytes(65536),
        Some(SizeClass::Jumbo64K)
    );
    assert_eq!(SizeClass::select_for_bytes(65537), None);
    for class in SizeClass::all_classes() {
        assert!(class.slot_bytes() >= 64);
        assert!(class.recommended_alignment().is_power_of_two());
        assert!(!class.label_zh().is_empty());
    }
}

#[test]
fn arena_config_validation_and_stride() {
    let mut cfg = sample_arena_config(1, SizeClass::Tiny64, 8);
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.effective_stride_bytes(), 128);
    assert_eq!(cfg.total_reserved_bytes(), 1024);

    cfg.name = "   ".to_string();
    assert!(matches!(
        cfg.validate(),
        Err(ArenaError::InvalidConfig { .. })
    ));

    cfg.name = "有效".to_string();
    cfg.slot_count = 0;
    assert!(matches!(
        cfg.validate(),
        Err(ArenaError::InvalidConfig { .. })
    ));

    cfg.slot_count = 4;
    cfg.alignment_bytes = 48;
    assert!(matches!(
        cfg.validate(),
        Err(ArenaError::AlignmentViolation { alignment: 48 })
    ));

    cfg.alignment_bytes = 64;
    cfg.cache_line_pad_bytes = 12;
    assert!(matches!(
        cfg.validate(),
        Err(ArenaError::InvalidConfig { .. })
    ));
}

#[test]
fn fixed_slot_arena_alloc_retire_reclaim_cycle() -> ArenaResult<()> {
    let mut arena = FixedSlotArena::new(sample_arena_config(10, SizeClass::Small256, 2))?;
    let h1 = arena.allocate(120, 7, 1, "dsp-node-a")?;
    let h2 = arena.allocate(200, 8, 1, "dsp-node-b")?;
    assert_eq!(arena.free_count(), 0);
    assert_eq!(arena.occupied_count(), 2);
    assert!(matches!(
        arena.allocate(64, 9, 1, "overflow"),
        Err(ArenaError::ArenaExhausted {
            arena_id: 10,
            capacity: 2
        })
    ));

    let payload = arena.mark_pending_retire(h1, 2)?;
    assert_eq!(payload, 120);
    assert!(matches!(
        arena.mark_pending_retire(h1, 2),
        Err(ArenaError::RetireHandleDuplicate { .. })
    ));

    let reclaimed = arena.reclaim_slot(h1, 5)?;
    assert_eq!(reclaimed, 120);
    assert_eq!(arena.free_count(), 1);
    assert!(matches!(
        arena.validate_handle(h1),
        Err(ArenaError::StaleHandle { .. })
    ));

    let h3 = arena.allocate(32, 11, 5, "dsp-node-c")?;
    assert_eq!(h3.slot_index, h1.slot_index);
    assert_eq!(h3.revision, h1.revision + 1);
    assert!(arena.slot_descriptor(h3.slot_index).is_some());
    assert!(arena.validate_handle(h2).is_ok());
    arena.audit_invariants()?;

    let m = arena.metrics();
    assert_eq!(m.total_allocs, 3);
    assert_eq!(m.total_retires, 1);
    assert_eq!(m.total_reclaims, 1);
    assert_eq!(m.high_water_slots, 2);
    assert!(m.fragmentation_ratio >= 0.0);
    Ok(())
}

#[test]
fn arena_error_display_is_chinese() {
    let cases = [
        ArenaError::InvalidConfig {
            reason: "示例".to_string(),
        },
        ArenaError::ArenaNotFound { arena_id: 3 },
        ArenaError::ArenaAlreadyExists { arena_id: 3 },
        ArenaError::ArenaExhausted {
            arena_id: 3,
            capacity: 16,
        },
        ArenaError::InvalidSlotIndex {
            arena_id: 3,
            slot_index: 99,
            capacity: 16,
        },
        ArenaError::StaleHandle {
            arena_id: 3,
            slot_index: 1,
            expected_rev: 1,
            actual_rev: 2,
        },
        ArenaError::DoubleFree {
            arena_id: 3,
            slot_index: 1,
        },
        ArenaError::SlotNotAllocated {
            arena_id: 3,
            slot_index: 1,
        },
        ArenaError::PayloadTooLarge {
            size_bytes: 512,
            max_slot_bytes: 256,
        },
        ArenaError::AlignmentViolation { alignment: 3 },
        ArenaError::ReaderNotFound { reader_id: 5 },
        ArenaError::ReaderAlreadyRegistered { reader_id: 5 },
        ArenaError::ReaderAlreadyPinned { reader_id: 5 },
        ArenaError::ReaderNotPinned { reader_id: 5 },
        ArenaError::ReaderLimitExceeded { max_readers: 4 },
        ArenaError::RetireQueueFull { capacity: 10 },
        ArenaError::RetireHandleDuplicate {
            arena_id: 1,
            slot_index: 0,
            revision: 1,
        },
        ArenaError::InvalidEpochTransition {
            current_epoch: 5,
            requested_epoch: 3,
        },
        ArenaError::ZeroAllocViolation {
            thread_name: "audio-rt".to_string(),
            op_kind: "堆内存分配".to_string(),
            bytes: 64,
        },
        ArenaError::InvalidPhaseTransition {
            from: "初始化阶段".to_string(),
            to: "实时音频阶段".to_string(),
        },
        ArenaError::ThresholdOrderInvalid {
            reason: "倒挂".to_string(),
        },
        ArenaError::AlertNotFound { alert_id: 77 },
        ArenaError::BudgetExceeded {
            callback_id: 9,
            elapsed_ns: 900,
            budget_ns: 500,
        },
        ArenaError::InternalInvariant {
            detail: "不一致".to_string(),
        },
    ];
    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn arena_pool_auto_fallback_to_larger_class() -> ArenaResult<()> {
    let mut pool = ArenaPool::new();
    pool.register_arena(sample_arena_config(1, SizeClass::Tiny64, 1))?;
    pool.register_arena(sample_arena_config(2, SizeClass::Small256, 2))?;
    assert!(matches!(
        pool.register_arena(sample_arena_config(1, SizeClass::Tiny64, 1)),
        Err(ArenaError::ArenaAlreadyExists { arena_id: 1 })
    ));

    let h1 = pool.allocate_auto(32, 1, 1, "msg-1")?;
    assert_eq!(h1.arena_id, 1);
    let h2 = pool.allocate_auto(32, 2, 1, "msg-2")?;
    assert_eq!(h2.arena_id, 2);
    assert_eq!(pool.arena_count(), 2);
    assert!(pool.total_reserved_bytes() > 0);
    assert!(pool.aggregate_utilization() > 0.5);
    assert_eq!(pool.all_metrics().len(), 2);
    pool.audit_all()?;
    Ok(())
}

#[test]
fn epoch_registry_watermark_and_stall_detection() -> ArenaResult<()> {
    let mut reg = EpochRegistry::new(EpochRegistryConfig {
        max_readers: 2,
        grace_period_epochs: 2,
        stall_epoch_lag_threshold: 4,
        stall_duration_ns_threshold: 1_000_000,
    })?;
    reg.register_reader(1, "主回调", ReaderRole::AudioCallback, 500_000)?;
    reg.register_reader(2, "辅助总线", ReaderRole::AuxBusProcessor, 500_000)?;
    assert_eq!(ReaderRole::AudioCallback.label_zh(), "主音频回调");
    assert!(matches!(
        reg.register_reader(3, "多余", ReaderRole::MeterTap, 500_000),
        Err(ArenaError::ReaderLimitExceeded { max_readers: 2 })
    ));

    let (cb1, e1) = reg.enter_callback(1, 100_000)?;
    assert!(cb1 >= 1 && e1 == 1);
    assert!(matches!(
        reg.unregister_reader(1),
        Err(ArenaError::ReaderAlreadyPinned { reader_id: 1 })
    ));

    for _ in 0..5 {
        reg.advance_epoch();
    }
    assert_eq!(reg.global_epoch(), 6);
    assert_eq!(reg.min_active_epoch(), Some(1));
    assert_eq!(reg.safe_reclaim_watermark(), 0);
    assert!(matches!(
        reg.advance_epoch_to(4),
        Err(ArenaError::InvalidEpochTransition { .. })
    ));
    assert_eq!(reg.advance_epoch_to(8)?, 8);
    assert_eq!(reg.epoch_advance_count(), 7);

    let stalled = reg.detect_stalled_readers(1_500_000);
    assert_eq!(stalled.len(), 1);
    assert_eq!(stalled[0].reader_id, 1);

    let (held, overrun) = reg.exit_callback(1, 1_500_000)?;
    assert_eq!(held, 1_400_000);
    assert!(overrun);
    assert_eq!(reg.total_callback_overruns(), 1);
    assert_eq!(reg.safe_reclaim_watermark(), 6);
    assert_eq!(reg.active_reader_count(), 0);
    assert!(reg.reader_record(1).is_some());
    assert_eq!(reg.all_readers().len(), 2);
    let _ = reg.unregister_reader(2)?;
    Ok(())
}

#[test]
fn retire_queue_priority_budget_and_latency() -> ArenaResult<()> {
    let mut q = RetireQueue::new(RetireQueueConfig {
        max_pending_items: 4,
        default_batch_limit: 2,
        max_drop_cost_budget_ns: 1000,
        latency_sample_cap: 16,
    })?;
    let h1 = SlotHandle::new(1, 0, 1, SizeClass::Tiny64);
    let h2 = SlotHandle::new(1, 1, 1, SizeClass::Tiny64);
    let h3 = SlotHandle::new(1, 2, 1, SizeClass::Tiny64);
    let h4 = SlotHandle::new(1, 3, 1, SizeClass::Tiny64);
    let h5 = SlotHandle::new(1, 4, 1, SizeClass::Tiny64);

    q.enqueue(h1, 1, 32, RetirePriority::Background, 200, "后台")?;
    assert!(matches!(
        q.enqueue(h1, 1, 32, RetirePriority::Normal, 200, "重复"),
        Err(ArenaError::RetireHandleDuplicate { .. })
    ));
    q.enqueue(h2, 2, 48, RetirePriority::Critical, 300, "关键")?;
    q.enqueue(h3, 2, 64, RetirePriority::Urgent, 400, "紧急")?;
    q.enqueue(h4, 10, 16, RetirePriority::Critical, 100, "未来纪元")?;
    assert!(matches!(
        q.enqueue(h5, 2, 16, RetirePriority::Normal, 100, "溢出"),
        Err(ArenaError::RetireQueueFull { capacity: 4 })
    ));
    assert_eq!(q.overflow_rejects(), 1);
    assert_eq!(q.pending_count(), 4);
    assert_eq!(q.pending_bytes(), 160);
    assert_eq!(
        q.count_by_priority().get(&RetirePriority::Critical),
        Some(&2)
    );

    let drained = q.drain_ready(5, 8, None);
    assert_eq!(drained.len(), 2);
    assert_eq!(drained[0].handle, h2);
    assert_eq!(drained[1].handle, h3);
    assert_eq!(q.total_enqueued(), 4);
    assert_eq!(q.total_reclaimed(), 2);
    assert_eq!(q.total_bytes_reclaimed(), 112);
    assert_eq!(q.max_latency_epochs(), 6);
    assert_eq!(q.latency_percentile(95.0), 6);
    Ok(())
}

#[test]
fn zero_alloc_verifier_windows_and_strict_mode() -> ArenaResult<()> {
    let mut strict = ZeroAllocVerifier::new(true, 16);
    strict.set_phase(ThreadPhase::RealtimeAudio)?;
    assert_eq!(strict.current_phase(), ThreadPhase::RealtimeAudio);
    strict.begin_window(
        1,
        AllocCounterSnapshot {
            malloc_calls: 10,
            realloc_calls: 2,
            free_calls: 5,
            total_bytes_allocated: 1024,
        },
    );
    let delta = strict.end_window(
        "audio-rt",
        3,
        AllocCounterSnapshot {
            malloc_calls: 10,
            realloc_calls: 2,
            free_calls: 5,
            total_bytes_allocated: 1024,
        },
    )?;
    assert!(delta.is_zero_alloc());
    assert!(strict.compliance_report().is_compliant);

    strict.begin_window(
        2,
        AllocCounterSnapshot {
            malloc_calls: 10,
            realloc_calls: 2,
            free_calls: 5,
            total_bytes_allocated: 1024,
        },
    );
    let err = strict.end_window(
        "audio-rt",
        4,
        AllocCounterSnapshot {
            malloc_calls: 11,
            realloc_calls: 2,
            free_calls: 5,
            total_bytes_allocated: 1280,
        },
    );
    assert!(matches!(err, Err(ArenaError::ZeroAllocViolation { .. })));
    assert_eq!(strict.violations().len(), 1);
    assert!(!strict.compliance_report().is_compliant);

    strict.clear_violations();
    assert!(strict.compliance_report().is_compliant);
    strict.set_phase(ThreadPhase::Maintenance)?;
    strict.record_violation("bg", 3, 5, ForbiddenOpKind::MutexLock, 0, "允许锁")?;
    assert_eq!(strict.violations().len(), 0);
    Ok(())
}

#[test]
fn backpressure_monitor_hysteresis_and_ack() -> ArenaResult<()> {
    let mut bad = BackpressureThresholds::default();
    bad.high_ratio = 0.50;
    assert!(matches!(
        bad.validate(),
        Err(ArenaError::ThresholdOrderInvalid { .. })
    ));

    let mut mon = BackpressureMonitor::new(BackpressureThresholds::default(), 32)?;
    assert_eq!(mon.current_level(), PressureLevel::Normal);
    assert!(mon.observe(1, 0.20, 0.10).is_none());
    let a1 = mon.observe(2, 0.60, 0.20);
    assert!(a1.is_some());
    assert_eq!(mon.current_level(), PressureLevel::Elevated);
    assert!(mon.ewma_utilization() > 0.20);
    assert!(mon.ewma_growth_per_epoch() > 0.0);

    assert!(mon.observe(3, 0.52, 0.10).is_none());
    assert_eq!(mon.current_level(), PressureLevel::Elevated);

    let a2 = mon.observe(4, 0.92, 0.40);
    assert!(a2.is_some());
    assert_eq!(mon.current_level(), PressureLevel::Critical);
    assert_eq!(
        BackpressureMonitor::recommended_action(PressureLevel::Critical),
        BackpressureAction::FreezeGrowth
    );
    assert_eq!(mon.unacknowledged_alerts().len(), 2);
    let first_id = mon.all_alerts()[0].alert_id;
    mon.acknowledge_alert(first_id)?;
    assert_eq!(mon.unacknowledged_alerts().len(), 1);
    assert!(matches!(
        mon.acknowledge_alert(9999),
        Err(ArenaError::AlertNotFound { alert_id: 9999 })
    ));
    Ok(())
}

#[test]
fn end_to_end_engine_lifecycle_and_quarantine() -> ArenaResult<()> {
    let mut engine = RealtimeMemoryArenaEngine::with_default_audio_arenas(EngineConfig::default())?;
    engine
        .epochs
        .register_reader(10, "主音频线程", ReaderRole::AudioCallback, 2_000_000)?;
    engine.zero_alloc.set_phase(ThreadPhase::RealtimeAudio)?;

    let (h1, _) = engine.allocate_auto(64, 1, "control-event")?;
    let (h2, _) = engine.allocate_auto(512, 2, "dsp-state")?;
    let (_seq1, _) = engine.retire_handle(h1, RetirePriority::Urgent, 50, "替换控制块")?;
    let (_seq2, _) = engine.retire_handle(h2, RetirePriority::Normal, 80, "释放DSP状态")?;

    let (cb, _) = engine.epochs.enter_callback(10, 1000)?;
    let (summary_blocked, _) = engine.advance_and_reclaim(Some(16))?;
    assert_eq!(summary_blocked.items_reclaimed, 0);
    assert_eq!(summary_blocked.remaining_pending, 2);

    let (_held, _overrun) = engine.epochs.exit_callback(10, 1500)?;
    assert!(cb >= 1);
    let (summary_done, _) = engine.advance_and_reclaim(Some(16))?;
    assert_eq!(summary_done.items_reclaimed, 2);
    assert_eq!(summary_done.remaining_pending, 0);
    assert_eq!(summary_done.bytes_reclaimed, 576);

    let diag = engine.diagnostics(2000);
    let report = diag.format_report_zh();
    assert!(report.contains("全局纪元"));
    assert!(report.contains("通过"));
    assert!(diag.zero_alloc_compliant);
    engine.audit_all()?;

    engine.pool.register_arena(ArenaConfig {
        arena_id: 99,
        name: "隔离池".to_string(),
        size_class: SizeClass::Tiny64,
        slot_count: 2,
        alignment_bytes: 64,
        cache_line_pad_bytes: 64,
        guard_bytes: 16,
        enable_quarantine: true,
    })?;
    let hq =
        engine
            .pool
            .get_arena_mut(99)?
            .allocate(32, 1, engine.epochs.global_epoch(), "q-item")?;
    let _ = engine.retire_handle(hq, RetirePriority::Critical, 10, "需隔离")?;
    for _ in 0..3 {
        let _ = engine.advance_and_reclaim(Some(16))?;
    }
    let q_slot = engine
        .pool
        .get_arena(99)?
        .slot_descriptor(hq.slot_index)
        .ok_or(ArenaError::InvalidSlotIndex {
            arena_id: 99,
            slot_index: hq.slot_index,
            capacity: 2,
        })?;
    assert_eq!(q_slot.state, SlotState::Quarantined);
    assert_eq!(q_slot.state.label_zh(), "隔离观察");
    Ok(())
}

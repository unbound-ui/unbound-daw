use std::collections::BTreeMap;

use super::{
    AlignmentSpec, ArenaError, ArenaHandle, ArenaSpecConfig, AudioEpoch, AuditCode, AuditSeverity,
    EpochGracePolicy, RealtimeMemoryArena, SlabSizeClass, TenantId, TenantKind, TenantPriority,
    TenantQuotaPolicy, WatermarkPolicy,
};

fn build_tenant(
    id: u64,
    label: &str,
    kind: TenantKind,
    priority: TenantPriority,
    max_live_bytes: usize,
    max_live_handles: usize,
    max_deferred_bytes: usize,
    allow_emergency_reserve: bool,
) -> Result<TenantQuotaPolicy, ArenaError> {
    Ok(TenantQuotaPolicy {
        tenant_id: TenantId::new(id)?,
        label: label.to_string(),
        kind,
        priority,
        max_live_bytes,
        max_live_handles,
        max_deferred_bytes,
        allow_emergency_reserve,
        per_class_max_blocks: BTreeMap::new(),
    })
}

fn build_compact_arena() -> Result<RealtimeMemoryArena, ArenaError> {
    let mut class_policies = BTreeMap::new();
    for (class, blocks, soft, reserve) in [
        (SlabSizeClass::Bytes64, 6, 500, 2),
        (SlabSizeClass::Bytes256, 4, 500, 1),
        (SlabSizeClass::Kib1, 4, 750, 1),
    ] {
        class_policies.insert(
            class,
            WatermarkPolicy {
                preallocated_blocks: blocks,
                soft_watermark_permille: soft,
                hard_watermark_permille: 1000,
                emergency_reserve_blocks: reserve,
            },
        );
    }
    RealtimeMemoryArena::new(ArenaSpecConfig {
        class_policies,
        epoch_policy: EpochGracePolicy {
            grace_epochs: 2,
            max_reclaim_per_tick: 2,
            queue_capacity: 8,
        },
        audit_log_capacity: 32,
        leak_age_threshold_epochs: 4,
    })
}

#[test]
fn test_alignment_validation_and_slab_class_selection() -> Result<(), ArenaError> {
    assert!(matches!(
        AlignmentSpec::new(4),
        Err(ArenaError::InvalidAlignment(4, _, _))
    ));
    assert!(matches!(
        AlignmentSpec::new(24),
        Err(ArenaError::InvalidAlignment(24, _, _))
    ));
    assert!(matches!(
        AlignmentSpec::new(8192),
        Err(ArenaError::InvalidAlignment(8192, _, _))
    ));
    let simd = AlignmentSpec::simd_32();
    assert_eq!((simd.align_up(1)?, simd.align_up(33)?), (32, 64));
    assert!(simd.is_aligned_offset(64) && !simd.is_aligned_offset(40));
    assert_eq!(
        SlabSizeClass::select_for_request(16, AlignmentSpec::cache_line_64())?,
        SlabSizeClass::Bytes64
    );
    assert_eq!(
        SlabSizeClass::select_for_request(65, simd)?,
        SlabSizeClass::Bytes256
    );
    assert_eq!(
        SlabSizeClass::select_for_request(257, AlignmentSpec::page_4096())?,
        SlabSizeClass::Kib4
    );
    assert!(matches!(
        SlabSizeClass::select_for_request(0, simd),
        Err(ArenaError::ZeroSizeRequest)
    ));
    assert!(matches!(
        SlabSizeClass::select_for_request(300_000, AlignmentSpec::cache_line_64()),
        Err(ArenaError::RequestExceedsMaxSlab(_, _, _))
    ));
    Ok(())
}

#[test]
fn test_config_validation_rejects_invalid_watermarks_and_epoch_policy() {
    let mut cfg = ArenaSpecConfig::default_daw_profile();
    cfg.epoch_policy.grace_epochs = 0;
    assert!(matches!(
        RealtimeMemoryArena::new(cfg),
        Err(ArenaError::InvalidConfig(_))
    ));

    let mut cfg2 = ArenaSpecConfig::default_daw_profile();
    cfg2.class_policies.insert(
        SlabSizeClass::Bytes64,
        WatermarkPolicy {
            preallocated_blocks: 4,
            soft_watermark_permille: 900,
            hard_watermark_permille: 800,
            emergency_reserve_blocks: 1,
        },
    );
    assert!(matches!(
        RealtimeMemoryArena::new(cfg2),
        Err(ArenaError::InvalidConfig(_))
    ));

    let mut cfg3 = ArenaSpecConfig::default_daw_profile();
    cfg3.class_policies.insert(
        SlabSizeClass::Bytes64,
        WatermarkPolicy {
            preallocated_blocks: 4,
            soft_watermark_permille: 500,
            hard_watermark_permille: 1000,
            emergency_reserve_blocks: 4,
        },
    );
    assert!(matches!(
        RealtimeMemoryArena::new(cfg3),
        Err(ArenaError::InvalidConfig(_))
    ));
}

#[test]
fn test_rt_callback_blocks_control_plane_tenant_registration() -> Result<(), ArenaError> {
    let mut arena = build_compact_arena()?;
    let eid = TenantId::new(1)?;
    arena.register_tenant(build_tenant(
        1,
        "主混音引擎",
        TenantKind::AudioEngineCore,
        TenantPriority::EngineCritical,
        4096,
        16,
        4096,
        true,
    )?)?;
    assert_eq!(arena.enter_rt_callback()?, AudioEpoch::zero());
    assert!(arena.is_rt_callback_active());
    assert!(matches!(
        arena.enter_rt_callback(),
        Err(ArenaError::RtCallbackAlreadyActive)
    ));

    let late = build_tenant(
        2,
        "迟到插件",
        TenantKind::DspEffectPlugin,
        TenantPriority::RealtimeTrack,
        1024,
        4,
        1024,
        false,
    )?;
    assert!(matches!(
        arena.register_tenant(late),
        Err(ArenaError::ControlPlaneForbiddenInRtCallback(_))
    ));
    assert!(arena.audit_findings().iter().any(|f| {
        f.code == AuditCode::RtControlPlaneMutationBlocked && f.severity == AuditSeverity::Critical
    }));
    let handle = arena.lease(eid, 48, AlignmentSpec::simd_32())?;
    assert_eq!(handle.class, SlabSizeClass::Bytes64);
    assert_eq!(
        arena.exit_rt_callback_and_advance_epoch()?.new_epoch,
        AudioEpoch::from_raw(1)
    );
    assert!(matches!(
        arena.exit_rt_callback_and_advance_epoch(),
        Err(ArenaError::RtCallbackNotActive)
    ));
    Ok(())
}

#[test]
fn test_emergency_reserve_protection_and_privileged_access() -> Result<(), ArenaError> {
    let mut arena = build_compact_arena()?;
    let pid = TenantId::new(10)?;
    let eid = TenantId::new(11)?;
    arena.register_tenant(build_tenant(
        10,
        "普通混响插件",
        TenantKind::DspEffectPlugin,
        TenantPriority::RealtimeTrack,
        4096,
        16,
        4096,
        false,
    )?)?;
    arena.register_tenant(build_tenant(
        11,
        "引擎安全主轨",
        TenantKind::AudioEngineCore,
        TenantPriority::EngineCritical,
        4096,
        16,
        4096,
        true,
    )?)?;
    for _ in 0..4 {
        let _ = arena.lease(pid, 40, AlignmentSpec::simd_32())?;
    }
    assert!(matches!(
        arena.lease(pid, 40, AlignmentSpec::simd_32()),
        Err(ArenaError::EmergencyReserveProtected(
            SlabSizeClass::Bytes64,
            _,
            2,
            2
        ))
    ));
    let h1 = arena.lease(eid, 40, AlignmentSpec::simd_32())?;
    let h2 = arena.lease(eid, 40, AlignmentSpec::simd_32())?;
    assert_ne!(h1.slot_index, h2.slot_index);
    assert!(matches!(
        arena.lease(eid, 40, AlignmentSpec::simd_32()),
        Err(ArenaError::SlabPoolExhausted(SlabSizeClass::Bytes64, 6, 6))
    ));
    assert!(matches!(
        arena.telemetry().class_stats.get(&SlabSizeClass::Bytes64),
        Some(s) if s.emergency_reserve_hits == 2 && s.soft_watermark_breaches >= 3
    ));
    Ok(())
}

#[test]
fn test_tenant_byte_handle_and_per_class_hard_quotas() -> Result<(), ArenaError> {
    let mut arena = build_compact_arena()?;
    let tid = TenantId::new(20)?;
    let mut policy = build_tenant(
        20,
        "均衡器插件",
        TenantKind::DspEffectPlugin,
        TenantPriority::RealtimeTrack,
        320,
        3,
        256,
        false,
    )?;
    policy
        .per_class_max_blocks
        .insert(SlabSizeClass::Bytes64, 2);
    arena.register_tenant(policy)?;
    let _ = arena.lease(tid, 32, AlignmentSpec::simd_32())?;
    let _ = arena.lease(tid, 32, AlignmentSpec::simd_32())?;
    assert!(matches!(
        arena.lease(tid, 32, AlignmentSpec::simd_32()),
        Err(ArenaError::TenantClassBlockCapExceeded(
            _,
            SlabSizeClass::Bytes64,
            2,
            2
        ))
    ));
    assert!(matches!(
        arena.lease(tid, 200, AlignmentSpec::simd_32()),
        Err(ArenaError::TenantLiveBytesQuotaExceeded(_, 128, 256, 320))
    ));
    assert!(matches!(
        arena.telemetry().tenant_stats.get(&tid),
        Some(t) if t.quota_rejections == 2
    ));
    Ok(())
}

#[test]
fn test_deferred_epoch_reclamation_bounded_per_tick_and_generation_bump() -> Result<(), ArenaError>
{
    let mut arena = build_compact_arena()?;
    let tid = TenantId::new(30)?;
    arena.register_tenant(build_tenant(
        30,
        "采样器核心",
        TenantKind::SynthInstrumentPlugin,
        TenantPriority::RealtimeTrack,
        4096,
        16,
        4096,
        true,
    )?)?;
    let h1 = arena.lease(tid, 48, AlignmentSpec::simd_32())?;
    let h2 = arena.lease(tid, 48, AlignmentSpec::simd_32())?;
    let h3 = arena.lease(tid, 48, AlignmentSpec::simd_32())?;
    assert_eq!(arena.retire(h1)?, AudioEpoch::from_raw(2));
    assert_eq!(arena.retire(h2)?, AudioEpoch::from_raw(2));
    assert_eq!(arena.retire(h3)?, AudioEpoch::from_raw(2));

    let s1 = arena.advance_epoch_and_reclaim();
    assert_eq!(
        (
            s1.new_epoch.raw(),
            s1.reclaimed_blocks,
            s1.remaining_deferred
        ),
        (1, 0, 3)
    );
    let s2 = arena.advance_epoch_and_reclaim();
    assert_eq!(
        (
            s2.new_epoch.raw(),
            s2.reclaimed_blocks,
            s2.reclaimed_bytes,
            s2.remaining_deferred
        ),
        (2, 2, 128, 1)
    );
    let s3 = arena.advance_epoch_and_reclaim();
    assert_eq!(
        (
            s3.new_epoch.raw(),
            s3.reclaimed_blocks,
            s3.remaining_deferred
        ),
        (3, 1, 0)
    );

    let reused = arena.lease(tid, 48, AlignmentSpec::simd_32())?;
    assert_eq!(reused.slot_generation, 2);
    assert!(matches!(
        arena.retire(h1),
        Err(ArenaError::StaleHandleGeneration(_, _, 2, 1))
    ));
    Ok(())
}

#[test]
fn test_double_free_and_cross_tenant_release_audit() -> Result<(), ArenaError> {
    let mut arena = build_compact_arena()?;
    let (t1, t2) = (TenantId::new(40)?, TenantId::new(41)?);
    arena.register_tenant(build_tenant(
        40,
        "轨道甲",
        TenantKind::DspEffectPlugin,
        TenantPriority::RealtimeTrack,
        2048,
        8,
        2048,
        false,
    )?)?;
    arena.register_tenant(build_tenant(
        41,
        "轨道乙",
        TenantKind::DspEffectPlugin,
        TenantPriority::RealtimeTrack,
        2048,
        8,
        2048,
        false,
    )?)?;
    let handle = arena.lease(t1, 60, AlignmentSpec::simd_32())?;
    let forged = ArenaHandle {
        tenant_id: t2,
        ..handle
    };
    assert!(matches!(
        arena.retire(forged),
        Err(ArenaError::TenantOwnershipMismatch(a, b, _, _)) if a == t1 && b == t2
    ));
    let _ = arena.retire(handle)?;
    assert!(matches!(
        arena.retire(handle),
        Err(ArenaError::DoubleFree(_, _, true))
    ));
    let findings = arena.audit_findings();
    assert!(
        findings
            .iter()
            .any(|f| f.code == AuditCode::CrossTenantRelease)
    );
    assert!(
        findings
            .iter()
            .any(|f| f.code == AuditCode::DoubleFreeDetected)
    );
    Ok(())
}

#[test]
fn test_out_of_bounds_handle_and_slice_access_detection() -> Result<(), ArenaError> {
    let mut arena = build_compact_arena()?;
    let t1 = TenantId::new(50)?;
    arena.register_tenant(build_tenant(
        50,
        "滤波器插件",
        TenantKind::DspEffectPlugin,
        TenantPriority::RealtimeTrack,
        2048,
        8,
        2048,
        false,
    )?)?;
    let handle = arena.lease(t1, 40, AlignmentSpec::simd_32())?;
    arena.validate_access_range(handle, 0, 40)?;
    arena.validate_access_range(handle, 16, 24)?;
    assert!(matches!(
        arena.validate_access_range(handle, 32, 16),
        Err(ArenaError::OutOfBoundsAccess(_, _, 32, 16, 40))
    ));
    let oob = ArenaHandle {
        slot_index: 99,
        ..handle
    };
    assert!(matches!(
        arena.validate_access_range(oob, 0, 8),
        Err(ArenaError::OutOfBoundsHandle(_, 99, 6))
    ));
    assert!(matches!(
        arena.retire(oob),
        Err(ArenaError::OutOfBoundsHandle(_, 99, 6))
    ));
    Ok(())
}

#[test]
fn test_tenant_deferred_quota_and_ring_queue_saturation() -> Result<(), ArenaError> {
    let mut arena = build_compact_arena()?;
    let t1 = TenantId::new(60)?;
    arena.register_tenant(build_tenant(
        60,
        "延迟受限租户",
        TenantKind::MeteringAnalyzer,
        TenantPriority::BestEffort,
        2048,
        8,
        64,
        false,
    )?)?;
    let h1 = arena.lease(t1, 32, AlignmentSpec::simd_32())?;
    let h2 = arena.lease(t1, 32, AlignmentSpec::simd_32())?;
    let _ = arena.retire(h1)?;
    assert!(matches!(
        arena.retire(h2),
        Err(ArenaError::TenantDeferredBytesQuotaExceeded(_, 64, 64, 64))
    ));

    let mut tiny_cfg = ArenaSpecConfig::default_daw_profile();
    tiny_cfg.epoch_policy.queue_capacity = 1;
    let mut tiny = RealtimeMemoryArena::new(tiny_cfg)?;
    let t2 = TenantId::new(61)?;
    tiny.register_tenant(build_tenant(
        61,
        "满队测试租户",
        TenantKind::AutomationWorker,
        TenantPriority::AuxBus,
        4096,
        8,
        4096,
        false,
    )?)?;
    let a = tiny.lease(t2, 32, AlignmentSpec::simd_32())?;
    let b = tiny.lease(t2, 32, AlignmentSpec::simd_32())?;
    let _ = tiny.retire(a)?;
    assert!(matches!(
        tiny.retire(b),
        Err(ArenaError::DeferredQueueFull(1))
    ));
    Ok(())
}

#[test]
fn test_leak_audit_and_shutdown_cleanliness_report() -> Result<(), ArenaError> {
    let mut arena = build_compact_arena()?;
    let t1 = TenantId::new(70)?;
    arena.register_tenant(build_tenant(
        70,
        "泄露观察插件",
        TenantKind::SynthInstrumentPlugin,
        TenantPriority::RealtimeTrack,
        4096,
        8,
        4096,
        false,
    )?)?;
    let leaked = arena.lease(t1, 50, AlignmentSpec::simd_32())?;
    for _ in 0..4 {
        let _ = arena.advance_epoch_and_reclaim();
    }
    let report = arena.audit_leaks(None);
    assert_eq!(
        (report.total_leaked_handles, report.total_leaked_slab_bytes),
        (1, 64)
    );
    assert_eq!(report.entries[0].oldest_epoch_age, 4);
    assert!(report.summary_zh.contains("疑似泄露句柄"));

    let _ = arena.retire(leaked)?;
    let _ = arena.advance_epoch_and_reclaim();
    let _ = arena.advance_epoch_and_reclaim();
    let clean = arena.audit_shutdown_cleanliness();
    assert_eq!(
        (clean.total_leaked_handles, clean.remaining_deferred_handles),
        (0, 0)
    );
    assert!(clean.summary_zh.contains("泄露审计通过"));
    Ok(())
}

#[test]
fn test_fragmentation_telemetry_and_simplified_chinese_diagnostic_report() -> Result<(), ArenaError>
{
    let mut arena = build_compact_arena()?;
    let t1 = TenantId::new(80)?;
    arena.register_tenant(build_tenant(
        80,
        "母带压缩器",
        TenantKind::DspEffectPlugin,
        TenantPriority::RealtimeTrack,
        4096,
        8,
        4096,
        false,
    )?)?;
    let h = arena.lease(t1, 128, AlignmentSpec::simd_32())?;
    assert_eq!(
        (h.class, h.internal_waste_bytes()),
        (SlabSizeClass::Bytes256, 128)
    );
    let snap = arena.telemetry();
    assert_eq!(
        (snap.live_requested_bytes, snap.live_allocated_slab_bytes),
        (128, 256)
    );
    assert_eq!(
        (
            snap.overall_internal_fragmentation_permille,
            snap.rt_heap_allocations_detected
        ),
        (500, 0)
    );
    let report = arena.format_diagnostic_report_zh();
    assert!(report.contains("实时音频内存竞技场诊断报告"));
    assert!(report.contains("整体内部碎片率=500‰"));
    assert!(report.contains("母带压缩器"));
    Ok(())
}

#[test]
fn test_hard_watermark_rejection_and_chinese_error_messages() -> Result<(), ArenaError> {
    let mut class_policies = BTreeMap::new();
    class_policies.insert(
        SlabSizeClass::Bytes64,
        WatermarkPolicy {
            preallocated_blocks: 4,
            soft_watermark_permille: 500,
            hard_watermark_permille: 500,
            emergency_reserve_blocks: 1,
        },
    );
    let mut arena = RealtimeMemoryArena::new(ArenaSpecConfig {
        class_policies,
        epoch_policy: EpochGracePolicy {
            grace_epochs: 1,
            max_reclaim_per_tick: 4,
            queue_capacity: 8,
        },
        audit_log_capacity: 16,
        leak_age_threshold_epochs: 4,
    })?;
    let t1 = TenantId::new(90)?;
    arena.register_tenant(build_tenant(
        90,
        "硬水位测试轨",
        TenantKind::AudioEngineCore,
        TenantPriority::EngineCritical,
        1024,
        8,
        1024,
        true,
    )?)?;
    let _ = arena.lease(t1, 32, AlignmentSpec::simd_32())?;
    let _ = arena.lease(t1, 32, AlignmentSpec::simd_32())?;
    match arena.lease(t1, 32, AlignmentSpec::simd_32()) {
        Err(e) => assert!(format!("{}", e).contains("硬水位线准入上限")),
        Ok(_) => assert!(false, "应当触发硬水位线准入拒绝"),
    }
    Ok(())
}

use std::collections::{BTreeMap, BTreeSet};

use super::*;

fn stereo_256_key() -> BufferBucketKey {
    match BufferBucketKey::new(2, 256, BufferAlignment::Align64, SamplePrecision::F32) {
        Ok(k) => k,
        Err(_) => BufferBucketKey {
            channel_count: 2,
            block_frames: 256,
            alignment: BufferAlignment::Align64,
            precision: SamplePrecision::F32,
        },
    }
}

fn mono_16_f32_align128_key() -> BufferBucketKey {
    match BufferBucketKey::new(1, 16, BufferAlignment::Align128, SamplePrecision::F32) {
        Ok(k) => k,
        Err(_) => BufferBucketKey {
            channel_count: 1,
            block_frames: 16,
            alignment: BufferAlignment::Align128,
            precision: SamplePrecision::F32,
        },
    }
}

fn custom_small_contract(initial: u32, min_res: u32, max_slots: u32) -> PoolPreallocContract {
    let key = stereo_256_key();
    let mut buckets = BTreeMap::new();
    buckets.insert(
        key,
        BucketPreallocSpec {
            key,
            min_reserved_slots: min_res,
            initial_slots: initial,
            max_slots,
            zero_fill_on_acquire: true,
            defer_release_by_default: false,
        },
    );
    PoolPreallocContract {
        contract_id: "arch-w108-test-contract".to_string(),
        total_memory_budget_bytes: 16 * 1024 * 1024,
        max_total_slots: 64,
        default_grace_epochs: 2,
        watermark_policy: WatermarkPolicy::default_policy(),
        shrink_budget: OfflineShrinkBudget {
            max_reclaim_slots_per_pass: 4,
            max_retire_slots_per_pass: 2,
            max_reclaim_bytes_per_pass: 4 * 1024 * 1024,
            min_idle_epochs_before_retire: 3,
            preserve_headroom_bps: 2000,
        },
        node_quota_policy: NodeQuotaPolicy {
            max_leases_per_node: 8,
            max_bytes_per_node: 4 * 1024 * 1024,
        },
        max_audit_events: 128,
        buckets,
    }
}

#[test]
fn test_bucket_key_geometry_and_alignment_math() {
    assert_eq!(max_supported_channels(), 64);
    assert_eq!(min_supported_block_frames(), 16);
    assert_eq!(max_supported_block_frames(), 8192);
    assert_eq!(slot_metadata_overhead_bytes(), 64);
    assert_eq!(basis_points_scale(), 10_000);
    assert_eq!(default_audit_event_capacity(), 256);

    assert_eq!(
        BufferAlignment::from_bytes(16),
        Ok(BufferAlignment::Align16)
    );
    assert_eq!(
        BufferAlignment::from_bytes(32),
        Ok(BufferAlignment::Align32)
    );
    assert_eq!(
        BufferAlignment::from_bytes(64),
        Ok(BufferAlignment::Align64)
    );
    assert_eq!(
        BufferAlignment::from_bytes(128),
        Ok(BufferAlignment::Align128)
    );
    assert!(matches!(
        BufferAlignment::from_bytes(48),
        Err(BufferPoolLifecycleError::InvalidAlignment {
            requested_bytes: 48
        })
    ));

    let padded = mono_16_f32_align128_key();
    assert_eq!(padded.raw_channel_bytes(), Ok(64));
    assert_eq!(padded.aligned_channel_stride_bytes(), Ok(128));
    assert_eq!(padded.raw_payload_bytes(), Ok(64));
    assert_eq!(padded.aligned_payload_bytes(), Ok(128));
    assert_eq!(padded.alignment_padding_bytes(), Ok(64));
    assert_eq!(padded.slot_footprint_bytes(), Ok(256));

    let f64_stereo = BufferBucketKey::new(2, 64, BufferAlignment::Align32, SamplePrecision::F64);
    let Ok(f64_key) = f64_stereo else {
        assert!(false);
        return;
    };
    assert_eq!(f64_key.raw_channel_bytes(), Ok(512));
    assert_eq!(f64_key.aligned_payload_bytes(), Ok(1024));
    assert_eq!(f64_key.alignment_padding_bytes(), Ok(0));
    assert_eq!(f64_key.slot_footprint_bytes(), Ok(1088));

    assert!(matches!(
        BufferBucketKey::new(0, 256, BufferAlignment::Align64, SamplePrecision::F32),
        Err(BufferPoolLifecycleError::InvalidChannelCount { .. })
    ));
    assert!(matches!(
        BufferBucketKey::new(65, 256, BufferAlignment::Align64, SamplePrecision::F32),
        Err(BufferPoolLifecycleError::InvalidChannelCount { .. })
    ));
    assert!(matches!(
        BufferBucketKey::new(2, 8, BufferAlignment::Align64, SamplePrecision::F32),
        Err(BufferPoolLifecycleError::InvalidBlockFrames { .. })
    ));
    assert!(matches!(
        BufferBucketKey::new(2, 192, BufferAlignment::Align64, SamplePrecision::F32),
        Err(BufferPoolLifecycleError::NonPowerOfTwoBlockFrames { block_frames: 192 })
    ));
}

#[test]
fn test_contract_validation_and_chinese_error_messages() {
    let Ok(default_contract) = PoolPreallocContract::recommended_default("daw-main-pool") else {
        assert!(false);
        return;
    };
    assert!(default_contract.validate().is_ok());

    let mut bad_id = default_contract.clone();
    bad_id.contract_id = "   ".to_string();
    let err_id = bad_id.validate();
    assert!(matches!(
        err_id,
        Err(BufferPoolLifecycleError::EmptyContractId)
    ));
    if let Err(e) = err_id {
        assert!(e.to_string().contains("契约标识"));
    }

    let mut empty_buckets = default_contract.clone();
    empty_buckets.buckets.clear();
    assert!(matches!(
        empty_buckets.validate(),
        Err(BufferPoolLifecycleError::EmptyBucketSet)
    ));

    let mut bad_grace = default_contract.clone();
    bad_grace.default_grace_epochs = 0;
    assert!(matches!(
        bad_grace.validate(),
        Err(BufferPoolLifecycleError::InvalidGraceEpochs { grace_epochs: 0 })
    ));

    let mut bad_wm = default_contract.clone();
    bad_wm.watermark_policy.warning_bps = bad_wm.watermark_policy.advisory_bps;
    assert!(matches!(
        bad_wm.validate(),
        Err(BufferPoolLifecycleError::InvalidWatermarkThresholds { .. })
    ));

    let mut bad_shrink = default_contract.clone();
    bad_shrink.shrink_budget.max_reclaim_slots_per_pass = 0;
    assert!(matches!(
        bad_shrink.validate(),
        Err(BufferPoolLifecycleError::InvalidShrinkBudget { .. })
    ));

    let mut bad_quota = default_contract.clone();
    bad_quota.node_quota_policy.max_leases_per_node = 0;
    assert!(matches!(
        bad_quota.validate(),
        Err(BufferPoolLifecycleError::InvalidNodeQuota { .. })
    ));

    let mut tiny_budget = default_contract.clone();
    tiny_budget.total_memory_budget_bytes = 512;
    assert!(matches!(
        tiny_budget.validate(),
        Err(BufferPoolLifecycleError::ContractMemoryBudgetExceeded { .. })
    ));

    let mut tiny_slots = default_contract.clone();
    tiny_slots.max_total_slots = 4;
    assert!(matches!(
        tiny_slots.validate(),
        Err(BufferPoolLifecycleError::ContractSlotBudgetExceeded { .. })
    ));

    let zero_topo = AudioGraphBufferPool::from_contract(default_contract, 0);
    assert!(matches!(
        zero_topo,
        Err(BufferPoolLifecycleError::TopologyIdNotAdvancing { .. })
    ));
}

#[test]
fn test_generation_handle_aba_protection_and_double_release() {
    let contract = custom_small_contract(4, 2, 8);
    let key = stereo_256_key();
    let Ok(mut pool) = AudioGraphBufferPool::from_contract(contract, 1) else {
        assert!(false);
        return;
    };
    let rt = ExecutionThreadContext::RealtimeAudioCallback { callback_id: 7 };

    let Ok(h1) = pool.acquire_lease(rt, key, 101, LeasePurpose::NodeOutput) else {
        assert!(false);
        return;
    };
    assert_eq!(h1.slot_index, 0);
    assert_eq!(h1.generation, 2);
    assert!(h1.zero_filled);
    assert_eq!(pool.audit_handle(&h1), HandleAuditStatus::ValidActive);
    assert!(pool.validate_active_handle(&h1, true).is_ok());

    let rel1 = pool.release_lease(h1, false, None);
    assert_eq!(rel1, Ok(SlotLifecycleState::Free));
    assert_eq!(pool.audit_handle(&h1), HandleAuditStatus::StaleGeneration);

    let double_rel = pool.release_lease(h1, false, None);
    assert!(matches!(
        double_rel,
        Err(BufferPoolLifecycleError::StaleGenerationHandle {
            slot_index: 0,
            handle_generation: 2,
            current_generation: 3,
        })
    ));

    let Ok(h2) = pool.acquire_lease(rt, key, 202, LeasePurpose::ScratchMix) else {
        assert!(false);
        return;
    };
    assert_eq!(h2.slot_index, 0);
    assert_eq!(h2.generation, 4);
    assert_eq!(pool.audit_handle(&h1), HandleAuditStatus::StaleGeneration);
    assert_eq!(pool.audit_handle(&h2), HandleAuditStatus::ValidActive);
    assert!(matches!(
        pool.validate_active_handle(&h1, true),
        Err(BufferPoolLifecycleError::StaleGenerationHandle { .. })
    ));

    let Ok(rec) = pool.slot_record(key, 0) else {
        assert!(false);
        return;
    };
    assert_eq!(rec.lease_count, 2);
    assert_eq!(rec.owner_node_id, Some(202));

    assert!(pool.release_lease(h2, false, None).is_ok());
    assert!(pool.verify_pool_invariants().is_ok());
}

#[test]
fn test_double_buffer_topology_switch_and_epoch_grace_reclaim() {
    let contract = custom_small_contract(6, 2, 12);
    let key = stereo_256_key();
    let Ok(mut pool) = AudioGraphBufferPool::from_contract(contract, 10) else {
        assert!(false);
        return;
    };
    let rt = ExecutionThreadContext::RealtimeAudioCallback { callback_id: 1 };
    let ctrl = ExecutionThreadContext::GraphControlPlane;
    let offline = ExecutionThreadContext::OfflineMaintenance;

    pool.register_rt_observer(1);
    pool.register_rt_observer(2);

    let Ok(bridge_h) = pool.acquire_lease(rt, key, 10, LeasePurpose::FeedbackLine) else {
        assert!(false);
        return;
    };
    let Ok(old_h1) = pool.acquire_lease(rt, key, 11, LeasePurpose::NodeOutput) else {
        assert!(false);
        return;
    };
    let Ok(old_h2) = pool.acquire_lease(rt, key, 12, LeasePurpose::SidechainBus) else {
        assert!(false);
        return;
    };

    let mut req = BTreeMap::new();
    req.insert(key, 4);
    let mut preserve = BTreeSet::new();
    preserve.insert((key, bridge_h.slot_index, bridge_h.generation));

    let plan = TopologyMigrationPlan {
        target_topology_id: 11,
        grace_epochs: 2,
        required_slots_by_bucket: req,
        bridge_handles_to_preserve: preserve,
    };

    let staged = pool.stage_topology_migration(ctrl, plan.clone());
    assert_eq!(staged, Ok(TopologyBank::Secondary));
    assert_eq!(pool.topology_switch_state(), TopologySwitchState::Staging);

    assert!(pool.abort_staged_topology(ctrl).is_ok());
    assert_eq!(pool.topology_switch_state(), TopologySwitchState::Stable);

    assert_eq!(
        pool.stage_topology_migration(ctrl, plan),
        Ok(TopologyBank::Secondary)
    );
    let Ok(summary) = pool.commit_topology_swap() else {
        assert!(false);
        return;
    };
    assert_eq!(summary.previous_topology_id, 10);
    assert_eq!(summary.active_topology_id, 11);
    assert_eq!(summary.active_bank, TopologyBank::Secondary);
    assert_eq!(summary.swap_epoch, 2);
    assert_eq!(summary.reclaim_eligible_epoch, 4);
    assert_eq!(summary.deferred_slot_count, 2);
    assert_eq!(summary.preserved_bridge_count, 1);
    assert_eq!(
        pool.topology_switch_state(),
        TopologySwitchState::DrainingPrevious
    );

    assert_eq!(
        pool.audit_handle(&old_h1),
        HandleAuditStatus::StaleGeneration
    );
    assert_eq!(
        pool.audit_handle(&old_h2),
        HandleAuditStatus::StaleGeneration
    );
    assert_eq!(
        pool.audit_handle(&bridge_h),
        HandleAuditStatus::TopologyMismatch
    );
    let migrated_bridge = BufferLeaseHandle {
        topology_id: 11,
        purpose: LeasePurpose::TopologyBridge,
        ..bridge_h
    };
    assert_eq!(
        pool.audit_handle(&migrated_bridge),
        HandleAuditStatus::ValidActive
    );

    assert!(pool.advance_epoch().is_ok());
    assert!(pool.advance_epoch().is_ok());
    assert_eq!(pool.current_epoch(), 4);

    assert_eq!(pool.rt_report_observer_epoch(1, 4), Ok(1));
    let Ok(blocked_cycle) = pool.offline_reclaim_and_shrink(offline, false) else {
        assert!(false);
        return;
    };
    assert_eq!(blocked_cycle.reclaimed_to_free_slots, 0);
    assert_eq!(blocked_cycle.remaining_deferred_slots, 2);
    assert!(!blocked_cycle.topology_drain_completed);

    assert!(matches!(
        pool.rt_report_observer_epoch(1, 3),
        Err(BufferPoolLifecycleError::ObserverEpochRegression { .. })
    ));
    assert!(matches!(
        pool.rt_report_observer_epoch(2, 99),
        Err(BufferPoolLifecycleError::ObserverEpochAheadOfPool { .. })
    ));

    assert_eq!(pool.rt_report_observer_epoch(2, 4), Ok(4));
    let Ok(done_cycle) = pool.offline_reclaim_and_shrink(offline, false) else {
        assert!(false);
        return;
    };
    assert_eq!(done_cycle.reclaimed_to_free_slots, 2);
    assert_eq!(done_cycle.remaining_deferred_slots, 0);
    assert!(done_cycle.topology_drain_completed);
    assert_eq!(pool.topology_switch_state(), TopologySwitchState::Stable);

    assert!(pool.unregister_rt_observer(2).is_ok());
    assert!(matches!(
        pool.unregister_rt_observer(999),
        Err(BufferPoolLifecycleError::UnknownObserver { observer_id: 999 })
    ));
    assert!(pool.verify_pool_invariants().is_ok());
}

#[test]
fn test_realtime_zero_allocation_guard_and_violation_accounting() {
    let contract = custom_small_contract(2, 1, 8);
    let key = stereo_256_key();
    let Ok(mut pool) = AudioGraphBufferPool::from_contract(contract, 1) else {
        assert!(false);
        return;
    };
    let rt = ExecutionThreadContext::RealtimeAudioCallback { callback_id: 42 };

    assert!(matches!(
        pool.offline_expand_bucket(rt, key, 2),
        Err(BufferPoolLifecycleError::RealtimeZeroAllocationViolation {
            callback_id: 42,
            kind: RtViolationKind::RealtimeExpandAttempt,
        })
    ));

    let extra_key = mono_16_f32_align128_key();
    let extra_spec = BucketPreallocSpec {
        key: extra_key,
        min_reserved_slots: 1,
        initial_slots: 2,
        max_slots: 4,
        zero_fill_on_acquire: true,
        defer_release_by_default: false,
    };
    assert!(matches!(
        pool.offline_register_bucket(rt, extra_spec),
        Err(BufferPoolLifecycleError::RealtimeZeroAllocationViolation {
            callback_id: 42,
            kind: RtViolationKind::RealtimeBucketRegistrationAttempt,
        })
    ));

    assert!(matches!(
        pool.offline_reclaim_and_shrink(rt, true),
        Err(BufferPoolLifecycleError::RealtimeZeroAllocationViolation {
            callback_id: 42,
            kind: RtViolationKind::RealtimeOfflineReclaimAttempt,
        })
    ));

    let plan = TopologyMigrationPlan {
        target_topology_id: 2,
        grace_epochs: 1,
        required_slots_by_bucket: BTreeMap::new(),
        bridge_handles_to_preserve: BTreeSet::new(),
    };
    assert!(matches!(
        pool.stage_topology_migration(rt, plan),
        Err(BufferPoolLifecycleError::RealtimeZeroAllocationViolation {
            callback_id: 42,
            kind: RtViolationKind::RealtimeTopologyStageAttempt,
        })
    ));
    assert!(matches!(
        pool.abort_staged_topology(rt),
        Err(BufferPoolLifecycleError::RealtimeZeroAllocationViolation {
            callback_id: 42,
            kind: RtViolationKind::RealtimeTopologyAbortAttempt,
        })
    ));

    let Ok(_a) = pool.acquire_lease(rt, key, 1, LeasePurpose::NodeOutput) else {
        assert!(false);
        return;
    };
    let Ok(_b) = pool.acquire_lease(rt, key, 2, LeasePurpose::NodeOutput) else {
        assert!(false);
        return;
    };
    assert!(matches!(
        pool.acquire_lease(rt, key, 3, LeasePurpose::NodeOutput),
        Err(BufferPoolLifecycleError::BucketExhausted { .. })
    ));

    let report = pool.build_audit_report();
    assert_eq!(report.total_rt_violations, 6);
    assert_eq!(
        report
            .rt_violation_counts
            .get(&RtViolationKind::RealtimeBucketExhausted),
        Some(&1)
    );
    assert!(pool.verify_pool_invariants().is_ok());
}

#[test]
fn test_atomic_batch_acquire_rollback_and_node_quota_purge() {
    let mut contract = custom_small_contract(6, 2, 10);
    contract.node_quota_policy.max_leases_per_node = 2;
    let key = stereo_256_key();
    let Ok(mut pool) = AudioGraphBufferPool::from_contract(contract, 1) else {
        assert!(false);
        return;
    };
    let rt = ExecutionThreadContext::RealtimeAudioCallback { callback_id: 3 };

    assert!(matches!(
        pool.acquire_lease_batch(rt, &[]),
        Err(BufferPoolLifecycleError::EmptyBatchRequest)
    ));

    let over_quota_batch = [
        LeaseRequest {
            bucket_key: key,
            owner_node_id: 500,
            purpose: LeasePurpose::NodeOutput,
        },
        LeaseRequest {
            bucket_key: key,
            owner_node_id: 500,
            purpose: LeasePurpose::ScratchMix,
        },
        LeaseRequest {
            bucket_key: key,
            owner_node_id: 500,
            purpose: LeasePurpose::SidechainBus,
        },
    ];
    assert!(matches!(
        pool.acquire_lease_batch(rt, &over_quota_batch),
        Err(BufferPoolLifecycleError::NodeLeaseQuotaExceeded {
            owner_node_id: 500,
            current_leases: 2,
            max_leases: 2,
        })
    ));
    assert_eq!(pool.node_lease_usage(500).active_leases, 0);
    assert_eq!(pool.total_active_payload_bytes(), 0);

    let ok_batch = [
        LeaseRequest {
            bucket_key: key,
            owner_node_id: 500,
            purpose: LeasePurpose::NodeOutput,
        },
        LeaseRequest {
            bucket_key: key,
            owner_node_id: 500,
            purpose: LeasePurpose::ScratchMix,
        },
    ];
    let Ok(handles) = pool.acquire_lease_batch(rt, &ok_batch) else {
        assert!(false);
        return;
    };
    assert_eq!(handles.len(), 2);
    assert_eq!(pool.node_lease_usage(500).active_leases, 2);

    let Ok(purged) = pool.purge_node_leases(500, Some(1)) else {
        assert!(false);
        return;
    };
    assert_eq!(purged, 2);
    assert_eq!(pool.node_lease_usage(500).active_leases, 0);
    assert_eq!(pool.total_deferred_slots(), 2);

    let Ok(handles2) = pool.acquire_lease_batch(rt, &ok_batch) else {
        assert!(false);
        return;
    };
    let Ok(rel_states) = pool.release_lease_batch(&handles2, false, None) else {
        assert!(false);
        return;
    };
    assert_eq!(
        rel_states,
        vec![SlotLifecycleState::Free, SlotLifecycleState::Free]
    );
    assert!(pool.verify_pool_invariants().is_ok());
}

#[test]
fn test_watermark_hysteresis_offline_shrink_budget_and_reactivation() {
    let contract = custom_small_contract(10, 2, 16);
    let key = stereo_256_key();
    let Ok(mut pool) = AudioGraphBufferPool::from_contract(contract, 1) else {
        assert!(false);
        return;
    };
    let rt = ExecutionThreadContext::RealtimeAudioCallback { callback_id: 5 };
    let offline = ExecutionThreadContext::OfflineMaintenance;

    let mut held = Vec::new();
    for i in 0..8 {
        let Ok(h) = pool.acquire_lease(rt, key, 100 + i, LeasePurpose::NodeOutput) else {
            assert!(false);
            return;
        };
        held.push(h);
    }
    let report_warn = pool.build_audit_report();
    assert_eq!(
        report_warn.buckets[&key].watermark_severity,
        WatermarkSeverity::Warning
    );
    assert!(!report_warn.alerts.is_empty());

    let plan_expand = pool.plan_offline_compaction();
    assert!(plan_expand.total_expand_slots > 0);
    assert!(plan_expand.fits_memory_budget);

    if let Some(h) = held.pop() {
        assert!(pool.release_lease(h, false, None).is_ok());
    }
    let report_hyst = pool.build_audit_report();
    assert_eq!(
        report_hyst.buckets[&key].watermark_severity,
        WatermarkSeverity::Advisory
    );

    for h in held {
        assert!(pool.release_lease(h, false, None).is_ok());
    }

    for _ in 0..4 {
        assert!(pool.advance_epoch().is_ok());
    }

    let plan_shrink = pool.plan_offline_compaction();
    assert_eq!(plan_shrink.total_retire_slots, 2);
    assert!(plan_shrink.projected_net_memory_delta_bytes < 0);

    let Ok(shrink_pass1) = pool.offline_reclaim_and_shrink(offline, true) else {
        assert!(false);
        return;
    };
    assert_eq!(shrink_pass1.retired_slots, 2);
    assert!(shrink_pass1.budget_capped);
    assert!(shrink_pass1.released_bytes > 0);

    let retired_slot_idx = 9u32;
    let fake_retired_handle = BufferLeaseHandle {
        bucket_key: key,
        slot_index: retired_slot_idx,
        generation: 1,
        topology_id: 1,
        acquired_epoch: 1,
        owner_node_id: 1,
        purpose: LeasePurpose::NodeOutput,
        zero_filled: true,
    };
    assert_eq!(
        pool.audit_handle(&fake_retired_handle),
        HandleAuditStatus::SlotRetired
    );
    assert!(matches!(
        pool.validate_active_handle(&fake_retired_handle, false),
        Err(BufferPoolLifecycleError::RetiredSlotAccess { slot_index: 9 })
    ));

    let Ok(expanded) = pool.offline_expand_bucket(offline, key, 3) else {
        assert!(false);
        return;
    };
    assert_eq!(expanded, 11);
    let Ok(reactivated_rec) = pool.slot_record(key, 9) else {
        assert!(false);
        return;
    };
    assert_eq!(reactivated_rec.state, SlotLifecycleState::Free);
    assert!(reactivated_rec.generation >= 3);
    assert!(pool.verify_pool_invariants().is_ok());
}

#[test]
fn test_offline_bucket_registration_audit_report_and_determinism() {
    let run_scenario = || -> Result<PoolAuditReport, BufferPoolLifecycleError> {
        let contract = custom_small_contract(4, 2, 8);
        let key = stereo_256_key();
        let extra = mono_16_f32_align128_key();
        let mut pool = AudioGraphBufferPool::from_contract(contract, 1)?;
        let rt = ExecutionThreadContext::RealtimeAudioCallback { callback_id: 9 };
        let offline = ExecutionThreadContext::OfflineMaintenance;

        pool.offline_register_bucket(
            offline,
            BucketPreallocSpec {
                key: extra,
                min_reserved_slots: 2,
                initial_slots: 4,
                max_slots: 8,
                zero_fill_on_acquire: true,
                defer_release_by_default: true,
            },
        )?;

        let h1 = pool.acquire_lease(rt, key, 10, LeasePurpose::NodeOutput)?;
        let h2 = pool.acquire_lease(rt, extra, 20, LeasePurpose::ScratchMix)?;
        let _ = pool.release_lease(h1, false, None)?;
        let _ = pool.release_lease(h2, false, None)?;
        let h3 = pool.acquire_lease(rt, key, 10, LeasePurpose::NodeOutput)?;
        let _ = pool.release_lease(h3, false, None)?;

        let _ = pool.advance_epoch()?;
        let _ = pool.advance_epoch()?;
        let _ = pool.offline_reclaim_and_shrink(offline, false)?;
        let summary = pool.verify_pool_invariants()?;
        assert_eq!(summary.checked_buckets, 2);
        assert_eq!(summary.checked_slots, 8);
        Ok(pool.build_audit_report())
    };

    let Ok(r1) = run_scenario() else {
        assert!(false);
        return;
    };
    let Ok(r2) = run_scenario() else {
        assert!(false);
        return;
    };
    assert_eq!(r1, r2);
    assert_eq!(r1.deterministic_digest, r2.deterministic_digest);
    assert!(r1.alignment_padding_total_bytes > 0);
    assert!(r1.alignment_overhead_bps > 0);
    assert!(r1.peak_active_payload_bytes > 0);
    assert_eq!(r1.fragmentation_grade, FragmentationHealthGrade::Optimal);
    assert!(r1.recorded_event_count > 0);
}

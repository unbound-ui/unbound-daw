use super::*;

#[test]
fn test_tier_key_and_watermark_validation() {
    assert!(SlabTierKey::new(0, 2).is_err());
    assert!(SlabTierKey::new(256, 0).is_err());
    assert!(SlabTierKey::new(32768, 2).is_err());
    assert!(SlabTierKey::new(256, 128).is_err());

    let key = match SlabTierKey::new(256, 2) {
        Ok(k) => k,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(key.samples_per_buffer(), Ok(512));
    assert_eq!(key.bytes_per_buffer(), Ok(2048));
    assert!(key.matches_request(128, 2));
    assert!(!key.matches_request(512, 2));

    assert!(WatermarkPolicy::new(0, 0, 0, 4, 1).is_err());
    assert!(WatermarkPolicy::new(8, 4, 2, 16, 4).is_err());
    assert!(WatermarkPolicy::new(20, 4, 12, 16, 4).is_err());
    assert!(WatermarkPolicy::new(4, 2, 4, 8, 12).is_err());

    let policy = match WatermarkPolicy::new(4, 2, 6, 10, 3) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(policy.needs_replenish(2));
    assert!(!policy.needs_replenish(3));
    assert_eq!(policy.target_replenish_count(2, 4), 4);
    assert_eq!(policy.target_replenish_count(1, 9), 1);
    assert_eq!(policy.target_replenish_count(1, 10), 0);
}

#[test]
fn test_standard_tiers_and_best_fit_selection() {
    let mut pool = match TieredAudioBufferPool::with_standard_tiers() {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(pool.tier_keys().len(), 5);
    assert_eq!(pool.total_rt_allocations(), 0);
    assert_eq!(pool.total_free_slots(), 68);

    let best = pool.select_best_tier(100, 1);
    assert_eq!(
        best,
        Ok(SlabTierKey {
            block_frames: 128,
            channels: 2,
        })
    );

    let surround = pool.select_best_tier(200, 6);
    assert_eq!(
        surround,
        Ok(SlabTierKey {
            block_frames: 256,
            channels: 8,
        })
    );

    assert!(pool.select_best_tier(4096, 2).is_err());
    assert!(pool.select_best_tier(0, 2).is_err());
    assert!(pool.select_best_tier(128, 0).is_err());

    let lease = match pool.borrow_best_fit_rt(100, 2, 42) {
        Ok(l) => l,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(lease.tier.block_frames, 128);
    assert_eq!(lease.tier.channels, 2);
    assert_eq!(lease.owner_tag, 42);
    assert_eq!(pool.total_active_leases(), 1);
    assert_eq!(pool.total_rt_allocations(), 0);
    assert!(pool.return_rt(lease).is_ok());
    assert_eq!(pool.total_active_leases(), 0);
}

#[test]
fn test_zero_alloc_borrow_write_read_return_and_scrub() {
    let mut pool = TieredAudioBufferPool::new();
    let key = match SlabTierKey::new(4, 2) {
        Ok(k) => k,
        Err(e) => return assert!(false, "{e}"),
    };
    let policy = match WatermarkPolicy::new(2, 1, 2, 4, 2) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        pool.register_tier(SlabTierConfig::new(key, policy, "测试立体声"))
            .is_ok()
    );
    assert!(matches!(
        pool.register_tier(SlabTierConfig::new(key, policy, "重复分级")),
        Err(PoolError::DuplicateTier { .. })
    ));

    let lease = match pool.borrow_rt(4, 2, 7) {
        Ok(l) => l,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        pool.write_channel_frame(lease, 0, &[1.0, 2.0, 3.0, 4.0])
            .is_ok()
    );
    assert!(
        pool.write_channel_frame(lease, 1, &[-1.0, -2.0, -3.0, -4.0])
            .is_ok()
    );
    assert!(matches!(
        pool.write_channel_frame(lease, 2, &[0.0, 0.0, 0.0, 0.0]),
        Err(PoolError::InvalidSampleWrite { .. })
    ));
    assert!(matches!(
        pool.write_channel_frame(lease, 0, &[0.0, 0.0]),
        Err(PoolError::InvalidSampleWrite { .. })
    ));

    let read = match pool.read_samples(lease) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(read, &[1.0, 2.0, 3.0, 4.0, -1.0, -2.0, -3.0, -4.0]);

    assert!(pool.return_rt(lease).is_ok());
    assert!(pool.read_samples(lease).is_err());

    let reused = match pool.borrow_rt(4, 2, 8) {
        Ok(l) => l,
        Err(e) => return assert!(false, "{e}"),
    };
    let scrubbed = match pool.read_samples(reused) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(scrubbed.iter().all(|v| *v == 0.0));
    assert_eq!(pool.total_rt_allocations(), 0);
}

#[test]
fn test_double_return_and_stale_epoch_interception() {
    let mut pool = TieredAudioBufferPool::new();
    let key = match SlabTierKey::new(8, 1) {
        Ok(k) => k,
        Err(e) => return assert!(false, "{e}"),
    };
    let policy = match WatermarkPolicy::new(2, 0, 2, 4, 2) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        pool.register_tier(SlabTierConfig::new(key, policy, "单声道"))
            .is_ok()
    );

    let first = match pool.borrow_rt(8, 1, 10) {
        Ok(l) => l,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(pool.return_rt(first).is_ok());

    let dup = pool.return_rt(first);
    assert!(matches!(dup, Err(PoolError::DoubleReturn { .. })));

    let second = match pool.borrow_rt(8, 1, 11) {
        Ok(l) => l,
        Err(e) => return assert!(false, "{e}"),
    };
    let mut forged = second;
    forged.slot_epoch = second.slot_epoch.saturating_add(9);
    let stale = pool.return_rt(forged);
    assert!(matches!(stale, Err(PoolError::SlotEpochMismatch { .. })));

    let mut wrong_tier = second;
    wrong_tier.tier = match SlabTierKey::new(16, 1) {
        Ok(k) => k,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(matches!(
        pool.return_rt(wrong_tier),
        Err(PoolError::TierNotFound { .. })
    ));

    let metrics = match pool.tier_metrics(key) {
        Some(m) => m,
        None => return assert!(false, "缺少分级指标"),
    };
    assert_eq!(metrics.double_returns_blocked, 1);
    assert_eq!(metrics.stale_epoch_blocked, 1);
}

#[test]
fn test_low_watermark_replenish_and_exhaustion() {
    let mut pool = TieredAudioBufferPool::new();
    let key = match SlabTierKey::new(16, 2) {
        Ok(k) => k,
        Err(e) => return assert!(false, "{e}"),
    };
    let policy = match WatermarkPolicy::new(3, 1, 3, 6, 2) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        pool.register_tier(SlabTierConfig::new(key, policy, "低水位测试"))
            .is_ok()
    );

    let l1 = match pool.borrow_rt(16, 2, 1) {
        Ok(l) => l,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(pool.pending_replenish_count(), 0);

    let l2 = match pool.borrow_rt(16, 2, 2) {
        Ok(l) => l,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(pool.pending_replenish_count(), 1);

    let tickets = pool.drain_replenish_tickets();
    assert_eq!(tickets.len(), 1);
    let ticket = &tickets[0];
    assert_eq!(ticket.reason, ReplenishReason::LowWatermark);
    assert_eq!(ticket.requested_slots, 2);

    let added = pool.fulfill_replenish_ticket(ticket);
    assert_eq!(added, Ok(2));

    let metrics = match pool.tier_metrics(key) {
        Some(m) => m,
        None => return assert!(false, "缺少分级指标"),
    };
    assert_eq!(metrics.total_slots, 5);
    assert_eq!(metrics.free_slots, 3);
    assert_eq!(metrics.replenish_slots_added, 2);

    let manual = match pool.run_manual_warmup(key, 1) {
        Ok(t) => t,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(manual.reason, ReplenishReason::ManualWarmup);
    assert_eq!(pool.fulfill_replenish_ticket(&manual), Ok(1));
    assert!(matches!(
        pool.run_manual_warmup(key, 1),
        Err(PoolError::ReplenishExceedsCap { .. })
    ));

    let mut held = vec![l1, l2];
    for i in 0..4 {
        let lease = match pool.borrow_rt(16, 2, 100 + i) {
            Ok(l) => l,
            Err(e) => return assert!(false, "{e}"),
        };
        held.push(lease);
    }
    assert!(matches!(
        pool.borrow_rt(16, 2, 999),
        Err(PoolError::PoolExhausted { .. })
    ));
    for lease in held {
        assert!(pool.return_rt(lease).is_ok());
    }
}

#[test]
fn test_nonblocking_guard_and_leak_audit() {
    let mut pool = TieredAudioBufferPool::new();
    let key = match SlabTierKey::new(32, 2) {
        Ok(k) => k,
        Err(e) => return assert!(false, "{e}"),
    };
    let policy = match WatermarkPolicy::new(4, 1, 3, 8, 2) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(
        pool.register_tier(SlabTierConfig::new(key, policy, "泄漏审计"))
            .is_ok()
    );

    pool.set_tick(10);
    let old_lease = match pool.borrow_rt(32, 2, 55) {
        Ok(l) => l,
        Err(e) => return assert!(false, "{e}"),
    };
    pool.advance_tick(50);
    let fresh_lease = match pool.borrow_rt(32, 2, 66) {
        Ok(l) => l,
        Err(e) => return assert!(false, "{e}"),
    };
    pool.advance_tick(10);
    assert_eq!(pool.current_tick(), 70);

    pool.begin_nonblocking_guard();
    assert_eq!(pool.borrow_rt(32, 2, 77), Err(PoolError::PoolBusy));
    assert_eq!(pool.return_rt(fresh_lease), Err(PoolError::PoolBusy));
    pool.end_nonblocking_guard();

    let report = pool.audit_leaks(30);
    assert!(report.has_leaks());
    assert_eq!(report.total_active_leases, 2);
    assert_eq!(report.total_leaked_leases, 1);
    assert_eq!(report.entries[0].lease_id, old_lease.lease_id);
    assert_eq!(report.entries[0].age_ticks, 60);
    assert_eq!(report.entries[0].owner_tag, 55);
    assert_eq!(report.leaks_by_tier.get(&key), Some(&1));

    assert!(pool.return_rt(old_lease).is_ok());
    assert!(pool.return_rt(fresh_lease).is_ok());
    let clean = pool.audit_leaks(30);
    assert!(!clean.has_leaks());
    assert_eq!(clean.total_active_leases, 0);
}

#[test]
fn test_error_messages_are_chinese() {
    let errors = [
        PoolError::InvalidBlockFrames { frames: 0 },
        PoolError::InvalidChannelCount { channels: 0 },
        PoolError::PoolBusy,
        PoolError::SampleSliceOverflow,
        PoolError::InvalidLease { lease_id: 9 },
        PoolError::InvalidTicket { ticket_id: 3 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

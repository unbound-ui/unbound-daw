use super::*;

fn sample_packet(
    source_id: &str,
    sequence_id: u64,
    timetag: NtpTimetag,
    received_at: NtpTimetag,
    priority: BundlePriorityClass,
) -> OscBundlePacket {
    OscBundlePacket {
        source_id: source_id.to_string(),
        sequence_id,
        timetag,
        received_at,
        element_count: 1,
        byte_size: 48,
        address_prefix: "/live/cue".to_string(),
        priority,
    }
}

#[test]
fn ntp_timetag_roundtrip_and_immediate() {
    let imm = NtpTimetag::immediate();
    assert!(imm.is_immediate());
    assert_eq!(imm.to_raw(), 1);
    assert_eq!(NtpTimetag::from_be_bytes(imm.to_be_bytes()), imm);

    let tag = NtpTimetag::from_parts(12345, 0x8000_0000);
    assert_eq!(tag.seconds(), 12345);
    assert_eq!(tag.fraction(), 0x8000_0000);
    assert_eq!(NtpTimetag::from_be_bytes(tag.to_be_bytes()), tag);
    assert!(!tag.is_immediate());
    assert!(!tag.is_zero());
}

#[test]
fn ntp_timetag_epoch_wraparound_signed_delta() {
    let before_wrap = NtpTimetag::from_parts(u32::MAX, 0xF000_0000);
    let after_wrap = before_wrap.wrapping_add_micros(250_000);
    let delta = after_wrap.signed_micros_from(before_wrap);
    assert!(delta >= 249_990 && delta <= 250_010);
    let back_delta = before_wrap.signed_micros_from(after_wrap);
    assert!(back_delta <= -249_990 && back_delta >= -250_010);
}

#[test]
fn policy_validation_rejects_invalid_bounds() {
    let mut p = OscJitterPolicy::default_live_stage();
    p.max_queue_capacity = 0;
    assert_eq!(
        OscBundleJitterQueue::new(p).err(),
        Some(OscJitterError::ZeroQueueCapacity)
    );

    let mut p2 = OscJitterPolicy::default_live_stage();
    p2.late_grace_us = p2.lookahead_window_us + 1;
    assert!(matches!(
        OscBundleJitterQueue::new(p2).err(),
        Some(OscJitterError::InvalidWindowBounds { .. })
    ));
}

#[test]
fn schedules_out_of_order_packets_in_ntp_and_priority_order() -> Result<(), OscJitterError> {
    let mut policy = OscJitterPolicy::default_live_stage();
    policy.reorder_policy = OutOfOrderPolicy::InsertByTimetag;
    let mut queue = OscBundleJitterQueue::new(policy)?;
    let now = NtpTimetag::from_millis(10_000);

    let t3 = now.wrapping_add_micros(3_000);
    let t1 = now.wrapping_add_micros(1_000);
    let t2 = now.wrapping_add_micros(2_000);

    let p3 = sample_packet("node-a", 3, t3, now, BundlePriorityClass::Telemetry);
    let p1_low = sample_packet(
        "node-a",
        1,
        t1,
        now,
        BundlePriorityClass::ParameterAutomation,
    );
    let p1_crit = sample_packet("node-a", 4, t1, now, BundlePriorityClass::CriticalControl);
    let p2 = sample_packet("node-a", 2, t2, now, BundlePriorityClass::CueTrigger);

    queue.enqueue(p3, now)?;
    queue.enqueue(p1_low, now)?;
    queue.enqueue(p1_crit, now)?;
    queue.enqueue(p2, now)?;

    assert_eq!(queue.len(), 4);
    assert_eq!(queue.peek_next_timetag(), Some(t1));

    let batch = queue.drain_due(t3.wrapping_add_micros(500))?;
    let seqs: Vec<u64> = batch.entries.iter().map(|e| e.packet.sequence_id).collect();
    assert_eq!(seqs, vec![4, 1, 2, 3]);
    assert_eq!(queue.stats().dispatched_total, 4);
    queue.verify_invariants()?;
    Ok(())
}

#[test]
fn immediate_priority_ordering_modes() -> Result<(), OscJitterError> {
    let now = NtpTimetag::from_millis(5_000);
    let due_tag = now.wrapping_add_micros(100);

    let mut before_policy = OscJitterPolicy::default_live_stage();
    before_policy.immediate_priority = ImmediatePriority::BeforeScheduled;
    let mut q_before = OscBundleJitterQueue::new(before_policy)?;
    q_before.enqueue(
        sample_packet("a", 1, due_tag, now, BundlePriorityClass::CriticalControl),
        now,
    )?;
    q_before.enqueue(
        sample_packet(
            "a",
            2,
            NtpTimetag::immediate(),
            now,
            BundlePriorityClass::Telemetry,
        ),
        now,
    )?;
    let b1 = q_before.drain_due(due_tag)?;
    let seqs_before: Vec<u64> = b1.entries.iter().map(|e| e.packet.sequence_id).collect();
    assert_eq!(seqs_before, vec![2, 1]);

    let mut after_policy = OscJitterPolicy::default_live_stage();
    after_policy.immediate_priority = ImmediatePriority::AfterDueScheduled;
    let mut q_after = OscBundleJitterQueue::new(after_policy)?;
    q_after.enqueue(
        sample_packet("a", 1, due_tag, now, BundlePriorityClass::CriticalControl),
        now,
    )?;
    q_after.enqueue(
        sample_packet(
            "a",
            2,
            NtpTimetag::immediate(),
            now,
            BundlePriorityClass::Telemetry,
        ),
        now,
    )?;
    let b2 = q_after.drain_due(due_tag)?;
    let seqs_after: Vec<u64> = b2.entries.iter().map(|e| e.packet.sequence_id).collect();
    assert_eq!(seqs_after, vec![1, 2]);
    Ok(())
}

#[test]
fn late_packet_drop_and_grace_clamping() -> Result<(), OscJitterError> {
    let now = NtpTimetag::from_millis(20_000);
    let mut queue = OscBundleJitterQueue::new(OscJitterPolicy::default_live_stage())?;

    let within_grace = now.wrapping_sub_micros(2_000);
    let o1 = queue.enqueue(
        sample_packet(
            "stage-a",
            1,
            within_grace,
            now,
            BundlePriorityClass::CueTrigger,
        ),
        now,
    )?;
    assert!(matches!(o1, EnqueueOutcome::ClampedToNow { .. }));

    let too_late = now.wrapping_sub_micros(8_000);
    let o2 = queue.enqueue(
        sample_packet("stage-a", 2, too_late, now, BundlePriorityClass::CueTrigger),
        now,
    )?;
    assert_eq!(
        o2,
        EnqueueOutcome::Dropped {
            reason: DropReason::LateBeyondGrace
        }
    );
    assert_eq!(queue.stats().clamped_total, 1);
    assert_eq!(queue.stats().dropped_late_total, 1);
    assert_eq!(queue.audit_log().len(), 1);
    Ok(())
}

#[test]
fn late_packet_drop_immediately_policy() -> Result<(), OscJitterError> {
    let mut policy = OscJitterPolicy::default_live_stage();
    policy.drop_policy = LatePacketPolicy::DropImmediately;
    let mut queue = OscBundleJitterQueue::new(policy)?;
    let now = NtpTimetag::from_millis(3_000);
    let late = now.wrapping_sub_micros(500);
    let outcome = queue.enqueue(
        sample_packet("s", 10, late, now, BundlePriorityClass::ParameterAutomation),
        now,
    )?;
    assert_eq!(
        outcome,
        EnqueueOutcome::Dropped {
            reason: DropReason::LateImmediateDropPolicy
        }
    );
    Ok(())
}

#[test]
fn reorder_window_drops_stale_and_accepts_recent() -> Result<(), OscJitterError> {
    let mut policy = OscJitterPolicy::default_live_stage();
    policy.drop_policy = LatePacketPolicy::ClampToNow;
    policy.reorder_policy = OutOfOrderPolicy::AcceptWithinReorderWindow { window_us: 4_000 };
    let mut queue = OscBundleJitterQueue::new(policy)?;
    let t0 = NtpTimetag::from_millis(50_000);
    let t_high = t0.wrapping_add_micros(10_000);

    queue.enqueue(
        sample_packet("src", 1, t_high, t0, BundlePriorityClass::CueTrigger),
        t0,
    )?;
    let _ = queue.drain_due(t_high)?;

    let ok_tag = t_high.wrapping_sub_micros(2_000);
    let o_ok = queue.enqueue(
        sample_packet("src", 2, ok_tag, t_high, BundlePriorityClass::CueTrigger),
        t_high,
    )?;
    assert!(matches!(o_ok, EnqueueOutcome::ClampedToNow { .. }));
    assert_eq!(queue.stats().out_of_order_accepted_total, 1);

    let stale_tag = t_high.wrapping_sub_micros(6_000);
    let o_stale = queue.enqueue(
        sample_packet("src", 3, stale_tag, t_high, BundlePriorityClass::CueTrigger),
        t_high,
    )?;
    assert_eq!(
        o_stale,
        EnqueueOutcome::Dropped {
            reason: DropReason::OutOfOrderOutsideWindow
        }
    );
    Ok(())
}

#[test]
fn far_future_and_duplicate_packets_rejected() -> Result<(), OscJitterError> {
    let mut queue = OscBundleJitterQueue::new(OscJitterPolicy::default_live_stage())?;
    let now = NtpTimetag::from_millis(1_000);
    let far = now.wrapping_add_micros(20_000_000);

    let o_far = queue.enqueue(
        sample_packet("src", 1, far, now, BundlePriorityClass::Telemetry),
        now,
    )?;
    assert_eq!(
        o_far,
        EnqueueOutcome::Dropped {
            reason: DropReason::FarFutureExceeded
        }
    );

    let valid = now.wrapping_add_micros(5_000);
    queue.enqueue(
        sample_packet("src", 9, valid, now, BundlePriorityClass::CueTrigger),
        now,
    )?;
    let o_dup = queue.enqueue(
        sample_packet("src", 9, valid, now, BundlePriorityClass::CueTrigger),
        now,
    )?;
    assert_eq!(
        o_dup,
        EnqueueOutcome::Dropped {
            reason: DropReason::DuplicateSequence
        }
    );
    assert_eq!(queue.stats().dropped_far_future_total, 1);
    assert_eq!(queue.stats().dropped_duplicate_total, 1);
    Ok(())
}

#[test]
fn overflow_eviction_and_burst_limit() -> Result<(), OscJitterError> {
    let mut policy = OscJitterPolicy::default_live_stage();
    policy.max_queue_capacity = 2;
    policy.max_bundles_per_timetag = 2;
    policy.overflow_policy = QueueOverflowPolicy::DropOldestNonImmediate;
    let mut queue = OscBundleJitterQueue::new(policy)?;
    let now = NtpTimetag::from_millis(8_000);

    let t1 = now.wrapping_add_micros(1_000);
    let t2 = now.wrapping_add_micros(2_000);
    let t3 = now.wrapping_add_micros(3_000);

    queue.enqueue(
        sample_packet("n", 1, t1, now, BundlePriorityClass::CueTrigger),
        now,
    )?;
    queue.enqueue(
        sample_packet("n", 2, t2, now, BundlePriorityClass::CueTrigger),
        now,
    )?;
    let evicted = queue.enqueue(
        sample_packet("n", 3, t3, now, BundlePriorityClass::CueTrigger),
        now,
    )?;
    assert!(matches!(
        evicted,
        EnqueueOutcome::EvictedAndScheduled {
            evicted_sequence_id: 1,
            evicted_reason: DropReason::QueueEvictedOldest,
            ..
        }
    ));
    assert_eq!(queue.len(), 2);
    assert_eq!(queue.stats().evicted_total, 1);
    queue.verify_invariants()?;
    Ok(())
}

#[test]
fn drain_by_source_and_clock_regression() -> Result<(), OscJitterError> {
    let mut queue = OscBundleJitterQueue::new(OscJitterPolicy::default_live_stage())?;
    let now = NtpTimetag::from_millis(12_000);
    let future = now.wrapping_add_micros(5_000);

    queue.enqueue(
        sample_packet(
            "primary",
            1,
            future,
            now,
            BundlePriorityClass::CriticalControl,
        ),
        now,
    )?;
    queue.enqueue(
        sample_packet(
            "standby",
            2,
            future,
            now,
            BundlePriorityClass::CriticalControl,
        ),
        now,
    )?;
    let removed = queue.drain_by_source("primary", now);
    assert_eq!(removed, 1);
    assert_eq!(queue.len(), 1);
    let snap = queue.snapshot_pending_by_source();
    assert_eq!(snap.get("primary"), None);
    assert_eq!(snap.get("standby"), Some(&1));

    let earlier = now.wrapping_sub_micros(500);
    let err = queue.drain_due(earlier).err();
    assert!(matches!(
        err,
        Some(OscJitterError::ClockRegressionDetected { .. })
    ));
    queue.verify_invariants()?;
    Ok(())
}

#[test]
fn error_display_messages_are_chinese() {
    let err = OscJitterError::EmptySourceId;
    assert!(err.to_string().contains("不能为空"));
    let drop_msg = DropReason::LateBeyondGrace.to_string();
    assert!(drop_msg.contains("宽限窗口"));
    let imm_msg = NtpTimetag::immediate().to_string();
    assert!(imm_msg.contains("立即执行"));
}

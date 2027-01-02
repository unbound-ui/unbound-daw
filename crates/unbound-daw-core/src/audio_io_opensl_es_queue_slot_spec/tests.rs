use super::{
    CallbackVerdict, OpenSlQueueSpec, PerformanceMode, QueueDirection, QueueSlotEntry,
    QueueSlotError, QueueSlotRegistry, QueueSnapshot, SampleFormat, SlotState, WatermarkZone,
    audit_queue_snapshot, evaluate_watermark, frames_to_micros, plan_callback_action,
    slot_buffer_bytes, validate_queue_spec, validate_snapshot,
};
use std::collections::BTreeSet;

fn base_spec() -> OpenSlQueueSpec {
    let mut supported = BTreeSet::new();
    supported.insert(44_100);
    supported.insert(48_000);
    OpenSlQueueSpec {
        queue_name: String::from("android-opensl-play"),
        direction: QueueDirection::Playback,
        performance_mode: PerformanceMode::LowLatency,
        sample_rate_hz: 48_000,
        channel_count: 2,
        sample_format: SampleFormat::Pcm16Le,
        native_burst_frames: 192,
        frames_per_slot: 384,
        slot_count: 6,
        low_watermark_slots: 2,
        target_fill_slots: 3,
        high_watermark_slots: 5,
        max_total_latency_us: 30_000,
        callback_deadline_ratio_bps: 7_500,
        allow_partial_last_slot: false,
        supported_sample_rates_hz: supported,
    }
}

fn make_snapshot(states: &[SlotState], frames: u32) -> QueueSnapshot {
    let mut slots = Vec::with_capacity(states.len());
    for (idx, &state) in states.iter().enumerate() {
        let valid_frames = if state == SlotState::Free { 0 } else { frames };
        let sequence = if state == SlotState::Free {
            0
        } else {
            (idx as u64) + 1
        };
        slots.push(QueueSlotEntry {
            slot_index: idx,
            state,
            valid_frames,
            sequence,
        });
    }
    QueueSnapshot {
        slots,
        total_callbacks: 120,
        underrun_events: 0,
        overrun_events: 0,
    }
}

#[test]
fn valid_spec_and_math_helpers() {
    let spec = base_spec();
    assert_eq!(validate_queue_spec(&spec), Ok(()));
    assert_eq!(slot_buffer_bytes(&spec), Ok(1_536));
    assert_eq!(frames_to_micros(384, 48_000), Ok(8_000));
}

#[test]
fn rejects_invalid_spec_boundaries() {
    let mut bad_name = base_spec();
    bad_name.queue_name = String::from("   ");
    assert_eq!(
        validate_queue_spec(&bad_name),
        Err(QueueSlotError::EmptyQueueName)
    );

    let mut bad_align = base_spec();
    bad_align.frames_per_slot = 400;
    assert_eq!(
        validate_queue_spec(&bad_align),
        Err(QueueSlotError::SlotFramesNotAligned {
            frames: 400,
            burst: 192
        })
    );

    let mut bad_watermark = base_spec();
    bad_watermark.low_watermark_slots = 4;
    bad_watermark.target_fill_slots = 3;
    assert_eq!(
        validate_queue_spec(&bad_watermark),
        Err(QueueSlotError::WatermarkOrderInvalid {
            low: 4,
            target: 3,
            high: 5,
            count: 6
        })
    );

    let mut bad_latency = base_spec();
    bad_latency.max_total_latency_us = 10_000;
    assert_eq!(
        validate_queue_spec(&bad_latency),
        Err(QueueSlotError::LatencyBudgetExceeded {
            target_us: 24_000,
            max_us: 10_000
        })
    );
}

#[test]
fn validates_snapshot_indices_sequences_and_partial_policy() {
    let spec = base_spec();
    let mut dup_idx = make_snapshot(
        &[
            SlotState::InFlight,
            SlotState::Queued,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
        ],
        384,
    );
    dup_idx.slots[1].slot_index = 0;
    assert_eq!(
        validate_snapshot(&spec, &dup_idx),
        Err(QueueSlotError::DuplicateSlotIndex { index: 0 })
    );

    let mut partial = make_snapshot(
        &[
            SlotState::InFlight,
            SlotState::Queued,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
        ],
        384,
    );
    partial.slots[1].valid_frames = 128;
    assert_eq!(
        validate_snapshot(&spec, &partial),
        Err(QueueSlotError::PartialSlotForbidden {
            index: 1,
            valid_frames: 128,
            capacity_frames: 384
        })
    );

    let mut allow_partial = spec.clone();
    allow_partial.allow_partial_last_slot = true;
    assert_eq!(validate_snapshot(&allow_partial, &partial), Ok(()));

    let mut free_nonempty = make_snapshot(
        &[
            SlotState::InFlight,
            SlotState::Queued,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
        ],
        384,
    );
    free_nonempty.slots[2].valid_frames = 16;
    assert_eq!(
        validate_snapshot(&spec, &free_nonempty),
        Err(QueueSlotError::FreeSlotNotEmpty {
            index: 2,
            valid_frames: 16
        })
    );
}

#[test]
fn evaluates_watermark_zones_and_deadline_warning() {
    let spec = base_spec();

    let underrun = make_snapshot(
        &[
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
        ],
        384,
    );
    let eval_u = evaluate_watermark(&spec, &underrun);
    assert!(eval_u.is_ok());
    if let Ok(ev) = eval_u {
        assert_eq!(ev.zone, WatermarkZone::Underrun);
        assert_eq!(ev.verdict, CallbackVerdict::RecoverUnderrun);
        assert_eq!(ev.recommended_enqueue_slots, 3);
    }

    let low = make_snapshot(
        &[
            SlotState::InFlight,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
        ],
        384,
    );
    let eval_l = evaluate_watermark(&spec, &low);
    assert!(eval_l.is_ok());
    if let Ok(ev) = eval_l {
        assert_eq!(ev.zone, WatermarkZone::Low);
        assert_eq!(ev.verdict, CallbackVerdict::EnqueueMore);
        assert_eq!(ev.recommended_enqueue_slots, 2);
    }

    let nominal = make_snapshot(
        &[
            SlotState::InFlight,
            SlotState::Queued,
            SlotState::Queued,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
        ],
        384,
    );
    let eval_n = plan_callback_action(&spec, &nominal, 7_000);
    assert!(eval_n.is_ok());
    if let Ok(ev) = eval_n {
        assert_eq!(ev.zone, WatermarkZone::Nominal);
        assert_eq!(ev.verdict, CallbackVerdict::Hold);
        assert_eq!(ev.callback_budget_us, 6_000);
        assert!(ev.note_zh.contains("超过截止预算"));
    }

    let overrun = make_snapshot(
        &[
            SlotState::InFlight,
            SlotState::Queued,
            SlotState::Queued,
            SlotState::Queued,
            SlotState::Queued,
            SlotState::Queued,
        ],
        384,
    );
    let eval_o = evaluate_watermark(&spec, &overrun);
    assert!(eval_o.is_ok());
    if let Ok(ev) = eval_o {
        assert_eq!(ev.zone, WatermarkZone::Overrun);
        assert_eq!(ev.verdict, CallbackVerdict::RecoverOverrun);
        assert_eq!(ev.recommended_enqueue_slots, 0);
    }
}

#[test]
fn audits_pool_summary_and_warnings() {
    let mut spec = base_spec();
    spec.slot_count = 10;
    spec.high_watermark_slots = 8;
    spec.max_total_latency_us = 60_000;

    let mut snap = make_snapshot(
        &[
            SlotState::InFlight,
            SlotState::Queued,
            SlotState::Queued,
            SlotState::Filling,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
            SlotState::Free,
        ],
        384,
    );
    snap.underrun_events = 2;
    snap.overrun_events = 1;

    let report = audit_queue_snapshot(&spec, &snap);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.slot_bytes, 1_536);
        assert_eq!(rep.total_pool_bytes, 15_360);
        assert_eq!(rep.slot_duration_us, 8_000);
        assert_eq!(rep.total_capacity_us, 80_000);
        assert_eq!(rep.target_latency_us, 24_000);
        assert_eq!(rep.state_counts.get(&SlotState::Queued), Some(&2));
        assert_eq!(rep.state_counts.get(&SlotState::Free), Some(&6));
        assert_eq!(rep.warnings_zh.len(), 3);
    }
}

#[test]
fn registry_manages_specs_deterministically() {
    let mut reg = QueueSlotRegistry::new();
    assert!(reg.is_empty());

    let mut s1 = base_spec();
    s1.queue_name = String::from("capture-main");
    s1.direction = QueueDirection::Capture;

    let s2 = base_spec();
    assert_eq!(reg.register(s2.clone()), Ok(()));
    assert_eq!(reg.register(s1), Ok(()));
    assert_eq!(
        reg.register(s2),
        Err(QueueSlotError::DuplicateQueueName {
            name: String::from("android-opensl-play")
        })
    );
    assert_eq!(reg.len(), 2);
    assert_eq!(
        reg.names(),
        vec![
            String::from("android-opensl-play"),
            String::from("capture-main")
        ]
    );
    assert!(reg.get("capture-main").is_some());
    assert!(reg.remove("capture-main").is_ok());
    assert_eq!(
        reg.remove("missing"),
        Err(QueueSlotError::QueueNotFound {
            name: String::from("missing")
        })
    );
}

use super::{
    AtomicControlWord, BufferMode, BufferSpecError, ChannelConfig, ChannelHealthStatus,
    ConflictDropKind, ControlWordSnapshot, DeferredReclaimQueue, PluginParameterValue,
    PluginStateSnapshot, PluginStateTripleBufferChannel, ReclaimPolicy, SlotIndex, SlotRole,
    SnapshotValidationConfig, SpecViolationSeverity,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

fn build_snapshot(plugin_id: &str, preset: &str, gain: f64, bypass: bool) -> PluginStateSnapshot {
    let mut params = BTreeMap::new();
    if let Ok(val) = PluginParameterValue::from_f64(gain) {
        params.insert(1, val);
    }
    params.insert(2, PluginParameterValue::Integer(48_000));
    params.insert(3, PluginParameterValue::Toggle(bypass));
    params.insert(4, PluginParameterValue::ChoiceIndex(2));
    PluginStateSnapshot::new(plugin_id, preset, params, bypass)
}

#[test]
fn slot_index_and_mode_metadata_are_valid() {
    assert_eq!(
        SlotIndex::all(),
        [SlotIndex::Slot0, SlotIndex::Slot1, SlotIndex::Slot2]
    );
    assert_eq!(SlotIndex::from_u8(0), Ok(SlotIndex::Slot0));
    assert_eq!(SlotIndex::from_u8(1), Ok(SlotIndex::Slot1));
    assert_eq!(SlotIndex::from_u8(2), Ok(SlotIndex::Slot2));
    let invalid = SlotIndex::from_u8(3);
    assert!(matches!(
        invalid,
        Err(BufferSpecError::InvalidSlotIndex { raw: 3 })
    ));
    if let Err(err) = invalid {
        assert!(err.to_string().contains("非法缓冲槽位索引"));
    }

    assert_eq!(BufferMode::TripleBufferWaitFree.slot_count(), 3);
    assert_eq!(BufferMode::DoubleBufferFallback.slot_count(), 2);
    assert!(
        BufferMode::TripleBufferWaitFree
            .label_zh()
            .contains("三缓冲")
    );
    assert!(
        BufferMode::DoubleBufferFallback
            .label_zh()
            .contains("双缓冲")
    );
    assert!(SlotRole::FrontAudioRead.label_zh().contains("前台"));
    assert!(SlotRole::StagingPublished.label_zh().contains("中转"));
    assert!(SlotRole::BackUiWrite.label_zh().contains("后台"));
}

#[test]
fn control_word_pack_unpack_and_invariants_work() {
    let snap = ControlWordSnapshot {
        front_slot: SlotIndex::Slot0,
        staging_slot: SlotIndex::Slot1,
        back_slot: SlotIndex::Slot2,
        dirty: true,
        reader_active: true,
        publish_epoch: 12_345,
    };
    let packed = snap.pack();
    assert!(packed.is_ok());
    if let Ok(raw) = packed {
        let unpacked = ControlWordSnapshot::unpack(raw);
        assert_eq!(unpacked, Ok(snap));
    }
    assert_eq!(snap.role_of(SlotIndex::Slot0), SlotRole::FrontAudioRead);
    assert_eq!(snap.role_of(SlotIndex::Slot1), SlotRole::StagingPublished);
    assert_eq!(snap.role_of(SlotIndex::Slot2), SlotRole::BackUiWrite);

    let broken = ControlWordSnapshot {
        front_slot: SlotIndex::Slot1,
        staging_slot: SlotIndex::Slot1,
        back_slot: SlotIndex::Slot2,
        dirty: false,
        reader_active: false,
        publish_epoch: 1,
    };
    let broken_res = broken.pack();
    assert!(matches!(
        broken_res,
        Err(BufferSpecError::SlotInvariantBroken {
            front: 1,
            staging: 1,
            back: 2
        })
    ));
    if let Err(err) = broken_res {
        assert!(err.to_string().contains("三缓冲槽位互斥不变量被破坏"));
    }

    let overflow = ControlWordSnapshot {
        front_slot: SlotIndex::Slot0,
        staging_slot: SlotIndex::Slot1,
        back_slot: SlotIndex::Slot2,
        dirty: false,
        reader_active: false,
        publish_epoch: u64::MAX,
    };
    assert!(matches!(
        overflow.pack(),
        Err(BufferSpecError::EpochOverflow { .. })
    ));
}

#[test]
fn atomic_control_word_triple_buffer_state_machine_rotates_cleanly() {
    let control = AtomicControlWord::default();
    let initial = control.load_snapshot();
    assert!(initial.is_ok());
    if let Ok(s) = initial {
        assert_eq!(s.front_slot, SlotIndex::Slot0);
        assert_eq!(s.staging_slot, SlotIndex::Slot1);
        assert_eq!(s.back_slot, SlotIndex::Slot2);
        assert!(!s.dirty);
        assert!(!s.reader_active);
        assert_eq!(s.publish_epoch, 0);
    }

    let first_acq = control.audio_wait_free_acquire();
    assert!(first_acq.is_ok());
    if let Ok(res) = first_acq {
        assert!(!res.swapped);
        assert_eq!(res.active_slot, SlotIndex::Slot0);
        assert_eq!(res.observed_epoch, 0);
        assert_eq!(res.cas_attempts, 1);
    }
    assert!(matches!(
        control.audio_wait_free_acquire(),
        Err(BufferSpecError::AudioReaderAlreadyActive)
    ));
    assert!(control.audio_release_read().is_ok());
    assert!(matches!(
        control.audio_release_read(),
        Err(BufferSpecError::AudioReaderNotActive)
    ));

    let pub1 = control.publish_swap_back_and_staging();
    assert!(pub1.is_ok());
    if let Ok(tr) = pub1 {
        assert_eq!(tr.previous_epoch, 0);
        assert_eq!(tr.published_epoch, 1);
        assert_eq!(tr.published_slot, SlotIndex::Slot2);
        assert_eq!(tr.next_back_slot, SlotIndex::Slot1);
        assert!(!tr.overwrote_unconsumed);
    }

    let pub2 = control.publish_swap_back_and_staging();
    assert!(pub2.is_ok());
    if let Ok(tr) = pub2 {
        assert_eq!(tr.published_epoch, 2);
        assert!(tr.overwrote_unconsumed);
        assert_eq!(tr.published_slot, SlotIndex::Slot1);
        assert_eq!(tr.next_back_slot, SlotIndex::Slot2);
    }

    let acq2 = control.audio_wait_free_acquire();
    assert!(acq2.is_ok());
    if let Ok(res) = acq2 {
        assert!(res.swapped);
        assert_eq!(res.previous_front_slot, SlotIndex::Slot0);
        assert_eq!(res.active_slot, SlotIndex::Slot1);
        assert_eq!(res.observed_epoch, 2);
    }
    assert!(control.audio_release_read().is_ok());
}

#[test]
fn snapshot_validation_and_parameter_diff_work() {
    let cfg = SnapshotValidationConfig::standard();
    assert!(cfg.validate().is_ok());
    assert!(PluginParameterValue::from_f64(f64::NAN).is_err());
    assert!(PluginParameterValue::from_f64(f64::INFINITY).is_err());
    let neg_zero = PluginParameterValue::from_f64(-0.0);
    assert_eq!(neg_zero, PluginParameterValue::from_f64(0.0));
    if let Ok(val) = neg_zero {
        assert_eq!(val.as_f64(), Some(0.0));
    }
    assert_eq!(PluginParameterValue::Integer(7).as_f64(), None);

    let snap_a = build_snapshot("eq-pro", "默认", -3.5, false);
    let mut snap_b = build_snapshot("eq-pro", "人声增强", 1.5, true);
    snap_b
        .parameters
        .insert(99, PluginParameterValue::Toggle(true));
    assert!(snap_a.validate(&cfg).is_ok());
    assert!(snap_b.validate(&cfg).is_ok());
    let diff = snap_a.diff_parameter_ids(&snap_b);
    assert!(diff.contains(&1));
    assert!(diff.contains(&3));
    assert!(diff.contains(&99));
    assert!(!diff.contains(&2));

    let empty_id = build_snapshot("   ", "空标识", 0.0, false);
    assert!(matches!(
        empty_id.validate(&cfg),
        Err(BufferSpecError::InvalidSnapshot { .. })
    ));

    let bad_cfg = SnapshotValidationConfig {
        max_parameters: 0,
        max_heap_bytes: 128,
        max_preset_name_bytes: 64,
    };
    assert!(matches!(
        bad_cfg.validate(),
        Err(BufferSpecError::InvalidConfig { .. })
    ));
}

#[test]
fn deferred_reclaim_queue_respects_epoch_lag_active_reader_and_budget() {
    let policy = ReclaimPolicy {
        max_pending_entries: 4,
        max_pending_bytes: 8192,
        min_epoch_lag: 2,
        max_reclaim_per_tick: 1,
    };
    let queue_res = DeferredReclaimQueue::new(policy);
    assert!(queue_res.is_ok());
    if let Ok(mut queue) = queue_res {
        assert_eq!(queue.policy().min_epoch_lag, 2);
        let s1 = build_snapshot("comp-v1", "底鼓", -6.0, false);
        let s2 = build_snapshot("comp-v1", "军鼓", -4.0, false);
        let s3 = build_snapshot("comp-v1", "贝斯", -2.0, false);

        assert!(queue.enqueue_retired(s1, 1, SlotIndex::Slot0).is_ok());
        assert!(queue.enqueue_retired(s2, 2, SlotIndex::Slot1).is_ok());
        let third = queue.enqueue_retired(s3, 3, SlotIndex::Slot2);
        assert!(third.is_ok());

        assert_eq!(queue.pending_entries(), 3);
        assert_eq!(queue.peak_pending_entries(), 3);
        assert!(queue.peak_pending_bytes() > 0);
        assert_eq!(queue.total_enqueued(), 3);

        let by_slot = queue.audit_pending_by_slot();
        assert_eq!(by_slot.get(&SlotIndex::Slot0), Some(&1));
        assert_eq!(by_slot.get(&SlotIndex::Slot1), Some(&1));
        assert_eq!(by_slot.get(&SlotIndex::Slot2), Some(&1));

        let too_early = queue.reclaim_eligible(2, false);
        assert_eq!(too_early.reclaimed_count, 0);
        assert_eq!(too_early.remaining_entries, 3);

        let budgeted = queue.reclaim_eligible(5, false);
        assert_eq!(budgeted.reclaimed_count, 1);
        assert_eq!(budgeted.reclaimed_epochs, vec![1]);
        assert_eq!(budgeted.deferred_due_to_tick_budget, 2);
        assert_eq!(budgeted.remaining_entries, 2);

        let second_tick = queue.reclaim_eligible(5, false);
        assert_eq!(second_tick.reclaimed_count, 1);
        assert_eq!(second_tick.reclaimed_epochs, vec![2]);
        assert_eq!(second_tick.remaining_entries, 1);
        assert_eq!(queue.total_reclaimed(), 2);
        assert!(queue.total_reclaimed_bytes() > 0);
        assert_eq!(queue.backpressure_events(), 0);
    }

    let zero_lag = ReclaimPolicy {
        max_pending_entries: 2,
        max_pending_bytes: 4096,
        min_epoch_lag: 0,
        max_reclaim_per_tick: 4,
    };
    if let Ok(mut queue) = DeferredReclaimQueue::new(zero_lag) {
        let s1 = build_snapshot("rev", "大厅", 0.5, false);
        assert!(queue.enqueue_retired(s1, 1, SlotIndex::Slot0).is_ok());
        let blocked = queue.reclaim_eligible(1, true);
        assert_eq!(blocked.reclaimed_count, 0);
        assert_eq!(blocked.deferred_due_to_active_reader, 1);
        let cleared = queue.reclaim_eligible(1, false);
        assert_eq!(cleared.reclaimed_count, 1);
        assert_eq!(cleared.remaining_entries, 0);
    }
}

#[test]
fn channel_publish_audio_read_reclaim_and_conflict_audit_end_to_end() {
    let initial = build_snapshot("synth-lead", "初始音色", 0.0, false);
    let mut cfg = ChannelConfig::standard();
    cfg.reclaim_policy.min_epoch_lag = 1;
    cfg.warn_drop_rate_permille = 300;

    let channel_res = PluginStateTripleBufferChannel::new(initial, cfg);
    assert!(channel_res.is_ok());
    if let Ok(channel) = channel_res {
        let r0 = channel.audio_read_snapshot(|snap, epoch| (snap.preset_name.clone(), epoch));
        assert!(r0.is_ok());
        if let Ok((acq, (preset, epoch))) = r0 {
            assert!(!acq.swapped);
            assert_eq!(preset, "初始音色");
            assert_eq!(epoch, 0);
        }

        let p1 = channel.ui_publish(build_snapshot("synth-lead", "明亮主奏", 1.0, false));
        assert!(p1.is_ok());
        if let Ok(out) = p1 {
            assert_eq!(out.published_epoch, 1);
            assert!(!out.overwrote_unconsumed);
            assert!(!out.retired_snapshot_enqueued);
        }

        let p2 = channel.ui_publish(build_snapshot("synth-lead", "温暖铺底", 2.0, false));
        assert!(p2.is_ok());
        if let Ok(out) = p2 {
            assert_eq!(out.published_epoch, 2);
            assert!(out.overwrote_unconsumed);
        }

        let r1 = channel.audio_read_snapshot(|snap, epoch| (snap.preset_name.clone(), epoch));
        assert!(r1.is_ok());
        if let Ok((acq, (preset, epoch))) = r1 {
            assert!(acq.swapped);
            assert_eq!(preset, "温暖铺底");
            assert_eq!(epoch, 2);
        }

        let p3 = channel.ui_publish(build_snapshot("synth-lead", "酸性贝斯", 3.0, false));
        assert!(p3.is_ok());
        if let Ok(out) = p3 {
            assert_eq!(out.published_epoch, 3);
            assert!(out.retired_snapshot_enqueued);
            assert_eq!(out.pending_reclaim_entries, 1);
        }

        let r2 = channel.audio_read_snapshot(|snap, epoch| (snap.preset_name.clone(), epoch));
        assert!(r2.is_ok());
        if let Ok((acq, (preset, epoch))) = r2 {
            assert!(acq.swapped);
            assert_eq!(preset, "酸性贝斯");
            assert_eq!(epoch, 3);
        }

        let reclaim = channel.ui_reclaim_retired();
        assert!(reclaim.is_ok());
        if let Ok(report) = reclaim {
            assert_eq!(report.reclaimed_count, 1);
            assert_eq!(report.remaining_entries, 0);
        }

        let conflicts = channel.recent_conflict_records();
        assert!(conflicts.is_ok());
        if let Ok(records) = conflicts {
            assert_eq!(records.len(), 1);
            assert_eq!(
                records[0].kind,
                ConflictDropKind::OverwriteUnconsumedStaging
            );
            assert!(records[0].kind.label_zh().contains("覆盖未消费"));
        }

        let conformance = channel.audit_conformance();
        assert!(conformance.is_ok());
        if let Ok(report) = conformance {
            assert!(report.passed);
            assert_eq!(report.mode, BufferMode::TripleBufferWaitFree);
            assert_eq!(report.audio_observed_epoch, 3);
            assert_eq!(report.audio_completed_epoch, 3);
            let diag = report.audit_summary.format_diagnostic_report();
            assert!(diag.contains("通道健康状态="));
            assert!(diag.contains("发布尝试=3"));
            assert!(diag.contains("覆盖未消费=1"));
        }
    }
}

#[test]
fn channel_rejects_invalid_snapshot_and_backpressure_with_chinese_audit() {
    let initial = build_snapshot("limiter", "母带", -0.3, false);
    let mut cfg = ChannelConfig::standard();
    cfg.reclaim_policy.max_pending_entries = 1;
    cfg.reclaim_policy.min_epoch_lag = 10;

    let channel_res = PluginStateTripleBufferChannel::new(initial, cfg);
    assert!(channel_res.is_ok());
    if let Ok(channel) = channel_res {
        let bad_snap = build_snapshot("", "无效", 0.0, false);
        let bad_res = channel.ui_publish(bad_snap);
        assert!(matches!(
            bad_res,
            Err(BufferSpecError::InvalidSnapshot { .. })
        ));

        assert!(
            channel
                .ui_publish(build_snapshot("limiter", "档位1", -1.0, false))
                .is_ok()
        );
        assert!(
            channel
                .ui_publish(build_snapshot("limiter", "档位2", -2.0, false))
                .is_ok()
        );
        assert!(
            channel
                .ui_publish(build_snapshot("limiter", "档位3", -3.0, false))
                .is_ok()
        );
        let bp_res = channel.ui_publish(build_snapshot("limiter", "档位4", -4.0, false));
        assert!(matches!(
            bp_res,
            Err(BufferSpecError::ReclaimBackpressure { .. })
        ));

        let by_slot = channel.audit_pending_by_slot();
        assert!(by_slot.is_ok());
        if let Ok(map) = by_slot {
            let total_pending: usize = map.values().copied().sum();
            assert_eq!(total_pending, 1);
        }

        let summary = channel.audit_summary();
        assert!(summary.is_ok());
        if let Ok(s) = summary {
            assert_eq!(s.validation_rejected_publishes, 1);
            assert_eq!(s.backpressure_rejected_publishes, 1);
            assert_eq!(s.health_status, ChannelHealthStatus::BackpressureWarning);
            assert!(s.health_status.label_zh().contains("背压"));
        }

        let conf = channel.audit_conformance();
        assert!(conf.is_ok());
        if let Ok(report) = conf {
            assert!(report.passed);
            assert!(
                report
                    .violations
                    .iter()
                    .any(|v| v.code == "W61-RECLAIM-BACKPRESSURE"
                        && v.severity == SpecViolationSeverity::Warning)
            );
        }
    }
}

#[test]
fn concurrent_ui_and_audio_threads_remain_wait_free_and_monotonic() {
    let initial = build_snapshot("delay-stereo", "初始", 0.0, false);
    let mut cfg = ChannelConfig::standard();
    cfg.reclaim_policy.max_pending_entries = 512;
    cfg.reclaim_policy.max_reclaim_per_tick = 64;
    cfg.reclaim_policy.min_epoch_lag = 1;
    cfg.warn_drop_rate_permille = 1000;

    let channel_res = PluginStateTripleBufferChannel::new(initial, cfg);
    assert!(channel_res.is_ok());
    if let Ok(channel) = channel_res {
        let shared = Arc::new(channel);
        let done = Arc::new(AtomicBool::new(false));

        let audio_channel = Arc::clone(&shared);
        let audio_done = Arc::clone(&done);
        let audio_handle = thread::spawn(move || {
            let mut last_epoch = 0_u64;
            let mut reads = 0_u64;
            while !audio_done.load(Ordering::Acquire) || reads < 32 {
                let res = audio_channel.audio_read_snapshot(|snap, observed_epoch| {
                    assert_eq!(snap.plugin_id, "delay-stereo");
                    assert!(observed_epoch >= last_epoch);
                    observed_epoch
                });
                assert!(res.is_ok());
                if let Ok((_, observed)) = res {
                    assert!(observed >= last_epoch);
                    last_epoch = observed;
                }
                reads = reads.saturating_add(1);
                if reads > 50_000 {
                    break;
                }
            }
            last_epoch
        });

        for step in 1_u64..=200 {
            let snap = build_snapshot(
                "delay-stereo",
                &format!("快照-{}", step),
                (step as f64) * 0.1,
                step % 2 == 0,
            );
            let res = shared.ui_publish(snap);
            assert!(res.is_ok());
            if step % 4 == 0 {
                let _ = shared.ui_reclaim_retired();
            }
        }
        done.store(true, Ordering::Release);

        let join_res = audio_handle.join();
        assert!(join_res.is_ok());

        let final_read = shared.audio_read_snapshot(|snap, epoch| (snap.revision_epoch, epoch));
        assert!(final_read.is_ok());
        if let Ok((_, (rev, epoch))) = final_read {
            assert_eq!(rev, 200);
            assert_eq!(epoch, 200);
        }

        let _ = shared.ui_reclaim_retired();
        let ctrl = shared.control_snapshot();
        assert!(ctrl.is_ok());
        if let Ok(c) = ctrl {
            assert_eq!(c.publish_epoch, 200);
            assert!(!c.reader_active);
            assert!(c.verify_distinct_slots().is_ok());
        }

        let conf = shared.audit_conformance();
        assert!(conf.is_ok());
        if let Ok(report) = conf {
            assert!(report.passed);
            assert!(report.audit_summary.audio_acquires > 0);
            assert_eq!(report.audit_summary.publish_committed, 200);
        }
    }
}

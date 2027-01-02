use super::*;

fn key_ok(port: u16, ch: u8, note: u8) -> VoiceKey {
    match VoiceKey::new(port, ch, note) {
        Ok(k) => k,
        Err(err) => core::hint::black_box(VoiceKey {
            port_index: port,
            channel: ch,
            key: note.min(MAX_MIDI_KEY),
        })
        .tap_err_msg(&err),
    }
}

trait ErrHelper {
    fn tap_err_msg(self, _err: &VoiceSpecError) -> Self;
}

impl ErrHelper for VoiceKey {
    fn tap_err_msg(self, _err: &VoiceSpecError) -> Self {
        self
    }
}

fn req(
    note_id: u32,
    key: VoiceKey,
    velocity: f64,
    start_sample: u64,
    priority: u8,
) -> VoiceRequest {
    VoiceRequest {
        note_id,
        voice_key: key,
        velocity,
        start_sample,
        priority,
    }
}

#[test]
fn voice_info_flags_roundtrip_and_validation() {
    let flags = VoiceInfoFlags::overlapping_enabled();
    assert!(flags.supports_overlapping_notes);
    assert_eq!(flags.to_raw_bits(), 1);
    assert_eq!(VoiceInfoFlags::from_raw_bits(1), flags);
    assert!(!VoiceInfoFlags::empty().supports_overlapping_notes);

    assert!(matches!(
        ClapVoiceInfo::new(0, 16, flags),
        Err(VoiceSpecError::InvalidVoiceCount { voice_count: 0 })
    ));
    assert!(matches!(
        ClapVoiceInfo::new(32, 16, flags),
        Err(VoiceSpecError::VoiceCountExceedsCapacity {
            voice_count: 32,
            voice_capacity: 16
        })
    ));
    let info = ClapVoiceInfo::new(8, 16, flags);
    assert!(info.is_ok());
}

#[test]
fn config_rejects_overlap_when_plugin_disables_it() {
    let info = match ClapVoiceInfo::new(8, 16, VoiceInfoFlags::empty()) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let cfg = PolyLimitConfig {
        max_host_polyphony: 8,
        steal_policy: VoiceStealPolicy::OldestFirst,
        overlap_policy: OverlappingNotePolicy::AllowIndependent,
        max_per_key_overlap: 2,
        reserve_release_headroom: 0,
        max_audit_entries: 16,
    };
    assert!(matches!(
        VoicePool::new(info, cfg),
        Err(VoiceSpecError::OverlapUnsupportedByPlugin)
    ));
}

#[test]
fn effective_limit_and_headroom_validation() {
    let info = match ClapVoiceInfo::new(12, 32, VoiceInfoFlags::overlapping_enabled()) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let bad_cfg = PolyLimitConfig {
        max_host_polyphony: 8,
        reserve_release_headroom: 8,
        ..PolyLimitConfig::default()
    };
    assert!(matches!(
        VoicePool::new(info, bad_cfg),
        Err(VoiceSpecError::InvalidReserveHeadroom {
            headroom: 8,
            effective_cap: 8
        })
    ));

    let good_cfg = PolyLimitConfig {
        max_host_polyphony: 10,
        reserve_release_headroom: 2,
        ..PolyLimitConfig::default()
    };
    let pool = VoicePool::new(info, good_cfg);
    assert!(pool.is_ok());
    if let Ok(p) = pool {
        assert_eq!(p.effective_limit(), 8);
    }
}

#[test]
fn global_steal_prefer_releasing_then_oldest() {
    let info = match ClapVoiceInfo::new(2, 4, VoiceInfoFlags::overlapping_enabled()) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let cfg = PolyLimitConfig {
        max_host_polyphony: 4,
        steal_policy: VoiceStealPolicy::PreferReleasing,
        overlap_policy: OverlappingNotePolicy::AllowIndependent,
        max_per_key_overlap: 2,
        reserve_release_headroom: 0,
        max_audit_entries: 8,
    };
    let mut pool = match VoicePool::new(info, cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };

    assert!(matches!(
        pool.trigger_note(req(10, key_ok(0, 0, 60), 0.9, 100, 1)),
        Ok(AllocationOutcome::Allocated {
            slot_id: 0,
            effective_limit: 2
        })
    ));
    assert!(matches!(
        pool.trigger_note(req(20, key_ok(0, 0, 64), 0.8, 200, 1)),
        Ok(AllocationOutcome::Allocated {
            slot_id: 1,
            effective_limit: 2
        })
    ));
    assert!(pool.begin_release(20).is_ok());
    assert_eq!(pool.releasing_count(), 1);

    let outcome = pool.trigger_note(req(30, key_ok(0, 0, 67), 0.7, 300, 1));
    assert!(matches!(
        outcome,
        Ok(AllocationOutcome::AllocatedBySteal {
            slot_id: 1,
            stolen_note_id: 20,
            stolen_slot_id: 1,
            reason: PreemptReason::GlobalPolyphonyCap
        })
    ));
    assert_eq!(pool.active_count(), 2);
    assert!(pool.get_voice(10).is_some());
    assert!(pool.get_voice(20).is_none());
    assert!(pool.get_voice(30).is_some());
}

#[test]
fn steal_lowest_velocity_and_lowest_priority() {
    let info = match ClapVoiceInfo::new(2, 2, VoiceInfoFlags::empty()) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let vel_cfg = PolyLimitConfig {
        max_host_polyphony: 2,
        steal_policy: VoiceStealPolicy::LowestVelocity,
        overlap_policy: OverlappingNotePolicy::RejectDuplicateKey,
        max_per_key_overlap: 1,
        reserve_release_headroom: 0,
        max_audit_entries: 4,
    };
    let mut vel_pool = match VoicePool::new(info, vel_cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        vel_pool
            .trigger_note(req(1, key_ok(0, 0, 60), 0.8, 10, 5))
            .is_ok()
    );
    assert!(
        vel_pool
            .trigger_note(req(2, key_ok(0, 0, 62), 0.2, 20, 9))
            .is_ok()
    );
    assert!(matches!(
        vel_pool.trigger_note(req(3, key_ok(0, 0, 64), 0.9, 30, 1)),
        Ok(AllocationOutcome::AllocatedBySteal {
            stolen_note_id: 2,
            ..
        })
    ));

    let prio_cfg = PolyLimitConfig {
        max_host_polyphony: 2,
        steal_policy: VoiceStealPolicy::LowestPriority,
        overlap_policy: OverlappingNotePolicy::RejectDuplicateKey,
        max_per_key_overlap: 1,
        reserve_release_headroom: 0,
        max_audit_entries: 4,
    };
    let mut prio_pool = match VoicePool::new(info, prio_cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        prio_pool
            .trigger_note(req(1, key_ok(0, 0, 60), 0.1, 10, 10))
            .is_ok()
    );
    assert!(
        prio_pool
            .trigger_note(req(2, key_ok(0, 0, 62), 0.9, 20, 2))
            .is_ok()
    );
    assert!(matches!(
        prio_pool.trigger_note(req(3, key_ok(0, 0, 64), 0.5, 30, 8)),
        Ok(AllocationOutcome::AllocatedBySteal {
            stolen_note_id: 2,
            ..
        })
    ));
}

#[test]
fn overlapping_same_key_policies_work_deterministically() {
    let info = match ClapVoiceInfo::new(8, 8, VoiceInfoFlags::overlapping_enabled()) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let cfg = PolyLimitConfig {
        max_host_polyphony: 8,
        steal_policy: VoiceStealPolicy::OldestFirst,
        overlap_policy: OverlappingNotePolicy::StealSameKeyOldest,
        max_per_key_overlap: 2,
        reserve_release_headroom: 0,
        max_audit_entries: 8,
    };
    let mut pool = match VoicePool::new(info, cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let k = key_ok(0, 0, 60);
    assert!(matches!(
        pool.trigger_note(req(100, k, 0.7, 10, 1)),
        Ok(AllocationOutcome::Allocated { .. })
    ));
    assert!(matches!(
        pool.trigger_note(req(101, k, 0.8, 20, 1)),
        Ok(AllocationOutcome::Allocated { .. })
    ));
    assert_eq!(pool.per_key_count(k), 2);
    assert!(matches!(
        pool.trigger_note(req(102, k, 0.9, 30, 1)),
        Ok(AllocationOutcome::AllocatedBySteal {
            stolen_note_id: 100,
            reason: PreemptReason::OverlappingSameKeyLimit,
            ..
        })
    ));
    assert_eq!(pool.per_key_count(k), 2);
    assert!(pool.get_voice(100).is_none());
    assert!(pool.get_voice(101).is_some());
    assert!(pool.get_voice(102).is_some());
}

#[test]
fn retrigger_and_reject_duplicate_and_reject_new() {
    let info = match ClapVoiceInfo::new(2, 2, VoiceInfoFlags::overlapping_enabled()) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let retrigger_cfg = PolyLimitConfig {
        max_host_polyphony: 2,
        steal_policy: VoiceStealPolicy::RejectNew,
        overlap_policy: OverlappingNotePolicy::RetriggerSameKey,
        max_per_key_overlap: 1,
        reserve_release_headroom: 0,
        max_audit_entries: 4,
    };
    let mut pool = match VoicePool::new(info, retrigger_cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        pool.trigger_note(req(1, key_ok(0, 0, 60), 0.7, 1, 1))
            .is_ok()
    );
    assert!(matches!(
        pool.trigger_note(req(2, key_ok(0, 0, 60), 0.8, 2, 1)),
        Ok(AllocationOutcome::AllocatedBySteal {
            stolen_note_id: 1,
            reason: PreemptReason::SameKeyRetrigger,
            ..
        })
    ));
    assert!(
        pool.trigger_note(req(3, key_ok(0, 0, 64), 0.7, 3, 1))
            .is_ok()
    );
    assert!(matches!(
        pool.trigger_note(req(4, key_ok(0, 0, 67), 0.7, 4, 1)),
        Ok(AllocationOutcome::Rejected {
            reason: RejectReason::GlobalCapRejectPolicy
        })
    ));
    assert!(matches!(
        pool.trigger_note(req(3, key_ok(0, 0, 69), 0.7, 5, 1)),
        Ok(AllocationOutcome::Rejected {
            reason: RejectReason::DuplicateNoteId
        })
    ));
}

#[test]
fn update_voice_info_shrink_preempts_excess() {
    let initial = match ClapVoiceInfo::new(4, 8, VoiceInfoFlags::overlapping_enabled()) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let cfg = PolyLimitConfig {
        max_host_polyphony: 8,
        steal_policy: VoiceStealPolicy::OldestFirst,
        overlap_policy: OverlappingNotePolicy::AllowIndependent,
        max_per_key_overlap: 2,
        reserve_release_headroom: 0,
        max_audit_entries: 8,
    };
    let mut pool = match VoicePool::new(initial, cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    for idx in 0..4u32 {
        assert!(
            pool.trigger_note(req(
                idx + 1,
                key_ok(0, 0, 60 + idx as u8),
                0.7,
                idx as u64 * 10,
                1
            ))
            .is_ok()
        );
    }
    assert_eq!(pool.active_count(), 4);

    let shrunk = match ClapVoiceInfo::new(2, 8, VoiceInfoFlags::overlapping_enabled()) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let evicted = pool.update_voice_info(shrunk);
    assert!(evicted.is_ok());
    if let Ok(items) = evicted {
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].stolen_note_id, 1);
        assert_eq!(items[0].reason, PreemptReason::CapacityShrink);
        assert_eq!(items[1].stolen_note_id, 2);
    }
    assert_eq!(pool.active_count(), 2);
    assert!(pool.get_voice(3).is_some());
    assert!(pool.get_voice(4).is_some());
}

#[test]
fn registry_and_chinese_errors_and_finish_slot_reuse() {
    let mut reg = ClapVoiceInfoRegistry::new();
    let info = match ClapVoiceInfo::new(2, 4, VoiceInfoFlags::overlapping_enabled()) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let cfg = PolyLimitConfig {
        max_host_polyphony: 2,
        steal_policy: VoiceStealPolicy::OldestFirst,
        overlap_policy: OverlappingNotePolicy::AllowIndependent,
        max_per_key_overlap: 2,
        reserve_release_headroom: 0,
        max_audit_entries: 2,
    };
    assert!(matches!(
        reg.register_plugin("   ".to_owned(), info, cfg),
        Err(VoiceSpecError::EmptyPluginId)
    ));
    assert!(reg.register_plugin("synth-a".to_owned(), info, cfg).is_ok());
    assert!(matches!(
        reg.register_plugin("synth-a".to_owned(), info, cfg),
        Err(VoiceSpecError::DuplicatePluginId { .. })
    ));
    assert!(matches!(
        reg.get_plugin("missing"),
        Err(VoiceSpecError::PluginNotFound { .. })
    ));

    if let Ok(pool) = reg.get_plugin_mut("synth-a") {
        assert!(
            pool.trigger_note(req(10, key_ok(0, 0, 60), 0.5, 1, 1))
                .is_ok()
        );
        assert!(pool.finish_note(10).is_ok());
        assert!(matches!(
            pool.finish_note(10),
            Err(VoiceSpecError::UnknownNoteId { note_id: 10 })
        ));
        assert!(matches!(
            pool.trigger_note(req(11, key_ok(0, 0, 62), 0.6, 2, 1)),
            Ok(AllocationOutcome::Allocated { slot_id: 0, .. })
        ));
    }

    assert_eq!(reg.plugin_count(), 1);
    assert_eq!(reg.total_active_voices(), 1);
    let summary = reg.format_summary_zh();
    assert!(summary.contains("插件=synth-a"));
    assert!(summary.contains("有效上限=2"));

    let err_msg = VoiceSpecError::InvalidVelocity { velocity: 1.5 }.to_string();
    assert!(err_msg.contains("力度值无效"));
    assert!(reg.remove_plugin("synth-a").is_ok());
    assert_eq!(reg.plugin_count(), 0);
}

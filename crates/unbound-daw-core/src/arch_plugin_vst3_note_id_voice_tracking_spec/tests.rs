use super::{
    AuditSeverity, CleanupReason, CustomExpressionSpec, ExpressionMatchKind,
    ExpressionRoutingPolicy, ExpressionSource, NoteExpressionTypeId, NoteIdCollisionPolicy,
    VoiceAllocationPolicy, VoiceState, VoiceTrackingConfig, VoiceTrackingError,
    Vst3NoteIdVoiceTracker, VstNoteExpressionEvent, VstNoteExpressionTextEvent, VstNoteId,
    VstNoteOffEvent, VstNoteOnEvent, VstPolyPressureEvent,
};

fn note_on(pitch: u8, velocity: f32, note_id: i32, offset: u32) -> VstNoteOnEvent {
    VstNoteOnEvent {
        bus_index: 0,
        channel: 0,
        pitch,
        tuning_cents: 0.0,
        velocity,
        length_samples: 0,
        note_id: VstNoteId::from_raw(note_id)
            .ok()
            .unwrap_or_else(VstNoteId::unassigned),
        sample_offset: offset,
        priority: 1,
    }
}

fn note_off(pitch: u8, note_id: i32, offset: u32) -> VstNoteOffEvent {
    VstNoteOffEvent {
        bus_index: 0,
        channel: 0,
        pitch,
        velocity: 0.0,
        tuning_cents: 0.0,
        note_id: VstNoteId::from_raw(note_id)
            .ok()
            .unwrap_or_else(VstNoteId::unassigned),
        sample_offset: offset,
        immediate_stop: false,
    }
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let mut cfg = VoiceTrackingConfig::default();
    cfg.max_voices = 0;
    let err = Vst3NoteIdVoiceTracker::new(cfg).err();
    assert!(err.is_some());
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("声部追踪配置无效"));
    }

    let mut cfg2 = VoiceTrackingConfig::default();
    cfg2.sample_rate = 0;
    let err2 = Vst3NoteIdVoiceTracker::new(cfg2).err();
    assert!(matches!(
        err2,
        Some(VoiceTrackingError::InvalidSampleRate { .. })
    ));

    let invalid_id = VstNoteId::from_raw(-2);
    assert!(matches!(
        invalid_id,
        Err(VoiceTrackingError::InvalidNoteId { note_id: -2 })
    ));
    if let Err(e) = invalid_id {
        assert!(e.to_string().contains("无效"));
    }

    let invalid_custom = NoteExpressionTypeId::from_vst_id(99);
    assert!(matches!(
        invalid_custom,
        Err(VoiceTrackingError::CustomExpressionInvalid { type_id: 99 })
    ));
}

#[test]
fn test_note_on_off_lifecycle_and_auto_id() {
    let mut tracker = match Vst3NoteIdVoiceTracker::new(VoiceTrackingConfig::default()) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let out1 = match tracker.process_note_on(&note_on(60, 0.8, 100, 12)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(out1.resolved_note_id.raw(), 100);
    assert!(!out1.reassigned_id);

    let out2 = match tracker.process_note_on(&note_on(64, 0.6, -1, 24)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(out2.reassigned_id);
    assert!(out2.resolved_note_id.is_assigned());
    assert_eq!(tracker.stats().active_voices, 2);

    let off = match tracker.process_note_off(&note_off(60, 100, 64)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(!off.unmatched);
    assert!(!off.deferred_to_pedal);
    assert_eq!(off.matched_slots, vec![out1.slot_id]);
    assert_eq!(
        tracker.voice(out1.slot_id).map(|v| v.state),
        Some(VoiceState::Releasing)
    );

    let unmatched = match tracker.process_note_off(&note_off(72, 999, 80)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(unmatched.unmatched);
    assert_eq!(tracker.stats().counters.total_unmatched_note_offs, 1);
}

#[test]
fn test_duplicate_note_id_policies() {
    let mut cfg_reject = VoiceTrackingConfig::default();
    cfg_reject.collision_policy = NoteIdCollisionPolicy::RejectDuplicate;
    let mut t_reject = match Vst3NoteIdVoiceTracker::new(cfg_reject) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(t_reject.process_note_on(&note_on(60, 0.8, 42, 0)).is_ok());
    let dup = t_reject.process_note_on(&note_on(62, 0.7, 42, 10));
    assert!(matches!(
        dup,
        Err(VoiceTrackingError::DuplicateNoteId { note_id: 42 })
    ));

    let mut cfg_fresh = VoiceTrackingConfig::default();
    cfg_fresh.collision_policy = NoteIdCollisionPolicy::AllocateFreshId;
    let mut t_fresh = match Vst3NoteIdVoiceTracker::new(cfg_fresh) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(t_fresh.process_note_on(&note_on(60, 0.8, 42, 0)).is_ok());
    let out = match t_fresh.process_note_on(&note_on(62, 0.7, 42, 10)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(out.reassigned_id);
    assert_ne!(out.resolved_note_id.raw(), 42);
    assert_eq!(t_fresh.stats().active_voices, 2);

    let mut cfg_replace = VoiceTrackingConfig::default();
    cfg_replace.collision_policy = NoteIdCollisionPolicy::ReplaceExisting;
    let mut t_replace = match Vst3NoteIdVoiceTracker::new(cfg_replace) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(t_replace.process_note_on(&note_on(60, 0.8, 42, 0)).is_ok());
    let out_rep = match t_replace.process_note_on(&note_on(64, 0.9, 42, 10)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(!out_rep.reassigned_id);
    assert_eq!(out_rep.cleanup_events.len(), 1);
    assert_eq!(
        out_rep.cleanup_events[0].reason,
        CleanupReason::DuplicateNoteIdReplaced
    );
    assert_eq!(t_replace.stats().active_voices, 1);
}

#[test]
fn test_voice_stealing_and_reject_when_full() {
    let mut cfg = VoiceTrackingConfig::default();
    cfg.max_voices = 2;
    cfg.allocation_policy = VoiceAllocationPolicy::StealOldestReleasing;
    let mut tracker = match Vst3NoteIdVoiceTracker::new(cfg) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let v1 = match tracker.process_note_on(&note_on(60, 0.8, 1, 0)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let v2 = match tracker.process_note_on(&note_on(64, 0.9, 2, 10)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(tracker.process_note_off(&note_off(64, 2, 20)).is_ok());

    let v3 = match tracker.process_note_on(&note_on(67, 0.7, 3, 30)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(v3.cleanup_events.len(), 1);
    assert_eq!(v3.cleanup_events[0].slot_id, v2.slot_id);
    assert_eq!(v3.cleanup_events[0].reason, CleanupReason::VoiceStealing);
    assert!(tracker.voice(v1.slot_id).is_some());
    assert!(tracker.voice(v2.slot_id).is_none());

    let mut cfg_reject = VoiceTrackingConfig::default();
    cfg_reject.max_voices = 1;
    cfg_reject.allocation_policy = VoiceAllocationPolicy::RejectWhenFull;
    let mut t_reject = match Vst3NoteIdVoiceTracker::new(cfg_reject) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(t_reject.process_note_on(&note_on(60, 0.8, 1, 0)).is_ok());
    let full = t_reject.process_note_on(&note_on(64, 0.8, 2, 5));
    assert!(matches!(
        full,
        Err(VoiceTrackingError::VoiceLimitExceeded { max_voices: 1 })
    ));
}

#[test]
fn test_sustain_and_sostenuto_pedal_lifecycle() {
    let mut tracker = match Vst3NoteIdVoiceTracker::new(VoiceTrackingConfig::default()) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let v1 = match tracker.process_note_on(&note_on(60, 0.8, 10, 0)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(tracker.set_sostenuto_pedal(0, 0, true, 5).is_ok());
    let v2 = match tracker.process_note_on(&note_on(64, 0.8, 20, 10)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let off1 = match tracker.process_note_off(&note_off(60, 10, 20)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(off1.deferred_to_pedal);
    assert_eq!(
        tracker.voice(v1.slot_id).map(|v| v.state),
        Some(VoiceState::SustainedByPedal)
    );

    let off2 = match tracker.process_note_off(&note_off(64, 20, 25)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(!off2.deferred_to_pedal);
    assert_eq!(
        tracker.voice(v2.slot_id).map(|v| v.state),
        Some(VoiceState::Releasing)
    );

    let released = match tracker.set_sostenuto_pedal(0, 0, false, 40) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(released.len(), 1);
    assert_eq!(released[0].slot_id, v1.slot_id);
    assert_eq!(released[0].reason, CleanupReason::PedalRelease);

    assert!(tracker.set_sustain_pedal(0, 0, true, 50).is_ok());
    let v3 = match tracker.process_note_on(&note_on(67, 0.7, 30, 55)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let off3 = match tracker.process_note_off(&note_off(67, 30, 60)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(off3.deferred_to_pedal);
    let sus_rel = match tracker.set_sustain_pedal(0, 0, false, 70) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(sus_rel.len(), 1);
    assert_eq!(sus_rel[0].slot_id, v3.slot_id);
}

#[test]
fn test_per_note_expression_routing_and_text() {
    let mut cfg = VoiceTrackingConfig::default();
    cfg.routing_policy = ExpressionRoutingPolicy::FallbackBroadcastOnPitch;
    let mut tracker = match Vst3NoteIdVoiceTracker::new(cfg) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let spec = CustomExpressionSpec {
        type_id: 100_001,
        title: "共鸣度".to_string(),
        short_title: "共鸣".to_string(),
        default_normalized: 0.5,
        step_count: 0,
        is_bipolar: false,
    };
    assert!(tracker.register_custom_expression(spec).is_ok());
    assert!(tracker.custom_expression(100_001).is_some());

    let v1 = match tracker.process_note_on(&note_on(60, 0.8, 100, 0)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let v2 = match tracker.process_note_on(&note_on(60, 0.7, 200, 10)) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let exact = match tracker.process_note_expression(&VstNoteExpressionEvent {
        bus_index: 0,
        channel: 0,
        pitch: Some(60),
        note_id: VstNoteId::from_raw(100).unwrap_or_else(|_| VstNoteId::unassigned()),
        type_id: NoteExpressionTypeId::Custom(100_001),
        value: 0.75,
        sample_offset: 20,
        source: ExpressionSource::MpeExpression,
    }) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(exact.routed_targets.len(), 1);
    assert_eq!(exact.routed_targets[0].slot_id, v1.slot_id);
    assert_eq!(
        exact.routed_targets[0].match_kind,
        ExpressionMatchKind::ExactNoteId
    );

    let bcast = match tracker.process_poly_pressure(&VstPolyPressureEvent {
        bus_index: 0,
        channel: 0,
        pitch: 60,
        pressure: 0.4,
        note_id: VstNoteId::unassigned(),
        sample_offset: 30,
    }) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(bcast.routed_targets.len(), 2);
    assert_eq!(
        bcast.routed_targets[0].match_kind,
        ExpressionMatchKind::FallbackBroadcastPitch
    );

    let txt = match tracker.process_note_expression_text(&VstNoteExpressionTextEvent {
        bus_index: 0,
        channel: 0,
        pitch: Some(60),
        note_id: VstNoteId::from_raw(200).unwrap_or_else(|_| VstNoteId::unassigned()),
        type_id: NoteExpressionTypeId::Phoneme,
        text: "ah".to_string(),
        sample_offset: 40,
    }) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(txt.routed_targets.len(), 1);
    assert_eq!(
        tracker
            .voice(v2.slot_id)
            .and_then(|v| v.expression_texts.get(&NoteExpressionTypeId::Phoneme))
            .map(String::as_str),
        Some("ah")
    );

    let dropped = match tracker.process_note_expression(&VstNoteExpressionEvent {
        bus_index: 0,
        channel: 0,
        pitch: None,
        note_id: VstNoteId::from_raw(999).unwrap_or_else(|_| VstNoteId::unassigned()),
        type_id: NoteExpressionTypeId::Brightness,
        value: 0.5,
        sample_offset: 50,
        source: ExpressionSource::HostAutomation,
    }) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(dropped.routed_targets.is_empty());
    assert!(dropped.dropped_reason.is_some());
    assert_eq!(tracker.dropped_expressions().len(), 1);
}

#[test]
fn test_watchdog_cleanup_flush_audit_and_snapshot() {
    let mut cfg = VoiceTrackingConfig::default();
    cfg.block_size = 512;
    cfg.release_tail_max_samples = 1_024;
    cfg.max_voice_lifetime_samples = 4_096;
    let mut tracker = match Vst3NoteIdVoiceTracker::new(cfg) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert!(tracker.process_note_on(&note_on(60, 0.8, 1, 0)).is_ok());
    assert!(tracker.process_note_on(&note_on(64, 0.8, 2, 0)).is_ok());
    assert!(tracker.process_note_off(&note_off(60, 1, 0)).is_ok());

    let snap = tracker.export_snapshot();
    assert!(tracker.verify_snapshot(&snap).is_ok());
    let mut tampered = snap.clone();
    tampered.total_note_ons += 1;
    assert!(matches!(
        tracker.verify_snapshot(&tampered),
        Err(VoiceTrackingError::SnapshotChecksumMismatch { .. })
    ));

    assert!(tracker.begin_block(3, 512).is_ok());
    let reaped = match tracker.tick_watchdog(0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(reaped.len(), 1);
    assert_eq!(reaped[0].note_id.raw(), 1);
    assert_eq!(reaped[0].reason, CleanupReason::ReleaseTailExpired);

    assert!(tracker.begin_block(10, 512).is_ok());
    let pre_audit = tracker.audit();
    assert_eq!(pre_audit.severity, AuditSeverity::Critical);
    assert_eq!(pre_audit.over_lifetime_voices, 1);

    let reaped2 = match tracker.tick_watchdog(0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(reaped2.len(), 1);
    assert_eq!(reaped2[0].reason, CleanupReason::MaxLifetimeExceeded);

    assert!(tracker.process_note_on(&note_on(67, 0.9, 3, 10)).is_ok());
    assert!(tracker.set_sustain_pedal(0, 0, true, 12).is_ok());
    let flushed = match tracker.flush_for_reason(CleanupReason::TransportStop, 20) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(flushed.len(), 1);
    assert_eq!(tracker.stats().active_voices, 0);
    assert_eq!(tracker.stats().engaged_sustain_channels, 0);

    let post_audit = tracker.audit();
    assert_eq!(post_audit.severity, AuditSeverity::Healthy);
    assert_eq!(post_audit.index_inconsistencies, 0);
}

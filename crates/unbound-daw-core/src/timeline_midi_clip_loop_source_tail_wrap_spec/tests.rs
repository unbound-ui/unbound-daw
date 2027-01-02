use super::{
    LoopClipId, LoopTailWrapEngine, LoopTailWrapError, LoopTailWrapPolicy, MidiChannel,
    MidiClipLoopWindow, MidiNoteId, MidiPitch, MidiSourceNote, MidiVelocity,
    NoteOffInjectionReason, ScheduledMidiEventKind, SustainPedalEvent, SustainPedalWrapPolicy,
};

fn base_window(policy: LoopTailWrapPolicy) -> MidiClipLoopWindow {
    MidiClipLoopWindow {
        clip_id: LoopClipId(101),
        source_start_tick: 0,
        source_end_tick: 1920,
        loop_start_tick: 0,
        loop_end_tick: 480,
        timeline_start_tick: 0,
        timeline_end_tick: 960,
        guard_lead_ticks: 10,
        max_tail_spill_ticks: 240,
        max_active_voices: 8,
        tail_policy: policy,
        pedal_policy: SustainPedalWrapPolicy::ReleaseBeforeWrap,
    }
}

fn note(id: u64, ch: u8, pitch: u8, start: u64, end: u64) -> MidiSourceNote {
    MidiSourceNote {
        note_id: MidiNoteId(id),
        channel: MidiChannel(ch),
        pitch: MidiPitch(pitch),
        velocity: MidiVelocity(100),
        start_tick: start,
        end_tick: end,
    }
}

#[test]
fn truncate_at_boundary_injects_note_off_at_wrap() {
    let window = base_window(LoopTailWrapPolicy::TruncateAtBoundary);
    let notes = [note(1, 0, 60, 420, 600)];
    let plan = LoopTailWrapEngine::plan(&window, &notes, &[]);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };
    assert_eq!(plan.iteration_count, 2);
    assert_eq!(plan.truncated_tails.len(), 2);
    assert_eq!(plan.preserved_tails.len(), 0);
    assert_eq!(plan.hanging_note_count, 0);
    assert_eq!(plan.truncated_tails[0].effective_end_tick, 480);
    assert_eq!(plan.truncated_tails[0].truncated_ticks, 120);
    assert_eq!(plan.injected_note_offs, 2);
    let first_off = plan.events.iter().find(|ev| {
        matches!(
            ev.kind,
            ScheduledMidiEventKind::NoteOff {
                loop_iteration: 0,
                injected: true,
                reason: Some(NoteOffInjectionReason::BoundaryTruncate),
                ..
            }
        )
    });
    assert!(first_off.is_some());
}

#[test]
fn pre_boundary_guard_injects_early_note_off() {
    let window = base_window(LoopTailWrapPolicy::PreBoundaryGuard);
    let notes = [note(2, 0, 64, 420, 560)];
    let plan = LoopTailWrapEngine::plan(&window, &notes, &[]);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };
    assert_eq!(plan.truncated_tails.len(), 2);
    assert_eq!(plan.truncated_tails[0].effective_end_tick, 470);
    let has_pre = plan.events.iter().any(|ev| {
        ev.tick == 470
            && matches!(
                ev.kind,
                ScheduledMidiEventKind::NoteOff {
                    injected: true,
                    reason: Some(NoteOffInjectionReason::PreWrapGuard),
                    ..
                }
            )
    });
    assert!(has_pre);
}

#[test]
fn preserve_cross_loop_tail_keeps_spill_within_limit() {
    let window = base_window(LoopTailWrapPolicy::PreserveCrossLoopTail);
    let notes = [note(3, 0, 67, 400, 580)];
    let plan = LoopTailWrapEngine::plan(&window, &notes, &[]);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };
    assert_eq!(plan.preserved_tails.len(), 2);
    assert_eq!(plan.preserved_tails[0].effective_end_tick, 580);
    assert_eq!(plan.preserved_tails[0].truncated_ticks, 0);
    assert_eq!(plan.preserved_tails[1].effective_end_tick, 960);
    assert_eq!(plan.hanging_note_count, 0);
}

#[test]
fn smart_same_pitch_choke_protects_retrigger_and_keeps_non_colliding() {
    let window = base_window(LoopTailWrapPolicy::SmartSamePitchChoke);
    let notes = [note(10, 0, 60, 0, 100), note(11, 0, 60, 420, 620)];
    let plan = LoopTailWrapEngine::plan(&window, &notes, &[]);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };
    assert!(plan.truncated_tails.iter().any(|span| {
        span.note_id == MidiNoteId(11)
            && span.loop_iteration == 0
            && span.effective_end_tick == 470
            && span.choked_by_note_id == Some(MidiNoteId(10))
    }));
    let has_choke = plan.events.iter().any(|ev| {
        ev.tick == 470
            && matches!(
                ev.kind,
                ScheduledMidiEventKind::NoteOff {
                    note_id: MidiNoteId(11),
                    reason: Some(NoteOffInjectionReason::SamePitchRetriggerChoke),
                    ..
                }
            )
    });
    assert!(has_choke);
}

#[test]
fn sustain_pedal_release_and_reassert_policies() {
    let mut window = base_window(LoopTailWrapPolicy::PreserveCrossLoopTail);
    window.pedal_policy = SustainPedalWrapPolicy::ReassertAfterWrap;
    let pedals = [SustainPedalEvent {
        event_id: 1,
        channel: MidiChannel(0),
        tick: 120,
        value: 127,
    }];
    let plan = LoopTailWrapEngine::plan(&window, &[], &pedals);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };
    assert_eq!(plan.pedal_releases_injected, 2);
    let has_reassert = plan.events.iter().any(|ev| {
        ev.tick == 480
            && matches!(
                ev.kind,
                ScheduledMidiEventKind::SustainPedal {
                    channel: MidiChannel(0),
                    value: 127,
                    loop_iteration: 1,
                    synthetic: true,
                }
            )
    });
    assert!(has_reassert);
}

#[test]
fn voice_limit_reclaims_oldest_active_voice() {
    let mut window = base_window(LoopTailWrapPolicy::PreserveCrossLoopTail);
    window.max_active_voices = 2;
    let notes = [
        note(1, 0, 60, 0, 400),
        note(2, 0, 64, 50, 400),
        note(3, 0, 67, 100, 400),
    ];
    let plan = LoopTailWrapEngine::plan(&window, &notes, &[]);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };
    assert_eq!(plan.peak_active_voices, 2);
    let reclaimed = plan.events.iter().any(|ev| {
        ev.tick == 100
            && matches!(
                ev.kind,
                ScheduledMidiEventKind::NoteOff {
                    note_id: MidiNoteId(1),
                    injected: true,
                    reason: Some(NoteOffInjectionReason::VoiceLimitReclaim),
                    ..
                }
            )
    });
    assert!(reclaimed);
    assert_eq!(plan.hanging_note_count, 0);
}

#[test]
fn validation_rejects_invalid_inputs_with_zh_messages() {
    let mut bad_window = base_window(LoopTailWrapPolicy::TruncateAtBoundary);
    bad_window.guard_lead_ticks = 480;
    let err = LoopTailWrapEngine::plan(&bad_window, &[], &[]);
    assert_eq!(err, Err(LoopTailWrapError::GuardLeadExceedsLoopLength));
    if let Err(e) = err {
        assert!(e.to_string().contains("保护窗口"));
    }

    let ok_window = base_window(LoopTailWrapPolicy::TruncateAtBoundary);
    let dup = [note(7, 0, 60, 0, 100), note(7, 0, 62, 120, 200)];
    let dup_err = LoopTailWrapEngine::plan(&ok_window, &dup, &[]);
    assert_eq!(dup_err, Err(LoopTailWrapError::DuplicateNoteId(7)));

    let bad_ch = [note(9, 16, 60, 0, 100)];
    assert_eq!(
        LoopTailWrapEngine::plan(&ok_window, &bad_ch, &[]),
        Err(LoopTailWrapError::ChannelOutOfRange(16))
    );
}

use std::collections::BTreeMap;

use super::{
    ArticulationCategory, ArticulationChangeEvent, ArticulationSlot, ChasePolicy, DispatchPriority,
    KeyswitchArticulationMap, KeyswitchConflictPolicy, KeyswitchSpecError, KeyswitchTrigger,
    LookaheadUnit, PlayableNoteEvent, PreTriggerSpec, ScheduledMidiMessage, TriggerMode,
    compile_articulation_schedule, max_pre_trigger_ms, max_pre_trigger_ticks, ms_to_ticks_rounded,
    ppq_base, resolve_playback_chase, resolve_pre_trigger_tick,
};

fn build_orchestral_strings_map() -> KeyswitchArticulationMap {
    let mut slots = BTreeMap::new();
    slots.insert(
        1,
        ArticulationSlot {
            slot_id: 1,
            name: String::from("长音连奏"),
            category: ArticulationCategory::Legato,
            group_id: 0,
            mode: TriggerMode::Latching,
            triggers: vec![
                KeyswitchTrigger::NoteKeyswitch {
                    pitch: 24,
                    velocity: 100,
                    channel: None,
                },
                KeyswitchTrigger::ControlChange {
                    controller: 32,
                    value: 20,
                    channel: None,
                },
            ],
            pre_trigger_override: None,
            chase_enabled: true,
            pitch_range_low: 55,
            pitch_range_high: 103,
        },
    );
    slots.insert(
        2,
        ArticulationSlot {
            slot_id: 2,
            name: String::from("跳弓断奏"),
            category: ArticulationCategory::Spiccato,
            group_id: 0,
            mode: TriggerMode::Latching,
            triggers: vec![KeyswitchTrigger::NoteKeyswitch {
                pitch: 25,
                velocity: 105,
                channel: None,
            }],
            pre_trigger_override: Some(PreTriggerSpec {
                lookahead: LookaheadUnit::Milliseconds(15),
                hold_ticks: 20,
                clamp_to_zero: true,
                dedup_window_ticks: 16,
            }),
            chase_enabled: true,
            pitch_range_low: 55,
            pitch_range_high: 103,
        },
    );
    slots.insert(
        3,
        ArticulationSlot {
            slot_id: 3,
            name: String::from("拨弦"),
            category: ArticulationCategory::Pizzicato,
            group_id: 0,
            mode: TriggerMode::Attribute,
            triggers: vec![KeyswitchTrigger::NoteKeyswitch {
                pitch: 26,
                velocity: 110,
                channel: None,
            }],
            pre_trigger_override: None,
            chase_enabled: false,
            pitch_range_low: 55,
            pitch_range_high: 103,
        },
    );
    slots.insert(
        4,
        ArticulationSlot {
            slot_id: 4,
            name: String::from("弱音器开启"),
            category: ArticulationCategory::Muted,
            group_id: 1,
            mode: TriggerMode::Momentary,
            triggers: vec![KeyswitchTrigger::NoteKeyswitch {
                pitch: 27,
                velocity: 96,
                channel: Some(1),
            }],
            pre_trigger_override: None,
            chase_enabled: true,
            pitch_range_low: 55,
            pitch_range_high: 103,
        },
    );
    slots.insert(
        5,
        ArticulationSlot {
            slot_id: 5,
            name: String::from("颤音通道切分"),
            category: ArticulationCategory::Tremolo,
            group_id: 0,
            mode: TriggerMode::Latching,
            triggers: vec![
                KeyswitchTrigger::ProgramChange {
                    program: 48,
                    bank_msb: Some(2),
                    bank_lsb: Some(1),
                    channel: Some(3),
                },
                KeyswitchTrigger::ChannelRedirect { target_channel: 3 },
            ],
            pre_trigger_override: None,
            chase_enabled: true,
            pitch_range_low: 55,
            pitch_range_high: 103,
        },
    );

    let mut default_slot_by_group = BTreeMap::new();
    default_slot_by_group.insert(0, 1);

    KeyswitchArticulationMap {
        map_id: String::from("orch_violins_1_v1"),
        instrument_name: String::from("交响第一小提琴群"),
        default_channel: 0,
        default_pre_trigger: PreTriggerSpec::default_orchestral(),
        conflict_policy: KeyswitchConflictPolicy::RejectOverlap,
        slots,
        default_slot_by_group,
    }
}

#[test]
fn test_timebase_and_ms_to_ticks_conversion() {
    assert_eq!(ppq_base(), 960);
    assert_eq!(max_pre_trigger_ticks(), 960);
    assert_eq!(max_pre_trigger_ms(), 250);

    let Ok(quarter_at_120) = ms_to_ticks_rounded(500, 120_000) else {
        assert!(false, "120 BPM 下 500 毫秒应精确换算为 960 刻度");
        return;
    };
    assert_eq!(quarter_at_120, 960);

    let Ok(ten_ms_at_120) = ms_to_ticks_rounded(10, 120_000) else {
        assert!(false, "120 BPM 下 10 毫秒应正常换算");
        return;
    };
    assert_eq!(ten_ms_at_120, 19);

    let Ok(fifteen_ms_at_120) = ms_to_ticks_rounded(15, 120_000) else {
        assert!(false, "120 BPM 下 15 毫秒应正常换算");
        return;
    };
    assert_eq!(fifteen_ms_at_120, 29);

    let invalid_tempo = ms_to_ticks_rounded(10, 5_000);
    assert_eq!(
        invalid_tempo,
        Err(KeyswitchSpecError::InvalidTempoBpmMilli { bpm_milli: 5_000 })
    );
}

#[test]
fn test_pre_trigger_clamp_and_strict_zero_boundary() {
    let clamp_spec = PreTriggerSpec {
        lookahead: LookaheadUnit::Ticks(48),
        hold_ticks: 24,
        clamp_to_zero: true,
        dedup_window_ticks: 12,
    };
    let Ok((tick_clamped, was_clamped)) = resolve_pre_trigger_tick(16, &clamp_spec, 120_000) else {
        assert!(false, "允许钳位时不应报错");
        return;
    };
    assert_eq!(tick_clamped, 0);
    assert!(was_clamped);

    let strict_spec = PreTriggerSpec {
        lookahead: LookaheadUnit::Ticks(48),
        hold_ticks: 24,
        clamp_to_zero: false,
        dedup_window_ticks: 12,
    };
    let strict_res = resolve_pre_trigger_tick(16, &strict_spec, 120_000);
    assert_eq!(
        strict_res,
        Err(KeyswitchSpecError::PreTriggerBeforeTimelineStart {
            target_tick: 16,
            lead_ticks: 48,
        })
    );
}

#[test]
fn test_map_validation_conflicts_and_chinese_errors() {
    let mut map = build_orchestral_strings_map();
    assert_eq!(map.validate(), Ok(()));

    let mut dup_map = map.clone();
    if let Some(slot2) = dup_map.slots.get_mut(&2) {
        slot2.triggers = vec![KeyswitchTrigger::NoteKeyswitch {
            pitch: 24,
            velocity: 100,
            channel: None,
        }];
    }
    let dup_err = dup_map.validate();
    assert_eq!(
        dup_err,
        Err(KeyswitchSpecError::KeyswitchPitchConflict {
            channel: 0,
            pitch: 24,
            first_slot_id: 1,
            second_slot_id: 2,
        })
    );
    if let Err(err) = dup_err {
        let msg = err.to_string();
        assert!(msg.contains("键位切换音高"));
        assert!(msg.contains("冲突"));
    }

    let mut overlap_map = map.clone();
    if let Some(slot1) = overlap_map.slots.get_mut(&1) {
        slot1.triggers = vec![KeyswitchTrigger::NoteKeyswitch {
            pitch: 60,
            velocity: 100,
            channel: None,
        }];
    }
    let overlap_err = overlap_map.validate();
    assert_eq!(
        overlap_err,
        Err(KeyswitchSpecError::KeyswitchOverlapsPlayableRange {
            slot_id: 1,
            pitch: 60,
            low: 55,
            high: 103,
        })
    );

    map.default_slot_by_group.insert(1, 1);
    let mismatch_err = map.validate();
    assert_eq!(
        mismatch_err,
        Err(KeyswitchSpecError::DefaultSlotGroupMismatch {
            group_id: 1,
            slot_id: 1,
            actual_group_id: 0,
        })
    );
}

#[test]
fn test_compile_schedule_pre_trigger_ordering_and_dedup() {
    let map = build_orchestral_strings_map();
    let changes = vec![
        ArticulationChangeEvent {
            tick: 960,
            slot_id: 1,
            note_end_tick: None,
        },
        ArticulationChangeEvent {
            tick: 968,
            slot_id: 1,
            note_end_tick: None,
        },
        ArticulationChangeEvent {
            tick: 1920,
            slot_id: 2,
            note_end_tick: None,
        },
    ];
    let notes = vec![
        PlayableNoteEvent {
            note_id: 101,
            start_tick: 960,
            duration_ticks: 480,
            pitch: 69,
            velocity: 92,
            channel: 0,
            attribute_slot_id: None,
        },
        PlayableNoteEvent {
            note_id: 102,
            start_tick: 1920,
            duration_ticks: 240,
            pitch: 72,
            velocity: 100,
            channel: 0,
            attribute_slot_id: None,
        },
    ];

    let Ok(report) = compile_articulation_schedule(&map, &changes, &notes, 120_000) else {
        assert!(false, "标准编排调度应编译成功");
        return;
    };

    assert_eq!(report.suppressed_redundant_count, 1);
    assert_eq!(report.clamped_pre_trigger_count, 0);
    assert!(!report.diagnostics.is_empty());
    assert!(report.diagnostics[0].contains("已抑制"));

    assert_eq!(report.events[0].tick, 936);
    assert_eq!(report.events[0].priority, DispatchPriority::ControlSwitch);
    assert_eq!(
        report.events[0].message,
        ScheduledMidiMessage::ControlChange {
            channel: 0,
            controller: 32,
            value: 20,
        }
    );
    assert_eq!(report.events[1].tick, 936);
    assert_eq!(report.events[1].priority, DispatchPriority::KeyswitchNoteOn);

    let spiccato_on = report.events.iter().find(|ev| {
        ev.source_slot_id == Some(2) && ev.priority == DispatchPriority::KeyswitchNoteOn
    });
    assert_eq!(spiccato_on.map(|ev| ev.tick), Some(1891));
}

#[test]
fn test_attribute_articulation_auto_restores_latching_direction() {
    let map = build_orchestral_strings_map();
    let changes = vec![ArticulationChangeEvent {
        tick: 480,
        slot_id: 1,
        note_end_tick: None,
    }];
    let notes = vec![PlayableNoteEvent {
        note_id: 201,
        start_tick: 960,
        duration_ticks: 240,
        pitch: 74,
        velocity: 108,
        channel: 0,
        attribute_slot_id: Some(3),
    }];

    let Ok(report) = compile_articulation_schedule(&map, &changes, &notes, 120_000) else {
        assert!(false, "属性奏法编排应成功");
        return;
    };

    let pizz_on = report.events.iter().find(|ev| {
        ev.source_slot_id == Some(3) && ev.priority == DispatchPriority::KeyswitchNoteOn
    });
    assert_eq!(pizz_on.map(|ev| ev.tick), Some(936));

    let restored_legato = report.events.iter().find(|ev| {
        ev.source_slot_id == Some(1)
            && ev.priority == DispatchPriority::KeyswitchNoteOn
            && ev.tick == 1200
    });
    assert!(restored_legato.is_some());
}

#[test]
fn test_channel_redirect_and_bank_program_priority() {
    let map = build_orchestral_strings_map();
    let changes = vec![ArticulationChangeEvent {
        tick: 960,
        slot_id: 5,
        note_end_tick: None,
    }];
    let notes = vec![PlayableNoteEvent {
        note_id: 301,
        start_tick: 960,
        duration_ticks: 480,
        pitch: 67,
        velocity: 88,
        channel: 0,
        attribute_slot_id: None,
    }];

    let Ok(report) = compile_articulation_schedule(&map, &changes, &notes, 120_000) else {
        assert!(false, "通道重定向与音色切换编排应成功");
        return;
    };

    assert_eq!(report.effective_channel_by_note.get(&301), Some(&3));
    assert_eq!(report.events[0].tick, 936);
    assert_eq!(report.events[0].priority, DispatchPriority::BankSelect);
    assert_eq!(
        report.events[0].message,
        ScheduledMidiMessage::ControlChange {
            channel: 3,
            controller: 0,
            value: 2,
        }
    );
    assert_eq!(report.events[1].priority, DispatchPriority::BankSelect);
    assert_eq!(
        report.events[1].message,
        ScheduledMidiMessage::ControlChange {
            channel: 3,
            controller: 32,
            value: 1,
        }
    );
    assert_eq!(report.events[2].priority, DispatchPriority::ProgramSwitch);
    assert_eq!(
        report.events[2].message,
        ScheduledMidiMessage::ProgramChange {
            channel: 3,
            program: 48,
        }
    );

    let note_on = report
        .events
        .iter()
        .find(|ev| ev.priority == DispatchPriority::PlayableNoteOn);
    assert_eq!(
        note_on.map(|ev| ev.message),
        Some(ScheduledMidiMessage::NoteOn {
            channel: 3,
            pitch: 67,
            velocity: 88,
        })
    );
}

#[test]
fn test_playback_chase_latching_momentary_and_default_fallback() {
    let map = build_orchestral_strings_map();
    let changes = vec![
        ArticulationChangeEvent {
            tick: 960,
            slot_id: 2,
            note_end_tick: None,
        },
        ArticulationChangeEvent {
            tick: 1440,
            slot_id: 4,
            note_end_tick: Some(2880),
        },
        ArticulationChangeEvent {
            tick: 3840,
            slot_id: 5,
            note_end_tick: None,
        },
    ];
    let policy = ChasePolicy::standard();

    let Ok(before_any) = resolve_playback_chase(&map, &changes, 480, &policy, 120_000) else {
        assert!(false, "零历史回放追赶应回退至默认槽位");
        return;
    };
    assert_eq!(before_any.active_slots_by_group.get(&0), Some(&1));
    assert_eq!(before_any.active_slots_by_group.get(&1), None);
    assert!(before_any.emitted_events.iter().all(|ev| ev.is_chase_event));
    assert!(before_any.diagnostics[0].contains("回退至默认奏法"));

    let Ok(mid_span) = resolve_playback_chase(&map, &changes, 2000, &policy, 120_000) else {
        assert!(false, "跨越瞬时奏法回放追赶应成功");
        return;
    };
    assert_eq!(mid_span.active_slots_by_group.get(&0), Some(&2));
    assert_eq!(mid_span.active_slots_by_group.get(&1), Some(&4));

    let momentary_off = mid_span.emitted_events.iter().find(|ev| {
        ev.source_slot_id == Some(4) && ev.priority == DispatchPriority::KeyswitchNoteOff
    });
    assert_eq!(momentary_off.map(|ev| ev.tick), Some(2880));
}

#[test]
fn test_playback_chase_lookback_window_and_program_suppression() {
    let map = build_orchestral_strings_map();
    let changes = vec![ArticulationChangeEvent {
        tick: 960,
        slot_id: 5,
        note_end_tick: None,
    }];

    let policy_no_prog = ChasePolicy {
        chase_latching: true,
        chase_momentary_if_spanning: true,
        fallback_to_group_default: false,
        emit_bank_and_program: false,
        max_lookback_ticks: Some(2000),
        chase_pre_roll_ticks: 10,
    };

    let Ok(res_within) = resolve_playback_chase(&map, &changes, 2000, &policy_no_prog, 120_000)
    else {
        assert!(false, "窗口内追赶应成功");
        return;
    };
    assert_eq!(res_within.active_slots_by_group.get(&0), Some(&5));
    assert!(res_within.emitted_events.is_empty());

    let Ok(res_outside) = resolve_playback_chase(&map, &changes, 4000, &policy_no_prog, 120_000)
    else {
        assert!(false, "超出回溯窗口追赶应成功");
        return;
    };
    assert!(res_outside.active_slots_by_group.is_empty());
}

#[test]
fn test_conflict_policies_on_playable_note_collision() {
    let mut map = build_orchestral_strings_map();
    map.conflict_policy = KeyswitchConflictPolicy::PrioritizeKeyswitch;
    let notes = vec![PlayableNoteEvent {
        note_id: 401,
        start_tick: 960,
        duration_ticks: 480,
        pitch: 24,
        velocity: 90,
        channel: 0,
        attribute_slot_id: None,
    }];

    let Ok(ks_first) = compile_articulation_schedule(&map, &[], &notes, 120_000) else {
        assert!(false, "键位优先策略应跳过冲突音符而不报错");
        return;
    };
    assert!(ks_first.effective_channel_by_note.is_empty());
    assert!(ks_first.events.is_empty());
    assert!(ks_first.diagnostics[0].contains("按键位优先策略已跳过"));

    map.conflict_policy = KeyswitchConflictPolicy::PrioritizePlayableNote;
    let Ok(note_first) = compile_articulation_schedule(&map, &[], &notes, 120_000) else {
        assert!(false, "演奏音符优先策略应保留音符输出");
        return;
    };
    assert_eq!(note_first.effective_channel_by_note.get(&401), Some(&0));
    assert_eq!(note_first.events.len(), 2);
    assert!(note_first.diagnostics[0].contains("按演奏音符优先策略保留输出"));
}

#[test]
fn test_error_display_coverage_and_validation_boundaries() {
    let all_errors = vec![
        KeyswitchSpecError::EmptyMapIdentifier,
        KeyswitchSpecError::EmptyInstrumentName,
        KeyswitchSpecError::InvalidMidiChannel { channel: 16 },
        KeyswitchSpecError::InvalidMidiValue {
            field: "音符音高",
            value: 128,
        },
        KeyswitchSpecError::EmptySlotName { slot_id: 7 },
        KeyswitchSpecError::TooManySlots {
            count: 129,
            max: 128,
        },
        KeyswitchSpecError::EmptyTriggers { slot_id: 8 },
        KeyswitchSpecError::TooManyTriggers {
            slot_id: 9,
            count: 9,
            max: 8,
        },
        KeyswitchSpecError::InvalidPitchRange {
            slot_id: 10,
            low: 80,
            high: 60,
        },
        KeyswitchSpecError::KeyswitchPitchConflict {
            channel: 0,
            pitch: 24,
            first_slot_id: 1,
            second_slot_id: 2,
        },
        KeyswitchSpecError::KeyswitchOverlapsPlayableRange {
            slot_id: 1,
            pitch: 60,
            low: 55,
            high: 103,
        },
        KeyswitchSpecError::InvalidPreTriggerLookaheadTicks {
            ticks: 1200,
            max: 960,
        },
        KeyswitchSpecError::InvalidPreTriggerLookaheadMs { ms: 300, max: 250 },
        KeyswitchSpecError::InvalidHoldTicks { ticks: 0 },
        KeyswitchSpecError::PreTriggerBeforeTimelineStart {
            target_tick: 10,
            lead_ticks: 24,
        },
        KeyswitchSpecError::InvalidTempoBpmMilli { bpm_milli: 10_000 },
        KeyswitchSpecError::UnknownArticulationSlot { slot_id: 99 },
        KeyswitchSpecError::DefaultSlotGroupMismatch {
            group_id: 1,
            slot_id: 1,
            actual_group_id: 0,
        },
        KeyswitchSpecError::InvalidMomentarySpan {
            slot_id: 4,
            start_tick: 960,
            end_tick: 960,
        },
    ];

    for err in &all_errors {
        let rendered = err.to_string();
        assert!(!rendered.is_empty());
        assert!(
            rendered
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }

    let mut bad_span_map = build_orchestral_strings_map();
    let bad_momentary = vec![ArticulationChangeEvent {
        tick: 960,
        slot_id: 4,
        note_end_tick: Some(960),
    }];
    assert_eq!(
        compile_articulation_schedule(&bad_span_map, &bad_momentary, &[], 120_000),
        Err(KeyswitchSpecError::InvalidMomentarySpan {
            slot_id: 4,
            start_tick: 960,
            end_tick: 960,
        })
    );

    bad_span_map.default_pre_trigger.hold_ticks = 0;
    assert_eq!(
        bad_span_map.validate(),
        Err(KeyswitchSpecError::InvalidHoldTicks { ticks: 0 })
    );
}

#[test]
fn test_deterministic_repeated_compilation_and_chase() {
    let map = build_orchestral_strings_map();
    let changes = vec![
        ArticulationChangeEvent {
            tick: 1920,
            slot_id: 2,
            note_end_tick: None,
        },
        ArticulationChangeEvent {
            tick: 960,
            slot_id: 1,
            note_end_tick: None,
        },
        ArticulationChangeEvent {
            tick: 1200,
            slot_id: 4,
            note_end_tick: Some(2400),
        },
    ];
    let notes = vec![
        PlayableNoteEvent {
            note_id: 502,
            start_tick: 1920,
            duration_ticks: 240,
            pitch: 76,
            velocity: 95,
            channel: 0,
            attribute_slot_id: None,
        },
        PlayableNoteEvent {
            note_id: 501,
            start_tick: 960,
            duration_ticks: 480,
            pitch: 64,
            velocity: 85,
            channel: 0,
            attribute_slot_id: Some(3),
        },
    ];

    let first_compile = compile_articulation_schedule(&map, &changes, &notes, 118_500);
    let second_compile = compile_articulation_schedule(&map, &changes, &notes, 118_500);
    assert_eq!(first_compile, second_compile);

    let policy = ChasePolicy::standard();
    let first_chase = resolve_playback_chase(&map, &changes, 2100, &policy, 118_500);
    let second_chase = resolve_playback_chase(&map, &changes, 2100, &policy, 118_500);
    assert_eq!(first_chase, second_chase);
}

#[test]
fn test_all_articulation_categories_constructible() {
    let categories = [
        ArticulationCategory::Sustain,
        ArticulationCategory::Legato,
        ArticulationCategory::Staccato,
        ArticulationCategory::Spiccato,
        ArticulationCategory::Pizzicato,
        ArticulationCategory::Tremolo,
        ArticulationCategory::Trill,
        ArticulationCategory::Harmonics,
        ArticulationCategory::Sforzando,
        ArticulationCategory::Muted,
        ArticulationCategory::Custom,
    ];
    assert_eq!(categories.len(), 11);
    assert!(categories[0] < categories[10]);
}

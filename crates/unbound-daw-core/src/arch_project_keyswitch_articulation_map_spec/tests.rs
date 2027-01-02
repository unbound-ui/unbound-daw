use super::*;

fn fail_abort() -> ! {
    std::process::abort();
}

#[test]
fn midi_primitives_and_ranges_validate() {
    let c4 = match MidiNote::new(60) {
        Ok(n) => n,
        Err(_) => fail_abort(),
    };
    assert_eq!(c4.format_name(), "C4");
    assert_eq!(
        MidiNote::new(0).map(|n| n.format_name()),
        Ok("C-1".to_string())
    );
    assert!(matches!(
        MidiNote::new(128),
        Err(KeyswitchMapError::InvalidMidiNote(128))
    ));

    assert!(matches!(
        MidiChannel::new(0),
        Err(KeyswitchMapError::InvalidMidiChannel(0))
    ));
    assert!(matches!(
        MidiChannel::new(17),
        Err(KeyswitchMapError::InvalidMidiChannel(17))
    ));
    let ch1 = match MidiChannel::new(1) {
        Ok(c) => c,
        Err(_) => fail_abort(),
    };
    assert_eq!(ch1.zero_based(), 0);

    let lo = match MidiNote::new(40) {
        Ok(n) => n,
        Err(_) => fail_abort(),
    };
    let hi = match MidiNote::new(60) {
        Ok(n) => n,
        Err(_) => fail_abort(),
    };
    let r1 = match NoteRange::new(lo, hi) {
        Ok(r) => r,
        Err(_) => fail_abort(),
    };
    assert_eq!(r1.len_semitones(), 21);
    assert!(r1.contains(c4));
    assert!(matches!(
        VelocityRange::new(0, 127),
        Err(KeyswitchMapError::InvalidVelocityRange { low: 0, high: 127 })
    ));
}

#[test]
fn factory_presets_validate_and_audit_clean() {
    let strings = match preset_orchestral_strings_map() {
        Ok(m) => m,
        Err(_) => fail_abort(),
    };
    let brass = match preset_solo_brass_map() {
        Ok(m) => m,
        Err(_) => fail_abort(),
    };
    let guitar = match preset_acoustic_guitar_map() {
        Ok(m) => m,
        Err(_) => fail_abort(),
    };

    for m in [&strings, &brass, &guitar] {
        assert!(m.validate().is_ok());
        let report = m.audit();
        assert!(!report.has_errors());
        assert_eq!(report.conflict_count, 0);
        assert_eq!(report.fingerprint_hex.len(), 16);
    }

    assert_eq!(strings.slots.len(), 7);
    assert_eq!(brass.slots.len(), 6);
    assert_eq!(guitar.slots.len(), 4);
}

#[test]
fn chinese_error_messages_cover_validation_failures() {
    let err = KeyswitchMapError::EmptyArticulationMap;
    assert!(err.message_zh().contains("不能为空"));
    let err2 = KeyswitchMapError::InvalidMidiNote(200);
    assert!(err2.message_zh().contains("200"));
    assert!(err2.to_string().contains("音高值"));
    let err3 = KeyswitchMapError::InvalidSchemaVersion(0);
    assert!(err3.message_zh().contains("规范版本号"));
    let err4 = KeyswitchMapError::InvalidCompositeAction("嵌套".to_string());
    assert!(err4.message_zh().contains("复合触发动作"));
}

#[test]
fn keyswitch_and_playable_range_overlap_is_rejected() {
    let playable = match (MidiNote::new(40), MidiNote::new(80)) {
        (Ok(lo), Ok(hi)) => NoteRange::new(lo, hi),
        _ => fail_abort(),
    };
    let playable = match playable {
        Ok(r) => r,
        Err(_) => fail_abort(),
    };
    let bad_zone = match (MidiNote::new(30), MidiNote::new(45)) {
        (Ok(lo), Ok(hi)) => NoteRange::new(lo, hi),
        _ => fail_abort(),
    };
    let bad_zone = match bad_zone {
        Ok(r) => r,
        Err(_) => fail_abort(),
    };
    let ch = match MidiChannel::new(1) {
        Ok(c) => c,
        Err(_) => fail_abort(),
    };
    let res = KeyswitchArticulationMap::new(
        "test.overlap",
        "重叠测试映射",
        "Vendor",
        "Keys",
        1,
        ch,
        playable,
        Some(bad_zone),
    );
    assert!(matches!(
        res,
        Err(KeyswitchMapError::InvalidKeyswitchZone { .. })
    ));

    let good_zone = match (MidiNote::new(12), MidiNote::new(35)) {
        (Ok(lo), Ok(hi)) => NoteRange::new(lo, hi),
        _ => fail_abort(),
    };
    let good_zone = match good_zone {
        Ok(r) => r,
        Err(_) => fail_abort(),
    };
    let mut map = match KeyswitchArticulationMap::new(
        "test.slot_collision",
        "槽位冲突测试",
        "Vendor",
        "Keys",
        1,
        ch,
        playable,
        Some(good_zone),
    ) {
        Ok(m) => m,
        Err(_) => fail_abort(),
    };
    let colliding_note = match MidiNote::new(60) {
        Ok(n) => n,
        Err(_) => fail_abort(),
    };
    let vel = match MidiValue7::new(100) {
        Ok(v) => v,
        Err(_) => fail_abort(),
    };
    let slot_id = match ArticulationId::new("bad_ks") {
        Ok(id) => id,
        Err(_) => fail_abort(),
    };
    let reg = map.register_slot(ArticulationSlot {
        id: slot_id,
        name: "非法键位".to_string(),
        short_label: "BAD".to_string(),
        category: ArticulationCategory::Custom,
        group_id: None,
        playback_behavior: PlaybackBehavior::Latching,
        priority: 1,
        symbol_code: "X".to_string(),
        pre_roll_ticks: 0,
        release_delay_ticks: 0,
        transpose_semitones: 0,
        velocity_offset: 0,
        expression_cc: None,
        dynamics_cc: None,
        actions: vec![TriggerAction::KeyswitchNote {
            note: colliding_note,
            velocity: vel,
            pre_roll_ticks: 0,
            duration_ticks: 10,
            hold_mode: KeyswitchHoldMode::Latch,
        }],
        remote: RemoteTrigger::RemoteNone,
        tags: BTreeSet::new(),
    });
    assert!(matches!(
        reg,
        Err(KeyswitchMapError::KeyswitchOverlapsPlayableRange { .. })
    ));
}

#[test]
fn duplicate_keyswitch_trigger_and_remote_conflicts_are_detected() {
    let mut map = match preset_orchestral_strings_map() {
        Ok(m) => m,
        Err(_) => fail_abort(),
    };
    let dup_id = match ArticulationId::new("sustain_dup") {
        Ok(id) => id,
        Err(_) => fail_abort(),
    };
    let group_id = match GroupId::new("bowing_mode") {
        Ok(id) => id,
        Err(_) => fail_abort(),
    };
    let ks_note = match MidiNote::new(12) {
        Ok(n) => n,
        Err(_) => fail_abort(),
    };
    let vel = match MidiValue7::new(100) {
        Ok(v) => v,
        Err(_) => fail_abort(),
    };
    let reg = map.register_slot(ArticulationSlot {
        id: dup_id,
        name: "重复长音".to_string(),
        short_label: "DUP".to_string(),
        category: ArticulationCategory::Sustain,
        group_id: Some(group_id),
        playback_behavior: PlaybackBehavior::Latching,
        priority: 1,
        symbol_code: "D".to_string(),
        pre_roll_ticks: 0,
        release_delay_ticks: 0,
        transpose_semitones: 0,
        velocity_offset: 0,
        expression_cc: None,
        dynamics_cc: None,
        actions: vec![TriggerAction::KeyswitchNote {
            note: ks_note,
            velocity: vel,
            pre_roll_ticks: 0,
            duration_ticks: 10,
            hold_mode: KeyswitchHoldMode::Latch,
        }],
        remote: RemoteTrigger::RemoteNote {
            note: ks_note,
            velocity_range: VelocityRange::full(),
        },
        tags: BTreeSet::new(),
    });
    assert!(reg.is_ok());
    assert!(matches!(
        map.validate(),
        Err(KeyswitchMapError::KeyswitchTriggerConflict { .. })
    ));
    let report = map.audit();
    assert!(report.has_errors());
    assert!(report.conflict_count >= 1);
}

#[test]
fn compile_sequence_deduplicates_latching_and_wraps_momentary() {
    let map = match preset_orchestral_strings_map() {
        Ok(m) => m,
        Err(_) => fail_abort(),
    };
    let ch1 = match MidiChannel::new(1) {
        Ok(c) => c,
        Err(_) => fail_abort(),
    };
    let n60 = match MidiNote::new(60) {
        Ok(n) => n,
        Err(_) => fail_abort(),
    };
    let n64 = match MidiNote::new(64) {
        Ok(n) => n,
        Err(_) => fail_abort(),
    };
    let v90 = match MidiValue7::new(90) {
        Ok(v) => v,
        Err(_) => fail_abort(),
    };
    let sus = match ArticulationId::new("sustain") {
        Ok(id) => id,
        Err(_) => fail_abort(),
    };
    let trem = match ArticulationId::new("tremolo") {
        Ok(id) => id,
        Err(_) => fail_abort(),
    };
    let reqs = vec![
        MusicalNoteRequest {
            note_id: 1,
            start_tick: 0,
            duration_ticks: 480,
            note: n60,
            velocity: v90,
            channel: ch1,
            articulation_id: Some(sus.clone()),
        },
        MusicalNoteRequest {
            note_id: 2,
            start_tick: 480,
            duration_ticks: 480,
            note: n64,
            velocity: v90,
            channel: ch1,
            articulation_id: Some(sus),
        },
        MusicalNoteRequest {
            note_id: 3,
            start_tick: 960,
            duration_ticks: 480,
            note: n60,
            velocity: v90,
            channel: ch1,
            articulation_id: Some(trem),
        },
    ];
    let events = match map.compile_sequence(&reqs) {
        Ok(e) => e,
        Err(_) => fail_abort(),
    };
    let ks_ons = events
        .iter()
        .filter(|e| matches!(e.kind, ResolvedMidiEventKind::KeyswitchNoteOn { .. }))
        .count();
    assert_eq!(ks_ons, 2);

    let trem_off = events.iter().find(|e| {
        matches!(
            e.kind,
            ResolvedMidiEventKind::KeyswitchNoteOff { note } if note.get() == 17
        )
    });
    assert!(matches!(trem_off, Some(ev) if ev.tick == 1446));
}

#[test]
fn chase_state_resolves_latest_latching_articulation() {
    let map = match preset_orchestral_strings_map() {
        Ok(m) => m,
        Err(_) => fail_abort(),
    };
    let ch1 = match MidiChannel::new(1) {
        Ok(c) => c,
        Err(_) => fail_abort(),
    };
    let n60 = match MidiNote::new(60) {
        Ok(n) => n,
        Err(_) => fail_abort(),
    };
    let v80 = match MidiValue7::new(80) {
        Ok(v) => v,
        Err(_) => fail_abort(),
    };
    let pizz = match ArticulationId::new("pizzicato") {
        Ok(id) => id,
        Err(_) => fail_abort(),
    };
    let trem = match ArticulationId::new("tremolo") {
        Ok(id) => id,
        Err(_) => fail_abort(),
    };
    let reqs = vec![
        MusicalNoteRequest {
            note_id: 1,
            start_tick: 100,
            duration_ticks: 100,
            note: n60,
            velocity: v80,
            channel: ch1,
            articulation_id: Some(pizz.clone()),
        },
        MusicalNoteRequest {
            note_id: 2,
            start_tick: 250,
            duration_ticks: 100,
            note: n60,
            velocity: v80,
            channel: ch1,
            articulation_id: Some(trem),
        },
    ];
    let state = match map.compute_chase_state(400, &reqs) {
        Ok(s) => s,
        Err(_) => fail_abort(),
    };
    assert_eq!(state.get("bowing_mode"), Some(&pizz));
}

#[test]
fn remote_lookup_and_filtering_work() {
    let strings = match preset_orchestral_strings_map() {
        Ok(m) => m,
        Err(_) => fail_abort(),
    };
    let n14 = match MidiNote::new(14) {
        Ok(n) => n,
        Err(_) => fail_abort(),
    };
    let found = strings.lookup_by_remote_note(n14, 64);
    assert_eq!(found.map(|s| s.id.as_str()), Some("staccato"));
    assert_eq!(
        strings
            .find_by_category(ArticulationCategory::Pizzicato)
            .len(),
        1
    );
    assert_eq!(strings.find_by_tag("strings").len(), 7);

    let brass = match preset_solo_brass_map() {
        Ok(m) => m,
        Err(_) => fail_abort(),
    };
    let cc58 = match MidiCcNumber::new(58) {
        Ok(c) => c,
        Err(_) => fail_abort(),
    };
    let v4 = match MidiValue7::new(4) {
        Ok(v) => v,
        Err(_) => fail_abort(),
    };
    assert_eq!(
        brass.lookup_by_remote_cc(cc58, v4).map(|s| s.id.as_str()),
        Some("sordino")
    );
}

#[test]
fn diff_and_fingerprint_detect_changes() {
    let a = match preset_acoustic_guitar_map() {
        Ok(m) => m,
        Err(_) => fail_abort(),
    };
    let mut b = a.clone();
    assert!(a.diff(&b).is_empty());
    assert_eq!(a.fingerprint_u64(), b.fingerprint_u64());

    let slide_id = match ArticulationId::new("slide_fx") {
        Ok(id) => id,
        Err(_) => fail_abort(),
    };
    assert!(b.remove_slot(&slide_id).is_ok());
    b.name = "木吉他演奏法映射修订版".to_string();

    let diff = a.diff(&b);
    assert!(!diff.is_empty());
    assert!(diff.removed_slots.contains(&slide_id));
    assert!(diff.metadata_changed.contains(&"名称".to_string()));
    assert_ne!(a.fingerprint_u64(), b.fingerprint_u64());
}

#[test]
fn compile_sequence_rejects_unsorted_or_zero_duration() {
    let map = match preset_acoustic_guitar_map() {
        Ok(m) => m,
        Err(_) => fail_abort(),
    };
    let ch3 = match MidiChannel::new(3) {
        Ok(c) => c,
        Err(_) => fail_abort(),
    };
    let n52 = match MidiNote::new(52) {
        Ok(n) => n,
        Err(_) => fail_abort(),
    };
    let v100 = match MidiValue7::new(100) {
        Ok(v) => v,
        Err(_) => fail_abort(),
    };
    let zero_dur = [MusicalNoteRequest {
        note_id: 7,
        start_tick: 0,
        duration_ticks: 0,
        note: n52,
        velocity: v100,
        channel: ch3,
        articulation_id: None,
    }];
    assert!(matches!(
        map.compile_sequence(&zero_dur),
        Err(KeyswitchMapError::InvalidDurationTick { note_id: 7 })
    ));

    let unsorted = [
        MusicalNoteRequest {
            note_id: 1,
            start_tick: 200,
            duration_ticks: 100,
            note: n52,
            velocity: v100,
            channel: ch3,
            articulation_id: None,
        },
        MusicalNoteRequest {
            note_id: 2,
            start_tick: 100,
            duration_ticks: 100,
            note: n52,
            velocity: v100,
            channel: ch3,
            articulation_id: None,
        },
    ];
    assert!(matches!(
        map.compile_sequence(&unsorted),
        Err(KeyswitchMapError::NoteOrderingViolation {
            prev_tick: 200,
            current_tick: 100
        })
    ));
}

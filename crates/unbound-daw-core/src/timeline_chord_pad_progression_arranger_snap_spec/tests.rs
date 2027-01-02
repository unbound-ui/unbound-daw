use super::*;

fn sample_key_c_major() -> MusicalKey {
    MusicalKey::new(PitchClass::C, ScaleKind::Major)
}

fn sample_progression() -> ProgressionTrack {
    let mut track = ProgressionTrack::new(
        "主歌和弦进行",
        TimeSignature::standard_four_four(),
        sample_key_c_major(),
        120_000,
    )
    .ok();
    if let Some(ref mut t) = track {
        let ev1 = ProgressionChordEvent::new(
            ChordEventId(1),
            TickRange {
                start: 0,
                end: 1920,
            },
            ChordSymbol::new(PitchClass::C, ChordQuality::Major),
            "C",
        );
        let ev2 = ProgressionChordEvent::new(
            ChordEventId(2),
            TickRange {
                start: 1920,
                end: 3840,
            },
            ChordSymbol::new(PitchClass::A, ChordQuality::Minor),
            "Am",
        );
        let ev3 = ProgressionChordEvent::new(
            ChordEventId(3),
            TickRange {
                start: 3840,
                end: 5760,
            },
            ChordSymbol::new(PitchClass::F, ChordQuality::Major),
            "F",
        );
        let ev4 = ProgressionChordEvent::new(
            ChordEventId(4),
            TickRange {
                start: 5760,
                end: 7680,
            },
            ChordSymbol::new(PitchClass::G, ChordQuality::Dominant7),
            "G7",
        );
        if let Ok(e) = ev1 {
            let _ = t.add_event(e);
        }
        if let Ok(e) = ev2 {
            let _ = t.add_event(e);
        }
        if let Ok(e) = ev3 {
            let _ = t.add_event(e);
        }
        if let Ok(e) = ev4 {
            let _ = t.add_event(e);
        }
    }
    match track {
        Some(t) => t,
        None => ProgressionTrack {
            name: String::from("回退进行轨"),
            time_sig: TimeSignature::standard_four_four(),
            default_key: sample_key_c_major(),
            bpm_millis: 120_000,
            events: BTreeMap::new(),
            key_changes: BTreeMap::new(),
            max_events: 64,
        },
    }
}

fn note_at(val: u8) -> MidiNote {
    match MidiNote::new(val) {
        Ok(n) => n,
        Err(_) => match MidiNote::new(60) {
            Ok(fallback) => fallback,
            Err(_) => unreachable_safe_note(),
        },
    }
}

fn unreachable_safe_note() -> MidiNote {
    let mut i = 0u8;
    while i < 128 {
        if let Ok(n) = MidiNote::new(i) {
            return n;
        }
        i += 1;
    }
    loop {
        if let Ok(n) = MidiNote::new(0) {
            return n;
        }
    }
}

fn range_of(start: u64, end: u64) -> TickRange {
    TickRange { start, end }
}

fn build_midi_track(id: u64, mode: FollowMode, retrigger: RetriggerMode) -> TimelineTrack {
    let mut tr = TimelineTrack {
        id: TrackId(id),
        name: format!("MIDI轨道-{id}"),
        kind: TrackKind::Midi,
        follow_config: TrackFollowConfig::default_for(TrackKind::Midi),
        clips: BTreeMap::new(),
        muted: false,
        solo: false,
        locked: false,
        max_clips: 64,
        max_notes_per_clip: 256,
    };
    tr.follow_config.mode = mode;
    tr.follow_config.retrigger_mode = retrigger;
    let clip = TimelineClip {
        id: ClipId(id * 10),
        track_id: TrackId(id),
        name: String::from("主片段"),
        range: range_of(0, 7680),
        kind: TrackKind::Midi,
        midi_notes: BTreeMap::new(),
        audio_slices: BTreeMap::new(),
        follow_override: None,
        retrigger_override: None,
        locked: false,
    };
    let _ = tr.add_clip(clip);
    tr
}

fn build_audio_track(id: u64, mode: FollowMode, max_shift: i8) -> TimelineTrack {
    let mut tr = TimelineTrack {
        id: TrackId(id),
        name: format!("音频轨道-{id}"),
        kind: TrackKind::Audio,
        follow_config: TrackFollowConfig::default_for(TrackKind::Audio),
        clips: BTreeMap::new(),
        muted: false,
        solo: false,
        locked: false,
        max_clips: 64,
        max_notes_per_clip: 256,
    };
    tr.follow_config.mode = mode;
    tr.follow_config.max_audio_shift_semitones = max_shift;
    let clip = TimelineClip {
        id: ClipId(id * 10),
        track_id: TrackId(id),
        name: String::from("贝斯采样"),
        range: range_of(0, 7680),
        kind: TrackKind::Audio,
        midi_notes: BTreeMap::new(),
        audio_slices: BTreeMap::new(),
        follow_override: None,
        retrigger_override: None,
        locked: false,
    };
    let _ = tr.add_clip(clip);
    tr
}

#[test]
fn test_tick_range_operations_and_validation() {
    assert!(TickRange::new(100, 100).is_err());
    assert!(TickRange::new(200, 100).is_err());
    let r = TickRange::new(100, 500);
    assert!(r.is_ok());
    if let Ok(range) = r {
        assert_eq!(range.duration(), 400);
        assert!(range.contains_tick(100));
        assert!(!range.contains_tick(500));
        assert!(range.overlaps(range_of(400, 600)));
        assert!(!range.overlaps(range_of(500, 700)));
        assert_eq!(
            range.intersection(range_of(300, 700)),
            Some(range_of(300, 500))
        );
        assert!(range.is_adjacent_before(range_of(500, 900)));
        assert!(range.split_at(100).is_err());
        assert!(range.split_at(500).is_err());
        assert_eq!(
            range.split_at(250),
            Ok((range_of(100, 250), range_of(250, 500)))
        );
        assert_eq!(range.shifted_by(50), Ok(range_of(150, 550)));
        assert!(range.shifted_by(-200).is_err());
    }
}

#[test]
fn test_pitch_class_and_midi_note_math() {
    assert!(PitchClass::from_semitone(12).is_err());
    assert_eq!(PitchClass::C.transpose(7), PitchClass::G);
    assert_eq!(PitchClass::C.transpose(-1), PitchClass::B);
    assert_eq!(PitchClass::C.interval_up_to(PitchClass::F), 5);
    assert_eq!(PitchClass::C.shortest_signed_delta(PitchClass::B), -1);
    assert_eq!(PitchClass::C.shortest_signed_delta(PitchClass::D), 2);
    assert_eq!(PitchClass::Cs.sharp_name(), "C#");
    assert_eq!(PitchClass::Cs.flat_name(), "Db");
    assert!(MidiNote::new(128).is_err());
    let c4 = MidiNote::from_pc_octave(PitchClass::C, 4);
    assert!(c4.is_ok());
    if let Ok(n) = c4 {
        assert_eq!(n.value(), 60);
        assert_eq!(n.octave(), 4);
        assert_eq!(n.pitch_class(), PitchClass::C);
        assert_eq!(n.transpose_clamped(-100, 24, 108).value(), 24);
        assert_eq!(n.transpose_clamped(100, 24, 108).value(), 108);
        assert!(n.transpose_checked(80).is_err());
    }
}

#[test]
fn test_musical_key_diatonic_triads_and_relations() {
    let key = sample_key_c_major();
    assert!(key.contains_pc(PitchClass::C));
    assert!(!key.contains_pc(PitchClass::Cs));
    assert_eq!(key.degree_of(PitchClass::G), Some(5));
    assert_eq!(
        key.relative_key(),
        MusicalKey::new(PitchClass::A, ScaleKind::NaturalMinor)
    );
    assert_eq!(
        key.parallel_key(),
        MusicalKey::new(PitchClass::C, ScaleKind::NaturalMinor)
    );
    let ii = key.diatonic_triad(2);
    assert_eq!(ii, Ok(ChordSymbol::new(PitchClass::D, ChordQuality::Minor)));
    let vii = key.diatonic_triad(7);
    assert_eq!(
        vii,
        Ok(ChordSymbol::new(PitchClass::B, ChordQuality::Diminished))
    );
    assert!(key.diatonic_triad(0).is_err());
    assert!(key.diatonic_triad(8).is_err());
}

#[test]
fn test_chord_symbol_slash_common_tones_and_roman() {
    let c_maj = ChordSymbol::new(PitchClass::C, ChordQuality::Major);
    let a_min = ChordSymbol::new(PitchClass::A, ChordQuality::Minor);
    let g_over_b = ChordSymbol::new(PitchClass::G, ChordQuality::Major).with_bass(PitchClass::B);
    assert_eq!(c_maj.common_tone_count(&a_min), 2);
    assert_eq!(g_over_b.effective_bass(), PitchClass::B);
    assert_eq!(g_over_b.format_label(), "G/B");
    assert_eq!(
        a_min.roman_numeral_in_key(sample_key_c_major()),
        "im".replace("i", "vi")
    );
    assert!(c_maj.is_diatonic_in(sample_key_c_major()));
    let c_sharp = ChordSymbol::new(PitchClass::Cs, ChordQuality::Major);
    assert!(!c_sharp.is_diatonic_in(sample_key_c_major()));
    assert!(c_maj.with_voicing_spread(30).is_err());
    assert!(c_maj.voice_leading_cost(&a_min) > 0);
}

#[test]
fn test_time_signature_and_bar_beat_tick() {
    assert!(TimeSignature::new(0, 4, 480).is_err());
    assert!(TimeSignature::new(4, 3, 480).is_err());
    assert!(TimeSignature::new(4, 4, 10).is_err());
    let ts = TimeSignature::standard_four_four();
    assert_eq!(ts.ticks_per_bar(), 1920);
    assert_eq!(ts.bar_beat_tick(0), (1, 1, 0));
    assert_eq!(ts.bar_beat_tick(2400), (2, 2, 0));
}

#[test]
fn test_progression_track_crud_split_merge_and_overlap() {
    let mut p = sample_progression();
    assert_eq!(p.events.len(), 4);
    let overlap_ev = ProgressionChordEvent::new(
        ChordEventId(99),
        range_of(1000, 2000),
        ChordSymbol::new(PitchClass::D, ChordQuality::Minor),
        "Dm",
    );
    assert!(overlap_ev.is_ok());
    if let Ok(ev) = overlap_ev {
        assert!(matches!(
            p.add_event(ev),
            Err(ProgressionSnapError::OverlappingChordEvent { .. })
        ));
    }
    assert!(
        p.split_event(ChordEventId(1), 960, ChordEventId(10))
            .is_ok()
    );
    assert_eq!(p.events.len(), 5);
    assert!(
        p.merge_adjacent_events(ChordEventId(1), ChordEventId(10))
            .is_ok()
    );
    assert_eq!(p.events.len(), 4);
    assert!(p.set_event_locked(ChordEventId(2), true).is_ok());
    assert!(matches!(
        p.remove_event(ChordEventId(2)),
        Err(ProgressionSnapError::ChordEventLocked { .. })
    ));
    assert_eq!(
        p.chord_change_points(range_of(0, 7680)),
        vec![1920, 3840, 5760]
    );
}

#[test]
fn test_progression_key_change_and_transpose() {
    let mut p = sample_progression();
    let d_maj = MusicalKey::new(PitchClass::D, ScaleKind::Major);
    assert!(
        p.add_key_change(KeyChangeMarker {
            id: MarkerId(1),
            tick: 3840,
            key: d_maj,
            label: String::from("转D大调"),
        })
        .is_ok()
    );
    assert_eq!(p.active_key_at(100), sample_key_c_major());
    assert_eq!(p.active_key_at(4000), d_maj);
    assert!(p.set_event_locked(ChordEventId(4), true).is_ok());
    let changed = p.transpose_all(2);
    assert_eq!(changed, Ok(3));
    assert_eq!(p.default_key.tonic, PitchClass::D);
    if let Some(ev1) = p.events.get(&ChordEventId(1)) {
        assert_eq!(ev1.chord.root, PitchClass::D);
    }
    if let Some(ev4) = p.events.get(&ChordEventId(4)) {
        assert_eq!(ev4.chord.root, PitchClass::G);
    }
}

#[test]
fn test_midi_follow_modes_off_root_scale_chord_tones() {
    let c_maj = ChordSymbol::new(PitchClass::C, ChordQuality::Major);
    let key = sample_key_c_major();
    let mut cfg = TrackFollowConfig::default_for(TrackKind::Midi);
    let cs4 = note_at(61);
    assert_eq!(
        snap_midi_note_for_event(cs4, &c_maj, key, FollowMode::Off, &cfg),
        cs4
    );
    assert_eq!(
        snap_midi_note_for_event(cs4, &c_maj, key, FollowMode::RootOnly, &cfg).pitch_class(),
        PitchClass::C
    );
    cfg.snap_direction = SnapDirection::NearestPreferUp;
    let fs4 = note_at(66);
    assert_eq!(
        snap_midi_note_for_event(fs4, &c_maj, key, FollowMode::Scale, &cfg).pitch_class(),
        PitchClass::G
    );
    let f4 = note_at(65);
    assert_eq!(
        snap_midi_note_for_event(f4, &c_maj, key, FollowMode::ChordTones, &cfg).pitch_class(),
        PitchClass::E
    );
}

#[test]
fn test_retrigger_and_common_tone_tie_on_chord_change() {
    let mut arranger = ChordProgressionArranger::new(sample_progression());
    let mut tr = build_midi_track(1, FollowMode::ChordTones, RetriggerMode::TieIfCommonTone);
    let n_common = MidiNoteEvent::new(NoteId(1), note_at(60), range_of(0, 3840), 100, 0);
    let n_change = MidiNoteEvent::new(NoteId(2), note_at(67), range_of(0, 3840), 100, 0);
    if let Ok(n1) = n_common {
        assert!(tr.add_midi_note(ClipId(10), n1).is_ok());
    }
    if let Ok(n2) = n_change {
        assert!(tr.add_midi_note(ClipId(10), n2).is_ok());
    }
    assert!(arranger.add_track(tr).is_ok());
    let report = arranger.resolve_all();
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.note_outcomes.len(), 2);
        let o1 = &rep.note_outcomes[0];
        assert!(o1.tied_common_tone);
        assert_eq!(o1.split_segments.len(), 2);
        let o2 = &rep.note_outcomes[1];
        assert!(o2.retriggered);
        assert_eq!(o2.split_segments.len(), 2);
        assert_eq!(rep.retrigger_events.len(), 1);
    }
}

#[test]
fn test_retrigger_crossfade_and_velocity_accent() {
    let mut arranger = ChordProgressionArranger::new(sample_progression());
    let mut tr = build_midi_track(1, FollowMode::ChordTones, RetriggerMode::Crossfade);
    tr.follow_config.crossfade_ticks = 120;
    tr.follow_config.velocity_accent_on_change = 12;
    let n = MidiNoteEvent::new(NoteId(1), note_at(67), range_of(0, 3840), 90, 0);
    if let Ok(ev) = n {
        assert!(tr.add_midi_note(ClipId(10), ev).is_ok());
    }
    assert!(arranger.add_track(tr).is_ok());
    if let Ok(rep) = arranger.resolve_all() {
        let segs = &rep.note_outcomes[0].split_segments;
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].crossfade_out_ticks, 120);
        assert_eq!(segs[1].crossfade_in_ticks, 120);
        assert_eq!(segs[1].velocity, 102);
    }
}

#[test]
fn test_local_lock_exceptions_and_drum_preservation() {
    let mut arranger = ChordProgressionArranger::new(sample_progression());
    let mut tr = build_midi_track(1, FollowMode::RootOnly, RetriggerMode::None);
    let n1 = MidiNoteEvent::new(NoteId(1), note_at(64), range_of(0, 960), 100, 0);
    let mut n2 = match MidiNoteEvent::new(NoteId(2), note_at(36), range_of(0, 480), 110, 9) {
        Ok(v) => v,
        Err(_) => return,
    };
    n2.is_drum_excluded = true;
    let n3 = MidiNoteEvent::new(NoteId(3), note_at(62), range_of(0, 960), 100, 0);
    if let Ok(v) = n1 {
        assert!(tr.add_midi_note(ClipId(10), v).is_ok());
    }
    assert!(tr.add_midi_note(ClipId(10), n2).is_ok());
    if let Ok(v) = n3 {
        assert!(tr.add_midi_note(ClipId(10), v).is_ok());
    }
    assert!(arranger.add_track(tr).is_ok());
    let mut locked_notes = BTreeSet::new();
    locked_notes.insert(NoteId(1));
    assert!(
        arranger
            .add_lock(LocalLockRule {
                id: LockId(100),
                scope: LockScope::NoteSet,
                track_id: Some(TrackId(1)),
                clip_id: Some(ClipId(10)),
                range: None,
                locked_notes,
                pitch_min: None,
                pitch_max: None,
                reason: LocalLockReason::VocalMelody,
                priority: 500,
                enabled: true,
            })
            .is_ok()
    );
    if let Ok(rep) = arranger.resolve_all() {
        assert_eq!(rep.skipped_locked_count, 2);
        assert_eq!(rep.transposed_count, 1);
        assert_eq!(rep.note_outcomes[0].resolved_note.value(), 64);
        assert_eq!(
            rep.note_outcomes[0].lock_reason,
            Some(LocalLockReason::VocalMelody)
        );
        assert_eq!(rep.note_outcomes[1].resolved_note.value(), 36);
        assert_eq!(
            rep.note_outcomes[2].resolved_note.pitch_class(),
            PitchClass::C
        );
    }
}

#[test]
fn test_lock_conflict_detection_and_priority() {
    let mut arranger = ChordProgressionArranger::new(sample_progression());
    assert!(
        arranger
            .add_lock(LocalLockRule {
                id: LockId(1),
                scope: LockScope::ClipRange,
                track_id: Some(TrackId(1)),
                clip_id: None,
                range: Some(range_of(0, 3840)),
                locked_notes: BTreeSet::new(),
                pitch_min: None,
                pitch_max: None,
                reason: LocalLockReason::UserManual,
                priority: 100,
                enabled: true,
            })
            .is_ok()
    );
    assert!(
        arranger
            .add_lock(LocalLockRule {
                id: LockId(2),
                scope: LockScope::BeatWindow,
                track_id: Some(TrackId(1)),
                clip_id: None,
                range: Some(range_of(1920, 5760)),
                locked_notes: BTreeSet::new(),
                pitch_min: None,
                pitch_max: None,
                reason: LocalLockReason::PedalPoint,
                priority: 200,
                enabled: true,
            })
            .is_ok()
    );
    let conflicts = arranger.detect_lock_conflicts();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].overlapping_range, Some(range_of(1920, 3840)));
}

#[test]
fn test_audio_track_follow_mode_clamping_and_validation() {
    let mut bad_cfg = TrackFollowConfig::default_for(TrackKind::Audio);
    bad_cfg.mode = FollowMode::ChordTones;
    assert!(matches!(
        bad_cfg.validate(TrackKind::Audio),
        Err(ProgressionSnapError::UnsupportedModeForTrackKind { .. })
    ));

    let mut arranger = ChordProgressionArranger::new(sample_progression());
    let mut tr = build_audio_track(2, FollowMode::RootOnly, 3);
    let slice = AudioSliceEvent::new(NoteId(50), range_of(5760, 7680), note_at(61), 9500, 0);
    if let Ok(s) = slice {
        assert!(tr.add_audio_slice(ClipId(20), s).is_ok());
    }
    assert!(arranger.add_track(tr).is_ok());
    if let Ok(rep) = arranger.resolve_all() {
        assert_eq!(rep.audio_outcomes.len(), 1);
        let out = &rep.audio_outcomes[0];
        assert!(out.clamped_by_limit);
        assert_eq!(out.semitone_shift, 3);
        assert_eq!(rep.clamped_count, 1);
    }
}

#[test]
fn test_apply_snap_restore_original_and_undo_redo() {
    let mut arranger = ChordProgressionArranger::new(sample_progression());
    let mut tr = build_midi_track(1, FollowMode::RootOnly, RetriggerMode::None);
    if let Ok(n) = MidiNoteEvent::new(NoteId(1), note_at(62), range_of(0, 960), 100, 0) {
        assert!(tr.add_midi_note(ClipId(10), n).is_ok());
    }
    assert!(arranger.add_track(tr).is_ok());
    let rev_before = arranger.revision();
    let applied = arranger.apply_snap_to_timeline(None);
    assert!(applied.is_ok());
    assert_eq!(arranger.revision(), rev_before + 1);
    let current_note = arranger
        .tracks
        .get(&TrackId(1))
        .and_then(|t| t.clips.get(&ClipId(10)))
        .and_then(|c| c.midi_notes.get(&NoteId(1)))
        .map(|n| n.note.value());
    assert_eq!(current_note, Some(60));
    assert!(arranger.undo().is_ok());
    let undone_note = arranger
        .tracks
        .get(&TrackId(1))
        .and_then(|t| t.clips.get(&ClipId(10)))
        .and_then(|c| c.midi_notes.get(&NoteId(1)))
        .map(|n| n.note.value());
    assert_eq!(undone_note, Some(62));
    assert!(arranger.redo().is_ok());
    let restored = arranger.restore_original_pitches(Some(TrackId(1)));
    assert_eq!(restored, Ok(1));
    let after_restore = arranger
        .tracks
        .get(&TrackId(1))
        .and_then(|t| t.clips.get(&ClipId(10)))
        .and_then(|c| c.midi_notes.get(&NoteId(1)))
        .map(|n| n.note.value());
    assert_eq!(after_restore, Some(62));
}

#[test]
fn test_preview_chord_transpose_and_diagnostics() {
    let mut arranger = ChordProgressionArranger::new(sample_progression());
    let mut tr = build_midi_track(1, FollowMode::RootOnly, RetriggerMode::None);
    if let Ok(n) = MidiNoteEvent::new(NoteId(1), note_at(60), range_of(0, 960), 100, 0) {
        assert!(tr.add_midi_note(ClipId(10), n).is_ok());
    }
    assert!(arranger.add_track(tr).is_ok());
    let preview = arranger.preview_chord_transpose(ChordEventId(1), 5);
    assert!(preview.is_ok());
    if let Ok(rep) = preview {
        assert_eq!(
            rep.note_outcomes[0].resolved_note.pitch_class(),
            PitchClass::F
        );
    }
    if let Some(ev1) = arranger.progression.events.get(&ChordEventId(1)) {
        assert_eq!(ev1.chord.root, PitchClass::C);
    }
    let stats = arranger.compute_track_stats(TrackId(1));
    assert!(stats.is_ok());
    if let Ok(s) = stats {
        assert_eq!(s.total_items, 1);
        assert_eq!(s.follow_mode, FollowMode::RootOnly);
    }
    let lines = arranger.export_diagnostic_lines();
    assert!(lines.len() >= 6);
    assert!(lines[0].contains("主歌和弦进行"));
}

#[test]
fn test_error_messages_are_chinese_and_empty_progression_rejected() {
    let err = ProgressionSnapError::InvalidMidiNote { value: 200 };
    assert!(err.to_string().contains("无效 MIDI 音符编号"));
    let empty_prog = ProgressionTrack {
        name: String::from("空进行"),
        time_sig: TimeSignature::standard_four_four(),
        default_key: sample_key_c_major(),
        bpm_millis: 120_000,
        events: BTreeMap::new(),
        key_changes: BTreeMap::new(),
        max_events: 16,
    };
    let arranger = ChordProgressionArranger::new(empty_prog);
    assert!(matches!(
        arranger.resolve_all(),
        Err(ProgressionSnapError::EmptyProgression)
    ));
}

#[test]
fn test_optimize_inversions_reduces_or_preserves_voice_leading_cost() {
    let mut p = sample_progression();
    let before = p.total_voice_leading_cost();
    let _ = p.optimize_inversions();
    let after = p.total_voice_leading_cost();
    assert!(after <= before);
}

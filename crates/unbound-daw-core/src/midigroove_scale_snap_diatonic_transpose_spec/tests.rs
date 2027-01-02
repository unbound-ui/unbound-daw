use super::{
    ChordEvent, ChordLockConfig, ChordQuality, ChordRootLockPolicy, ChordTrack,
    DiatonicTransposeConfig, KeyTrack, KeyTrackSegment, MidiEventInput, OffScaleTransposePolicy,
    OutOfScalePolicy, PitchClass, ProcessedMidiEvent, RangeFoldConfig, RangeFoldPolicy,
    RealtimeEngineConfig, RealtimeScaleSnapEngine, RealtimeSwitchPolicy, ScaleCategory, ScaleKind,
    ScaleMask, ScaleSnapError, ScaleSpec, SnapConfig, SnapOutcome, TieBreakPolicy,
    TransposeOutcome, VoiceCollisionPolicy, diatonic_transpose_note, fold_midi_pitch,
    remap_note_between_scales, snap_midi_note,
};

fn ok_or_msg<T>(res: Result<T, ScaleSnapError>) -> Result<T, String> {
    res.map_err(|err| err.to_string())
}

fn note_on(voice_id: u64, tick: u64, channel: u8, note: u8, velocity: u8) -> MidiEventInput {
    MidiEventInput::NoteOn(voice_id, tick, channel, note, velocity)
}

#[test]
fn builtin_scale_masks_and_categories_match_12tet_definitions() -> Result<(), String> {
    let builtins = ScaleKind::builtin_kinds();
    assert_eq!(builtins.len(), 18);
    for kind in builtins {
        let spec = ok_or_msg(ScaleSpec::new(PitchClass::C, kind))?;
        assert!(spec.mask.contains_interval(0));
        assert!(!kind.zh_name().is_empty());
        assert_eq!(
            ok_or_msg(ScaleMask::from_intervals(spec.intervals()))?,
            spec.mask
        );
    }

    let major = ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::Major))?;
    let dorian = ok_or_msg(ScaleSpec::new(PitchClass::D, ScaleKind::Dorian))?;
    assert_eq!(major.intervals(), &[0, 2, 4, 5, 7, 9, 11]);
    assert_eq!(major.kind.category(), ScaleCategory::DiatonicMajorMinor);
    assert_eq!(dorian.kind.category(), ScaleCategory::ChurchMode);
    assert_eq!(dorian.absolute_mask(), major.absolute_mask());
    assert_eq!(
        ok_or_msg(ScaleMask::from_absolute_and_root(
            dorian.absolute_mask(),
            PitchClass::D
        ))?,
        dorian.mask
    );

    let minor_blues = ok_or_msg(ScaleSpec::new(PitchClass::A, ScaleKind::MinorBlues))?;
    assert_eq!(minor_blues.kind.category(), ScaleCategory::Blues);
    assert_eq!(minor_blues.intervals(), &[0, 3, 5, 6, 7, 10]);

    let major_pent = ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::MajorPentatonic))?;
    assert_eq!(major_pent.kind.category(), ScaleCategory::Pentatonic);
    assert_eq!(major_pent.degree_count(), 5);

    for sym_kind in [
        ScaleKind::WholeTone,
        ScaleKind::Augmented,
        ScaleKind::HalfWholeDiminished,
        ScaleKind::WholeHalfDiminished,
    ] {
        let sym = ok_or_msg(ScaleSpec::new(PitchClass::C, sym_kind))?;
        assert!(sym.mask.is_symmetric());
        assert_eq!(
            sym.kind.category(),
            ScaleCategory::SymmetricDiminishedAugmented
        );
    }
    Ok(())
}

#[test]
fn custom_scale_mask_and_pitch_class_validation_rejects_invalid_inputs() {
    assert!(matches!(
        ScaleMask::new(0),
        Err(ScaleSnapError::InvalidBitMask(_, 0, _))
    ));
    assert!(matches!(
        ScaleMask::new(0b0010),
        Err(ScaleSnapError::InvalidBitMask(_, _, _))
    ));
    assert!(matches!(
        ScaleMask::new(0x1001),
        Err(ScaleSnapError::InvalidBitMask(_, 0x1001, _))
    ));
    assert!(matches!(
        PitchClass::from_u8(12),
        Err(ScaleSnapError::InvalidMidiParam(_, 12, _))
    ));
    assert!(matches!(
        PitchClass::from_midi(128),
        Err(ScaleSnapError::InvalidMidiParam(_, 128, _))
    ));
    assert_eq!(PitchClass::C.shortest_distance_to(PitchClass::B), 1);
    assert_eq!(PitchClass::FSharp.name(), "F#");
}

#[test]
fn tie_break_policies_cover_up_down_root_fifth_and_mute() -> Result<(), String> {
    let c_major = ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::Major))?;
    let mut cfg = SnapConfig::default_snap();

    cfg.tie_break = TieBreakPolicy::RoundUp;
    let up = ok_or_msg(snap_midi_note(61, &c_major, None, &cfg))?;
    assert_eq!(up.target_note, Some(62));
    assert!(up.tie_occurred);

    cfg.tie_break = TieBreakPolicy::RoundDown;
    assert_eq!(
        ok_or_msg(snap_midi_note(61, &c_major, None, &cfg))?.target_note,
        Some(60)
    );

    cfg.tie_break = TieBreakPolicy::PreferRoot;
    assert_eq!(
        ok_or_msg(snap_midi_note(61, &c_major, None, &cfg))?.target_note,
        Some(60)
    );
    assert_eq!(
        ok_or_msg(snap_midi_note(70, &c_major, None, &cfg))?.target_note,
        Some(71)
    );

    cfg.tie_break = TieBreakPolicy::PreferFifth;
    assert_eq!(
        ok_or_msg(snap_midi_note(66, &c_major, None, &cfg))?.target_note,
        Some(67)
    );

    cfg.tie_break = TieBreakPolicy::MuteOnTie;
    let muted = ok_or_msg(snap_midi_note(61, &c_major, None, &cfg))?;
    assert_eq!(muted.target_note, None);
    assert_eq!(muted.outcome, SnapOutcome::MutedOnTie);

    let c_pent = ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::MajorPentatonic))?;
    let non_tie = ok_or_msg(snap_midi_note(65, &c_pent, None, &cfg))?;
    assert_eq!(non_tie.target_note, Some(64));
    assert!(!non_tie.tie_occurred);
    Ok(())
}

#[test]
fn out_of_scale_preservation_and_directional_policies_work() -> Result<(), String> {
    let a_minor = ok_or_msg(ScaleSpec::new(PitchClass::A, ScaleKind::NaturalMinor))?;
    let mut cfg = SnapConfig::default_snap();

    cfg.out_of_scale = OutOfScalePolicy::PreserveOriginal;
    let preserved = ok_or_msg(snap_midi_note(68, &a_minor, None, &cfg))?;
    assert_eq!(preserved.target_note, Some(68));
    assert_eq!(preserved.outcome, SnapOutcome::PreservedOutOfScale);

    cfg.out_of_scale = OutOfScalePolicy::PreserveLeadingTone;
    assert_eq!(
        ok_or_msg(snap_midi_note(68, &a_minor, None, &cfg))?.outcome,
        SnapOutcome::PreservedLeadingTone
    );
    assert_eq!(
        ok_or_msg(snap_midi_note(63, &a_minor, None, &cfg))?.target_note,
        Some(64)
    );

    cfg.out_of_scale = OutOfScalePolicy::MuteOutOfScale;
    assert_eq!(
        ok_or_msg(snap_midi_note(68, &a_minor, None, &cfg))?.outcome,
        SnapOutcome::MutedOutOfScale
    );

    cfg.out_of_scale = OutOfScalePolicy::SnapUpOnly;
    assert_eq!(
        ok_or_msg(snap_midi_note(61, &a_minor, None, &cfg))?.target_note,
        Some(62)
    );

    cfg.out_of_scale = OutOfScalePolicy::SnapDownOnly;
    assert_eq!(
        ok_or_msg(snap_midi_note(61, &a_minor, None, &cfg))?.target_note,
        Some(60)
    );
    Ok(())
}

#[test]
fn diatonic_transpose_handles_degrees_octaves_and_modal_remap() -> Result<(), String> {
    let c_major = ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::Major))?;
    let up_third = ok_or_msg(DiatonicTransposeConfig::new(2))?;
    assert_eq!(
        ok_or_msg(diatonic_transpose_note(60, &c_major, None, &up_third))?.target_note,
        Some(64)
    );
    assert_eq!(
        ok_or_msg(diatonic_transpose_note(62, &c_major, None, &up_third))?.target_note,
        Some(65)
    );

    let down_one = ok_or_msg(DiatonicTransposeConfig::new(-1))?;
    assert_eq!(
        ok_or_msg(diatonic_transpose_note(60, &c_major, None, &down_one))?.target_note,
        Some(59)
    );

    let a_pent = ok_or_msg(ScaleSpec::new(PitchClass::A, ScaleKind::MinorPentatonic))?;
    let pent_oct = ok_or_msg(DiatonicTransposeConfig::new(5))?;
    assert_eq!(
        ok_or_msg(diatonic_transpose_note(57, &a_pent, None, &pent_oct))?.target_note,
        Some(69)
    );

    let mut preserve_chrom = ok_or_msg(DiatonicTransposeConfig::new(1))?;
    preserve_chrom.off_scale_policy = OffScaleTransposePolicy::PreserveChromaticOffset;
    let c_sharp = ok_or_msg(diatonic_transpose_note(61, &c_major, None, &preserve_chrom))?;
    assert_eq!(c_sharp.target_note, Some(63));
    assert_eq!(c_sharp.chromatic_offset_preserved, 1);
    assert_eq!(
        c_sharp.outcome,
        TransposeOutcome::TransposedWithChromaticOffset
    );

    let mut mute_off = ok_or_msg(DiatonicTransposeConfig::new(2))?;
    mute_off.off_scale_policy = OffScaleTransposePolicy::MuteOffScale;
    assert_eq!(
        ok_or_msg(diatonic_transpose_note(61, &c_major, None, &mute_off))?.outcome,
        TransposeOutcome::MutedOffScale
    );

    let c_minor = ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::NaturalMinor))?;
    let fold = RangeFoldConfig::full_midi(RangeFoldPolicy::OctaveFold);
    assert_eq!(
        ok_or_msg(remap_note_between_scales(
            64,
            &c_major,
            &c_minor,
            TieBreakPolicy::RoundUp,
            &fold
        ))?
        .target_note,
        Some(63)
    );
    Ok(())
}

#[test]
fn chord_root_lock_protects_bass_and_supports_slash_chords() -> Result<(), String> {
    let c_major = ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::Major))?;
    let f_sharp_slash_d = ok_or_msg(ChordEvent::new(
        0,
        480,
        PitchClass::FSharp,
        Some(PitchClass::D),
        ChordQuality::MajorTriad,
    ))?;
    assert_eq!(f_sharp_slash_d.effective_bass(), PitchClass::D);

    let mut snap_cfg = SnapConfig::default_snap();
    snap_cfg.chord_lock = ok_or_msg(ChordLockConfig::new(
        ChordRootLockPolicy::LockRootOnly,
        Some(54),
    ))?;

    let locked = ok_or_msg(snap_midi_note(
        42,
        &c_major,
        Some(&f_sharp_slash_d),
        &snap_cfg,
    ))?;
    assert_eq!(locked.target_note, Some(42));
    assert_eq!(locked.outcome, SnapOutcome::ChordRootLocked);
    assert_eq!(
        ok_or_msg(snap_midi_note(
            66,
            &c_major,
            Some(&f_sharp_slash_d),
            &snap_cfg
        ))?
        .target_note,
        Some(67)
    );

    let mut transpose_cfg = ok_or_msg(DiatonicTransposeConfig::new(3))?;
    transpose_cfg.chord_lock = ok_or_msg(ChordLockConfig::new(
        ChordRootLockPolicy::LockRootAndFifth,
        None,
    ))?;
    let locked_bass = ok_or_msg(diatonic_transpose_note(
        38,
        &c_major,
        Some(&f_sharp_slash_d),
        &transpose_cfg,
    ))?;
    assert_eq!(locked_bass.target_note, Some(38));
    assert_eq!(locked_bass.outcome, TransposeOutcome::ChordRootLocked);

    snap_cfg.chord_lock = ok_or_msg(ChordLockConfig::new(
        ChordRootLockPolicy::SnapToNearestChordTone,
        None,
    ))?;
    let c_maj7 = ok_or_msg(ChordEvent::new(
        0,
        480,
        PitchClass::C,
        None,
        ChordQuality::Major7,
    ))?;
    let chord_snap = ok_or_msg(snap_midi_note(62, &c_major, Some(&c_maj7), &snap_cfg))?;
    assert_eq!(chord_snap.target_note, Some(64));
    assert_eq!(chord_snap.outcome, SnapOutcome::SnappedToChordTone);
    Ok(())
}

#[test]
fn range_folding_policies_keep_pitches_within_0_to_127_and_custom_bounds() -> Result<(), String> {
    let c_major = ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::Major))?;

    let octave_cfg = RangeFoldConfig::full_midi(RangeFoldPolicy::OctaveFold);
    let high = ok_or_msg(fold_midi_pitch(132, Some(&c_major), &octave_cfg))?;
    assert_eq!((high.folded_note, high.octave_shifts), (Some(120), -1));
    let low = ok_or_msg(fold_midi_pitch(-5, Some(&c_major), &octave_cfg))?;
    assert_eq!((low.folded_note, low.octave_shifts), (Some(7), 1));

    let reflect_cfg = ok_or_msg(RangeFoldConfig::bounded(
        60,
        72,
        RangeFoldPolicy::ReflectBounce,
        TieBreakPolicy::RoundUp,
    ))?;
    assert_eq!(
        ok_or_msg(fold_midi_pitch(75, Some(&c_major), &reflect_cfg))?.folded_note,
        Some(69)
    );
    assert_eq!(
        ok_or_msg(fold_midi_pitch(57, Some(&c_major), &reflect_cfg))?.folded_note,
        Some(63)
    );

    let drop_cfg = ok_or_msg(RangeFoldConfig::bounded(
        48,
        72,
        RangeFoldPolicy::DropOutOfRange,
        TieBreakPolicy::RoundUp,
    ))?;
    assert_eq!(
        ok_or_msg(fold_midi_pitch(40, Some(&c_major), &drop_cfg))?.folded_note,
        None
    );

    let degree_fold_cfg = ok_or_msg(RangeFoldConfig::bounded(
        60,
        66,
        RangeFoldPolicy::ScaleDegreeFold,
        TieBreakPolicy::RoundDown,
    ))?;
    assert_eq!(
        ok_or_msg(fold_midi_pitch(73, Some(&c_major), &degree_fold_cfg))?.folded_note,
        Some(60)
    );

    let empty_scale = ok_or_msg(RangeFoldConfig::bounded(
        61,
        61,
        RangeFoldPolicy::ScaleDegreeFold,
        TieBreakPolicy::RoundUp,
    ))?;
    assert!(matches!(
        fold_midi_pitch(73, Some(&c_major), &empty_scale),
        Err(ScaleSnapError::EmptyScaleTargetRange(61, 61))
    ));
    Ok(())
}

#[test]
fn realtime_key_switch_prevents_retrigger_and_handles_pitch_bend_retune() -> Result<(), String> {
    let c_major = ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::Major))?;
    let c_minor = ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::NaturalMinor))?;

    let mut cfg = RealtimeEngineConfig::default_realtime();
    cfg.switch_policy = RealtimeSwitchPolicy::HoldSustainedNotes;
    let mut engine = ok_or_msg(RealtimeScaleSnapEngine::new(c_major.clone(), None, cfg))?;
    let _ = ok_or_msg(engine.process_event(note_on(1, 0, 0, 64, 100)))?;
    let held = ok_or_msg(engine.process_event(MidiEventInput::KeyChange(240, c_minor.clone())))?;
    assert_eq!(
        held,
        vec![ProcessedMidiEvent::SustainedNoteHeld(1, 240, 64, 65)]
    );
    assert_eq!(engine.stats().sustained_notes_held, 1);

    let mut bend_cfg = RealtimeEngineConfig::default_realtime();
    bend_cfg.switch_policy = RealtimeSwitchPolicy::RetuneViaPitchBend;
    bend_cfg.snap.tie_break = TieBreakPolicy::RoundDown;
    let mut bend_engine = ok_or_msg(RealtimeScaleSnapEngine::new(c_major, None, bend_cfg))?;
    let _ = ok_or_msg(bend_engine.process_event(note_on(10, 0, 1, 64, 95)))?;
    let retuned = ok_or_msg(bend_engine.process_event(MidiEventInput::KeyChange(120, c_minor)))?;
    assert_eq!(
        retuned,
        vec![ProcessedMidiEvent::PitchBendRetune(10, 120, 1, 63, -0.5)]
    );
    Ok(())
}

#[test]
fn voice_collision_policies_prevent_duplicate_pitch_stacking() -> Result<(), String> {
    let c_major = ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::Major))?;
    let mut cfg = RealtimeEngineConfig::default_realtime();
    cfg.snap.tie_break = TieBreakPolicy::RoundDown;

    cfg.collision_policy = VoiceCollisionPolicy::DeduplicateKeepExisting;
    let mut dedup = ok_or_msg(RealtimeScaleSnapEngine::new(c_major.clone(), None, cfg))?;
    let _ = ok_or_msg(dedup.process_event(note_on(1, 0, 0, 60, 100)))?;
    let dup = ok_or_msg(dedup.process_event(note_on(2, 10, 0, 61, 90)))?;
    assert_eq!(
        dup,
        vec![ProcessedMidiEvent::SuppressedDuplicate(2, 10, 60)]
    );
    assert!(ok_or_msg(dedup.process_event(MidiEventInput::NoteOff(2, 40)))?.is_empty());

    cfg.collision_policy = VoiceCollisionPolicy::StealOldestVoice;
    let mut steal = ok_or_msg(RealtimeScaleSnapEngine::new(c_major.clone(), None, cfg))?;
    let _ = ok_or_msg(steal.process_event(note_on(1, 0, 0, 60, 100)))?;
    let stolen = ok_or_msg(steal.process_event(note_on(2, 10, 0, 61, 95)))?;
    assert_eq!(stolen.len(), 2);
    assert_eq!(steal.stats().voices_stolen, 1);

    cfg.collision_policy = VoiceCollisionPolicy::ShiftToAdjacentScaleDegree;
    let mut shift = ok_or_msg(RealtimeScaleSnapEngine::new(c_major, None, cfg))?;
    let _ = ok_or_msg(shift.process_event(note_on(1, 0, 0, 60, 100)))?;
    let shifted = ok_or_msg(shift.process_event(note_on(2, 10, 0, 61, 95)))?;
    assert_eq!(shifted, vec![ProcessedMidiEvent::NoteOn(2, 10, 0, 59, 95)]);
    assert_eq!(
        ok_or_msg(shift.process_event(MidiEventInput::AllNotesOff(100)))?.len(),
        2
    );
    Ok(())
}

#[test]
fn batch_transform_engine_applies_key_track_chord_track_and_collision_rules() -> Result<(), String>
{
    let key_track = ok_or_msg(KeyTrack::new(vec![
        KeyTrackSegment {
            start_tick: 0,
            scale: ok_or_msg(ScaleSpec::new(PitchClass::C, ScaleKind::Major))?,
        },
        KeyTrackSegment {
            start_tick: 480,
            scale: ok_or_msg(ScaleSpec::new(PitchClass::D, ScaleKind::NaturalMinor))?,
        },
    ]))?;
    let chord_track = ok_or_msg(ChordTrack::new(vec![
        ok_or_msg(ChordEvent::new(
            0,
            480,
            PitchClass::C,
            None,
            ChordQuality::MajorTriad,
        ))?,
        ok_or_msg(ChordEvent::new(
            480,
            960,
            PitchClass::G,
            Some(PitchClass::B),
            ChordQuality::MajorTriad,
        ))?,
    ]))?;

    let mut cfg = RealtimeEngineConfig::default_realtime();
    cfg.snap.tie_break = TieBreakPolicy::RoundDown;
    cfg.snap.chord_lock = ok_or_msg(ChordLockConfig::new(
        ChordRootLockPolicy::LockRootOnly,
        Some(48),
    ))?;

    let mut engine = ok_or_msg(RealtimeScaleSnapEngine::new(
        key_track.scale_at(0).clone(),
        chord_track.chord_at(0).cloned(),
        cfg,
    ))?;
    assert_eq!(
        ok_or_msg(engine.process_event(note_on(1, 0, 0, 60, 100)))?,
        vec![ProcessedMidiEvent::NoteOn(1, 0, 0, 60, 100)]
    );
    assert_eq!(
        ok_or_msg(engine.process_event(note_on(2, 120, 0, 61, 100)))?,
        vec![ProcessedMidiEvent::SuppressedDuplicate(2, 120, 60)]
    );
    let _ = ok_or_msg(engine.sync_tracks(480, &key_track, &chord_track))?;
    assert_eq!(
        ok_or_msg(engine.process_event(note_on(3, 480, 0, 47, 100)))?,
        vec![ProcessedMidiEvent::NoteOn(3, 480, 0, 47, 100)]
    );
    assert_eq!(
        ok_or_msg(engine.process_event(note_on(4, 480, 0, 71, 100)))?,
        vec![ProcessedMidiEvent::NoteOn(4, 480, 0, 70, 100)]
    );
    assert_eq!(engine.stats().key_switches, 1);
    assert_eq!(engine.stats().duplicates_suppressed, 1);
    Ok(())
}

#[test]
fn error_messages_are_strictly_simplified_chinese_and_non_empty() {
    let errors = [
        ScaleSnapError::InvalidMidiParam("音高", 130, 127),
        ScaleSnapError::InvalidBitMask("音阶", 0, "空掩码"),
        ScaleSnapError::InvalidRangeBounds(80, 60),
        ScaleSnapError::TransposeStepsOutOfRange(200, 120),
        ScaleSnapError::InvalidPitchBendRange(-1.0),
        ScaleSnapError::InvalidTimeline("时间区间无效", 100, 100),
        ScaleSnapError::EmptyScaleTargetRange(61, 61),
        ScaleSnapError::UnknownActiveVoice(99),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}

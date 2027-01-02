use super::{
    CuePointKind, MidiProgramAddress, SetlistCueSpecError, SetlistSongSpec,
    SetlistTempoCueRegistry, SongCuePoint, TempoRampCurve, TempoTransitionSpec, TimeSignature,
    TransitionSource, TransitionTriggerMode, TransitionUnit,
};
use std::collections::BTreeMap;

fn make_song(
    id: &str,
    title: &str,
    bpm: f64,
    transition: TempoTransitionSpec,
    incoming_program: Option<MidiProgramAddress>,
) -> SetlistSongSpec {
    SetlistSongSpec {
        song_id: id.to_string(),
        title: title.to_string(),
        base_bpm: bpm,
        time_signature: TimeSignature::four_four(),
        default_transition: transition,
        incoming_program,
        outgoing_programs: Vec::new(),
        cue_points: BTreeMap::new(),
    }
}

fn make_addr(channel: u8, msb: u8, lsb: u8, program: u8) -> MidiProgramAddress {
    MidiProgramAddress {
        channel,
        bank_msb: msb,
        bank_lsb: lsb,
        program,
    }
}

#[test]
fn register_and_validate_songs() {
    let mut registry = SetlistTempoCueRegistry::new();
    let s1 = make_song(
        "song-01",
        "开场序曲",
        118.0,
        TempoTransitionSpec::instant(),
        Some(make_addr(0, 0, 0, 1)),
    );
    let s2 = make_song(
        "song-02",
        "主歌推进",
        132.0,
        TempoTransitionSpec::smooth_ms(
            2000,
            TempoRampCurve::SmoothStep,
            TransitionTriggerMode::QuantizedBar,
        ),
        Some(make_addr(0, 0, 0, 2)),
    );
    assert!(registry.register_song(s1).is_ok());
    assert!(registry.register_song(s2).is_ok());
    assert_eq!(registry.song_count(), 2);
    assert_eq!(registry.ordered_song_ids(), &["song-01", "song-02"]);
    assert!(registry.validate_all().is_ok());
}

#[test]
fn reject_duplicate_song_and_program() {
    let mut registry = SetlistTempoCueRegistry::new();
    let addr = make_addr(1, 0, 2, 10);
    let first = make_song(
        "alpha",
        "第一首",
        100.0,
        TempoTransitionSpec::instant(),
        Some(addr),
    );
    assert!(registry.register_song(first).is_ok());

    let dup_id = make_song(
        "alpha",
        "重复编号",
        110.0,
        TempoTransitionSpec::instant(),
        None,
    );
    assert_eq!(
        registry.register_song(dup_id),
        Err(SetlistCueSpecError::DuplicateSongId("alpha".to_string()))
    );

    let dup_pc = make_song(
        "beta",
        "重复地址",
        120.0,
        TempoTransitionSpec::instant(),
        Some(addr),
    );
    assert!(matches!(
        registry.register_song(dup_pc),
        Err(SetlistCueSpecError::DuplicateProgramBinding { .. })
    ));
}

#[test]
fn reject_invalid_bpm_and_midi_address() {
    let mut registry = SetlistTempoCueRegistry::new();
    let bad_bpm = make_song(
        "bad-bpm",
        "异常速度",
        10.0,
        TempoTransitionSpec::instant(),
        None,
    );
    assert!(matches!(
        registry.register_song(bad_bpm),
        Err(SetlistCueSpecError::InvalidTempoBpm(_))
    ));

    let bad_ch = MidiProgramAddress::new(16, 0, 0, 1);
    assert_eq!(bad_ch, Err(SetlistCueSpecError::InvalidMidiChannel(16)));

    let bad_pc = MidiProgramAddress::new(0, 0, 0, 128);
    assert!(matches!(
        bad_pc,
        Err(SetlistCueSpecError::InvalidMidiDataByte { .. })
    ));
}

#[test]
fn smooth_tempo_ramp_curves_interpolate_correctly() {
    assert!((TempoRampCurve::Linear.apply(0.5) - 0.5).abs() < 1e-9);
    assert!((TempoRampCurve::EaseIn.apply(0.5) - 0.25).abs() < 1e-9);
    assert!((TempoRampCurve::EaseOut.apply(0.5) - 0.75).abs() < 1e-9);
    assert!((TempoRampCurve::SmoothStep.apply(0.5) - 0.5).abs() < 1e-9);
    assert!((TempoRampCurve::Instant.apply(0.4) - 0.0).abs() < 1e-9);
    assert!((TempoRampCurve::Instant.apply(1.0) - 1.0).abs() < 1e-9);
}

#[test]
fn transition_by_ms_and_advance_to_completion() {
    let mut registry = SetlistTempoCueRegistry::new();
    let s1 = make_song("s1", "曲目一", 100.0, TempoTransitionSpec::instant(), None);
    let s2 = make_song(
        "s2",
        "曲目二",
        140.0,
        TempoTransitionSpec::smooth_ms(
            2000,
            TempoRampCurve::Linear,
            TransitionTriggerMode::Immediate,
        ),
        None,
    );
    assert!(registry.register_song(s1).is_ok());
    assert!(registry.register_song(s2).is_ok());
    assert!(registry.activate_initial_song("s1").is_ok());

    let plan = registry.trigger_transition_to("s2", TransitionSource::ManualSelect);
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(plan.duration_ms, 2000);
    assert_eq!(plan.remaining_ms(500), 1500);
    assert!(!plan.is_complete(500));
    assert!(plan.is_complete(2000));

    let mid = registry.advance_transition_ms(1000);
    assert_eq!(mid, Ok(Some(120.0)));
    assert_eq!(registry.active_song_id(), Some("s2"));

    let end = registry.advance_transition_ms(2000);
    assert_eq!(end, Ok(Some(140.0)));
    assert!(registry.active_plan().is_none());
}

#[test]
fn transition_by_beats_resolves_duration_ms() {
    let duration = SetlistTempoCueRegistry::resolve_duration_ms(TransitionUnit::Beats(4), 120.0);
    assert_eq!(duration, Ok(2000));

    let bad = SetlistTempoCueRegistry::resolve_duration_ms(TransitionUnit::Beats(0), 120.0);
    assert!(matches!(
        bad,
        Err(SetlistCueSpecError::InvalidTransitionBeats { .. })
    ));
}

#[test]
fn handle_midi_program_change_triggers_outgoing_and_audit() {
    let mut registry = SetlistTempoCueRegistry::new();
    let trigger = make_addr(2, 1, 0, 7);
    let out_synth = make_addr(3, 0, 0, 42);
    let mut s2 = make_song(
        "s2",
        "副歌爆发",
        128.0,
        TempoTransitionSpec::smooth_beats(
            4,
            TempoRampCurve::EaseOut,
            TransitionTriggerMode::QuantizedBar,
        ),
        Some(trigger),
    );
    s2.outgoing_programs.push(out_synth);

    assert!(
        registry
            .register_song(make_song(
                "s1",
                "前奏",
                120.0,
                TempoTransitionSpec::instant(),
                None
            ))
            .is_ok()
    );
    assert!(registry.register_song(s2).is_ok());
    assert!(registry.activate_initial_song("s1").is_ok());

    let unmatched = registry.handle_program_change(make_addr(2, 1, 0, 99));
    assert_eq!(unmatched, Ok(None));

    let matched = registry.handle_program_change(trigger);
    assert!(matched.is_ok());
    let matched = match matched {
        Ok(Some(value)) => value,
        _ => return,
    };
    assert_eq!(matched.song_id, "s2");
    assert_eq!(matched.outgoing_programs, vec![out_synth]);
    assert_eq!(matched.transition_plan.duration_ms, 2000);
    assert_eq!(registry.audit_log().len(), 2);
}

#[test]
fn arm_commit_step_and_cue_points() {
    let mut registry = SetlistTempoCueRegistry::new();
    assert!(
        registry
            .register_song(make_song(
                "s1",
                "第一首",
                100.0,
                TempoTransitionSpec::instant(),
                None
            ))
            .is_ok()
    );
    assert!(
        registry
            .register_song(make_song(
                "s2",
                "第二首",
                110.0,
                TempoTransitionSpec::instant(),
                None
            ))
            .is_ok()
    );
    assert!(
        registry
            .add_cue_point(
                "s1",
                SongCuePoint {
                    cue_id: "chorus-1".to_string(),
                    bar: 9,
                    beat: 1,
                    kind: CuePointKind::Chorus,
                }
            )
            .is_ok()
    );
    assert!(
        registry
            .add_cue_point(
                "s1",
                SongCuePoint {
                    cue_id: "bad-beat".to_string(),
                    bar: 1,
                    beat: 5,
                    kind: CuePointKind::Intro,
                }
            )
            .is_err()
    );

    assert!(registry.activate_initial_song("s1").is_ok());
    assert!(registry.arm_song("s2").is_ok());
    assert_eq!(registry.armed_song_id(), Some("s2"));

    let committed = registry.commit_armed_song();
    assert!(matches!(committed, Ok(Some(_))));
    assert_eq!(registry.active_song_id(), Some("s2"));

    assert!(registry.step_previous().is_ok());
    assert_eq!(registry.active_song_id(), Some("s1"));
    assert!(registry.step_next().is_ok());
    assert_eq!(registry.active_song_id(), Some("s2"));

    let manifest = registry.export_canonical_manifest();
    assert!(manifest.contains("0|s1|第一首|100.00|pc=none|cues=1"));
}

#[test]
fn bind_and_unbind_program_change_updates_index() {
    let mut registry = SetlistTempoCueRegistry::new();
    let old_addr = make_addr(0, 0, 0, 5);
    let new_addr = make_addr(0, 0, 0, 6);
    assert!(
        registry
            .register_song(make_song(
                "s1",
                "曲目",
                120.0,
                TempoTransitionSpec::instant(),
                Some(old_addr)
            ))
            .is_ok()
    );
    assert_eq!(registry.lookup_song_by_program(old_addr), Some("s1"));
    assert!(registry.bind_program_change("s1", new_addr).is_ok());
    assert_eq!(registry.lookup_song_by_program(old_addr), None);
    assert_eq!(registry.lookup_song_by_program(new_addr), Some("s1"));
    assert!(registry.unbind_program_change(new_addr));
    assert_eq!(registry.lookup_song_by_program(new_addr), None);
}

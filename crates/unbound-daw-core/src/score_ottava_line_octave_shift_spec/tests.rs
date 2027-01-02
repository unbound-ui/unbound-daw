use super::*;

fn sample_span(
    span_id: &str,
    staff_id: &str,
    kind: OttavaKind,
    start_tick: u64,
    end_tick: u64,
) -> OttavaSpan {
    OttavaSpan {
        span_id: span_id.to_string(),
        staff_id: staff_id.to_string(),
        end_staff_id: None,
        voice_id: None,
        kind,
        start_tick,
        end_tick,
        loco_mode: LocoMode::ExplicitLoco,
        has_end_hook: true,
        explicit_loco_tick: Some(end_tick),
        label_override: None,
        system_break_ticks: Vec::new(),
    }
}

fn sample_note(note_id: &str, staff_id: &str, tick: u64, written_midi: u8) -> OttavaNoteEvent {
    OttavaNoteEvent {
        note_id: note_id.to_string(),
        staff_id: staff_id.to_string(),
        voice_id: None,
        tick,
        written_midi,
        expected_sounding_midi: None,
        diatonic_pitch: None,
    }
}

#[test]
fn ottava_kind_offsets_and_codes() {
    assert_eq!(OttavaKind::OctaveUp.code(), "8va");
    assert_eq!(OttavaKind::OctaveUp.semitone_offset(), 12);
    assert_eq!(OttavaKind::OctaveUp.diatonic_step_offset(), 7);
    assert_eq!(OttavaKind::OctaveUp.octave_offset(), 1);
    assert!(OttavaKind::OctaveUp.is_upward());

    assert_eq!(OttavaKind::OctaveDown.code(), "8vb");
    assert_eq!(OttavaKind::OctaveDown.semitone_offset(), -12);
    assert_eq!(OttavaKind::OctaveDown.diatonic_step_offset(), -7);
    assert_eq!(OttavaKind::OctaveDown.octave_offset(), -1);
    assert!(OttavaKind::OctaveDown.is_downward());

    assert_eq!(OttavaKind::TwoOctavesUp.code(), "15ma");
    assert_eq!(OttavaKind::TwoOctavesUp.semitone_offset(), 24);
    assert_eq!(OttavaKind::TwoOctavesUp.diatonic_step_offset(), 14);
    assert_eq!(OttavaKind::TwoOctavesUp.octave_offset(), 2);

    assert_eq!(OttavaKind::TwoOctavesDown.code(), "15mb");
    assert_eq!(OttavaKind::TwoOctavesDown.semitone_offset(), -24);
    assert_eq!(OttavaKind::TwoOctavesDown.diatonic_step_offset(), -14);
    assert_eq!(OttavaKind::TwoOctavesDown.octave_offset(), -2);

    assert_eq!(OttavaKind::from_code(" 8VA "), Some(OttavaKind::OctaveUp));
    assert_eq!(
        OttavaKind::from_code("ottava_bassa"),
        Some(OttavaKind::OctaveDown)
    );
    assert_eq!(
        OttavaKind::from_code("15MA"),
        Some(OttavaKind::TwoOctavesUp)
    );
    assert_eq!(
        OttavaKind::from_code("15mb"),
        Some(OttavaKind::TwoOctavesDown)
    );
    assert_eq!(OttavaKind::from_code("22ma"), None);
    assert_eq!(OttavaKind::all().len(), 4);
}

#[test]
fn midi_roundtrip_and_bounds() {
    let written = 60;
    for kind in OttavaKind::all() {
        let sounding = match written_to_sounding_midi(written, kind, 0, 127) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "意外错误: {}", e);
                return;
            }
        };
        let back = match sounding_to_written_midi(sounding, kind, 0, 127) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "意外错误: {}", e);
                return;
            }
        };
        assert_eq!(back, written);
    }

    assert!(written_to_sounding_midi(120, OttavaKind::OctaveUp, 0, 127).is_err());
    assert!(written_to_sounding_midi(10, OttavaKind::OctaveDown, 0, 127).is_err());
    assert!(sounding_to_written_midi(12, OttavaKind::TwoOctavesUp, 0, 127).is_err());
    assert!(sounding_to_written_midi(115, OttavaKind::TwoOctavesDown, 0, 127).is_err());
}

#[test]
fn diatonic_pitch_conversion_and_shift() {
    let c5 = match DiatonicPitch::new(0, 0, 5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(c5.to_midi(), Ok(72));
    let c6 = match c5.shift_by_ottava(OttavaKind::OctaveUp) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(c6.octave, 6);
    assert_eq!(c6.to_midi(), Ok(84));
    assert_eq!(c6.to_diatonic_index() - c5.to_diatonic_index(), 7);
    assert_eq!(c6.written_from_sounding(OttavaKind::OctaveUp), Ok(c5));

    assert!(DiatonicPitch::new(7, 0, 4).is_err());
    assert!(DiatonicPitch::new(0, 3, 4).is_err());
    assert!(DiatonicPitch::new(0, 0, 10).is_err());
}

#[test]
fn valid_span_converts_notes_and_returns_loco() {
    let span = sample_span("sp1", "treble", OttavaKind::OctaveUp, 480, 1920);
    let mut n1 = sample_note("n1", "treble", 480, 72);
    n1.expected_sounding_midi = Some(84);
    n1.diatonic_pitch = DiatonicPitch::new(0, 0, 5).ok();

    let mut n2 = sample_note("n2", "treble", 1920, 72);
    n2.expected_sounding_midi = Some(72);

    let report = validate_ottava_spec(&[span], &[n1, n2], &OttavaPolicy::default());
    assert!(report.valid);
    assert_eq!(report.error_count, 0);
    assert_eq!(report.converted_notes.len(), 2);
    assert_eq!(report.converted_notes[0].sounding_midi, 84);
    assert_eq!(
        report.converted_notes[0].applied_span_id.as_deref(),
        Some("sp1")
    );
    assert_eq!(report.converted_notes[1].sounding_midi, 72);
    assert_eq!(report.converted_notes[1].applied_span_id, None);
    assert!(report.loco_ticks.contains(&1920));

    let summary = report.staff_summaries.get("treble");
    assert!(summary.is_some());
    if let Some(s) = summary {
        assert_eq!(s.span_count, 1);
        assert_eq!(s.note_count, 2);
        assert_eq!(s.shifted_note_count, 1);
        assert_eq!(s.counts_by_kind.get("8va"), Some(&1));
        assert_eq!(s.total_span_ticks, 1440);
    }
}

#[test]
fn detects_overlap_and_nesting_violations() {
    let s1 = sample_span("s1", "piano_rh", OttavaKind::OctaveUp, 0, 1920);
    let s2 = sample_span("s2", "piano_rh", OttavaKind::OctaveUp, 960, 2400);
    let report = validate_ottava_spec(&[s1, s2], &[], &OttavaPolicy::default());
    assert!(!report.valid);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::OverlappingSpan)
    );

    let outer = sample_span("outer", "piano_rh", OttavaKind::OctaveUp, 0, 3840);
    let inner = sample_span("inner", "piano_rh", OttavaKind::TwoOctavesUp, 960, 1920);
    let nested_report = validate_ottava_spec(&[outer, inner], &[], &OttavaPolicy::default());
    assert!(!nested_report.valid);
    assert!(
        nested_report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::NestedSpanNotAllowed)
    );
}

#[test]
fn voice_specific_span_resolves_without_ambiguity() {
    let mut staff_wide = sample_span("all_v", "piano_rh", OttavaKind::OctaveUp, 0, 1920);
    staff_wide.voice_id = None;
    let mut voice_one = sample_span("v1_only", "piano_rh", OttavaKind::TwoOctavesUp, 0, 1920);
    voice_one.voice_id = Some("v1".to_string());

    let spans = [staff_wide, voice_one];
    let found = find_active_span_for_note(&spans, "piano_rh", Some("v1"), 480);
    match found {
        Ok(Some(s)) => assert_eq!(s.span_id, "v1_only"),
        _ => assert!(false, "应当命中声部专属八度记号"),
    }
}

#[test]
fn detects_invalid_ticks_cross_staff_and_loco_errors() {
    let mut bad = sample_span("bad", "treble", OttavaKind::OctaveDown, 1920, 480);
    bad.end_staff_id = Some("bass".to_string());
    let report = validate_ottava_spec(&[bad], &[], &OttavaPolicy::default());
    assert!(!report.valid);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::InvalidTickOrder)
    );

    let mut cross = sample_span("cross", "treble", OttavaKind::OctaveDown, 0, 960);
    cross.end_staff_id = Some("bass".to_string());
    cross.explicit_loco_tick = Some(480);
    cross.system_break_ticks = vec![960];
    let cross_report = validate_ottava_spec(&[cross], &[], &OttavaPolicy::default());
    assert!(!cross_report.valid);
    assert!(
        cross_report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::CrossStaffSpanNotAllowed)
    );
    assert!(
        cross_report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::LocoTickOutOfRange)
    );
    assert!(
        cross_report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::InvalidSystemBreakTick)
    );
}

#[test]
fn detects_long_span_missing_loco_and_pitch_mismatch() {
    let mut long_span = sample_span("long1", "treble", OttavaKind::OctaveUp, 0, 4800);
    long_span.loco_mode = LocoMode::ImplicitEnd;
    long_span.explicit_loco_tick = None;
    long_span.has_end_hook = false;

    let mut note = sample_note("n_bad", "treble", 240, 60);
    note.expected_sounding_midi = Some(60);

    let report = validate_ottava_spec(&[long_span], &[note], &OttavaPolicy::default());
    assert!(!report.valid);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::MissingExplicitLoco)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::MissingEndHook)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::SoundingPitchMismatch)
    );
}

#[test]
fn warns_on_short_and_overlong_spans_and_duplicate_id() {
    let s1 = sample_span("dup", "treble", OttavaKind::OctaveUp, 0, 60);
    let s2 = sample_span("dup", "bass", OttavaKind::TwoOctavesDown, 0, 20_000);
    let report = validate_ottava_spec(&[s1, s2], &[], &OttavaPolicy::default());
    assert!(!report.valid);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::DuplicateSpanId)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::SpanTooShort)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::SpanTooLong)
    );
}

#[test]
fn reports_sounding_pitch_out_of_range() {
    let span = sample_span("high15", "treble", OttavaKind::TwoOctavesUp, 0, 960);
    let note = sample_note("n_high", "treble", 120, 115);
    let report = validate_ottava_spec(&[span], &[note], &OttavaPolicy::default());
    assert!(!report.valid);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == OttavaIssueCode::SoundingPitchOutOfRange)
    );
}

use super::{
    AccidentalStyle, ChordDetectorConfig, ChordDetectorError, ChordQuality, ChordSegment,
    DetectedChord, InversionKind, RealtimeChordDetector, classify_inversion, detect_chord,
    detect_chord_candidates, lookup_segment, normalize_tick_to_960, note_name_for_pc,
    pitch_classes_to_mask, rotate_mask_down, rotate_mask_up, standard_ppq, validate_segments,
};

#[test]
fn standard_ppq_matches_timebase_contract() {
    assert_eq!(standard_ppq(), 960);
    assert_eq!(normalize_tick_to_960(480, 480), Ok(960));
    assert_eq!(normalize_tick_to_960(240, 480), Ok(480));
    assert_eq!(normalize_tick_to_960(-480, 480), Ok(-960));
    assert_eq!(normalize_tick_to_960(960, 960), Ok(960));
    assert_eq!(
        normalize_tick_to_960(100, 0),
        Err(ChordDetectorError::InvalidPpq { ppq: 0 })
    );
    assert_eq!(
        normalize_tick_to_960(100, 9601),
        Err(ChordDetectorError::InvalidPpq { ppq: 9601 })
    );
}

#[test]
fn note_name_formatting_respects_accidental_style() {
    assert_eq!(note_name_for_pc(1, AccidentalStyle::Sharp), Ok("C#"));
    assert_eq!(note_name_for_pc(1, AccidentalStyle::Flat), Ok("Db"));
    assert_eq!(note_name_for_pc(10, AccidentalStyle::Sharp), Ok("A#"));
    assert_eq!(note_name_for_pc(10, AccidentalStyle::Flat), Ok("Bb"));
    assert_eq!(
        note_name_for_pc(12, AccidentalStyle::Sharp),
        Err(ChordDetectorError::InvalidPitchClass { pitch_class: 12 })
    );
}

#[test]
fn mask_rotation_round_trip() {
    let c_maj = 0b0000_1001_0001_u16;
    let g_maj = rotate_mask_up(c_maj, 7);
    assert_eq!(g_maj, Ok(0b1000_1000_0100_u16));
    if let Ok(abs) = g_maj {
        assert_eq!(rotate_mask_down(abs, 7), Ok(c_maj));
    }
    assert_eq!(
        rotate_mask_down(c_maj, 12),
        Err(ChordDetectorError::InvalidPitchClass { pitch_class: 12 })
    );
    assert_eq!(
        rotate_mask_up(c_maj, 13),
        Err(ChordDetectorError::InvalidPitchClass { pitch_class: 13 })
    );
}

#[test]
fn detects_basic_triads_and_inversions() {
    let cfg = ChordDetectorConfig::default();

    let c_maj = detect_chord(&[60, 64, 67], cfg);
    assert!(matches!(c_maj, Ok(Some(_))));
    if let Ok(Some(chord)) = c_maj {
        assert_eq!(chord.root_pc, 0);
        assert_eq!(chord.bass_pc, 0);
        assert_eq!(chord.quality, ChordQuality::Major);
        assert_eq!(chord.inversion, InversionKind::RootPosition);
        assert_eq!(chord.format_symbol(AccidentalStyle::Sharp), Ok("C".into()));
        assert_eq!(
            chord.format_zh_description(AccidentalStyle::Sharp),
            Ok("C 大三和弦（原位）".into())
        );
    }

    let c_first = detect_chord(&[52, 60, 67], cfg);
    assert!(matches!(c_first, Ok(Some(_))));
    if let Ok(Some(chord)) = c_first {
        assert_eq!(chord.root_pc, 0);
        assert_eq!(chord.bass_pc, 4);
        assert_eq!(chord.quality, ChordQuality::Major);
        assert_eq!(chord.inversion, InversionKind::FirstInversion);
        assert_eq!(
            chord.format_symbol(AccidentalStyle::Sharp),
            Ok("C/E".into())
        );
    }

    let c_second = detect_chord(&[55, 60, 64], cfg);
    assert!(matches!(c_second, Ok(Some(_))));
    if let Ok(Some(chord)) = c_second {
        assert_eq!(chord.root_pc, 0);
        assert_eq!(chord.bass_pc, 7);
        assert_eq!(chord.quality, ChordQuality::Major);
        assert_eq!(chord.inversion, InversionKind::SecondInversion);
        assert_eq!(
            chord.format_symbol(AccidentalStyle::Sharp),
            Ok("C/G".into())
        );
    }
}

#[test]
fn detects_seventh_and_extended_chords() {
    let cfg = ChordDetectorConfig::default();

    let g7 = detect_chord(&[55, 59, 62, 65], cfg);
    assert!(matches!(g7, Ok(Some(_))));
    if let Ok(Some(chord)) = g7 {
        assert_eq!(chord.root_pc, 7);
        assert_eq!(chord.quality, ChordQuality::Dominant7);
        assert_eq!(chord.inversion, InversionKind::RootPosition);
        assert_eq!(chord.format_symbol(AccidentalStyle::Sharp), Ok("G7".into()));
    }

    let g7_third = detect_chord(&[53, 55, 59, 62], cfg);
    assert!(matches!(g7_third, Ok(Some(_))));
    if let Ok(Some(chord)) = g7_third {
        assert_eq!(chord.root_pc, 7);
        assert_eq!(chord.bass_pc, 5);
        assert_eq!(chord.inversion, InversionKind::ThirdInversion);
        assert_eq!(
            chord.format_symbol(AccidentalStyle::Sharp),
            Ok("G7/F".into())
        );
    }

    let cmaj9 = detect_chord(&[48, 52, 55, 59, 62], cfg);
    assert!(matches!(cmaj9, Ok(Some(_))));
    if let Ok(Some(chord)) = cmaj9 {
        assert_eq!(chord.root_pc, 0);
        assert_eq!(chord.quality, ChordQuality::Major9);
        assert_eq!(
            chord.format_symbol(AccidentalStyle::Sharp),
            Ok("Cmaj9".into())
        );
    }
}

#[test]
fn detects_omitted_fifth_seventh_chord_and_power_chord() {
    let cfg = ChordDetectorConfig::default();

    let c7_no5 = detect_chord(&[60, 64, 70], cfg);
    assert!(matches!(c7_no5, Ok(Some(_))));
    if let Ok(Some(chord)) = c7_no5 {
        assert_eq!(chord.root_pc, 0);
        assert_eq!(chord.quality, ChordQuality::Dominant7);
        assert_eq!(chord.omitted_tones, 1);
    }

    let power = detect_chord(&[45, 52], cfg);
    assert!(matches!(power, Ok(Some(_))));
    if let Ok(Some(chord)) = power {
        assert_eq!(chord.root_pc, 9);
        assert_eq!(chord.quality, ChordQuality::Power5);
        assert_eq!(chord.format_symbol(AccidentalStyle::Sharp), Ok("A5".into()));
    }

    let no_power_cfg = ChordDetectorConfig {
        allow_power_chords: false,
        ..cfg
    };
    assert_eq!(detect_chord(&[45, 52], no_power_cfg), Ok(None));
}

#[test]
fn zero_alloc_buffer_formatting_and_overflow_error() {
    let cfg = ChordDetectorConfig::default();
    let res = detect_chord(&[61, 65, 68, 71], cfg);
    assert!(matches!(res, Ok(Some(_))));
    if let Ok(Some(chord)) = res {
        let mut buf = [0_u8; 16];
        let written = chord.format_symbol_into(AccidentalStyle::Flat, &mut buf);
        assert_eq!(written, Ok(3));
        if let Ok(len) = written {
            assert_eq!(&buf[..len], b"Db7");
        }
        let mut tiny = [0_u8; 2];
        assert_eq!(
            chord.format_symbol_into(AccidentalStyle::Flat, &mut tiny),
            Err(ChordDetectorError::BufferTooSmall {
                required: 3,
                actual: 2,
            })
        );
    }
}

#[test]
fn symmetric_chord_prefers_bass_as_root() {
    let cfg = ChordDetectorConfig::default();
    let res = detect_chord(&[62, 65, 68, 71], cfg);
    assert!(matches!(res, Ok(Some(_))));
    if let Ok(Some(dim7)) = res {
        assert_eq!(dim7.root_pc, 2);
        assert_eq!(dim7.quality, ChordQuality::Diminished7);
        assert_eq!(dim7.inversion, InversionKind::RootPosition);
    }
}

#[test]
fn candidate_ranking_returns_multiple_interpretations() {
    let cfg = ChordDetectorConfig::default();
    let mut out = [DetectedChord {
        root_pc: 0,
        bass_pc: 0,
        lowest_midi: 0,
        quality: ChordQuality::Major,
        inversion: InversionKind::RootPosition,
        chord_mask: 0,
        matched_tones: 0,
        extra_tones: 0,
        omitted_tones: 0,
        confidence_permille: 0,
        is_slash: false,
    }; 8];
    let count = detect_chord_candidates(&[60, 64, 67, 69], cfg, &mut out);
    assert!(matches!(count, Ok(n) if n >= 2));
    if let Ok(n) = count {
        assert!(out[0].confidence_permille >= out[n - 1].confidence_permille);
    }
}

#[test]
fn realtime_tracker_handles_sustain_pedal_and_velocity_zero() {
    let mut tracker = RealtimeChordDetector::default();
    assert_eq!(tracker.note_on(60, 100), Ok(()));
    assert_eq!(tracker.note_on(64, 100), Ok(()));
    assert_eq!(tracker.note_on(67, 100), Ok(()));
    assert_eq!(tracker.active_note_count(), 3);
    assert!(tracker.detect_current().is_some());

    assert_eq!(tracker.control_change(64, 127), Ok(()));
    assert!(tracker.is_sustain_down());
    assert_eq!(tracker.note_off(60), Ok(()));
    assert_eq!(tracker.note_on(64, 0), Ok(()));
    assert_eq!(tracker.active_note_count(), 3);

    assert_eq!(tracker.control_change(64, 0), Ok(()));
    assert!(!tracker.is_sustain_down());
    assert_eq!(tracker.active_note_count(), 1);
    assert!(tracker.detect_current().is_none());

    tracker.all_sound_off();
    assert_eq!(tracker.active_note_count(), 0);
}

#[test]
fn realtime_tracker_validates_midi_bounds() {
    let mut tracker = RealtimeChordDetector::default();
    assert_eq!(
        tracker.note_on(128, 100),
        Err(ChordDetectorError::InvalidMidiNote { note: 128 })
    );
    assert_eq!(
        tracker.note_on(60, 128),
        Err(ChordDetectorError::InvalidVelocity { velocity: 128 })
    );
    assert_eq!(
        tracker.control_change(128, 0),
        Err(ChordDetectorError::InvalidController { controller: 128 })
    );
    assert_eq!(
        pitch_classes_to_mask(&[60, 200]),
        Err(ChordDetectorError::InvalidMidiNote { note: 200 })
    );
}

#[test]
fn segment_validation_and_binary_lookup() {
    let cfg = ChordDetectorConfig::default();
    let c_maj = detect_chord(&[60, 64, 67], cfg);
    let g7 = detect_chord(&[55, 59, 62, 65], cfg);
    assert!(matches!((&c_maj, &g7), (Ok(Some(_)), Ok(Some(_)))));
    if let (Ok(Some(c)), Ok(Some(g))) = (c_maj, g7) {
        let s1 = ChordSegment::from_detected(0, 960, c);
        let s2 = ChordSegment::from_detected(960, 1920, g);
        assert!(matches!((&s1, &s2), (Ok(_), Ok(_))));
        if let (Ok(seg1), Ok(seg2)) = (s1, s2) {
            let timeline = [seg1, seg2];
            assert_eq!(validate_segments(&timeline), Ok(()));
            assert_eq!(lookup_segment(&timeline, 0).map(|s| s.root_pc), Some(0));
            assert_eq!(lookup_segment(&timeline, 959).map(|s| s.root_pc), Some(0));
            assert_eq!(lookup_segment(&timeline, 960).map(|s| s.root_pc), Some(7));
            assert_eq!(lookup_segment(&timeline, 1920), None);
        }
    }

    assert_eq!(
        classify_inversion(0, 11, ChordQuality::Major),
        Ok(InversionKind::SlashBass)
    );
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let err = ChordDetectorError::InvalidMidiNote { note: 130 };
    let text = err.to_string();
    assert!(text.contains("无效的 MIDI 音符编号"));
    assert!(text.contains("130"));
}

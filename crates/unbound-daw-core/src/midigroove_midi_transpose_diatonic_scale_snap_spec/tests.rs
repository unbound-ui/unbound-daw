use super::{
    BoundaryFoldPolicy, HarmonicContext, HarmonicSnapEngine, MidiNoteEvent, PitchRange,
    ScaleDefinition, ScaleMode, SnapDirection, TransposeSnapError, TransposeUnit, fold_into_range,
    snap_note_within_range, snap_raw_to_scale,
};

fn c_major() -> ScaleDefinition {
    ScaleDefinition::new(0, ScaleMode::Major)
        .ok()
        .unwrap_or(ScaleDefinition {
            root_pc: 0,
            mode: ScaleMode::Chromatic,
        })
}

fn a_minor() -> ScaleDefinition {
    ScaleDefinition::new(9, ScaleMode::NaturalMinor)
        .ok()
        .unwrap_or(ScaleDefinition {
            root_pc: 9,
            mode: ScaleMode::Chromatic,
        })
}

#[test]
fn scale_definition_and_validation() {
    let cmaj = c_major();
    assert_eq!(cmaj.mode.degree_count(), Ok(7));
    assert_eq!(cmaj.contains_pitch_class(0), Ok(true));
    assert_eq!(cmaj.contains_pitch_class(1), Ok(false));
    assert_eq!(cmaj.degree_of_pitch_class(4), Ok(Some(2)));
    assert_eq!(cmaj.degree_of_pitch_class(6), Ok(None));
    assert_eq!(cmaj.format_note_name(60), Ok("C4".to_string()));
    assert_eq!(
        ScaleDefinition::new(12, ScaleMode::Major),
        Err(TransposeSnapError::InvalidRootPitchClass(12))
    );
    assert_eq!(
        ScaleDefinition::new(0, ScaleMode::Custom(0)),
        Err(TransposeSnapError::InvalidCustomScaleMask(0))
    );
    assert_eq!(
        ScaleDefinition::new(0, ScaleMode::Custom(0x1001)),
        Err(TransposeSnapError::InvalidCustomScaleMask(0x1001))
    );
    let amin = a_minor();
    let ratio = cmaj.compatibility_ratio(&amin).ok().unwrap_or(0.0);
    assert!((ratio - 1.0).abs() < 1e-9);
    assert!(cmaj.mode.label_zh().contains("自然大调"));
}

#[test]
fn snap_directions_cover_all_modes() {
    let cmaj = c_major();
    assert_eq!(
        snap_raw_to_scale(61, cmaj, SnapDirection::NearestUp),
        Ok(Some(62))
    );
    assert_eq!(
        snap_raw_to_scale(61, cmaj, SnapDirection::NearestDown),
        Ok(Some(60))
    );
    assert_eq!(
        snap_raw_to_scale(63, cmaj, SnapDirection::Floor),
        Ok(Some(62))
    );
    assert_eq!(
        snap_raw_to_scale(63, cmaj, SnapDirection::Ceil),
        Ok(Some(64))
    );
    assert_eq!(
        snap_raw_to_scale(61, cmaj, SnapDirection::IgnoreOutOfScale),
        Ok(Some(61))
    );
    assert_eq!(
        snap_raw_to_scale(61, cmaj, SnapDirection::FilterOutOfScale),
        Ok(None)
    );
    assert_eq!(
        snap_raw_to_scale(60, cmaj, SnapDirection::FilterOutOfScale),
        Ok(Some(60))
    );
}

#[test]
fn diatonic_degree_transpose_steps_correctly() {
    let cmaj = c_major();
    assert_eq!(cmaj.step_diatonic(60, 2, SnapDirection::NearestUp), Ok(64));
    assert_eq!(cmaj.step_diatonic(60, 7, SnapDirection::NearestUp), Ok(72));
    assert_eq!(cmaj.step_diatonic(60, -1, SnapDirection::NearestUp), Ok(59));
    assert_eq!(cmaj.step_diatonic(61, 1, SnapDirection::Floor), Ok(62));
    assert_eq!(
        cmaj.step_diatonic(60, 200, SnapDirection::NearestUp),
        Err(TransposeSnapError::InvalidDegreeStep(200))
    );
}

#[test]
fn boundary_fold_policies_behave_deterministically() {
    let range = PitchRange::new(48, 72)
        .ok()
        .unwrap_or(PitchRange::standard_midi());
    let folded_high = fold_into_range(80, range, BoundaryFoldPolicy::OctaveFold);
    assert_eq!(folded_high.ok().and_then(|v| v.note), Some(68));
    let folded_low = fold_into_range(40, range, BoundaryFoldPolicy::OctaveFold);
    assert_eq!(folded_low.ok().and_then(|v| v.note), Some(52));
    let clamped = fold_into_range(90, range, BoundaryFoldPolicy::Clamp);
    assert_eq!(clamped.ok().and_then(|v| v.note), Some(72));
    let wrapped = fold_into_range(73, range, BoundaryFoldPolicy::WrapModulo);
    assert_eq!(wrapped.ok().and_then(|v| v.note), Some(48));
    let dropped = fold_into_range(90, range, BoundaryFoldPolicy::Drop);
    assert_eq!(dropped.ok().and_then(|v| v.note), None);
    let err = fold_into_range(90, range, BoundaryFoldPolicy::Error);
    assert_eq!(
        err,
        Err(TransposeSnapError::OutOfRangeStrict {
            note: 90,
            min_note: 48,
            max_note: 72
        })
    );
}

#[test]
fn tight_range_fold_and_snap_never_escapes() {
    let tight = PitchRange::new(60, 65)
        .ok()
        .unwrap_or(PitchRange::standard_midi());
    let cmaj = c_major();
    let folded = fold_into_range(80, tight, BoundaryFoldPolicy::OctaveFoldThenSnap);
    assert_eq!(folded.ok().and_then(|v| v.note), Some(60));
    let snapped = snap_note_within_range(61, cmaj, SnapDirection::NearestUp, tight);
    assert_eq!(snapped, Ok(Some(62)));
    let near_high = snap_note_within_range(65, cmaj, SnapDirection::Ceil, tight);
    assert_eq!(near_high, Ok(Some(65)));
}

#[test]
fn engine_batch_audit_and_presets() {
    let mut engine = HarmonicSnapEngine::new();
    let cmaj = c_major();
    let g_mix = ScaleDefinition::new(7, ScaleMode::Mixolydian)
        .ok()
        .unwrap_or(cmaj);
    assert_eq!(engine.register_preset("C大调", cmaj), Ok(()));
    assert_eq!(engine.get_preset("C大调"), Ok(cmaj));
    assert_eq!(engine.preset_names(), vec!["C大调".to_string()]);
    assert_eq!(
        engine.register_preset("   ", cmaj),
        Err(TransposeSnapError::EmptyPresetName)
    );

    let ctx = HarmonicContext {
        source_scale: cmaj,
        target_scale: g_mix,
        transpose: TransposeUnit::Semitones(5),
        snap_direction: SnapDirection::NearestUp,
        fold_policy: BoundaryFoldPolicy::OctaveFold,
        range: PitchRange::new(48, 72)
            .ok()
            .unwrap_or(PitchRange::standard_midi()),
    };
    let notes = vec![
        MidiNoteEvent {
            id: 1,
            tick: 0,
            duration_ticks: 480,
            note: 60,
            velocity: 100,
            channel: 0,
        },
        MidiNoteEvent {
            id: 2,
            tick: 480,
            duration_ticks: 480,
            note: 71,
            velocity: 96,
            channel: 0,
        },
        MidiNoteEvent {
            id: 3,
            tick: 960,
            duration_ticks: 480,
            note: 61,
            velocity: 90,
            channel: 0,
        },
    ];
    let report = match engine.transform_batch(&notes, &ctx) {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(report.total_input, 3);
    assert_eq!(report.kept_count, 3);
    assert_eq!(report.dropped_count, 0);
    assert_eq!(report.folded_count, 1);
    assert!(report.folded_by_id.contains(&2));
    assert_eq!(engine.history().len(), 3);
    let summary = engine.summarize_report_zh(&report);
    assert!(summary.contains("输入音符 3"));
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let err = TransposeSnapError::InvalidMidiNote(200);
    assert!(err.to_string().contains("非法的 MIDI 音高编号"));
    let range_err = PitchRange::new(80, 60);
    assert!(matches!(
        range_err,
        Err(TransposeSnapError::InvalidRange {
            min_note: 80,
            max_note: 60
        })
    ));
    let mut engine = HarmonicSnapEngine::new();
    let ctx = HarmonicContext {
        source_scale: c_major(),
        target_scale: c_major(),
        transpose: TransposeUnit::Semitones(0),
        snap_direction: SnapDirection::NearestUp,
        fold_policy: BoundaryFoldPolicy::Clamp,
        range: PitchRange::standard_midi(),
    };
    let dup = vec![
        MidiNoteEvent {
            id: 7,
            tick: 0,
            duration_ticks: 120,
            note: 60,
            velocity: 100,
            channel: 0,
        },
        MidiNoteEvent {
            id: 7,
            tick: 120,
            duration_ticks: 120,
            note: 64,
            velocity: 100,
            channel: 0,
        },
    ];
    let dup_err = engine.transform_batch(&dup, &ctx);
    assert_eq!(dup_err, Err(TransposeSnapError::DuplicateNoteId(7)));
}

use super::{
    FoldMode, GhostColorMode, GhostOverlapState, MidiNote, NoteEvent, PianoRollViewError,
    PitchClass, ScaleDefinition, ScaleKind, SnapPreference, TrackVisualStyle,
    arrangement_ghost_review_config, audit_view_plan, build_piano_roll_view_plan,
    compact_used_notes_config, default_view_config, strict_scale_compose_config,
    verify_view_fingerprint,
};
use std::collections::BTreeSet;

fn make_note(
    id: u64,
    track_id: u64,
    pitch: u8,
    start_tick: u64,
    duration_tick: u64,
    velocity: u8,
    muted: bool,
) -> Result<NoteEvent, PianoRollViewError> {
    Ok(NoteEvent {
        id,
        track_id,
        clip_id: 1,
        pitch: MidiNote::new(pitch)?,
        start_tick,
        duration_tick,
        velocity,
        muted,
        channel: 0,
    })
}

fn sample_tracks() -> Vec<TrackVisualStyle> {
    vec![
        TrackVisualStyle {
            track_id: 1,
            name: "主旋律".to_string(),
            color_rgb: (60, 170, 255),
            order_index: 0,
            visible: true,
            editable_as_ghost: true,
            muted: false,
        },
        TrackVisualStyle {
            track_id: 2,
            name: "和弦铺底".to_string(),
            color_rgb: (120, 220, 140),
            order_index: 1,
            visible: true,
            editable_as_ghost: true,
            muted: false,
        },
        TrackVisualStyle {
            track_id: 3,
            name: "静音轨".to_string(),
            color_rgb: (180, 180, 180),
            order_index: 2,
            visible: true,
            editable_as_ghost: true,
            muted: true,
        },
    ]
}

#[test]
fn scale_preset_and_snap_work() -> Result<(), PianoRollViewError> {
    let scale = ScaleDefinition::preset(PitchClass::C, ScaleKind::Major);
    assert!(scale.contains_midi(60));
    assert!(!scale.contains_midi(61));
    assert_eq!(scale.degree_of(PitchClass::G), Some(5));

    let cs4 = MidiNote::new(61)?;
    assert_eq!(
        scale.snap_note(cs4, SnapPreference::NearestDown).value(),
        60
    );
    assert_eq!(scale.snap_note(cs4, SnapPreference::NearestUp).value(), 62);
    assert_eq!(scale.snap_note(cs4, SnapPreference::Floor).value(), 60);
    assert_eq!(scale.snap_note(cs4, SnapPreference::Ceil).value(), 62);
    Ok(())
}

#[test]
fn fold_to_scale_hides_non_scale_rows_and_maps_y() -> Result<(), PianoRollViewError> {
    let mut cfg = strict_scale_compose_config(PitchClass::C, ScaleKind::Major);
    cfg.viewport.min_midi = 60;
    cfg.viewport.max_midi = 71;
    cfg.viewport.row_height_px = 16.0;

    let tracks = sample_tracks();
    let primary = vec![
        make_note(1, 1, 60, 0, 480, 100, false)?,
        make_note(2, 1, 61, 480, 480, 90, false)?,
    ];
    let plan = build_piano_roll_view_plan(&cfg, &tracks, &primary, &[])?;
    assert_eq!(plan.mapping.row_count(), 7);
    assert_eq!(plan.mapping.hidden_note_count(), 5);
    assert_eq!(plan.primary_rects.len(), 1);
    assert_eq!(plan.hidden_primary_notes, 1);
    assert_eq!(plan.mapping.hit_test_y(0.0), Some(71));
    assert_eq!(plan.mapping.hit_test_y(6.0 * 16.0 + 4.0), Some(60));
    assert!(verify_view_fingerprint(&plan));
    Ok(())
}

#[test]
fn fold_to_used_notes_respects_ghost_flag() -> Result<(), PianoRollViewError> {
    let tracks = sample_tracks();
    let primary = vec![make_note(1, 1, 60, 0, 480, 100, false)?];
    let ghost = vec![make_note(2, 2, 64, 0, 480, 80, false)?];

    let cfg_no_ghost = compact_used_notes_config(false);
    let plan_no_ghost = build_piano_roll_view_plan(&cfg_no_ghost, &tracks, &primary, &ghost)?;
    assert_eq!(plan_no_ghost.mapping.row_count(), 1);
    assert_eq!(plan_no_ghost.hidden_ghost_notes, 1);

    let cfg_with_ghost = compact_used_notes_config(true);
    let plan_with_ghost = build_piano_roll_view_plan(&cfg_with_ghost, &tracks, &primary, &ghost)?;
    assert_eq!(plan_with_ghost.mapping.row_count(), 2);
    assert_eq!(plan_with_ghost.ghost_rects.len(), 1);
    Ok(())
}

#[test]
fn ghost_harmonic_conflicts_and_muted_filter() -> Result<(), PianoRollViewError> {
    let cfg = arrangement_ghost_review_config();
    let tracks = sample_tracks();
    let primary = vec![make_note(1, 1, 60, 0, 480, 100, false)?];
    let ghost = vec![
        make_note(2, 2, 61, 0, 480, 75, false)?,
        make_note(3, 2, 60, 0, 480, 70, false)?,
        make_note(4, 2, 72, 0, 480, 70, false)?,
        make_note(5, 3, 64, 0, 480, 70, false)?,
    ];
    let plan = build_piano_roll_view_plan(&cfg, &tracks, &primary, &ghost)?;
    assert_eq!(plan.ghost_rects.len(), 3);
    assert_eq!(plan.hidden_ghost_notes, 1);
    assert_eq!(plan.conflict_count, 2);
    assert!(plan.ghost_rects.iter().any(|r| r.overlap_state
        == GhostOverlapState::DissonantMinorSecond
        && r.color_rgb == cfg.conflict_color_rgb));
    assert!(
        plan.ghost_rects
            .iter()
            .any(|r| r.overlap_state == GhostOverlapState::UnisonWithPrimary)
    );
    assert!(
        plan.ghost_rects
            .iter()
            .any(|r| r.overlap_state == GhostOverlapState::OctaveDoubling)
    );
    let report = audit_view_plan(&plan);
    assert!(report.passed);
    assert_eq!(report.conflict_count, 2);
    Ok(())
}

#[test]
fn custom_whitelist_fold_and_ghost_truncation() -> Result<(), PianoRollViewError> {
    let mut whitelist = BTreeSet::new();
    whitelist.insert(60);
    whitelist.insert(64);
    whitelist.insert(67);

    let mut cfg = default_view_config();
    cfg.fold_mode = FoldMode::FoldCustomWhitelist(whitelist);
    cfg.ghost.color_mode = GhostColorMode::UnifiedMutedTint;
    cfg.ghost.max_notes = 2;

    let tracks = sample_tracks();
    let ghost = vec![
        make_note(10, 2, 60, 0, 240, 80, false)?,
        make_note(11, 2, 64, 240, 240, 80, false)?,
        make_note(12, 2, 67, 480, 240, 80, false)?,
    ];
    let plan = build_piano_roll_view_plan(&cfg, &tracks, &[], &ghost)?;
    assert_eq!(plan.mapping.row_count(), 3);
    assert_eq!(plan.ghost_rects.len(), 2);
    assert_eq!(plan.truncated_ghost_notes, 1);
    assert!(
        plan.ghost_rects
            .iter()
            .all(|r| r.color_rgb == cfg.ghost_unified_rgb && !r.clickable)
    );
    let report = audit_view_plan(&plan);
    assert!(!report.passed);
    assert!(!report.warnings.is_empty());
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let mut cfg = default_view_config();
    cfg.viewport.tick_start = 1000;
    cfg.viewport.tick_end = 500;
    let err = build_piano_roll_view_plan(&cfg, &[], &[], &[]).err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.message_zh().contains("视口时间范围无效"));
    }

    let mut cfg2 = default_view_config();
    cfg2.ghost.whitelist_tracks.insert(9);
    cfg2.ghost.blacklist_tracks.insert(9);
    let err2 = build_piano_roll_view_plan(&cfg2, &[], &[], &[]).err();
    assert!(err2.is_some());
    if let Some(e) = err2 {
        assert!(e.message_zh().contains("白名单与黑名单"));
    }

    let midi_err = MidiNote::new(200).err();
    assert!(midi_err.is_some());
    if let Some(e) = midi_err {
        assert!(e.message_zh().contains("MIDI 音高值"));
    }
}

use super::{
    ChordOverlayPlan, ChordQuality, ChordSpan, FoldMode, HighlightRole, OverlayColor,
    OverlaySpecConfig, OverlayTheme, ScaleDefinition, ScaleFoldError, ScaleKind, blend_alpha,
    build_chord_overlay, build_fold_projection, classify_note_role, compute_in_scale_ratio,
    detect_diatonic_triads, format_pitch_label, is_black_key, pitch_class_name, snap_note_to_scale,
    validate_midi_note,
};
use std::collections::BTreeSet;

fn sample_c_major_config(mode: FoldMode) -> OverlaySpecConfig {
    let scale = match ScaleDefinition::new(0, ScaleKind::Major, Vec::new()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "创建 C 大调失败: {err}");
            loop {}
        }
    };
    OverlaySpecConfig {
        min_midi: 60,
        max_midi: 71,
        row_height: 16.0,
        fold_mode: mode,
        scale,
        show_scale_tint: true,
        show_chord_overlay: true,
        theme: OverlayTheme::default_dark(),
    }
}

fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "预期成功但返回错误: {err}");
            loop {}
        }
    }
}

#[test]
fn midi_validation_and_labels() {
    assert!(validate_midi_note(0).is_ok());
    assert!(validate_midi_note(60).is_ok());
    assert!(validate_midi_note(127).is_ok());
    assert_eq!(
        validate_midi_note(128),
        Err(ScaleFoldError::InvalidMidiNote(128))
    );
    assert_eq!(must_ok(is_black_key(60)), false);
    assert_eq!(must_ok(is_black_key(61)), true);
    assert_eq!(must_ok(pitch_class_name(0)), "C");
    assert_eq!(must_ok(pitch_class_name(11)), "B");
    assert_eq!(
        pitch_class_name(12),
        Err(ScaleFoldError::InvalidPitchClass(12))
    );
    assert_eq!(must_ok(format_pitch_label(60)), "C4");
    assert_eq!(must_ok(format_pitch_label(69)), "A4");
}

#[test]
fn scale_definition_validation_and_membership() {
    let c_major = must_ok(ScaleDefinition::new(0, ScaleKind::Major, Vec::new()));
    assert_eq!(must_ok(c_major.display_label()), "C 大调");
    assert_eq!(must_ok(c_major.contains_midi(60)), true);
    assert_eq!(must_ok(c_major.contains_midi(61)), false);
    assert_eq!(must_ok(c_major.contains_midi(64)), true);
    assert_eq!(must_ok(c_major.contains_pitch_class(11)), true);
    assert_eq!(
        c_major.contains_pitch_class(12),
        Err(ScaleFoldError::InvalidPitchClass(12))
    );

    assert_eq!(
        ScaleDefinition::new(12, ScaleKind::Major, Vec::new()),
        Err(ScaleFoldError::InvalidPitchClass(12))
    );
    assert_eq!(
        ScaleDefinition::new(0, ScaleKind::Custom, Vec::new()),
        Err(ScaleFoldError::EmptyScaleIntervals)
    );
    assert_eq!(
        ScaleDefinition::new(0, ScaleKind::Custom, vec![0, 12]),
        Err(ScaleFoldError::InvalidScaleInterval(12))
    );
}

#[test]
fn fold_projection_unfolded_and_scale_only() {
    let mut active = BTreeSet::new();
    active.insert(61);
    active.insert(64);

    let unfolded_cfg = sample_c_major_config(FoldMode::Unfolded);
    let unfolded = must_ok(build_fold_projection(&unfolded_cfg, &active));
    assert_eq!(unfolded.visible_count(), 12);
    assert_eq!(unfolded.hidden_count(), 0);
    assert_eq!(unfolded.total_height, 192.0);
    assert_eq!(unfolded.midi_at_y(0.0), Some(71));
    assert_eq!(unfolded.midi_at_y(191.5), Some(60));
    assert_eq!(unfolded.midi_at_y(192.0), None);
    assert_eq!(unfolded.midi_at_y(-1.0), None);

    let scale_cfg = sample_c_major_config(FoldMode::ScaleOnly);
    let folded = must_ok(build_fold_projection(&scale_cfg, &active));
    assert_eq!(folded.visible_count(), 7);
    assert_eq!(folded.hidden_count(), 5);
    assert!(folded.row_for_midi(61).is_none());
    let row_60 = folded.row_for_midi(60);
    assert!(row_60.is_some());
    if let Some(row) = row_60 {
        assert_eq!(row.is_root, true);
        assert_eq!(row.in_scale, true);
        assert_eq!(row.is_active, false);
    }
}

#[test]
fn fold_projection_active_and_union_modes() {
    let mut active = BTreeSet::new();
    active.insert(61);
    active.insert(64);

    let active_cfg = sample_c_major_config(FoldMode::ActiveNotesOnly);
    let active_only = must_ok(build_fold_projection(&active_cfg, &active));
    assert_eq!(active_only.visible_count(), 2);
    assert_eq!(active_only.hidden_count(), 10);
    assert_eq!(active_only.midi_at_y(0.0), Some(64));
    assert_eq!(active_only.midi_at_y(16.0), Some(61));

    let union_cfg = sample_c_major_config(FoldMode::ScaleAndActive);
    let union_proj = must_ok(build_fold_projection(&union_cfg, &active));
    assert_eq!(union_proj.visible_count(), 8);
    assert_eq!(union_proj.hidden_count(), 4);
    assert!(union_proj.row_for_midi(61).is_some());

    let slice = must_ok(union_proj.rows_in_y_range(16.0, 48.0));
    assert_eq!(slice.len(), 2);
    assert!(union_proj.rows_in_y_range(50.0, 10.0).is_err());
}

#[test]
fn chord_overlay_clipping_roles_and_dedup() {
    let cfg = sample_c_major_config(FoldMode::Unfolded);
    let active = BTreeSet::new();
    let proj = must_ok(build_fold_projection(&cfg, &active));

    let chords = vec![
        ChordSpan {
            id: 1,
            start_tick: 0,
            end_tick: 480,
            root: 0,
            quality: ChordQuality::Major,
            custom_intervals: Vec::new(),
            opacity_percent: 100,
        },
        ChordSpan {
            id: 2,
            start_tick: 480,
            end_tick: 960,
            root: 7,
            quality: ChordQuality::DominantSeventh,
            custom_intervals: Vec::new(),
            opacity_percent: 50,
        },
        ChordSpan {
            id: 3,
            start_tick: 2000,
            end_tick: 2480,
            root: 5,
            quality: ChordQuality::Major,
            custom_intervals: Vec::new(),
            opacity_percent: 80,
        },
    ];

    let plan: ChordOverlayPlan = must_ok(build_chord_overlay(&cfg, &proj, &chords, 240, 720));
    assert_eq!(plan.total_cells(), 24);
    assert_eq!(plan.cells_for_midi(60).len(), 2);
    assert_eq!(plan.cells_at_tick(300).len(), 12);
    assert_eq!(plan.cells_at_tick(500).len(), 12);
    assert_eq!(plan.cells_at_tick(1500).len(), 0);
    assert_eq!(plan.role_counts.get(&HighlightRole::ChordRoot), Some(&2));
    assert_eq!(plan.role_counts.get(&HighlightRole::ChordTone), Some(&5));

    let dup_chords = vec![chords[0].clone(), chords[0].clone()];
    assert_eq!(
        build_chord_overlay(&cfg, &proj, &dup_chords, 0, 960),
        Err(ScaleFoldError::DuplicateChordId(1))
    );
    assert!(build_chord_overlay(&cfg, &proj, &chords, 500, 500).is_err());
}

#[test]
fn chord_only_mode_skips_non_chord_rows() {
    let mut cfg = sample_c_major_config(FoldMode::Unfolded);
    cfg.show_scale_tint = false;
    cfg.show_chord_overlay = true;
    cfg.theme = OverlayTheme::high_contrast();

    let proj = must_ok(build_fold_projection(&cfg, &BTreeSet::new()));
    let chords = vec![ChordSpan {
        id: 10,
        start_tick: 0,
        end_tick: 480,
        root: 0,
        quality: ChordQuality::Minor,
        custom_intervals: Vec::new(),
        opacity_percent: 100,
    }];
    let plan = must_ok(build_chord_overlay(&cfg, &proj, &chords, 0, 480));
    assert_eq!(plan.total_cells(), 3);
    assert_eq!(plan.role_counts.get(&HighlightRole::ChordRoot), Some(&1));
    assert_eq!(plan.role_counts.get(&HighlightRole::ChordTone), Some(&2));
    assert_eq!(plan.role_counts.get(&HighlightRole::OutOfScale), None);
}

#[test]
fn classify_snap_ratio_and_diatonic_triads() {
    let c_major = must_ok(ScaleDefinition::new(0, ScaleKind::Major, Vec::new()));
    let g_maj = ChordSpan {
        id: 7,
        start_tick: 0,
        end_tick: 480,
        root: 7,
        quality: ChordQuality::Major,
        custom_intervals: Vec::new(),
        opacity_percent: 100,
    };

    assert_eq!(
        must_ok(classify_note_role(67, &c_major, Some(&g_maj))),
        HighlightRole::ChordRoot
    );
    assert_eq!(
        must_ok(classify_note_role(71, &c_major, Some(&g_maj))),
        HighlightRole::ChordTone
    );
    assert_eq!(
        must_ok(classify_note_role(60, &c_major, Some(&g_maj))),
        HighlightRole::ScaleRoot
    );
    assert_eq!(
        must_ok(classify_note_role(64, &c_major, Some(&g_maj))),
        HighlightRole::ScaleTone
    );
    assert_eq!(
        must_ok(classify_note_role(61, &c_major, Some(&g_maj))),
        HighlightRole::OutOfScale
    );

    assert_eq!(must_ok(snap_note_to_scale(60, &c_major)), 60);
    assert_eq!(must_ok(snap_note_to_scale(61, &c_major)), 60);
    assert_eq!(must_ok(snap_note_to_scale(66, &c_major)), 65);

    assert_eq!(must_ok(compute_in_scale_ratio(&[], &c_major)), 1.0);
    assert_eq!(
        must_ok(compute_in_scale_ratio(&[60, 61, 62, 64], &c_major)),
        0.75
    );

    let triads = must_ok(detect_diatonic_triads(&c_major));
    assert_eq!(triads.len(), 7);
    assert_eq!(triads[0], (0, ChordQuality::Major));
    assert_eq!(triads[1], (2, ChordQuality::Minor));
    assert_eq!(triads[6], (11, ChordQuality::Diminished));
}

#[test]
fn error_paths_and_alpha_blending() {
    let mut cfg = sample_c_major_config(FoldMode::Unfolded);
    cfg.min_midi = 72;
    cfg.max_midi = 60;
    assert!(build_fold_projection(&cfg, &BTreeSet::new()).is_err());

    cfg.min_midi = 60;
    cfg.max_midi = 72;
    cfg.row_height = 0.0;
    assert!(build_fold_projection(&cfg, &BTreeSet::new()).is_err());

    assert_eq!(must_ok(blend_alpha(200, 50)), 100);
    assert_eq!(must_ok(blend_alpha(128, 0)), 0);
    assert_eq!(
        blend_alpha(128, 101),
        Err(ScaleFoldError::InvalidOpacity(101))
    );

    let color = OverlayColor::new(10, 20, 30, 200);
    let faded = must_ok(color.with_opacity(25));
    assert_eq!(faded.alpha, 50);

    let bad_chord = ChordSpan {
        id: 99,
        start_tick: 100,
        end_tick: 100,
        root: 0,
        quality: ChordQuality::Major,
        custom_intervals: Vec::new(),
        opacity_percent: 100,
    };
    assert!(bad_chord.validate().is_err());
    let bad_custom = ChordSpan {
        id: 100,
        start_tick: 0,
        end_tick: 100,
        root: 0,
        quality: ChordQuality::Custom,
        custom_intervals: Vec::new(),
        opacity_percent: 100,
    };
    assert_eq!(
        bad_custom.validate(),
        Err(ScaleFoldError::EmptyChordIntervals)
    );
    let bad_err = ScaleFoldError::InvalidMidiNote(200);
    assert!(bad_err.to_string().contains("音高编号超出有效范围"));
}

use super::{
    GridLayoutMode, GridScaleLayoutConfig, GridScaleLayoutError, PadCoord, PadHighlightRole,
    ScaleKind, build_grid_layout, derive_scale_degree, grid_dimensions, highlight_legend,
    pitch_class_name, resolve_midi_note_for_pad, transpose_config,
};

#[test]
fn dimensions_and_pad_coords_validate() {
    assert_eq!(grid_dimensions(), (8, 8));
    let coord = PadCoord::new(3, 5);
    assert!(coord.is_ok());
    if let Ok(c) = coord {
        assert_eq!(c.linear_index(), 29);
        assert_eq!(PadCoord::from_linear_index(29), Ok(c));
    }
    assert_eq!(
        PadCoord::new(8, 0),
        Err(GridScaleLayoutError::InvalidPadCoord { row: 8, col: 0 })
    );
    assert_eq!(
        PadCoord::from_linear_index(64),
        Err(GridScaleLayoutError::InvalidLinearIndex { index: 64 })
    );
}

#[test]
fn config_validation_rejects_invalid_inputs_in_chinese() {
    let bad_root = GridScaleLayoutConfig {
        root_pitch_class: 12,
        ..GridScaleLayoutConfig::default()
    };
    let err = bad_root.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("根音音级无效"));
    }

    let bad_base = GridScaleLayoutConfig {
        base_midi_note: 128,
        ..GridScaleLayoutConfig::default()
    };
    let err_base = bad_base.validate();
    assert!(err_base.is_err());
    if let Err(e) = err_base {
        assert!(e.to_string().contains("基准 MIDI 音高无效"));
    }

    let bad_octave = GridScaleLayoutConfig {
        octave_offset: 5,
        ..GridScaleLayoutConfig::default()
    };
    assert_eq!(
        bad_octave.validate(),
        Err(GridScaleLayoutError::InvalidOctaveOffset { value: 5 })
    );

    let bad_step = GridScaleLayoutConfig {
        layout_mode: GridLayoutMode::InKey,
        scale: ScaleKind::PentatonicMajor,
        row_step_override: Some(6),
        ..GridScaleLayoutConfig::default()
    };
    assert_eq!(
        bad_step.validate(),
        Err(GridScaleLayoutError::InvalidRowStepOverride {
            value: 6,
            max_allowed: 5,
        })
    );
}

#[test]
fn in_key_major_layout_contains_only_in_scale_notes_and_highlights_roots() {
    let config = GridScaleLayoutConfig {
        root_pitch_class: 0,
        scale: ScaleKind::Major,
        layout_mode: GridLayoutMode::InKey,
        base_midi_note: 36,
        octave_offset: 0,
        row_step_override: None,
        highlight_root_octaves: true,
        dim_out_of_scale: true,
    };
    let matrix = build_grid_layout(&config);
    assert!(matrix.is_ok());
    if let Ok(m) = matrix {
        let summary = m.summary();
        assert_eq!(summary.total_pads, 64);
        assert_eq!(summary.out_of_scale_pad_count, 0);
        assert_eq!(summary.active_midi_pads, 64);
        assert!(summary.root_pad_count > 0);
        assert_eq!(summary.min_midi_note, Some(36));
        assert!(summary.unique_pitch_classes.len() == 7);

        let bottom_left = m.pad_at(0, 0);
        assert!(bottom_left.is_ok());
        if let Ok(cell) = bottom_left {
            assert_eq!(cell.midi_note, Some(36));
            assert_eq!(cell.pitch_class, Some(0));
            assert_eq!(cell.scale_degree, Some(1));
            assert_eq!(cell.highlight_role, PadHighlightRole::Root);
            assert_eq!(cell.brightness, 127);
        }

        let row1_col0 = m.pad_at(1, 0);
        assert!(row1_col0.is_ok());
        if let Ok(cell) = row1_col0 {
            assert_eq!(cell.midi_note, Some(41));
            assert_eq!(cell.scale_degree, Some(4));
            assert_eq!(cell.highlight_role, PadHighlightRole::InScale);
        }
    }
}

#[test]
fn chromatic_and_fourth_and_third_row_intervals_match_spec() {
    let fourth_cfg = GridScaleLayoutConfig {
        root_pitch_class: 2,
        scale: ScaleKind::Dorian,
        layout_mode: GridLayoutMode::Fourth,
        base_midi_note: 36,
        ..GridScaleLayoutConfig::default()
    };
    let third_cfg = GridScaleLayoutConfig {
        root_pitch_class: 2,
        scale: ScaleKind::Dorian,
        layout_mode: GridLayoutMode::Third,
        base_midi_note: 36,
        ..GridScaleLayoutConfig::default()
    };
    let chromatic_cfg = GridScaleLayoutConfig {
        root_pitch_class: 2,
        scale: ScaleKind::Dorian,
        layout_mode: GridLayoutMode::Chromatic,
        base_midi_note: 36,
        dim_out_of_scale: false,
        ..GridScaleLayoutConfig::default()
    };

    assert_eq!(
        resolve_midi_note_for_pad(&fourth_cfg, PadCoord { row: 1, col: 0 }),
        Ok(Some(41))
    );
    assert_eq!(
        resolve_midi_note_for_pad(&third_cfg, PadCoord { row: 1, col: 0 }),
        Ok(Some(40))
    );
    assert_eq!(
        resolve_midi_note_for_pad(&chromatic_cfg, PadCoord { row: 1, col: 0 }),
        Ok(Some(41))
    );

    if let Ok(m) = build_grid_layout(&chromatic_cfg) {
        let summary = m.summary();
        assert!(summary.out_of_scale_pad_count > 0);
        assert!(summary.root_pad_count > 0);
        assert_eq!(summary.unique_pitch_classes.len(), 12);
    }
}

#[test]
fn out_of_range_midi_pads_are_marked_correctly() {
    let high_cfg = GridScaleLayoutConfig {
        root_pitch_class: 0,
        scale: ScaleKind::Major,
        layout_mode: GridLayoutMode::Fourth,
        base_midi_note: 100,
        octave_offset: 1,
        ..GridScaleLayoutConfig::default()
    };
    let matrix = build_grid_layout(&high_cfg);
    assert!(matrix.is_ok());
    if let Ok(m) = matrix {
        let summary = m.summary();
        assert!(summary.out_of_range_pad_count > 0);
        assert_eq!(
            summary.active_midi_pads + summary.out_of_range_pad_count,
            64
        );
        if let Ok(top_right) = m.pad_at(7, 7) {
            assert_eq!(top_right.midi_note, None);
            assert_eq!(top_right.highlight_role, PadHighlightRole::OutOfRange);
            assert_eq!(top_right.brightness, 0);
        }
    }
}

#[test]
fn highlight_single_root_octave_only_when_disabled() {
    let cfg = GridScaleLayoutConfig {
        root_pitch_class: 0,
        scale: ScaleKind::Major,
        layout_mode: GridLayoutMode::Chromatic,
        base_midi_note: 36,
        highlight_root_octaves: false,
        ..GridScaleLayoutConfig::default()
    };
    let matrix = build_grid_layout(&cfg);
    assert!(matrix.is_ok());
    if let Ok(m) = matrix {
        let roots = m.find_root_pads();
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0], PadCoord { row: 0, col: 0 });
    }
}

#[test]
fn note_map_transpose_and_legend_work() {
    let cfg = GridScaleLayoutConfig::default();
    let transposed = transpose_config(&cfg, -2);
    assert!(transposed.is_ok());
    if let Ok(t) = transposed {
        assert_eq!(t.root_pitch_class, 10);
        assert_eq!(pitch_class_name(t.root_pitch_class), Ok("A#"));
    }

    assert_eq!(derive_scale_degree(2, ScaleKind::Major, 2), Some(1));
    assert_eq!(derive_scale_degree(2, ScaleKind::Major, 6), Some(3));
    assert_eq!(derive_scale_degree(2, ScaleKind::Major, 5), None);

    let legend = highlight_legend(&cfg);
    assert_eq!(legend.len(), 4);
    assert_eq!(
        legend.get(&PadHighlightRole::Root).map(|s| s.pulse_allowed),
        Some(true)
    );
    assert_eq!(
        legend
            .get(&PadHighlightRole::OutOfScale)
            .map(|s| s.brightness),
        Some(20)
    );

    if let Ok(m) = build_grid_layout(&cfg) {
        let note_map = m.export_note_map();
        let pad_map = m.export_pad_to_midi();
        assert!(!note_map.is_empty());
        assert_eq!(pad_map.len(), 64);
        assert!(m.find_pads_for_midi(128).is_err());
        assert!(m.find_pads_for_midi(36).is_ok());
    }
}

#[test]
fn scale_and_layout_display_names_are_chinese() {
    assert_eq!(ScaleKind::Minor.display_name_zh(), "自然小调");
    assert_eq!(ScaleKind::HarmonicMinor.display_name_zh(), "和声小调");
    assert_eq!(ScaleKind::MelodicMinor.display_name_zh(), "旋律小调");
    assert_eq!(ScaleKind::PentatonicMinor.display_name_zh(), "小调五声音阶");
    assert_eq!(ScaleKind::Mixolydian.display_name_zh(), "混合利底亚调式");
    assert_eq!(ScaleKind::Chromatic.display_name_zh(), "十二半音阶");
    assert_eq!(GridLayoutMode::InKey.display_name_zh(), "调内音阶布局");
    assert_eq!(GridLayoutMode::Fourth.display_name_zh(), "纯四度布局");
    assert_eq!(GridLayoutMode::Third.display_name_zh(), "大三度布局");
}

use super::{
    AccidentalPreference, ActiveNoteSummary, DrumPadLabel, HighlightStyleMode, PitchClass,
    PitchFoldConfig, PitchFoldMode, RgbaColor, ScaleDefinition, ScaleDegreeRole,
    ScaleHighlightFoldError, ScaleHighlightPresetRegistry, ScaleHighlightTheme, ScaleRegion,
    ScaleSnapPolicy, ScaleTemplate, ScaleTimeline, audit_pitches_against_scale,
    build_folded_layout, format_midi_note_name, is_black_key, snap_pitch_to_scale,
    transpose_pitch_diatonic,
};
use std::collections::BTreeSet;

fn must_ok<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "unexpected error: {err:?}");
            loop {}
        }
    }
}

#[test]
fn scale_templates_and_degree_roles_are_accurate() {
    let c = must_ok(PitchClass::new(0));
    let c_major = must_ok(ScaleDefinition::new(c, ScaleTemplate::Major));
    assert_eq!(c_major.scale_pitch_classes().len(), 7);
    assert_eq!(c_major.scale_title_zh(), "C 自然大调");
    assert_eq!(
        must_ok(c_major.classify_midi_pitch(60)),
        ScaleDegreeRole::Root
    );
    assert_eq!(
        must_ok(c_major.classify_midi_pitch(64)),
        ScaleDegreeRole::ChordTone
    );
    assert_eq!(
        must_ok(c_major.classify_midi_pitch(67)),
        ScaleDegreeRole::ChordTone
    );
    assert_eq!(
        must_ok(c_major.classify_midi_pitch(62)),
        ScaleDegreeRole::ScaleTone
    );
    assert_eq!(
        must_ok(c_major.classify_midi_pitch(61)),
        ScaleDegreeRole::OutOfScale
    );
    assert_eq!(
        c_major.degree_index_of(must_ok(PitchClass::new(7))),
        Some(5)
    );
    assert_eq!(c_major.degree_index_of(must_ok(PitchClass::new(6))), None);

    let with_tension = must_ok(c_major.with_tension_mask(1 << 2));
    assert_eq!(
        must_ok(with_tension.classify_midi_pitch(62)),
        ScaleDegreeRole::TensionTone
    );

    let custom = must_ok(ScaleDefinition::new(
        must_ok(PitchClass::new(2)),
        ScaleTemplate::Custom(0b0000_1001_0001),
    ));
    assert_eq!(custom.template.degree_count(), 3);
    assert!(must_ok(custom.contains_midi_pitch(62)));
    assert!(must_ok(custom.contains_midi_pitch(66)));
    assert!(must_ok(custom.contains_midi_pitch(69)));
    assert!(!must_ok(custom.contains_midi_pitch(64)));
}

#[test]
fn accidental_preferences_and_note_naming_follow_key_signature() {
    let f = must_ok(PitchClass::new(5));
    let d = must_ok(PitchClass::new(2));
    assert_eq!(
        must_ok(format_midi_note_name(
            70,
            AccidentalPreference::AutoByKey,
            f,
            false
        )),
        "Bb4"
    );
    assert_eq!(
        must_ok(format_midi_note_name(
            66,
            AccidentalPreference::AutoByKey,
            d,
            false
        )),
        "F#4"
    );
    assert_eq!(
        must_ok(format_midi_note_name(
            61,
            AccidentalPreference::Sharp,
            f,
            false
        )),
        "C#4"
    );
    assert_eq!(
        must_ok(format_midi_note_name(
            61,
            AccidentalPreference::Flat,
            d,
            false
        )),
        "Db4"
    );
    assert!(must_ok(is_black_key(61)));
    assert!(!must_ok(is_black_key(60)));
}

#[test]
fn highlight_theme_presets_and_color_blending_work() {
    let mut registry = ScaleHighlightPresetRegistry::with_defaults();
    let names = registry.list_names();
    assert_eq!(
        names,
        vec![
            "high-contrast".to_string(),
            "out-of-scale-dim".to_string(),
            "root-focus".to_string(),
            "studio-dark".to_string(),
        ]
    );

    let a = must_ok(PitchClass::new(9));
    let a_minor = must_ok(ScaleDefinition::new(a, ScaleTemplate::NaturalMinor));
    let dim_theme = must_ok(registry.get("out-of-scale-dim"));
    let root_style = must_ok(dim_theme.resolve_row_style(69, &a_minor));
    let out_style = must_ok(dim_theme.resolve_row_style(70, &a_minor));
    assert!(root_style.lane_opacity > out_style.lane_opacity);
    assert!(!root_style.show_out_of_scale_warning);
    assert!(out_style.show_out_of_scale_warning);
    assert!(root_style.degree_badge.is_empty());

    let contrast = must_ok(registry.get("high-contrast"));
    let c_style = must_ok(contrast.resolve_row_style(60, &a_minor));
    assert!(c_style.emphasize_octave_border);
    assert_eq!(c_style.degree_badge, "3·和");

    let custom_theme = ScaleHighlightTheme {
        name: "warm-amber".to_string(),
        mode: HighlightStyleMode::RootAccentOnly,
        ..ScaleHighlightTheme::root_focus()
    };
    must_ok(registry.register(custom_theme));
    assert!(registry.get("warm-amber").is_ok());

    let blended = RgbaColor::new(255, 0, 0, 128).blend_over(RgbaColor::new(0, 0, 255, 255));
    assert_eq!(blended.a, 255);
    assert!(blended.r > 120 && blended.b > 120);
}

#[test]
fn fold_to_scale_builds_descending_rows_with_gap_indicators_and_viewport_culling() {
    let c = must_ok(PitchClass::new(0));
    let scale = must_ok(ScaleDefinition::new(c, ScaleTemplate::Major));
    let theme = ScaleHighlightTheme::studio_dark();
    let config = PitchFoldConfig {
        mode: PitchFoldMode::FoldToScale,
        min_pitch: 60,
        max_pitch: 72,
        row_height_px: 20.0,
        custom_pitches: BTreeSet::new(),
        drum_pads: Vec::new(),
        always_include_selected_notes: true,
        preserve_root_rows_when_folded: false,
    };

    let layout = must_ok(build_folded_layout(&scale, &theme, &config, &[]));
    assert_eq!(layout.total_candidate_pitches, 13);
    assert_eq!(layout.visible_rows.len(), 8);
    assert_eq!(layout.hidden_pitch_count, 5);
    assert_eq!(layout.visible_rows[0].pitch, 72);
    assert_eq!(layout.visible_rows[7].pitch, 60);
    assert_eq!(layout.gap_indicators.len(), 5);
    assert_eq!(layout.total_height_px, 160.0);
    assert_eq!(layout.pitch_at_y(0.0), Some(72));
    assert_eq!(layout.pitch_at_y(159.0), Some(60));
    assert_eq!(layout.pitch_at_y(160.0), None);
    assert_eq!(layout.adjacent_visible_pitch(64, -1), Some(65));
    assert_eq!(layout.adjacent_visible_pitch(64, 1), Some(62));

    let visible_slice = must_ok(layout.visible_rows_in_viewport(25.0, 45.0));
    let sliced_pitches: Vec<u8> = visible_slice.iter().map(|r| r.pitch).collect();
    assert_eq!(sliced_pitches, vec![71, 69, 67]);
}

#[test]
fn fold_to_active_notes_and_selected_override_and_root_preservation() {
    let c = must_ok(PitchClass::new(0));
    let scale = must_ok(ScaleDefinition::new(c, ScaleTemplate::Major));
    let theme = ScaleHighlightTheme::studio_dark();
    let notes = vec![
        ActiveNoteSummary {
            pitch: 61,
            note_count: 2,
            selected_count: 1,
            min_velocity: 70,
            max_velocity: 110,
        },
        ActiveNoteSummary {
            pitch: 67,
            note_count: 3,
            selected_count: 0,
            min_velocity: 60,
            max_velocity: 100,
        },
    ];

    let active_cfg = PitchFoldConfig {
        mode: PitchFoldMode::FoldToActiveNotes,
        min_pitch: 60,
        max_pitch: 72,
        row_height_px: 16.0,
        custom_pitches: BTreeSet::new(),
        drum_pads: Vec::new(),
        always_include_selected_notes: true,
        preserve_root_rows_when_folded: true,
    };
    let layout = must_ok(build_folded_layout(&scale, &theme, &active_cfg, &notes));
    let pitches: Vec<u8> = layout.visible_rows.iter().map(|r| r.pitch).collect();
    assert_eq!(pitches, vec![72, 67, 61, 60]);
    let row_61 = match layout.row_for_pitch(61) {
        Some(row) => row,
        None => {
            assert!(false, "row 61 should exist");
            return;
        }
    };
    assert_eq!(row_61.active_note_count, 2);
    assert_eq!(row_61.selected_note_count, 1);
    assert_eq!(row_61.degree_role, ScaleDegreeRole::OutOfScale);

    let scale_only_with_selected = PitchFoldConfig {
        mode: PitchFoldMode::FoldToScale,
        preserve_root_rows_when_folded: false,
        ..active_cfg
    };
    let layout2 = must_ok(build_folded_layout(
        &scale,
        &theme,
        &scale_only_with_selected,
        &notes,
    ));
    assert!(layout2.row_for_pitch(61).is_some());
}

#[test]
fn fold_to_custom_set_and_drum_map_apply_custom_labels_and_tints() {
    let c = must_ok(PitchClass::new(0));
    let scale = must_ok(ScaleDefinition::new(c, ScaleTemplate::Chromatic));
    let theme = ScaleHighlightTheme::studio_dark();

    let mut custom_set = BTreeSet::new();
    custom_set.insert(48);
    custom_set.insert(55);
    custom_set.insert(60);
    let custom_cfg = PitchFoldConfig {
        mode: PitchFoldMode::FoldToCustomPitchSet,
        min_pitch: 36,
        max_pitch: 72,
        row_height_px: 18.0,
        custom_pitches: custom_set,
        drum_pads: Vec::new(),
        always_include_selected_notes: false,
        preserve_root_rows_when_folded: false,
    };
    let custom_layout = must_ok(build_folded_layout(&scale, &theme, &custom_cfg, &[]));
    let custom_pitches: Vec<u8> = custom_layout.visible_rows.iter().map(|r| r.pitch).collect();
    assert_eq!(custom_pitches, vec![60, 55, 48]);

    let kick_color = RgbaColor::new(240, 84, 84, 255);
    let drum_cfg = PitchFoldConfig {
        mode: PitchFoldMode::FoldToDrumMap,
        min_pitch: 36,
        max_pitch: 48,
        row_height_px: 24.0,
        custom_pitches: BTreeSet::new(),
        drum_pads: vec![
            DrumPadLabel {
                pitch: 36,
                label: "底鼓".to_string(),
                group_name: "节奏组".to_string(),
                accent_color: Some(kick_color),
            },
            DrumPadLabel {
                pitch: 38,
                label: "军鼓".to_string(),
                group_name: "节奏组".to_string(),
                accent_color: None,
            },
            DrumPadLabel {
                pitch: 42,
                label: "闭镲".to_string(),
                group_name: "镲片组".to_string(),
                accent_color: None,
            },
        ],
        always_include_selected_notes: false,
        preserve_root_rows_when_folded: false,
    };
    let drum_layout = must_ok(build_folded_layout(&scale, &theme, &drum_cfg, &[]));
    assert_eq!(drum_layout.visible_rows.len(), 3);
    assert_eq!(
        drum_layout.visible_rows[2].custom_label.as_deref(),
        Some("底鼓")
    );
    assert_eq!(
        drum_layout.visible_rows[2].visual_style.keyboard_key_tint,
        kick_color
    );
}

#[test]
fn snap_to_scale_diatonic_transpose_and_audit_report() {
    let c = must_ok(PitchClass::new(0));
    let scale = must_ok(ScaleDefinition::new(c, ScaleTemplate::Major));

    let nearest = must_ok(snap_pitch_to_scale(
        61,
        &scale,
        ScaleSnapPolicy::SnapNearest,
    ));
    assert_eq!(nearest.snapped_pitch, 60);
    assert_eq!(nearest.semitone_delta, -1);
    assert!(nearest.was_adjusted);
    assert_eq!(nearest.resulting_role, ScaleDegreeRole::Root);

    let up = must_ok(snap_pitch_to_scale(61, &scale, ScaleSnapPolicy::SnapUp));
    assert_eq!(up.snapped_pitch, 62);
    assert_eq!(up.semitone_delta, 1);

    let down = must_ok(snap_pitch_to_scale(66, &scale, ScaleSnapPolicy::SnapDown));
    assert_eq!(down.snapped_pitch, 65);

    let blocked = snap_pitch_to_scale(61, &scale, ScaleSnapPolicy::BlockOutOfScale);
    assert_eq!(
        blocked,
        Err(ScaleHighlightFoldError::PitchBlockedByScaleLock { pitch: 61 })
    );

    assert_eq!(must_ok(transpose_pitch_diatonic(60, &scale, 2)), 64);
    assert_eq!(must_ok(transpose_pitch_diatonic(60, &scale, 7)), 72);
    assert_eq!(must_ok(transpose_pitch_diatonic(64, &scale, -2)), 60);

    let report = must_ok(audit_pitches_against_scale(&[60, 64, 67, 62, 61], &scale));
    assert_eq!(report.total_notes, 5);
    assert_eq!(report.root_notes, 1);
    assert_eq!(report.chord_tone_notes, 2);
    assert_eq!(report.scale_tone_notes, 1);
    assert_eq!(report.out_of_scale_notes, 1);
    assert_eq!(report.in_scale_ratio_bps, 8000);
    assert!(report.out_of_scale_pitches.contains(&61));
}

#[test]
fn multi_region_scale_timeline_resolves_modulations_and_rejects_overlaps() {
    let c_major = must_ok(ScaleDefinition::new(
        must_ok(PitchClass::new(0)),
        ScaleTemplate::Major,
    ));
    let g_major = must_ok(ScaleDefinition::new(
        must_ok(PitchClass::new(7)),
        ScaleTemplate::Major,
    ));
    let a_minor = must_ok(ScaleDefinition::new(
        must_ok(PitchClass::new(9)),
        ScaleTemplate::HarmonicMinor,
    ));

    let mut timeline = must_ok(ScaleTimeline::new(c_major.clone()));
    must_ok(timeline.add_region(ScaleRegion {
        start_tick: 1920,
        end_tick: 3840,
        scale: g_major.clone(),
        label: "副歌转 G 大调".to_string(),
    }));
    must_ok(timeline.add_region(ScaleRegion {
        start_tick: 3840,
        end_tick: 5760,
        scale: a_minor.clone(),
        label: "桥段转 A 和声小调".to_string(),
    }));

    assert_eq!(timeline.scale_at_tick(0), &c_major);
    assert_eq!(timeline.scale_at_tick(2000), &g_major);
    assert_eq!(timeline.scale_at_tick(4000), &a_minor);
    assert_eq!(timeline.scale_at_tick(6000), &c_major);

    let merged = must_ok(timeline.merged_pitch_classes_in_window(1920, 5760));
    assert!(merged.contains(&6));
    assert!(merged.contains(&8));

    let overlap_err = timeline.add_region(ScaleRegion {
        start_tick: 3000,
        end_tick: 4200,
        scale: c_major,
        label: "重叠区间".to_string(),
    });
    assert!(matches!(
        overlap_err,
        Err(ScaleHighlightFoldError::OverlappingScaleRegions { .. })
    ));
}

#[test]
fn fingerprint_is_deterministic_and_errors_are_chinese() {
    let scale = must_ok(ScaleDefinition::new(
        must_ok(PitchClass::new(0)),
        ScaleTemplate::MinorPentatonic,
    ));
    let theme = ScaleHighlightTheme::studio_dark();
    let cfg = must_ok(PitchFoldConfig::unfolded_full_range(14.0));
    let layout_a = must_ok(build_folded_layout(&scale, &theme, &cfg, &[]));
    let layout_b = must_ok(build_folded_layout(&scale, &theme, &cfg, &[]));
    assert_eq!(layout_a.fingerprint, layout_b.fingerprint);
    assert!(
        layout_a
            .fingerprint
            .starts_with("piano-roll-scale-fold-v1:")
    );
    assert_eq!(
        layout_a.fingerprint.len(),
        "piano-roll-scale-fold-v1:".len() + 16
    );

    let errors = vec![
        ScaleHighlightFoldError::InvalidPitchClass { value: 12 },
        ScaleHighlightFoldError::InvalidMidiPitch { pitch: 128 },
        ScaleHighlightFoldError::InvalidPitchRange {
            min_pitch: 72,
            max_pitch: 60,
        },
        ScaleHighlightFoldError::EmptyScaleMask,
        ScaleHighlightFoldError::InvalidScaleMask { mask: 0x2000 },
        ScaleHighlightFoldError::InvalidChordMask {
            chord_mask: 0x0002,
            scale_mask: 0x0001,
        },
        ScaleHighlightFoldError::EmptyCustomPitchSet,
        ScaleHighlightFoldError::InvalidRowHeight { height_px: 0.0 },
        ScaleHighlightFoldError::InvalidViewportRange {
            top_px: -1.0,
            height_px: 100.0,
        },
        ScaleHighlightFoldError::InvalidRegionTicks {
            start_tick: 100,
            end_tick: 100,
        },
        ScaleHighlightFoldError::OverlappingScaleRegions {
            first_end_tick: 200,
            second_start_tick: 150,
        },
        ScaleHighlightFoldError::PitchBlockedByScaleLock { pitch: 61 },
        ScaleHighlightFoldError::EmptyPresetName,
        ScaleHighlightFoldError::PresetNotFound {
            name: "missing".to_string(),
        },
        ScaleHighlightFoldError::DuplicateDrumPadPitch { pitch: 36 },
        ScaleHighlightFoldError::EmptyDrumPadLabel { pitch: 36 },
        ScaleHighlightFoldError::InvalidVelocityRange {
            min_velocity: 100,
            max_velocity: 50,
        },
        ScaleHighlightFoldError::InvalidSelectedCount {
            selected_count: 3,
            note_count: 2,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

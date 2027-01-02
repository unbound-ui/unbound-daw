use super::{
    KeyFilterMode, PadCoord, PadRole, ScaleLayoutConfig, ScaleLayoutError, ScaleLayoutMode,
    ScalePattern, build_scale_layout_spec, cycle_layout_mode, format_midi_note,
    highlight_active_notes, map_midi_note_with_layout, pitch_class_name, shift_octave_config,
    toggle_filter_mode, transpose_config, validate_pad_grid_invariants,
};
use std::collections::BTreeSet;

#[test]
fn default_c_major_fourths_in_key_grid_invariants() {
    let config = ScaleLayoutConfig::default();
    let spec = build_scale_layout_spec(&config).take_ok_or_abort();
    assert_eq!(spec.summary.total_pads, 64);
    assert_eq!(spec.summary.out_of_scale_pad_count, 0);
    assert_eq!(spec.summary.out_of_range_pad_count, 0);
    assert!(spec.summary.root_pad_count > 0);
    assert!(validate_pad_grid_invariants(&spec).is_ok());
    assert_eq!(spec.cell_at(0, 0).map(|c| c.midi_note), Ok(Some(36)));
    assert_eq!(
        spec.cell_at(0, 0).map(|c| c.highlight.role),
        Ok(PadRole::Root)
    );
    assert_eq!(
        spec.cell_at(0, 0).map(|c| c.highlight.is_root_highlighted),
        Ok(true)
    );
    assert_eq!(spec.cell_at(0, 1).map(|c| c.midi_note), Ok(Some(38)));
    assert_eq!(spec.cell_at(1, 0).map(|c| c.midi_note), Ok(Some(41)));
    assert_eq!(spec.cell_at(0, 7).map(|c| c.midi_note), Ok(Some(48)));
}

#[test]
fn thirds_and_sequential_in_key_step_rules() {
    let thirds = ScaleLayoutConfig {
        layout_mode: ScaleLayoutMode::Thirds,
        ..ScaleLayoutConfig::default()
    };
    let spec_thirds = build_scale_layout_spec(&thirds).take_ok_or_abort();
    assert!(validate_pad_grid_invariants(&spec_thirds).is_ok());
    assert_eq!(spec_thirds.cell_at(0, 0).map(|c| c.midi_note), Ok(Some(36)));
    assert_eq!(spec_thirds.cell_at(1, 0).map(|c| c.midi_note), Ok(Some(40)));

    let sequential = ScaleLayoutConfig {
        layout_mode: ScaleLayoutMode::Sequential,
        ..ScaleLayoutConfig::default()
    };
    let spec_seq = build_scale_layout_spec(&sequential).take_ok_or_abort();
    assert!(validate_pad_grid_invariants(&spec_seq).is_ok());
    assert_eq!(spec_seq.cell_at(0, 0).map(|c| c.midi_note), Ok(Some(36)));
    assert_eq!(spec_seq.cell_at(1, 0).map(|c| c.midi_note), Ok(Some(50)));
}

#[test]
fn chromatic_mode_preserves_out_of_scale_and_highlights_root() {
    let config = ScaleLayoutConfig {
        root_pitch_class: 0,
        pattern: ScalePattern::Major,
        layout_mode: ScaleLayoutMode::Fourths,
        filter_mode: KeyFilterMode::Chromatic,
        ..ScaleLayoutConfig::default()
    };
    let spec = build_scale_layout_spec(&config).take_ok_or_abort();
    assert!(validate_pad_grid_invariants(&spec).is_ok());
    assert!(spec.summary.out_of_scale_pad_count > 0);
    assert_eq!(spec.cell_at(0, 0).map(|c| c.midi_note), Ok(Some(36)));
    assert_eq!(
        spec.cell_at(0, 0).map(|c| c.highlight.role),
        Ok(PadRole::Root)
    );
    assert_eq!(spec.cell_at(0, 1).map(|c| c.midi_note), Ok(Some(37)));
    assert_eq!(
        spec.cell_at(0, 1).map(|c| c.highlight.role),
        Ok(PadRole::OutOfScale)
    );
    assert_eq!(spec.cell_at(1, 0).map(|c| c.midi_note), Ok(Some(41)));
    assert_eq!(
        spec.cell_at(1, 0).map(|c| c.highlight.role),
        Ok(PadRole::InScale)
    );
}

#[test]
fn chromatic_thirds_and_sequential_steps() {
    let thirds = ScaleLayoutConfig {
        layout_mode: ScaleLayoutMode::Thirds,
        filter_mode: KeyFilterMode::Chromatic,
        ..ScaleLayoutConfig::default()
    };
    let spec_thirds = build_scale_layout_spec(&thirds).take_ok_or_abort();
    assert_eq!(spec_thirds.cell_at(0, 0).map(|c| c.midi_note), Ok(Some(36)));
    assert_eq!(spec_thirds.cell_at(1, 0).map(|c| c.midi_note), Ok(Some(39)));

    let sequential = ScaleLayoutConfig {
        layout_mode: ScaleLayoutMode::Sequential,
        filter_mode: KeyFilterMode::Chromatic,
        ..ScaleLayoutConfig::default()
    };
    let spec_seq = build_scale_layout_spec(&sequential).take_ok_or_abort();
    assert_eq!(spec_seq.cell_at(0, 0).map(|c| c.midi_note), Ok(Some(36)));
    assert_eq!(spec_seq.cell_at(1, 0).map(|c| c.midi_note), Ok(Some(44)));
}

#[test]
fn active_note_highlight_updates_palette_and_intensity() {
    let config = ScaleLayoutConfig::default();
    let mut active = BTreeSet::new();
    active.insert(36);
    active.insert(38);
    let spec = highlight_active_notes(&config, &active).take_ok_or_abort();
    let root_cell = spec.cell_at(0, 0).take_ok_or_abort();
    assert!(root_cell.is_active);
    assert_eq!(
        root_cell.highlight.palette_slot,
        config.active_root_palette_slot
    );
    assert_eq!(root_cell.highlight.intensity_percent, 100);
    let scale_cell = spec.cell_at(0, 1).take_ok_or_abort();
    assert!(scale_cell.is_active);
    assert_eq!(
        scale_cell.highlight.palette_slot,
        config.active_scale_palette_slot
    );
    assert!(spec.summary.active_pad_count >= 2);
}

#[test]
fn high_octave_marks_out_of_range_pads_cleanly() {
    let config = ScaleLayoutConfig {
        base_octave: 8,
        root_pitch_class: 0,
        filter_mode: KeyFilterMode::Chromatic,
        ..ScaleLayoutConfig::default()
    };
    let spec = build_scale_layout_spec(&config).take_ok_or_abort();
    assert!(validate_pad_grid_invariants(&spec).is_ok());
    assert!(spec.summary.out_of_range_pad_count > 0);
    let high_cell = spec.cell_at(7, 7).take_ok_or_abort();
    assert_eq!(high_cell.midi_note, None);
    assert_eq!(high_cell.highlight.role, PadRole::OutOfRange);
    assert_eq!(high_cell.highlight.intensity_percent, 0);
}

#[test]
fn transpose_octave_shift_and_mode_helpers() {
    let config = ScaleLayoutConfig::default();
    let transposed_down = transpose_config(&config, -2).take_ok_or_abort();
    assert_eq!(transposed_down.root_pitch_class, 10);
    let transposed_up = transpose_config(&transposed_down, 5).take_ok_or_abort();
    assert_eq!(transposed_up.root_pitch_class, 3);

    let shifted = shift_octave_config(&config, 2).take_ok_or_abort();
    assert_eq!(shifted.octave_shift, 2);
    assert!(matches!(
        shift_octave_config(&config, 5),
        Err(ScaleLayoutError::InvalidOctaveShift { .. })
    ));

    let toggled = toggle_filter_mode(&config).take_ok_or_abort();
    assert_eq!(toggled.filter_mode, KeyFilterMode::Chromatic);

    let c1 = cycle_layout_mode(&config);
    assert_eq!(c1.layout_mode, ScaleLayoutMode::Thirds);
    let c2 = cycle_layout_mode(&c1);
    assert_eq!(c2.layout_mode, ScaleLayoutMode::Sequential);
    let c3 = cycle_layout_mode(&c2);
    assert_eq!(c3.layout_mode, ScaleLayoutMode::Fourths);
}

#[test]
fn custom_scale_validation_and_chinese_errors() {
    let valid_custom = ScaleLayoutConfig {
        pattern: ScalePattern::Custom(vec![0, 2, 4, 7, 9]),
        ..ScaleLayoutConfig::default()
    };
    assert!(build_scale_layout_spec(&valid_custom).is_ok());

    let empty = ScaleLayoutConfig {
        pattern: ScalePattern::Custom(vec![]),
        ..ScaleLayoutConfig::default()
    };
    let err_empty = build_scale_layout_spec(&empty).err();
    assert!(err_empty.is_some());
    if let Some(err) = err_empty {
        assert!(err.to_string().contains("不能为空"));
    }

    let no_root = ScaleLayoutConfig {
        pattern: ScalePattern::Custom(vec![2, 4, 7]),
        ..ScaleLayoutConfig::default()
    };
    assert!(matches!(
        build_scale_layout_spec(&no_root),
        Err(ScaleLayoutError::InvalidCustomScale { .. })
    ));

    let dup = ScaleLayoutConfig {
        pattern: ScalePattern::Custom(vec![0, 2, 2, 7]),
        ..ScaleLayoutConfig::default()
    };
    assert!(matches!(
        build_scale_layout_spec(&dup),
        Err(ScaleLayoutError::InvalidCustomScale { .. })
    ));

    let invalid_root = ScaleLayoutConfig {
        root_pitch_class: 12,
        ..ScaleLayoutConfig::default()
    };
    assert!(matches!(
        build_scale_layout_spec(&invalid_root),
        Err(ScaleLayoutError::InvalidRootPitchClass { value: 12 })
    ));

    let invalid_intensity = ScaleLayoutConfig {
        root_intensity_percent: 101,
        ..ScaleLayoutConfig::default()
    };
    assert!(matches!(
        build_scale_layout_spec(&invalid_intensity),
        Err(ScaleLayoutError::InvalidIntensity { value: 101, .. })
    ));
}

#[test]
fn map_midi_note_and_naming_helpers() {
    let config = ScaleLayoutConfig {
        root_pitch_class: 9,
        pattern: ScalePattern::NaturalMinor,
        ..ScaleLayoutConfig::default()
    };
    let root_hl = map_midi_note_with_layout(&config, 69).take_ok_or_abort();
    assert_eq!(root_hl.role, PadRole::Root);
    assert!(root_hl.is_root_highlighted);

    let in_scale_hl = map_midi_note_with_layout(&config, 72).take_ok_or_abort();
    assert_eq!(in_scale_hl.role, PadRole::InScale);

    let out_hl = map_midi_note_with_layout(&config, 70).take_ok_or_abort();
    assert_eq!(out_hl.role, PadRole::OutOfScale);

    assert_eq!(pitch_class_name(0), Ok("C"));
    assert_eq!(pitch_class_name(9), Ok("A"));
    assert_eq!(format_midi_note(60), Ok(String::from("C3")));
    assert_eq!(format_midi_note(69), Ok(String::from("A3")));
    assert!(format_midi_note(128).is_err());

    let coord = PadCoord::new(0, 0).take_ok_or_abort();
    assert_eq!(coord.hardware_note(), 36);
    assert!(PadCoord::new(8, 0).is_err());
}

#[test]
fn all_builtin_patterns_and_summary_report() {
    let patterns = [
        ScalePattern::Major,
        ScalePattern::NaturalMinor,
        ScalePattern::Dorian,
        ScalePattern::Phrygian,
        ScalePattern::Lydian,
        ScalePattern::Mixolydian,
        ScalePattern::Locrian,
        ScalePattern::HarmonicMinor,
        ScalePattern::MelodicMinor,
        ScalePattern::MajorPentatonic,
        ScalePattern::MinorPentatonic,
        ScalePattern::Blues,
        ScalePattern::WholeTone,
    ];
    for pattern in patterns {
        let config = ScaleLayoutConfig {
            pattern,
            ..ScaleLayoutConfig::default()
        };
        let spec = build_scale_layout_spec(&config).take_ok_or_abort();
        assert!(validate_pad_grid_invariants(&spec).is_ok());
        assert!(!spec.root_pads().is_empty());
        assert!(spec.summary_report_zh().contains("打击垫总数=64"));
    }
}

trait TestResultExt<T> {
    fn take_ok_or_abort(self) -> T;
}

impl<T, E> TestResultExt<T> for Result<T, E> {
    fn take_ok_or_abort(self) -> T {
        match self {
            Ok(value) => value,
            Err(_) => std::process::abort(),
        }
    }
}

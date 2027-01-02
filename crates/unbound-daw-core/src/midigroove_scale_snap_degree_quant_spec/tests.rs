use super::*;
use std::collections::BTreeSet;

#[test]
fn c_major_degree_table_and_membership() {
    let scale = match ScaleSpec::new(0, ScaleMode::Major, None) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建 C 大调失败: {err}");
            return;
        }
    };
    assert_eq!(scale.degree_count(), 7);
    assert_eq!(scale.root_pc(), 0);
    assert_eq!(scale.mode(), ScaleMode::Major);
    assert_eq!(scale.mode().label_zh(), "自然大调");

    let table = scale.degree_pitch_classes();
    assert_eq!(table.len(), 7);
    assert_eq!(table.get(&0).copied(), Some(0));
    assert_eq!(table.get(&1).copied(), Some(2));
    assert_eq!(table.get(&2).copied(), Some(4));
    assert_eq!(table.get(&3).copied(), Some(5));
    assert_eq!(table.get(&4).copied(), Some(7));
    assert_eq!(table.get(&5).copied(), Some(9));
    assert_eq!(table.get(&6).copied(), Some(11));

    assert!(scale.is_midi_note_in_scale(60));
    assert!(!scale.is_midi_note_in_scale(61));
    assert_eq!(scale.degree_of_pitch_class(67), Some(4));
    assert_eq!(scale.degree_of_pitch_class(66), None);
}

#[test]
fn custom_scale_validation_errors_are_chinese() {
    let invalid_root = ScaleSpec::new(12, ScaleMode::Major, None);
    assert_eq!(
        invalid_root,
        Err(ScaleQuantError::InvalidRootPitchClass { actual: 12 })
    );
    if let Err(err) = invalid_root {
        assert!(err.to_string().contains("根音音级超出"));
    }

    let missing_custom = ScaleSpec::new(0, ScaleMode::Custom, None);
    assert_eq!(missing_custom, Err(ScaleQuantError::InvalidCustomMode));

    let empty_custom = ScaleSpec::new(0, ScaleMode::Custom, Some(0));
    assert_eq!(empty_custom, Err(ScaleQuantError::EmptyScaleMask));

    let overflow_bits = ScaleSpec::new(0, ScaleMode::Custom, Some(0x1001));
    assert_eq!(
        overflow_bits,
        Err(ScaleQuantError::MaskBitsOutOfRange { mask: 0x1001 })
    );
}

#[test]
fn from_pitch_classes_builds_rotated_scale() {
    let mut pcs = BTreeSet::new();
    pcs.insert(2);
    pcs.insert(5);
    pcs.insert(7);
    pcs.insert(9);
    pcs.insert(0);

    let scale = match ScaleSpec::from_pitch_classes(2, &pcs) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "从音级集合创建失败: {err}");
            return;
        }
    };
    assert_eq!(scale.degree_count(), 5);
    assert!(scale.is_pitch_class_in_scale(2));
    assert!(scale.is_pitch_class_in_scale(5));
    assert!(!scale.is_pitch_class_in_scale(3));
    assert_eq!(scale.degree_of_pitch_class(2), Some(0));
    assert_eq!(scale.degree_of_pitch_class(0), Some(4));
}

#[test]
fn snap_direction_and_tie_break_behavior() {
    let scale = match ScaleSpec::new(0, ScaleMode::Major, None) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建音阶失败: {err}");
            return;
        }
    };

    let mut cfg = ScaleSnapConfig::with_defaults(scale);
    cfg.direction = SnapDirection::NearestDown;
    cfg.tie_break = TieBreakPolicy::PreferLower;
    let res_down = match snap_note(61, cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "吸附失败: {err}");
            return;
        }
    };
    assert_eq!(res_down.output_note, 60);
    assert_eq!(res_down.delta_semitones, -1);
    assert!(!res_down.was_in_scale);
    assert_eq!(res_down.degree_index, 0);

    cfg.direction = SnapDirection::NearestUp;
    cfg.tie_break = TieBreakPolicy::PreferUpper;
    let res_up = match snap_note(61, cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "吸附失败: {err}");
            return;
        }
    };
    assert_eq!(res_up.output_note, 62);
    assert_eq!(res_up.delta_semitones, 1);
    assert_eq!(res_up.degree_index, 1);

    cfg.direction = SnapDirection::Floor;
    let res_floor = match snap_note(66, cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "吸附失败: {err}");
            return;
        }
    };
    assert_eq!(res_floor.output_note, 65);

    cfg.direction = SnapDirection::Ceil;
    let res_ceil = match snap_note(66, cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "吸附失败: {err}");
            return;
        }
    };
    assert_eq!(res_ceil.output_note, 67);
}

#[test]
fn midi_bounds_and_octave_folding_policies() {
    let scale = match ScaleSpec::new(0, ScaleMode::Major, None) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建音阶失败: {err}");
            return;
        }
    };

    let mut clamp_cfg = ScaleSnapConfig::with_defaults(scale);
    clamp_cfg.octave_fold = OctaveFoldPolicy::ClampMidiRange;
    let low = match snap_note(-10, clamp_cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "低边界钳制失败: {err}");
            return;
        }
    };
    assert_eq!(low.output_note, 0);
    assert!(low.folded);

    let high = match snap_note(140, clamp_cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "高边界钳制失败: {err}");
            return;
        }
    };
    assert_eq!(high.output_note, 127);
    assert!(high.folded);
    assert!(scale.is_midi_note_in_scale(high.output_note));

    let mut reject_cfg = ScaleSnapConfig::with_defaults(scale);
    reject_cfg.octave_fold = OctaveFoldPolicy::RejectOutOfRange;
    assert_eq!(
        snap_note(128, reject_cfg),
        Err(ScaleQuantError::MidiOutOfRange { raw_note: 128 })
    );

    let mut window_cfg = ScaleSnapConfig::with_defaults(scale);
    window_cfg.octave_fold = OctaveFoldPolicy::FoldIntoWindow { low: 48, high: 72 };
    let wrapped = match snap_note(85, window_cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "窗口折叠失败: {err}");
            return;
        }
    };
    assert!(wrapped.folded);
    assert!(wrapped.output_note >= 48 && wrapped.output_note <= 72);
    assert!(scale.is_midi_note_in_scale(wrapped.output_note));

    assert_eq!(
        fold_midi_note(60, OctaveFoldPolicy::FoldIntoWindow { low: 72, high: 48 }),
        Err(ScaleQuantError::InvalidFoldWindow { low: 72, high: 48 })
    );
}

#[test]
fn displacement_limit_and_batch_report() {
    let scale = match ScaleSpec::new(0, ScaleMode::PentatonicMajor, None) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建五声音阶失败: {err}");
            return;
        }
    };
    let mut cfg = ScaleSnapConfig::with_defaults(scale);
    cfg.max_displacement_semitones = 0;
    assert_eq!(
        snap_note(61, cfg),
        Err(ScaleQuantError::DisplacementExceeded { delta: 1, limit: 0 })
    );

    cfg.max_displacement_semitones = 4;
    let report = match snap_notes_batch(&[60, 61, 63, 64, 67, 130], cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "批处理吸附失败: {err}");
            return;
        }
    };
    assert_eq!(report.results.len(), 6);
    assert_eq!(report.folded_count, 1);
    assert!(report.moved_count >= 2);
    assert!(report.max_abs_delta <= 4);
    assert!(report.present_pitch_classes.contains(&0));
    assert!(report.present_pitch_classes.contains(&4));
    assert!(report.present_pitch_classes.contains(&7));
    assert!(!report.degree_histogram.is_empty());
}

#[test]
fn quantize_degree_across_octaves_and_negative_degrees() {
    let scale = match ScaleSpec::new(2, ScaleMode::NaturalMinor, None) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建 D 小调失败: {err}");
            return;
        }
    };
    let root = match quantize_degree_to_midi(scale, 0, 4, OctaveFoldPolicy::RejectOutOfRange) {
        Ok(n) => n,
        Err(err) => {
            assert!(false, "根音换算失败: {err}");
            return;
        }
    };
    assert_eq!(root, 62);

    let octave_up = match quantize_degree_to_midi(scale, 7, 4, OctaveFoldPolicy::RejectOutOfRange) {
        Ok(n) => n,
        Err(err) => {
            assert!(false, "上八度换算失败: {err}");
            return;
        }
    };
    assert_eq!(octave_up, 74);

    let below_root = match quantize_degree_to_midi(scale, -1, 4, OctaveFoldPolicy::RejectOutOfRange)
    {
        Ok(n) => n,
        Err(err) => {
            assert!(false, "负音级换算失败: {err}");
            return;
        }
    };
    assert_eq!(below_root, 60);

    let clamped = match quantize_degree_to_midi(scale, 100, 4, OctaveFoldPolicy::ClampMidiRange) {
        Ok(n) => n,
        Err(err) => {
            assert!(false, "超界钳制失败: {err}");
            return;
        }
    };
    assert!(clamped <= 127);
    assert!(scale.is_midi_note_in_scale(clamped));
}

use super::*;

#[test]
fn c_major_preset_and_pitch_classes() {
    let scale = match ScaleSpec::from_preset(0, ScalePreset::Major) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(scale.root_pc(), 0);
    assert_eq!(scale.note_count(), 7);
    assert_eq!(scale.pitch_classes(), vec![0, 2, 4, 5, 7, 9, 11]);
    assert_eq!(ScalePreset::Major.label_zh(), "自然大调");
    assert_eq!(scale.contains_note(60), Ok(true));
    assert_eq!(scale.contains_note(61), Ok(false));
    assert_eq!(scale.degree_of_note(64), Ok(Some(2)));
    assert_eq!(scale.degree_of_note(61), Ok(None));
}

#[test]
fn transposed_minor_scale_membership() {
    let scale = match ScaleSpec::from_preset(9, ScalePreset::NaturalMinor) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(scale.pitch_classes(), vec![0, 2, 4, 5, 7, 9, 11]);
    assert_eq!(scale.degree_of_note(69), Ok(Some(0)));
    assert_eq!(scale.degree_of_note(71), Ok(Some(1)));
    assert_eq!(scale.degree_of_note(72), Ok(Some(2)));
}

#[test]
fn snap_tie_break_policies() {
    let scale = match ScaleSpec::from_preset(0, ScalePreset::Major) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(
        nearest_in_scale_note(&scale, 61, SnapDirection::NearestDownTie),
        Ok(60)
    );
    assert_eq!(
        nearest_in_scale_note(&scale, 61, SnapDirection::NearestUpTie),
        Ok(62)
    );
    assert_eq!(nearest_in_scale_note(&scale, 61, SnapDirection::Up), Ok(62));
    assert_eq!(
        nearest_in_scale_note(&scale, 61, SnapDirection::Down),
        Ok(60)
    );
    assert_eq!(
        nearest_in_scale_note(&scale, 61, SnapDirection::ClosestToRoot),
        Ok(60)
    );
}

#[test]
fn snap_strength_partial_pull() {
    let scale = match ScaleSpec::from_preset(0, ScalePreset::PentatonicMajor) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let opts = match SnapOptions::new(
        SnapDirection::Up,
        500,
        0,
        127,
        OutOfRangePolicy::ClampToRange,
        true,
    ) {
        Ok(o) => o,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let res = match snap_note(&scale, 61, &opts) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(res.original, 61);
    assert_eq!(res.mapped, 62);
    assert_eq!(res.semitone_delta, 1);

    let res_f_sharp = match snap_note(&scale, 66, &opts) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(res_f_sharp.mapped, 67);
}

#[test]
fn out_of_range_policies_behave_properly() {
    let scale = match ScaleSpec::from_preset(0, ScalePreset::Major) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let clamp_opts = match SnapOptions::new(
        SnapDirection::NearestDownTie,
        1000,
        60,
        72,
        OutOfRangePolicy::ClampToRange,
        true,
    ) {
        Ok(o) => o,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let clamped = match snap_note(&scale, 55, &clamp_opts) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(clamped.mapped, 60);
    assert!(clamped.was_clamped);

    let fold_opts = match SnapOptions::new(
        SnapDirection::NearestDownTie,
        1000,
        60,
        72,
        OutOfRangePolicy::FoldOctave,
        true,
    ) {
        Ok(o) => o,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let folded = match snap_note(&scale, 55, &fold_opts) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(folded.mapped, 67);
    assert!(folded.was_clamped);

    let keep_opts = match SnapOptions::new(
        SnapDirection::NearestDownTie,
        1000,
        60,
        72,
        OutOfRangePolicy::KeepOriginal,
        true,
    ) {
        Ok(o) => o,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let kept = match snap_note(&scale, 55, &keep_opts) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(kept.mapped, 55);
    assert!(!kept.was_clamped);
}

#[test]
fn lut_matches_direct_snap_for_all_midi_notes() {
    let scale = match ScaleSpec::from_preset(2, ScalePreset::Dorian) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let opts = SnapOptions::default_nearest();
    let lut = match QuantizeLut::compile(&scale, &opts) {
        Ok(l) => l,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    for note in 0u8..=127u8 {
        let direct = match snap_note(&scale, note, &opts) {
            Ok(r) => r.mapped,
            Err(err) => return assert_eq!(err.to_string(), ""),
        };
        assert_eq!(lut.map_note(note), Ok(direct));
    }
    assert!(lut.map_note(128).is_err());
}

#[test]
fn batch_report_histogram_and_ratio() {
    let scale = match ScaleSpec::from_preset(0, ScalePreset::Major) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let notes = [60u8, 61, 64, 67];
    let report = match snap_notes(&scale, &notes, &SnapOptions::default_nearest()) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(report.summary.total_notes, 4);
    assert_eq!(report.summary.already_in_scale, 3);
    assert_eq!(report.summary.adjusted_notes, 1);
    assert_eq!(report.summary.total_abs_delta, 1);
    assert_eq!(report.summary.max_abs_delta, 1);
    assert_eq!(in_scale_ratio_permille(&scale, &notes), Ok(750));
    let hist = match compute_scale_histogram(&scale, &notes) {
        Ok(h) => h,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(hist.get(&0), Some(&1));
    assert_eq!(hist.get(&2), Some(&1));
    assert_eq!(hist.get(&4), Some(&1));
    assert_eq!(hist.len(), 3);
}

#[test]
fn diatonic_degree_shift_and_error_messages() {
    let scale = match ScaleSpec::from_preset(0, ScalePreset::Major) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(scale_degree_shift(&scale, 60, 2), Ok(64));
    assert_eq!(scale_degree_shift(&scale, 60, 7), Ok(72));
    assert_eq!(scale_degree_shift(&scale, 60, -1), Ok(59));

    let err_root = ScaleSpec::from_preset(12, ScalePreset::Major);
    assert_eq!(
        err_root.err().map(|e| e.to_string()),
        Some("根音音级超出有效范围（0..=11）：12".to_string())
    );
    let err_empty = ScaleSpec::new(0, 0);
    assert_eq!(
        err_empty.err().map(|e| e.to_string()),
        Some("音阶掩码不能为空，至少需包含一个调内音级".to_string())
    );
    let err_note = nearest_in_scale_note(&scale, 128, SnapDirection::Up);
    assert_eq!(
        err_note.err().map(|e| e.to_string()),
        Some("MIDI 音符编号超出有效范围（0..=127）：128".to_string())
    );
    let err_range = collect_in_scale_notes(&scale, 70, 60);
    assert_eq!(
        err_range.err().map(|e| e.to_string()),
        Some("音域边界无效：下界 70 大于上界 60".to_string())
    );
    let err_empty_range = snap_note(
        &scale,
        1,
        &match SnapOptions::new(
            SnapDirection::NearestDownTie,
            1000,
            1,
            1,
            OutOfRangePolicy::ClampToRange,
            true,
        ) {
            Ok(o) => o,
            Err(err) => return assert_eq!(err.to_string(), ""),
        },
    );
    assert_eq!(
        err_empty_range.err().map(|e| e.to_string()),
        Some("指定音域 [1, 1] 内不存在调内音符".to_string())
    );
}

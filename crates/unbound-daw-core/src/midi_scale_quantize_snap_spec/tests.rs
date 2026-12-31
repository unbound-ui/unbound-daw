use super::*;

fn c_scale(kind: ScaleKind) -> Result<ScaleSpec, ScaleSnapError> {
    ScaleSpec::new(0, kind)
}

#[test]
fn builtin_scale_masks_match_intervals() -> Result<(), ScaleSnapError> {
    for &kind in ScaleKind::all_builtin() {
        kind.validate()?;
        let intervals = match kind.intervals() {
            Some(v) => v,
            None => return Err(ScaleSnapError::EmptyScaleMask),
        };
        let mut target_mask = 0_u16;
        for &interval in intervals {
            target_mask |= 1_u16 << interval;
        }
        assert_eq!(kind.interval_mask(), target_mask);
        assert_eq!(kind.degree_count() as usize, intervals.len());
    }
    Ok(())
}

#[test]
fn church_modes_rotation_consistency() -> Result<(), ScaleSnapError> {
    let c_major = ScaleSpec::new(0, ScaleKind::Major)?;
    let d_dorian = ScaleSpec::new(2, ScaleKind::Dorian)?;
    let e_phrygian = ScaleSpec::new(4, ScaleKind::Phrygian)?;
    let f_lydian = ScaleSpec::new(5, ScaleKind::Lydian)?;
    let g_mixolydian = ScaleSpec::new(7, ScaleKind::Mixolydian)?;
    let a_minor = ScaleSpec::new(9, ScaleKind::NaturalMinor)?;
    let b_locrian = ScaleSpec::new(11, ScaleKind::Locrian)?;

    let target = c_major.absolute_mask();
    assert_eq!(d_dorian.absolute_mask(), target);
    assert_eq!(e_phrygian.absolute_mask(), target);
    assert_eq!(f_lydian.absolute_mask(), target);
    assert_eq!(g_mixolydian.absolute_mask(), target);
    assert_eq!(a_minor.absolute_mask(), target);
    assert_eq!(b_locrian.absolute_mask(), target);
    Ok(())
}

#[test]
fn snap_direction_nearest_up_down_in_c_major() -> Result<(), ScaleSnapError> {
    let scale = c_scale(ScaleKind::Major)?;

    assert_eq!(
        fold_note_to_scale(61, &scale, SnapDirection::NearestPreferDown)?,
        60
    );
    assert_eq!(
        fold_note_to_scale(61, &scale, SnapDirection::NearestPreferUp)?,
        62
    );
    assert_eq!(fold_note_to_scale(61, &scale, SnapDirection::Down)?, 60);
    assert_eq!(fold_note_to_scale(61, &scale, SnapDirection::Up)?, 62);
    assert_eq!(fold_note_to_scale(64, &scale, SnapDirection::Up)?, 64);
    assert_eq!(fold_note_to_scale(64, &scale, SnapDirection::Down)?, 64);
    Ok(())
}

#[test]
fn harmonic_and_melodic_minor_intervals() -> Result<(), ScaleSnapError> {
    let a_harmonic = ScaleSpec::new(9, ScaleKind::HarmonicMinor)?;
    assert!(a_harmonic.contains_note(68)?);
    assert!(!a_harmonic.contains_note(67)?);
    assert_eq!(fold_note_to_scale(67, &a_harmonic, SnapDirection::Up)?, 68);

    let a_melodic = ScaleSpec::new(9, ScaleKind::MelodicMinor)?;
    assert!(a_melodic.contains_note(66)?);
    assert!(a_melodic.contains_note(68)?);
    assert!(!a_melodic.contains_note(65)?);
    Ok(())
}

#[test]
fn pentatonic_and_blues_scales_snap_rules() -> Result<(), ScaleSnapError> {
    let c_pent_maj = c_scale(ScaleKind::MajorPentatonic)?;
    assert_eq!(c_pent_maj.degree_of_note(60)?, Some(0));
    assert_eq!(c_pent_maj.degree_of_note(64)?, Some(2));
    assert_eq!(c_pent_maj.degree_of_note(65)?, None);
    assert_eq!(
        fold_note_to_scale(65, &c_pent_maj, SnapDirection::NearestPreferDown)?,
        64
    );

    let a_blues_min = ScaleSpec::new(9, ScaleKind::BluesMinor)?;
    assert!(a_blues_min.contains_note(63)?);
    assert!(a_blues_min.contains_note(64)?);
    assert!(!a_blues_min.contains_note(61)?);
    assert_eq!(fold_note_to_scale(61, &a_blues_min, SnapDirection::Up)?, 62);

    let c_blues_maj = c_scale(ScaleKind::BluesMajor)?;
    assert!(c_blues_maj.contains_note(63)?);
    assert!(c_blues_maj.contains_note(64)?);
    assert!(!c_blues_maj.contains_note(65)?);
    Ok(())
}

#[test]
fn partial_strength_and_range_policies() -> Result<(), ScaleSnapError> {
    let scale = c_scale(ScaleKind::MinorPentatonic)?;
    let mut cfg = ScaleQuantizeConfig::default_for(scale)?;
    cfg.direction = SnapDirection::Up;
    cfg.strength_pct = 50;

    let res = snap_note(61, &cfg)?;
    assert_eq!(res.source_note, 61);
    assert_eq!(res.target_scale_note, 63);
    assert_eq!(res.quantized_note, 62);
    assert_eq!(res.delta_semitones, 1);
    assert!(!res.in_scale_before);
    assert!(!res.clamped);
    assert!(res.changed);

    cfg.strength_pct = 0;
    let bypassed = snap_note(61, &cfg)?;
    assert_eq!(bypassed.quantized_note, 61);
    assert!(!bypassed.changed);

    cfg.min_note = 60;
    cfg.max_note = 72;
    cfg.strength_pct = 100;
    cfg.out_of_range = OutOfRangePolicy::ClampToBounds;
    let clamped = snap_note(50, &cfg)?;
    assert_eq!(clamped.base_note, 60);
    assert_eq!(clamped.quantized_note, 60);
    assert!(clamped.clamped);

    cfg.out_of_range = OutOfRangePolicy::Reject;
    let rejected = snap_note(50, &cfg);
    assert!(matches!(
        rejected,
        Err(ScaleSnapError::NoteOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn transpose_scale_degrees_and_note_names() -> Result<(), ScaleSnapError> {
    let scale = c_scale(ScaleKind::Major)?;
    assert_eq!(transpose_scale_degrees(60, 2, &scale, 48, 84)?, 64);
    assert_eq!(transpose_scale_degrees(64, -1, &scale, 48, 84)?, 62);
    assert_eq!(transpose_scale_degrees(61, 1, &scale, 48, 84)?, 62);
    assert_eq!(transpose_scale_degrees(60, 50, &scale, 60, 72)?, 72);
    assert_eq!(pitch_class_name(0)?, "C");
    assert_eq!(pitch_class_name(11)?, "B");
    assert_eq!(format_midi_note_name(60)?, "C4");
    assert_eq!(format_midi_note_name(69)?, "A4");
    Ok(())
}

#[test]
fn batch_snap_and_error_messages_are_chinese() -> Result<(), ScaleSnapError> {
    let scale = c_scale(ScaleKind::Major)?;
    let cfg = ScaleQuantizeConfig::default_for(scale)?;
    let batch = snap_notes(&[60, 61, 63, 64], &cfg)?;
    let quantized: Vec<u8> = batch.iter().map(|r| r.quantized_note).collect();
    assert_eq!(quantized, vec![60, 60, 62, 64]);

    let err_empty = ScaleSpec::custom(0, 0);
    assert!(matches!(err_empty, Err(ScaleSnapError::EmptyScaleMask)));
    if let Err(e) = err_empty {
        let msg = e.to_string();
        assert!(msg.contains("音阶掩码不能为空"));
    }

    let err_mask = ScaleSpec::custom(0, 0x1001);
    assert!(matches!(
        err_mask,
        Err(ScaleSnapError::InvalidScaleMask { .. })
    ));

    let err_root = ScaleSpec::new(12, ScaleKind::Major);
    assert!(matches!(
        err_root,
        Err(ScaleSnapError::InvalidRootPitchClass { root_pc: 12 })
    ));

    let err_note = snap_note(128, &cfg);
    assert!(matches!(
        err_note,
        Err(ScaleSnapError::InvalidMidiNote { note: 128 })
    ));

    let mut narrow_cfg = cfg;
    narrow_cfg.min_note = 61;
    narrow_cfg.max_note = 61;
    narrow_cfg.direction = SnapDirection::Up;
    let err_none = snap_note(61, &narrow_cfg);
    assert!(matches!(
        err_none,
        Err(ScaleSnapError::NoCandidateInRange { .. })
    ));
    Ok(())
}

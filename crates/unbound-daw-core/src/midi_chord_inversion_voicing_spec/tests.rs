use super::*;

#[test]
fn triad_seventh_ninth_and_sus_inversions_match_theory() -> Result<(), ChordVoicingSpecError> {
    let c_maj = ChordSpec::new(0, ChordQuality::MajorTriad)?;
    assert_eq!(c_maj.max_inversion(), 2);
    assert_eq!(invert_chord_pitches(c_maj, 4, 0)?, vec![60, 64, 67]);
    assert_eq!(invert_chord_pitches(c_maj, 4, 1)?, vec![64, 67, 72]);
    assert_eq!(invert_chord_pitches(c_maj, 4, 2)?, vec![67, 72, 76]);

    let c_sus4 = ChordSpec::new(0, ChordQuality::Sus4)?;
    assert_eq!(invert_chord_pitches(c_sus4, 4, 1)?, vec![65, 67, 72]);
    let c_sus2 = ChordSpec::new(0, ChordQuality::Sus2)?;
    assert_eq!(invert_chord_pitches(c_sus2, 4, 2)?, vec![67, 72, 74]);

    let c_maj7 = ChordSpec::new(0, ChordQuality::Major7)?;
    assert_eq!(invert_chord_pitches(c_maj7, 4, 0)?, vec![60, 64, 67, 71]);
    assert_eq!(invert_chord_pitches(c_maj7, 4, 3)?, vec![71, 72, 76, 79]);

    let c_dom9 = ChordSpec::new(0, ChordQuality::Dominant9)?;
    assert_eq!(c_dom9.max_inversion(), 4);
    assert_eq!(
        invert_chord_pitches(c_dom9, 3, 0)?,
        vec![48, 52, 55, 58, 62]
    );
    assert_eq!(
        invert_chord_pitches(c_dom9, 3, 4)?,
        vec![60, 62, 64, 67, 70]
    );
    Ok(())
}

#[test]
fn drop2_drop3_open_close_layouts_and_labels() -> Result<(), ChordVoicingSpecError> {
    let base = vec![60, 64, 67, 71];
    assert_eq!(
        apply_voicing_layout(&base, VoicingLayout::Close)?,
        vec![60, 64, 67, 71]
    );
    assert_eq!(
        apply_voicing_layout(&base, VoicingLayout::Open)?,
        vec![48, 55, 64, 71]
    );
    assert_eq!(
        apply_voicing_layout(&base, VoicingLayout::Drop2)?,
        vec![55, 60, 64, 71]
    );
    assert_eq!(
        apply_voicing_layout(&base, VoicingLayout::Drop3)?,
        vec![52, 60, 67, 71]
    );

    let triad = vec![60, 64, 67];
    assert_eq!(
        apply_voicing_layout(&triad, VoicingLayout::Open)?,
        vec![52, 60, 67]
    );
    assert!(apply_voicing_layout(&triad, VoicingLayout::Drop2).is_err());
    assert!(apply_voicing_layout(&triad, VoicingLayout::Drop3).is_err());

    assert_eq!(VoicingLayout::Close.label_zh(), "密集排列");
    assert_eq!(VoicingLayout::Open.label_zh(), "开放排列");
    assert_eq!(VoicingLayout::Drop2.label_zh(), "降二声部排列");
    assert_eq!(VoicingLayout::Drop3.label_zh(), "降三声部排列");
    Ok(())
}

#[test]
fn range_clamping_folds_octaves_and_sorts() -> Result<(), ChordVoicingSpecError> {
    let range = PitchRange::new(48, 72)?;
    let c_maj7 = ChordSpec::new(0, ChordQuality::Major7)?;
    let voiced = build_voiced_chord(c_maj7, 6, 0, VoicingLayout::Drop2, range)?;
    assert!(voiced.pitches.iter().all(|&p| (48..=72).contains(&p)));
    assert_eq!(voiced.pitches.len(), 4);
    assert!(voiced.pitches.windows(2).all(|w| w[0] <= w[1]));

    let narrow = PitchRange::new(60, 65)?;
    assert_eq!(narrow.clamp_pitch(50), 60);
    assert_eq!(narrow.clamp_pitch(70), 65);
    Ok(())
}

#[test]
fn detects_parallel_fifths_and_octaves_only_on_same_direction() -> Result<(), ChordVoicingSpecError>
{
    let fifth_prev = [60, 67];
    let fifth_next = [62, 69];
    let v_fifth = detect_parallel_fifths_octaves(&fifth_prev, &fifth_next)?;
    assert_eq!(v_fifth.len(), 1);
    assert_eq!(v_fifth[0].kind, ParallelKind::ParallelFifth);
    assert_eq!(v_fifth[0].kind.label_zh(), "平行五度");

    let oct_prev = [48, 60];
    let oct_next = [50, 62];
    let v_oct = detect_parallel_fifths_octaves(&oct_prev, &oct_next)?;
    assert_eq!(v_oct.len(), 1);
    assert_eq!(v_oct[0].kind, ParallelKind::ParallelOctave);
    assert_eq!(v_oct[0].kind.label_zh(), "平行八度");

    let contrary_prev = [60, 67];
    let contrary_next = [55, 74];
    assert!(detect_parallel_fifths_octaves(&contrary_prev, &contrary_next)?.is_empty());

    let oblique_prev = [60, 67];
    let oblique_next = [60, 67];
    assert!(detect_parallel_fifths_octaves(&oblique_prev, &oblique_next)?.is_empty());
    Ok(())
}

#[test]
fn evaluates_voice_leading_distance_and_progression_deterministically()
-> Result<(), ChordVoicingSpecError> {
    let weights = VoiceLeadingWeights::default();
    let prev = [60, 64, 67, 71];
    let next = [60, 64, 67, 72];
    let report = evaluate_voice_leading(&prev, &next, &weights)?;
    assert_eq!(report.total_distance, 1);
    assert_eq!(report.max_leap, 1);
    assert_eq!(report.common_tone_count, 3);
    assert!(report.parallel_violations.is_empty());
    assert_eq!(report.voice_deltas, vec![0, 0, 0, 1]);
    assert_eq!(report.weighted_cost, 10);

    let progression = [
        ChordSpec::new(2, ChordQuality::Minor7)?,
        ChordSpec::new(7, ChordQuality::Dominant7)?,
        ChordSpec::new(0, ChordQuality::Major7)?,
    ];
    let range = PitchRange::new(48, 79)?;
    let layouts = [
        VoicingLayout::Close,
        VoicingLayout::Drop2,
        VoicingLayout::Drop3,
    ];
    let plan_a = voice_progression(
        &progression,
        4,
        0,
        VoicingLayout::Close,
        &layouts,
        range,
        &weights,
    )?;
    let plan_b = voice_progression(
        &progression,
        4,
        0,
        VoicingLayout::Close,
        &layouts,
        range,
        &weights,
    )?;
    assert_eq!(plan_a.digest, plan_b.digest);
    assert_eq!(plan_a.transitions.len(), 2);
    assert_eq!(
        plan_a.total_movement_distance,
        plan_b.total_movement_distance
    );
    assert_eq!(
        plan_a.total_parallel_violations,
        plan_b.total_parallel_violations
    );
    Ok(())
}

#[test]
fn covers_all_chord_qualities_and_chinese_errors() -> Result<(), ChordVoicingSpecError> {
    let qualities = [
        ChordQuality::MajorTriad,
        ChordQuality::MinorTriad,
        ChordQuality::DiminishedTriad,
        ChordQuality::AugmentedTriad,
        ChordQuality::Sus2,
        ChordQuality::Sus4,
        ChordQuality::Major7,
        ChordQuality::Minor7,
        ChordQuality::Dominant7,
        ChordQuality::HalfDiminished7,
        ChordQuality::Diminished7,
        ChordQuality::MinorMajor7,
        ChordQuality::Sus4Seventh,
        ChordQuality::Add9,
        ChordQuality::Major9,
        ChordQuality::Minor9,
        ChordQuality::Dominant9,
    ];
    for q in qualities {
        assert!(!q.label_zh().is_empty());
        assert!(q.tone_count() >= 3);
    }

    let e1 = ChordSpec::new(12, ChordQuality::MajorTriad);
    assert!(e1.is_err());
    if let Err(err) = e1 {
        assert!(err.to_string().contains("根音音高类无效"));
    }

    let e2 = PitchRange::new(80, 60);
    if let Err(err) = e2 {
        assert!(err.message_zh().contains("音域范围无效"));
    }

    let e3 = detect_parallel_fifths_octaves(&[60, 128], &[62, 69]);
    if let Err(err) = e3 {
        assert!(err.message_zh().contains("MIDI 音高越界"));
    }

    let c_maj = ChordSpec::new(0, ChordQuality::MajorTriad)?;
    if let Err(err) = invert_chord_pitches(c_maj, 4, 3) {
        assert!(err.message_zh().contains("和弦转位序号无效"));
    }
    if let Err(err) = invert_chord_pitches(c_maj, 10, 0) {
        assert!(err.message_zh().contains("基准八度无效"));
    }

    let range = PitchRange::new(48, 72)?;
    let weights = VoiceLeadingWeights::default();
    if let Err(err) = voice_progression(
        &[],
        4,
        0,
        VoicingLayout::Close,
        &[VoicingLayout::Close],
        range,
        &weights,
    ) {
        assert!(err.message_zh().contains("不能为空"));
    }
    if let Err(err) = select_best_voicing_step(&[60, 64, 67], c_maj, 4, &[], range, &weights) {
        assert!(err.message_zh().contains("允许的声部排列列表不能为空"));
    }
    if let Err(err) = select_best_voicing_step(
        &[60, 64, 67, 71],
        c_maj,
        4,
        &[VoicingLayout::Close],
        range,
        &weights,
    ) {
        assert!(err.message_zh().contains("未找到满足声部数"));
    }
    if let Err(err) = detect_parallel_fifths_octaves(&[60, 64], &[60, 64, 67]) {
        assert!(err.message_zh().contains("声部数量不一致"));
    }
    let bad_weights = VoiceLeadingWeights {
        distance_weight: 0,
        ..VoiceLeadingWeights::default()
    };
    if let Err(err) = evaluate_voice_leading(&[60, 64], &[60, 65], &bad_weights) {
        assert!(err.message_zh().contains("权重配置无效"));
    }
    Ok(())
}

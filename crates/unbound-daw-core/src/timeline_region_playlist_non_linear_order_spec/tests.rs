use super::{
    ConditionRule, CrossfadeAlignment, CrossfadeCurve, CrossfadePolicy, EvaluationContext,
    JumpTrigger, PlaylistDocument, PlaylistEntry, PlaylistError, PlaylistId, PlaylistItemId,
    RegionColor, RegionDefinition, RegionId, RegionKind, RegionPlaylist, RepeatSpec, SamplePos,
    SampleRange, TimeBase, TimeSignature, TransitionMode, milli_db_to_linear_gain,
    quantize_sample_to_grid,
};

fn make_base_doc() -> Result<PlaylistDocument, PlaylistError> {
    let tb = TimeBase::standard_48k_120bpm();
    let mut doc = PlaylistDocument::new(tb)?;
    doc.add_region(
        RegionDefinition::try_new(
            RegionId(1),
            "前奏",
            RegionKind::Intro,
            SampleRange::try_new(0, 48_000)?,
        )?
        .with_color(RegionColor::from_rgb(80, 160, 240))
        .with_tag("intro"),
    )?;
    doc.add_region(
        RegionDefinition::try_new(
            RegionId(2),
            "主歌 A",
            RegionKind::Verse,
            SampleRange::try_new(48_000, 144_000)?,
        )?
        .with_tail_decay(4_800)?
        .with_tag("vocal"),
    )?;
    doc.add_region(
        RegionDefinition::try_new(
            RegionId(3),
            "副歌",
            RegionKind::Chorus,
            SampleRange::try_new(144_000, 240_000)?,
        )?
        .with_default_crossfade(2_400)
        .with_tag("hook")
        .with_tag("vocal"),
    )?;
    doc.add_region(
        RegionDefinition::try_new(
            RegionId(4),
            "桥段",
            RegionKind::Bridge,
            SampleRange::try_new(240_000, 288_000)?,
        )?
        .with_tag("bridge"),
    )?;
    doc.add_region(
        RegionDefinition::try_new(
            RegionId(5),
            "尾奏",
            RegionKind::Outro,
            SampleRange::try_new(288_000, 336_000)?,
        )?
        .with_tag("outro"),
    )?;
    Ok(doc)
}

#[test]
fn time_base_and_region_validation() -> Result<(), PlaylistError> {
    let tb = TimeBase::try_new(48_000, 120.0, TimeSignature::four_four())?;
    assert_eq!(tb.samples_per_beat()?, 24_000);
    assert_eq!(tb.samples_per_bar()?, 96_000);
    assert_eq!(tb.ms_to_samples(100.0)?, 4_800);
    assert!((tb.samples_to_ms(48_000)? - 1_000.0).abs() < 1e-6);

    assert!(TimeBase::try_new(1_000, 120.0, TimeSignature::four_four()).is_err());
    assert!(TimeBase::try_new(48_000, f64::NAN, TimeSignature::four_four()).is_err());
    assert!(
        TimeBase::try_new(
            48_000,
            120.0,
            TimeSignature {
                numerator: 4,
                denominator: 3
            }
        )
        .is_err()
    );
    assert!(SampleRange::try_new(100, 100).is_err());
    assert!(SampleRange::try_new(200, 100).is_err());

    let mut doc = make_base_doc()?;
    assert_eq!(RegionKind::Chorus.label_zh(), "副歌");
    let dup = RegionDefinition::try_new(
        RegionId(1),
        "重复区域",
        RegionKind::Custom,
        SampleRange::try_new(0, 1000)?,
    )?;
    let err = doc.add_region(dup);
    assert!(matches!(
        err,
        Err(PlaylistError::DuplicateRegionId(RegionId(1)))
    ));

    let empty_name = RegionDefinition::try_new(
        RegionId(99),
        "   ",
        RegionKind::Custom,
        SampleRange::try_new(0, 1000)?,
    );
    assert!(matches!(empty_name, Err(PlaylistError::EmptyName { .. })));

    let big_tail = RegionDefinition::try_new(
        RegionId(100),
        "超长尾音",
        RegionKind::Outro,
        SampleRange::try_new(0, 48_000)?,
    )?
    .with_tail_decay(48_000 * 120);
    assert!(matches!(
        big_tail,
        Err(PlaylistError::InvalidTailDecay { .. })
    ));
    Ok(())
}

#[test]
fn repeat_and_skip_mute_conditions() -> Result<(), PlaylistError> {
    let mut doc = make_base_doc()?;
    let mut pl = RegionPlaylist::try_new(PlaylistId(10), "主编排")?;
    pl.push_entry(
        PlaylistEntry::region(PlaylistItemId(1), "前奏", RegionId(1))
            .with_condition(ConditionRule::SkipIfFlagSet("radio_edit".to_string())),
    )?;
    pl.push_entry(
        PlaylistEntry::region(PlaylistItemId(2), "主歌", RegionId(2))
            .with_repeat(RepeatSpec::Count(3))
            .with_condition(ConditionRule::MuteOnFinalPass),
    )?;
    pl.push_entry(
        PlaylistEntry::region(PlaylistItemId(3), "副歌", RegionId(3))
            .with_repeat(RepeatSpec::LoopUntilCue {
                min_loops: 1,
                max_loops: 4,
            })
            .with_condition(ConditionRule::SkipOnPass(2)),
    )?;
    pl.push_entry(
        PlaylistEntry::region(PlaylistItemId(4), "桥段", RegionId(4)).with_condition(
            ConditionRule::PlayIfCounterAtLeast {
                key: "encore".to_string(),
                min_value: 2,
            },
        ),
    )?;
    pl.push_entry(PlaylistEntry::region(PlaylistItemId(5), "尾奏", RegionId(5)).with_tag("fade"))?;
    doc.add_playlist(pl)?;

    let ctx = EvaluationContext::default()
        .with_flag("radio_edit")
        .with_counter("encore", 2)
        .with_cue_loops(PlaylistItemId(3), 6)
        .with_mute_tag("fade");

    let plan = doc.flatten(PlaylistId(10), &ctx)?;
    assert!(plan.verify_checksum());
    assert_eq!(plan.segments.len(), 8);
    assert_eq!(plan.skipped_entry_count, 2);

    assert_eq!(plan.segments[0].region_id, RegionId(2));
    assert!(!plan.segments[0].muted);
    assert_eq!(plan.segments[2].region_id, RegionId(2));
    assert!(plan.segments[2].muted);

    let chorus_occs = plan.region_occurrences(RegionId(3));
    assert_eq!(chorus_occs.len(), 3);

    assert_eq!(plan.segments[6].region_id, RegionId(4));
    assert_eq!(plan.segments[7].region_id, RegionId(5));
    assert!(plan.segments[7].muted);

    let total_overlap: u64 = plan.seams.iter().map(|s| s.overlap_samples).sum();
    assert_eq!(total_overlap, 4_800);
    assert_eq!(
        plan.total_duration_samples + total_overlap,
        plan.audible_duration_samples + plan.muted_duration_samples
    );
    let summary = plan.format_summary_zh();
    assert!(summary.contains("线性计划"));
    Ok(())
}

#[test]
fn non_linear_jump_flattening_and_stop_marker() -> Result<(), PlaylistError> {
    let mut doc = make_base_doc()?;
    let mut pl = RegionPlaylist::try_new(PlaylistId(20), "跳转测试")?;
    pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(1),
        "前奏",
        RegionId(1),
    ))?;
    pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(2),
        "主歌",
        RegionId(2),
    ))?;
    pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(3),
        "副歌",
        RegionId(3),
    ))?;
    pl.push_entry(
        PlaylistEntry::jump(
            PlaylistItemId(4),
            "回跳主歌",
            PlaylistItemId(2),
            JumpTrigger::Unconditional,
            1,
        )
        .with_transition(TransitionMode::crossfade(4_800, CrossfadeCurve::EqualPower)),
    )?;
    pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(5),
        "桥段",
        RegionId(4),
    ))?;
    pl.push_entry(PlaylistEntry::stop_marker(PlaylistItemId(6), "提前停止"))?;
    pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(7),
        "尾奏",
        RegionId(5),
    ))?;
    doc.add_playlist(pl)?;

    let plan = doc.flatten(PlaylistId(20), &EvaluationContext::default())?;
    assert_eq!(plan.jump_count, 1);
    let ids: Vec<u64> = plan.segments.iter().map(|s| s.region_id.0).collect();
    assert_eq!(ids, vec![1, 2, 3, 2, 3, 4]);
    assert_eq!(plan.segments[3].jump_from_entry_id, Some(PlaylistItemId(4)));
    assert_eq!(plan.seams[2].overlap_samples, 4_800);

    let overlap_pos = SamplePos(plan.seams[2].fade_in_window.start.0 + 2_400);
    let hits = plan.map_linear_pos_to_sources(overlap_pos);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].region_id, RegionId(3));
    assert_eq!(hits[1].region_id, RegionId(2));
    assert!(hits[0].fade_weight_bps > 0 && hits[1].fade_weight_bps > 0);
    Ok(())
}

#[test]
fn jump_safety_limits_and_invalid_configs() -> Result<(), PlaylistError> {
    let mut doc = make_base_doc()?;
    doc.max_total_jumps = 3;
    let mut pl = RegionPlaylist::try_new(PlaylistId(21), "高频跳转")?;
    pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(1),
        "前奏",
        RegionId(1),
    ))?;
    pl.push_entry(PlaylistEntry::jump(
        PlaylistItemId(2),
        "回跳",
        PlaylistItemId(1),
        JumpTrigger::Unconditional,
        10,
    ))?;
    doc.add_playlist(pl)?;
    let err = doc.flatten(PlaylistId(21), &EvaluationContext::default());
    assert!(matches!(
        err,
        Err(PlaylistError::JumpLimitExceeded { limit: 3 })
    ));

    let self_jump = PlaylistEntry::jump(
        PlaylistItemId(9),
        "自跳转",
        PlaylistItemId(9),
        JumpTrigger::Unconditional,
        1,
    )
    .validate();
    assert!(matches!(
        self_jump,
        Err(PlaylistError::InvalidJumpConfiguration { .. })
    ));

    let bad_repeat = PlaylistEntry::region(PlaylistItemId(10), "零重复", RegionId(1))
        .with_repeat(RepeatSpec::Count(0))
        .validate();
    assert!(matches!(
        bad_repeat,
        Err(PlaylistError::InvalidRepeatCount { .. })
    ));
    Ok(())
}

#[test]
fn crossfade_window_validation_and_clamping() -> Result<(), PlaylistError> {
    let mut doc = make_base_doc()?;
    let mut pl = RegionPlaylist::try_new(PlaylistId(30), "接缝校验")?;
    pl.push_entry(
        PlaylistEntry::region(PlaylistItemId(1), "前奏", RegionId(1)).with_transition(
            TransitionMode::CrossfadeOverlap {
                fade_samples: 30_000,
                curve: CrossfadeCurve::SCurve,
                alignment: CrossfadeAlignment::Centered,
            },
        ),
    )?;
    pl.push_entry(
        PlaylistEntry::region(PlaylistItemId(2), "桥段", RegionId(4)).with_transition(
            TransitionMode::CrossfadeOverlap {
                fade_samples: 30_000,
                curve: CrossfadeCurve::Linear,
                alignment: CrossfadeAlignment::PreRoll,
            },
        ),
    )?;
    pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(3),
        "尾奏",
        RegionId(5),
    ))?;
    doc.add_playlist(pl)?;

    let strict_err = doc.flatten(PlaylistId(30), &EvaluationContext::default());
    assert!(matches!(
        strict_err,
        Err(PlaylistError::AdjacentSeamCollision { .. })
    ));

    doc.crossfade_policy = CrossfadePolicy::ClampToHalfSegment;
    let clamped_plan = doc.flatten(PlaylistId(30), &EvaluationContext::default())?;
    assert!(clamped_plan.seams[0].overlap_samples <= 24_000);
    assert!(clamped_plan.seams[1].overlap_samples <= 24_000);
    assert!(clamped_plan.seams[0].adjusted_from_requested);

    let mut zero_doc = make_base_doc()?;
    let mut zero_pl = RegionPlaylist::try_new(PlaylistId(31), "零淡化")?;
    zero_pl.push_entry(
        PlaylistEntry::region(PlaylistItemId(1), "前奏", RegionId(1))
            .with_transition(TransitionMode::crossfade(0, CrossfadeCurve::EqualPower)),
    )?;
    zero_pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(2),
        "尾奏",
        RegionId(5),
    ))?;
    zero_doc.add_playlist(zero_pl)?;
    assert!(matches!(
        zero_doc.flatten(PlaylistId(31), &EvaluationContext::default()),
        Err(PlaylistError::InvalidCrossfadeWindow { seam_index: 0, .. })
    ));
    Ok(())
}

#[test]
fn nested_sub_playlist_and_cycle_detection() -> Result<(), PlaylistError> {
    let mut doc = make_base_doc()?;
    let mut hook_pl = RegionPlaylist::try_new(PlaylistId(100), "副歌组")?;
    hook_pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(1),
        "副歌",
        RegionId(3),
    ))?;
    hook_pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(2),
        "桥段",
        RegionId(4),
    ))?;
    doc.add_playlist(hook_pl)?;

    let mut root_pl = RegionPlaylist::try_new(PlaylistId(101), "全曲主线")?;
    root_pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(1),
        "前奏",
        RegionId(1),
    ))?;
    root_pl.push_entry(
        PlaylistEntry::sub_playlist(PlaylistItemId(2), "嵌套副歌组", PlaylistId(100))
            .with_repeat(RepeatSpec::Count(2))
            .with_gain_db_milli(-3_000),
    )?;
    root_pl.push_entry(PlaylistEntry::region(
        PlaylistItemId(3),
        "尾奏",
        RegionId(5),
    ))?;
    doc.add_playlist(root_pl)?;

    let audit = doc.audit_graph()?;
    assert_eq!(audit.max_depth_observed, 2);
    assert_eq!(audit.total_sub_refs, 1);

    let plan = doc.flatten(PlaylistId(101), &EvaluationContext::default())?;
    assert_eq!(plan.segments.len(), 6);
    assert_eq!(
        plan.segments[1].source_playlist_stack,
        vec![PlaylistId(101), PlaylistId(100)]
    );
    assert_eq!(plan.segments[1].gain_db_milli, -3_000);

    let mut cyc_doc = make_base_doc()?;
    let mut a = RegionPlaylist::try_new(PlaylistId(1), "列表A")?;
    a.push_entry(PlaylistEntry::sub_playlist(
        PlaylistItemId(1),
        "调用B",
        PlaylistId(2),
    ))?;
    let mut b = RegionPlaylist::try_new(PlaylistId(2), "列表B")?;
    b.push_entry(PlaylistEntry::sub_playlist(
        PlaylistItemId(1),
        "调用C",
        PlaylistId(3),
    ))?;
    let mut c = RegionPlaylist::try_new(PlaylistId(3), "列表C")?;
    c.push_entry(PlaylistEntry::sub_playlist(
        PlaylistItemId(1),
        "回环A",
        PlaylistId(1),
    ))?;
    cyc_doc.add_playlist(a)?;
    cyc_doc.add_playlist(b)?;
    cyc_doc.add_playlist(c)?;

    let cyc_err = cyc_doc.audit_graph();
    match cyc_err {
        Err(PlaylistError::CircularPlaylistDependency {
            cycle_path,
            cycle_labels,
        }) => {
            assert_eq!(
                cycle_path,
                vec![PlaylistId(1), PlaylistId(2), PlaylistId(3), PlaylistId(1)]
            );
            assert_eq!(cycle_labels.len(), 4);
        }
        other => {
            return Err(PlaylistError::EmptyDocumentOperation(format!(
                "预期检测到循环依赖错误，实际返回：{:?}",
                other
            )));
        }
    }
    Ok(())
}

#[test]
fn curve_math_quantization_and_chinese_errors() -> Result<(), PlaylistError> {
    let ep = CrossfadeCurve::EqualPower.evaluate_gains(0.5);
    assert!((ep.power_sum - 1.0).abs() < 1e-9);

    let lin = CrossfadeCurve::Linear.evaluate_gains(0.25);
    assert!((lin.fade_out - 0.75).abs() < 1e-9);
    assert!((lin.fade_in - 0.25).abs() < 1e-9);

    let sc = CrossfadeCurve::SCurve.evaluate_gains(0.5);
    assert!((sc.fade_out - 0.5).abs() < 1e-9);
    assert!((sc.fade_in - 0.5).abs() < 1e-9);

    let exp = CrossfadeCurve::Exponential.evaluate_gains(0.5);
    assert!((exp.fade_in - 0.25).abs() < 1e-9);

    let log_c = CrossfadeCurve::Logarithmic.evaluate_gains(0.25);
    assert!((log_c.fade_in - 0.5).abs() < 1e-9);

    let dip = CrossfadeCurve::ConstantGainDip.evaluate_gains(0.5);
    assert!((dip.fade_in).abs() < 1e-9 && (dip.fade_out).abs() < 1e-9);

    assert_eq!(
        quantize_sample_to_grid(SamplePos(12_000), 24_000),
        SamplePos(24_000)
    );
    assert_eq!(
        quantize_sample_to_grid(SamplePos(11_000), 24_000),
        SamplePos(0)
    );
    assert!((milli_db_to_linear_gain(0) - 1.0).abs() < 1e-9);
    assert!(milli_db_to_linear_gain(-6_000) < 0.51 && milli_db_to_linear_gain(-6_000) > 0.49);

    let sample_err = PlaylistError::CircularPlaylistDependency {
        cycle_path: vec![PlaylistId(1), PlaylistId(1)],
        cycle_labels: vec!["主列表(1)".to_string(), "主列表(1)".to_string()],
    };
    let msg = format!("{}", sample_err);
    assert!(msg.contains("循环依赖"));
    Ok(())
}

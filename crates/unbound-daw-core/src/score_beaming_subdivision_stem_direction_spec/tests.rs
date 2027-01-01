use super::{
    BeamingConfig, BeamingNoteValue, BeamingSpecError, BeamletDirection, CrossBeatPolicy,
    RestBeamingPolicy, ScoreEventInput, StemArbitrationReason, StemDirection, TimeSignatureKind,
    TimeSignatureSpec, VoiceRole, compute_beaming_layout, max_beam_level, ppq,
};

#[test]
fn simple_time_signatures_group_eighths_by_beat_and_half_bar() -> Result<(), BeamingSpecError> {
    assert_eq!(ppq(), 960);
    assert_eq!(max_beam_level(), 4);

    let ts_4_4 = TimeSignatureSpec::simple(4, 4);
    assert_eq!(ts_4_4.kind(), TimeSignatureKind::Simple);
    let events: Vec<ScoreEventInput> = (0..8)
        .map(|i| {
            ScoreEventInput::note(
                (i + 1) as u32,
                i * 480,
                BeamingNoteValue::Eighth,
                -2,
                (i as f64) * 2.5,
            )
        })
        .collect();

    let report = compute_beaming_layout(&ts_4_4, &events, &BeamingConfig::default())?;
    assert_eq!(report.measure_ticks, 3840);
    assert_eq!(report.groups.len(), 4);
    assert_eq!(report.groups[0].event_ids, vec![1, 2]);
    assert_eq!(report.groups[1].event_ids, vec![3, 4]);
    assert_eq!(report.groups[2].event_ids, vec![5, 6]);
    assert_eq!(report.groups[3].event_ids, vec![7, 8]);

    let report_again = compute_beaming_layout(&ts_4_4, &events, &BeamingConfig::default())?;
    assert_eq!(
        report.layout_digest_fnv1a64,
        report_again.layout_digest_fnv1a64
    );

    let ts_half = TimeSignatureSpec::common_time_half_bar();
    let report_half = compute_beaming_layout(&ts_half, &events, &BeamingConfig::default())?;
    assert_eq!(report_half.groups.len(), 2);
    assert_eq!(report_half.groups[0].event_ids, vec![1, 2, 3, 4]);
    assert_eq!(report_half.groups[1].event_ids, vec![5, 6, 7, 8]);
    assert_ne!(
        report.layout_digest_fnv1a64,
        report_half.layout_digest_fnv1a64
    );
    Ok(())
}

#[test]
fn compound_time_signatures_group_in_threes() -> Result<(), BeamingSpecError> {
    let ts_6_8 = TimeSignatureSpec::compound(6, 8);
    assert_eq!(ts_6_8.kind(), TimeSignatureKind::Compound);
    let events: Vec<ScoreEventInput> = (0..6)
        .map(|i| {
            ScoreEventInput::note(
                (i + 1) as u32,
                i * 480,
                BeamingNoteValue::Eighth,
                1,
                (i as f64) * 2.0,
            )
        })
        .collect();

    let report = compute_beaming_layout(&ts_6_8, &events, &BeamingConfig::default())?;
    assert_eq!(report.measure_ticks, 2880);
    assert_eq!(report.groups.len(), 2);
    assert_eq!(report.groups[0].event_ids, vec![1, 2, 3]);
    assert_eq!(report.groups[1].event_ids, vec![4, 5, 6]);

    let ts_9_8 = TimeSignatureSpec::compound(9, 8);
    let windows_9_8 = ts_9_8.beat_group_windows()?;
    assert_eq!(windows_9_8.len(), 3);
    assert_eq!(windows_9_8[2].end_tick, 4320);

    let ts_12_8 = TimeSignatureSpec::compound(12, 8);
    let windows_12_8 = ts_12_8.beat_group_windows()?;
    assert_eq!(windows_12_8.len(), 4);
    assert_eq!(windows_12_8[3].end_tick, 5760);
    Ok(())
}

#[test]
fn asymmetric_time_signatures_support_custom_groupings() -> Result<(), BeamingSpecError> {
    let events_5_8: Vec<ScoreEventInput> = (0..5)
        .map(|i| {
            ScoreEventInput::note(
                (i + 1) as u32,
                i * 480,
                BeamingNoteValue::Eighth,
                -1,
                (i as f64) * 2.2,
            )
        })
        .collect();

    let ts_2_3 = TimeSignatureSpec::asymmetric(5, 8, vec![2, 3]);
    assert_eq!(ts_2_3.kind(), TimeSignatureKind::Asymmetric);
    let r_2_3 = compute_beaming_layout(&ts_2_3, &events_5_8, &BeamingConfig::default())?;
    assert_eq!(r_2_3.groups.len(), 2);
    assert_eq!(r_2_3.groups[0].event_ids, vec![1, 2]);
    assert_eq!(r_2_3.groups[1].event_ids, vec![3, 4, 5]);

    let ts_3_2 = TimeSignatureSpec::asymmetric(5, 8, vec![3, 2]);
    let r_3_2 = compute_beaming_layout(&ts_3_2, &events_5_8, &BeamingConfig::default())?;
    assert_eq!(r_3_2.groups.len(), 2);
    assert_eq!(r_3_2.groups[0].event_ids, vec![1, 2, 3]);
    assert_eq!(r_3_2.groups[1].event_ids, vec![4, 5]);

    let events_7_8: Vec<ScoreEventInput> = (0..7)
        .map(|i| {
            ScoreEventInput::note(
                (i + 1) as u32,
                i * 480,
                BeamingNoteValue::Eighth,
                2,
                (i as f64) * 2.0,
            )
        })
        .collect();
    let ts_7_8 = TimeSignatureSpec::asymmetric(7, 8, vec![2, 2, 3]);
    let r_7_8 = compute_beaming_layout(&ts_7_8, &events_7_8, &BeamingConfig::default())?;
    assert_eq!(r_7_8.groups.len(), 3);
    assert_eq!(r_7_8.groups[0].event_ids, vec![1, 2]);
    assert_eq!(r_7_8.groups[1].event_ids, vec![3, 4]);
    assert_eq!(r_7_8.groups[2].event_ids, vec![5, 6, 7]);
    Ok(())
}

#[test]
fn rest_policies_break_continue_and_stemlet() -> Result<(), BeamingSpecError> {
    let ts = TimeSignatureSpec::compound(6, 8);
    let events = vec![
        ScoreEventInput::note(1, 0, BeamingNoteValue::Eighth, -2, 0.0),
        ScoreEventInput::rest(2, 480, BeamingNoteValue::Eighth, 2.5),
        ScoreEventInput::note(3, 960, BeamingNoteValue::Eighth, -1, 5.0),
    ];

    let cfg_break = BeamingConfig {
        rest_policy: RestBeamingPolicy::Break,
        ..BeamingConfig::default()
    };
    let r_break = compute_beaming_layout(&ts, &events, &cfg_break)?;
    assert!(r_break.groups.is_empty());
    assert_eq!(r_break.unbeamed_event_ids, vec![1, 2, 3]);

    let cfg_continue = BeamingConfig {
        rest_policy: RestBeamingPolicy::Continue,
        ..BeamingConfig::default()
    };
    let r_continue = compute_beaming_layout(&ts, &events, &cfg_continue)?;
    assert_eq!(r_continue.groups.len(), 1);
    assert_eq!(r_continue.groups[0].event_ids, vec![1, 2, 3]);
    assert_eq!(r_continue.groups[0].stems.len(), 2);

    let cfg_stemlet = BeamingConfig {
        rest_policy: RestBeamingPolicy::Stemlet,
        ..BeamingConfig::default()
    };
    let r_stemlet = compute_beaming_layout(&ts, &events, &cfg_stemlet)?;
    assert_eq!(r_stemlet.groups.len(), 1);
    assert_eq!(r_stemlet.groups[0].stems.len(), 3);
    assert!(r_stemlet.groups[0].stems[1].is_stemlet);
    assert_eq!(r_stemlet.groups[0].stems[1].event_id, 2);
    Ok(())
}

#[test]
fn stem_direction_tie_breaks_down_and_dual_voice_rules() -> Result<(), BeamingSpecError> {
    let ts = TimeSignatureSpec::simple(2, 4);
    let symmetric_events = vec![
        ScoreEventInput::note(1, 0, BeamingNoteValue::Eighth, 3, 0.0),
        ScoreEventInput::note(2, 480, BeamingNoteValue::Eighth, -3, 3.0),
    ];
    let r_tie = compute_beaming_layout(&ts, &symmetric_events, &BeamingConfig::default())?;
    assert_eq!(r_tie.groups[0].primary_stem_direction, StemDirection::Down);
    assert_eq!(
        r_tie.groups[0].arbitration_reason,
        StemArbitrationReason::TieBreakDefaultDown
    );

    let mean_events = vec![
        ScoreEventInput::note(3, 0, BeamingNoteValue::Sixteenth, 3, 0.0),
        ScoreEventInput::note(4, 240, BeamingNoteValue::Sixteenth, -3, 2.0),
        ScoreEventInput::note(5, 480, BeamingNoteValue::Eighth, -2, 4.0),
    ];
    let r_mean = compute_beaming_layout(&ts, &mean_events, &BeamingConfig::default())?;
    assert_eq!(r_mean.groups[0].primary_stem_direction, StemDirection::Up);
    assert_eq!(
        r_mean.groups[0].arbitration_reason,
        StemArbitrationReason::MeanDistanceDominance
    );

    let mut v1_a = ScoreEventInput::note(10, 0, BeamingNoteValue::Eighth, 4, 0.0);
    v1_a.voice = VoiceRole::VoiceOne;
    let mut v1_b = ScoreEventInput::note(11, 480, BeamingNoteValue::Eighth, 3, 3.0);
    v1_b.voice = VoiceRole::VoiceOne;
    let mut v2_a = ScoreEventInput::note(20, 0, BeamingNoteValue::Eighth, -4, 0.0);
    v2_a.voice = VoiceRole::VoiceTwo;
    let mut v2_b = ScoreEventInput::note(21, 480, BeamingNoteValue::Eighth, -3, 3.0);
    v2_b.voice = VoiceRole::VoiceTwo;

    let r_dual = compute_beaming_layout(&ts, &[v1_a, v1_b, v2_a, v2_b], &BeamingConfig::default())?;
    assert_eq!(r_dual.groups.len(), 2);
    assert_eq!(r_dual.groups[0].voice, VoiceRole::VoiceOne);
    assert_eq!(r_dual.groups[0].primary_stem_direction, StemDirection::Up);
    assert_eq!(
        r_dual.groups[0].arbitration_reason,
        StemArbitrationReason::VoiceOneDefaultUp
    );
    assert_eq!(r_dual.groups[1].voice, VoiceRole::VoiceTwo);
    assert_eq!(r_dual.groups[1].primary_stem_direction, StemDirection::Down);
    assert_eq!(
        r_dual.groups[1].arbitration_reason,
        StemArbitrationReason::VoiceTwoDefaultDown
    );

    let mut forced_a = ScoreEventInput::note(30, 0, BeamingNoteValue::Eighth, 4, 0.0);
    forced_a.forced_stem = Some(StemDirection::Up);
    let mut forced_b = ScoreEventInput::note(31, 480, BeamingNoteValue::Eighth, 3, 3.0);
    forced_b.forced_stem = Some(StemDirection::Up);
    let r_forced = compute_beaming_layout(&ts, &[forced_a, forced_b], &BeamingConfig::default())?;
    assert_eq!(r_forced.groups[0].primary_stem_direction, StemDirection::Up);
    assert_eq!(
        r_forced.groups[0].arbitration_reason,
        StemArbitrationReason::ForcedOverride
    );
    Ok(())
}

#[test]
fn cross_staff_knee_syncopated_cross_beat_and_quarter_unbeamed() -> Result<(), BeamingSpecError> {
    let ts = TimeSignatureSpec::simple(3, 4);
    let mut n1 = ScoreEventInput::note(1, 0, BeamingNoteValue::Eighth, -2, 0.0);
    n1.staff_index = 0;
    let mut n2 = ScoreEventInput::note(2, 480, BeamingNoteValue::Eighth, 2, 3.0);
    n2.staff_index = 1;
    n2.explicit_beam_bridge_next = true;
    let mut n3 = ScoreEventInput::note(3, 960, BeamingNoteValue::Eighth, -1, 6.0);
    n3.staff_index = 0;
    let q4 = ScoreEventInput::note(4, 1440, BeamingNoteValue::QuarterOrLonger, 0, 9.0);

    let cfg = BeamingConfig {
        cross_beat_policy: CrossBeatPolicy::AllowExplicitBridge,
        allow_cross_staff_knees: true,
        ..BeamingConfig::default()
    };
    let report = compute_beaming_layout(&ts, &[n1, n2, n3, q4], &cfg)?;
    assert_eq!(report.groups.len(), 1);
    assert_eq!(report.unbeamed_event_ids, vec![4]);
    let grp = &report.groups[0];
    assert!(grp.is_cross_staff_knee);
    assert!(grp.crosses_beat_boundary);
    assert_eq!(
        grp.arbitration_reason,
        StemArbitrationReason::CrossStaffKnee
    );
    assert_eq!(grp.stems[0].direction, StemDirection::Down);
    assert_eq!(grp.stems[1].direction, StemDirection::Up);
    assert_eq!(grp.stems[2].direction, StemDirection::Down);
    assert!(report.cross_staff_group_ids.contains(&grp.group_id));
    assert!(report.cross_beat_group_ids.contains(&grp.group_id));

    let ts_2_4 = TimeSignatureSpec::simple(2, 4);
    let mut sync_a = ScoreEventInput::note(10, 480, BeamingNoteValue::Eighth, -2, 0.0);
    sync_a.duration_ticks = 720;
    let sync_b = ScoreEventInput::note(11, 1200, BeamingNoteValue::Sixteenth, -1, 3.0);
    let cfg_sync = BeamingConfig {
        cross_beat_policy: CrossBeatPolicy::AllowSyncopatedCrossBeat,
        ..BeamingConfig::default()
    };
    let r_sync = compute_beaming_layout(&ts_2_4, &[sync_a, sync_b], &cfg_sync)?;
    assert_eq!(r_sync.groups.len(), 1);
    assert!(r_sync.groups[0].crosses_beat_boundary);
    Ok(())
}

#[test]
fn slope_clamping_ledger_extension_and_beamlet_hooks() -> Result<(), BeamingSpecError> {
    let ts = TimeSignatureSpec::simple(2, 4);
    let steep_events = vec![
        ScoreEventInput::note(1, 0, BeamingNoteValue::Eighth, -10, 0.0),
        ScoreEventInput::note(2, 480, BeamingNoteValue::Eighth, 2, 2.0),
    ];
    let cfg = BeamingConfig::default();
    let r_steep = compute_beaming_layout(&ts, &steep_events, &cfg)?;
    let g = &r_steep.groups[0];
    assert!(g.slope_clamped);
    assert!((g.final_slope - cfg.max_beam_slope).abs() < 1e-6);
    assert!(g.stems[0].ledger_extension_applied);
    assert!(g.stems[0].end_y_spaces >= -1e-6);

    let mut dotted_eighth = ScoreEventInput::note(10, 0, BeamingNoteValue::Eighth, -2, 0.0);
    dotted_eighth.duration_ticks = 720;
    let sixteenth_end = ScoreEventInput::note(11, 720, BeamingNoteValue::Sixteenth, -1, 3.0);

    let sixteenth_start = ScoreEventInput::note(12, 960, BeamingNoteValue::Sixteenth, -1, 5.5);
    let mut dotted_eighth_after =
        ScoreEventInput::note(13, 1200, BeamingNoteValue::Eighth, -2, 7.5);
    dotted_eighth_after.duration_ticks = 720;

    let r_hooks = compute_beaming_layout(
        &ts,
        &[
            dotted_eighth,
            sixteenth_end,
            sixteenth_start,
            dotted_eighth_after,
        ],
        &cfg,
    )?;
    assert_eq!(r_hooks.groups.len(), 2);
    assert_eq!(r_hooks.groups[0].beamlets.len(), 1);
    assert_eq!(r_hooks.groups[0].beamlets[0].event_id, 11);
    assert_eq!(r_hooks.groups[0].beamlets[0].level, 2);
    assert_eq!(
        r_hooks.groups[0].beamlets[0].direction,
        BeamletDirection::Left
    );

    assert_eq!(r_hooks.groups[1].beamlets.len(), 1);
    assert_eq!(r_hooks.groups[1].beamlets[0].event_id, 12);
    assert_eq!(r_hooks.groups[1].beamlets[0].level, 2);
    assert_eq!(
        r_hooks.groups[1].beamlets[0].direction,
        BeamletDirection::Right
    );
    assert_eq!(
        r_hooks
            .beamlet_direction_counts
            .get(&BeamletDirection::Left),
        Some(&1)
    );
    assert_eq!(
        r_hooks
            .beamlet_direction_counts
            .get(&BeamletDirection::Right),
        Some(&1)
    );
    Ok(())
}

#[test]
fn secondary_beam_subdivision_and_high_level_sixty_fourth_notes() -> Result<(), BeamingSpecError> {
    let ts = TimeSignatureSpec::simple(2, 4);
    let mut e1 = ScoreEventInput::note(1, 0, BeamingNoteValue::ThirtySecond, -1, 0.0);
    let e2 = ScoreEventInput::note(2, 120, BeamingNoteValue::ThirtySecond, -1, 1.5);
    let mut e3 = ScoreEventInput::note(3, 240, BeamingNoteValue::SixtyFourth, -1, 3.0);
    e3.secondary_break_level = Some(2);
    let e4 = ScoreEventInput::note(4, 300, BeamingNoteValue::SixtyFourth, -1, 4.5);
    e1.duration_ticks = 120;

    let r = compute_beaming_layout(&ts, &[e1, e2, e3, e4], &BeamingConfig::default())?;
    assert_eq!(r.groups.len(), 1);
    let grp = &r.groups[0];
    assert_eq!(grp.max_level, 4);
    let level2_segs: Vec<_> = grp.segments.iter().filter(|s| s.level == 2).collect();
    assert_eq!(level2_segs.len(), 2);
    assert_eq!(level2_segs[0].start_event_id, 1);
    assert_eq!(level2_segs[0].end_event_id, 2);
    assert_eq!(level2_segs[1].start_event_id, 3);
    assert_eq!(level2_segs[1].end_event_id, 4);

    let level4_segs: Vec<_> = grp.segments.iter().filter(|s| s.level == 4).collect();
    assert_eq!(level4_segs.len(), 1);
    assert_eq!(level4_segs[0].start_event_id, 3);
    assert_eq!(level4_segs[0].end_event_id, 4);
    Ok(())
}

#[test]
fn invalid_parameters_return_chinese_errors() {
    let bad_ts_sum = TimeSignatureSpec::asymmetric(5, 8, vec![2, 2]);
    let err_sum = compute_beaming_layout(&bad_ts_sum, &[], &BeamingConfig::default());
    assert!(matches!(
        err_sum,
        Err(BeamingSpecError::InvalidTimeSignature { .. })
    ));
    if let Err(e) = err_sum {
        assert!(e.to_string().contains("自定义拍分组总和"));
    }

    let bad_ts_denom = TimeSignatureSpec::simple(4, 3);
    let err_denom = compute_beaming_layout(&bad_ts_denom, &[], &BeamingConfig::default());
    assert!(matches!(
        err_denom,
        Err(BeamingSpecError::InvalidTimeSignature { .. })
    ));
    if let Err(e) = err_denom {
        assert!(e.to_string().contains("拍号分母"));
    }

    let bad_cfg = BeamingConfig {
        max_beam_slope: 0.9,
        ..BeamingConfig::default()
    };
    let ts = TimeSignatureSpec::simple(4, 4);
    let err_cfg = compute_beaming_layout(&ts, &[], &bad_cfg);
    assert!(matches!(
        err_cfg,
        Err(BeamingSpecError::InvalidConfig { .. })
    ));
    if let Err(e) = err_cfg {
        assert!(e.to_string().contains("最大符杠斜率"));
    }

    let mut bad_ev = ScoreEventInput::note(99, 0, BeamingNoteValue::Eighth, 0, 1.0);
    bad_ev.secondary_break_level = Some(1);
    let err_lvl = compute_beaming_layout(&ts, &[bad_ev], &BeamingConfig::default());
    assert!(matches!(
        err_lvl,
        Err(BeamingSpecError::InvalidSecondaryBreakLevel {
            event_id: 99,
            level: 1
        })
    ));
    if let Err(e) = err_lvl {
        assert!(e.to_string().contains("次级符杠断裂层级"));
    }

    let mut bad_rest = ScoreEventInput::rest(100, 0, BeamingNoteValue::Eighth, 1.0);
    bad_rest.staff_positions = vec![0];
    let err_rest = compute_beaming_layout(&ts, &[bad_rest], &BeamingConfig::default());
    assert!(matches!(
        err_rest,
        Err(BeamingSpecError::InvalidEvent { event_id: 100, .. })
    ));
    if let Err(e) = err_rest {
        assert!(e.to_string().contains("休止符不得携带"));
    }
}

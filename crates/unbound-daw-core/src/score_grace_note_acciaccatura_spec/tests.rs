use super::{
    BarBoundaryRule, GraceAccidentalPolicy, GraceClusterInput, GraceEngravingConfig, GraceError,
    GraceKind, GraceNoteInput, GraceSlurMode, GraceTimingConfig, SlashStyle, StealPolicy,
    allocate_ticks_even_remainder, plan_grace_score, resolve_grace_cluster,
};

fn sample_grace(id: &str, kind: GraceKind, pitch: u8, slashed: bool) -> GraceNoteInput {
    GraceNoteInput {
        id: String::from(id),
        kind,
        midi_pitch: pitch,
        written_value_ticks: 120,
        velocity_scale_bps: 8_500,
        has_accidental: false,
        is_slashed: slashed,
        beam_group_id: None,
    }
}

fn sample_cluster(grace_notes: Vec<GraceNoteInput>) -> GraceClusterInput {
    GraceClusterInput {
        cluster_id: String::from("c-01"),
        measure_index: 1,
        bar_start_tick: 0,
        bar_end_tick: 3_840,
        principal_id: String::from("p-01"),
        principal_onset_tick: 960,
        principal_duration_ticks: 960,
        principal_midi_pitch: 64,
        previous_note_end_tick: Some(960),
        previous_note_duration_ticks: Some(960),
        voice_index: 0,
        staff_index: 0,
        stem_up: true,
        grace_notes,
    }
}

#[test]
fn acciaccatura_steals_before_beat_from_previous_note() -> Result<(), String> {
    let cluster = sample_cluster(vec![sample_grace("g-1", GraceKind::Acciaccatura, 65, true)]);
    let timing = GraceTimingConfig::default();
    let engraving = GraceEngravingConfig::default();
    let resolved =
        resolve_grace_cluster(&cluster, &timing, &engraving).map_err(|e| e.message_zh())?;

    assert_eq!(
        resolved.effective_policy,
        StealPolicy::BeforeBeatFromPrevious
    );
    assert_eq!(resolved.previous_note_stolen_ticks, 60);
    assert_eq!(resolved.principal_stolen_ticks, 0);
    assert_eq!(resolved.principal_new_onset_tick, 960);
    assert_eq!(resolved.principal_new_duration_ticks, 960);
    assert_eq!(resolved.resolved_graces.len(), 1);
    assert_eq!(resolved.resolved_graces[0].onset_tick, 900);
    assert_eq!(resolved.resolved_graces[0].duration_ticks, 60);
    assert_eq!(
        resolved.resolved_graces[0].slash_style,
        SlashStyle::StemSlashUp
    );
    assert_eq!(resolved.effective_slur_mode, GraceSlurMode::BelowNoteheads);
    Ok(())
}

#[test]
fn appoggiatura_switches_to_on_beat_and_preserves_total_duration() -> Result<(), String> {
    let cluster = sample_cluster(vec![sample_grace(
        "g-app",
        GraceKind::Appoggiatura,
        66,
        false,
    )]);
    let timing = GraceTimingConfig::default();
    let engraving = GraceEngravingConfig::default();
    let resolved =
        resolve_grace_cluster(&cluster, &timing, &engraving).map_err(|e| e.message_zh())?;

    assert_eq!(resolved.effective_policy, StealPolicy::OnBeatFromPrincipal);
    assert_eq!(resolved.previous_note_stolen_ticks, 0);
    assert_eq!(resolved.principal_stolen_ticks, 480);
    assert_eq!(resolved.principal_new_onset_tick, 1_440);
    assert_eq!(resolved.principal_new_duration_ticks, 480);
    assert_eq!(resolved.resolved_graces[0].onset_tick, 960);
    assert_eq!(resolved.resolved_graces[0].duration_ticks, 480);
    assert_eq!(
        resolved.resolved_graces[0].duration_ticks + resolved.principal_new_duration_ticks,
        cluster.principal_duration_ticks
    );
    Ok(())
}

#[test]
fn falls_back_to_on_beat_when_previous_note_missing_at_bar_start() -> Result<(), String> {
    let mut cluster = sample_cluster(vec![sample_grace("g-2", GraceKind::Acciaccatura, 67, true)]);
    cluster.principal_onset_tick = 0;
    cluster.previous_note_end_tick = None;
    cluster.previous_note_duration_ticks = None;
    let resolved = resolve_grace_cluster(
        &cluster,
        &GraceTimingConfig::default(),
        &GraceEngravingConfig::default(),
    )
    .map_err(|e| e.message_zh())?;

    assert_eq!(resolved.effective_policy, StealPolicy::OnBeatFromPrincipal);
    assert_eq!(resolved.principal_stolen_ticks, 60);
    assert_eq!(resolved.resolved_graces[0].onset_tick, 0);
    assert_eq!(resolved.principal_new_onset_tick, 60);
    Ok(())
}

#[test]
fn remainder_conservation_for_multi_grace_run() {
    let shares = allocate_ticks_even_remainder(100, &[1, 1, 1]);
    assert_eq!(shares, vec![34, 33, 33]);
    let weighted = allocate_ticks_even_remainder(100, &[1, 2, 1]);
    assert_eq!(weighted, vec![25, 50, 25]);
}

#[test]
fn cautionary_accidental_and_beam_group_slash_applied() -> Result<(), String> {
    let mut g1 = sample_grace("g-b1", GraceKind::DoubleGrace, 65, true);
    g1.has_accidental = true;
    g1.beam_group_id = Some(7);
    let mut g2 = sample_grace("g-b2", GraceKind::DoubleGrace, 65, false);
    g2.has_accidental = true;
    g2.beam_group_id = Some(7);
    let cluster = sample_cluster(vec![g1, g2]);
    let engraving = GraceEngravingConfig {
        accidental_policy: GraceAccidentalPolicy::CautionaryOnPrincipal,
        ..GraceEngravingConfig::default()
    };
    let resolved = resolve_grace_cluster(&cluster, &GraceTimingConfig::default(), &engraving)
        .map_err(|e| e.message_zh())?;

    assert_eq!(
        resolved.resolved_graces[0].slash_style,
        SlashStyle::BeamGroupSlash
    );
    assert!(resolved.resolved_graces[0].cautionary_on_principal);
    assert_eq!(resolved.engraving.beam_count, 1);
    assert!(resolved.engraving.collision_avoided);
    assert!(resolved.engraving.required_bar_advance_pt > resolved.engraving.cluster_width_pt);
    Ok(())
}

#[test]
fn suppress_duplicate_accidental_within_bar() -> Result<(), String> {
    let mut g1 = sample_grace("g-s1", GraceKind::MultiGraceRun, 66, false);
    g1.has_accidental = true;
    let mut g2 = sample_grace("g-s2", GraceKind::MultiGraceRun, 66, false);
    g2.has_accidental = true;
    let cluster = sample_cluster(vec![g1, g2]);
    let engraving = GraceEngravingConfig {
        accidental_policy: GraceAccidentalPolicy::SuppressDuplicateInBar,
        ..GraceEngravingConfig::default()
    };
    let resolved = resolve_grace_cluster(&cluster, &GraceTimingConfig::default(), &engraving)
        .map_err(|e| e.message_zh())?;

    assert!(resolved.resolved_graces[0].accidental_visible);
    assert!(!resolved.resolved_graces[1].accidental_visible);
    Ok(())
}

#[test]
fn chinese_error_messages_and_boundary_checks() {
    let empty_err = resolve_grace_cluster(
        &sample_cluster(Vec::new()),
        &GraceTimingConfig::default(),
        &GraceEngravingConfig::default(),
    );
    assert_eq!(
        empty_err.err(),
        Some(GraceError::EmptyGraceSequence {
            cluster_id: String::from("c-01"),
        })
    );

    let mut bad_bar = sample_cluster(vec![sample_grace("g-x", GraceKind::Acciaccatura, 60, true)]);
    bad_bar.principal_onset_tick = 4_000;
    let bar_err = resolve_grace_cluster(
        &bad_bar,
        &GraceTimingConfig {
            bar_boundary_rule: BarBoundaryRule::KeepWithinBar,
            ..GraceTimingConfig::default()
        },
        &GraceEngravingConfig::default(),
    );
    assert!(matches!(
        bar_err,
        Err(GraceError::BarBoundaryViolation { .. })
    ));

    let dup = sample_cluster(vec![
        sample_grace("dup", GraceKind::Acciaccatura, 60, true),
        sample_grace("dup", GraceKind::Acciaccatura, 62, true),
    ]);
    let dup_err = resolve_grace_cluster(
        &dup,
        &GraceTimingConfig::default(),
        &GraceEngravingConfig::default(),
    );
    if let Err(err) = dup_err {
        assert!(err.message_zh().contains("重复"));
    } else {
        assert!(false);
    }
}

#[test]
fn polyphonic_collision_is_detected_by_score_planner() {
    let c1 = sample_cluster(vec![sample_grace(
        "g-v0",
        GraceKind::Acciaccatura,
        64,
        true,
    )]);
    let mut c2 = sample_cluster(vec![sample_grace(
        "g-v1",
        GraceKind::Acciaccatura,
        67,
        true,
    )]);
    c2.cluster_id = String::from("c-02");
    c2.voice_index = 1;
    let result = plan_grace_score(
        &[c1, c2],
        &GraceTimingConfig::default(),
        &GraceEngravingConfig::default(),
    );
    assert!(matches!(
        result,
        Err(GraceError::PolyphonicCollision { .. })
    ));
}

#[test]
fn digest_is_deterministic_across_identical_plans() -> Result<(), String> {
    let c1 = sample_cluster(vec![sample_grace(
        "g-d1",
        GraceKind::Acciaccatura,
        64,
        true,
    )]);
    let timing = GraceTimingConfig::default();
    let engraving = GraceEngravingConfig::default();
    let report_a =
        plan_grace_score(&[c1.clone()], &timing, &engraving).map_err(|e| e.message_zh())?;
    let report_b = plan_grace_score(&[c1], &timing, &engraving).map_err(|e| e.message_zh())?;

    assert_eq!(
        report_a.report_digest_fnv1a64,
        report_b.report_digest_fnv1a64
    );
    assert_eq!(report_a.total_grace_notes, 1);
    assert_eq!(report_a.total_stolen_ticks, 60);
    assert_eq!(report_a.measure_counts.get(&1), Some(&1));
    assert_eq!(report_a.voice_conflict_count, 0);
    Ok(())
}

#[test]
fn fixed_tick_cap_and_pickup_bar_policies_work() -> Result<(), String> {
    let cluster = sample_cluster(vec![sample_grace(
        "g-cap",
        GraceKind::Acciaccatura,
        62,
        true,
    )]);
    let cap_timing = GraceTimingConfig {
        steal_policy: StealPolicy::FixedTickCap,
        acciaccatura_fixed_ticks: 45,
        ..GraceTimingConfig::default()
    };
    let cap_res = resolve_grace_cluster(&cluster, &cap_timing, &GraceEngravingConfig::default())
        .map_err(|e| e.message_zh())?;
    assert_eq!(cap_res.principal_stolen_ticks, 45);

    let pickup_timing = GraceTimingConfig {
        steal_policy: StealPolicy::PickupBarPrepend,
        acciaccatura_fixed_ticks: 30,
        ..GraceTimingConfig::default()
    };
    let pickup_res =
        resolve_grace_cluster(&cluster, &pickup_timing, &GraceEngravingConfig::default())
            .map_err(|e| e.message_zh())?;
    assert_eq!(pickup_res.previous_note_stolen_ticks, 30);
    assert_eq!(pickup_res.resolved_graces[0].onset_tick, 930);
    Ok(())
}

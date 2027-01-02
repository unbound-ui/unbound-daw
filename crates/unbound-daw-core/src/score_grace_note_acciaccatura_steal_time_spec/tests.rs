use super::{
    GraceAccidental, GraceHostContext, GraceNoteInput, GraceNoteKind, GraceNotePolicy,
    GraceNoteSpecError, GraceNoteSpecRegistry, GraceSlashStyle, GraceStemDirection,
    GraceWrittenValue, StealTimeSource, check_glyph_collisions, layout_grace_cluster,
    plan_grace_steal_time,
};

fn default_host() -> GraceHostContext {
    GraceHostContext {
        host_note_id: 100,
        bar_index: 0,
        anchor_tick: 960,
        bar_ticks: 3840,
        host_duration_ticks: 960,
        host_pitch_midi: 64,
        host_staff_step: 2,
        host_has_accidental: false,
        host_accidental_width_sp: 0.0,
        host_stem_up: true,
        previous_note_id: Some(99),
        previous_duration_ticks: Some(960),
        previous_right_edge_sp: -6.0,
    }
}

fn single_grace(id: u64, acc: GraceAccidental) -> Vec<GraceNoteInput> {
    vec![GraceNoteInput {
        grace_id: id,
        pitch_midi: 65,
        staff_step: 3,
        accidental: acc,
        written_value: GraceWrittenValue::Eighth,
        velocity: 88,
        tie_to_host: false,
    }]
}

#[test]
fn acciaccatura_previous_note_steal_conserves_ticks() {
    let policy = GraceNotePolicy::default();
    let host = default_host();
    let cluster = single_grace(1, GraceAccidental::None);
    let plan = plan_grace_steal_time(
        GraceNoteKind::Acciaccatura,
        StealTimeSource::PreviousNote,
        &cluster,
        &host,
        &policy,
    );
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{}", e);
            return;
        }
    };
    assert!(plan.conserved_ticks);
    assert_eq!(plan.stolen_from_host_ticks, 0);
    assert_eq!(plan.stolen_from_previous_ticks, plan.total_stolen_ticks);
    assert_eq!(plan.adjusted_host_start_tick, host.anchor_tick);
    assert_eq!(plan.adjusted_host_duration_ticks, host.host_duration_ticks);
    assert_eq!(plan.slices.len(), 1);
    assert!(plan.slices[0].stolen_from_previous);
}

#[test]
fn appoggiatura_regular_and_dotted_ratios() {
    let mut policy = GraceNotePolicy::default();
    let host = default_host();
    let cluster = single_grace(2, GraceAccidental::Sharp);

    let plan_reg = plan_grace_steal_time(
        GraceNoteKind::Appoggiatura,
        StealTimeSource::CurrentHost,
        &cluster,
        &host,
        &policy,
    );
    assert!(plan_reg.is_ok());
    let plan_reg = match plan_reg {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan_reg.stolen_from_host_ticks, 480);
    assert_eq!(plan_reg.adjusted_host_duration_ticks, 480);
    assert!(plan_reg.conserved_ticks);

    policy.host_is_dotted = true;
    let plan_dot = plan_grace_steal_time(
        GraceNoteKind::Appoggiatura,
        StealTimeSource::CurrentHost,
        &cluster,
        &host,
        &policy,
    );
    assert!(plan_dot.is_ok());
    let plan_dot = match plan_dot {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan_dot.stolen_from_host_ticks, 640);
    assert_eq!(plan_dot.adjusted_host_duration_ticks, 320);
    assert!(plan_dot.conserved_ticks);
}

#[test]
fn split_balanced_steal_respects_conservation() {
    let policy = GraceNotePolicy::default();
    let host = default_host();
    let cluster = vec![
        GraceNoteInput {
            grace_id: 10,
            pitch_midi: 62,
            staff_step: 1,
            accidental: GraceAccidental::Flat,
            written_value: GraceWrittenValue::Sixteenth,
            velocity: 80,
            tie_to_host: false,
        },
        GraceNoteInput {
            grace_id: 11,
            pitch_midi: 63,
            staff_step: 2,
            accidental: GraceAccidental::None,
            written_value: GraceWrittenValue::Sixteenth,
            velocity: 84,
            tie_to_host: false,
        },
    ];
    let plan = plan_grace_steal_time(
        GraceNoteKind::MultipleGrace,
        StealTimeSource::SplitBalanced,
        &cluster,
        &host,
        &policy,
    );
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(plan.conserved_ticks);
    assert!(plan.stolen_from_previous_ticks > 0);
    assert!(plan.stolen_from_host_ticks > 0);
    assert_eq!(plan.slices.len(), 2);
}

#[test]
fn slash_geometry_for_single_beamed_and_appoggiatura() {
    let policy = GraceNotePolicy::default();
    let host = default_host();

    let single_acc = single_grace(1, GraceAccidental::None);
    let l1 = layout_grace_cluster(
        GraceNoteKind::Acciaccatura,
        &single_acc,
        &host,
        &policy,
        false,
    );
    assert!(l1.is_ok());
    let l1 = match l1 {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(l1.stem_direction, GraceStemDirection::Up);
    assert!(l1.beam.is_none());
    assert_eq!(
        l1.slash.map(|s| s.style),
        Some(GraceSlashStyle::SingleStemSlash)
    );

    let beamed_acc = vec![
        GraceNoteInput {
            grace_id: 1,
            pitch_midi: 65,
            staff_step: 3,
            accidental: GraceAccidental::None,
            written_value: GraceWrittenValue::Sixteenth,
            velocity: 82,
            tie_to_host: false,
        },
        GraceNoteInput {
            grace_id: 2,
            pitch_midi: 67,
            staff_step: 4,
            accidental: GraceAccidental::Natural,
            written_value: GraceWrittenValue::Sixteenth,
            velocity: 86,
            tie_to_host: false,
        },
    ];
    let l2 = layout_grace_cluster(
        GraceNoteKind::Acciaccatura,
        &beamed_acc,
        &host,
        &policy,
        true,
    );
    assert!(l2.is_ok());
    let l2 = match l2 {
        Ok(v) => v,
        Err(_) => return,
    };
    let beam = match l2.beam {
        Some(b) => b,
        None => {
            assert!(false, "复倚音应当生成横杠几何");
            return;
        }
    };
    assert!((-0.25..=0.25).contains(&beam.slope));
    assert_eq!(
        l2.slash.map(|s| s.style),
        Some(GraceSlashStyle::FullBeamSlash)
    );

    let l3 = layout_grace_cluster(
        GraceNoteKind::Appoggiatura,
        &single_acc,
        &host,
        &policy,
        false,
    );
    assert!(l3.is_ok());
    let l3 = match l3 {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(l3.slash.is_none());
}

#[test]
fn collision_spacing_shifts_when_previous_note_is_close() {
    let policy = GraceNotePolicy::default();
    let mut host = default_host();
    host.previous_right_edge_sp = -1.5;
    let cluster = vec![
        GraceNoteInput {
            grace_id: 21,
            pitch_midi: 64,
            staff_step: 2,
            accidental: GraceAccidental::DoubleFlat,
            written_value: GraceWrittenValue::Sixteenth,
            velocity: 80,
            tie_to_host: false,
        },
        GraceNoteInput {
            grace_id: 22,
            pitch_midi: 66,
            staff_step: 3,
            accidental: GraceAccidental::Sharp,
            written_value: GraceWrittenValue::Sixteenth,
            velocity: 85,
            tie_to_host: false,
        },
    ];
    let layout = layout_grace_cluster(GraceNoteKind::Acciaccatura, &cluster, &host, &policy, false);
    assert!(layout.is_ok());
    let layout = match layout {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(layout.previous_collision_resolved);
    assert!(layout.accidental_collision_resolved);
    assert!(!layout.has_overlap);
    assert!(layout.recommended_column_shift_sp > 0.0);
    let report = check_glyph_collisions(&layout.glyphs);
    assert!(report.is_collision_free);
    assert!(report.min_clearance_sp >= policy.min_grace_gap_sp - 1e-6);
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let policy = GraceNotePolicy::default();
    let host = default_host();

    let empty = plan_grace_steal_time(
        GraceNoteKind::Acciaccatura,
        StealTimeSource::CurrentHost,
        &[],
        &host,
        &policy,
    );
    assert_eq!(empty, Err(GraceNoteSpecError::EmptyCluster));
    let msg = format!("{}", GraceNoteSpecError::EmptyCluster);
    assert!(msg.contains("倚音"));

    let mut no_prev = host;
    no_prev.previous_duration_ticks = None;
    let err = plan_grace_steal_time(
        GraceNoteKind::Acciaccatura,
        StealTimeSource::PreviousNote,
        &single_grace(1, GraceAccidental::None),
        &no_prev,
        &policy,
    );
    assert_eq!(err, Err(GraceNoteSpecError::PreviousNoteRequired));

    let dup = vec![
        GraceNoteInput {
            grace_id: 7,
            pitch_midi: 60,
            staff_step: 0,
            accidental: GraceAccidental::None,
            written_value: GraceWrittenValue::Eighth,
            velocity: 80,
            tie_to_host: false,
        },
        GraceNoteInput {
            grace_id: 7,
            pitch_midi: 62,
            staff_step: 1,
            accidental: GraceAccidental::None,
            written_value: GraceWrittenValue::Eighth,
            velocity: 80,
            tie_to_host: false,
        },
    ];
    let err_dup = plan_grace_steal_time(
        GraceNoteKind::MultipleGrace,
        StealTimeSource::CurrentHost,
        &dup,
        &host,
        &policy,
    );
    assert_eq!(
        err_dup,
        Err(GraceNoteSpecError::DuplicateGraceId { grace_id: 7 })
    );

    let mut bad_policy = policy;
    bad_policy.tempo_bpm = 500.0;
    let err_bpm = bad_policy.validate();
    assert!(matches!(
        err_bpm,
        Err(GraceNoteSpecError::InvalidTempoBpm { .. })
    ));
}

#[test]
fn registry_tracks_bars_fingerprint_and_summary() {
    let policy = GraceNotePolicy::default();
    let mut reg = GraceNoteSpecRegistry::new();
    let host_a = default_host();
    let mut host_b = default_host();
    host_b.host_note_id = 200;
    host_b.bar_index = 1;
    host_b.anchor_tick = 480;

    let r1 = reg.register(
        GraceNoteKind::Acciaccatura,
        StealTimeSource::PreviousNote,
        &single_grace(1, GraceAccidental::Sharp),
        &host_a,
        &policy,
        false,
    );
    assert!(r1.is_ok());
    let r2 = reg.register(
        GraceNoteKind::Appoggiatura,
        StealTimeSource::CurrentHost,
        &single_grace(2, GraceAccidental::Flat),
        &host_b,
        &policy,
        false,
    );
    assert!(r2.is_ok());

    assert_eq!(reg.len(), 2);
    assert_eq!(reg.bar_host_ids(0), vec![100]);
    assert_eq!(reg.bar_host_ids(1), vec![200]);
    let fp1 = reg.audit_fingerprint_fnv1a64();
    let fp2 = reg.audit_fingerprint_fnv1a64();
    assert_eq!(fp1, fp2);
    assert!(reg.total_stolen_ticks() > 480);
    assert!(reg.summarize_zh().contains("已登记倚音簇 2 组"));

    let removed = reg.remove(100);
    assert!(removed.is_some());
    assert_eq!(reg.len(), 1);
    assert!(reg.bar_host_ids(0).is_empty());
}

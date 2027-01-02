use super::*;

fn sample_principal(
    id: &str,
    staff_step: i32,
    accidental: AccidentalKind,
    duration_ticks: u64,
    onset_ticks: u64,
) -> PrincipalNoteContext {
    PrincipalNoteContext {
        id: id.to_string(),
        midi_pitch: 64,
        staff_step,
        accidental,
        stem_direction: StemDirection::Up,
        duration_ticks,
        onset_ticks,
        has_dot: false,
        has_barline_before: false,
        barline_kind: BarlineKind::None,
        previous_note_id: Some("prev_1".to_string()),
        previous_note_onset_ticks: Some(0),
        previous_note_duration_ticks: Some(480),
        clef: ClefContext::Treble,
    }
}

fn sample_grace_note(
    id: &str,
    midi_pitch: u8,
    staff_step: i32,
    accidental: AccidentalKind,
    stem_direction: StemDirection,
) -> GraceNoteInput {
    GraceNoteInput {
        id: id.to_string(),
        midi_pitch,
        staff_step,
        accidental,
        flag_count: 1,
        stem_direction,
        is_chord_member: false,
        chord_rank: 0,
    }
}

#[test]
fn presets_validate_and_invalid_config_errors_in_chinese() {
    for preset in [
        SlashPreset::StandardGould,
        SlashPreset::CompactEnsemble,
        SlashPreset::SoloRomantic,
        SlashPreset::BaroqueCrisp,
    ] {
        let cfg = GraceEngravingConfig::from_preset(preset);
        assert!(cfg.validate().is_ok());
    }

    let mut bad = GraceEngravingConfig::standard_gould();
    bad.scale_permille = 950;
    let err = bad.validate().err();
    assert!(err.is_some());
    let msg = format!(
        "{}",
        match err {
            Some(e) => e,
            None => GraceNoteSpecError::InvalidConfig(String::new()),
        }
    );
    assert!(msg.contains("倚音排版配置无效"));
    assert!(msg.contains("缩放比例"));
}

#[test]
fn single_acciaccatura_has_valid_slash_geometry() {
    let cfg = GraceEngravingConfig::standard_gould();
    let input = GraceGroupInput {
        group_id: "g_acc_single".to_string(),
        kind: GraceKind::Acciaccatura,
        placement: PlacementSide::BeforePrincipal,
        borrow_mode: BorrowMode::BeforeBeat,
        beam_group: false,
        notes: vec![sample_grace_note(
            "n1",
            66,
            2,
            AccidentalKind::Sharp,
            StemDirection::Up,
        )],
        principal: sample_principal("p1", 1, AccidentalKind::Natural, 480, 480),
        ppq: 480,
        compound_meter: false,
    };

    let plan = build_grace_layout(&input, &cfg);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.slash_style, SlashStyle::FlagSingle);
        assert_eq!(p.placed_notes.len(), 1);
        let n = &p.placed_notes[0];
        let sl = n.slash;
        assert!(sl.is_some());
        if let Some(seg) = sl {
            assert!(seg.crosses_stem_x(n.stem_x_msp));
            assert!(!seg.bounds().intersects_strict(n.notehead_box));
            assert!(seg.angle_deg_tenths > 0);
        }
        assert!(p.borrow.conserved);
        assert_eq!(p.borrow.principal_shifted_onset_ticks, 480);
        assert!(p.verify_no_overlaps().is_ok());
    }
}

#[test]
fn beamed_acciaccatura_respects_first_stem_vs_full_group() {
    let input = GraceGroupInput {
        group_id: "g_acc_beam".to_string(),
        kind: GraceKind::Acciaccatura,
        placement: PlacementSide::BeforePrincipal,
        borrow_mode: BorrowMode::BeforeBeat,
        beam_group: true,
        notes: vec![
            sample_grace_note("n1", 67, 3, AccidentalKind::None, StemDirection::Down),
            sample_grace_note("n2", 65, 2, AccidentalKind::Flat, StemDirection::Down),
            sample_grace_note("n3", 64, 1, AccidentalKind::None, StemDirection::Down),
        ],
        principal: sample_principal("p2", 0, AccidentalKind::None, 480, 960),
        ppq: 480,
        compound_meter: false,
    };

    let gould = GraceEngravingConfig::standard_gould();
    let plan_first = build_grace_layout(&input, &gould);
    assert!(plan_first.is_ok());
    if let Ok(p) = plan_first {
        assert_eq!(p.slash_style, SlashStyle::BeamFirstStem);
        assert!(p.placed_notes[0].slash.is_some());
        assert!(p.placed_notes[1].slash.is_none());
        assert!(p.placed_notes[2].slash.is_none());
        if let Some(seg) = p.placed_notes[0].slash {
            assert!(seg.angle_deg_tenths < 0);
        }
    }

    let romantic = GraceEngravingConfig::solo_romantic();
    let plan_full = build_grace_layout(&input, &romantic);
    assert!(plan_full.is_ok());
    if let Ok(p) = plan_full {
        assert_eq!(p.slash_style, SlashStyle::BeamFullGroup);
        assert!(p.placed_notes.iter().all(|n| n.slash.is_some()));
        assert!(p.verify_no_overlaps().is_ok());
    }
}

#[test]
fn appoggiatura_on_beat_borrows_half_and_two_thirds_for_dotted() {
    let cfg = GraceEngravingConfig::standard_gould();
    let binary = GraceGroupInput {
        group_id: "g_app_bin".to_string(),
        kind: GraceKind::Appoggiatura,
        placement: PlacementSide::BeforePrincipal,
        borrow_mode: BorrowMode::OnBeat,
        beam_group: false,
        notes: vec![sample_grace_note(
            "n1",
            67,
            3,
            AccidentalKind::None,
            StemDirection::Up,
        )],
        principal: sample_principal("p_bin", 1, AccidentalKind::None, 480, 480),
        ppq: 480,
        compound_meter: false,
    };
    let bin_plan = build_grace_layout(&binary, &cfg);
    assert!(bin_plan.is_ok());
    if let Ok(p) = bin_plan {
        assert_eq!(p.slash_style, SlashStyle::None);
        assert_eq!(p.borrow.total_borrowed_ticks, 240);
        assert_eq!(p.borrow.remaining_host_ticks, 240);
        assert_eq!(p.borrow.principal_shifted_onset_ticks, 720);
        assert!(p.borrow.conserved);
    }

    let mut dotted_principal = sample_principal("p_dot", 1, AccidentalKind::None, 720, 480);
    dotted_principal.has_dot = true;
    let dotted = GraceGroupInput {
        group_id: "g_app_dot".to_string(),
        kind: GraceKind::Appoggiatura,
        placement: PlacementSide::BeforePrincipal,
        borrow_mode: BorrowMode::OnBeat,
        beam_group: false,
        notes: vec![sample_grace_note(
            "n1",
            67,
            3,
            AccidentalKind::None,
            StemDirection::Up,
        )],
        principal: dotted_principal,
        ppq: 480,
        compound_meter: false,
    };
    let dot_plan = build_grace_layout(&dotted, &cfg);
    assert!(dot_plan.is_ok());
    if let Ok(p) = dot_plan {
        assert_eq!(p.borrow.total_borrowed_ticks, 480);
        assert_eq!(p.borrow.remaining_host_ticks, 240);
        assert!(p.borrow.conserved);
    }
}

#[test]
fn nachschlag_after_principal_clears_dot_and_barline_clearance() {
    let cfg = GraceEngravingConfig::standard_gould();
    let mut principal = sample_principal("p_nach", 8, AccidentalKind::DoubleFlat, 960, 0);
    principal.has_dot = true;
    principal.has_barline_before = true;
    principal.barline_kind = BarlineKind::Single;

    let input = GraceGroupInput {
        group_id: "g_nach".to_string(),
        kind: GraceKind::Nachschlag,
        placement: PlacementSide::AfterPrincipal,
        borrow_mode: BorrowMode::FixedSubdivision,
        beam_group: true,
        notes: vec![
            sample_grace_note("n1", 72, 7, AccidentalKind::None, StemDirection::Up),
            sample_grace_note("n2", 74, 8, AccidentalKind::Sharp, StemDirection::Up),
        ],
        principal,
        ppq: 480,
        compound_meter: false,
    };

    let plan = build_grace_layout(&input, &cfg);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.slash_style, SlashStyle::None);
        assert!(p.grace_to_principal_gap_msp >= cfg.grace_to_principal_gap_msp as i32);
        assert!(p.barline_x_msp.is_some());
        assert!(p.placed_notes[1].ledger_line_count >= 2);
        assert!(p.verify_no_overlaps().is_ok());
        assert_eq!(p.borrow.total_borrowed_ticks, 60);
    }
}

#[test]
fn validation_rejects_empty_duplicate_and_missing_prev_note() {
    let cfg = GraceEngravingConfig::standard_gould();
    let empty_group = GraceGroupInput {
        group_id: "g_empty".to_string(),
        kind: GraceKind::Acciaccatura,
        placement: PlacementSide::BeforePrincipal,
        borrow_mode: BorrowMode::UnmeteredVisual,
        beam_group: false,
        notes: vec![],
        principal: sample_principal("p1", 0, AccidentalKind::None, 480, 0),
        ppq: 480,
        compound_meter: false,
    };
    assert!(build_grace_layout(&empty_group, &cfg).is_err());

    let dup_group = GraceGroupInput {
        group_id: "g_dup".to_string(),
        kind: GraceKind::Acciaccatura,
        placement: PlacementSide::BeforePrincipal,
        borrow_mode: BorrowMode::UnmeteredVisual,
        beam_group: false,
        notes: vec![
            sample_grace_note("same", 60, 0, AccidentalKind::None, StemDirection::Up),
            sample_grace_note("same", 62, 1, AccidentalKind::None, StemDirection::Up),
        ],
        principal: sample_principal("p1", 0, AccidentalKind::None, 480, 0),
        ppq: 480,
        compound_meter: false,
    };
    assert!(matches!(
        build_grace_layout(&dup_group, &cfg),
        Err(GraceNoteSpecError::DuplicateId(_))
    ));

    let mut no_prev = sample_principal("p1", 0, AccidentalKind::None, 480, 480);
    no_prev.previous_note_duration_ticks = None;
    let borrow_fail = GraceGroupInput {
        group_id: "g_no_prev".to_string(),
        kind: GraceKind::Acciaccatura,
        placement: PlacementSide::BeforePrincipal,
        borrow_mode: BorrowMode::BeforeBeat,
        beam_group: false,
        notes: vec![sample_grace_note(
            "n1",
            62,
            1,
            AccidentalKind::None,
            StemDirection::Up,
        )],
        principal: no_prev,
        ppq: 480,
        compound_meter: false,
    };
    assert!(matches!(
        build_grace_layout(&borrow_fail, &cfg),
        Err(GraceNoteSpecError::BorrowOverflow(_))
    ));
}

#[test]
fn registry_diff_audit_and_manifest_integrity_work() {
    let gould = GraceEngravingConfig::standard_gould();
    let compact = GraceEngravingConfig::compact_ensemble();

    let input = GraceGroupInput {
        group_id: "g_reg_1".to_string(),
        kind: GraceKind::Acciaccatura,
        placement: PlacementSide::BeforePrincipal,
        borrow_mode: BorrowMode::BeforeBeat,
        beam_group: false,
        notes: vec![sample_grace_note(
            "n1",
            66,
            2,
            AccidentalKind::Sharp,
            StemDirection::Up,
        )],
        principal: sample_principal("p1", 1, AccidentalKind::None, 480, 480),
        ppq: 480,
        compound_meter: false,
    };

    let p1 = build_grace_layout(&input, &gould);
    let p2 = build_grace_layout(&input, &compact);
    assert!(p1.is_ok() && p2.is_ok());

    if let (Ok(plan_a), Ok(plan_b)) = (p1, p2) {
        let diffs = diff_layout_plans(&plan_a, &plan_b);
        assert!(diffs.contains_key("total_span_msp"));

        let mut reg = GraceLayoutRegistry::new();
        assert!(reg.register(plan_a.clone()).is_ok());
        assert!(matches!(
            reg.register(plan_a),
            Err(GraceNoteSpecError::DuplicateId(_))
        ));

        let audit = reg.audit();
        assert_eq!(audit.total_groups, 1);
        assert_eq!(audit.slashed_groups, 1);
        assert_eq!(audit.overlap_violations, 0);
        assert_eq!(audit.health_score_bps, 10000);

        let mut manifest = reg.export_manifest();
        assert!(reg.verify_manifest_integrity(&manifest).is_ok());

        manifest.checksum ^= 1;
        assert!(matches!(
            reg.verify_manifest_integrity(&manifest),
            Err(GraceNoteSpecError::ManifestCorrupted(_))
        ));
    }
}

use super::{
    ArticulationKind, ArticulationSpecError, ArticulationStackPolicy, NoteArticulationRequest,
    PlacementSide, ScoreArticulationRegistry, SideDecisionReason, SlurAvoidanceOutcome, SlurSpan,
    StemDirection, TieSpan, layout_note_articulations, notehead_side, resolve_placement_side,
};

fn base_request(note_id: &str, stem_direction: StemDirection) -> NoteArticulationRequest {
    NoteArticulationRequest {
        note_id: note_id.to_string(),
        x_pos_sp: 10.0,
        notehead_bottom_sp: 1.5,
        notehead_top_sp: 2.5,
        stem_direction,
        stem_tip_y_sp: None,
        beam_zone: None,
        forced_side: None,
        marks: Vec::new(),
        slurs: Vec::new(),
        ties: Vec::new(),
    }
}

#[test]
fn stacks_staccato_tenuto_accent_in_canonical_order() {
    let policy = ArticulationStackPolicy::default();
    let mut req = base_request("n1", StemDirection::Up);
    req.marks = vec![
        ArticulationKind::Accent,
        ArticulationKind::Tenuto,
        ArticulationKind::Staccato,
    ];
    let plan = layout_note_articulations(&req, &policy);
    let plan = match plan {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(plan.above_stack.is_empty());
    assert_eq!(plan.below_stack.len(), 3);
    assert_eq!(plan.below_stack[0].kind, ArticulationKind::Staccato);
    assert_eq!(plan.below_stack[1].kind, ArticulationKind::Tenuto);
    assert_eq!(plan.below_stack[2].kind, ArticulationKind::Accent);
    assert!(plan.below_stack[0].center_y_sp > plan.below_stack[1].center_y_sp);
    assert!(plan.below_stack[1].center_y_sp > plan.below_stack[2].center_y_sp);
    assert_eq!(
        plan.below_stack[0].reason,
        SideDecisionReason::NoteheadSidePriority
    );
}

#[test]
fn notehead_side_priority_and_marcato_above_rule() {
    let policy = ArticulationStackPolicy::default();
    assert_eq!(notehead_side(StemDirection::Up), PlacementSide::Below);
    assert_eq!(notehead_side(StemDirection::Down), PlacementSide::Above);

    let (side_stac, reason_stac) = resolve_placement_side(
        ArticulationKind::Staccato,
        StemDirection::Down,
        None,
        &policy,
    );
    assert_eq!(side_stac, PlacementSide::Above);
    assert_eq!(reason_stac, SideDecisionReason::NoteheadSidePriority);

    let (side_marc, reason_marc) =
        resolve_placement_side(ArticulationKind::Marcato, StemDirection::Up, None, &policy);
    assert_eq!(side_marc, PlacementSide::Above);
    assert_eq!(reason_marc, SideDecisionReason::MarcatoAboveRule);

    let mut req = base_request("n2", StemDirection::Up);
    req.marks = vec![ArticulationKind::Staccato, ArticulationKind::Marcato];
    let plan = match layout_note_articulations(&req, &policy) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(plan.below_stack.len(), 1);
    assert_eq!(plan.above_stack.len(), 1);
    assert_eq!(plan.above_stack[0].kind, ArticulationKind::Marcato);
}

#[test]
fn slur_avoidance_places_staccato_inside_and_accent_outside() {
    let policy = ArticulationStackPolicy::default();
    let mut req = base_request("n3", StemDirection::Down);
    req.notehead_bottom_sp = 4.2;
    req.notehead_top_sp = 5.2;
    req.marks = vec![ArticulationKind::Staccato, ArticulationKind::Accent];
    req.slurs.push(SlurSpan {
        id: "slur-1".to_string(),
        side: PlacementSide::Above,
        inner_y_sp: 7.2,
        outer_y_sp: 7.6,
        clearance_margin_sp: 0.35,
        allow_inside_slur: true,
    });
    let plan = match layout_note_articulations(&req, &policy) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(plan.above_stack.len(), 2);
    assert_eq!(
        plan.above_stack[0].slur_avoidance,
        SlurAvoidanceOutcome::PlacedInsideSlur
    );
    assert_eq!(
        plan.above_stack[1].slur_avoidance,
        SlurAvoidanceOutcome::ClearedOutsideSlur
    );
    assert!(plan.above_stack[1].min_y_sp >= 7.6 + 0.35 - 1e-6);
}

#[test]
fn tie_avoidance_pushes_mark_outside_tie() {
    let policy = ArticulationStackPolicy::default();
    let mut req = base_request("n4", StemDirection::Up);
    req.notehead_bottom_sp = 0.0;
    req.notehead_top_sp = 1.0;
    req.marks = vec![ArticulationKind::Tenuto];
    req.ties.push(TieSpan {
        id: "tie-1".to_string(),
        side: PlacementSide::Below,
        inner_y_sp: -0.35,
        outer_y_sp: -0.7,
        clearance_margin_sp: 0.3,
    });
    let plan = match layout_note_articulations(&req, &policy) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(plan.below_stack.len(), 1);
    assert_eq!(
        plan.below_stack[0].slur_avoidance,
        SlurAvoidanceOutcome::ClearedOutsideTie
    );
    assert!(plan.below_stack[0].max_y_sp <= -1.0 + 1e-6);
}

#[test]
fn deduplicates_identical_marks_and_respects_stack_limit() {
    let mut policy = ArticulationStackPolicy::default();
    let mut req = base_request("n5", StemDirection::Up);
    req.marks = vec![
        ArticulationKind::Staccato,
        ArticulationKind::Staccato,
        ArticulationKind::Tenuto,
    ];
    let plan = match layout_note_articulations(&req, &policy) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(plan.deduplicated_count, 1);
    assert_eq!(plan.below_stack.len(), 2);

    policy.deduplicate_marks = false;
    policy.max_stack_count = 2;
    let err = layout_note_articulations(&req, &policy);
    assert!(matches!(
        err,
        Err(ArticulationSpecError::StackLimitExceeded { .. })
    ));
}

#[test]
fn snaps_staccato_away_from_staff_line() {
    let policy = ArticulationStackPolicy::default();
    let mut req = base_request("n6", StemDirection::Up);
    req.notehead_bottom_sp = 2.45;
    req.notehead_top_sp = 3.45;
    req.marks = vec![ArticulationKind::Staccato];
    let plan = match layout_note_articulations(&req, &policy) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(plan.below_stack.len(), 1);
    assert!(plan.below_stack[0].snapped_from_staff_line);
}

#[test]
fn registry_locking_and_summary_digest_are_deterministic() {
    let policy = ArticulationStackPolicy::default();
    let mut reg_a = match ScoreArticulationRegistry::new(policy.clone()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let mut reg_b = match ScoreArticulationRegistry::new(policy) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    let mut req1 = base_request("b", StemDirection::Up);
    req1.marks = vec![ArticulationKind::Staccato, ArticulationKind::Accent];
    let mut req2 = base_request("a", StemDirection::Down);
    req2.marks = vec![ArticulationKind::Tenuto];

    assert!(reg_a.register_note(&req1).is_ok());
    assert!(reg_a.register_note(&req2).is_ok());
    assert!(reg_b.register_note(&req2).is_ok());
    assert!(reg_b.register_note(&req1).is_ok());

    assert!(matches!(
        reg_a.register_note(&req1),
        Err(ArticulationSpecError::DuplicateNoteId { .. })
    ));
    assert!(reg_a.lock_note("a").is_ok());
    assert!(matches!(
        reg_a.upsert_note(&req2),
        Err(ArticulationSpecError::NoteLocked { .. })
    ));
    assert!(matches!(
        reg_a.remove_note("a"),
        Err(ArticulationSpecError::NoteLocked { .. })
    ));

    let sum_a = reg_a.summary();
    let sum_b = reg_b.summary();
    assert_eq!(sum_a.digest, sum_b.digest);
    assert_eq!(sum_a.total_notes, 2);
    assert_eq!(sum_a.total_marks, 3);
    assert_eq!(sum_a.locked_note_count, 1);

    assert!(reg_a.unlock_note("a").is_ok());
    assert!(reg_a.remove_note("a").is_ok());
    assert_eq!(reg_a.summary().total_notes, 1);
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let mut bad_policy = ArticulationStackPolicy::default();
    bad_policy.staff_top_y_sp = bad_policy.staff_bottom_y_sp;
    let err = match ScoreArticulationRegistry::new(bad_policy) {
        Ok(_) => {
            assert!(false, "应当返回谱表边界错误");
            return;
        }
        Err(e) => e,
    };
    let msg = err.to_string();
    assert!(msg.contains("谱表上边界"));

    let mut req = base_request("   ", StemDirection::Up);
    req.marks = vec![ArticulationKind::Staccato];
    let err2 = match layout_note_articulations(&req, &ArticulationStackPolicy::default()) {
        Ok(_) => {
            assert!(false, "应当返回空标识错误");
            return;
        }
        Err(e) => e,
    };
    assert!(err2.to_string().contains("音符标识不能为空"));
}

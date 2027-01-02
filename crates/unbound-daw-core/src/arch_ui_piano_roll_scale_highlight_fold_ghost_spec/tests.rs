use std::collections::BTreeSet;

use super::{
    CollisionAvoidanceConfig, CollisionAvoidanceMode, DoubleClickJumpConfig, DoubleClickJumpPolicy,
    DoubleClickQuery, FocusJumpDecision, FoldConfig, FoldMode, FoldRowReason, GhostOpacityPolicy,
    GhostTrackDescriptor, HighlightColorToken, JumpRejectReason, MidiNoteEvent, ModifierKeys,
    PianoRollScaleFoldGhostEngine, PitchClass, RowHighlightRole, ScaleDefinition,
    ScaleFoldGhostError, ScaleHighlightConfig, ScaleMode, ScaleSnapBias, TrackRole, UsedPitchScope,
};

fn make_color(r: u8, g: u8, b: u8) -> HighlightColorToken {
    HighlightColorToken {
        r,
        g,
        b,
        alpha_permille: 1000,
    }
}

fn make_active_track(track_id: u64, name: &str) -> GhostTrackDescriptor {
    GhostTrackDescriptor {
        track_id,
        name: String::from(name),
        role: TrackRole::ActiveFocus,
        base_color: make_color(64, 180, 255),
        visible: true,
        read_only: false,
        priority: 0,
        opacity_override_permille: None,
    }
}

fn make_ghost_track(
    track_id: u64,
    name: &str,
    role: TrackRole,
    priority: u16,
) -> GhostTrackDescriptor {
    GhostTrackDescriptor {
        track_id,
        name: String::from(name),
        role,
        base_color: make_color(240, 140, 80),
        visible: true,
        read_only: true,
        priority,
        opacity_override_permille: None,
    }
}

fn make_note(
    note_id: u64,
    track_id: u64,
    midi_note: u8,
    start_tick: u64,
    duration_ticks: u64,
) -> MidiNoteEvent {
    MidiNoteEvent {
        note_id,
        track_id,
        midi_note,
        start_tick,
        duration_ticks,
        velocity: 100,
        channel: 0,
    }
}

#[test]
fn scale_mask_rotation_degrees_and_snapping() -> Result<(), ScaleFoldGhostError> {
    let d_major = ScaleDefinition::new(PitchClass::D, ScaleMode::MajorIonian)?;
    assert_eq!(d_major.interval_mask()?, 0x0AB5);
    assert!(d_major.contains_midi_note(62)?);
    assert!(d_major.contains_midi_note(66)?);
    assert!(d_major.contains_midi_note(69)?);
    assert!(!d_major.contains_midi_note(65)?);
    assert_eq!(d_major.degree_of_midi_note(62)?, Some(1));
    assert_eq!(d_major.degree_of_midi_note(69)?, Some(5));
    assert_eq!(d_major.degree_of_midi_note(65)?, None);

    assert_eq!(
        d_major.snap_midi_note(65, ScaleSnapBias::NearestPreferDown)?,
        64
    );
    assert_eq!(
        d_major.snap_midi_note(65, ScaleSnapBias::NearestPreferUp)?,
        66
    );
    assert_eq!(d_major.snap_midi_note(65, ScaleSnapBias::AlwaysDown)?, 64);
    assert_eq!(d_major.snap_midi_note(65, ScaleSnapBias::AlwaysUp)?, 66);

    let highlight_cfg = ScaleHighlightConfig::default();
    let root_style = highlight_cfg.classify_row(&d_major, 62)?;
    assert_eq!(root_style.role, RowHighlightRole::RootTone);
    assert_eq!(root_style.scale_degree, Some(1));
    assert!(!root_style.dimmed);

    let fifth_style = highlight_cfg.classify_row(&d_major, 69)?;
    assert_eq!(fifth_style.role, RowHighlightRole::ScaleFifth);
    assert_eq!(fifth_style.scale_degree, Some(5));

    let out_style = highlight_cfg.classify_row(&d_major, 65)?;
    assert_eq!(out_style.role, RowHighlightRole::OutOfScaleWhiteKey);
    assert!(out_style.dimmed);
    assert_eq!(
        out_style.background.alpha_permille,
        highlight_cfg.out_of_scale_dim_permille
    );

    let bad_custom = ScaleDefinition::new(PitchClass::C, ScaleMode::Custom(0x0002));
    assert!(matches!(
        bad_custom,
        Err(ScaleFoldGhostError::InvalidCustomScaleMask { mask: 0x0002 })
    ));
    Ok(())
}

#[test]
fn three_level_fold_modes_and_bidirectional_mapping() -> Result<(), ScaleFoldGhostError> {
    let scale = ScaleDefinition::new(PitchClass::C, ScaleMode::MajorPentatonic)?;
    let mut engine = PianoRollScaleFoldGhostEngine::new(make_active_track(1, "主旋律"), scale)?;
    engine.register_ghost_track(make_ghost_track(2, "贝斯轨", TrackRole::LinkedCompanion, 1))?;
    engine.upsert_note(make_note(101, 1, 60, 0, 480))?;
    engine.upsert_note(make_note(102, 1, 61, 480, 480))?;
    engine.upsert_note(make_note(201, 2, 67, 0, 960))?;

    let full_cfg = FoldConfig {
        mode: FoldMode::FullChromatic,
        min_midi_note: 60,
        max_midi_note: 71,
        row_height_px: 20,
        ..FoldConfig::default()
    };
    engine.set_fold_config(full_cfg)?;
    let full_map = engine.build_fold_map()?;
    assert_eq!(full_map.rows.len(), 12);
    assert_eq!(full_map.note_for_visual_row(0), Some(71));
    assert_eq!(full_map.note_for_visual_row(11), Some(60));
    assert_eq!(full_map.note_at_y_px(0), Some(71));
    assert_eq!(full_map.note_at_y_px(225), Some(60));
    assert_eq!(full_map.compression_ratio_permille(), 1000);

    let scale_cfg = FoldConfig {
        mode: FoldMode::ScaleOnly,
        min_midi_note: 60,
        max_midi_note: 71,
        include_out_of_scale_used_notes: true,
        row_height_px: 20,
        ..FoldConfig::default()
    };
    engine.set_fold_config(scale_cfg)?;
    let scale_map = engine.build_fold_map()?;
    assert_eq!(scale_map.rows.len(), 6);
    assert_eq!(scale_map.row_to_note, vec![69, 67, 64, 62, 61, 60]);
    let preserved_row = scale_map.visual_row_for_note(61);
    assert_eq!(preserved_row, Some(4));
    assert_eq!(scale_map.rows[4].reason, FoldRowReason::OutOfScalePreserved);
    assert_eq!(scale_map.step_visible_note(62, -1), Some(64));
    assert_eq!(scale_map.step_visible_note(62, 1), Some(61));

    let mut pinned = BTreeSet::new();
    pinned.insert(71);
    let used_cfg = FoldConfig {
        mode: FoldMode::UsedPitchesOnly,
        min_midi_note: 60,
        max_midi_note: 71,
        used_scope: UsedPitchScope::ActiveAndVisibleGhosts,
        pinned_pitches: pinned,
        row_height_px: 20,
        ..FoldConfig::default()
    };
    engine.set_fold_config(used_cfg)?;
    let used_map = engine.build_fold_map()?;
    assert_eq!(used_map.row_to_note, vec![71, 67, 61, 60]);
    assert_eq!(used_map.rows[0].reason, FoldRowReason::Pinned);
    assert_eq!(used_map.rows[1].reason, FoldRowReason::UsedByGhostTrack);
    assert_eq!(used_map.rows[2].reason, FoldRowReason::UsedByActiveTrack);
    assert_eq!(used_map.rows[3].reason, FoldRowReason::UsedByActiveTrack);
    Ok(())
}

#[test]
fn used_pitches_empty_fallback_prevents_empty_canvas() -> Result<(), ScaleFoldGhostError> {
    let scale = ScaleDefinition::new(PitchClass::C, ScaleMode::MajorPentatonic)?;
    let mut engine = PianoRollScaleFoldGhostEngine::new(make_active_track(1, "空白轨"), scale)?;
    engine.set_fold_config(FoldConfig {
        mode: FoldMode::UsedPitchesOnly,
        min_midi_note: 48,
        max_midi_note: 72,
        empty_fallback_to_center_octave: true,
        ..FoldConfig::default()
    })?;
    let map = engine.build_fold_map()?;
    assert_eq!(map.row_to_note, vec![69, 67, 64, 62, 60]);
    assert!(
        map.rows
            .iter()
            .all(|r| r.reason == FoldRowReason::EmptyFallback)
    );
    Ok(())
}

#[test]
fn ghost_opacity_layering_and_collision_avoidance_modes() -> Result<(), ScaleFoldGhostError> {
    let scale = ScaleDefinition::default();
    let mut engine = PianoRollScaleFoldGhostEngine::new(make_active_track(1, "主钢琴"), scale)?;
    engine.register_ghost_track(make_ghost_track(
        2,
        "伴奏弦乐",
        TrackRole::LinkedCompanion,
        1,
    ))?;
    engine.register_ghost_track(make_ghost_track(
        3,
        "和声合成器",
        TrackRole::BackgroundTrack,
        2,
    ))?;
    engine.set_fold_config(FoldConfig {
        mode: FoldMode::FullChromatic,
        min_midi_note: 60,
        max_midi_note: 64,
        row_height_px: 20,
        ..FoldConfig::default()
    })?;

    engine.upsert_note(make_note(10, 1, 60, 0, 480))?;
    engine.upsert_note(make_note(20, 2, 60, 0, 480))?;
    engine.upsert_note(make_note(30, 3, 60, 120, 360))?;

    let plan = engine.build_render_plan()?;
    assert_eq!(plan.summary.active_note_count, 1);
    assert_eq!(plan.summary.ghost_note_count, 2);
    assert_eq!(plan.summary.occluded_ghost_count, 2);
    assert_eq!(plan.summary.resolved_collision_count, 2);

    let rect_active = plan.note_rects.iter().find(|r| r.note_id == 10);
    let rect_g1 = plan.note_rects.iter().find(|r| r.note_id == 20);
    let rect_g2 = plan.note_rects.iter().find(|r| r.note_id == 30);
    assert!(rect_active.is_some());
    assert!(rect_g1.is_some());
    assert!(rect_g2.is_some());

    if let (Some(a), Some(g1), Some(g2)) = (rect_active, rect_g1, rect_g2) {
        assert!(!a.is_ghost && !a.read_only);
        assert!(g1.is_ghost && g1.read_only && g1.occluded_by_active);
        assert!(g2.is_ghost && g2.read_only && g2.occluded_by_active);
        assert!(a.z_index > g1.z_index);
        assert!(g1.z_index > g2.z_index);
        assert!(g1.opacity_permille > g2.opacity_permille);
        assert!(g1.y_top_px > a.y_top_px);
        assert!(g2.y_top_px > g1.y_top_px);
        assert!(g2.height_px < g1.height_px);
    }

    engine.set_collision_config(CollisionAvoidanceConfig {
        mode: CollisionAvoidanceMode::PeekEdgeStrip,
        peek_strip_px: 3,
        ..CollisionAvoidanceConfig::default()
    })?;
    let peek_plan = engine.build_render_plan()?;
    let peek_g1 = peek_plan.note_rects.iter().find(|r| r.note_id == 20);
    let peek_g2 = peek_plan.note_rects.iter().find(|r| r.note_id == 30);
    if let (Some(g1), Some(g2)) = (peek_g1, peek_g2) {
        assert_eq!(g1.height_px, 3);
        assert_eq!(g2.height_px, 3);
        assert_eq!(g2.y_top_px, g1.y_top_px + 3);
    }

    engine.set_collision_config(CollisionAvoidanceConfig {
        mode: CollisionAvoidanceMode::OutlineHaloOnly,
        ..CollisionAvoidanceConfig::default()
    })?;
    let halo_plan = engine.build_render_plan()?;
    let halo_g1 = halo_plan.note_rects.iter().find(|r| r.note_id == 20);
    assert!(halo_g1.is_some_and(|r| r.outline_only));

    let fp1 = engine.plan_fingerprint(&halo_plan);
    let fp2 = engine.plan_fingerprint(&engine.build_render_plan()?);
    assert!(fp1.starts_with("pr-sfg-v1:"));
    assert_eq!(fp1, fp2);
    Ok(())
}

#[test]
fn ghost_track_budget_truncates_by_role_and_priority() -> Result<(), ScaleFoldGhostError> {
    let mut engine = PianoRollScaleFoldGhostEngine::new(
        make_active_track(1, "主轨"),
        ScaleDefinition::default(),
    )?;
    engine.register_ghost_track(make_ghost_track(2, "联动轨", TrackRole::LinkedCompanion, 5))?;
    engine.register_ghost_track(make_ghost_track(
        3,
        "选中轨",
        TrackRole::SelectedReference,
        1,
    ))?;
    engine.register_ghost_track(make_ghost_track(4, "背景轨", TrackRole::BackgroundTrack, 0))?;
    engine.set_opacity_policy(GhostOpacityPolicy {
        max_visible_ghost_tracks: 2,
        ..GhostOpacityPolicy::default()
    })?;

    let plan = engine.build_render_plan()?;
    assert_eq!(plan.summary.visible_ghost_track_ids, vec![2, 3]);
    assert_eq!(plan.summary.dropped_ghost_track_ids, vec![4]);
    Ok(())
}

#[test]
fn double_click_focus_jump_policies_and_atomic_switch() -> Result<(), ScaleFoldGhostError> {
    let mut engine = PianoRollScaleFoldGhostEngine::new(
        make_active_track(1, "主旋律"),
        ScaleDefinition::default(),
    )?;
    engine.register_ghost_track(make_ghost_track(2, "吉他轨", TrackRole::LinkedCompanion, 1))?;
    engine.register_ghost_track(make_ghost_track(
        3,
        "弦乐轨",
        TrackRole::SelectedReference,
        2,
    ))?;
    engine.register_ghost_track(make_ghost_track(
        4,
        "静音参考",
        TrackRole::MutedReference,
        0,
    ))?;
    engine.set_fold_config(FoldConfig {
        mode: FoldMode::FullChromatic,
        min_midi_note: 60,
        max_midi_note: 64,
        row_height_px: 20,
        ..FoldConfig::default()
    })?;
    engine.set_collision_config(CollisionAvoidanceConfig {
        mode: CollisionAvoidanceMode::None,
        ..CollisionAvoidanceConfig::default()
    })?;

    engine.upsert_note(make_note(10, 1, 64, 0, 480))?;
    engine.upsert_note(make_note(20, 2, 62, 0, 480))?;
    engine.upsert_note(make_note(30, 3, 62, 0, 480))?;
    engine.upsert_note(make_note(40, 4, 60, 0, 480))?;

    let plan = engine.build_render_plan()?;
    let (y62, _) = match plan.fold_map.y_range_for_note(62) {
        Some(r) => r,
        None => (0, 0),
    };
    let (y60, _) = match plan.fold_map.y_range_for_note(60) {
        Some(r) => r,
        None => (0, 0),
    };

    let slow_click = DoubleClickQuery {
        tick: 100,
        y_px: y62 + 5,
        interval_ms: 500,
        modifiers: ModifierKeys::default(),
        cycle_step: 0,
    };
    assert_eq!(
        engine.evaluate_double_click(&slow_click)?,
        FocusJumpDecision::NoOp {
            reason: JumpRejectReason::IntervalTooLong
        }
    );

    let muted_click = DoubleClickQuery {
        tick: 100,
        y_px: y60 + 5,
        interval_ms: 200,
        modifiers: ModifierKeys::default(),
        cycle_step: 0,
    };
    assert_eq!(
        engine.evaluate_double_click(&muted_click)?,
        FocusJumpDecision::NoOp {
            reason: JumpRejectReason::TargetTrackMuted
        }
    );

    engine.set_double_click_config(DoubleClickJumpConfig {
        policy: DoubleClickJumpPolicy::JumpWithModifierOnly,
        ..DoubleClickJumpConfig::default()
    })?;
    let no_mod_click = DoubleClickQuery {
        tick: 100,
        y_px: y62 + 5,
        interval_ms: 200,
        modifiers: ModifierKeys::default(),
        cycle_step: 0,
    };
    assert_eq!(
        engine.evaluate_double_click(&no_mod_click)?,
        FocusJumpDecision::NoOp {
            reason: JumpRejectReason::ModifierRequired
        }
    );

    engine.set_double_click_config(DoubleClickJumpConfig {
        policy: DoubleClickJumpPolicy::CycleOverlappingGhosts,
        ..DoubleClickJumpConfig::default()
    })?;
    let cycle_second = DoubleClickQuery {
        tick: 100,
        y_px: y62 + 5,
        interval_ms: 220,
        modifiers: ModifierKeys::default(),
        cycle_step: 1,
    };
    let decision = engine.handle_double_click_and_switch(&cycle_second)?;
    assert_eq!(
        decision,
        FocusJumpDecision::SwitchFocusTrack {
            from_track_id: 1,
            to_track_id: 3,
            hit_note_id: 30,
            anchor_midi_note: 62,
            candidate_track_ids: vec![2, 3],
            preserve_fold_mode: true,
        }
    );
    assert_eq!(engine.active_track_id, 3);
    assert_eq!(engine.last_anchor_midi_note, Some(62));
    assert!(engine.tracks.get(&1).is_some_and(|t| t.read_only));
    assert!(engine.tracks.get(&3).is_some_and(|t| !t.read_only));
    Ok(())
}

#[test]
fn double_click_occluded_guard_and_chinese_errors() -> Result<(), ScaleFoldGhostError> {
    let mut engine = PianoRollScaleFoldGhostEngine::new(
        make_active_track(1, "主轨"),
        ScaleDefinition::default(),
    )?;
    engine.register_ghost_track(make_ghost_track(2, "伴奏轨", TrackRole::LinkedCompanion, 1))?;
    engine.set_fold_config(FoldConfig {
        mode: FoldMode::FullChromatic,
        min_midi_note: 60,
        max_midi_note: 62,
        row_height_px: 20,
        ..FoldConfig::default()
    })?;
    engine.set_collision_config(CollisionAvoidanceConfig {
        mode: CollisionAvoidanceMode::None,
        ..CollisionAvoidanceConfig::default()
    })?;
    engine.upsert_note(make_note(10, 1, 60, 0, 480))?;
    engine.upsert_note(make_note(20, 2, 60, 0, 480))?;
    engine.set_double_click_config(DoubleClickJumpConfig {
        policy: DoubleClickJumpPolicy::JumpIfUnoccludedOnly,
        ..DoubleClickJumpConfig::default()
    })?;

    let plan = engine.build_render_plan()?;
    let (y60, _) = match plan.fold_map.y_range_for_note(60) {
        Some(r) => r,
        None => (0, 0),
    };
    let occluded_query = DoubleClickQuery {
        tick: 120,
        y_px: y60 + 5,
        interval_ms: 180,
        modifiers: ModifierKeys::default(),
        cycle_step: 0,
    };
    assert_eq!(
        engine.evaluate_double_click(&occluded_query)?,
        FocusJumpDecision::NoOp {
            reason: JumpRejectReason::OccludedByActiveNote
        }
    );

    let err_note = engine.upsert_note(make_note(99, 1, 128, 0, 120));
    let msg_note = match err_note {
        Err(e) => e.to_string(),
        Ok(_) => String::new(),
    };
    assert!(msg_note.contains("MIDI 音高编号越界"));

    let err_track = engine.remove_ghost_track(1);
    let msg_track = match err_track {
        Err(e) => e.to_string(),
        Ok(_) => String::new(),
    };
    assert!(msg_track.contains("无法移除当前焦点轨道"));

    let err_read_only = engine.register_ghost_track(GhostTrackDescriptor {
        track_id: 9,
        name: String::from("非法可写幽灵轨"),
        role: TrackRole::BackgroundTrack,
        base_color: make_color(100, 100, 100),
        visible: true,
        read_only: false,
        priority: 3,
        opacity_override_permille: None,
    });
    let msg_ro = match err_read_only {
        Err(e) => e.to_string(),
        Ok(_) => String::new(),
    };
    assert!(msg_ro.contains("必须保持只读状态"));
    Ok(())
}

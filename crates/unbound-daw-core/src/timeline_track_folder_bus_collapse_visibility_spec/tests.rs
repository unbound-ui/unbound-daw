use super::{
    AuditSeverity, CollapseState, FolderBusError, FolderBusWorkspace, HierarchyPolicy,
    LinkAttribute, LinkConflictPolicy, LinkGroupId, LinkGroupSpec, LinkPropagationScope,
    LinkedEditCommand, PresetId, RemoveFolderStrategy, TrackColorTag, TrackFlags, TrackId,
    TrackKind, TrackNode, VisibilityFilterRule, VisibilityMode, VisibilityPreset,
};

fn build_demo_workspace() -> Result<FolderBusWorkspace, FolderBusError> {
    let mut ws = FolderBusWorkspace::new(HierarchyPolicy::standard())?;
    let drums = TrackNode::new(TrackId(1), "鼓组编组", TrackKind::FolderBus)?;
    ws.add_track(drums)?;

    let mut kicks_folder = TrackNode::new(TrackId(2), "底鼓子组", TrackKind::FolderBus)?;
    kicks_folder.parent_folder = Some(TrackId(1));
    ws.add_track(kicks_folder)?;

    let mut kick_in = TrackNode::new(TrackId(3), "底鼓内麦", TrackKind::Audio)?;
    kick_in.parent_folder = Some(TrackId(2));
    kick_in.clip_count = 4;
    kick_in.automation_lane_count = 1;
    kick_in.tags.insert("drum".to_string());
    kick_in.tags.insert("low_end".to_string());
    ws.add_track(kick_in)?;

    let mut kick_out = TrackNode::new(TrackId(4), "底鼓外麦", TrackKind::Audio)?;
    kick_out.parent_folder = Some(TrackId(2));
    kick_out.clip_count = 4;
    kick_out.tags.insert("drum".to_string());
    ws.add_track(kick_out)?;

    let mut snare = TrackNode::new(TrackId(5), "军鼓", TrackKind::Audio)?;
    snare.parent_folder = Some(TrackId(1));
    snare.clip_count = 6;
    snare.tags.insert("drum".to_string());
    ws.add_track(snare)?;

    let mut vocal = TrackNode::new(TrackId(6), "主唱", TrackKind::Audio)?;
    vocal.clip_count = 8;
    vocal.tags.insert("vocal".to_string());
    ws.add_track(vocal)?;

    let master = TrackNode::new(TrackId(99), "主控总线", TrackKind::Master)?;
    ws.add_track(master)?;
    Ok(ws)
}

#[test]
fn test_hierarchy_cycle_depth_and_master_protection() -> Result<(), FolderBusError> {
    let mut policy = HierarchyPolicy::standard();
    policy.max_nesting_depth = 2;
    let mut ws = FolderBusWorkspace::new(policy)?;

    ws.add_track(TrackNode::new(TrackId(10), "根编组", TrackKind::FolderBus)?)?;
    let mut mid = TrackNode::new(TrackId(11), "中层编组", TrackKind::FolderBus)?;
    mid.parent_folder = Some(TrackId(10));
    ws.add_track(mid)?;

    let mut leaf = TrackNode::new(TrackId(12), "底层编组", TrackKind::FolderBus)?;
    leaf.parent_folder = Some(TrackId(11));
    ws.add_track(leaf)?;

    let mut too_deep = TrackNode::new(TrackId(13), "超深编组", TrackKind::FolderBus)?;
    too_deep.parent_folder = Some(TrackId(12));
    let depth_err = ws.add_track(too_deep);
    assert!(matches!(
        depth_err,
        Err(FolderBusError::MaxDepthExceeded(_))
    ));

    let cycle_err = ws.move_track(TrackId(10), Some(TrackId(11)), 0);
    assert!(matches!(cycle_err, Err(FolderBusError::CycleDetected(_))));

    let mut master = TrackNode::new(TrackId(100), "主控", TrackKind::Master)?;
    master.parent_folder = Some(TrackId(10));
    let master_err = ws.add_track(master);
    assert!(matches!(
        master_err,
        Err(FolderBusError::ConstraintViolation(_))
    ));

    let self_err = ws.move_track(TrackId(10), Some(TrackId(10)), 0);
    assert!(matches!(self_err, Err(FolderBusError::CycleDetected(_))));
    Ok(())
}

#[test]
fn test_nested_collapse_summary_and_reveal() -> Result<(), FolderBusError> {
    let mut ws = build_demo_workspace()?;
    let rows_expanded = ws.flatten_visible_order();
    assert_eq!(rows_expanded.len(), 7);
    assert_eq!(rows_expanded[2].id, TrackId(3));
    assert_eq!(rows_expanded[2].indent_level, 2);

    let state = ws.toggle_folder_collapse(TrackId(1))?;
    assert_eq!(state, CollapseState::CollapsedSummary);
    let rows_collapsed = ws.flatten_visible_order();
    assert_eq!(rows_collapsed.len(), 3);
    assert!(rows_collapsed[0].is_folder_summary);
    assert_eq!(rows_collapsed[0].hidden_descendant_count, 4);

    let metrics = ws.folder_summary_metrics(TrackId(1))?;
    assert_eq!(metrics.total_descendants, 4);
    assert_eq!(metrics.visible_descendants, 0);
    assert_eq!(metrics.hidden_descendants, 4);
    assert_eq!(metrics.clip_count, 14);
    assert_eq!(metrics.automation_lane_count, 1);
    assert!(metrics.height_saved_px > 0);

    let expanded = ws.reveal_track(TrackId(3))?;
    assert!(expanded.contains(&TrackId(1)));
    assert_eq!(
        ws.effective_visibility_mode(TrackId(3))?,
        VisibilityMode::Visible
    );

    ws.undo_visibility()?;
    assert_eq!(
        ws.effective_visibility_mode(TrackId(3))?,
        VisibilityMode::FoldedByAncestor
    );
    Ok(())
}

#[test]
fn test_collapse_to_depth_and_expand_all() -> Result<(), FolderBusError> {
    let mut ws = build_demo_workspace()?;
    ws.collapse_to_depth(1);
    assert_eq!(
        ws.effective_visibility_mode(TrackId(5))?,
        VisibilityMode::Visible
    );
    assert_eq!(
        ws.effective_visibility_mode(TrackId(3))?,
        VisibilityMode::FoldedByAncestor
    );

    ws.expand_all_folders();
    assert_eq!(ws.flatten_visible_order().len(), 7);
    Ok(())
}

#[test]
fn test_remove_folder_strategies() -> Result<(), FolderBusError> {
    let mut ws = build_demo_workspace()?;
    let reject = ws.remove_track(TrackId(2), RemoveFolderStrategy::RejectIfNonEmpty);
    assert!(matches!(reject, Err(FolderBusError::StateConflict(_))));

    let promoted = ws.remove_track(TrackId(2), RemoveFolderStrategy::PromoteChildren)?;
    assert_eq!(promoted.len(), 1);
    assert_eq!(
        ws.tracks.get(&TrackId(3)).and_then(|n| n.parent_folder),
        Some(TrackId(1))
    );

    let cascaded = ws.remove_track(TrackId(1), RemoveFolderStrategy::CascadeRemove)?;
    assert!(cascaded.contains(&TrackId(1)));
    assert!(cascaded.contains(&TrackId(3)));
    assert!(cascaded.contains(&TrackId(4)));
    assert!(cascaded.contains(&TrackId(5)));
    assert_eq!(ws.tracks.len(), 2);
    Ok(())
}

#[test]
fn test_visibility_presets_filter_and_diff() -> Result<(), FolderBusError> {
    let mut ws = build_demo_workspace()?;
    let p_all = ws.capture_current_preset(PresetId(1), "全部轨道", "显示所有轨道")?;
    ws.save_preset(p_all)?;

    let mut p_drums = VisibilityPreset::new(PresetId(2), "仅鼓组", "按标签筛选鼓组并保留父级")?;
    let mut rule = VisibilityFilterRule::match_all();
    rule.required_tags.insert("drum".to_string());
    p_drums.filter_rule = Some(rule);
    p_drums.show_parent_context_for_matches = true;
    p_drums.pinned_tracks.insert(TrackId(99));
    p_drums
        .folder_collapse_overrides
        .insert(TrackId(2), CollapseState::CollapsedCompact);
    ws.save_preset(p_drums)?;

    let diff = ws.apply_preset(PresetId(2))?;
    assert!(diff.newly_hidden.contains(&TrackId(6)));
    assert!(diff.newly_hidden.contains(&TrackId(99)));
    assert!(diff.pin_added.contains(&TrackId(99)));
    assert_eq!(
        ws.effective_visibility_mode(TrackId(1))?,
        VisibilityMode::Visible
    );
    assert_eq!(
        ws.effective_visibility_mode(TrackId(3))?,
        VisibilityMode::FoldedByAncestor
    );
    assert_eq!(
        ws.effective_visibility_mode(TrackId(6))?,
        VisibilityMode::Hidden
    );

    let preset_diff = ws.diff_presets(PresetId(1), PresetId(2))?;
    assert!(!preset_diff.is_empty());
    assert!(preset_diff.collapse_changed.contains_key(&TrackId(2)));

    ws.undo_visibility()?;
    assert_eq!(
        ws.effective_visibility_mode(TrackId(6))?,
        VisibilityMode::Visible
    );
    Ok(())
}

#[test]
fn test_linked_editing_group_and_lock_policies() -> Result<(), FolderBusError> {
    let mut ws = build_demo_workspace()?;
    let mut group = LinkGroupSpec::new(
        LinkGroupId(1),
        "底鼓联动组",
        LinkConflictPolicy::PartialApplySkipLocked,
    )?;
    group.members.insert(TrackId(3));
    group.members.insert(TrackId(4));
    group.linked_attributes.insert(LinkAttribute::Mute);
    group.linked_attributes.insert(LinkAttribute::Color);
    ws.register_link_group(group)?;

    if let Some(kick_out) = ws.tracks.get_mut(&TrackId(4)) {
        kick_out.flags.locked = true;
    }

    let plan_block = ws.plan_linked_edit(
        TrackId(3),
        LinkedEditCommand::SetMute(true),
        LinkPropagationScope::LinkGroupPeers,
        LinkConflictPolicy::MemberLockedBlocksGroup,
    )?;
    assert!(plan_block.blocked_by_lock.contains(&TrackId(4)));
    let block_res = ws.execute_linked_edit(&plan_block);
    assert!(matches!(block_res, Err(FolderBusError::StateConflict(_))));

    let plan_skip = ws.plan_linked_edit(
        TrackId(3),
        LinkedEditCommand::SetMute(true),
        LinkPropagationScope::LinkGroupPeers,
        LinkConflictPolicy::PartialApplySkipLocked,
    )?;
    let outcome_skip = ws.execute_linked_edit(&plan_skip)?;
    assert!(outcome_skip.applied_tracks.contains(&TrackId(3)));
    assert!(outcome_skip.skipped_tracks.contains_key(&TrackId(4)));

    let plan_override = ws.plan_linked_edit(
        TrackId(3),
        LinkedEditCommand::SetColor(TrackColorTag::Amber),
        LinkPropagationScope::LinkGroupPeers,
        LinkConflictPolicy::GroupOverridesMember,
    )?;
    let outcome_override = ws.execute_linked_edit(&plan_override)?;
    assert_eq!(outcome_override.applied_tracks.len(), 2);
    assert_eq!(
        ws.tracks.get(&TrackId(4)).map(|n| n.color),
        Some(TrackColorTag::Amber)
    );
    Ok(())
}

#[test]
fn test_linked_collapse_skips_non_folder_tracks() -> Result<(), FolderBusError> {
    let mut ws = build_demo_workspace()?;
    let plan = ws.plan_linked_edit(
        TrackId(1),
        LinkedEditCommand::SetCollapsed(CollapseState::CollapsedCompact),
        LinkPropagationScope::FolderAndDescendants,
        LinkConflictPolicy::GroupOverridesMember,
    )?;
    let outcome = ws.execute_linked_edit(&plan)?;
    assert!(outcome.applied_tracks.contains(&TrackId(1)));
    assert!(outcome.applied_tracks.contains(&TrackId(2)));
    assert!(outcome.skipped_tracks.contains_key(&TrackId(3)));
    assert!(outcome.skipped_tracks.contains_key(&TrackId(5)));
    Ok(())
}

#[test]
fn test_audit_flags_hidden_armed_and_soloed_tracks() -> Result<(), FolderBusError> {
    let mut ws = build_demo_workspace()?;
    if let Some(kick_in) = ws.tracks.get_mut(&TrackId(3)) {
        kick_in.flags.record_armed = true;
        kick_in.flags.soloed = true;
    }
    ws.set_folder_collapse(TrackId(1), CollapseState::CollapsedSummary)?;

    let report = ws.audit_hierarchy();
    assert!(!report.has_errors());
    assert!(report.warning_count() >= 2);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "HIDDEN_ARMED_TRACK" && f.severity == AuditSeverity::Warning)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "HIDDEN_SOLOED_TRACK" && f.severity == AuditSeverity::Warning)
    );
    Ok(())
}

#[test]
fn test_snapshot_codec_roundtrip_and_tamper_detection() -> Result<(), FolderBusError> {
    let mut ws = build_demo_workspace()?;
    if let Some(vocal) = ws.tracks.get_mut(&TrackId(6)) {
        vocal.name = "主唱|和声,100%".to_string();
        vocal.tags.insert("lead,dry".to_string());
    }
    ws.hidden_tracks.insert(TrackId(4));
    ws.set_folder_collapse(TrackId(1), CollapseState::CollapsedSummary)?;

    let encoded = ws.encode_snapshot_text();
    let decoded = FolderBusWorkspace::decode_snapshot_text(&encoded)?;
    assert_eq!(ws.compute_checksum(), decoded.compute_checksum());
    assert_eq!(
        decoded.tracks.get(&TrackId(6)).map(|n| n.name.as_str()),
        Some("主唱|和声,100%")
    );
    assert!(decoded.hidden_tracks.contains(&TrackId(4)));

    let tampered = encoded.replace("鼓组编组", "篡改编组");
    let err = FolderBusWorkspace::decode_snapshot_text(&tampered);
    assert!(matches!(err, Err(FolderBusError::ChecksumMismatch(_))));
    Ok(())
}

#[test]
fn test_track_flags_bit_codec_and_error_language() -> Result<(), FolderBusError> {
    let mut flags = TrackFlags::clear();
    flags.muted = true;
    flags.record_armed = true;
    flags.pinned = true;
    let bits = flags.encode_bits();
    let roundtrip = TrackFlags::decode_bits(bits)?;
    assert_eq!(flags, roundtrip);

    let bad = TrackFlags::decode_bits(0x8000);
    assert!(matches!(bad, Err(FolderBusError::CodecError(_))));
    if let Err(err) = bad {
        let msg = err.to_string();
        assert!(msg.contains("编解码失败"));
    }
    Ok(())
}

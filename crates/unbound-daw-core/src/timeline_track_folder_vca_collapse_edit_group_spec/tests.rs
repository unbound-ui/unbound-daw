use std::collections::BTreeSet;

use super::{
    ClipId, EditGroupCapabilities, EditGroupId, EditGroupMemberScope, EditGroupSpec,
    FolderCollapseState, FolderVcaEditSpecConfig, FolderVcaEditSpecError, MuteOrigin,
    RecordArmCascadePolicy, RecordArmOrigin, SoloModePolicy, SoloOrigin, TickSpan, TimelineClip,
    TrackFolderVcaCollapseEngine, TrackNodeCreateRequest, TrackNodeId, TrackNodeKind, VcaGroupId,
    VcaGroupSpec, VcaLinkBehavior,
};

fn make_node(
    id: u64,
    name: &str,
    kind: TrackNodeKind,
    parent: Option<u64>,
) -> TrackNodeCreateRequest {
    TrackNodeCreateRequest {
        id: TrackNodeId(id),
        name: String::from(name),
        kind,
        parent: parent.map(TrackNodeId),
        base_gain_centidb: 0,
        solo_safe: false,
        locked: false,
        color_index: (id % 16) as u16,
    }
}

fn make_clip(id: u64, track: u64, start: u64, length: u64, name: &str) -> TimelineClip {
    TimelineClip {
        id: ClipId(id),
        track_id: TrackNodeId(track),
        span: TickSpan { start, length },
        source_offset: 0,
        name: String::from(name),
        muted: false,
        locked: false,
        fade_in_ticks: 10,
        fade_out_ticks: 10,
    }
}

fn build_drum_studio_engine() -> Result<TrackFolderVcaCollapseEngine, FolderVcaEditSpecError> {
    let mut engine = TrackFolderVcaCollapseEngine::new(FolderVcaEditSpecConfig::default())?;
    engine.add_node(make_node(1, "鼓组总母线", TrackNodeKind::BusFolder, None))?;
    engine.add_node(make_node(2, "军鼓子夹", TrackNodeKind::Folder, Some(1)))?;
    engine.add_node(make_node(3, "底鼓", TrackNodeKind::Audio, Some(1)))?;
    engine.add_node(make_node(4, "军鼓上麦", TrackNodeKind::Audio, Some(2)))?;
    engine.add_node(make_node(5, "军鼓下麦", TrackNodeKind::Audio, Some(2)))?;
    engine.add_node(make_node(6, "贝斯文件夹", TrackNodeKind::BusFolder, None))?;
    engine.add_node(make_node(7, "电贝斯DI", TrackNodeKind::Audio, Some(6)))?;
    engine.add_node(make_node(8, "合成贝斯", TrackNodeKind::Instrument, Some(6)))?;
    engine.add_node(TrackNodeCreateRequest {
        id: TrackNodeId(9),
        name: String::from("混响返回"),
        kind: TrackNodeKind::Audio,
        parent: None,
        base_gain_centidb: -300,
        solo_safe: true,
        locked: false,
        color_index: 9,
    })?;
    engine.add_node(make_node(10, "节奏组VCA", TrackNodeKind::VcaMaster, None))?;
    engine.add_node(make_node(11, "全曲总VCA", TrackNodeKind::VcaMaster, None))?;

    engine.add_clip(make_clip(101, 3, 100, 400, "底鼓段A"))?;
    engine.add_clip(make_clip(102, 4, 100, 400, "军鼓上段A"))?;
    engine.add_clip(make_clip(103, 5, 100, 400, "军鼓下段A"))?;
    engine.add_clip(make_clip(104, 7, 100, 400, "贝斯DI段A"))?;
    engine.add_clip(make_clip(105, 8, 600, 300, "合成贝斯段B"))?;
    Ok(engine)
}

#[test]
fn hierarchy_nesting_reparent_cycle_guard_and_recursive_removal() {
    let mut cfg = FolderVcaEditSpecConfig::default();
    cfg.max_nesting_depth = 3;
    let Ok(mut engine) = TrackFolderVcaCollapseEngine::new(cfg) else {
        assert!(false);
        return;
    };
    assert!(
        engine
            .add_node(make_node(1, "根夹", TrackNodeKind::BusFolder, None))
            .is_ok()
    );
    assert!(
        engine
            .add_node(make_node(2, "二层夹", TrackNodeKind::Folder, Some(1)))
            .is_ok()
    );
    assert!(
        engine
            .add_node(make_node(3, "三层夹", TrackNodeKind::Folder, Some(2)))
            .is_ok()
    );
    assert!(
        engine
            .add_node(make_node(4, "四层叶轨", TrackNodeKind::Audio, Some(3)))
            .is_ok()
    );

    let depth_err = engine.add_node(make_node(5, "超限夹", TrackNodeKind::Folder, Some(3)));
    assert!(depth_err.is_ok());
    let overflow_err = engine.add_node(make_node(6, "越界轨", TrackNodeKind::Audio, Some(5)));
    assert_eq!(
        overflow_err,
        Err(FolderVcaEditSpecError::MaxNestingDepthExceeded {
            node: TrackNodeId(6),
            depth: 4,
            limit: 3,
        })
    );

    assert_eq!(
        engine.reparent_node(TrackNodeId(1), Some(TrackNodeId(1))),
        Err(FolderVcaEditSpecError::SelfParentingForbidden(TrackNodeId(
            1
        )))
    );
    assert_eq!(
        engine.reparent_node(TrackNodeId(1), Some(TrackNodeId(3))),
        Err(FolderVcaEditSpecError::CycleDetected {
            child: TrackNodeId(1),
            ancestor: TrackNodeId(3),
        })
    );
    assert_eq!(
        engine.reparent_node(TrackNodeId(2), Some(TrackNodeId(4))),
        Err(FolderVcaEditSpecError::ParentNotFolder(TrackNodeId(4)))
    );

    assert_eq!(
        engine.remove_node(TrackNodeId(2), false),
        Err(FolderVcaEditSpecError::NonEmptyFolderRemovalForbidden(
            TrackNodeId(2)
        ))
    );
    assert!(
        engine
            .add_clip(make_clip(901, 4, 0, 200, "深层片段"))
            .is_ok()
    );
    let Ok(removed) = engine.remove_node(TrackNodeId(2), true) else {
        assert!(false);
        return;
    };
    assert!(removed.contains(&TrackNodeId(2)));
    assert!(removed.contains(&TrackNodeId(3)));
    assert!(removed.contains(&TrackNodeId(4)));
    assert!(removed.contains(&TrackNodeId(5)));
    assert!(engine.clip(ClipId(901)).is_none());
    assert!(engine.validate_tree_invariants().is_ok());
}

#[test]
fn collapse_visibility_snapshot_and_overview_projection_hit_test() {
    let Ok(mut engine) = build_drum_studio_engine() else {
        assert!(false);
        return;
    };
    let mut group_members = BTreeSet::new();
    group_members.insert(TrackNodeId(1));
    group_members.insert(TrackNodeId(6));
    assert!(
        engine
            .add_edit_group(EditGroupSpec {
                id: EditGroupId(10),
                name: String::from("鼓贝斯联动组"),
                members: group_members,
                capabilities: EditGroupCapabilities::default(),
                scope: EditGroupMemberScope::PhaseLockedSelection,
                strict_lock_enforcement: false,
            })
            .is_ok()
    );

    let snap_before = engine.capture_collapse_snapshot();
    let Ok(updated) = engine.set_collapse_state(TrackNodeId(1), FolderCollapseState::Collapsed)
    else {
        assert!(false);
        return;
    };
    assert!(updated.contains(&TrackNodeId(1)));
    assert!(updated.contains(&TrackNodeId(6)));

    assert_eq!(engine.is_node_visible(TrackNodeId(4)), Ok(false));
    assert_eq!(engine.is_node_visible(TrackNodeId(7)), Ok(false));
    assert_eq!(engine.is_node_visible(TrackNodeId(9)), Ok(true));

    let Ok(rows) = engine.visible_track_rows() else {
        assert!(false);
        return;
    };
    assert_eq!(rows.len(), 5);
    assert!(rows[0].shows_overview_lane);
    assert_eq!(rows[0].hidden_descendant_count, 4);

    let Ok(proj) = engine.project_folder_overview(TrackNodeId(1)) else {
        assert!(false);
        return;
    };
    assert_eq!(proj.descendant_leaf_count, 3);
    assert_eq!(proj.total_clip_count, 3);
    assert_eq!(proj.blocks.len(), 1);
    assert_eq!(
        proj.blocks[0].span,
        TickSpan {
            start: 100,
            length: 400
        }
    );
    assert_eq!(proj.blocks[0].clip_count, 3);

    let Ok(hit_inside) = engine.hit_test_folder_overview_tick(TrackNodeId(1), 250) else {
        assert!(false);
        return;
    };
    assert!(hit_inside.is_some());
    let Ok(hit_outside) = engine.hit_test_folder_overview_tick(TrackNodeId(1), 500) else {
        assert!(false);
        return;
    };
    assert!(hit_outside.is_none());

    let Ok(expanded) = engine.expand_ancestors_for_node(TrackNodeId(4)) else {
        assert!(false);
        return;
    };
    assert!(expanded.contains(&TrackNodeId(1)));
    assert_eq!(engine.is_node_visible(TrackNodeId(4)), Ok(true));

    assert!(engine.collapse_all_folders() >= 2);
    assert_eq!(engine.collapse_folders_beyond_depth(1), Ok(2));
    let restore = engine.apply_collapse_snapshot(&snap_before);
    assert!(restore.restored_count >= 4);
    assert_eq!(restore.skipped_missing_count, 0);
    assert_eq!(engine.is_node_visible(TrackNodeId(4)), Ok(true));
}

#[test]
fn collapsed_folder_linked_split_move_cut_trim_and_lock_guards() {
    let Ok(mut engine) = build_drum_studio_engine() else {
        assert!(false);
        return;
    };
    let mut members = BTreeSet::new();
    members.insert(TrackNodeId(1));
    members.insert(TrackNodeId(6));
    assert!(
        engine
            .add_edit_group(EditGroupSpec {
                id: EditGroupId(1),
                name: String::from("节奏联动"),
                members,
                capabilities: EditGroupCapabilities::default(),
                scope: EditGroupMemberScope::PhaseLockedSelection,
                strict_lock_enforcement: false,
            })
            .is_ok()
    );

    assert_eq!(
        engine.split_collapsed_folder_at_tick(TrackNodeId(1), 300),
        Err(FolderVcaEditSpecError::FolderNotCollapsedForOverviewEdit(
            TrackNodeId(1)
        ))
    );

    assert!(
        engine
            .set_collapse_state(TrackNodeId(1), FolderCollapseState::Collapsed)
            .is_ok()
    );
    assert!(engine.set_node_locked(TrackNodeId(5), true).is_ok());

    let Ok(split_res) = engine.split_collapsed_folder_at_tick(TrackNodeId(1), 300) else {
        assert!(false);
        return;
    };
    assert!(split_res.triggered_edit_groups.contains(&EditGroupId(1)));
    assert!(split_res.skipped_locked_tracks.contains(&TrackNodeId(5)));
    assert_eq!(split_res.split_pairs.len(), 3);
    assert!(split_res.modified_clips.contains(&ClipId(101)));
    assert!(split_res.modified_clips.contains(&ClipId(102)));
    assert!(split_res.modified_clips.contains(&ClipId(104)));
    assert!(!split_res.modified_clips.contains(&ClipId(103)));

    if let Some(left) = engine.clip(ClipId(101)) {
        assert_eq!(
            left.span,
            TickSpan {
                start: 100,
                length: 200
            }
        );
        assert_eq!(left.fade_out_ticks, 0);
    } else {
        assert!(false);
    }
    let right_id = split_res.split_pairs[0].right_clip;
    if let Some(right) = engine.clip(right_id) {
        assert_eq!(
            right.span,
            TickSpan {
                start: 300,
                length: 200
            }
        );
        assert_eq!(right.source_offset, 200);
        assert_eq!(right.fade_in_ticks, 0);
    } else {
        assert!(false);
    }

    let underflow = engine.move_collapsed_folder_overview_range(TrackNodeId(1), 100, 300, -150);
    assert!(matches!(
        underflow,
        Err(FolderVcaEditSpecError::MoveUnderflow { .. })
    ));
    if let Some(unchanged) = engine.clip(ClipId(101)) {
        assert_eq!(unchanged.span.start, 100);
    } else {
        assert!(false);
    }

    let Ok(move_res) = engine.move_collapsed_folder_overview_range(TrackNodeId(1), 100, 250, 50)
    else {
        assert!(false);
        return;
    };
    assert_eq!(move_res.modified_clips.len(), 3);
    if let Some(moved) = engine.clip(ClipId(101)) {
        assert_eq!(moved.span.start, 150);
    } else {
        assert!(false);
    }

    let Ok(cut_res) = engine.cut_collapsed_folder_overview_range(TrackNodeId(1), 350, 450, true)
    else {
        assert!(false);
        return;
    };
    assert!(!cut_res.created_clips.is_empty());
    if let Some(shifted_b) = engine.clip(ClipId(105)) {
        assert_eq!(shifted_b.span.start, 500);
    } else {
        assert!(false);
    }

    let Ok(trim_res) = engine.trim_collapsed_folder_right_edge(TrackNodeId(1), 650) else {
        assert!(false);
        return;
    };
    assert!(trim_res.modified_clips.contains(&ClipId(105)));
    if let Some(trimmed) = engine.clip(ClipId(105)) {
        assert_eq!(trimmed.span.end(), 650);
    } else {
        assert!(false);
    }
}

#[test]
fn strict_lock_rejection_and_suspended_edit_group_isolation() {
    let Ok(mut engine) = build_drum_studio_engine() else {
        assert!(false);
        return;
    };
    let mut members = BTreeSet::new();
    members.insert(TrackNodeId(1));
    members.insert(TrackNodeId(6));
    assert!(
        engine
            .add_edit_group(EditGroupSpec {
                id: EditGroupId(2),
                name: String::from("严格锁定组"),
                members,
                capabilities: EditGroupCapabilities::default(),
                scope: EditGroupMemberScope::PhaseLockedSelection,
                strict_lock_enforcement: true,
            })
            .is_ok()
    );
    assert!(
        engine
            .set_collapse_state(TrackNodeId(1), FolderCollapseState::Collapsed)
            .is_ok()
    );
    assert!(engine.set_node_locked(TrackNodeId(7), true).is_ok());

    let strict_err = engine.split_collapsed_folder_at_tick(TrackNodeId(1), 250);
    assert_eq!(
        strict_err,
        Err(FolderVcaEditSpecError::NodeLockedForEditing(TrackNodeId(7)))
    );

    assert!(
        engine
            .set_edit_group_suspended(EditGroupId(2), true)
            .is_ok()
    );
    let Ok(res) = engine.split_collapsed_folder_at_tick(TrackNodeId(1), 250) else {
        assert!(false);
        return;
    };
    assert!(res.triggered_edit_groups.is_empty());
    assert!(!res.target_leaf_tracks.contains(&TrackNodeId(7)));
    assert_eq!(res.split_pairs.len(), 3);
}

#[test]
fn mute_solo_record_arm_vca_cascade_and_solo_safe_rules() {
    let Ok(mut engine) = build_drum_studio_engine() else {
        assert!(false);
        return;
    };
    let mut vca_rhythm_members = BTreeSet::new();
    vca_rhythm_members.insert(TrackNodeId(1));
    vca_rhythm_members.insert(TrackNodeId(7));
    assert!(
        engine
            .add_vca_group(VcaGroupSpec {
                id: VcaGroupId(1),
                name: String::from("节奏VCA控制"),
                master_node: TrackNodeId(10),
                members: vca_rhythm_members,
                gain_offset_centidb: -250,
                behavior: VcaLinkBehavior::GainAndMuteSolo,
                active: true,
            })
            .is_ok()
    );
    let mut vca_master_members = BTreeSet::new();
    vca_master_members.insert(TrackNodeId(10));
    vca_master_members.insert(TrackNodeId(6));
    assert!(
        engine
            .add_vca_group(VcaGroupSpec {
                id: VcaGroupId(2),
                name: String::from("全曲总VCA控制"),
                master_node: TrackNodeId(11),
                members: vca_master_members,
                gain_offset_centidb: -150,
                behavior: VcaLinkBehavior::GainAndMuteOnly,
                active: true,
            })
            .is_ok()
    );

    assert!(engine.set_explicit_solo(TrackNodeId(4), true).is_ok());
    assert!(
        engine
            .set_explicit_record_arm(TrackNodeId(2), true, true)
            .is_ok()
    );
    assert!(engine.set_explicit_mute(TrackNodeId(5), true).is_ok());

    let Ok(report) = engine.evaluate_cascade() else {
        assert!(false);
        return;
    };
    assert!(report.any_solo_active);

    if let Some(bus_state) = report.effective_states.get(&TrackNodeId(1)) {
        assert!(bus_state.effective_solo);
        assert!(
            bus_state
                .solo_origins
                .contains(&SoloOrigin::BusPassThroughForDescendant(TrackNodeId(4)))
        );
        assert!(bus_state.effective_audible);
    } else {
        assert!(false);
    }

    if let Some(snare_top) = report.effective_states.get(&TrackNodeId(4)) {
        assert!(snare_top.effective_solo);
        assert!(snare_top.effective_audible);
        assert!(snare_top.effective_record_armed);
        assert!(
            snare_top
                .record_arm_origins
                .contains(&RecordArmOrigin::AncestorFolder(TrackNodeId(2)))
        );
        assert_eq!(snare_top.effective_gain_centidb, -400);
        assert_eq!(snare_top.applied_vca_groups.len(), 2);
    } else {
        assert!(false);
    }

    if let Some(snare_bot) = report.effective_states.get(&TrackNodeId(5)) {
        assert!(snare_bot.effective_muted);
        assert!(snare_bot.effective_record_armed);
        assert!(report.armed_while_muted_tracks.contains(&TrackNodeId(5)));
    } else {
        assert!(false);
    }

    if let Some(reverb) = report.effective_states.get(&TrackNodeId(9)) {
        assert!(!reverb.effective_muted);
        assert!(!reverb.indirectly_muted_by_solo);
        assert!(reverb.effective_audible);
    } else {
        assert!(false);
    }

    if let Some(bass_di) = report.effective_states.get(&TrackNodeId(7)) {
        assert!(bass_di.indirectly_muted_by_solo);
        assert!(bass_di.mute_origins.contains(&MuteOrigin::IndirectSoloDim));
        assert_eq!(bass_di.effective_gain_centidb, -400);
    } else {
        assert!(false);
    }

    assert!(engine.set_explicit_mute(TrackNodeId(11), true).is_ok());
    let Ok(report_vca_mute) = engine.evaluate_cascade() else {
        assert!(false);
        return;
    };
    if let Some(snare_top) = report_vca_mute.effective_states.get(&TrackNodeId(4)) {
        assert!(snare_top.effective_muted);
        assert!(
            snare_top
                .mute_origins
                .contains(&MuteOrigin::VcaMaster(VcaGroupId(2)))
        );
    } else {
        assert!(false);
    }
}

#[test]
fn vca_folder_combined_cycle_prevention_and_vca_coalesce() {
    let Ok(mut engine) = build_drum_studio_engine() else {
        assert!(false);
        return;
    };
    let mut m1 = BTreeSet::new();
    m1.insert(TrackNodeId(6));
    assert!(
        engine
            .add_vca_group(VcaGroupSpec {
                id: VcaGroupId(10),
                name: String::from("鼓母线控贝斯夹"),
                master_node: TrackNodeId(1),
                members: m1,
                gain_offset_centidb: 300,
                behavior: VcaLinkBehavior::GainAndMuteSolo,
                active: true,
            })
            .is_ok()
    );

    let mut bad_m = BTreeSet::new();
    bad_m.insert(TrackNodeId(1));
    let cycle_err = engine.add_vca_group(VcaGroupSpec {
        id: VcaGroupId(11),
        name: String::from("反向环路VCA"),
        master_node: TrackNodeId(6),
        members: bad_m,
        gain_offset_centidb: 0,
        behavior: VcaLinkBehavior::GainOnly,
        active: true,
    });
    assert!(matches!(
        cycle_err,
        Err(FolderVcaEditSpecError::VcaCycleDetected { .. })
    ));

    let reparent_cycle = engine.reparent_node(TrackNodeId(1), Some(TrackNodeId(6)));
    assert!(matches!(
        reparent_cycle,
        Err(FolderVcaEditSpecError::CycleDetected { .. })
    ));

    let Ok(plan) = engine.apply_vca_coalesce(VcaGroupId(10), true) else {
        assert!(false);
        return;
    };
    assert_eq!(plan.entries.len(), 2);
    assert_eq!(plan.clamped_node_count, 0);
    if let Some(bass_di) = engine.node(TrackNodeId(7)) {
        assert_eq!(bass_di.base_gain_centidb, 300);
    } else {
        assert!(false);
    }
    if let Some(vca) = engine.vca_group(VcaGroupId(10)) {
        assert_eq!(vca.gain_offset_centidb, 0);
        assert!(!vca.active);
    } else {
        assert!(false);
    }
    assert_eq!(
        engine.plan_vca_coalesce(VcaGroupId(10)),
        Err(FolderVcaEditSpecError::VcaGroupInactiveForCoalesce(
            VcaGroupId(10)
        ))
    );
}

#[test]
fn exclusive_policies_phase_audit_mix_snapshot_and_chinese_errors() {
    let Ok(mut engine) = build_drum_studio_engine() else {
        assert!(false);
        return;
    };
    let mut cfg = engine.config().clone();
    cfg.solo_mode = SoloModePolicy::ExclusiveSolo;
    cfg.record_arm_policy = RecordArmCascadePolicy::ExclusiveSingleArm;
    assert!(engine.set_config(cfg).is_ok());

    assert!(engine.set_explicit_solo(TrackNodeId(3), true).is_ok());
    assert!(engine.set_explicit_solo(TrackNodeId(4), true).is_ok());
    if let Some(kick) = engine.node(TrackNodeId(3)) {
        assert!(!kick.explicit_solo);
    } else {
        assert!(false);
    }
    assert!(
        engine
            .set_explicit_record_arm(TrackNodeId(3), true, true)
            .is_ok()
    );
    assert!(
        engine
            .set_explicit_record_arm(TrackNodeId(4), true, false)
            .is_ok()
    );
    if let Some(kick) = engine.node(TrackNodeId(3)) {
        assert!(!kick.explicit_record_arm);
    } else {
        assert!(false);
    }

    let snap = engine.capture_mix_state_snapshot();
    let fp1 = match engine.evaluate_cascade() {
        Ok(r) => r.state_fingerprint,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(engine.clear_all_solos().len(), 1);
    assert_eq!(engine.clear_all_record_arms().len(), 1);
    let _ = engine.restore_mix_state_snapshot(&snap);
    let fp2 = match engine.evaluate_cascade() {
        Ok(r) => r.state_fingerprint,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(fp1, fp2);

    let mut phase_members = BTreeSet::new();
    phase_members.insert(TrackNodeId(3));
    phase_members.insert(TrackNodeId(4));
    phase_members.insert(TrackNodeId(5));
    assert!(
        engine
            .add_edit_group(EditGroupSpec {
                id: EditGroupId(30),
                name: String::from("鼓组相位锁"),
                members: phase_members,
                capabilities: EditGroupCapabilities::default(),
                scope: EditGroupMemberScope::PhaseLockedSelection,
                strict_lock_enforcement: false,
            })
            .is_ok()
    );
    let Ok(audit_ok) = engine.audit_edit_group_phase_alignment(EditGroupId(30), 0) else {
        assert!(false);
        return;
    };
    assert!(audit_ok.is_phase_locked);
    assert_eq!(audit_ok.aligned_clip_count, 3);
    assert!(audit_ok.diagnostic_zh.contains("相位锁定审计通过"));

    assert!(
        engine
            .add_clip(make_clip(200, 5, 700, 120, "偏移片段"))
            .is_ok()
    );
    let Ok(audit_bad) = engine.audit_edit_group_phase_alignment(EditGroupId(30), 0) else {
        assert!(false);
        return;
    };
    assert!(!audit_bad.is_phase_locked);
    assert!(audit_bad.misaligned_clip_ids.contains(&ClipId(200)));
    assert!(audit_bad.diagnostic_zh.contains("发现偏移"));

    let sample_errors = [
        FolderVcaEditSpecError::DuplicateNode(TrackNodeId(1)),
        FolderVcaEditSpecError::NodeNotFound(TrackNodeId(99)),
        FolderVcaEditSpecError::ParentNotFolder(TrackNodeId(3)),
        FolderVcaEditSpecError::SelfParentingForbidden(TrackNodeId(1)),
        FolderVcaEditSpecError::CycleDetected {
            child: TrackNodeId(1),
            ancestor: TrackNodeId(2),
        },
        FolderVcaEditSpecError::MaxNestingDepthExceeded {
            node: TrackNodeId(5),
            depth: 9,
            limit: 8,
        },
        FolderVcaEditSpecError::NonEmptyFolderRemovalForbidden(TrackNodeId(1)),
        FolderVcaEditSpecError::DuplicateClip(ClipId(1)),
        FolderVcaEditSpecError::ClipNotFound(ClipId(2)),
        FolderVcaEditSpecError::ClipTrackNotLeaf(TrackNodeId(1)),
        FolderVcaEditSpecError::InvalidClipSpan {
            start: 0,
            length: 0,
        },
        FolderVcaEditSpecError::SplitPointOutOfRange {
            clip: ClipId(1),
            split_tick: 0,
            start: 10,
            end: 50,
        },
        FolderVcaEditSpecError::MoveUnderflow {
            clip: ClipId(1),
            start: 10,
            delta: -20,
        },
        FolderVcaEditSpecError::DuplicateEditGroup(EditGroupId(1)),
        FolderVcaEditSpecError::EditGroupNotFound(EditGroupId(2)),
        FolderVcaEditSpecError::DuplicateVcaGroup(VcaGroupId(1)),
        FolderVcaEditSpecError::VcaGroupNotFound(VcaGroupId(2)),
        FolderVcaEditSpecError::VcaMasterInvalidKind(TrackNodeId(3)),
        FolderVcaEditSpecError::VcaCycleDetected {
            vca_group: VcaGroupId(1),
            master: TrackNodeId(10),
            member: TrackNodeId(10),
        },
        FolderVcaEditSpecError::VcaGainOutOfRange {
            vca_group: VcaGroupId(1),
            gain_centidb: 99999,
        },
        FolderVcaEditSpecError::TrackGainOutOfRange {
            node: TrackNodeId(3),
            gain_centidb: -99999,
        },
        FolderVcaEditSpecError::NodeLockedForEditing(TrackNodeId(3)),
        FolderVcaEditSpecError::FolderNotCollapsedForOverviewEdit(TrackNodeId(1)),
        FolderVcaEditSpecError::OverviewRangeInvalid {
            start: 100,
            end: 50,
        },
        FolderVcaEditSpecError::EmptyNameForbidden,
        FolderVcaEditSpecError::InvalidSpecConfig(String::from("测试非法配置")),
        FolderVcaEditSpecError::RecordArmIneligibleNode(TrackNodeId(10)),
        FolderVcaEditSpecError::VcaGroupInactiveForCoalesce(VcaGroupId(1)),
    ];
    for err in &sample_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

use super::{
    AccessibilityCoordinator, AccessibilityError, AccessibilityNodeId, AnnouncementCategory,
    FocusDirection, FocusTraversalConfig, FocusabilityPolicy, LiveRegionPoliteness, NodeBounds,
    NodeStateFlags, PlatformBackend, SemanticNode, SemanticRole, SemanticTreeEngine,
    SpeechAnnouncementQueue, SpeechDispatchDecision, SpeechPriority, SpeechQueueConfig,
    TreeAuditIssue, ValueRangeSpec,
};

fn build_daw_coordinator() -> AccessibilityCoordinator {
    let root = SemanticNode::new(
        AccessibilityNodeId(1),
        SemanticRole::ApplicationWindow,
        "Unbound DAW 主窗口",
        NodeBounds::new(0, 0, 1920, 1080),
        FocusabilityPolicy::NonFocusable,
    );
    let mut coord = match AccessibilityCoordinator::new(
        root,
        FocusTraversalConfig::default(),
        SpeechQueueConfig::default(),
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(err.to_string().is_empty(), "初始化协调器失败: {}", err);
            loop {}
        }
    };

    let transport = SemanticNode::new(
        AccessibilityNodeId(10),
        SemanticRole::LandmarkTransport,
        "走带控制栏",
        NodeBounds::new(0, 0, 1920, 60),
        FocusabilityPolicy::NonFocusable,
    );
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(1), transport)
            .is_ok()
    );

    let mut play_btn = SemanticNode::new(
        AccessibilityNodeId(11),
        SemanticRole::ToggleButton,
        "播放",
        NodeBounds::new(20, 10, 80, 40),
        FocusabilityPolicy::TabRing,
    );
    play_btn.shortcut_hint = Some("Space".to_string());
    play_btn.state.pressed = Some(false);
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(10), play_btn)
            .is_ok()
    );

    let mut rec_btn = SemanticNode::new(
        AccessibilityNodeId(12),
        SemanticRole::ToggleButton,
        "录音",
        NodeBounds::new(120, 10, 80, 40),
        FocusabilityPolicy::TabRing,
    );
    rec_btn.shortcut_hint = Some("R".to_string());
    rec_btn.state.pressed = Some(false);
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(10), rec_btn)
            .is_ok()
    );

    let mixer = SemanticNode::new(
        AccessibilityNodeId(20),
        SemanticRole::LandmarkMixer,
        "混音台",
        NodeBounds::new(0, 600, 1920, 480),
        FocusabilityPolicy::NonFocusable,
    );
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(1), mixer)
            .is_ok()
    );

    let roving_strip = SemanticNode::new(
        AccessibilityNodeId(21),
        SemanticRole::MixerChannelStrip,
        "人声通道条组",
        NodeBounds::new(20, 620, 400, 400),
        FocusabilityPolicy::RovingTabIndex,
    );
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(20), roving_strip)
            .is_ok()
    );

    let mut fader = SemanticNode::new(
        AccessibilityNodeId(22),
        SemanticRole::FaderSlider,
        "人声推子",
        NodeBounds::new(40, 660, 60, 260),
        FocusabilityPolicy::TabRing,
    );
    fader.value = ValueRangeSpec::new(-60000, 12000, 0, 500, "dB", "0.0 dB").ok();
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(21), fader)
            .is_ok()
    );

    let mut pan_knob = SemanticNode::new(
        AccessibilityNodeId(23),
        SemanticRole::RotaryKnob,
        "人声声像",
        NodeBounds::new(140, 660, 60, 60),
        FocusabilityPolicy::TabRing,
    );
    pan_knob.value = ValueRangeSpec::new(-100000, 100000, 0, 5000, "%", "0.0 %").ok();
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(21), pan_knob)
            .is_ok()
    );

    let mut live_meter = SemanticNode::new(
        AccessibilityNodeId(24),
        SemanticRole::StatusLiveRegion,
        "主输出状态",
        NodeBounds::new(260, 660, 120, 40),
        FocusabilityPolicy::NonFocusable,
    );
    live_meter.live_politeness = LiveRegionPoliteness::Assertive;
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(20), live_meter)
            .is_ok()
    );

    let mut modal = SemanticNode::new(
        AccessibilityNodeId(30),
        SemanticRole::DialogModal,
        "导出音频设置",
        NodeBounds::new(500, 300, 600, 400),
        FocusabilityPolicy::ProgrammaticOnly,
    );
    modal.state.modal = true;
    modal.state.hidden = true;
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(1), modal)
            .is_ok()
    );

    let modal_ok = SemanticNode::new(
        AccessibilityNodeId(31),
        SemanticRole::ActionButton,
        "开始导出",
        NodeBounds::new(820, 620, 120, 40),
        FocusabilityPolicy::TabRing,
    );
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(30), modal_ok)
            .is_ok()
    );

    let modal_cancel = SemanticNode::new(
        AccessibilityNodeId(32),
        SemanticRole::ActionButton,
        "取消",
        NodeBounds::new(960, 620, 100, 40),
        FocusabilityPolicy::TabRing,
    );
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(30), modal_cancel)
            .is_ok()
    );

    coord
}

#[test]
fn test_platform_role_projection_across_aria_uia_ax() {
    let coord = build_daw_coordinator();
    let aria = coord
        .tree
        .project_node_for_platform(AccessibilityNodeId(22), PlatformBackend::AriaWeb);
    assert!(aria.is_ok());
    if let Ok(proj) = aria {
        assert_eq!(proj.platform_role, "slider");
        assert_eq!(proj.resolved_name, "人声推子");
        assert_eq!(proj.value_text.as_deref(), Some("0.0 dB"));
        assert_eq!(proj.live_attribute, "off");
    }

    let uia = coord
        .tree
        .project_node_for_platform(AccessibilityNodeId(24), PlatformBackend::WindowsUia);
    assert!(uia.is_ok());
    if let Ok(proj) = uia {
        assert_eq!(proj.platform_role, "Text");
        assert_eq!(proj.live_attribute, "LiveSetting::Assertive");
    }

    let ax = coord
        .tree
        .project_node_for_platform(AccessibilityNodeId(23), PlatformBackend::MacOsAx);
    assert!(ax.is_ok());
    if let Ok(proj) = ax {
        assert_eq!(proj.platform_role, "AXSlider");
        assert_eq!(proj.platform_subrole, Some("AXRotaryKnob"));
    }

    let all_roles = [
        SemanticRole::ApplicationWindow,
        SemanticRole::LandmarkToolbar,
        SemanticRole::LandmarkTrackList,
        SemanticRole::LandmarkTimeline,
        SemanticRole::LandmarkMixer,
        SemanticRole::LandmarkInspector,
        SemanticRole::LandmarkTransport,
        SemanticRole::DialogModal,
        SemanticRole::Group,
        SemanticRole::Region,
        SemanticRole::TrackHeader,
        SemanticRole::MixerChannelStrip,
        SemanticRole::FaderSlider,
        SemanticRole::RotaryKnob,
        SemanticRole::ToggleButton,
        SemanticRole::ActionButton,
        SemanticRole::MenuItem,
        SemanticRole::TabItem,
        SemanticRole::TextInput,
        SemanticRole::MeterReadout,
        SemanticRole::TimelineClip,
        SemanticRole::AutomationPoint,
        SemanticRole::StatusLiveRegion,
    ];
    for role in all_roles {
        let m = role.platform_mapping();
        assert!(!m.aria_role.is_empty());
        assert!(!m.uia_control_type.is_empty());
        assert!(!m.ax_role.is_empty());
        assert!(!role.localized_label_zh().is_empty());
    }
}

#[test]
fn test_tab_ring_roving_memory_and_spatial_navigation() {
    let mut coord = build_daw_coordinator();
    let ring = coord.tree.compute_tab_ring(coord.focus_config);
    assert_eq!(
        ring,
        vec![
            AccessibilityNodeId(11),
            AccessibilityNodeId(12),
            AccessibilityNodeId(22),
        ]
    );

    assert!(
        coord
            .move_focus_and_announce(FocusDirection::Forward, 100)
            .is_ok()
    );
    assert_eq!(coord.tree.active_focus(), Some(AccessibilityNodeId(11)));

    assert!(
        coord
            .move_focus_and_announce(FocusDirection::Forward, 200)
            .is_ok()
    );
    assert_eq!(coord.tree.active_focus(), Some(AccessibilityNodeId(12)));

    let enter_mixer = coord.move_focus_and_announce(FocusDirection::Forward, 300);
    assert!(enter_mixer.is_ok());
    if let Ok((outcome, _)) = enter_mixer {
        assert_eq!(outcome.current, AccessibilityNodeId(22));
        assert_eq!(outcome.crossed_landmark, Some(AccessibilityNodeId(20)));
    }

    let spatial_right = coord.move_focus_and_announce(FocusDirection::SpatialRight, 400);
    assert!(spatial_right.is_ok());
    assert_eq!(coord.tree.active_focus(), Some(AccessibilityNodeId(23)));

    let updated_ring = coord.tree.compute_tab_ring(coord.focus_config);
    assert_eq!(
        updated_ring,
        vec![
            AccessibilityNodeId(11),
            AccessibilityNodeId(12),
            AccessibilityNodeId(23),
        ]
    );

    let wrap_forward = coord.move_focus_and_announce(FocusDirection::Forward, 500);
    assert!(wrap_forward.is_ok());
    if let Ok((outcome, _)) = wrap_forward {
        assert_eq!(outcome.current, AccessibilityNodeId(11));
        assert!(outcome.wrapped);
    }

    let back_to_roving = coord.move_focus_and_announce(FocusDirection::Backward, 600);
    assert!(back_to_roving.is_ok());
    if let Ok((outcome, _)) = back_to_roving {
        assert_eq!(outcome.current, AccessibilityNodeId(23));
        assert!(outcome.wrapped);
    }

    let home_roving = coord.move_focus_and_announce(FocusDirection::Home, 700);
    assert!(home_roving.is_ok());
    assert_eq!(coord.tree.active_focus(), Some(AccessibilityNodeId(22)));

    let end_roving = coord.move_focus_and_announce(FocusDirection::End, 800);
    assert!(end_roving.is_ok());
    assert_eq!(coord.tree.active_focus(), Some(AccessibilityNodeId(23)));
}

#[test]
fn test_landmark_cycling_and_modal_focus_trap_restoration() {
    let mut coord = build_daw_coordinator();
    assert!(
        coord
            .tree
            .set_focus(AccessibilityNodeId(11), coord.focus_config)
            .is_ok()
    );

    let next_lm = coord.move_focus_and_announce(FocusDirection::NextLandmark, 100);
    assert!(next_lm.is_ok());
    if let Ok((outcome, _)) = next_lm {
        assert_eq!(outcome.crossed_landmark, Some(AccessibilityNodeId(20)));
        assert_eq!(outcome.current, AccessibilityNodeId(22));
    }

    let prev_lm = coord.move_focus_and_announce(FocusDirection::PrevLandmark, 200);
    assert!(prev_lm.is_ok());
    if let Ok((outcome, _)) = prev_lm {
        assert_eq!(outcome.crossed_landmark, Some(AccessibilityNodeId(10)));
        assert_eq!(outcome.current, AccessibilityNodeId(11));
    }

    let mut visible_modal_state = NodeStateFlags::default();
    visible_modal_state.modal = true;
    visible_modal_state.hidden = false;
    assert!(
        coord
            .tree
            .update_node_state(
                AccessibilityNodeId(30),
                visible_modal_state,
                coord.focus_config
            )
            .is_ok()
    );

    let push_res = coord.push_modal_and_announce(AccessibilityNodeId(30), 300);
    assert!(push_res.is_ok());
    assert_eq!(coord.tree.active_modal(), Some(AccessibilityNodeId(30)));
    assert_eq!(coord.tree.active_focus(), Some(AccessibilityNodeId(31)));

    let escape_attempt = coord
        .tree
        .set_focus(AccessibilityNodeId(11), coord.focus_config);
    assert!(matches!(
        escape_attempt,
        Err(AccessibilityError::NodeOutsideActiveModalScope {
            target: AccessibilityNodeId(11),
            modal_root: AccessibilityNodeId(30)
        })
    ));

    let modal_tab1 = coord.move_focus_and_announce(FocusDirection::Forward, 350);
    assert!(modal_tab1.is_ok());
    assert_eq!(coord.tree.active_focus(), Some(AccessibilityNodeId(32)));

    let modal_tab2 = coord.move_focus_and_announce(FocusDirection::Forward, 400);
    assert!(modal_tab2.is_ok());
    assert_eq!(coord.tree.active_focus(), Some(AccessibilityNodeId(31)));

    let pop_res = coord.pop_modal_and_announce(500);
    assert!(pop_res.is_ok());
    if let Ok((restored, _)) = pop_res {
        assert_eq!(restored, Some(AccessibilityNodeId(11)));
    }
    assert_eq!(coord.tree.active_focus(), Some(AccessibilityNodeId(11)));
    assert_eq!(coord.tree.active_modal(), None);
}

#[test]
fn test_speech_queue_coalescing_priority_preemption_and_overflow() {
    let config = SpeechQueueConfig {
        max_queue_depth: 3,
        coalesce_window_ms: 200,
        min_gap_between_polite_ms: 100,
        interrupt_clears_lower_priority: true,
        suppress_duplicate_text_window_ms: 300,
    };
    let mut queue = match SpeechAnnouncementQueue::new(config) {
        Ok(q) => q,
        Err(err) => {
            assert!(err.to_string().is_empty(), "创建队列失败: {}", err);
            loop {}
        }
    };

    let first = queue.enqueue(
        Some(AccessibilityNodeId(22)),
        AnnouncementCategory::ParameterValue,
        SpeechPriority::Polite,
        "人声推子 -3.0 dB",
        1000,
        Some("param_22".to_string()),
    );
    assert!(matches!(
        first,
        Ok(SpeechDispatchDecision::Enqueued {
            seq: 1,
            preempted_count: 0
        })
    ));

    let coalesced = queue.enqueue(
        Some(AccessibilityNodeId(22)),
        AnnouncementCategory::ParameterValue,
        SpeechPriority::Polite,
        "人声推子 -1.5 dB",
        1120,
        Some("param_22".to_string()),
    );
    assert!(matches!(
        coalesced,
        Ok(SpeechDispatchDecision::Coalesced {
            replaced_seq: 1,
            new_seq: 2
        })
    ));
    assert_eq!(queue.pending_len(), 1);

    let bg = queue.enqueue(
        None,
        AnnouncementCategory::SystemStatus,
        SpeechPriority::Background,
        "自动保存已完成",
        1130,
        None,
    );
    assert!(bg.is_ok());

    let high = queue.enqueue(
        Some(AccessibilityNodeId(11)),
        AnnouncementCategory::TransportState,
        SpeechPriority::High,
        "开始播放",
        1140,
        None,
    );
    assert!(high.is_ok());

    let overflow_bg = queue.enqueue(
        None,
        AnnouncementCategory::SystemStatus,
        SpeechPriority::Background,
        "后台索引进度 80%",
        1150,
        None,
    );
    assert!(overflow_bg.is_ok());
    assert_eq!(queue.pending_len(), 3);

    let spoken = queue.poll_next_to_speak(1200);
    assert!(spoken.is_some());
    if let Some(u) = spoken {
        assert_eq!(u.priority, SpeechPriority::High);
        assert_eq!(u.text, "开始播放");
    }

    let dup = queue.enqueue(
        Some(AccessibilityNodeId(11)),
        AnnouncementCategory::TransportState,
        SpeechPriority::High,
        "开始播放",
        1350,
        None,
    );
    assert!(matches!(
        dup,
        Ok(SpeechDispatchDecision::SuppressedDuplicate)
    ));

    let alert = queue.enqueue(
        Some(AccessibilityNodeId(24)),
        AnnouncementCategory::MeterAlert,
        SpeechPriority::AssertiveInterrupt,
        "主总线削波警告 +1.2 dB",
        1400,
        None,
    );
    assert!(matches!(
        alert,
        Ok(SpeechDispatchDecision::Enqueued {
            preempted_count: 3,
            ..
        })
    ));
    assert_eq!(queue.interrupted_count(), 1);
    assert_eq!(queue.pending_len(), 1);

    let urgent = queue.poll_next_to_speak(1410);
    assert!(urgent.is_some());
    if let Some(u) = urgent {
        assert_eq!(u.priority, SpeechPriority::AssertiveInterrupt);
        assert!(queue.mark_utterance_finished(u.seq, 1500));
    }

    let polite_after = queue.enqueue(
        None,
        AnnouncementCategory::SystemStatus,
        SpeechPriority::Polite,
        "节拍器已开启",
        1520,
        None,
    );
    assert!(polite_after.is_ok());
    assert!(queue.poll_next_to_speak(1550).is_none());
    assert!(queue.poll_next_to_speak(1610).is_some());

    let canceled = queue.cancel_all();
    assert_eq!(canceled, 1);
    assert!(queue.active_utterance().is_none());
}

#[test]
fn test_tree_audit_dirty_patch_value_step_and_subtree_removal() {
    let mut coord = build_daw_coordinator();
    let report = coord.tree.audit_tree_integrity();
    assert!(report.is_clean());
    assert_eq!(report.landmark_count, 2);
    assert_eq!(report.node_count, 12);

    let patch1 = coord.tree.take_dirty_patch();
    assert!(!patch1.dirty_nodes.is_empty());
    let patch2 = coord.tree.take_dirty_patch();
    assert!(patch2.dirty_nodes.is_empty());
    assert_eq!(patch2.revision, coord.tree.revision());

    assert!(
        coord
            .tree
            .set_focus(AccessibilityNodeId(22), coord.focus_config)
            .is_ok()
    );
    let step_res = coord.adjust_focused_value_and_announce(3, 2000);
    assert!(step_res.is_ok());
    if let Ok((formatted, decision)) = step_res {
        assert_eq!(formatted, "1.5 dB");
        assert!(matches!(decision, SpeechDispatchDecision::Enqueued { .. }));
    }

    let direct_upd = coord
        .tree
        .update_node_value(AccessibilityNodeId(22), -6000, "-6.0 dB");
    assert!(direct_upd.is_ok());

    let live_res = coord.emit_live_region_update(AccessibilityNodeId(24), "主输出正常", 2100);
    assert!(matches!(
        live_res,
        Ok(Some(SpeechDispatchDecision::Enqueued { .. }))
    ));
    let off_res = coord.emit_live_region_update(AccessibilityNodeId(11), "忽略播报", 2150);
    assert!(matches!(off_res, Ok(None)));

    let mut bad_node = SemanticNode::new(
        AccessibilityNodeId(99),
        SemanticRole::ActionButton,
        "",
        NodeBounds::new(0, 0, 20, 20),
        FocusabilityPolicy::TabRing,
    );
    bad_node.labelled_by.push(AccessibilityNodeId(999));
    assert!(
        coord
            .tree
            .insert_node(AccessibilityNodeId(10), bad_node)
            .is_ok()
    );
    let dirty_report = coord.tree.audit_tree_integrity();
    assert!(!dirty_report.is_clean());
    assert!(
        dirty_report
            .issues
            .contains(&TreeAuditIssue::DanglingRelationTarget {
                source: AccessibilityNodeId(99),
                relation: "labelled_by",
                target: AccessibilityNodeId(999),
            })
    );

    let removed = coord
        .tree
        .remove_subtree(AccessibilityNodeId(21), coord.focus_config);
    assert_eq!(removed, Ok(3));
    assert_ne!(coord.tree.active_focus(), Some(AccessibilityNodeId(22)));
}

#[test]
fn test_chinese_error_messages_and_edge_validations() {
    let root = SemanticNode::new(
        AccessibilityNodeId(1),
        SemanticRole::ApplicationWindow,
        "主窗",
        NodeBounds::new(0, 0, 800, 600),
        FocusabilityPolicy::NonFocusable,
    );
    let mut tree = SemanticTreeEngine::new(root);
    let cfg = FocusTraversalConfig::default();

    let err_root = tree.remove_subtree(AccessibilityNodeId(1), cfg);
    assert!(matches!(
        err_root,
        Err(AccessibilityError::CannotRemoveRoot(_))
    ));
    if let Err(e) = err_root {
        assert!(e.to_string().contains("根节点"));
    }

    let err_dup = tree.insert_node(
        AccessibilityNodeId(1),
        SemanticNode::new(
            AccessibilityNodeId(1),
            SemanticRole::ActionButton,
            "重复",
            NodeBounds::new(0, 0, 10, 10),
            FocusabilityPolicy::TabRing,
        ),
    );
    assert!(matches!(
        err_dup,
        Err(AccessibilityError::DuplicateNodeId(_))
    ));

    let err_parent = tree.insert_node(
        AccessibilityNodeId(404),
        SemanticNode::new(
            AccessibilityNodeId(2),
            SemanticRole::ActionButton,
            "孤儿",
            NodeBounds::new(0, 0, 10, 10),
            FocusabilityPolicy::TabRing,
        ),
    );
    assert!(matches!(
        err_parent,
        Err(AccessibilityError::ParentNotFound(_))
    ));

    assert!(matches!(
        ValueRangeSpec::new(10, 5, 7, 1, "dB", "7"),
        Err(AccessibilityError::InvalidValueRange { .. })
    ));
    assert!(matches!(
        ValueRangeSpec::new(0, 10, 5, 0, "dB", "5"),
        Err(AccessibilityError::InvalidValueStep { .. })
    ));
    assert!(matches!(
        ValueRangeSpec::new(0, 10, 20, 1, "dB", "20"),
        Err(AccessibilityError::ValueOutOfRange { .. })
    ));
    assert!(matches!(
        SpeechAnnouncementQueue::new(SpeechQueueConfig {
            max_queue_depth: 0,
            ..SpeechQueueConfig::default()
        }),
        Err(AccessibilityError::InvalidQueueCapacity)
    ));
    let mut q = match SpeechAnnouncementQueue::new(SpeechQueueConfig::default()) {
        Ok(q) => q,
        Err(_) => loop {},
    };
    assert!(matches!(
        q.enqueue(
            None,
            AnnouncementCategory::ValidationError,
            SpeechPriority::Polite,
            "   ",
            0,
            None
        ),
        Err(AccessibilityError::EmptyAnnouncementText)
    ));
    assert!(matches!(
        tree.pop_modal_scope(cfg),
        Err(AccessibilityError::ModalStackEmpty)
    ));
    assert!(matches!(
        tree.push_modal_scope(AccessibilityNodeId(1), cfg),
        Err(AccessibilityError::NodeNotModal(_))
    ));
    assert!(matches!(
        tree.move_focus(FocusDirection::NextLandmark, cfg),
        Err(AccessibilityError::NoLandmarkInScope(_))
    ));
    assert!(matches!(
        tree.move_focus(FocusDirection::Forward, cfg),
        Err(AccessibilityError::NoFocusableNodeInScope(_))
    ));
    assert!(matches!(
        tree.step_node_value(AccessibilityNodeId(1), 1),
        Err(AccessibilityError::NodeHasNoValueSpec(_))
    ));
}

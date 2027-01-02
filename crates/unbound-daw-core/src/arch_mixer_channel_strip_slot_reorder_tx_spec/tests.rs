use super::{
    ChannelStripId, ChannelStripKind, ChannelStripSnapshot, CrossfadeCurve, GraphEpoch,
    PluginInstanceId, PluginLatencyProfile, PluginSlotId, PluginSlotNode, PluginSlotState,
    ReorderPolicy, ReorderTxError, ReorderTxPhase, SendTapSpec, SlotReorderOp,
    SlotReorderTxCoordinator, SlotStage,
};
use std::collections::BTreeMap;

fn make_slot(
    slot_id: u64,
    instance_id: u64,
    stage: SlotStage,
    state: PluginSlotState,
    latency_samples: u32,
    tail_samples: u32,
    pre_fader_only: bool,
    sidechain: Option<ChannelStripId>,
) -> PluginSlotNode {
    PluginSlotNode {
        slot_id: PluginSlotId(slot_id),
        instance_id: PluginInstanceId(instance_id),
        stage,
        state,
        latency: PluginLatencyProfile {
            reported_latency_samples: latency_samples,
            tail_samples,
            supports_zero_click_bypass: true,
            requires_pre_fader_only: pre_fader_only,
            sidechain_source_strip: sidechain,
        },
    }
}

fn build_standard_mixer() -> BTreeMap<ChannelStripId, ChannelStripSnapshot> {
    let mut strips = BTreeMap::new();
    let master_id = ChannelStripId(100);
    let aux_id = ChannelStripId(50);
    let track_a = ChannelStripId(1);
    let track_b = ChannelStripId(2);

    strips.insert(
        master_id,
        ChannelStripSnapshot {
            strip_id: master_id,
            kind: ChannelStripKind::MasterBus,
            max_slots: 8,
            slots: vec![make_slot(
                901,
                9001,
                SlotStage::PostFader,
                PluginSlotState::Locked,
                128,
                0,
                false,
                None,
            )],
            output_target: None,
            sends: Vec::new(),
            is_armed_for_recording: false,
        },
    );

    strips.insert(
        aux_id,
        ChannelStripSnapshot {
            strip_id: aux_id,
            kind: ChannelStripKind::AuxBus,
            max_slots: 8,
            slots: vec![make_slot(
                501,
                5001,
                SlotStage::PreFader,
                PluginSlotState::Active,
                256,
                512,
                false,
                None,
            )],
            output_target: Some(master_id),
            sends: Vec::new(),
            is_armed_for_recording: false,
        },
    );

    strips.insert(
        track_a,
        ChannelStripSnapshot {
            strip_id: track_a,
            kind: ChannelStripKind::AudioTrack,
            max_slots: 4,
            slots: vec![
                make_slot(
                    101,
                    1001,
                    SlotStage::PreFader,
                    PluginSlotState::Active,
                    64,
                    0,
                    true,
                    None,
                ),
                make_slot(
                    102,
                    1002,
                    SlotStage::PreFader,
                    PluginSlotState::Active,
                    512,
                    256,
                    false,
                    None,
                ),
                make_slot(
                    103,
                    1003,
                    SlotStage::PostFader,
                    PluginSlotState::Bypassed,
                    1_024,
                    0,
                    false,
                    None,
                ),
            ],
            output_target: Some(master_id),
            sends: vec![SendTapSpec {
                send_id: 1,
                target_bus_strip: aux_id,
                post_fader: false,
                enabled: true,
            }],
            is_armed_for_recording: false,
        },
    );

    strips.insert(
        track_b,
        ChannelStripSnapshot {
            strip_id: track_b,
            kind: ChannelStripKind::AudioTrack,
            max_slots: 2,
            slots: vec![make_slot(
                201,
                2001,
                SlotStage::PreFader,
                PluginSlotState::Active,
                128,
                0,
                false,
                None,
            )],
            output_target: Some(master_id),
            sends: Vec::new(),
            is_armed_for_recording: false,
        },
    );

    strips
}

#[test]
fn test_move_within_strip_and_full_tx_commit_lifecycle() -> Result<(), String> {
    let mut coord =
        SlotReorderTxCoordinator::new(ReorderPolicy::default_studio(), build_standard_mixer())
            .map_err(|e| e.to_string())?;

    let prepared = coord
        .begin_tx(
            SlotReorderOp::MoveWithinStrip {
                strip_id: ChannelStripId(1),
                source_index: 1,
                target_index: 2,
                target_stage: SlotStage::PostFader,
            },
            1_000,
        )
        .map_err(|e| e.to_string())?;

    assert_eq!(prepared.phase, ReorderTxPhase::Prepared);
    assert_eq!(prepared.swap_plan.from_epoch, GraphEpoch(1));
    assert_eq!(prepared.swap_plan.to_epoch, GraphEpoch(2));
    assert_eq!(prepared.latency_plan.old_global_max_latency_samples, 960);
    assert_eq!(prepared.latency_plan.new_global_max_latency_samples, 704);
    assert_eq!(prepared.latency_plan.global_latency_delta_samples, -256);
    assert!(prepared.crossfade_plan.requires_delay_line_mute_ramp);
    assert_eq!(prepared.crossfade_plan.curve, CrossfadeCurve::SmootherStep);
    assert_eq!(prepared.crossfade_plan.commit_frame_offset % 256, 0);

    let phase = coord
        .mark_shadow_graph_ready(prepared.tx_id)
        .map_err(|e| e.to_string())?;
    assert_eq!(phase, ReorderTxPhase::ShadowGraphBuilt);

    let armed_window = coord
        .arm_crossfade(prepared.tx_id, 1_024)
        .map_err(|e| e.to_string())?;
    assert_eq!(armed_window.commit_frame_offset % 256, 0);
    assert!(armed_window.commit_frame_offset >= 1_024 + u64::from(armed_window.ramp_frames));

    let premature = coord.commit_tx(prepared.tx_id, armed_window.commit_frame_offset - 1);
    assert!(matches!(
        premature,
        Err(ReorderTxError::PrematureCommitBeforeBoundary { .. })
    ));

    let receipt = coord
        .commit_tx(prepared.tx_id, armed_window.commit_frame_offset)
        .map_err(|e| e.to_string())?;
    assert_eq!(receipt.committed_epoch, GraphEpoch(2));
    assert_eq!(receipt.new_global_max_latency_samples, 704);
    assert!(receipt.summary_zh.contains("原子切换"));
    assert_eq!(coord.current_epoch(), GraphEpoch(2));
    assert_eq!(coord.commit_history().len(), 1);

    let strip_1 = coord
        .strips()
        .get(&ChannelStripId(1))
        .ok_or_else(|| "缺少通道条 1".to_string())?;
    assert_eq!(strip_1.slots[2].slot_id, PluginSlotId(102));
    assert_eq!(strip_1.slots[2].stage, SlotStage::PostFader);
    Ok(())
}

#[test]
fn test_transfer_across_strips_updates_pdc_compensation_deterministically() -> Result<(), String> {
    let mut coord =
        SlotReorderTxCoordinator::new(ReorderPolicy::default_studio(), build_standard_mixer())
            .map_err(|e| e.to_string())?;

    let prepared = coord
        .begin_tx(
            SlotReorderOp::TransferAcrossStrips {
                source_strip: ChannelStripId(1),
                source_index: 1,
                target_strip: ChannelStripId(2),
                target_index: 1,
                target_stage: SlotStage::PreFader,
            },
            0,
        )
        .map_err(|e| e.to_string())?;

    assert_eq!(prepared.latency_plan.old_global_max_latency_samples, 960);
    assert_eq!(prepared.latency_plan.new_global_max_latency_samples, 768);
    assert!(
        prepared
            .latency_plan
            .affected_strips
            .contains(&ChannelStripId(1))
    );
    assert!(
        prepared
            .latency_plan
            .affected_strips
            .contains(&ChannelStripId(2))
    );

    coord
        .mark_shadow_graph_ready(prepared.tx_id)
        .map_err(|e| e.to_string())?;
    let window = coord
        .arm_crossfade(prepared.tx_id, 256)
        .map_err(|e| e.to_string())?;
    let receipt = coord
        .commit_tx(prepared.tx_id, window.commit_frame_offset)
        .map_err(|e| e.to_string())?;
    assert_eq!(receipt.new_global_max_latency_samples, 768);

    let pdc = coord.compute_current_pdc().map_err(|e| e.to_string())?;
    let track_b_pdc = pdc
        .get(&ChannelStripId(2))
        .ok_or_else(|| "缺少通道条 2 延迟快照".to_string())?;
    assert_eq!(track_b_pdc.strip_total_latency_samples, 640);
    assert_eq!(track_b_pdc.cumulative_path_latency_samples, 768);
    assert_eq!(track_b_pdc.compensation_delay_samples, 0);

    let track_a_pdc = pdc
        .get(&ChannelStripId(1))
        .ok_or_else(|| "缺少通道条 1 延迟快照".to_string())?;
    assert_eq!(track_a_pdc.cumulative_path_latency_samples, 448);
    assert_eq!(track_a_pdc.compensation_delay_samples, 320);
    Ok(())
}

#[test]
fn test_swap_within_strip_preserves_slot_stages_and_checks_pre_fader_only() -> Result<(), String> {
    let mut coord =
        SlotReorderTxCoordinator::new(ReorderPolicy::default_studio(), build_standard_mixer())
            .map_err(|e| e.to_string())?;

    let err = coord.begin_tx(
        SlotReorderOp::SwapWithinStrip {
            strip_id: ChannelStripId(1),
            index_a: 0,
            index_b: 2,
        },
        0,
    );
    assert!(matches!(
        err,
        Err(ReorderTxError::StageConstraintViolation { .. })
    ));

    let ok_tx = coord
        .begin_tx(
            SlotReorderOp::SwapWithinStrip {
                strip_id: ChannelStripId(1),
                index_a: 0,
                index_b: 1,
            },
            512,
        )
        .map_err(|e| e.to_string())?;
    coord
        .mark_shadow_graph_ready(ok_tx.tx_id)
        .map_err(|e| e.to_string())?;
    let window = coord
        .arm_crossfade(ok_tx.tx_id, 512)
        .map_err(|e| e.to_string())?;
    coord
        .commit_tx(ok_tx.tx_id, window.commit_frame_offset)
        .map_err(|e| e.to_string())?;

    let strip_1 = coord
        .strips()
        .get(&ChannelStripId(1))
        .ok_or_else(|| "缺少通道条 1".to_string())?;
    assert_eq!(strip_1.slots[0].slot_id, PluginSlotId(102));
    assert_eq!(strip_1.slots[1].slot_id, PluginSlotId(101));
    assert_eq!(strip_1.slots[0].stage, SlotStage::PreFader);
    assert_eq!(strip_1.slots[1].stage, SlotStage::PreFader);
    Ok(())
}

#[test]
fn test_locked_slot_cannot_be_moved_or_transferred() -> Result<(), String> {
    let mut coord =
        SlotReorderTxCoordinator::new(ReorderPolicy::default_studio(), build_standard_mixer())
            .map_err(|e| e.to_string())?;

    let res = coord.begin_tx(
        SlotReorderOp::TransferAcrossStrips {
            source_strip: ChannelStripId(100),
            source_index: 0,
            target_strip: ChannelStripId(2),
            target_index: 0,
            target_stage: SlotStage::PostFader,
        },
        0,
    );
    assert!(matches!(res, Err(ReorderTxError::SlotLocked { .. })));
    if let Err(err) = res {
        assert!(err.to_string().contains("锁定状态"));
    }
    Ok(())
}

#[test]
fn test_rollback_restores_exact_epoch_and_allows_subsequent_tx() -> Result<(), String> {
    let mut coord =
        SlotReorderTxCoordinator::new(ReorderPolicy::default_studio(), build_standard_mixer())
            .map_err(|e| e.to_string())?;

    let prepared = coord
        .begin_tx(
            SlotReorderOp::MoveWithinStrip {
                strip_id: ChannelStripId(1),
                source_index: 1,
                target_index: 0,
                target_stage: SlotStage::PreFader,
            },
            0,
        )
        .map_err(|e| e.to_string())?;

    let concurrent = coord.begin_tx(
        SlotReorderOp::SwapWithinStrip {
            strip_id: ChannelStripId(1),
            index_a: 0,
            index_b: 1,
        },
        0,
    );
    assert!(matches!(
        concurrent,
        Err(ReorderTxError::ConcurrentTransactionActive(_))
    ));

    let rb = coord
        .rollback_tx(prepared.tx_id, "拖拽中途按下取消键")
        .map_err(|e| e.to_string())?;
    assert_eq!(rb.preserved_epoch, GraphEpoch(1));
    assert_eq!(rb.reason_zh, "拖拽中途按下取消键");
    assert_eq!(coord.current_epoch(), GraphEpoch(1));

    let diag = coord
        .evaluate_diagnostic_summary()
        .map_err(|e| e.to_string())?;
    assert!(!diag.has_pending_tx);
    assert!(diag.status_summary_zh.contains("当前无待提交重排事务"));
    Ok(())
}

#[test]
fn test_sidechain_cycle_detection_blocks_invalid_cross_strip_transfer() -> Result<(), String> {
    let mut strips = build_standard_mixer();
    if let Some(track_a) = strips.get_mut(&ChannelStripId(1)) {
        track_a.slots[1].latency.sidechain_source_strip = Some(ChannelStripId(2));
    }

    let mut coord = SlotReorderTxCoordinator::new(ReorderPolicy::default_studio(), strips)
        .map_err(|e| e.to_string())?;

    let res = coord.begin_tx(
        SlotReorderOp::TransferAcrossStrips {
            source_strip: ChannelStripId(1),
            source_index: 1,
            target_strip: ChannelStripId(2),
            target_index: 1,
            target_stage: SlotStage::PreFader,
        },
        0,
    );
    assert!(matches!(res, Err(ReorderTxError::RoutingCycleDetected(_))));
    if let Err(err) = res {
        assert!(err.to_string().contains("侧链"));
    }
    Ok(())
}

#[test]
fn test_armed_strip_transfer_policy_and_capacity_limit() -> Result<(), String> {
    let mut strips = build_standard_mixer();
    if let Some(track_b) = strips.get_mut(&ChannelStripId(2)) {
        track_b.is_armed_for_recording = true;
    }

    let mut coord = SlotReorderTxCoordinator::new(ReorderPolicy::default_studio(), strips.clone())
        .map_err(|e| e.to_string())?;

    let blocked = coord.begin_tx(
        SlotReorderOp::TransferAcrossStrips {
            source_strip: ChannelStripId(1),
            source_index: 1,
            target_strip: ChannelStripId(2),
            target_index: 1,
            target_stage: SlotStage::PreFader,
        },
        0,
    );
    assert!(matches!(
        blocked,
        Err(ReorderTxError::ArmedStripTransferBlocked(ChannelStripId(2)))
    ));

    if let Some(track_b) = strips.get_mut(&ChannelStripId(2)) {
        track_b.is_armed_for_recording = false;
        track_b.slots.push(make_slot(
            202,
            2002,
            SlotStage::PreFader,
            PluginSlotState::Active,
            32,
            0,
            false,
            None,
        ));
    }
    let mut full_coord = SlotReorderTxCoordinator::new(ReorderPolicy::default_studio(), strips)
        .map_err(|e| e.to_string())?;

    let cap_err = full_coord.begin_tx(
        SlotReorderOp::TransferAcrossStrips {
            source_strip: ChannelStripId(1),
            source_index: 1,
            target_strip: ChannelStripId(2),
            target_index: 2,
            target_stage: SlotStage::PreFader,
        },
        0,
    );
    assert!(matches!(
        cap_err,
        Err(ReorderTxError::TargetStripCapacityExceeded {
            strip_id: ChannelStripId(2),
            capacity: 2
        })
    ));
    Ok(())
}

#[test]
fn test_pdc_budget_overflow_and_invalid_policy_rejected() -> Result<(), String> {
    let mut bad_policy = ReorderPolicy::default_studio();
    bad_policy.audio_block_frames = 300;
    let bad_init = SlotReorderTxCoordinator::new(bad_policy, build_standard_mixer());
    assert!(matches!(bad_init, Err(ReorderTxError::InvalidPolicy(_))));

    let mut tight_policy = ReorderPolicy::default_studio();
    tight_policy.max_total_pdc_latency_samples = 960;
    let mut coord = SlotReorderTxCoordinator::new(tight_policy, build_standard_mixer())
        .map_err(|e| e.to_string())?;

    let overflow = coord.begin_tx(
        SlotReorderOp::TransferAcrossStrips {
            source_strip: ChannelStripId(2),
            source_index: 0,
            target_strip: ChannelStripId(100),
            target_index: 1,
            target_stage: SlotStage::PostFader,
        },
        0,
    );
    assert!(matches!(
        overflow,
        Err(ReorderTxError::PdcLatencyBudgetExceeded {
            required_samples: 1_088,
            budget_samples: 960
        })
    ));

    let mut tighter = ReorderPolicy::default_studio();
    tighter.max_total_pdc_latency_samples = 500;
    let init_overflow = SlotReorderTxCoordinator::new(tighter, build_standard_mixer());
    assert!(matches!(
        init_overflow,
        Err(ReorderTxError::PdcLatencyBudgetExceeded {
            required_samples: 960,
            budget_samples: 500
        })
    ));
    Ok(())
}

#[test]
fn test_invalid_phase_transition_and_noop_reorder_rejected() -> Result<(), String> {
    let mut coord =
        SlotReorderTxCoordinator::new(ReorderPolicy::default_studio(), build_standard_mixer())
            .map_err(|e| e.to_string())?;

    let noop = coord.begin_tx(
        SlotReorderOp::MoveWithinStrip {
            strip_id: ChannelStripId(1),
            source_index: 1,
            target_index: 1,
            target_stage: SlotStage::PreFader,
        },
        0,
    );
    assert!(matches!(noop, Err(ReorderTxError::NoOpReorder(_))));

    let prepared = coord
        .begin_tx(
            SlotReorderOp::MoveWithinStrip {
                strip_id: ChannelStripId(1),
                source_index: 1,
                target_index: 0,
                target_stage: SlotStage::PreFader,
            },
            0,
        )
        .map_err(|e| e.to_string())?;

    let skip_shadow = coord.arm_crossfade(prepared.tx_id, 0);
    assert!(matches!(
        skip_shadow,
        Err(ReorderTxError::InvalidPhaseTransition {
            current: ReorderTxPhase::Prepared,
            expected: ReorderTxPhase::ShadowGraphBuilt,
            ..
        })
    ));

    let skip_arm = coord.commit_tx(prepared.tx_id, 4_096);
    assert!(matches!(
        skip_arm,
        Err(ReorderTxError::InvalidPhaseTransition {
            current: ReorderTxPhase::Prepared,
            expected: ReorderTxPhase::CrossfadeArmed,
            ..
        })
    ));
    Ok(())
}

#[test]
fn test_diagnostic_summary_tracks_pending_phase_in_chinese() -> Result<(), String> {
    let mut coord =
        SlotReorderTxCoordinator::new(ReorderPolicy::default_studio(), build_standard_mixer())
            .map_err(|e| e.to_string())?;

    let prepared = coord
        .begin_tx(
            SlotReorderOp::MoveWithinStrip {
                strip_id: ChannelStripId(1),
                source_index: 1,
                target_index: 0,
                target_stage: SlotStage::PreFader,
            },
            128,
        )
        .map_err(|e| e.to_string())?;
    coord
        .mark_shadow_graph_ready(prepared.tx_id)
        .map_err(|e| e.to_string())?;

    let diag = coord
        .evaluate_diagnostic_summary()
        .map_err(|e| e.to_string())?;
    assert!(diag.has_pending_tx);
    assert_eq!(
        diag.pending_tx_phase,
        Some(ReorderTxPhase::ShadowGraphBuilt)
    );
    assert!(diag.status_summary_zh.contains("影子图已就绪"));
    Ok(())
}

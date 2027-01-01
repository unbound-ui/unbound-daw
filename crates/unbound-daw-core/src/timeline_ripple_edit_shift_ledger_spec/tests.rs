use super::*;

fn build_demo_timeline() -> RippleTimelineEngine {
    let mut engine = RippleTimelineEngine::new();
    assert!(
        engine
            .register_track(TrackSpec {
                id: TrackId(1),
                name: String::from("主唱轨"),
                locked: false,
                frozen: false,
                edit_group: Some(EditGroupId(10)),
            })
            .is_ok()
    );
    assert!(
        engine
            .register_track(TrackSpec {
                id: TrackId(2),
                name: String::from("和声轨"),
                locked: false,
                frozen: false,
                edit_group: Some(EditGroupId(10)),
            })
            .is_ok()
    );
    assert!(
        engine
            .register_track(TrackSpec {
                id: TrackId(3),
                name: String::from("参考母带锁定轨"),
                locked: true,
                frozen: false,
                edit_group: Some(EditGroupId(10)),
            })
            .is_ok()
    );
    assert!(
        engine
            .register_track(TrackSpec {
                id: TrackId(4),
                name: String::from("鼓组独立轨"),
                locked: false,
                frozen: false,
                edit_group: None,
            })
            .is_ok()
    );

    assert!(
        engine
            .insert_clip(TimelineClip {
                id: ClipId(101),
                track_id: TrackId(1),
                start_tick: 1000,
                duration_ticks: 1000,
                source_offset_ticks: 0,
                pinned: false,
            })
            .is_ok()
    );
    assert!(
        engine
            .insert_clip(TimelineClip {
                id: ClipId(102),
                track_id: TrackId(1),
                start_tick: 3000,
                duration_ticks: 1500,
                source_offset_ticks: 500,
                pinned: false,
            })
            .is_ok()
    );
    assert!(
        engine
            .insert_clip(TimelineClip {
                id: ClipId(201),
                track_id: TrackId(2),
                start_tick: 3200,
                duration_ticks: 1000,
                source_offset_ticks: 0,
                pinned: false,
            })
            .is_ok()
    );
    assert!(
        engine
            .insert_clip(TimelineClip {
                id: ClipId(301),
                track_id: TrackId(3),
                start_tick: 3000,
                duration_ticks: 2000,
                source_offset_ticks: 0,
                pinned: false,
            })
            .is_ok()
    );
    assert!(
        engine
            .insert_clip(TimelineClip {
                id: ClipId(401),
                track_id: TrackId(4),
                start_tick: 3500,
                duration_ticks: 1000,
                source_offset_ticks: 0,
                pinned: false,
            })
            .is_ok()
    );

    assert!(
        engine
            .insert_marker(TimelineMarker {
                id: MarkerId(1),
                tick: 1000,
                label: String::from("主歌起点"),
                locked: false,
            })
            .is_ok()
    );
    assert!(
        engine
            .insert_marker(TimelineMarker {
                id: MarkerId(2),
                tick: 3000,
                label: String::from("副歌起点"),
                locked: false,
            })
            .is_ok()
    );
    assert!(
        engine
            .insert_marker(TimelineMarker {
                id: MarkerId(3),
                tick: 4000,
                label: String::from("锁定时间码锚点"),
                locked: true,
            })
            .is_ok()
    );

    assert!(
        engine
            .insert_tempo_node(TempoNode {
                id: TempoNodeId(1),
                tick: 0,
                bpm_millibpm: 120_000,
                locked: false,
            })
            .is_ok()
    );
    assert!(
        engine
            .insert_tempo_node(TempoNode {
                id: TempoNodeId(2),
                tick: 3000,
                bpm_millibpm: 128_000,
                locked: false,
            })
            .is_ok()
    );
    assert!(
        engine
            .insert_tempo_node(TempoNode {
                id: TempoNodeId(3),
                tick: 5000,
                bpm_millibpm: 132_000,
                locked: true,
            })
            .is_ok()
    );

    engine
}

#[test]
fn single_track_ripple_shifts_only_target_track_and_reverses_cleanly() {
    let mut engine = build_demo_timeline();
    let initial = engine.snapshot();

    let request = RippleShiftRequest {
        label_zh: String::from("单轨插入空白小节"),
        anchor_tick: 2500,
        delta_ticks: 800,
        scope: RippleScope::SingleTrack(TrackId(1)),
        crossing_policy: CrossingClipPolicy::BlockOnCrossing,
        collision_policy: CollisionPolicy::RejectOverlap,
        global_sync: GlobalSyncPolicy {
            sync_markers: false,
            sync_tempo_nodes: false,
            protect_origin_tempo_node: true,
        },
    };

    let commit_res = engine.commit_ripple_shift(&request);
    assert!(commit_res.is_ok());
    if let Ok(entry) = commit_res {
        assert_eq!(entry.entry_id, LedgerEntryId(1));
        assert_eq!(entry.clip_deltas.len(), 1);
        assert!(entry.marker_deltas.is_empty());
        assert!(entry.tempo_node_deltas.is_empty());
    }

    assert_eq!(engine.clip(ClipId(101)).map(|c| c.start_tick), Some(1000));
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(3800));
    assert_eq!(engine.clip(ClipId(201)).map(|c| c.start_tick), Some(3200));
    assert_eq!(engine.clip(ClipId(301)).map(|c| c.start_tick), Some(3000));
    assert_eq!(engine.clip(ClipId(401)).map(|c| c.start_tick), Some(3500));

    assert!(engine.undo_last_shift().is_ok());
    assert_eq!(engine.snapshot(), initial);

    assert!(engine.redo_last_shift().is_ok());
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(3800));
}

#[test]
fn all_tracks_ripple_respects_locked_track_immunity_and_syncs_markers_and_tempo() {
    let mut engine = build_demo_timeline();
    let initial = engine.snapshot();

    let request = RippleShiftRequest {
        label_zh: String::from("全轨波纹后移扩展副歌"),
        anchor_tick: 3000,
        delta_ticks: 1000,
        scope: RippleScope::AllTracks,
        crossing_policy: CrossingClipPolicy::BlockOnCrossing,
        collision_policy: CollisionPolicy::RejectOverlap,
        global_sync: GlobalSyncPolicy::default(),
    };

    let preview_res = engine.preview_ripple_shift(&request);
    assert!(preview_res.is_ok());
    if let Ok(preview) = preview_res {
        assert!(preview.can_commit);
        assert!(preview.immune_locked_tracks.contains(&TrackId(3)));
        assert_eq!(preview.affected_tracks.len(), 3);
        assert_eq!(preview.marker_deltas.len(), 1);
        assert_eq!(preview.tempo_node_deltas.len(), 1);
    }

    assert!(engine.commit_ripple_shift(&request).is_ok());
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(4000));
    assert_eq!(engine.clip(ClipId(201)).map(|c| c.start_tick), Some(4200));
    assert_eq!(engine.clip(ClipId(301)).map(|c| c.start_tick), Some(3000));
    assert_eq!(engine.clip(ClipId(401)).map(|c| c.start_tick), Some(4500));

    assert_eq!(engine.marker(MarkerId(1)).map(|m| m.tick), Some(1000));
    assert_eq!(engine.marker(MarkerId(2)).map(|m| m.tick), Some(4000));
    assert_eq!(engine.marker(MarkerId(3)).map(|m| m.tick), Some(4000));

    assert_eq!(engine.tempo_node(TempoNodeId(1)).map(|t| t.tick), Some(0));
    assert_eq!(
        engine.tempo_node(TempoNodeId(2)).map(|t| t.tick),
        Some(4000)
    );
    assert_eq!(
        engine.tempo_node(TempoNodeId(3)).map(|t| t.tick),
        Some(5000)
    );

    assert!(engine.undo_last_shift().is_ok());
    assert_eq!(engine.snapshot(), initial);
}

#[test]
fn locked_or_frozen_single_target_track_is_rejected() {
    let mut engine = build_demo_timeline();
    assert!(engine.set_track_frozen(TrackId(4), true).is_ok());

    let locked_req = RippleShiftRequest {
        label_zh: String::from("尝试编辑锁定轨"),
        anchor_tick: 2500,
        delta_ticks: 500,
        scope: RippleScope::SingleTrack(TrackId(3)),
        crossing_policy: CrossingClipPolicy::BlockOnCrossing,
        collision_policy: CollisionPolicy::RejectOverlap,
        global_sync: GlobalSyncPolicy::default(),
    };
    let locked_err = engine.commit_ripple_shift(&locked_req);
    assert_eq!(
        locked_err,
        Err(RippleLedgerError::TargetTrackProtected(TrackId(3)))
    );

    let frozen_req = RippleShiftRequest {
        scope: RippleScope::SingleTrack(TrackId(4)),
        ..locked_req
    };
    let frozen_err = engine.commit_ripple_shift(&frozen_req);
    assert_eq!(
        frozen_err,
        Err(RippleLedgerError::TargetTrackProtected(TrackId(4)))
    );
}

#[test]
fn edit_group_scope_shifts_only_unlocked_group_members() {
    let mut engine = build_demo_timeline();
    let request = RippleShiftRequest {
        label_zh: String::from("人声编组联动前移"),
        anchor_tick: 3000,
        delta_ticks: -500,
        scope: RippleScope::EditGroup(EditGroupId(10)),
        crossing_policy: CrossingClipPolicy::BlockOnCrossing,
        collision_policy: CollisionPolicy::RejectOverlap,
        global_sync: GlobalSyncPolicy {
            sync_markers: false,
            sync_tempo_nodes: false,
            protect_origin_tempo_node: true,
        },
    };

    let commit_res = engine.commit_ripple_shift(&request);
    assert!(commit_res.is_ok());
    if let Ok(entry) = commit_res {
        assert!(entry.immune_locked_tracks.contains(&TrackId(3)));
    }

    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(2500));
    assert_eq!(engine.clip(ClipId(201)).map(|c| c.start_tick), Some(2700));
    assert_eq!(engine.clip(ClipId(301)).map(|c| c.start_tick), Some(3000));
    assert_eq!(engine.clip(ClipId(401)).map(|c| c.start_tick), Some(3500));
}

#[test]
fn collision_reject_overlap_blocks_commit_without_mutating_state() {
    let mut engine = build_demo_timeline();
    let before = engine.snapshot();

    let request = RippleShiftRequest {
        label_zh: String::from("前移触发片段碰撞"),
        anchor_tick: 2500,
        delta_ticks: -1200,
        scope: RippleScope::SingleTrack(TrackId(1)),
        crossing_policy: CrossingClipPolicy::BlockOnCrossing,
        collision_policy: CollisionPolicy::RejectOverlap,
        global_sync: GlobalSyncPolicy {
            sync_markers: false,
            sync_tempo_nodes: false,
            protect_origin_tempo_node: true,
        },
    };

    let preview_res = engine.preview_ripple_shift(&request);
    assert!(preview_res.is_ok());
    if let Ok(preview) = preview_res {
        assert!(!preview.can_commit);
        assert_eq!(preview.collisions.len(), 1);
        assert_eq!(preview.collisions[0].moving_clip_id, ClipId(102));
        assert_eq!(preview.collisions[0].blocking_clip_id, ClipId(101));
        assert_eq!(preview.collisions[0].overlap_start_tick, 1800);
        assert_eq!(preview.collisions[0].overlap_end_tick, 2000);
    }

    let commit_err = engine.commit_ripple_shift(&request);
    assert!(matches!(
        commit_err,
        Err(RippleLedgerError::CollisionBlocked(_))
    ));
    assert_eq!(engine.snapshot(), before);
    assert_eq!(engine.undo_depth(), 0);
}

#[test]
fn collision_trim_static_tail_trims_preceding_clip_and_restores_on_undo() {
    let mut engine = build_demo_timeline();
    let initial = engine.snapshot();

    let request = RippleShiftRequest {
        label_zh: String::from("前移并自动裁剪前方静态片段尾部"),
        anchor_tick: 2500,
        delta_ticks: -1200,
        scope: RippleScope::SingleTrack(TrackId(1)),
        crossing_policy: CrossingClipPolicy::BlockOnCrossing,
        collision_policy: CollisionPolicy::TrimStaticTail,
        global_sync: GlobalSyncPolicy {
            sync_markers: false,
            sync_tempo_nodes: false,
            protect_origin_tempo_node: true,
        },
    };

    assert!(engine.commit_ripple_shift(&request).is_ok());
    assert_eq!(
        engine.clip(ClipId(101)).map(|c| c.duration_ticks),
        Some(800)
    );
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(1800));

    assert!(engine.undo_last_shift().is_ok());
    assert_eq!(engine.snapshot(), initial);

    assert!(engine.redo_last_shift().is_ok());
    assert_eq!(
        engine.clip(ClipId(101)).map(|c| c.duration_ticks),
        Some(800)
    );
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(1800));
}

#[test]
fn crossing_clip_policies_block_skip_and_shift() {
    let mut engine = build_demo_timeline();
    let base_req = RippleShiftRequest {
        label_zh: String::from("锚点落于片段内部测试"),
        anchor_tick: 1500,
        delta_ticks: 400,
        scope: RippleScope::SingleTrack(TrackId(1)),
        crossing_policy: CrossingClipPolicy::BlockOnCrossing,
        collision_policy: CollisionPolicy::RejectOverlap,
        global_sync: GlobalSyncPolicy {
            sync_markers: false,
            sync_tempo_nodes: false,
            protect_origin_tempo_node: true,
        },
    };

    let blocked = engine.commit_ripple_shift(&base_req);
    assert_eq!(
        blocked,
        Err(RippleLedgerError::CrossingClipBlocked {
            track_id: TrackId(1),
            clip_id: ClipId(101),
        })
    );

    let skip_req = RippleShiftRequest {
        crossing_policy: CrossingClipPolicy::SkipCrossing,
        ..base_req.clone()
    };
    let skip_preview = engine.preview_ripple_shift(&skip_req);
    assert!(skip_preview.is_ok());
    if let Ok(p) = skip_preview {
        assert!(p.skipped_crossing_clips.contains(&ClipId(101)));
        assert_eq!(p.clip_deltas.len(), 1);
        assert_eq!(p.clip_deltas[0].clip_id, ClipId(102));
    }

    let shift_req = RippleShiftRequest {
        crossing_policy: CrossingClipPolicy::ShiftCrossing,
        ..base_req
    };
    assert!(engine.commit_ripple_shift(&shift_req).is_ok());
    assert_eq!(engine.clip(ClipId(101)).map(|c| c.start_tick), Some(1400));
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(3400));
}

#[test]
fn tempo_node_collision_and_origin_protection_work_as_specified() {
    let mut engine = build_demo_timeline();

    let collide_req = RippleShiftRequest {
        label_zh: String::from("速度节点撞上锁定节点"),
        anchor_tick: 3000,
        delta_ticks: 2000,
        scope: RippleScope::AllTracks,
        crossing_policy: CrossingClipPolicy::BlockOnCrossing,
        collision_policy: CollisionPolicy::RejectOverlap,
        global_sync: GlobalSyncPolicy::default(),
    };
    let err = engine.commit_ripple_shift(&collide_req);
    assert_eq!(
        err,
        Err(RippleLedgerError::TempoNodeTickCollision { tick: 5000 })
    );

    let origin_req = RippleShiftRequest {
        label_zh: String::from("零点波纹后移保护初始速度节点"),
        anchor_tick: 0,
        delta_ticks: 500,
        scope: RippleScope::AllTracks,
        crossing_policy: CrossingClipPolicy::BlockOnCrossing,
        collision_policy: CollisionPolicy::RejectOverlap,
        global_sync: GlobalSyncPolicy::default(),
    };
    assert!(engine.commit_ripple_shift(&origin_req).is_ok());
    assert_eq!(engine.tempo_node(TempoNodeId(1)).map(|t| t.tick), Some(0));
    assert_eq!(
        engine.tempo_node(TempoNodeId(2)).map(|t| t.tick),
        Some(3500)
    );
}

#[test]
fn tick_underflow_and_overflow_are_rejected_atomically() {
    let mut engine = build_demo_timeline();
    let before = engine.snapshot();

    let underflow_req = RippleShiftRequest {
        label_zh: String::from("过度前移触发下溢"),
        anchor_tick: 0,
        delta_ticks: -5000,
        scope: RippleScope::SingleTrack(TrackId(1)),
        crossing_policy: CrossingClipPolicy::BlockOnCrossing,
        collision_policy: CollisionPolicy::RejectOverlap,
        global_sync: GlobalSyncPolicy {
            sync_markers: false,
            sync_tempo_nodes: false,
            protect_origin_tempo_node: true,
        },
    };
    assert_eq!(
        engine.commit_ripple_shift(&underflow_req),
        Err(RippleLedgerError::TickUnderflow {
            entity_kind: ShiftEntityKind::Clip,
            entity_id: 101,
        })
    );
    assert_eq!(engine.snapshot(), before);

    let mut overflow_engine = RippleTimelineEngine::new();
    assert!(
        overflow_engine
            .register_track(TrackSpec {
                id: TrackId(9),
                name: String::from("极限时间轨"),
                locked: false,
                frozen: false,
                edit_group: None,
            })
            .is_ok()
    );
    assert!(
        overflow_engine
            .insert_clip(TimelineClip {
                id: ClipId(901),
                track_id: TrackId(9),
                start_tick: u64::MAX - 500,
                duration_ticks: 100,
                source_offset_ticks: 0,
                pinned: false,
            })
            .is_ok()
    );
    let overflow_req = RippleShiftRequest {
        label_zh: String::from("极限后移触发上溢"),
        anchor_tick: u64::MAX - 600,
        delta_ticks: 1000,
        scope: RippleScope::SingleTrack(TrackId(9)),
        crossing_policy: CrossingClipPolicy::BlockOnCrossing,
        collision_policy: CollisionPolicy::RejectOverlap,
        global_sync: GlobalSyncPolicy {
            sync_markers: false,
            sync_tempo_nodes: false,
            protect_origin_tempo_node: true,
        },
    };
    assert_eq!(
        overflow_engine.commit_ripple_shift(&overflow_req),
        Err(RippleLedgerError::TickOverflow {
            entity_kind: ShiftEntityKind::Clip,
            entity_id: 901,
        })
    );
}

#[test]
fn multi_step_rollback_through_entry_and_depth_limit() {
    let mut engine = build_demo_timeline();
    let initial = engine.snapshot();

    let mut ids = Vec::new();
    for step in 0..4u64 {
        let req = RippleShiftRequest {
            label_zh: format!("连续波纹步进 {}", step + 1),
            anchor_tick: 2500,
            delta_ticks: 250,
            scope: RippleScope::AllTracks,
            crossing_policy: CrossingClipPolicy::BlockOnCrossing,
            collision_policy: CollisionPolicy::RejectOverlap,
            global_sync: GlobalSyncPolicy::default(),
        };
        let res = engine.commit_ripple_shift(&req);
        assert!(res.is_ok());
        if let Ok(entry) = res {
            ids.push(entry.entry_id);
        }
    }

    assert_eq!(engine.undo_depth(), 4);
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(4000));

    let rolled = engine.rollback_through_entry(ids[1]);
    assert!(rolled.is_ok());
    if let Ok(entries) = rolled {
        assert_eq!(entries.len(), 3);
    }
    assert_eq!(engine.undo_depth(), 1);
    assert_eq!(engine.redo_depth(), 3);
    assert_eq!(engine.clip(ClipId(102)).map(|c| c.start_tick), Some(3250));

    assert!(engine.undo_last_shift().is_ok());
    assert_eq!(engine.snapshot(), initial);

    let bounded_res = RippleTimelineEngine::with_max_ledger_depth(2);
    assert!(bounded_res.is_ok());
    if let Ok(mut bounded) = bounded_res {
        assert!(
            bounded
                .register_track(TrackSpec {
                    id: TrackId(1),
                    name: String::from("测试轨"),
                    locked: false,
                    frozen: false,
                    edit_group: None,
                })
                .is_ok()
        );
        assert!(
            bounded
                .insert_clip(TimelineClip {
                    id: ClipId(1),
                    track_id: TrackId(1),
                    start_tick: 1000,
                    duration_ticks: 500,
                    source_offset_ticks: 0,
                    pinned: false,
                })
                .is_ok()
        );
        for step in 0..3u64 {
            let req = RippleShiftRequest {
                label_zh: format!("深度限制测试 {}", step),
                anchor_tick: 0,
                delta_ticks: 100,
                scope: RippleScope::SingleTrack(TrackId(1)),
                crossing_policy: CrossingClipPolicy::BlockOnCrossing,
                collision_policy: CollisionPolicy::RejectOverlap,
                global_sync: GlobalSyncPolicy {
                    sync_markers: false,
                    sync_tempo_nodes: false,
                    protect_origin_tempo_node: true,
                },
            };
            assert!(bounded.commit_ripple_shift(&req).is_ok());
        }
        assert_eq!(bounded.undo_depth(), 2);
    }
}

#[test]
fn error_messages_are_simplified_chinese_and_non_empty() {
    let errors = [
        RippleLedgerError::ZeroDeltaNotAllowed,
        RippleLedgerError::EmptyLabel,
        RippleLedgerError::InvalidLedgerDepth,
        RippleLedgerError::DuplicateTrack(TrackId(1)),
        RippleLedgerError::TrackNotFound(TrackId(2)),
        RippleLedgerError::TargetTrackProtected(TrackId(3)),
        RippleLedgerError::DuplicateClip(ClipId(4)),
        RippleLedgerError::InvalidClipDuration(ClipId(5)),
        RippleLedgerError::ClipRangeOverflow(ClipId(6)),
        RippleLedgerError::ClipOverlapOnInsert {
            track_id: TrackId(1),
            existing_clip_id: ClipId(1),
            incoming_clip_id: ClipId(2),
        },
        RippleLedgerError::DuplicateMarker(MarkerId(1)),
        RippleLedgerError::DuplicateTempoNode(TempoNodeId(1)),
        RippleLedgerError::DuplicateTempoTick(100),
        RippleLedgerError::InvalidTempoBpm(10),
        RippleLedgerError::TickUnderflow {
            entity_kind: ShiftEntityKind::Marker,
            entity_id: 7,
        },
        RippleLedgerError::TickOverflow {
            entity_kind: ShiftEntityKind::TempoNode,
            entity_id: 8,
        },
        RippleLedgerError::CrossingClipBlocked {
            track_id: TrackId(1),
            clip_id: ClipId(9),
        },
        RippleLedgerError::CollisionBlocked(CollisionDiagnostic {
            track_id: TrackId(1),
            moving_clip_id: ClipId(2),
            blocking_clip_id: ClipId(1),
            overlap_start_tick: 100,
            overlap_end_tick: 200,
        }),
        RippleLedgerError::TrimWouldEliminateClip {
            track_id: TrackId(1),
            clip_id: ClipId(1),
        },
        RippleLedgerError::TempoNodeTickCollision { tick: 3000 },
        RippleLedgerError::NothingToUndo,
        RippleLedgerError::NothingToRedo,
        RippleLedgerError::LedgerEntryNotFound(LedgerEntryId(99)),
        RippleLedgerError::StateIntegrityMismatch,
    ];

    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

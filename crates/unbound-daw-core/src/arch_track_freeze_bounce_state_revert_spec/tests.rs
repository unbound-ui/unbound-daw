use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn make_slot(
    slot_index: usize,
    plugin_id: &str,
    display_name: &str,
    kind: PluginSlotKind,
    cpu_cost_milli_percent: u32,
    latency_samples: u32,
    declared_tail_ms: u32,
) -> PluginSlotSpec {
    let mut parameters = BTreeMap::new();
    parameters.insert("mix_ppm".to_string(), 500_000);
    parameters.insert("drive_mdb".to_string(), 250);
    PluginSlotSpec {
        slot_index,
        plugin_id: plugin_id.to_string(),
        display_name: display_name.to_string(),
        kind,
        bypassed: false,
        cpu_cost_milli_percent,
        latency_samples,
        declared_tail_ms,
        parameters,
        preset_tag: format!("preset-{}", slot_index),
    }
}

fn make_session() -> TrackFreezeSession {
    let slots = vec![
        make_slot(
            0,
            "synth.poly",
            "复音合成器",
            PluginSlotKind::VirtualInstrument,
            4_200,
            128,
            600,
        ),
        make_slot(
            1,
            "fx.reverb",
            "大厅混响",
            PluginSlotKind::InsertEffect,
            3_100,
            256,
            2_400,
        ),
        make_slot(
            2,
            "fx.eq",
            "后置均衡器",
            PluginSlotKind::InsertEffect,
            650,
            64,
            0,
        ),
        make_slot(
            3,
            "util.limiter",
            "总线限幅器",
            PluginSlotKind::UtilityProcessor,
            450,
            32,
            0,
        ),
    ];
    let midi = vec![MidiClipSnapshot {
        clip_id: "midi-01".to_string(),
        start_sample: 0,
        end_sample: 480_000,
        muted: false,
        transpose_semitones: 0,
        notes: vec![MidiNoteEvent {
            note_id: 101,
            start_tick: 0,
            duration_ticks: 960,
            channel: 0,
            pitch: 60,
            velocity: 100,
        }],
    }];
    let lanes = vec![
        AutomationLaneSnapshot {
            lane_id: "auto-rev".to_string(),
            target_slot_index: 1,
            parameter_key: "mix_ppm".to_string(),
            enabled: true,
            points: vec![AutomationPoint {
                sample_pos: 240_000,
                value_ppm: 650_000,
                curve: AutomationCurveMode::Smooth,
            }],
        },
        AutomationLaneSnapshot {
            lane_id: "auto-eq".to_string(),
            target_slot_index: 2,
            parameter_key: "drive_mdb".to_string(),
            enabled: true,
            points: vec![AutomationPoint {
                sample_pos: 48_000,
                value_ppm: 100_000,
                curve: AutomationCurveMode::Step,
            }],
        },
    ];
    match TrackFreezeSession::new(
        "track-lead-01".to_string(),
        48_000,
        2,
        slots,
        midi,
        lanes,
        TrackRoutingTopology::default(),
    ) {
        Ok(s) => s,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            loop {}
        }
    }
}

fn default_req() -> FreezeBeginRequest {
    FreezeBeginRequest {
        freeze_point_slot_index: 1,
        content_start_sample: 0,
        content_end_sample: 480_000,
        tail_policy: TailRenderPolicy::PluginDeclaredMax {
            safety_margin_ms: 200,
            hard_cap_ms: 10_000,
        },
        bit_depth: AudioBitDepth::Float32,
        allow_routing_warnings: false,
        cache_id: "cache-v1".to_string(),
        snapshot_id: "snap-v1".to_string(),
    }
}

fn freeze_ok(session: &mut TrackFreezeSession, checksum: u64) {
    assert!(session.begin_freeze(default_req()).is_ok());
    assert!(session.commit_freeze_render("cache-v1", checksum).is_ok());
}

#[test]
fn test_full_state_machine_lifecycle_and_slot_domains() {
    let mut s = make_session();
    assert_eq!(s.state, TrackFreezeState::Active);
    let begin = match s.begin_freeze(default_req()) {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(begin.state, TrackFreezeState::Freezing);
    assert_eq!(begin.frozen_slot_count, 2);
    assert_eq!(begin.live_post_freeze_slot_count, 2);
    assert_eq!(begin.tail_plan.tail_ms, 2_600);
    assert_eq!(begin.tail_plan.tail_samples, 124_800);
    assert_eq!(begin.tail_plan.render_end_sample, 604_800);

    let commit = match s.commit_freeze_render("cache-v1", 0x9988_7766) {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(commit.state, TrackFreezeState::Frozen);
    assert_eq!(commit.payload_bytes, 604_800 * 2 * 4);
    assert_eq!(s.slot_domain(0), Ok(SlotExecutionDomain::FrozenOffline));
    assert_eq!(s.slot_domain(1), Ok(SlotExecutionDomain::FrozenOffline));
    assert_eq!(s.slot_domain(2), Ok(SlotExecutionDomain::LivePostFreeze));
    assert_eq!(s.slot_domain(3), Ok(SlotExecutionDomain::LivePostFreeze));

    let rev = match s.unfreeze_revert(UnfreezeRevertMode::PreservePostFreezeEdits, false) {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(rev.final_state, TrackFreezeState::Active);
    assert_eq!(rev.restored_frozen_slots, 2);
    assert_eq!(rev.preserved_post_freeze_slots, 2);
    assert_eq!(s.transition_log.len(), 4);
}

#[test]
fn test_post_freeze_slots_editable_while_frozen_zone_locked() {
    let mut s = make_session();
    freeze_ok(&mut s, 0x1122_3344);

    let denied = s.update_post_freeze_plugin_param(1, "mix_ppm", 999_999);
    assert!(matches!(
        denied,
        Err(FreezeSpecError::FrozenZoneMutationDenied {
            slot_index: 1,
            freeze_point_slot_index: 1
        })
    ));
    if let Err(err) = denied {
        assert!(err.to_string().contains("冻结期间禁止修改"));
    }
    assert!(matches!(
        s.set_post_freeze_plugin_bypass(0, true),
        Err(FreezeSpecError::FrozenZoneMutationDenied {
            slot_index: 0,
            freeze_point_slot_index: 1
        })
    ));

    assert!(
        s.update_post_freeze_plugin_param(2, "drive_mdb", 777)
            .is_ok()
    );
    assert!(s.set_post_freeze_plugin_bypass(3, true).is_ok());
    assert_eq!(s.slot_domain(3), Ok(SlotExecutionDomain::Bypassed));
    assert!(s.audit_dirty_state().clean);

    assert!(
        s.unfreeze_revert(UnfreezeRevertMode::PreservePostFreezeEdits, false)
            .is_ok()
    );
    assert_eq!(s.plugin_chain[2].parameters.get("drive_mdb"), Some(&777));
    assert!(s.plugin_chain[3].bypassed);
}

#[test]
fn test_full_revert_mode_discards_post_freeze_live_edits() {
    let mut s = make_session();
    freeze_ok(&mut s, 0x55aa_1234);
    assert!(
        s.update_post_freeze_plugin_param(2, "drive_mdb", 999)
            .is_ok()
    );
    assert!(s.set_post_freeze_plugin_bypass(3, true).is_ok());

    let rev = match s.unfreeze_revert(UnfreezeRevertMode::FullRevertToSnapshot, false) {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(rev.preserved_post_freeze_slots, 0);
    assert_eq!(s.plugin_chain[2].parameters.get("drive_mdb"), Some(&250));
    assert!(!s.plugin_chain[3].bypassed);
}

#[test]
fn test_tail_render_auto_silence_and_hard_cap_clamping() {
    let s = make_session();
    let plan = match compute_tail_render_plan(
        44_100,
        10_000,
        100_000,
        &s.plugin_chain[..=1],
        &TailRenderPolicy::AutoSilenceFloor {
            threshold_mdb: -6_000,
            probe_window_ms: 500,
            detected_tail_ms: 8_000,
            hard_cap_ms: 6_000,
        },
    ) {
        Ok(p) => p,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(plan.clamped_by_cap);
    assert_eq!(plan.tail_ms, 6_000);
    assert_eq!(plan.tail_samples, 264_600);
    assert_eq!(plan.render_end_sample, 364_600);
    assert!(plan.summary_zh.contains("已按上限裁剪"));

    assert!(matches!(
        compute_tail_render_plan(
            48_000,
            0,
            48_000,
            &s.plugin_chain[..=1],
            &TailRenderPolicy::FixedMs(max_tail_duration_ms_limit() + 1),
        ),
        Err(FreezeSpecError::InvalidInput("尾音策略", _))
    ));
}

#[test]
fn test_sidechain_and_send_routing_conflict_detection() {
    let mut s = make_session();
    s.routing.sidechain_inputs.push(SidechainInputSpec {
        route_id: "sc-kick".to_string(),
        source_track_id: "track-kick".to_string(),
        target_slot_index: 1,
        enabled: true,
    });
    s.routing.sidechain_inputs.push(SidechainInputSpec {
        route_id: "sc-post".to_string(),
        source_track_id: "track-vox".to_string(),
        target_slot_index: 2,
        enabled: true,
    });
    s.routing.sends.push(SendRouteSpec {
        route_id: "send-delay".to_string(),
        target_bus_id: "bus-delay".to_string(),
        tap_point: SendTapPoint::PreFader,
        enabled: true,
        tap_slot_index: Some(0),
    });

    let report = match s.preview_routing_conflicts(1) {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(report.has_blocking_conflicts());
    assert_eq!(report.blocking_count, 2);
    assert!(matches!(
        s.begin_freeze(default_req()),
        Err(FreezeSpecError::RoutingConflictBlocked {
            blocking_count: 2,
            ..
        })
    ));
    assert_eq!(s.state, TrackFreezeState::Active);
}

#[test]
fn test_feedback_loop_and_downstream_dry_tap_block_freeze() {
    let mut s = make_session();
    let mut cycles = BTreeSet::new();
    cycles.insert("track-lead-01".to_string());
    s.routing.feedback_cycle_tracks = cycles;
    s.routing.downstream_taps.push(ExternalDownstreamTapSpec {
        consumer_track_id: "track-vocoder".to_string(),
        tap_slot_index: Some(0),
        requires_live_dry_signal: true,
    });

    let report = match s.preview_routing_conflicts(1) {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(report.blocking_count, 2);
    assert!(
        report
            .items
            .iter()
            .any(|i| i.kind == RoutingConflictKind::FeedbackLoopDetected)
    );
    assert!(
        report
            .items
            .iter()
            .any(|i| i.kind == RoutingConflictKind::DownstreamDryTapBroken)
    );
}

#[test]
fn test_routing_warning_policy_gate() {
    let mut s = make_session();
    s.routing.sends.push(SendRouteSpec {
        route_id: "send-aux".to_string(),
        target_bus_id: "bus-aux".to_string(),
        tap_point: SendTapPoint::PreFader,
        enabled: true,
        tap_slot_index: None,
    });

    assert!(matches!(
        s.begin_freeze(default_req()),
        Err(FreezeSpecError::RoutingConflictBlocked {
            blocking_count: 0,
            warning_count: 1,
            ..
        })
    ));
    let mut req = default_req();
    req.allow_routing_warnings = true;
    assert!(s.begin_freeze(req).is_ok());
    assert_eq!(s.state, TrackFreezeState::Freezing);
}

#[test]
fn test_abort_freeze_render_cleans_up_state_and_cache() {
    let mut s = make_session();
    assert!(s.begin_freeze(default_req()).is_ok());
    assert!(matches!(
        s.update_post_freeze_plugin_param(2, "drive_mdb", 123),
        Err(FreezeSpecError::MutationDeniedInTransientState(
            TrackFreezeState::Freezing
        ))
    ));
    assert!(s.abort_freeze_render("磁盘空间不足").is_ok());
    assert_eq!(s.state, TrackFreezeState::Active);
    assert!(s.active_snapshot.is_none());
    assert!(s.audio_cache.is_none());
}

#[test]
fn test_cpu_savings_estimation_positive_and_negative_cases() {
    let s = make_session();
    let report = match s.preview_cpu_savings(1, AudioBitDepth::Float32) {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(report.pre_freeze_cpu_milli, 8_400);
    assert_eq!(report.frozen_zone_plugin_cpu_milli, 7_300);
    assert_eq!(report.cache_playback_overhead_milli, 36);
    assert_eq!(report.net_saved_cpu_milli, 7_264);
    assert_eq!(report.pdc_latency_saved_samples, 384);
    assert!(report.recommended);

    let light = vec![make_slot(
        0,
        "util.gain",
        "增益",
        PluginSlotKind::UtilityProcessor,
        10,
        0,
        0,
    )];
    let low = match estimate_cpu_savings(&light, 0, 96_000, 2, AudioBitDepth::Float64) {
        Ok(r) => r,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(!low.recommended);
    assert!(low.net_saved_cpu_milli < 0);
    assert!(low.recommendation_zh.contains("不建议冻结"));
}

#[test]
fn test_dirty_state_tamper_detection_blocks_unfreeze() {
    let mut s = make_session();
    freeze_ok(&mut s, 0xdead_beef_cafe_1234);

    s.plugin_chain[0]
        .parameters
        .insert("mix_ppm".to_string(), 1);
    s.midi_clips[0].muted = true;
    s.automation_lanes[0].enabled = false;
    if let Some(cache) = s.audio_cache.as_mut() {
        cache.payload_bytes = cache.payload_bytes.saturating_add(16);
    }

    let audit = s.audit_dirty_state();
    assert!(!audit.clean);
    assert!(audit.violations.len() >= 4);
    assert!(
        audit
            .violations
            .iter()
            .any(|v| v.kind == IntegrityViolationKind::FrozenPluginSlotTampered)
    );
    assert!(
        audit
            .violations
            .iter()
            .any(|v| v.kind == IntegrityViolationKind::FrozenMidiClipTampered)
    );
    assert!(
        audit
            .violations
            .iter()
            .any(|v| v.kind == IntegrityViolationKind::FrozenAutomationLaneTampered)
    );
    assert!(
        audit
            .violations
            .iter()
            .any(|v| v.kind == IntegrityViolationKind::AudioCacheMetadataTampered)
    );

    assert!(matches!(
        s.unfreeze_revert(UnfreezeRevertMode::FullRevertToSnapshot, false),
        Err(FreezeSpecError::DirtyStateTamperDetected { .. })
    ));
    assert_eq!(s.state, TrackFreezeState::Frozen);

    assert!(
        s.unfreeze_revert(UnfreezeRevertMode::FullRevertToSnapshot, true)
            .is_ok()
    );
    assert_eq!(s.state, TrackFreezeState::Active);
    assert!(!s.midi_clips[0].muted);
    assert!(s.automation_lanes[0].enabled);
    assert_eq!(s.plugin_chain[0].parameters.get("mix_ppm"), Some(&500_000));
}

#[test]
fn test_snapshot_checksum_tamper_detection() {
    let mut s = make_session();
    freeze_ok(&mut s, 0x1234_5678);
    if let Some(snap) = s.active_snapshot.as_mut() {
        snap.snapshot_checksum ^= 0x00ff;
    }
    let audit = s.audit_dirty_state();
    assert!(!audit.clean);
    assert!(
        audit
            .violations
            .iter()
            .any(|v| v.kind == IntegrityViolationKind::SnapshotChecksumMismatch)
    );
    assert_ne!(
        audit.snapshot_checksum_recorded,
        audit.snapshot_checksum_recomputed
    );
}

#[test]
fn test_invalid_transitions_and_cache_mismatch_errors_in_chinese() {
    let mut s = make_session();
    let err_commit = s.commit_freeze_render("cache-x", 0x1234);
    assert!(matches!(
        err_commit,
        Err(FreezeSpecError::InvalidStateTransition { .. })
    ));
    if let Err(e) = err_commit {
        assert!(e.to_string().contains("非法状态迁移"));
    }

    assert!(s.begin_freeze(default_req()).is_ok());
    assert!(matches!(
        s.commit_freeze_render("cache-v1", 0),
        Err(FreezeSpecError::InvalidInput("音频校验和", _))
    ));
    let err_mismatch = s.commit_freeze_render("wrong-cache", 0xabcd);
    assert!(matches!(
        err_mismatch,
        Err(FreezeSpecError::CacheHandleMismatch { .. })
    ));
    if let Err(e) = err_mismatch {
        assert!(e.to_string().contains("冻结音频缓存句柄不匹配"));
    }
}

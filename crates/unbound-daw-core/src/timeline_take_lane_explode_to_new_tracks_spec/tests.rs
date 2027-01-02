use super::*;

fn sample_routing() -> ParentRoutingSnapshot {
    let mut sends = BTreeMap::new();
    sends.insert(
        SendSlotIndex(0),
        SendRoute {
            slot: SendSlotIndex(0),
            destination: BusId(101),
            gain_db: -6.0,
            pan: 0.25,
            tap_point: SendTapPoint::PostFader,
            muted: false,
            follow_main_pan: true,
        },
    );
    sends.insert(
        SendSlotIndex(1),
        SendRoute {
            slot: SendSlotIndex(1),
            destination: BusId(102),
            gain_db: -12.0,
            pan: 0.0,
            tap_point: SendTapPoint::PreFader,
            muted: true,
            follow_main_pan: false,
        },
    );

    let mut inserts = BTreeMap::new();
    inserts.insert(
        InsertSlotIndex(0),
        InsertSlotSpec {
            slot: InsertSlotIndex(0),
            plugin_identifier: String::from("unbound.eq.parametric"),
            state_hash: 0x1234_5678,
            bypass: InsertBypassState::Active,
        },
    );

    ParentRoutingSnapshot {
        output: OutputRoute::Bus(BusId(10)),
        channel_layout: ChannelLayout::Stereo,
        sends,
        inserts,
        gain_db: -3.5,
        pan: -0.1,
        polarity_inverted: true,
        record_armed: true,
        input_monitor: true,
        folder_id: Some(FolderId(7)),
        color_token_index: 4,
    }
}

fn sample_source_track() -> SourceTrackSpec {
    let mut lanes = BTreeMap::new();

    let mut clips_a = BTreeMap::new();
    clips_a.insert(
        TakeClipId(1),
        TakeClipSpec {
            clip_id: TakeClipId(1),
            start_tick: 0,
            end_tick: 1920,
            source_offset_frames: 0,
            gain_db: 0.0,
            muted: false,
            active_in_comp: true,
            label: String::from("主歌第一遍"),
        },
    );
    lanes.insert(
        TakeLaneId(11),
        TakeLaneSpec {
            lane_id: TakeLaneId(11),
            order_index: 0,
            label: String::from("主唱甲"),
            muted: false,
            soloed: false,
            has_active_comp_region: true,
            clips: clips_a,
        },
    );

    let mut clips_b = BTreeMap::new();
    clips_b.insert(
        TakeClipId(2),
        TakeClipSpec {
            clip_id: TakeClipId(2),
            start_tick: 0,
            end_tick: 1920,
            source_offset_frames: 48000,
            gain_db: -1.0,
            muted: true,
            active_in_comp: false,
            label: String::from("主歌第二遍"),
        },
    );
    lanes.insert(
        TakeLaneId(12),
        TakeLaneSpec {
            lane_id: TakeLaneId(12),
            order_index: 1,
            label: String::from("主唱乙"),
            muted: true,
            soloed: false,
            has_active_comp_region: false,
            clips: clips_b,
        },
    );

    let mut clips_c = BTreeMap::new();
    clips_c.insert(
        TakeClipId(3),
        TakeClipSpec {
            clip_id: TakeClipId(3),
            start_tick: 960,
            end_tick: 2880,
            source_offset_frames: 96000,
            gain_db: 1.5,
            muted: false,
            active_in_comp: false,
            label: String::from("副歌备选"),
        },
    );
    lanes.insert(
        TakeLaneId(13),
        TakeLaneSpec {
            lane_id: TakeLaneId(13),
            order_index: 2,
            label: String::from("主唱丙"),
            muted: false,
            soloed: false,
            has_active_comp_region: false,
            clips: clips_c,
        },
    );

    SourceTrackSpec {
        track_id: TrackId(1),
        name: String::from("主唱轨"),
        locked: false,
        frozen: false,
        muted: false,
        routing: sample_routing(),
        lanes,
    }
}

fn sample_request() -> ExplodeRequest {
    ExplodeRequest {
        source_track: sample_source_track(),
        selection: ExplodeSelection::AllLanes,
        child_mute_policy: ChildMutePolicy::InheritLaneMute,
        source_action: SourceTrackAction::MuteSource,
        routing_policy: RoutingCopyPolicy::default(),
        naming_policy: TrackNamingPolicy::default(),
        next_track_id_start: 100,
        next_clip_id_start: 500,
    }
}

#[test]
fn explode_all_lanes_inherits_mutes_and_duplicates_routing() {
    let request = sample_request();
    let plan = match plan_take_lane_explode(&request) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };

    assert_eq!(plan.summary.selected_lane_count, 3);
    assert_eq!(plan.summary.skipped_lane_count, 0);
    assert_eq!(plan.summary.created_track_count, 3);
    assert_eq!(plan.summary.copied_clip_count, 3);
    assert_eq!(plan.summary.muted_child_track_count, 1);
    assert_eq!(plan.summary.unmuted_child_track_count, 2);
    assert_eq!(plan.summary.copied_send_count, 6);
    assert_eq!(plan.summary.copied_insert_count, 3);
    assert!(plan.source_post_state.muted);
    assert!(!plan.source_post_state.archived);

    let first = &plan.child_tracks[0];
    assert_eq!(first.track_id, TrackId(100));
    assert_eq!(first.name, "录音轨 - T1 - 主唱甲");
    assert!(!first.muted);
    assert_eq!(first.mute_reason, MuteInheritanceReason::InheritedFromLane);
    assert_eq!(first.routing.output, OutputRoute::Bus(BusId(10)));
    assert!(!first.routing.record_armed);
    assert!(!first.routing.input_monitor);
    assert!(first.routing.polarity_inverted);
    assert_eq!(first.routing.folder_id, Some(FolderId(7)));

    let second = &plan.child_tracks[1];
    assert_eq!(second.track_id, TrackId(101));
    assert!(second.muted);
    assert_eq!(second.mute_reason, MuteInheritanceReason::InheritedFromLane);
    assert!(verify_undo_restoration(
        &request.source_track,
        &plan.undo_snapshot
    ));
}

#[test]
fn parent_muted_overrides_lane_mute_when_inheriting() {
    let mut request = sample_request();
    request.source_track.muted = true;
    let plan = match plan_take_lane_explode(&request) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(plan.summary.muted_child_track_count, 3);
    for child in &plan.child_tracks {
        assert!(child.muted);
        assert_eq!(
            child.mute_reason,
            MuteInheritanceReason::ParentTrackWasMuted
        );
    }
}

#[test]
fn mute_non_active_takes_policy_keeps_comp_active_lane_open() {
    let mut request = sample_request();
    request.child_mute_policy = ChildMutePolicy::MuteNonActiveTakes;
    let plan = match plan_take_lane_explode(&request) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert!(!plan.child_tracks[0].muted);
    assert_eq!(
        plan.child_tracks[0].mute_reason,
        MuteInheritanceReason::InheritedFromLane
    );
    assert!(plan.child_tracks[1].muted);
    assert_eq!(
        plan.child_tracks[1].mute_reason,
        MuteInheritanceReason::MutedBecauseNotActiveTake
    );
    assert!(plan.child_tracks[2].muted);
    assert_eq!(
        plan.child_tracks[2].mute_reason,
        MuteInheritanceReason::MutedBecauseNotActiveTake
    );
}

#[test]
fn unmute_all_and_mute_all_policies_work_deterministically() {
    let mut request = sample_request();
    request.source_track.muted = true;
    request.child_mute_policy = ChildMutePolicy::UnmuteAllExploded;
    let open_plan = match plan_take_lane_explode(&request) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(open_plan.summary.unmuted_child_track_count, 3);
    assert!(open_plan.child_tracks.iter().all(|c| !c.muted));

    request.child_mute_policy = ChildMutePolicy::MuteAllExploded;
    let muted_plan = match plan_take_lane_explode(&request) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(muted_plan.summary.muted_child_track_count, 3);
    assert!(muted_plan.child_tracks.iter().all(|c| c.muted));
}

#[test]
fn selective_explode_and_mute_only_exploded_lanes() {
    let mut request = sample_request();
    let mut chosen = BTreeSet::new();
    chosen.insert(TakeLaneId(11));
    chosen.insert(TakeLaneId(13));
    request.selection = ExplodeSelection::Explicit(chosen.clone());
    request.source_action = SourceTrackAction::MuteOnlyExplodedLanes;

    let plan = match plan_take_lane_explode(&request) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(plan.summary.selected_lane_count, 2);
    assert_eq!(plan.summary.skipped_lane_count, 1);
    assert!(!plan.source_post_state.muted);
    assert_eq!(plan.source_post_state.muted_lane_ids, chosen);
}

#[test]
fn routing_copy_policy_filters_sends_inserts_and_submix_output() {
    let mut request = sample_request();
    request.routing_policy = RoutingCopyPolicy {
        output_mode: OutputCopyMode::RouteToParentSubmix(BusId(88)),
        copy_sends: false,
        copy_inserts: false,
        copy_gain_pan: false,
        copy_polarity: false,
        disarm_recording: false,
        disable_input_monitor: false,
        inherit_folder: false,
    };
    let plan = match plan_take_lane_explode(&request) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    let routing = &plan.child_tracks[0].routing;
    assert_eq!(routing.output, OutputRoute::Bus(BusId(88)));
    assert!(routing.sends.is_empty());
    assert!(routing.inserts.is_empty());
    assert_eq!(routing.gain_db, 0.0);
    assert_eq!(routing.pan, 0.0);
    assert!(!routing.polarity_inverted);
    assert!(routing.record_armed);
    assert!(routing.input_monitor);
    assert_eq!(routing.folder_id, None);
}

#[test]
fn error_guards_cover_locked_frozen_empty_and_invalid_inputs() {
    let mut locked = sample_request();
    locked.source_track.locked = true;
    assert_eq!(
        plan_take_lane_explode(&locked),
        Err(ExplodeSpecError::SourceTrackLocked(TrackId(1)))
    );

    let mut frozen = sample_request();
    frozen.source_track.frozen = true;
    assert_eq!(
        plan_take_lane_explode(&frozen),
        Err(ExplodeSpecError::SourceTrackFrozen(TrackId(1)))
    );

    let mut empty_lanes = sample_request();
    empty_lanes.source_track.lanes.clear();
    assert_eq!(
        plan_take_lane_explode(&empty_lanes),
        Err(ExplodeSpecError::EmptyTakeLanes)
    );

    let mut empty_prefix = sample_request();
    empty_prefix.naming_policy.prefix = String::from("   ");
    assert_eq!(
        plan_take_lane_explode(&empty_prefix),
        Err(ExplodeSpecError::EmptyTrackPrefix)
    );

    let mut bad_gain = sample_request();
    bad_gain.source_track.routing.gain_db = f64::NAN;
    assert_eq!(
        plan_take_lane_explode(&bad_gain),
        Err(ExplodeSpecError::NonFiniteGainOrPan)
    );

    let mut bad_channels = sample_request();
    bad_channels.source_track.routing.channel_layout = ChannelLayout::Custom(0);
    assert_eq!(
        plan_take_lane_explode(&bad_channels),
        Err(ExplodeSpecError::InvalidChannelCount)
    );

    let mut dup_order = sample_request();
    if let Some(lane) = dup_order.source_track.lanes.get_mut(&TakeLaneId(12)) {
        lane.order_index = 0;
    }
    assert_eq!(
        plan_take_lane_explode(&dup_order),
        Err(ExplodeSpecError::DuplicateLaneOrder(0))
    );

    let mut missing_lane = sample_request();
    let mut ids = BTreeSet::new();
    ids.insert(TakeLaneId(999));
    missing_lane.selection = ExplodeSelection::Explicit(ids);
    assert_eq!(
        plan_take_lane_explode(&missing_lane),
        Err(ExplodeSpecError::LaneNotFound(TakeLaneId(999)))
    );

    let limited = plan_take_lane_explode_with_limit(&sample_request(), 2);
    assert_eq!(
        limited,
        Err(ExplodeSpecError::TooManyLanes {
            actual: 3,
            limit: 2
        })
    );
}

#[test]
fn plan_digest_is_deterministic_and_sensitive_to_mute_changes() {
    let req_a = sample_request();
    let plan_a1 = match plan_take_lane_explode(&req_a) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    let plan_a2 = match plan_take_lane_explode(&req_a) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(compute_plan_digest(&plan_a1), compute_plan_digest(&plan_a2));

    let mut req_b = sample_request();
    req_b.child_mute_policy = ChildMutePolicy::UnmuteAllExploded;
    let plan_b = match plan_take_lane_explode(&req_b) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_ne!(compute_plan_digest(&plan_a1), compute_plan_digest(&plan_b));
}

#[test]
fn chinese_error_messages_and_default_limit_check() {
    assert_eq!(default_max_lanes(), 128);
    let err_text = ExplodeSpecError::SourceTrackLocked(TrackId(9)).to_string();
    assert!(err_text.contains("锁定"));
    assert!(err_text.contains("9"));
    let overflow_text = ExplodeSpecError::TrackIdOverflow.to_string();
    assert!(overflow_text.contains("溢出"));
}

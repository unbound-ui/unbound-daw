use unbound_daw::bridge::{
    BounceInPlaceUiRequest, ShellEngineBridge, UiEngineBridge, UiEngineCommand,
};
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::timebase::PPQ;

fn first_track_id(bridge: &ShellEngineBridge) -> TrackId {
    *bridge
        .active_project()
        .tracks
        .keys()
        .next()
        .expect("demo project must contain at least one track")
}

fn is_valid_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[test]
fn freeze_write_protection_and_unfreeze_lifecycle() {
    let mut bridge = ShellEngineBridge::new().unwrap();
    let track_id = first_track_id(&bridge);
    let initial_clip_count = bridge.active_project().tracks[&track_id].clips.len();
    assert!(matches!(
        bridge.active_project().tracks[&track_id].freeze_state,
        TrackFreezeState::Unfrozen
    ));

    let frozen = bridge.freeze_track(track_id).unwrap();
    assert_eq!(frozen.track_id, track_id);
    assert!(frozen.is_frozen);
    assert!(frozen.frozen_duration_secs.unwrap_or(0.0) > 0.0);
    assert!(frozen.estimated_cpu_saving_pct <= 100);
    assert!(!frozen.freeze_recommended);

    let project_after_freeze = bridge.active_project();
    let meta = match &project_after_freeze.tracks[&track_id].freeze_state {
        TrackFreezeState::Frozen(meta) => meta.clone(),
        TrackFreezeState::Unfrozen => panic!("track should be frozen"),
    };
    assert!(is_valid_sha256_hex(&meta.sha256_hex));
    assert!(meta.frame_count > 0);
    assert!(
        project_after_freeze
            .audio_assets
            .contains_key(&meta.asset_id)
    );
    assert!(bridge.waveform_peaks().contains_key(&meta.asset_id));

    let dup_err = bridge.freeze_track(track_id).unwrap_err();
    assert!(
        dup_err.contains("已处于冻结状态"),
        "unexpected err: {dup_err}"
    );

    let protected_err = bridge
        .bounce_track_in_place(BounceInPlaceUiRequest {
            track_id,
            replace_in_place: true,
            tail_seconds: 1.0,
            range_ticks: None,
        })
        .unwrap_err();
    assert!(
        protected_err.contains("已冻结"),
        "unexpected write-protect err: {protected_err}"
    );
    assert_eq!(
        bridge.active_project().tracks[&track_id].clips.len(),
        initial_clip_count
    );

    bridge.unfreeze_track(track_id).unwrap();
    assert!(matches!(
        bridge.active_project().tracks[&track_id].freeze_state,
        TrackFreezeState::Unfrozen
    ));
    assert_eq!(
        bridge.active_project().tracks[&track_id].clips.len(),
        initial_clip_count
    );

    let unfreeze_again = bridge.unfreeze_track(track_id).unwrap_err();
    assert!(
        unfreeze_again.contains("未冻结"),
        "unexpected unfreeze err: {unfreeze_again}"
    );

    let missing_err = bridge.freeze_track(TrackId::new(999_999)).unwrap_err();
    assert!(
        missing_err.contains("不存在"),
        "unexpected missing track err: {missing_err}"
    );
}

#[test]
fn bounce_track_in_place_new_track_and_replace_modes() {
    let mut bridge = ShellEngineBridge::new().unwrap();
    let track_id = first_track_id(&bridge);
    let initial_tracks = bridge.active_project().tracks.len();
    let initial_clips = bridge.active_project().tracks[&track_id].clips.len();

    let created_id = bridge
        .bounce_track_in_place(BounceInPlaceUiRequest {
            track_id,
            replace_in_place: false,
            tail_seconds: 1.5,
            range_ticks: Some((0, PPQ * 4)),
        })
        .unwrap();
    assert_ne!(created_id, track_id);

    let after_new_track = bridge.active_project();
    assert_eq!(after_new_track.tracks.len(), initial_tracks + 1);
    assert!(after_new_track.tracks[&track_id].mute);
    assert_eq!(after_new_track.tracks[&track_id].clips.len(), initial_clips);

    let bounced_track = &after_new_track.tracks[&created_id];
    assert!(!bounced_track.mute);
    assert_eq!(bounced_track.audio_clips.len(), 1);
    let bounced_clip = bounced_track.audio_clips.values().next().unwrap();
    let bounced_asset = after_new_track
        .audio_assets
        .get(&bounced_clip.asset_id)
        .expect("bounced asset must be registered");
    let digest = bounced_asset
        .extra_fields
        .get("sha256_hex")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    assert!(is_valid_sha256_hex(digest));
    assert!(bridge.waveform_peaks().contains_key(&bounced_clip.asset_id));

    let mut replace_bridge = ShellEngineBridge::new().unwrap();
    let replace_track_id = first_track_id(&replace_bridge);
    let orig_midi_clips = replace_bridge.active_project().tracks[&replace_track_id]
        .clips
        .len();
    let target_id = replace_bridge
        .bounce_track_in_place(BounceInPlaceUiRequest {
            track_id: replace_track_id,
            replace_in_place: true,
            tail_seconds: 1.0,
            range_ticks: None,
        })
        .unwrap();
    assert_eq!(target_id, replace_track_id);
    assert!(
        replace_bridge.active_project().tracks[&replace_track_id]
            .clips
            .is_empty()
    );
    assert_eq!(
        replace_bridge.active_project().tracks[&replace_track_id]
            .audio_clips
            .len(),
        1
    );

    let _ = replace_bridge.dispatch(UiEngineCommand::Undo).unwrap();
    assert_eq!(
        replace_bridge.active_project().tracks[&replace_track_id]
            .clips
            .len(),
        orig_midi_clips
    );
    assert!(
        replace_bridge.active_project().tracks[&replace_track_id]
            .audio_clips
            .is_empty()
    );

    let bad_tail = replace_bridge
        .bounce_track_in_place(BounceInPlaceUiRequest {
            track_id: replace_track_id,
            replace_in_place: true,
            tail_seconds: 12.0,
            range_ticks: None,
        })
        .unwrap_err();
    assert!(
        bad_tail.contains("尾音时长"),
        "unexpected tail err: {bad_tail}"
    );

    let bad_range = replace_bridge
        .bounce_track_in_place(BounceInPlaceUiRequest {
            track_id: replace_track_id,
            replace_in_place: true,
            tail_seconds: 1.0,
            range_ticks: Some((1920, 960)),
        })
        .unwrap_err();
    assert!(
        bad_range.contains("并轨区间"),
        "unexpected range err: {bad_range}"
    );
}

#[test]
fn analyze_track_stems_and_freeze_determinism() {
    let mut bridge_a = ShellEngineBridge::new().unwrap();
    let mut bridge_b = ShellEngineBridge::new().unwrap();
    let track_id = first_track_id(&bridge_a);

    let stems_first = bridge_a.analyze_track_stems();
    let stems_second = bridge_a.analyze_track_stems();
    assert_eq!(stems_first, stems_second);
    assert_eq!(stems_first.len(), bridge_a.active_project().tracks.len());
    for stem in &stems_first {
        assert!(stem.lufs_integrated.is_finite());
        assert!(stem.true_peak_dbtp.is_finite());
    }
    let pre_freeze_nodes = stems_first
        .iter()
        .find(|s| s.track_id == track_id)
        .unwrap()
        .active_dsp_nodes;
    assert!(pre_freeze_nodes > 0);

    let snap_a = bridge_a.freeze_track(track_id).unwrap();
    let snap_b = bridge_b.freeze_track(track_id).unwrap();
    assert_eq!(snap_a, snap_b);

    let meta_a = match &bridge_a.active_project().tracks[&track_id].freeze_state {
        TrackFreezeState::Frozen(m) => m.clone(),
        TrackFreezeState::Unfrozen => panic!("expected frozen"),
    };
    let meta_b = match &bridge_b.active_project().tracks[&track_id].freeze_state {
        TrackFreezeState::Frozen(m) => m.clone(),
        TrackFreezeState::Unfrozen => panic!("expected frozen"),
    };
    assert_eq!(meta_a.sha256_hex, meta_b.sha256_hex);
    assert_eq!(meta_a.frame_count, meta_b.frame_count);
    assert_eq!(meta_a.tail_frames, meta_b.tail_frames);

    let frozen_stems = bridge_a.analyze_track_stems();
    let frozen_entry = frozen_stems
        .iter()
        .find(|s| s.track_id == track_id)
        .unwrap();
    assert_eq!(frozen_entry.active_dsp_nodes, 0);
    assert!(frozen_entry.lufs_integrated.is_finite());
    assert!(frozen_entry.true_peak_dbtp.is_finite());

    bridge_a.unfreeze_track(track_id).unwrap();
    let restored_stems = bridge_a.analyze_track_stems();
    let restored_entry = restored_stems
        .iter()
        .find(|s| s.track_id == track_id)
        .unwrap();
    assert_eq!(restored_entry.active_dsp_nodes, pre_freeze_nodes);
}

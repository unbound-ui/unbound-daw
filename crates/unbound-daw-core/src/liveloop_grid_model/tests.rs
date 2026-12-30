use std::collections::{BTreeMap, BTreeSet};

use super::{
    FollowActionKind, FollowActionRule, LIVELOOP_GRID_EXTRA_FIELD_KEY,
    LIVELOOP_GRID_SCHEMA_VERSION, LIVELOOP_MAX_SCENES, LIVELOOP_MAX_TRACKS, LiveLoopGridError,
    LiveLoopWorkstation, LoopClipSlot, LoopClipState, LoopQuantizeGrid, LoopSceneSpec,
    LoopTrackSpec,
};

fn sample_track(track_id: &str) -> LoopTrackSpec {
    LoopTrackSpec {
        track_id: track_id.to_string(),
        display_name: format!("轨道-{track_id}"),
        color_slot: 1,
        armed: false,
        muted: false,
        soloed: false,
        monitor_through: false,
        choke_group: None,
        gain_db: 0.0,
    }
}

fn sample_slot(clip_id: &str) -> LoopClipSlot {
    LoopClipSlot {
        clip_id: clip_id.to_string(),
        display_name: format!("片段-{clip_id}"),
        bars: 4,
        quantize: LoopQuantizeGrid::Bar1,
        feedback_db: -3.0,
        reverse: false,
        state: LoopClipState::Playing,
        choke_group: Some("drums".to_string()),
        follow_action: None,
    }
}

fn sample_scene(
    scene_id: &str,
    index: u32,
    slots: BTreeMap<String, LoopClipSlot>,
) -> LoopSceneSpec {
    LoopSceneSpec {
        scene_id: scene_id.to_string(),
        display_name: format!("场景-{scene_id}"),
        index,
        override_bpm: None,
        launch_quantize: LoopQuantizeGrid::Bar4,
        slots,
    }
}

fn sample_workstation() -> LiveLoopWorkstation {
    let mut slots_a = BTreeMap::new();
    slots_a.insert("t1".to_string(), sample_slot("c1"));
    slots_a.insert("t2".to_string(), sample_slot("c2"));

    let mut slots_b = BTreeMap::new();
    let mut slot_with_follow = sample_slot("c3");
    slot_with_follow.follow_action = Some(FollowActionRule {
        trigger_after_cycles: 2,
        primary_action: FollowActionKind::JumpToScene,
        primary_target_scene: Some("s1".to_string()),
        secondary_action: FollowActionKind::NextScene,
        secondary_target_scene: None,
        secondary_chance_pct: 25,
    });
    slots_b.insert("t1".to_string(), slot_with_follow);

    let mut tags = BTreeSet::new();
    tags.insert("live".to_string());
    tags.insert("synth".to_string());

    LiveLoopWorkstation {
        schema_version: LIVELOOP_GRID_SCHEMA_VERSION,
        session_id: "ws-001".to_string(),
        master_bpm: 124.0,
        time_sig_num: 4,
        time_sig_den: 4,
        global_quantize: LoopQuantizeGrid::Bar1,
        tracks: vec![sample_track("t1"), sample_track("t2")],
        scenes: vec![
            sample_scene("s1", 0, slots_a),
            sample_scene("s2", 1, slots_b),
        ],
        active_scene_id: Some("s1".to_string()),
        tags,
    }
}

#[test]
fn default_workstation_passes_validate() -> Result<(), LiveLoopGridError> {
    let ws = LiveLoopWorkstation::default();
    ws.validate()?;
    let sample = sample_workstation();
    sample.validate()
}

#[test]
fn too_many_tracks_and_scenes_rejected() {
    let ws = LiveLoopWorkstation {
        tracks: (0..=LIVELOOP_MAX_TRACKS)
            .map(|i| sample_track(&format!("t{i}")))
            .collect(),
        ..Default::default()
    };
    assert_eq!(
        ws.validate(),
        Err(LiveLoopGridError::TooManyTracks {
            count: LIVELOOP_MAX_TRACKS + 1,
            max: LIVELOOP_MAX_TRACKS,
        })
    );

    let ws_scenes = LiveLoopWorkstation {
        scenes: (0..=LIVELOOP_MAX_SCENES)
            .map(|i| sample_scene(&format!("s{i}"), i as u32, BTreeMap::new()))
            .collect(),
        ..Default::default()
    };
    assert_eq!(
        ws_scenes.validate(),
        Err(LiveLoopGridError::TooManyScenes {
            count: LIVELOOP_MAX_SCENES + 1,
            max: LIVELOOP_MAX_SCENES,
        })
    );
}

#[test]
fn duplicate_track_and_scene_ids_rejected() {
    let ws = LiveLoopWorkstation {
        tracks: vec![sample_track("dup-t"), sample_track("dup-t")],
        ..Default::default()
    };
    assert_eq!(
        ws.validate(),
        Err(LiveLoopGridError::DuplicateTrackId {
            track_id: "dup-t".to_string(),
        })
    );

    let ws_scene = LiveLoopWorkstation {
        scenes: vec![
            sample_scene("dup-s", 0, BTreeMap::new()),
            sample_scene("dup-s", 1, BTreeMap::new()),
        ],
        ..Default::default()
    };
    assert_eq!(
        ws_scene.validate(),
        Err(LiveLoopGridError::DuplicateSceneId {
            scene_id: "dup-s".to_string(),
        })
    );
}

#[test]
fn dangling_track_and_scene_references_rejected() {
    let mut ws_unknown_track = sample_workstation();
    if let Some(scene) = ws_unknown_track.scenes.first_mut() {
        scene
            .slots
            .insert("missing-track".to_string(), sample_slot("cx"));
    }
    assert_eq!(
        ws_unknown_track.validate(),
        Err(LiveLoopGridError::UnknownTrack {
            track_id: "missing-track".to_string(),
        })
    );

    let mut ws_unknown_active = sample_workstation();
    ws_unknown_active.active_scene_id = Some("missing-scene".to_string());
    assert_eq!(
        ws_unknown_active.validate(),
        Err(LiveLoopGridError::UnknownScene {
            scene_id: "missing-scene".to_string(),
        })
    );

    let mut ws_unknown_follow = sample_workstation();
    if let Some(scene) = ws_unknown_follow.scenes.get_mut(1)
        && let Some(slot) = scene.slots.get_mut("t1")
        && let Some(rule) = slot.follow_action.as_mut()
    {
        rule.primary_target_scene = Some("ghost-scene".to_string());
    }
    assert_eq!(
        ws_unknown_follow.validate(),
        Err(LiveLoopGridError::UnknownScene {
            scene_id: "ghost-scene".to_string(),
        })
    );
}

#[test]
fn bpm_boundary_and_non_finite_checked() -> Result<(), LiveLoopGridError> {
    let mut ws = LiveLoopWorkstation {
        master_bpm: 20.0,
        ..Default::default()
    };
    ws.validate()?;
    ws.master_bpm = 300.0;
    ws.validate()?;

    for bad_bpm in [
        19.9_f32,
        300.1_f32,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        ws.master_bpm = bad_bpm;
        assert!(matches!(
            ws.validate(),
            Err(LiveLoopGridError::InvalidBpm { .. })
        ));
    }

    let mut ws_override = sample_workstation();
    if let Some(scene) = ws_override.scenes.first_mut() {
        scene.override_bpm = Some(301.0);
    }
    assert!(matches!(
        ws_override.validate(),
        Err(LiveLoopGridError::InvalidBpm { .. })
    ));
    Ok(())
}

#[test]
fn invalid_time_signature_rejected() {
    let mut ws = LiveLoopWorkstation {
        time_sig_num: 0,
        ..Default::default()
    };
    assert_eq!(
        ws.validate(),
        Err(LiveLoopGridError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4,
        })
    );

    ws.time_sig_num = 4;
    ws.time_sig_den = 3;
    assert_eq!(
        ws.validate(),
        Err(LiveLoopGridError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        })
    );
}

#[test]
fn invalid_clip_bars_rejected() {
    for bad_bars in [0_u16, 65_u16] {
        let mut ws = sample_workstation();
        if let Some(scene) = ws.scenes.first_mut()
            && let Some(slot) = scene.slots.get_mut("t1")
        {
            slot.bars = bad_bars;
        }
        assert_eq!(
            ws.validate(),
            Err(LiveLoopGridError::InvalidClipBars { bars: bad_bars })
        );
    }
}

#[test]
fn invalid_feedback_gain_rejected() -> Result<(), LiveLoopGridError> {
    let mut ws = sample_workstation();
    if let Some(scene) = ws.scenes.first_mut()
        && let Some(slot) = scene.slots.get_mut("t1")
    {
        slot.feedback_db = -60.0;
    }
    ws.validate()?;

    if let Some(scene) = ws.scenes.first_mut()
        && let Some(slot) = scene.slots.get_mut("t1")
    {
        slot.feedback_db = 0.0;
    }
    ws.validate()?;

    for bad_fb in [0.1_f32, -60.1_f32, f32::NAN, f32::INFINITY] {
        let mut bad = sample_workstation();
        if let Some(scene) = bad.scenes.first_mut()
            && let Some(slot) = scene.slots.get_mut("t1")
        {
            slot.feedback_db = bad_fb;
        }
        assert!(matches!(
            bad.validate(),
            Err(LiveLoopGridError::InvalidFeedbackGain { .. })
        ));
    }
    Ok(())
}

#[test]
fn canonical_json_roundtrip_equals_original() -> Result<(), LiveLoopGridError> {
    let ws = sample_workstation();
    let encoded = ws.to_canonical_json()?;
    let decoded = LiveLoopWorkstation::from_canonical_json(&encoded)?;
    assert_eq!(decoded, ws);
    Ok(())
}

#[test]
fn fnv1a_digest_is_deterministic_across_insertion_order() -> Result<(), LiveLoopGridError> {
    let ws1 = sample_workstation();

    let mut ws2 = sample_workstation();
    if let Some(scene) = ws2.scenes.first_mut() {
        let mut reordered = BTreeMap::new();
        reordered.insert("t2".to_string(), sample_slot("c2"));
        reordered.insert("t1".to_string(), sample_slot("c1"));
        scene.slots = reordered;
    }
    if let Some(track) = ws2.tracks.first_mut() {
        track.gain_db = -0.0;
    }

    let d1 = ws1.fnv1a_digest()?;
    let d1_repeat = ws1.fnv1a_digest()?;
    let d2 = ws2.fnv1a_digest()?;
    assert_eq!(d1, d1_repeat);
    assert_eq!(d1, d2);
    Ok(())
}

#[test]
fn extract_extra_fields_json_uses_exact_key() -> Result<(), LiveLoopGridError> {
    let ws = sample_workstation();
    let (key, payload) = ws.extract_extra_fields_json()?;
    assert_eq!(key, LIVELOOP_GRID_EXTRA_FIELD_KEY);
    assert_eq!(key, "liveloop_grid_model_v1");
    assert_eq!(LiveLoopWorkstation::from_canonical_json(&payload)?, ws);
    Ok(())
}

#[test]
fn schema_version_mismatch_rejected() {
    let ws = LiveLoopWorkstation {
        schema_version: 2,
        ..Default::default()
    };
    assert_eq!(
        ws.validate(),
        Err(LiveLoopGridError::SchemaVersionMismatch {
            expected: LIVELOOP_GRID_SCHEMA_VERSION,
            actual: 2,
        })
    );
}

#[path = "../src/liveloop_grid_model/mod.rs"]
mod liveloop_grid_model;

use std::collections::{BTreeMap, BTreeSet};

use liveloop_grid_model::{
    FollowActionKind, FollowActionRule, LIVELOOP_GRID_EXTRA_FIELD_KEY,
    LIVELOOP_GRID_SCHEMA_VERSION, LIVELOOP_MAX_FOLLOW_CHAIN, LIVELOOP_MAX_SCENES,
    LIVELOOP_MAX_TRACKS, LiveLoopGridError, LiveLoopWorkstation, LoopClipSlot, LoopClipState,
    LoopQuantizeGrid, LoopSceneSpec, LoopTrackSpec,
};

fn build_track(track_id: &str, color_slot: u8) -> LoopTrackSpec {
    LoopTrackSpec {
        track_id: track_id.to_string(),
        display_name: format!("轨道-{track_id}"),
        color_slot,
        armed: false,
        muted: false,
        soloed: false,
        monitor_through: false,
        choke_group: None,
        gain_db: 0.0,
    }
}

fn build_slot(clip_id: &str, state: LoopClipState, choke_group: Option<&str>) -> LoopClipSlot {
    LoopClipSlot {
        clip_id: clip_id.to_string(),
        display_name: format!("片段-{clip_id}"),
        bars: 4,
        quantize: LoopQuantizeGrid::Bar1,
        feedback_db: -3.0,
        reverse: false,
        state,
        choke_group: choke_group.map(str::to_string),
        follow_action: None,
    }
}

fn build_scene(
    scene_id: &str,
    index: u32,
    launch_quantize: LoopQuantizeGrid,
    override_bpm: Option<f32>,
    slots: BTreeMap<String, LoopClipSlot>,
) -> LoopSceneSpec {
    LoopSceneSpec {
        scene_id: scene_id.to_string(),
        display_name: format!("场景-{scene_id}"),
        index,
        override_bpm,
        launch_quantize,
        slots,
    }
}

fn build_rich_workstation() -> LiveLoopWorkstation {
    let mut s1_slots = BTreeMap::new();
    s1_slots.insert(
        "t1".to_string(),
        build_slot("c1", LoopClipState::Playing, Some("drums")),
    );
    s1_slots.insert(
        "t2".to_string(),
        build_slot("c2", LoopClipState::Stopped, Some("drums")),
    );
    s1_slots.insert(
        "t3".to_string(),
        build_slot("c3", LoopClipState::Armed, None),
    );

    let mut s2_slots = BTreeMap::new();
    let mut chain_slot = build_slot("c4", LoopClipState::Playing, Some("lead"));
    chain_slot.follow_action = Some(FollowActionRule {
        trigger_after_cycles: 2,
        primary_action: FollowActionKind::JumpToScene,
        primary_target_scene: Some("s3".to_string()),
        secondary_action: FollowActionKind::PrevScene,
        secondary_target_scene: Some("s1".to_string()),
        secondary_chance_pct: 30,
    });
    s2_slots.insert("t1".to_string(), chain_slot);

    let mut s3_slots = BTreeMap::new();
    let mut loop_back = build_slot("c5", LoopClipState::QueuedPlay, None);
    loop_back.reverse = true;
    loop_back.follow_action = Some(FollowActionRule {
        trigger_after_cycles: 1,
        primary_action: FollowActionKind::NextScene,
        primary_target_scene: Some("s1".to_string()),
        secondary_action: FollowActionKind::ToggleReverse,
        secondary_target_scene: None,
        secondary_chance_pct: 50,
    });
    s3_slots.insert("t2".to_string(), loop_back);

    let mut tags = BTreeSet::new();
    tags.insert("live".to_string());
    tags.insert("studio".to_string());
    tags.insert("电子现场".to_string());

    let mut t1 = build_track("t1", 1);
    t1.armed = true;
    t1.choke_group = Some("drums".to_string());

    let mut t2 = build_track("t2", 2);
    t2.muted = true;
    t2.monitor_through = true;

    let mut t3 = build_track("t3", 3);
    t3.soloed = true;
    t3.gain_db = -1.5;

    LiveLoopWorkstation {
        schema_version: LIVELOOP_GRID_SCHEMA_VERSION,
        session_id: "suite-session-01".to_string(),
        master_bpm: 128.0,
        time_sig_num: 4,
        time_sig_den: 4,
        global_quantize: LoopQuantizeGrid::Bar1,
        tracks: vec![t1, t2, t3],
        scenes: vec![
            build_scene("s1", 0, LoopQuantizeGrid::Bar4, None, s1_slots),
            build_scene("s2", 1, LoopQuantizeGrid::Bar2, Some(132.5), s2_slots),
            build_scene("s3", 2, LoopQuantizeGrid::Immediate, Some(96.0), s3_slots),
        ],
        active_scene_id: Some("s1".to_string()),
        tags,
    }
}

fn build_dense_max_grid() -> LiveLoopWorkstation {
    let tracks: Vec<LoopTrackSpec> = (0..LIVELOOP_MAX_TRACKS)
        .map(|i| build_track(&format!("track-{i:02}"), (i % 16) as u8))
        .collect();
    let scenes: Vec<LoopSceneSpec> = (0..LIVELOOP_MAX_SCENES)
        .map(|s| {
            let mut slots = BTreeMap::new();
            for t in 0..LIVELOOP_MAX_TRACKS {
                let state = match (s + t) % 8 {
                    0 => LoopClipState::Empty,
                    1 => LoopClipState::Armed,
                    2 => LoopClipState::Recording,
                    3 => LoopClipState::Overdubbing,
                    4 => LoopClipState::Playing,
                    5 => LoopClipState::QueuedPlay,
                    6 => LoopClipState::QueuedStop,
                    _ => LoopClipState::Stopped,
                };
                let mut slot = build_slot(
                    &format!("clip-s{s:02}-t{t:02}"),
                    state,
                    if t % 4 == 0 { Some("grp-a") } else { None },
                );
                slot.bars = (((s + t) % 64) + 1) as u16;
                slot.feedback_db = -((t as f32) * 3.0);
                slots.insert(format!("track-{t:02}"), slot);
            }
            build_scene(
                &format!("scene-{s:02}"),
                s as u32,
                LoopQuantizeGrid::Bar1,
                if s % 5 == 0 {
                    Some(120.0 + s as f32)
                } else {
                    None
                },
                slots,
            )
        })
        .collect();

    LiveLoopWorkstation {
        schema_version: LIVELOOP_GRID_SCHEMA_VERSION,
        session_id: "dense-16x32".to_string(),
        master_bpm: 120.0,
        time_sig_num: 7,
        time_sig_den: 8,
        global_quantize: LoopQuantizeGrid::Bar2,
        tracks,
        scenes,
        active_scene_id: Some("scene-00".to_string()),
        tags: ["dense", "max-grid"]
            .into_iter()
            .map(str::to_string)
            .collect(),
    }
}

fn activate_slot_with_choke(
    scene: &mut LoopSceneSpec,
    track_id: &str,
    next_state: LoopClipState,
) -> Result<(), LiveLoopGridError> {
    let target_choke = scene
        .slots
        .get(track_id)
        .ok_or_else(|| LiveLoopGridError::UnknownTrack {
            track_id: track_id.to_string(),
        })?
        .choke_group
        .clone();

    if next_state == LoopClipState::Playing
        && let Some(group) = target_choke
    {
        for (other_track_id, slot) in &mut scene.slots {
            if other_track_id != track_id
                && slot.choke_group.as_deref() == Some(group.as_str())
                && matches!(
                    slot.state,
                    LoopClipState::Playing | LoopClipState::Overdubbing | LoopClipState::Recording
                )
            {
                slot.state = LoopClipState::Stopped;
            }
        }
    }

    if let Some(slot) = scene.slots.get_mut(track_id) {
        slot.state = next_state;
    }
    Ok(())
}

fn launch_scene(ws: &mut LiveLoopWorkstation, scene_id: &str) -> Result<f32, LiveLoopGridError> {
    let scene_idx = ws
        .scenes
        .iter()
        .position(|s| s.scene_id == scene_id)
        .ok_or_else(|| LiveLoopGridError::UnknownScene {
            scene_id: scene_id.to_string(),
        })?;

    ws.active_scene_id = Some(scene_id.to_string());

    for (idx, scene) in ws.scenes.iter_mut().enumerate() {
        for slot in scene.slots.values_mut() {
            if idx == scene_idx {
                if matches!(
                    slot.state,
                    LoopClipState::Stopped | LoopClipState::QueuedPlay
                ) {
                    slot.state = LoopClipState::Playing;
                }
            } else if matches!(
                slot.state,
                LoopClipState::Playing | LoopClipState::QueuedStop
            ) {
                slot.state = LoopClipState::Stopped;
            }
        }
    }

    let effective_bpm = match ws.scenes[scene_idx].override_bpm {
        Some(bpm) => bpm,
        None => ws.master_bpm,
    };
    ws.validate()?;
    Ok(effective_bpm)
}

fn resolve_follow_scene_chain(
    ws: &LiveLoopWorkstation,
    start_scene_id: &str,
    track_id: &str,
) -> Result<Vec<String>, LiveLoopGridError> {
    let mut visited = Vec::new();
    let mut current = start_scene_id.to_string();

    for _ in 0..LIVELOOP_MAX_FOLLOW_CHAIN {
        let Some(pos) = ws.scenes.iter().position(|s| s.scene_id == current) else {
            return Err(LiveLoopGridError::UnknownScene { scene_id: current });
        };
        visited.push(current.clone());

        let next_id = ws.scenes[pos]
            .slots
            .get(track_id)
            .and_then(|slot| slot.follow_action.as_ref())
            .and_then(|rule| match rule.primary_action {
                FollowActionKind::JumpToScene => rule.primary_target_scene.clone(),
                FollowActionKind::NextScene => {
                    if let Some(target) = &rule.primary_target_scene {
                        Some(target.clone())
                    } else {
                        let next_idx = (pos + 1) % ws.scenes.len();
                        Some(ws.scenes[next_idx].scene_id.clone())
                    }
                }
                FollowActionKind::PrevScene => {
                    if let Some(target) = &rule.primary_target_scene {
                        Some(target.clone())
                    } else {
                        let prev_idx = (pos + ws.scenes.len() - 1) % ws.scenes.len();
                        Some(ws.scenes[prev_idx].scene_id.clone())
                    }
                }
                FollowActionKind::PlayAgain
                | FollowActionKind::Stop
                | FollowActionKind::ToggleReverse
                | FollowActionKind::None => None,
            });

        match next_id {
            Some(target) => current = target,
            None => break,
        }
    }

    Ok(visited)
}

struct SnapshotHistory {
    undo_stack: Vec<(String, u64)>,
    redo_stack: Vec<(String, u64)>,
    current_json: String,
    current_digest: u64,
}

impl SnapshotHistory {
    fn new(initial: &LiveLoopWorkstation) -> Result<Self, LiveLoopGridError> {
        let current_json = initial.to_canonical_json()?;
        let current_digest = initial.fnv1a_digest()?;
        Ok(Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            current_json,
            current_digest,
        })
    }

    fn commit(&mut self, next: &LiveLoopWorkstation) -> Result<(), LiveLoopGridError> {
        let next_json = next.to_canonical_json()?;
        let next_digest = next.fnv1a_digest()?;
        if next_json != self.current_json {
            let prev_json = std::mem::replace(&mut self.current_json, next_json);
            let prev_digest = std::mem::replace(&mut self.current_digest, next_digest);
            self.undo_stack.push((prev_json, prev_digest));
            self.redo_stack.clear();
        }
        Ok(())
    }

    fn undo(&mut self) -> Result<Option<LiveLoopWorkstation>, LiveLoopGridError> {
        let Some((prev_json, prev_digest)) = self.undo_stack.pop() else {
            return Ok(None);
        };
        let ws = LiveLoopWorkstation::from_canonical_json(&prev_json)?;
        let cur_json = std::mem::replace(&mut self.current_json, prev_json);
        let cur_digest = std::mem::replace(&mut self.current_digest, prev_digest);
        self.redo_stack.push((cur_json, cur_digest));
        Ok(Some(ws))
    }

    fn redo(&mut self) -> Result<Option<LiveLoopWorkstation>, LiveLoopGridError> {
        let Some((next_json, next_digest)) = self.redo_stack.pop() else {
            return Ok(None);
        };
        let ws = LiveLoopWorkstation::from_canonical_json(&next_json)?;
        let cur_json = std::mem::replace(&mut self.current_json, next_json);
        let cur_digest = std::mem::replace(&mut self.current_digest, next_digest);
        self.undo_stack.push((cur_json, cur_digest));
        Ok(Some(ws))
    }
}

#[test]
fn grid_boundary_constants_and_dense_max_capacity() -> Result<(), LiveLoopGridError> {
    assert_eq!(LIVELOOP_GRID_SCHEMA_VERSION, 1);
    assert_eq!(LIVELOOP_GRID_EXTRA_FIELD_KEY, "liveloop_grid_model_v1");
    assert_eq!(LIVELOOP_MAX_TRACKS, 16);
    assert_eq!(LIVELOOP_MAX_SCENES, 32);
    assert_eq!(LIVELOOP_MAX_FOLLOW_CHAIN, 8);

    let dense = build_dense_max_grid();
    dense.validate()?;
    let encoded = dense.to_canonical_json()?;
    let decoded = LiveLoopWorkstation::from_canonical_json(&encoded)?;
    assert_eq!(decoded, dense);
    assert_eq!(decoded.fnv1a_digest()?, dense.fnv1a_digest()?);
    Ok(())
}

#[test]
fn grid_boundary_overflow_and_duplicate_errors() {
    let too_many_tracks = LiveLoopWorkstation {
        tracks: (0..=LIVELOOP_MAX_TRACKS)
            .map(|i| build_track(&format!("t{i}"), 0))
            .collect(),
        ..Default::default()
    };
    assert_eq!(
        too_many_tracks.validate(),
        Err(LiveLoopGridError::TooManyTracks {
            count: LIVELOOP_MAX_TRACKS + 1,
            max: LIVELOOP_MAX_TRACKS,
        })
    );

    let too_many_scenes = LiveLoopWorkstation {
        scenes: (0..=LIVELOOP_MAX_SCENES)
            .map(|i| {
                build_scene(
                    &format!("s{i}"),
                    i as u32,
                    LoopQuantizeGrid::Bar1,
                    None,
                    BTreeMap::new(),
                )
            })
            .collect(),
        ..Default::default()
    };
    assert_eq!(
        too_many_scenes.validate(),
        Err(LiveLoopGridError::TooManyScenes {
            count: LIVELOOP_MAX_SCENES + 1,
            max: LIVELOOP_MAX_SCENES,
        })
    );

    let dup_tracks = LiveLoopWorkstation {
        tracks: vec![build_track("dup-t", 0), build_track("dup-t", 1)],
        ..Default::default()
    };
    assert_eq!(
        dup_tracks.validate(),
        Err(LiveLoopGridError::DuplicateTrackId {
            track_id: "dup-t".to_string(),
        })
    );

    let dup_scenes = LiveLoopWorkstation {
        scenes: vec![
            build_scene("dup-s", 0, LoopQuantizeGrid::Bar1, None, BTreeMap::new()),
            build_scene("dup-s", 1, LoopQuantizeGrid::Bar2, None, BTreeMap::new()),
        ],
        ..Default::default()
    };
    assert_eq!(
        dup_scenes.validate(),
        Err(LiveLoopGridError::DuplicateSceneId {
            scene_id: "dup-s".to_string(),
        })
    );
}

#[test]
fn grid_boundary_scalar_limits_and_dangling_refs() -> Result<(), LiveLoopGridError> {
    for schema_bad in [0_u32, 2_u32, u32::MAX] {
        let ws = LiveLoopWorkstation {
            schema_version: schema_bad,
            ..Default::default()
        };
        assert_eq!(
            ws.validate(),
            Err(LiveLoopGridError::SchemaVersionMismatch {
                expected: LIVELOOP_GRID_SCHEMA_VERSION,
                actual: schema_bad,
            })
        );
    }

    for den_ok in [1_u8, 2, 4, 8, 16, 32] {
        let ws = LiveLoopWorkstation {
            time_sig_num: 1,
            time_sig_den: den_ok,
            ..Default::default()
        };
        ws.validate()?;
    }

    for (num, den) in [(0_u8, 4_u8), (4, 0), (4, 3), (5, 6), (4, 64)] {
        let ws = LiveLoopWorkstation {
            time_sig_num: num,
            time_sig_den: den,
            ..Default::default()
        };
        assert_eq!(
            ws.validate(),
            Err(LiveLoopGridError::InvalidTimeSignature {
                numerator: num,
                denominator: den,
            })
        );
    }

    for bpm_ok in [20.0_f32, 120.0, 300.0] {
        let ws = LiveLoopWorkstation {
            master_bpm: bpm_ok,
            ..Default::default()
        };
        ws.validate()?;
    }

    for bpm_bad in [
        0.0_f32,
        -120.0,
        19.999,
        300.001,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let ws = LiveLoopWorkstation {
            master_bpm: bpm_bad,
            ..Default::default()
        };
        assert!(matches!(
            ws.validate(),
            Err(LiveLoopGridError::InvalidBpm { .. })
        ));
    }

    for bars_ok in [1_u16, 64_u16] {
        let mut ws = build_rich_workstation();
        if let Some(slot) = ws.scenes.first_mut().and_then(|s| s.slots.get_mut("t1")) {
            slot.bars = bars_ok;
        }
        ws.validate()?;
    }

    for bars_bad in [0_u16, 65_u16, u16::MAX] {
        let mut ws = build_rich_workstation();
        if let Some(slot) = ws.scenes.first_mut().and_then(|s| s.slots.get_mut("t1")) {
            slot.bars = bars_bad;
        }
        assert_eq!(
            ws.validate(),
            Err(LiveLoopGridError::InvalidClipBars { bars: bars_bad })
        );
    }

    for fb_ok in [-60.0_f32, -0.0, 0.0] {
        let mut ws = build_rich_workstation();
        if let Some(slot) = ws.scenes.first_mut().and_then(|s| s.slots.get_mut("t1")) {
            slot.feedback_db = fb_ok;
        }
        ws.validate()?;
    }

    for fb_bad in [-60.01_f32, 0.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut ws = build_rich_workstation();
        if let Some(slot) = ws.scenes.first_mut().and_then(|s| s.slots.get_mut("t1")) {
            slot.feedback_db = fb_bad;
        }
        assert!(matches!(
            ws.validate(),
            Err(LiveLoopGridError::InvalidFeedbackGain { .. })
        ));
    }

    let mut bad_secondary = build_rich_workstation();
    if let Some(rule) = bad_secondary
        .scenes
        .get_mut(1)
        .and_then(|s| s.slots.get_mut("t1"))
        .and_then(|slot| slot.follow_action.as_mut())
    {
        rule.secondary_target_scene = Some("ghost-secondary".to_string());
    }
    assert_eq!(
        bad_secondary.validate(),
        Err(LiveLoopGridError::UnknownScene {
            scene_id: "ghost-secondary".to_string(),
        })
    );

    let mut bad_active = build_rich_workstation();
    bad_active.active_scene_id = Some("missing-active".to_string());
    assert_eq!(
        bad_active.validate(),
        Err(LiveLoopGridError::UnknownScene {
            scene_id: "missing-active".to_string(),
        })
    );

    let mut bad_track_ref = build_rich_workstation();
    if let Some(scene) = bad_track_ref.scenes.first_mut() {
        scene.slots.insert(
            "unknown-track".to_string(),
            build_slot("cx", LoopClipState::Empty, None),
        );
    }
    assert_eq!(
        bad_track_ref.validate(),
        Err(LiveLoopGridError::UnknownTrack {
            track_id: "unknown-track".to_string(),
        })
    );
    Ok(())
}

#[test]
fn slot_state_machine_full_cycle_and_choke_group() -> Result<(), LiveLoopGridError> {
    let mut ws = build_rich_workstation();
    let states = [
        LoopClipState::Empty,
        LoopClipState::Armed,
        LoopClipState::Recording,
        LoopClipState::Overdubbing,
        LoopClipState::Playing,
        LoopClipState::QueuedStop,
        LoopClipState::Stopped,
        LoopClipState::QueuedPlay,
    ];

    let mut digests = BTreeSet::new();
    for state in states {
        if let Some(scene) = ws.scenes.first_mut() {
            activate_slot_with_choke(scene, "t3", state)?;
        }
        ws.validate()?;
        let encoded = ws.to_canonical_json()?;
        let decoded = LiveLoopWorkstation::from_canonical_json(&encoded)?;
        assert_eq!(decoded, ws);
        assert!(digests.insert(ws.fnv1a_digest()?));
    }
    assert_eq!(digests.len(), states.len());

    if let Some(scene) = ws.scenes.first_mut() {
        activate_slot_with_choke(scene, "t2", LoopClipState::Playing)?;
        assert_eq!(
            scene.slots.get("t1").map(|s| s.state),
            Some(LoopClipState::Stopped)
        );
        assert_eq!(
            scene.slots.get("t2").map(|s| s.state),
            Some(LoopClipState::Playing)
        );
        assert_eq!(
            scene.slots.get("t3").map(|s| s.state),
            Some(LoopClipState::QueuedPlay)
        );
    }
    ws.validate()?;
    Ok(())
}

#[test]
fn scene_trigger_override_bpm_quantize_order_and_follow_chain() -> Result<(), LiveLoopGridError> {
    let quantizes = [
        LoopQuantizeGrid::Immediate,
        LoopQuantizeGrid::Sixteenth,
        LoopQuantizeGrid::Eighth,
        LoopQuantizeGrid::Quarter,
        LoopQuantizeGrid::Half,
        LoopQuantizeGrid::Bar1,
        LoopQuantizeGrid::Bar2,
        LoopQuantizeGrid::Bar4,
        LoopQuantizeGrid::Bar8,
    ];
    for pair in quantizes.windows(2) {
        assert!(pair[0] < pair[1]);
    }

    let mut ws = build_rich_workstation();
    let bpm_s2 = launch_scene(&mut ws, "s2")?;
    assert_eq!(bpm_s2, 132.5);
    assert_eq!(ws.active_scene_id.as_deref(), Some("s2"));
    assert_eq!(
        ws.scenes[0].slots.get("t1").map(|s| s.state),
        Some(LoopClipState::Stopped)
    );
    assert_eq!(
        ws.scenes[1].slots.get("t1").map(|s| s.state),
        Some(LoopClipState::Playing)
    );

    let bpm_s1 = launch_scene(&mut ws, "s1")?;
    assert_eq!(bpm_s1, 128.0);
    assert_eq!(
        ws.scenes[0].slots.get("t1").map(|s| s.state),
        Some(LoopClipState::Playing)
    );
    assert_eq!(
        ws.scenes[1].slots.get("t1").map(|s| s.state),
        Some(LoopClipState::Stopped)
    );

    let bpm_s3 = launch_scene(&mut ws, "s3")?;
    assert_eq!(bpm_s3, 96.0);
    assert_eq!(
        ws.scenes[2].slots.get("t2").map(|s| s.state),
        Some(LoopClipState::Playing)
    );

    let mut cyclic = LiveLoopWorkstation {
        tracks: vec![build_track("t1", 0)],
        scenes: vec![
            build_scene(
                "a",
                0,
                LoopQuantizeGrid::Bar1,
                None,
                [(
                    "t1".to_string(),
                    LoopClipSlot {
                        follow_action: Some(FollowActionRule {
                            trigger_after_cycles: 1,
                            primary_action: FollowActionKind::JumpToScene,
                            primary_target_scene: Some("b".to_string()),
                            secondary_action: FollowActionKind::Stop,
                            secondary_target_scene: None,
                            secondary_chance_pct: 0,
                        }),
                        ..build_slot("ca", LoopClipState::Playing, None)
                    },
                )]
                .into_iter()
                .collect(),
            ),
            build_scene(
                "b",
                1,
                LoopQuantizeGrid::Bar1,
                None,
                [(
                    "t1".to_string(),
                    LoopClipSlot {
                        follow_action: Some(FollowActionRule {
                            trigger_after_cycles: 1,
                            primary_action: FollowActionKind::PrevScene,
                            primary_target_scene: None,
                            secondary_action: FollowActionKind::None,
                            secondary_target_scene: None,
                            secondary_chance_pct: 0,
                        }),
                        ..build_slot("cb", LoopClipState::Playing, None)
                    },
                )]
                .into_iter()
                .collect(),
            ),
        ],
        active_scene_id: Some("a".to_string()),
        ..Default::default()
    };
    cyclic.validate()?;
    let chain = resolve_follow_scene_chain(&cyclic, "a", "t1")?;
    assert_eq!(chain.len(), LIVELOOP_MAX_FOLLOW_CHAIN);
    assert_eq!(
        chain,
        vec!["a", "b", "a", "b", "a", "b", "a", "b"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );

    if let Some(rule) = cyclic.scenes[1]
        .slots
        .get_mut("t1")
        .and_then(|s| s.follow_action.as_mut())
    {
        rule.primary_action = FollowActionKind::PlayAgain;
    }
    let short_chain = resolve_follow_scene_chain(&cyclic, "a", "t1")?;
    assert_eq!(short_chain, vec!["a".to_string(), "b".to_string()]);
    assert_eq!(
        launch_scene(&mut cyclic, "missing"),
        Err(LiveLoopGridError::UnknownScene {
            scene_id: "missing".to_string(),
        })
    );
    Ok(())
}

#[test]
fn undo_redo_history_preserves_state_and_digest() -> Result<(), LiveLoopGridError> {
    let mut ws = build_rich_workstation();
    let base_ws = ws.clone();
    let base_digest = base_ws.fnv1a_digest()?;
    let mut history = SnapshotHistory::new(&ws)?;

    ws.master_bpm = 135.0;
    history.commit(&ws)?;
    let step1_ws = ws.clone();
    let step1_digest = step1_ws.fnv1a_digest()?;

    ws.tracks.push(build_track("t4", 4));
    ws.tags.insert("encore".to_string());
    history.commit(&ws)?;
    let step2_ws = ws.clone();
    let step2_digest = step2_ws.fnv1a_digest()?;

    launch_scene(&mut ws, "s2")?;
    history.commit(&ws)?;
    let step3_ws = ws.clone();
    let step3_digest = step3_ws.fnv1a_digest()?;

    let undone_2 = history.undo()?;
    assert_eq!(undone_2.as_ref(), Some(&step2_ws));
    assert_eq!(history.current_digest, step2_digest);

    let undone_1 = history.undo()?;
    assert_eq!(undone_1.as_ref(), Some(&step1_ws));
    assert_eq!(history.current_digest, step1_digest);

    let redone_2 = history.redo()?;
    assert_eq!(redone_2.as_ref(), Some(&step2_ws));
    assert_eq!(history.current_digest, step2_digest);

    let redone_3 = history.redo()?;
    assert_eq!(redone_3.as_ref(), Some(&step3_ws));
    assert_eq!(history.current_digest, step3_digest);
    assert_eq!(history.redo()?, None);

    let _ = history.undo()?;
    let _ = history.undo()?;
    let _ = history.undo()?;
    assert_eq!(history.current_digest, base_digest);
    assert_eq!(history.undo()?, None);

    let mut branch = base_ws;
    branch.session_id = "branched-session".to_string();
    history.commit(&branch)?;
    assert_eq!(history.redo()?, None);
    assert_ne!(history.current_digest, step1_digest);

    let mut invalid = branch;
    invalid.master_bpm = 999.0;
    assert!(matches!(
        history.commit(&invalid),
        Err(LiveLoopGridError::InvalidBpm { .. })
    ));
    assert_eq!(
        history.current_digest,
        LiveLoopWorkstation::from_canonical_json(&history.current_json)?.fnv1a_digest()?
    );
    Ok(())
}

#[test]
fn deterministic_fingerprint_normalization_and_avalanche() -> Result<(), LiveLoopGridError> {
    let ws1 = build_rich_workstation();

    let mut ws2 = build_rich_workstation();
    if let Some(scene) = ws2.scenes.first_mut() {
        let mut reordered = BTreeMap::new();
        reordered.insert(
            "t3".to_string(),
            build_slot("c3", LoopClipState::Armed, None),
        );
        reordered.insert(
            "t2".to_string(),
            build_slot("c2", LoopClipState::Stopped, Some("drums")),
        );
        reordered.insert(
            "t1".to_string(),
            build_slot("c1", LoopClipState::Playing, Some("drums")),
        );
        scene.slots = reordered;
    }
    let mut reordered_tags = BTreeSet::new();
    reordered_tags.insert("电子现场".to_string());
    reordered_tags.insert("studio".to_string());
    reordered_tags.insert("live".to_string());
    ws2.tags = reordered_tags;

    if let Some(track) = ws2.tracks.first_mut() {
        track.gain_db = -0.0;
    }
    let mut ws3 = ws2.clone();
    if let Some(slot) = ws3.scenes.first_mut().and_then(|s| s.slots.get_mut("t1")) {
        slot.feedback_db = -0.0;
    }
    let mut ws4 = ws3.clone();
    if let Some(slot) = ws4.scenes.first_mut().and_then(|s| s.slots.get_mut("t1")) {
        slot.feedback_db = 0.0;
    }

    assert_eq!(ws1.to_canonical_json()?, ws2.to_canonical_json()?);
    assert_eq!(ws1.fnv1a_digest()?, ws2.fnv1a_digest()?);
    assert_eq!(ws3.to_canonical_json()?, ws4.to_canonical_json()?);
    assert_eq!(ws3.fnv1a_digest()?, ws4.fnv1a_digest()?);

    let baseline = ws1.fnv1a_digest()?;
    let mut mutated_bpm = ws1.clone();
    mutated_bpm.master_bpm = 128.5;
    assert_ne!(mutated_bpm.fnv1a_digest()?, baseline);

    let mut mutated_reverse = ws1.clone();
    if let Some(slot) = mutated_reverse
        .scenes
        .first_mut()
        .and_then(|s| s.slots.get_mut("t1"))
    {
        slot.reverse = true;
    }
    assert_ne!(mutated_reverse.fnv1a_digest()?, baseline);

    let mut mutated_tag = ws1.clone();
    mutated_tag.tags.insert("ambient".to_string());
    assert_ne!(mutated_tag.fnv1a_digest()?, baseline);

    let mut mutated_active = ws1;
    mutated_active.active_scene_id = None;
    assert_ne!(mutated_active.fnv1a_digest()?, baseline);
    Ok(())
}

#[test]
fn canonical_json_roundtrip_extra_fields_and_codec_errors() -> Result<(), LiveLoopGridError> {
    let default_ws = LiveLoopWorkstation::default();
    let default_json = default_ws.to_canonical_json()?;
    assert_eq!(
        LiveLoopWorkstation::from_canonical_json(&default_json)?,
        default_ws
    );

    let rich = build_rich_workstation();
    let (extra_key, extra_payload) = rich.extract_extra_fields_json()?;
    assert_eq!(extra_key, LIVELOOP_GRID_EXTRA_FIELD_KEY);
    assert_eq!(extra_key, "liveloop_grid_model_v1");
    assert_eq!(
        LiveLoopWorkstation::from_canonical_json(&extra_payload)?,
        rich
    );

    assert!(matches!(
        LiveLoopWorkstation::from_canonical_json("{not-valid-json"),
        Err(LiveLoopGridError::CodecFailure { .. })
    ));
    assert!(matches!(
        LiveLoopWorkstation::from_canonical_json("{}"),
        Err(LiveLoopGridError::CodecFailure { .. })
    ));

    let bad_schema_json = rich
        .to_canonical_json()?
        .replace("\"schema_version\":1", "\"schema_version\":99");
    assert_eq!(
        LiveLoopWorkstation::from_canonical_json(&bad_schema_json),
        Err(LiveLoopGridError::SchemaVersionMismatch {
            expected: LIVELOOP_GRID_SCHEMA_VERSION,
            actual: 99,
        })
    );

    let bad_bpm_json = rich
        .to_canonical_json()?
        .replace("\"master_bpm\":128.0", "\"master_bpm\":500.0");
    assert!(matches!(
        LiveLoopWorkstation::from_canonical_json(&bad_bpm_json),
        Err(LiveLoopGridError::InvalidBpm { .. })
    ));

    let bad_bars_json = rich
        .to_canonical_json()?
        .replace("\"bars\":4", "\"bars\":0");
    assert_eq!(
        LiveLoopWorkstation::from_canonical_json(&bad_bars_json),
        Err(LiveLoopGridError::InvalidClipBars { bars: 0 })
    );
    Ok(())
}

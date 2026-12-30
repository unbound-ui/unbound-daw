use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::id::{AudioClipId, ClipId, TrackId};
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, PPQ, Tick, TimeSignature, Timebase};

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn make_test_project() -> Result<Project, Box<dyn std::error::Error>> {
    let name = NonEmptyString::new("LiveSessionTestProject")?;
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    Ok(Project::new(name, timebase))
}

fn make_sample_matrix() -> Result<SessionMatrixModel, Box<dyn std::error::Error>> {
    let mut matrix = SessionMatrixModel::new(0x5E55_1041_2026_0731, LaunchQuantizeGrid::Bar1)?;
    let t1 = TrackId::new(1);
    let t2 = TrackId::new(2);
    matrix.add_track(t1)?;
    matrix.add_track(t2)?;

    let mut s0 = SessionSceneSpec::new(0, "Intro");
    s0.bpm_override = Some(BpmMilli::new(124_000)?);
    s0.time_signature_override = Some(TimeSignature::new(4, BeatUnit::Quarter)?);
    s0.color_index = Some(2);
    matrix.upsert_scene(s0)?;

    let mut s1 = SessionSceneSpec::new(1, "Drop");
    s1.bpm_override = Some(BpmMilli::new(128_000)?);
    s1.time_signature_override = Some(TimeSignature::new(7, BeatUnit::Eighth)?);
    s1.color_index = Some(5);
    matrix.upsert_scene(s1)?;

    let mut slot_a =
        SessionClipSlot::new_clip(t1, 0, SessionClipRef::Midi(ClipId::new(10)), 0, 3840);
    slot_a.quantize_override = LaunchQuantizeGrid::Quarter;
    slot_a.legato = LegatoPolicy::new(true, 240);
    slot_a.follow_action = FollowActionSpec {
        enabled: true,
        after_bars: 1,
        after_beats: 0,
        action_a: FollowActionTarget::Next,
        action_b: FollowActionTarget::PlayAgain,
        chance_a_pct: 70,
        chance_b_pct: 30,
    };
    matrix.upsert_slot(slot_a)?;

    let mut slot_b = SessionClipSlot::new_clip(
        t1,
        1,
        SessionClipRef::Audio(AudioClipId::new(20)),
        480,
        1920,
    );
    slot_b.quantize_override = LaunchQuantizeGrid::Global;
    slot_b.legato = LegatoPolicy::new(true, 512);
    matrix.upsert_slot(slot_b)?;

    let slot_c = SessionClipSlot::new_clip(t2, 0, SessionClipRef::Midi(ClipId::new(30)), 0, 7680);
    matrix.upsert_slot(slot_c)?;

    Ok(matrix)
}

#[test]
fn quantize_all_10_grids_across_time_signatures_zero_tick_error() -> TestResult {
    assert_eq!(PPQ, 960);
    assert_eq!(LaunchQuantizeGrid::ALL.len(), 10);

    let signatures = [
        (TimeSignature::new(3, BeatUnit::Quarter)?, 2_880u64),
        (TimeSignature::new(4, BeatUnit::Quarter)?, 3_840u64),
        (TimeSignature::new(6, BeatUnit::Eighth)?, 2_880u64),
        (TimeSignature::new(7, BeatUnit::Eighth)?, 3_360u64),
    ];

    let global = LaunchQuantizeGrid::Quarter;
    for (ts, bar_ticks) in signatures {
        assert_eq!(ts.ticks_per_bar(), bar_ticks);
        let expected_steps = [
            (LaunchQuantizeGrid::None, 0u64),
            (LaunchQuantizeGrid::Sixteenth, 240u64),
            (LaunchQuantizeGrid::Eighth, 480u64),
            (LaunchQuantizeGrid::Quarter, 960u64),
            (LaunchQuantizeGrid::Half, 1_920u64),
            (LaunchQuantizeGrid::Bar1, bar_ticks),
            (LaunchQuantizeGrid::Bar2, bar_ticks * 2),
            (LaunchQuantizeGrid::Bar4, bar_ticks * 4),
            (LaunchQuantizeGrid::Bar8, bar_ticks * 8),
            (LaunchQuantizeGrid::Global, 960u64),
        ];

        for (grid, expected_step) in expected_steps {
            let actual_step = grid.step_ticks(ts, global)?;
            assert_eq!(actual_step, expected_step);

            let sample_ticks = [
                0u64,
                1,
                239,
                240,
                241,
                bar_ticks - 1,
                bar_ticks,
                bar_ticks + 17,
            ];
            for now in sample_ticks {
                let launch = grid.next_launch_tick(Tick::new(now), ts, global)?;
                if let Some(bucket) = now.checked_div(expected_step) {
                    let expected_launch = (bucket + 1) * expected_step;
                    assert_eq!(launch.get(), expected_launch);
                    assert_eq!(launch.get() % expected_step, 0);
                    assert!(launch.get() > now);
                    assert!(launch.get() - now <= expected_step);
                    assert_eq!(
                        quantize_countdown_ticks(Tick::new(now), launch),
                        expected_launch - now
                    );
                } else {
                    assert_eq!(launch.get(), now);
                    assert_eq!(quantize_countdown_ticks(Tick::new(now), launch), 0);
                }
            }
        }
    }

    assert_eq!(
        LaunchQuantizeGrid::Bar8.step_ticks(
            TimeSignature::new(4, BeatUnit::Quarter)?,
            LaunchQuantizeGrid::Bar1
        )?,
        30_720
    );
    assert_eq!(
        LaunchQuantizeGrid::Global.resolve(LaunchQuantizeGrid::Global),
        Err(SessionLauncherModelError::InvalidGlobalQuantize)
    );
    assert_eq!(
        next_quantized_tick(Tick::new(u64::MAX), 240),
        Err(SessionLauncherModelError::TickOverflow)
    );
    Ok(())
}

#[test]
fn legato_phase_alignment_cross_length_and_boundaries() -> TestResult {
    assert_eq!(compute_legato_phase_offset(0, 3840, 0, 1920)?, 0);
    assert_eq!(compute_legato_phase_offset(1920, 3840, 0, 1920)?, 0);
    assert_eq!(compute_legato_phase_offset(2400, 3840, 100, 1920)?, 580);
    assert_eq!(compute_legato_phase_offset(1234, 1920, 500, 3840)?, 1734);
    assert_eq!(
        compute_legato_phase_offset(999, 1009, 250, 317)?,
        250 + (999 % 317)
    );

    let large_offset = u64::MAX - 10_000;
    let aligned = compute_legato_phase_offset(large_offset, 3840, 120, 1920)?;
    assert_eq!(aligned, 120 + (large_offset % 1920));

    assert_eq!(
        compute_legato_phase_offset(100, 0, 0, 1920),
        Err(SessionLauncherModelError::ZeroLoopLength)
    );
    assert_eq!(
        compute_legato_phase_offset(100, 3840, 0, 0),
        Err(SessionLauncherModelError::ZeroLoopLength)
    );
    assert_eq!(
        compute_legato_phase_offset(10, 3840, u64::MAX - 5, 1920),
        Err(SessionLauncherModelError::TickOverflow)
    );
    Ok(())
}

#[test]
fn follow_action_1000_runs_determinism_and_weights() -> TestResult {
    let populated: BTreeSet<u16> = [0, 1, 2, 3, 4].into_iter().collect();
    let spec = FollowActionSpec {
        enabled: true,
        after_bars: 1,
        after_beats: 0,
        action_a: FollowActionTarget::Any,
        action_b: FollowActionTarget::Other,
        chance_a_pct: 65,
        chance_b_pct: 35,
    };

    let run_once = |seed: u64,
                    track: TrackId,
                    scene: u16|
     -> Vec<(FollowActionTarget, FollowActionResolution)> {
        let mut results = Vec::with_capacity(1000);
        for seq in 0..1000u64 {
            let mut rng = DeterministicFollowRng::from_context(seed, track, scene, seq);
            let target = select_follow_action_branch(&spec, &mut rng);
            let resolution = resolve_follow_action_target(target, scene, &populated, &mut rng);
            results.push((target, resolution));
        }
        results
    };

    let baseline = run_once(42_424_242, TrackId::new(7), 2);
    let replay = run_once(42_424_242, TrackId::new(7), 2);
    assert_eq!(baseline, replay);

    let different_seed = run_once(99_999_999, TrackId::new(7), 2);
    assert_ne!(baseline, different_seed);

    let count_a = baseline
        .iter()
        .filter(|(t, _)| *t == FollowActionTarget::Any)
        .count();
    let count_b = baseline
        .iter()
        .filter(|(t, _)| *t == FollowActionTarget::Other)
        .count();
    assert_eq!(count_a + count_b, 1000);
    assert!(count_a > 550 && count_a < 750);
    assert!(count_b > 250 && count_b < 450);

    let always_a = FollowActionSpec {
        enabled: true,
        after_bars: 1,
        after_beats: 0,
        action_a: FollowActionTarget::First,
        action_b: FollowActionTarget::Last,
        chance_a_pct: 100,
        chance_b_pct: 0,
    };
    let mut rng_a = DeterministicFollowRng::from_context(1, TrackId::new(1), 0, 0);
    for _ in 0..32 {
        assert_eq!(
            select_follow_action_branch(&always_a, &mut rng_a),
            FollowActionTarget::First
        );
    }

    let always_b = FollowActionSpec {
        chance_a_pct: 0,
        chance_b_pct: 100,
        ..always_a
    };
    let mut rng_b = DeterministicFollowRng::from_context(1, TrackId::new(1), 0, 0);
    for _ in 0..32 {
        assert_eq!(
            select_follow_action_branch(&always_b, &mut rng_b),
            FollowActionTarget::Last
        );
    }
    Ok(())
}

#[test]
fn follow_action_empty_slot_fallback_and_cycle_termination() -> TestResult {
    let empty_set: BTreeSet<u16> = BTreeSet::new();
    let mut rng = DeterministicFollowRng::from_context(7, TrackId::new(1), 0, 0);
    for target in [
        FollowActionTarget::Stop,
        FollowActionTarget::PlayAgain,
        FollowActionTarget::Prev,
        FollowActionTarget::Next,
        FollowActionTarget::First,
        FollowActionTarget::Last,
        FollowActionTarget::Any,
        FollowActionTarget::Other,
        FollowActionTarget::JumpScene(3),
    ] {
        assert_eq!(
            resolve_follow_action_target(target, 0, &empty_set, &mut rng),
            FollowActionResolution::StopTrack
        );
    }
    assert_eq!(
        resolve_follow_action_target(FollowActionTarget::None, 0, &empty_set, &mut rng),
        FollowActionResolution::NoOp
    );

    let populated: BTreeSet<u16> = [0, 1].into_iter().collect();
    assert_eq!(
        resolve_follow_action_target(FollowActionTarget::JumpScene(9), 0, &populated, &mut rng),
        FollowActionResolution::StopTrack
    );
    assert_eq!(
        resolve_follow_action_target(FollowActionTarget::Next, 1, &populated, &mut rng),
        FollowActionResolution::LaunchScene(0)
    );
    assert_eq!(
        resolve_follow_action_target(FollowActionTarget::Prev, 0, &populated, &mut rng),
        FollowActionResolution::LaunchScene(1)
    );

    let self_loop = FollowActionSpec {
        enabled: true,
        after_bars: 0,
        after_beats: 0,
        action_a: FollowActionTarget::JumpScene(0),
        action_b: FollowActionTarget::JumpScene(0),
        chance_a_pct: 100,
        chance_b_pct: 0,
    };
    let (res_self, hops_self) =
        resolve_follow_action_chain(0, &populated, &mut rng, 64, |_| Some(self_loop));
    assert_eq!(res_self, FollowActionResolution::StopTrack);
    assert!(hops_self <= MAX_FOLLOW_ACTION_JUMP_DEPTH);

    let (res_cycle, hops_cycle) =
        resolve_follow_action_chain(0, &populated, &mut rng, 64, |scene| {
            let next = if scene == 0 { 1 } else { 0 };
            Some(FollowActionSpec {
                enabled: true,
                after_bars: 0,
                after_beats: 0,
                action_a: FollowActionTarget::JumpScene(next),
                action_b: FollowActionTarget::JumpScene(next),
                chance_a_pct: 100,
                chance_b_pct: 0,
            })
        });
    assert_eq!(res_cycle, FollowActionResolution::StopTrack);
    assert!(hops_cycle <= MAX_FOLLOW_ACTION_JUMP_DEPTH);
    Ok(())
}

#[test]
fn state_machine_launch_modes_legato_and_scene_overrides() -> TestResult {
    let mut matrix = make_sample_matrix()?;
    let t1 = TrackId::new(1);
    let t2 = TrackId::new(2);

    let mut gate_slot =
        SessionClipSlot::new_clip(t2, 1, SessionClipRef::Midi(ClipId::new(31)), 0, 1920);
    gate_slot.launch_mode = ClipLaunchMode::Gate;
    gate_slot.quantize_override = LaunchQuantizeGrid::None;
    matrix.upsert_slot(gate_slot)?;

    let mut s2 = SessionSceneSpec::new(2, "RepeatScene");
    s2.color_index = Some(1);
    matrix.upsert_scene(s2)?;

    let mut repeat_slot =
        SessionClipSlot::new_clip(t2, 2, SessionClipRef::Midi(ClipId::new(32)), 0, 1920);
    repeat_slot.launch_mode = ClipLaunchMode::Repeat;
    repeat_slot.quantize_override = LaunchQuantizeGrid::Quarter;
    matrix.upsert_slot(repeat_slot)?;

    let mut toggle_slot =
        SessionClipSlot::new_clip(t1, 2, SessionClipRef::Midi(ClipId::new(33)), 0, 1920);
    toggle_slot.launch_mode = ClipLaunchMode::Toggle;
    toggle_slot.quantize_override = LaunchQuantizeGrid::None;
    matrix.upsert_slot(toggle_slot)?;

    let mut sm = SessionLauncherStateMachine::new(matrix)?;

    let ev_q = sm.launch_slot(t1, 0, Tick::new(100))?;
    assert_eq!(
        ev_q,
        vec![SessionLauncherEvent::SlotQueued {
            track_id: t1,
            scene_index: 0,
            launch_tick: Tick::new(960),
        }]
    );

    let ev_start = sm.advance_to(Tick::new(960))?;
    assert_eq!(
        ev_start,
        vec![SessionLauncherEvent::SlotStarted {
            track_id: t1,
            scene_index: 0,
            start_tick: Tick::new(960),
            phase_offset_ticks: 0,
            legato_applied: false,
            crossfade_samples: 240,
        }]
    );

    let _ = sm.launch_slot(t1, 1, Tick::new(2_400))?;
    let ev_legato = sm.advance_to(Tick::new(3_840))?;
    let expected_source_offset = 3_840 - 960;
    let expected_legato_offset = 480 + (expected_source_offset % 1920);
    assert_eq!(
        ev_legato,
        vec![SessionLauncherEvent::SlotStarted {
            track_id: t1,
            scene_index: 1,
            start_tick: Tick::new(3_840),
            phase_offset_ticks: expected_legato_offset,
            legato_applied: true,
            crossfade_samples: 512,
        }]
    );

    let ev_gate_on = sm.launch_slot(t2, 1, Tick::new(4_000))?;
    assert!(matches!(
        ev_gate_on.first(),
        Some(SessionLauncherEvent::SlotStarted { scene_index: 1, .. })
    ));
    let ev_gate_off = sm.release_slot(t2, 1, Tick::new(4_200))?;
    assert!(matches!(
        ev_gate_off.first(),
        Some(SessionLauncherEvent::SlotStopQueued { .. })
    ));

    let ev_toggle_on = sm.launch_slot(t1, 2, Tick::new(4_200))?;
    assert!(matches!(
        ev_toggle_on.first(),
        Some(SessionLauncherEvent::SlotStarted { scene_index: 2, .. })
    ));
    let ev_toggle_off = sm.launch_slot(t1, 2, Tick::new(4_300))?;
    assert!(matches!(
        ev_toggle_off.first(),
        Some(SessionLauncherEvent::SlotStopQueued { .. })
    ));

    let _ = sm.launch_slot(t2, 2, Tick::new(4_300))?;
    let ev_rep = sm.advance_to(Tick::new(6_720))?;
    let rep_starts = ev_rep
        .iter()
        .filter(|e| matches!(e, SessionLauncherEvent::SlotStarted { track_id, scene_index: 2, .. } if *track_id == t2))
        .count();
    assert!(rep_starts >= 2);
    let _ = sm.release_slot(t2, 2, Tick::new(6_720))?;

    let ev_scene = sm.launch_scene(1, Tick::new(7_000))?;
    assert!(matches!(
        ev_scene.first(),
        Some(SessionLauncherEvent::SceneLaunched {
            scene_index: 1,
            bpm_override: Some(_),
            time_signature_override: Some(_),
        })
    ));
    assert_eq!(sm.active_scene_index(), Some(1));
    assert_eq!(sm.current_time_signature().numerator(), 7);
    assert_eq!(sm.current_time_signature().beat_unit(), BeatUnit::Eighth);

    let _ = sm.stop_all(Tick::new(7_100))?;
    Ok(())
}

#[test]
fn persistence_json_roundtrip_and_fnv1a_tamper_rejection() -> TestResult {
    let matrix = make_sample_matrix()?;
    let json_a = encode_session_matrix_json(&matrix)?;
    let decoded = decode_session_matrix_json(&json_a)?;
    let json_b = encode_session_matrix_json(&decoded)?;
    assert_eq!(json_a, json_b);
    assert_ne!(decoded.checksum_fnv1a, 0);

    let mut project = make_test_project()?;
    assert!(load_session_matrix_from_project(&project)?.is_none());
    save_session_matrix_to_project(&mut project, &matrix)?;
    assert!(
        project
            .extra_fields
            .contains_key(LIVE_SESSION_EXTENSION_KEY)
    );
    let loaded = load_session_matrix_from_project(&project)?;
    assert_eq!(loaded, Some(decoded.clone()));

    let tampered_name = json_a.replace("\"Intro\"", "\"Hacked\"");
    assert!(matches!(
        decode_session_matrix_json(&tampered_name),
        Err(SessionLauncherModelError::ChecksumMismatch { .. })
    ));

    let tampered_chance = json_a.replace("\"chance_a_pct\":70", "\"chance_a_pct\":71");
    assert!(matches!(
        decode_session_matrix_json(&tampered_chance),
        Err(SessionLauncherModelError::ChecksumMismatch { .. })
    ));

    let mut tampered_value = project
        .extra_fields
        .get(LIVE_SESSION_EXTENSION_KEY)
        .cloned()
        .ok_or("missing extension value")?;
    if let Some(obj) = tampered_value.as_object_mut() {
        obj.insert("project_seed".to_string(), serde_json::json!(12345u64));
    }
    project
        .extra_fields
        .insert(LIVE_SESSION_EXTENSION_KEY.to_string(), tampered_value);
    assert!(matches!(
        load_session_matrix_from_project(&project),
        Err(SessionLauncherModelError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn capacity_and_validation_guards() -> TestResult {
    assert_eq!(
        SessionMatrixModel::new(1, LaunchQuantizeGrid::Global),
        Err(SessionLauncherModelError::InvalidGlobalQuantize)
    );

    let mut matrix = SessionMatrixModel::new(1, LaunchQuantizeGrid::Bar1)?;
    for idx in 1..=(MAX_SESSION_TRACKS as u64) {
        matrix.add_track(TrackId::new(idx))?;
    }
    assert!(matches!(
        matrix.add_track(TrackId::new(65)),
        Err(SessionLauncherModelError::TrackLimitExceeded { .. })
    ));

    for idx in 0..(MAX_SESSION_SCENES as u16) {
        matrix.upsert_scene(SessionSceneSpec::new(idx, format!("Scene {idx}")))?;
    }
    assert!(matches!(
        matrix.upsert_scene(SessionSceneSpec::new(128, "Overflow")),
        Err(SessionLauncherModelError::SceneIndexOutOfRange { .. })
    ));

    let bad_legato = LegatoPolicy::new(true, 16);
    assert!(matches!(
        bad_legato.validate(),
        Err(SessionLauncherModelError::InvalidLegatoCrossfadeSamples { .. })
    ));

    let bad_follow_chance = FollowActionSpec {
        enabled: true,
        after_bars: 1,
        after_beats: 0,
        action_a: FollowActionTarget::Next,
        action_b: FollowActionTarget::Stop,
        chance_a_pct: 101,
        chance_b_pct: 0,
    };
    assert!(matches!(
        bad_follow_chance.validate(),
        Err(SessionLauncherModelError::InvalidFollowActionChance { .. })
    ));

    let bad_follow_dur = FollowActionSpec {
        enabled: true,
        after_bars: 0,
        after_beats: 0,
        action_a: FollowActionTarget::Next,
        action_b: FollowActionTarget::Stop,
        chance_a_pct: 50,
        chance_b_pct: 50,
    };
    assert_eq!(
        bad_follow_dur.validate(),
        Err(SessionLauncherModelError::ZeroFollowActionDuration)
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() -> TestResult {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/session_launcher_model");
    let slash_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let pat_u = concat!("un", "safe");
    let pat_e = concat!("ex", "tern");
    let pat_hm = concat!("Hash", "Map");
    let pat_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let call_pn = concat!("pa", "nic!(");
    let call_td = concat!("to", "do!(");
    let call_ui = concat!("unimple", "mented!(");

    let mut checked_files = 0usize;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let content = fs::read_to_string(&path)?;
        assert!(
            !content.contains(slash_comment),
            "{file_name} contains line comment"
        );
        assert!(
            !content.contains(block_comment),
            "{file_name} contains block comment"
        );
        assert!(
            !content.contains(pat_u),
            "{file_name} violates memory-safety policy"
        );
        assert!(
            !content.contains(pat_e),
            "{file_name} violates pure-rust policy"
        );
        assert!(
            !content.contains(pat_hm),
            "{file_name} violates determinism map policy"
        );
        assert!(
            !content.contains(pat_hs),
            "{file_name} violates determinism set policy"
        );
        assert!(
            !content.contains(call_uw),
            "{file_name} contains forbidden unwrap call"
        );
        assert!(
            !content.contains(call_ex),
            "{file_name} contains forbidden expect call"
        );
        assert!(
            !content.contains(call_pn),
            "{file_name} contains forbidden panic macro"
        );
        assert!(
            !content.contains(call_td),
            "{file_name} contains forbidden todo macro"
        );
        assert!(
            !content.contains(call_ui),
            "{file_name} contains forbidden unimplemented macro"
        );
    }
    assert!(checked_files >= 7);
    Ok(())
}

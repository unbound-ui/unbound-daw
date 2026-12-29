use std::collections::BTreeMap;

use serde_json::json;
use unbound_daw_core::session_launcher::{
    FollowAction, FollowActionConfig, FollowActionDuration, LaunchQuantize,
    SESSION_LAUNCHER_EXTENSION_KEY, SceneId, SessionCommand, SessionDocument, SessionEvent,
    SessionHistory, SessionLauncherError, SessionScene, SessionToArrangementRecorder,
    SessionTransaction, SlotClipRef, SlotClipSource, SlotPlayState, advance_to_tick,
    load_session_document, next_quantize_boundary_tick, queue_launch_slot, queue_stop_track,
    save_session_document, stop_all_clips, strictly_next_quantize_boundary_tick, trigger_scene,
};
use unbound_daw_core::{
    Actor, AudioAssetRef, AudioClip, AudioFadeCurve, AudioStretchMode, BeatUnit, BpmMilli,
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, NodeKindId, NodeSpec,
    NonEmptyString, PPQ, Pan, PatchGraph, PatchNode, PatchNodeId, PortDirection, PortKind,
    PortName, PortSpec, Project, StaticNodeRegistry, StretchRatioMilli, TempoCurve, TempoMap,
    TempoPoint, Tick, TickDuration, TimeSignature, TimeSignaturePoint, Timebase, Track,
    TrackFreezeState, TrackRecordArm, decode_json, encode_json,
};

fn test_registry() -> StaticNodeRegistry {
    let mut reg = StaticNodeRegistry::new();
    reg.register(NodeSpec {
        kind: NodeKindId::new("audio.pass").expect("kind"),
        ports: vec![PortSpec {
            name: PortName::new("out").expect("port"),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });
    reg
}

fn test_patch(node_id: PatchNodeId) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new("audio.pass").expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn non_empty(value: &str) -> NonEmptyString {
    NonEmptyString::new(value.to_string()).expect("valid non-empty string")
}

fn build_test_project() -> (
    Project,
    unbound_daw_core::TrackId,
    unbound_daw_core::TrackId,
) {
    let ts = TimeSignature::new(4, BeatUnit::Quarter).expect("4/4");
    let bpm = BpmMilli::new(120_000).expect("120 bpm");
    let mut project = Project::new(non_empty("M6 Session Test"), Timebase::new(bpm, ts));
    let track_a = project.id_allocator.allocate_track().expect("track a");
    let track_b = project.id_allocator.allocate_track().expect("track b");

    for (tid, name) in [(track_a, "Synth"), (track_b, "Drums")] {
        let node_id = project.id_allocator.allocate_patch_node().expect("node");
        project.tracks.insert(
            tid,
            Track {
                id: tid,
                name: non_empty(name),
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).expect("0 dB"),
                pan: Pan::new(0.0).expect("center"),
                color_index: 0,
                output_target: BusTarget::Master,
                sends: BTreeMap::new(),
                record_arm: TrackRecordArm::default(),
                patch: test_patch(node_id),
                clips: BTreeMap::new(),
                audio_clips: BTreeMap::new(),
                freeze_state: TrackFreezeState::default(),
                extra_fields: BTreeMap::new(),
            },
        );
    }

    (project, track_a, track_b)
}

fn midi_slot_clip(clip_id: unbound_daw_core::ClipId, name: &str, length_ticks: u64) -> SlotClipRef {
    SlotClipRef {
        source: SlotClipSource::Midi { clip_id },
        name: non_empty(name),
        start_offset_ticks: 0,
        length_ticks: TickDuration::new(length_ticks).expect("duration"),
        loop_enabled: true,
        loop_start_ticks: 0,
        loop_length_ticks: TickDuration::new(length_ticks).expect("loop len"),
        extra_fields: BTreeMap::new(),
    }
}

#[test]
fn schema_v1_compat_roundtrip_and_extra_fields_preservation() {
    let (mut project, track_a, _) = build_test_project();
    project
        .extra_fields
        .insert("unrelated_extension".to_string(), json!({"keep": 42}));

    let registry = test_registry();
    let legacy_json = encode_json(&project).expect("encode legacy");
    let mut restored_legacy = decode_json(&legacy_json, &registry)
        .expect("decode legacy")
        .project;
    assert!(
        !restored_legacy
            .extra_fields
            .contains_key(SESSION_LAUNCHER_EXTENSION_KEY)
    );

    let empty_doc = load_session_document(&restored_legacy).expect("load default");
    assert!(empty_doc.is_default_empty());

    let mut doc = SessionDocument::default();
    let scene_id = doc.allocate_scene_id().expect("scene id");
    doc.scenes.push(SessionScene {
        id: scene_id,
        name: non_empty("Intro"),
        color_index: 3,
        bpm_override: Some(128.5),
        time_signature_override: Some(TimeSignature::new(3, BeatUnit::Quarter).expect("3/4")),
        extra_fields: BTreeMap::from([("future_scene_flag".to_string(), json!(true))]),
    });
    let clip_id = restored_legacy.id_allocator.allocate_clip().expect("clip");
    let slot = doc.ensure_slot_mut(track_a, scene_id);
    slot.clip = Some(midi_slot_clip(clip_id, "Lead Riff", PPQ * 4));
    slot.quantize = LaunchQuantize::Beat1;

    save_session_document(&mut restored_legacy, &doc).expect("save session");
    let json_with_session = encode_json(&restored_legacy).expect("encode with session");
    let reloaded_project = decode_json(&json_with_session, &registry)
        .expect("decode with session")
        .project;

    assert_eq!(
        reloaded_project.extra_fields.get("unrelated_extension"),
        Some(&json!({"keep": 42}))
    );
    let reloaded_doc = load_session_document(&reloaded_project).expect("reload session");
    assert_eq!(reloaded_doc, doc);
    assert_eq!(
        reloaded_doc.scenes[0].extra_fields.get("future_scene_flag"),
        Some(&json!(true))
    );
}

#[test]
fn launch_quantize_alignment_across_tempo_and_meter_changes() {
    let ts_4_4 = TimeSignature::new(4, BeatUnit::Quarter).expect("4/4");
    let ts_3_4 = TimeSignature::new(3, BeatUnit::Quarter).expect("3/4");
    let ts_6_8 = TimeSignature::new(6, BeatUnit::Eighth).expect("6/8");
    let bar_4_4 = ts_4_4.ticks_per_bar();
    let bar_3_4 = ts_3_4.ticks_per_bar();
    let beat_4_4 = ts_4_4.ticks_per_beat();
    let beat_6_8 = ts_6_8.ticks_per_beat();

    let tempo_map = TempoMap::new(
        vec![
            TempoPoint {
                tick: Tick::new(0),
                bpm_milli: BpmMilli::new(120_000).expect("120"),
                curve: TempoCurve::Step,
            },
            TempoPoint {
                tick: Tick::new(bar_4_4 * 2),
                bpm_milli: BpmMilli::new(140_000).expect("140"),
                curve: TempoCurve::Linear,
            },
        ],
        vec![
            TimeSignaturePoint {
                tick: Tick::new(0),
                time_signature: ts_4_4,
            },
            TimeSignaturePoint {
                tick: Tick::new(bar_4_4 * 2),
                time_signature: ts_3_4,
            },
            TimeSignaturePoint {
                tick: Tick::new(bar_4_4 * 2 + bar_3_4 * 2),
                time_signature: ts_6_8,
            },
        ],
    )
    .expect("valid tempo map");

    assert_eq!(
        next_quantize_boundary_tick(
            Tick::new(0),
            LaunchQuantize::Bar1,
            LaunchQuantize::Bar1,
            &tempo_map
        )
        .expect("tick 0"),
        Tick::new(0)
    );
    assert_eq!(
        next_quantize_boundary_tick(
            Tick::new(123),
            LaunchQuantize::None,
            LaunchQuantize::Bar1,
            &tempo_map
        )
        .expect("none"),
        Tick::new(123)
    );
    assert_eq!(
        next_quantize_boundary_tick(
            Tick::new(123),
            LaunchQuantize::Beat1,
            LaunchQuantize::Bar1,
            &tempo_map
        )
        .expect("beat1"),
        Tick::new(beat_4_4)
    );
    assert_eq!(
        next_quantize_boundary_tick(
            Tick::new(123),
            LaunchQuantize::Bar1,
            LaunchQuantize::Beat1,
            &tempo_map
        )
        .expect("bar1"),
        Tick::new(bar_4_4)
    );
    assert_eq!(
        next_quantize_boundary_tick(
            Tick::new(123),
            LaunchQuantize::Bar2,
            LaunchQuantize::Beat1,
            &tempo_map
        )
        .expect("bar2"),
        Tick::new(bar_4_4 * 2)
    );
    assert_eq!(
        next_quantize_boundary_tick(
            Tick::new(123),
            LaunchQuantize::Bar4,
            LaunchQuantize::Beat1,
            &tempo_map
        )
        .expect("bar4 across 3/4"),
        Tick::new(bar_4_4 * 2 + bar_3_4 * 2)
    );

    let inside_3_4 = bar_4_4 * 2 + 10;
    assert_eq!(
        next_quantize_boundary_tick(
            Tick::new(inside_3_4),
            LaunchQuantize::Global,
            LaunchQuantize::Bar1,
            &tempo_map,
        )
        .expect("bar1 in 3/4"),
        Tick::new(bar_4_4 * 2 + bar_3_4)
    );

    let inside_6_8 = bar_4_4 * 2 + bar_3_4 * 2 + 1;
    assert_eq!(
        next_quantize_boundary_tick(
            Tick::new(inside_6_8),
            LaunchQuantize::Beat1,
            LaunchQuantize::Bar1,
            &tempo_map,
        )
        .expect("beat1 in 6/8"),
        Tick::new(bar_4_4 * 2 + bar_3_4 * 2 + beat_6_8)
    );

    assert_eq!(
        strictly_next_quantize_boundary_tick(
            Tick::new(0),
            LaunchQuantize::Bar1,
            LaunchQuantize::Bar1,
            &tempo_map,
        )
        .expect("strictly next"),
        Tick::new(bar_4_4)
    );
}

#[test]
fn single_track_mutual_exclusion_queue_replacement_and_scene_trigger() {
    let (mut project, track_a, track_b) = build_test_project();
    let tempo_map = project.effective_tempo_map();
    let bar = PPQ * 4;

    let mut doc = SessionDocument {
        global_quantize: LaunchQuantize::Bar1,
        ..SessionDocument::default()
    };
    let s1 = doc.allocate_scene_id().expect("s1");
    let s2 = doc.allocate_scene_id().expect("s2");
    let s3 = doc.allocate_scene_id().expect("s3");
    for (id, name) in [(s1, "Verse"), (s2, "Chorus"), (s3, "Bridge")] {
        doc.scenes.push(SessionScene {
            id,
            name: non_empty(name),
            color_index: 1,
            bpm_override: None,
            time_signature_override: None,
            extra_fields: BTreeMap::new(),
        });
    }

    let c1 = project.id_allocator.allocate_clip().expect("c1");
    let c2 = project.id_allocator.allocate_clip().expect("c2");
    let c3 = project.id_allocator.allocate_clip().expect("c3");
    let c4 = project.id_allocator.allocate_clip().expect("c4");

    doc.ensure_slot_mut(track_a, s1).clip = Some(midi_slot_clip(c1, "Synth A1", bar));
    doc.ensure_slot_mut(track_a, s2).clip = Some(midi_slot_clip(c2, "Synth A2", bar));
    doc.ensure_slot_mut(track_a, s3).clip = Some(midi_slot_clip(c3, "Synth A3", bar));
    doc.ensure_slot_mut(track_b, s1).clip = Some(midi_slot_clip(c4, "Drums B1", bar));

    let ev = trigger_scene(&mut doc, s1, Tick::new(0), &tempo_map).expect("trigger s1");
    assert!(
        ev.iter()
            .any(|e| matches!(e, SessionEvent::SceneTriggered { scene_id, .. } if *scene_id == s1))
    );
    assert_eq!(
        doc.track_state(track_a).and_then(|s| s.active_scene_id),
        Some(s1)
    );
    assert_eq!(
        doc.track_state(track_b).and_then(|s| s.active_scene_id),
        Some(s1)
    );

    let q1 = queue_launch_slot(&mut doc, track_a, s2, Tick::new(100), &tempo_map, false)
        .expect("queue s2");
    assert_eq!(
        q1,
        vec![SessionEvent::SlotLaunchQueued {
            track_id: track_a,
            scene_id: s2,
            target_tick: Tick::new(bar),
        }]
    );
    assert_eq!(
        doc.slot(track_a, s2).map(|s| s.play_state),
        Some(SlotPlayState::QueuedLaunch {
            target_tick: Tick::new(bar),
        })
    );

    queue_launch_slot(&mut doc, track_a, s3, Tick::new(200), &tempo_map, false)
        .expect("replace with s3");
    assert_eq!(
        doc.slot(track_a, s2).map(|s| s.play_state),
        Some(SlotPlayState::Stopped)
    );
    assert_eq!(
        doc.slot(track_a, s3).map(|s| s.play_state),
        Some(SlotPlayState::QueuedLaunch {
            target_tick: Tick::new(bar),
        })
    );

    let adv = advance_to_tick(&mut doc, Tick::new(bar), &tempo_map).expect("advance bar 2");
    assert!(adv.contains(&SessionEvent::SlotStopped {
        track_id: track_a,
        scene_id: s1,
        tick: Tick::new(bar),
    }));
    assert!(adv.contains(&SessionEvent::SlotLaunched {
        track_id: track_a,
        scene_id: s3,
        tick: Tick::new(bar),
        is_recording: false,
    }));
    assert_eq!(
        doc.track_state(track_a).and_then(|s| s.active_scene_id),
        Some(s3)
    );
    assert_eq!(
        doc.track_state(track_b).and_then(|s| s.active_scene_id),
        Some(s1)
    );

    trigger_scene(&mut doc, s2, Tick::new(bar + 10), &tempo_map).expect("trigger s2");
    advance_to_tick(&mut doc, Tick::new(bar * 2), &tempo_map).expect("advance bar 3");
    assert_eq!(
        doc.track_state(track_a).and_then(|s| s.active_scene_id),
        Some(s2)
    );
    assert_eq!(
        doc.track_state(track_b).and_then(|s| s.active_scene_id),
        None
    );

    queue_stop_track(&mut doc, track_a, Tick::new(bar * 2 + 10), &tempo_map).expect("queue stop");
    assert_eq!(
        doc.slot(track_a, s2).map(|s| s.play_state),
        Some(SlotPlayState::QueuedStop {
            target_tick: Tick::new(bar * 3),
        })
    );
    advance_to_tick(&mut doc, Tick::new(bar * 3), &tempo_map).expect("advance bar 4");
    assert_eq!(
        doc.track_state(track_a).and_then(|s| s.active_scene_id),
        None
    );

    trigger_scene(&mut doc, s1, Tick::new(bar * 3), &tempo_map).expect("relaunch s1");
    stop_all_clips(&mut doc, Tick::new(bar * 3 + 1), &tempo_map).expect("stop all");
    advance_to_tick(&mut doc, Tick::new(bar * 4), &tempo_map).expect("advance stop all");
    assert_eq!(
        doc.track_state(track_a).and_then(|s| s.active_scene_id),
        None
    );
    assert_eq!(
        doc.track_state(track_b).and_then(|s| s.active_scene_id),
        None
    );
}

#[test]
fn follow_actions_deterministic_evolution_and_chaining() {
    let (mut project, track_a, _) = build_test_project();
    let tempo_map = project.effective_tempo_map();
    let bar = PPQ * 4;

    let mut build_doc = |seed: u64| -> (SessionDocument, [SceneId; 4]) {
        let mut doc = SessionDocument {
            global_quantize: LaunchQuantize::None,
            prng_seed: seed,
            ..SessionDocument::default()
        };
        let s1 = doc.allocate_scene_id().expect("s1");
        let s2 = doc.allocate_scene_id().expect("s2");
        let s3 = doc.allocate_scene_id().expect("s3");
        let s4 = doc.allocate_scene_id().expect("s4");
        for (id, name) in [(s1, "S1"), (s2, "S2"), (s3, "S3"), (s4, "S4")] {
            doc.scenes.push(SessionScene {
                id,
                name: non_empty(name),
                color_index: 0,
                bpm_override: None,
                time_signature_override: None,
                extra_fields: BTreeMap::new(),
            });
            let cid = project.id_allocator.allocate_clip().expect("cid");
            let slot = doc.ensure_slot_mut(track_a, id);
            slot.clip = Some(midi_slot_clip(cid, name, bar));
        }
        doc.ensure_slot_mut(track_a, s1).follow_action = FollowActionConfig {
            enabled: true,
            action_a: FollowAction::Next,
            action_b: FollowAction::Last,
            chance_a_percent: 60,
            follow_after_bars_beats: FollowActionDuration::new(1, 0),
        };
        doc.ensure_slot_mut(track_a, s2).follow_action = FollowActionConfig {
            enabled: true,
            action_a: FollowAction::Other,
            action_b: FollowAction::Any,
            chance_a_percent: 50,
            follow_after_bars_beats: FollowActionDuration::new(1, 0),
        };
        doc.ensure_slot_mut(track_a, s3).follow_action = FollowActionConfig {
            enabled: true,
            action_a: FollowAction::Previous,
            action_b: FollowAction::First,
            chance_a_percent: 70,
            follow_after_bars_beats: FollowActionDuration::new(1, 0),
        };
        doc.ensure_slot_mut(track_a, s4).follow_action = FollowActionConfig {
            enabled: true,
            action_a: FollowAction::PlayAgain,
            action_b: FollowAction::Stop,
            chance_a_percent: 50,
            follow_after_bars_beats: FollowActionDuration::new(1, 0),
        };
        (doc, [s1, s2, s3, s4])
    };

    let (mut run_a, [s1_a, ..]) = build_doc(0x1234_5678_9ABC_DEF0);
    let (mut run_b, [s1_b, ..]) = build_doc(0x1234_5678_9ABC_DEF0);

    queue_launch_slot(&mut run_a, track_a, s1_a, Tick::new(0), &tempo_map, false)
        .expect("launch a");
    queue_launch_slot(&mut run_b, track_a, s1_b, Tick::new(0), &tempo_map, false)
        .expect("launch b");

    let events_a = advance_to_tick(&mut run_a, Tick::new(bar * 8), &tempo_map).expect("adv a");
    let events_b = advance_to_tick(&mut run_b, Tick::new(bar * 8), &tempo_map).expect("adv b");
    assert_eq!(events_a, events_b);
    assert!(
        events_a
            .iter()
            .any(|e| matches!(e, SessionEvent::FollowActionTriggered { .. }))
    );

    let mut stop_doc = SessionDocument {
        global_quantize: LaunchQuantize::None,
        ..SessionDocument::default()
    };
    let only_s = stop_doc.allocate_scene_id().expect("only s");
    stop_doc.scenes.push(SessionScene {
        id: only_s,
        name: non_empty("OneShot"),
        color_index: 2,
        bpm_override: None,
        time_signature_override: None,
        extra_fields: BTreeMap::new(),
    });
    let cid = project.id_allocator.allocate_clip().expect("cid");
    let slot = stop_doc.ensure_slot_mut(track_a, only_s);
    slot.clip = Some(midi_slot_clip(cid, "OneShot", bar));
    slot.follow_action = FollowActionConfig {
        enabled: true,
        action_a: FollowAction::Stop,
        action_b: FollowAction::None,
        chance_a_percent: 100,
        follow_after_bars_beats: FollowActionDuration::new(0, 2),
    };
    queue_launch_slot(
        &mut stop_doc,
        track_a,
        only_s,
        Tick::new(0),
        &tempo_map,
        false,
    )
    .expect("launch");
    let stop_events =
        advance_to_tick(&mut stop_doc, Tick::new(PPQ * 2), &tempo_map).expect("adv 2 beats");
    assert!(stop_events.contains(&SessionEvent::SlotStopped {
        track_id: track_a,
        scene_id: only_s,
        tick: Tick::new(PPQ * 2),
    }));
    assert_eq!(
        stop_doc
            .track_state(track_a)
            .and_then(|s| s.active_scene_id),
        None
    );
}

#[test]
fn session_to_arrangement_recording_loop_expansion_and_undo_redo() {
    let (mut project, track_midi, track_audio) = build_test_project();
    let bar = PPQ * 4;

    let src_midi_id = project.id_allocator.allocate_clip().expect("src midi");
    let note1 = project.id_allocator.allocate_note().expect("n1");
    let note2 = project.id_allocator.allocate_note().expect("n2");
    let mut notes = BTreeMap::new();
    notes.insert(
        note1,
        MidiNote {
            id: note1,
            start_offset: Tick::new(0),
            duration: TickDuration::new(PPQ).expect("1 beat"),
            pitch: MidiPitch::new(60).expect("C4"),
            velocity: MidiVelocity::new(100).expect("vel"),
            extra_fields: BTreeMap::new(),
        },
    );
    notes.insert(
        note2,
        MidiNote {
            id: note2,
            start_offset: Tick::new(PPQ * 2),
            duration: TickDuration::new(PPQ * 2).expect("2 beats"),
            pitch: MidiPitch::new(64).expect("E4"),
            velocity: MidiVelocity::new(96).expect("vel"),
            extra_fields: BTreeMap::new(),
        },
    );
    project
        .tracks
        .get_mut(&track_midi)
        .expect("midi track")
        .clips
        .insert(
            src_midi_id,
            MidiClip {
                id: src_midi_id,
                name: non_empty("Source Synth"),
                start: Tick::new(0),
                duration: TickDuration::new(bar).expect("1 bar"),
                notes,
                extra_fields: BTreeMap::new(),
            },
        );

    let asset_id = project.id_allocator.allocate_audio_asset().expect("asset");
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: non_empty("DrumLoop.wav"),
            relative_path: "assets/drum_loop.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 96_000,
            content_fnv1a_64: 0xDEAD_BEEF,
            extra_fields: BTreeMap::new(),
        },
    );
    let src_audio_id = project
        .id_allocator
        .allocate_audio_clip()
        .expect("src audio");
    project
        .tracks
        .get_mut(&track_audio)
        .expect("audio track")
        .audio_clips
        .insert(
            src_audio_id,
            AudioClip {
                id: src_audio_id,
                asset_id,
                name: non_empty("Source Drums"),
                start: Tick::new(0),
                duration: TickDuration::new(bar).expect("1 bar"),
                source_offset_frames: 1_000,
                gain_db: GainDb::new(-3.0).expect("-3 dB"),
                fade_in_ticks: 10,
                fade_out_ticks: 20,
                fade_curve: AudioFadeCurve::EqualPower,
                muted: false,
                stretch_mode: AudioStretchMode::Wsola,
                stretch_ratio_milli: StretchRatioMilli::UNITY,
                source_bpm_milli: Some(BpmMilli::new(120_000).expect("120")),
                extra_fields: BTreeMap::new(),
            },
        );

    let mut history = SessionHistory::new(32).expect("history");
    let setup_tx = SessionTransaction::new(
        Actor::Human,
        non_empty("Setup Session"),
        vec![
            SessionCommand::SetGlobalQuantize {
                quantize: LaunchQuantize::Bar1,
            },
            SessionCommand::AddScene {
                scene_id: Some(SceneId::new(1)),
                name: non_empty("Main Loop"),
                color_index: 4,
                bpm_override: None,
                time_signature_override: None,
            },
            SessionCommand::AssignSlotClip {
                track_id: track_midi,
                scene_id: SceneId::new(1),
                clip: SlotClipRef {
                    source: SlotClipSource::Midi {
                        clip_id: src_midi_id,
                    },
                    name: non_empty("Bass Groove"),
                    start_offset_ticks: 0,
                    length_ticks: TickDuration::new(bar).expect("1 bar"),
                    loop_enabled: true,
                    loop_start_ticks: 0,
                    loop_length_ticks: TickDuration::new(bar).expect("1 bar"),
                    extra_fields: BTreeMap::new(),
                },
            },
            SessionCommand::AssignSlotClip {
                track_id: track_audio,
                scene_id: SceneId::new(1),
                clip: SlotClipRef {
                    source: SlotClipSource::Audio {
                        clip_id: src_audio_id,
                        asset_id,
                    },
                    name: non_empty("Breakbeat"),
                    start_offset_ticks: PPQ,
                    length_ticks: TickDuration::new(bar).expect("1 bar"),
                    loop_enabled: true,
                    loop_start_ticks: 0,
                    loop_length_ticks: TickDuration::new(bar).expect("1 bar"),
                    extra_fields: BTreeMap::new(),
                },
            },
        ],
    )
    .expect("setup tx");
    history
        .commit(&mut project, setup_tx)
        .expect("commit setup");

    let mut recorder = SessionToArrangementRecorder::new();
    let doc_before = load_session_document(&project).expect("load doc");
    recorder
        .start_recording(Tick::new(0), &doc_before)
        .expect("start recording");

    let launch_tx = SessionTransaction::new(
        Actor::Human,
        non_empty("Trigger Scene 1"),
        vec![SessionCommand::TriggerScene {
            scene_id: SceneId::new(1),
            current_tick: Tick::new(0),
        }],
    )
    .expect("launch tx");
    let launch_out = history
        .commit(&mut project, launch_tx)
        .expect("commit launch");
    let doc_after_launch = load_session_document(&project).expect("load after launch");
    recorder.record_events(&launch_out.events, &doc_after_launch);

    let stop_tick = Tick::new(bar * 2 + PPQ * 2);
    let stop_ev = recorder.stop_recording(stop_tick).expect("stop recording");
    assert_eq!(
        stop_ev,
        SessionEvent::RecordingStopped {
            end_tick: stop_tick,
            captured_segments: 2,
        }
    );

    let plan = recorder
        .build_materialization_plan(&project)
        .expect("build plan");
    assert_eq!(plan.midi_clips.len(), 3);
    assert_eq!(plan.midi_clips[0].start, Tick::new(0));
    assert_eq!(
        plan.midi_clips[0].duration,
        TickDuration::new(bar).expect("bar")
    );
    assert_eq!(plan.midi_clips[0].name, non_empty("Bass Groove"));
    assert_eq!(plan.midi_clips[0].notes.len(), 2);
    assert_eq!(plan.midi_clips[2].start, Tick::new(bar * 2));
    assert_eq!(
        plan.midi_clips[2].duration,
        TickDuration::new(PPQ * 2).expect("half bar")
    );
    assert_eq!(plan.midi_clips[2].notes.len(), 1);

    assert_eq!(plan.audio_clips.len(), 3);
    assert_eq!(plan.audio_clips[0].name, non_empty("Breakbeat"));
    assert_eq!(plan.audio_clips[0].source_offset_ticks, PPQ);
    assert_eq!(plan.audio_clips[0].source_offset_frames, 1_000 + 24_000);
    assert_eq!(plan.audio_clips[1].source_offset_ticks, 0);
    assert_eq!(plan.audio_clips[1].source_offset_frames, 1_000);

    let midi_before = project.tracks[&track_midi].clips.len();
    let audio_before = project.tracks[&track_audio].audio_clips.len();

    let commit_tx = SessionTransaction::new(
        Actor::Human,
        non_empty("Commit Recorded Session"),
        vec![SessionCommand::CommitArrangementPlan { plan }],
    )
    .expect("commit tx");
    let commit_out = history
        .commit(&mut project, commit_tx)
        .expect("commit plan");
    assert_eq!(
        commit_out.events,
        vec![SessionEvent::RecordingCommitted {
            written_midi_clips: 3,
            written_audio_clips: 3,
        }]
    );
    assert_eq!(project.tracks[&track_midi].clips.len(), midi_before + 3);
    assert_eq!(
        project.tracks[&track_audio].audio_clips.len(),
        audio_before + 3
    );

    history.undo(&mut project).expect("undo commit");
    assert_eq!(project.tracks[&track_midi].clips.len(), midi_before);
    assert_eq!(project.tracks[&track_audio].audio_clips.len(), audio_before);
    assert!(history.can_redo());

    history.redo(&mut project).expect("redo commit");
    assert_eq!(project.tracks[&track_midi].clips.len(), midi_before + 3);
    assert_eq!(
        project.tracks[&track_audio].audio_clips.len(),
        audio_before + 3
    );
}

#[test]
fn transaction_atomicity_scene_mutations_and_validation_errors() {
    let (mut project, track_a, _) = build_test_project();
    let mut history = SessionHistory::new(8).expect("history");

    let tx1 = SessionTransaction::new(
        Actor::Agent,
        non_empty("Create Two Scenes"),
        vec![
            SessionCommand::AddScene {
                scene_id: Some(SceneId::new(10)),
                name: non_empty("A"),
                color_index: 0,
                bpm_override: Some(120.0),
                time_signature_override: None,
            },
            SessionCommand::AddScene {
                scene_id: Some(SceneId::new(20)),
                name: non_empty("B"),
                color_index: 5,
                bpm_override: None,
                time_signature_override: None,
            },
            SessionCommand::ReorderScene {
                scene_id: SceneId::new(20),
                target_index: 0,
            },
            SessionCommand::UpdateScene {
                scene_id: SceneId::new(20),
                name: Some(non_empty("B Renamed")),
                color_index: Some(7),
                bpm_override: Some(Some(132.0)),
                time_signature_override: None,
            },
        ],
    )
    .expect("tx1");
    history.commit(&mut project, tx1).expect("commit tx1");

    let doc = load_session_document(&project).expect("doc");
    assert_eq!(doc.scenes.len(), 2);
    assert_eq!(doc.scenes[0].id, SceneId::new(20));
    assert_eq!(doc.scenes[0].name, non_empty("B Renamed"));
    assert_eq!(doc.scenes[0].bpm_override, Some(132.0));

    let bad_tx = SessionTransaction::new(
        Actor::Agent,
        non_empty("Atomic Failure Test"),
        vec![
            SessionCommand::SetGlobalQuantize {
                quantize: LaunchQuantize::Bar4,
            },
            SessionCommand::SetSlotFollowAction {
                track_id: track_a,
                scene_id: SceneId::new(20),
                follow_action: FollowActionConfig {
                    enabled: true,
                    action_a: FollowAction::Next,
                    action_b: FollowAction::Stop,
                    chance_a_percent: 101,
                    follow_after_bars_beats: FollowActionDuration::new(1, 0),
                },
            },
        ],
    )
    .expect("bad tx");
    let err = history
        .commit(&mut project, bad_tx)
        .expect_err("must reject invalid chance");
    assert_eq!(
        err,
        SessionLauncherError::InvalidFollowChance { value: 101 }
    );

    let doc_after_err = load_session_document(&project).expect("doc unchanged");
    assert_eq!(doc_after_err.global_quantize, LaunchQuantize::Bar1);

    let remove_tx = SessionTransaction::new(
        Actor::Human,
        non_empty("Remove Scene 10"),
        vec![SessionCommand::RemoveScene {
            scene_id: SceneId::new(10),
        }],
    )
    .expect("remove tx");
    history.commit(&mut project, remove_tx).expect("remove");
    assert_eq!(
        load_session_document(&project).expect("doc").scenes.len(),
        1
    );

    history.undo(&mut project).expect("undo remove");
    assert_eq!(
        load_session_document(&project).expect("doc").scenes.len(),
        2
    );
}

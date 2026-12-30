use std::collections::BTreeMap;

use crate::audio_clip::{AudioAssetRef, AudioFadeCurve};
use crate::freeze::TrackFreezeState;
use crate::id::{AudioAssetId, ClipId, TrackId};
use crate::midi_record::TrackRecordArm;
use crate::model::{BusTarget, GainDb, MidiClip, Pan, Project, Track};
use crate::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use crate::tempo_map::{AudioStretchMode, StretchRatioMilli};
use crate::timebase::{
    BeatUnit, BpmMilli, PPQ, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};

use super::*;

fn make_empty_patch(project: &mut Project) -> PatchGraph {
    let out_id = project.id_allocator.allocate_patch_node().unwrap();
    PatchGraph::new(PatchNode {
        id: out_id,
        kind: NodeKindId::new("audio.out").unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn make_test_project() -> (Project, TrackId, TrackId, AudioAssetId) {
    let bpm = BpmMilli::new(120_000).unwrap();
    let ts = TimeSignature::new(4, BeatUnit::Quarter).unwrap();
    let mut project = Project::new(
        NonEmptyString::new("Live Session Test").unwrap(),
        Timebase::new(bpm, ts),
    );

    let t_midi = project.id_allocator.allocate_track().unwrap();
    let t_audio = project.id_allocator.allocate_track().unwrap();
    let asset_id = project.id_allocator.allocate_audio_asset().unwrap();

    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("Drum Loop").unwrap(),
            relative_path: "audio/drum_loop.wav".to_owned(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 960_000,
            content_fnv1a_64: 0x1234_5678_9abc_def0,
            extra_fields: BTreeMap::new(),
        },
    );

    let baseline_clip_id = project.id_allocator.allocate_clip().unwrap();
    let mut existing_midi_clips = BTreeMap::new();
    existing_midi_clips.insert(
        baseline_clip_id,
        MidiClip {
            id: baseline_clip_id,
            name: NonEmptyString::new("Existing Intro").unwrap(),
            start: Tick::new(0),
            duration: TickDuration::new(PPQ * 2).unwrap(),
            notes: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );

    let patch_midi = make_empty_patch(&mut project);
    let patch_audio = make_empty_patch(&mut project);

    project.tracks.insert(
        t_midi,
        Track {
            id: t_midi,
            name: NonEmptyString::new("Synth Lead").unwrap(),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            color_index: 1,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: patch_midi,
            clips: existing_midi_clips,
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        t_audio,
        Track {
            id: t_audio,
            name: NonEmptyString::new("Drums").unwrap(),
            mute: false,
            solo: true,
            gain_db: GainDb::new(-3.0).unwrap(),
            pan: Pan::new(0.1).unwrap(),
            color_index: 2,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm {
                armed: true,
                ..TrackRecordArm::default()
            },
            patch: patch_audio,
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    (project, t_midi, t_audio, asset_id)
}

fn make_test_catalog(t_midi: TrackId, t_audio: TrackId, asset_id: AudioAssetId) -> SlotCatalog {
    let mut catalog = SlotCatalog::new();
    catalog.insert(
        SlotCoordinate::new(t_midi, 0),
        SlotMediaSource::Midi {
            source_clip_id: ClipId::new(100),
            clip_name: "Lead Hook A".to_owned(),
            loop_enabled: true,
            loop_start_ticks: 0,
            loop_length_ticks: PPQ * 4,
            notes: vec![
                MidiNoteTemplate {
                    start_offset: Tick::new(0),
                    duration: TickDuration::new(PPQ).unwrap(),
                    pitch_raw: 60,
                    velocity_raw: 100,
                },
                MidiNoteTemplate {
                    start_offset: Tick::new(PPQ * 2),
                    duration: TickDuration::new(PPQ).unwrap(),
                    pitch_raw: 64,
                    velocity_raw: 110,
                },
            ],
        },
    );
    catalog.insert(
        SlotCoordinate::new(t_midi, 1),
        SlotMediaSource::Midi {
            source_clip_id: ClipId::new(101),
            clip_name: "Lead Hook B".to_owned(),
            loop_enabled: true,
            loop_start_ticks: 0,
            loop_length_ticks: PPQ * 2,
            notes: vec![MidiNoteTemplate {
                start_offset: Tick::new(0),
                duration: TickDuration::new(PPQ).unwrap(),
                pitch_raw: 67,
                velocity_raw: 120,
            }],
        },
    );
    catalog.insert(
        SlotCoordinate::new(t_audio, 0),
        SlotMediaSource::Audio {
            asset_id,
            clip_name: "Drum Groove A".to_owned(),
            loop_enabled: true,
            loop_start_frames: 0,
            loop_length_frames: 96_000,
            loop_length_ticks: PPQ * 4,
            gain_db: GainDb::new(-1.5).unwrap(),
            fade_curve: AudioFadeCurve::EqualPower,
            stretch_mode: AudioStretchMode::default(),
            stretch_ratio_milli: StretchRatioMilli::default(),
            source_bpm_milli: Some(BpmMilli::new(120_000).unwrap()),
        },
    );
    catalog
}

fn build_sample_stream(t_midi: TrackId, t_audio: TrackId) -> LiveCaptureStream {
    let sr = SampleRate::new(48_000).unwrap();
    let bpm = BpmMilli::new(120_000).unwrap();
    let ts = TimeSignature::new(4, BeatUnit::Quarter).unwrap();
    let mut stream = LiveCaptureStream::new(sr, bpm, ts);

    let mut scene0 = BTreeMap::new();
    scene0.insert(t_midi, Some(0));
    scene0.insert(t_audio, Some(0));
    stream
        .push_event(
            Tick::new(0),
            SampleFrame::new(0),
            CapturedEventKind::SceneLaunch {
                scene_index: 0,
                track_slots: scene0,
            },
        )
        .unwrap();

    stream
        .push_event(
            Tick::new(PPQ * 5),
            SampleFrame::new(120_000),
            CapturedEventKind::LegatoTransition {
                track_id: t_midi,
                from_scene_index: 0,
                to_scene_index: 1,
                phase_offset_ticks: 0,
                phase_offset_frames: 0,
            },
        )
        .unwrap();

    stream
        .push_event(
            Tick::new(PPQ * 8),
            SampleFrame::new(192_000),
            CapturedEventKind::TempoChange {
                bpm_milli: BpmMilli::new(128_000).unwrap(),
            },
        )
        .unwrap();

    stream
        .push_event(
            Tick::new(PPQ * 10),
            SampleFrame::new(237_000),
            CapturedEventKind::StopAll,
        )
        .unwrap();

    stream
}

#[test]
fn deterministic_baking_produces_identical_plan_and_clips_across_runs() {
    let (_, t_midi, t_audio, asset_id) = make_test_project();
    let catalog = make_test_catalog(t_midi, t_audio, asset_id);
    let stream = build_sample_stream(t_midi, t_audio);
    let options = ArrangementBakeOptions {
        expand_loops_into_slices: true,
        ..ArrangementBakeOptions::default()
    };

    let plan_a = build_arrangement_bake_plan(&stream, &catalog, &options).unwrap();
    let plan_b = build_arrangement_bake_plan(&stream, &catalog, &options).unwrap();

    assert_eq!(plan_a, plan_b);
    assert_eq!(plan_a.plan_fnv1a_64, plan_b.plan_fnv1a_64);
    assert_eq!(plan_a.compute_checksum().unwrap(), plan_a.plan_fnv1a_64);
    assert_eq!(plan_a.segments.len(), 3);
    assert_eq!(plan_a.tempo_changes.len(), 1);
    assert_eq!(plan_a.total_span_ticks, PPQ * 10);

    let legato_seg = plan_a
        .segments
        .iter()
        .find(|s| s.track_id == t_midi && s.scene_index == 1)
        .unwrap();
    assert!(legato_seg.legato_entry);
    assert_eq!(legato_seg.source_offset_ticks, PPQ);
    assert_eq!(legato_seg.fade_in_ticks, DEFAULT_CROSSFADE_TICKS);
}

#[test]
fn apply_and_rollback_restores_project_with_zero_residue() {
    let (mut project, t_midi, t_audio, asset_id) = make_test_project();
    let catalog = make_test_catalog(t_midi, t_audio, asset_id);
    let stream = build_sample_stream(t_midi, t_audio);

    for clear_existing in [false, true] {
        let baseline = project.clone();
        let options = ArrangementBakeOptions {
            clear_existing_overlapping_clips: clear_existing,
            expand_loops_into_slices: false,
            ..ArrangementBakeOptions::default()
        };
        let plan = build_arrangement_bake_plan(&stream, &catalog, &options).unwrap();
        let receipt = apply_arrangement_bake_plan(&mut project, &plan).unwrap();

        assert!(receipt.verify_checksum().unwrap());
        assert_eq!(receipt.before_revision, baseline.revision);
        assert_eq!(project.revision, receipt.after_revision);
        assert_ne!(project, baseline);

        if clear_existing {
            assert_eq!(receipt.track_deltas[&t_midi].removed_midi_clips.len(), 1);
        }

        let mut tampered_receipt = receipt.clone();
        tampered_receipt.plan_fnv1a_64 ^= 1;
        assert!(matches!(
            rollback_arrangement_bake(&mut project, &tampered_receipt),
            Err(SessionBridgeError::ReceiptChecksumMismatch { .. })
        ));

        rollback_arrangement_bake(&mut project, &receipt).unwrap();
        assert_eq!(project, baseline);
    }
}

#[test]
fn apply_rejects_missing_track_atomically_without_mutation() {
    let (mut project, t_midi, t_audio, asset_id) = make_test_project();
    let baseline = project.clone();
    let catalog = make_test_catalog(t_midi, t_audio, asset_id);

    let ghost_track = TrackId::new(9999);
    let mut stream = LiveCaptureStream::new(
        SampleRate::new(48_000).unwrap(),
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    stream
        .push_event(
            Tick::new(0),
            SampleFrame::new(0),
            CapturedEventKind::SlotLaunch {
                track_id: ghost_track,
                scene_index: 0,
                legato: false,
                source_offset_ticks: 0,
                source_offset_frames: 0,
            },
        )
        .unwrap();
    stream
        .push_event(
            Tick::new(PPQ * 4),
            SampleFrame::new(96_000),
            CapturedEventKind::SlotStop {
                track_id: ghost_track,
            },
        )
        .unwrap();

    let plan =
        build_arrangement_bake_plan(&stream, &catalog, &ArrangementBakeOptions::default()).unwrap();
    let err = apply_arrangement_bake_plan(&mut project, &plan).unwrap_err();
    assert_eq!(err, SessionBridgeError::TrackNotFound(ghost_track));
    assert_eq!(project, baseline);
}

#[test]
fn performance_snapshot_lossless_roundtrip_and_tamper_detection() {
    let (mut project, t_midi, t_audio, _) = make_test_project();
    let mut matrix = MatrixCaptureInput {
        active_scene_index: Some(2),
        queued_scene_index: Some(3),
        global_quantize: LaunchQuantizeDto::Bar2,
        ..MatrixCaptureInput::default()
    };
    matrix.active_slots.insert(t_midi, 2);
    matrix.queued_slots.insert(t_audio, 3);
    matrix
        .playback_states
        .insert(t_midi, SlotPlaybackState::Playing { phase_ticks: 1440 });
    matrix
        .playback_states
        .insert(t_audio, SlotPlaybackState::Queued);
    matrix
        .custom_tags
        .insert("section".to_owned(), "chorus".to_owned());

    let snapshot =
        PerformanceSnapshot::capture_from_project(42, "Chorus Drop", &project, &matrix).unwrap();
    assert!(snapshot.verify_checksum().unwrap());

    let json_a = snapshot.to_canonical_json().unwrap();
    let restored_from_json = PerformanceSnapshot::from_canonical_json(&json_a).unwrap();
    assert_eq!(snapshot, restored_from_json);
    let json_b = restored_from_json.to_canonical_json().unwrap();
    assert_eq!(json_a.as_bytes(), json_b.as_bytes());

    let mut tampered = snapshot.clone();
    tampered.global_quantize = LaunchQuantizeDto::None;
    assert!(!tampered.verify_checksum().unwrap());
    let tampered_json = serde_json::to_string(&tampered).unwrap();
    assert!(matches!(
        PerformanceSnapshot::from_canonical_json(&tampered_json),
        Err(SessionBridgeError::SnapshotChecksumMismatch { .. })
    ));

    if let Some(track) = project.tracks.get_mut(&t_midi) {
        track.mute = true;
        track.solo = true;
        track.record_arm.armed = true;
    }
    if let Some(track) = project.tracks.get_mut(&t_audio) {
        track.solo = false;
        track.record_arm.armed = false;
    }
    project.timebase = Timebase::new(
        BpmMilli::new(145_000).unwrap(),
        TimeSignature::new(3, BeatUnit::Quarter).unwrap(),
    );

    let restored_states = snapshot.restore_to_project(&mut project).unwrap();
    assert_eq!(restored_states, snapshot.track_states);
    assert!(!project.tracks[&t_midi].mute);
    assert!(!project.tracks[&t_midi].solo);
    assert!(!project.tracks[&t_midi].record_arm.armed);
    assert!(project.tracks[&t_audio].solo);
    assert!(project.tracks[&t_audio].record_arm.armed);
    assert_eq!(project.timebase.bpm_milli().get(), 120_000);
    assert_eq!(project.timebase.time_signature().numerator(), 4);
}

#[test]
fn setlist_controller_navigation_queue_progress_and_boundary_guards() {
    let (project, _, _, _) = make_test_project();
    let snap1 = PerformanceSnapshot::capture_from_project(
        1,
        "Intro Snap",
        &project,
        &MatrixCaptureInput::default(),
    )
    .unwrap();

    let mut empty = LiveSetlist::new("Empty Show").unwrap();
    assert_eq!(
        SetlistController::new(empty.clone()),
        Err(SessionBridgeError::EmptySetlist)
    );
    assert_eq!(
        LiveSetlist::new("   "),
        Err(SessionBridgeError::InvalidSetlistName)
    );

    let bad_entry = SetlistEntry {
        entry_id: 10,
        title: "Broken Range".to_owned(),
        start_scene_index: 5,
        end_scene_index: 2,
        target_bpm_milli: BpmMilli::new(120_000).unwrap(),
        target_time_signature: TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        transition_policy: SetlistTransitionPolicy::Manual,
        cue_notes: String::new(),
        snapshot_id: None,
    };
    assert!(matches!(
        empty.add_entry(bad_entry),
        Err(SessionBridgeError::InvalidSceneRange { .. })
    ));

    let mut setlist = LiveSetlist::new("Taipei Live Tour").unwrap();
    setlist.register_snapshot(snap1).unwrap();
    setlist
        .add_entry(SetlistEntry {
            entry_id: 1,
            title: "Overture".to_owned(),
            start_scene_index: 0,
            end_scene_index: 2,
            target_bpm_milli: BpmMilli::new(118_000).unwrap(),
            target_time_signature: TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
            transition_policy: SetlistTransitionPolicy::QuantizedNextBar,
            cue_notes: "Fade pad in".to_owned(),
            snapshot_id: Some(1),
        })
        .unwrap();
    setlist
        .add_entry(SetlistEntry {
            entry_id: 2,
            title: "Main Groove".to_owned(),
            start_scene_index: 3,
            end_scene_index: 5,
            target_bpm_milli: BpmMilli::new(126_000).unwrap(),
            target_time_signature: TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
            transition_policy: SetlistTransitionPolicy::AutoOnSceneEnd,
            cue_notes: "Drop bass on bar 5".to_owned(),
            snapshot_id: None,
        })
        .unwrap();
    setlist
        .add_entry(SetlistEntry {
            entry_id: 3,
            title: "Encore".to_owned(),
            start_scene_index: 6,
            end_scene_index: 6,
            target_bpm_milli: BpmMilli::new(132_000).unwrap(),
            target_time_signature: TimeSignature::new(3, BeatUnit::Quarter).unwrap(),
            transition_policy: SetlistTransitionPolicy::ImmediateCrossfade {
                crossfade_ticks: 96,
            },
            cue_notes: "Big finish".to_owned(),
            snapshot_id: None,
        })
        .unwrap();

    assert!(matches!(
        setlist.add_entry(setlist.entries[0].clone()),
        Err(SessionBridgeError::DuplicateSetlistEntryId(1))
    ));

    let json = setlist.to_canonical_json().unwrap();
    let roundtripped = LiveSetlist::from_canonical_json(&json).unwrap();
    assert_eq!(setlist, roundtripped);

    let mut ctrl = SetlistController::new(setlist).unwrap();
    assert_eq!(ctrl.current_index(), 0);
    assert_eq!(ctrl.active_scene_index(), 0);
    assert!(ctrl.current_snapshot().is_some());
    assert_eq!(ctrl.previous_entry().unwrap(), None);

    assert_eq!(ctrl.advance_scene_in_current_entry().unwrap(), Some(1));
    assert_eq!(ctrl.advance_scene_in_current_entry().unwrap(), Some(2));
    assert_eq!(ctrl.advance_scene_in_current_entry().unwrap(), None);

    let next_action = ctrl.next_entry().unwrap().unwrap();
    assert_eq!(next_action.target_entry_id, 2);
    assert_eq!(next_action.target_scene_index, 3);
    assert_eq!(ctrl.progress().unwrap().completion_permille, 333);

    ctrl.queue_next_index(2).unwrap();
    assert_eq!(ctrl.queued_index(), Some(2));
    let committed = ctrl.commit_queued().unwrap().unwrap();
    assert_eq!(committed.target_entry_id, 3);
    assert_eq!(ctrl.next_entry().unwrap(), None);
    assert_eq!(ctrl.progress().unwrap().completion_permille, 1000);

    assert!(matches!(
        ctrl.jump_to_index(99),
        Err(SessionBridgeError::SetlistEntryIndexOutOfBounds { index: 99, len: 3 })
    ));
    assert!(matches!(
        ctrl.jump_to_entry_id(999),
        Err(SessionBridgeError::SetlistEntryNotFound(999))
    ));

    let jumped = ctrl.jump_to_entry_id(1).unwrap();
    assert_eq!(jumped.target_entry_id, 1);
    ctrl.reset().unwrap();
    assert_eq!(ctrl.current_index(), 0);
    assert_eq!(ctrl.progress().unwrap().completion_permille, 0);
}

#[test]
fn extreme_boundaries_empty_out_of_order_unclosed_and_huge_timestamps_are_safe() {
    let (_, t_midi, t_audio, asset_id) = make_test_project();
    let catalog = make_test_catalog(t_midi, t_audio, asset_id);
    let sr = SampleRate::new(48_000).unwrap();
    let bpm = BpmMilli::new(120_000).unwrap();
    let ts = TimeSignature::new(4, BeatUnit::Quarter).unwrap();

    let empty_stream = LiveCaptureStream::new(sr, bpm, ts);
    let empty_plan =
        build_arrangement_bake_plan(&empty_stream, &catalog, &ArrangementBakeOptions::default())
            .unwrap();
    assert!(empty_plan.segments.is_empty());
    assert!(empty_plan.clips.is_empty());
    assert_eq!(empty_plan.total_span_ticks, 0);

    let mut messy = LiveCaptureStream::new(sr, bpm, ts);
    messy.push_raw_event(
        Tick::new(PPQ * 4),
        SampleFrame::new(96_000),
        CapturedEventKind::SlotStop { track_id: t_midi },
    );
    messy.push_raw_event(
        Tick::new(0),
        SampleFrame::new(0),
        CapturedEventKind::SlotLaunch {
            track_id: t_midi,
            scene_index: 0,
            legato: false,
            source_offset_ticks: 0,
            source_offset_frames: 0,
        },
    );
    messy.push_raw_event(
        Tick::new(0),
        SampleFrame::new(0),
        CapturedEventKind::SlotLaunch {
            track_id: t_midi,
            scene_index: 1,
            legato: false,
            source_offset_ticks: 0,
            source_offset_frames: 0,
        },
    );

    let (normalized, report) = messy.normalize();
    assert!(normalized.validate_monotonic().is_ok());
    assert!(report.reordered_events > 0);
    assert_eq!(report.deduplicated_same_tick_events, 1);

    let segs = normalized
        .extract_segments(
            &catalog,
            DEFAULT_CROSSFADE_TICKS,
            DEFAULT_UNCLOSED_TAIL_TICKS,
        )
        .unwrap();
    assert_eq!(segs.len(), 1);
    assert_eq!(segs[0].scene_index, 1);
    assert_eq!(segs[0].start_tick, Tick::new(0));
    assert_eq!(segs[0].end_tick, Tick::new(PPQ * 4));

    let mut huge = LiveCaptureStream::new(sr, bpm, ts);
    let huge_tick = (u64::MAX / 2) - 10_000;
    let huge_sample = (u64::MAX / 2) - 50_000;
    huge.push_event(
        Tick::new(huge_tick),
        SampleFrame::new(huge_sample),
        CapturedEventKind::SlotLaunch {
            track_id: t_midi,
            scene_index: 0,
            legato: false,
            source_offset_ticks: 0,
            source_offset_frames: 0,
        },
    )
    .unwrap();
    let huge_plan =
        build_arrangement_bake_plan(&huge, &catalog, &ArrangementBakeOptions::default()).unwrap();
    assert_eq!(huge_plan.segments.len(), 1);
    assert_eq!(huge_plan.segments[0].start_tick, Tick::new(huge_tick));
    assert!(huge_plan.segments[0].end_tick > huge_plan.segments[0].start_tick);
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("session_arrangement_bridge");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert_eq!(checked_files, 8);
}

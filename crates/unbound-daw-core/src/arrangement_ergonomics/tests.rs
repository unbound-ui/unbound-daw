use std::collections::{BTreeMap, BTreeSet};

use crate::arranger_track::{
    ArrangerSection, ArrangerSectionKind, ArrangerTrackDocument, load_arranger_track,
    store_arranger_track,
};
use crate::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use crate::automation::{AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget};
use crate::id::{
    AudioAssetId, AudioClipId, AutomationLaneId, AutomationPointId, ClipId, NoteId, PatchNodeId,
    TrackId,
};
use crate::model::{GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track};
use crate::patch::{FiniteF64, NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use crate::tempo_map::{TempoCurve, TempoMap, TempoPoint, TimeSignaturePoint};
use crate::timebase::{BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase};

use super::{
    ArrangementErgonomicsError, ArrangementHistory, ArrangerChainPlan, AutoCrossfadeConfig,
    CrossfadeCurveKind, RippleEditConfig, RippleEditMode, RippleOperation,
    adjust_crossfade_boundary, apply_auto_crossfades_to_project,
    apply_micro_crossfade_at_abutments, apply_ripple_operation, detect_track_crossfades,
    evaluate_crossfade_gains, flatten_arranger_chain, preview_ripple_operation, redo_arrangement,
    resolve_playback_position, sample_crossfade_curve, snapshot_project, undo_arrangement,
    verify_crossfade_click_free,
};

const BAR: u64 = PPQ * 4;

fn build_test_project() -> Project {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    let mut project = Project::new(NonEmptyString::new("编排测试工程").expect("name"), timebase);

    let asset_id = project.id_allocator.allocate_audio_asset().expect("asset");
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("人声主干").expect("asset name"),
            relative_path: "audio/vocal.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 48_000 * 120,
            content_fnv1a_64: 0xABCD_1234,
            extra_fields: BTreeMap::new(),
        },
    );

    let t1 = project.id_allocator.allocate_track().expect("t1");
    let t2 = project.id_allocator.allocate_track().expect("t2");
    let t3 = project.id_allocator.allocate_track().expect("t3");

    for (idx, tid) in [t1, t2, t3].into_iter().enumerate() {
        let out_node_id = project.id_allocator.allocate_patch_node().expect("node");
        let output = PatchNode {
            id: out_node_id,
            kind: NodeKindId::new("core.output").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        };
        let mut clips = BTreeMap::new();
        for bar_idx in [0u64, 4, 8, 12] {
            let cid = project.id_allocator.allocate_clip().expect("clip");
            let nid = project.id_allocator.allocate_note().expect("note");
            let mut notes = BTreeMap::new();
            notes.insert(
                nid,
                MidiNote {
                    id: nid,
                    start_offset: Tick::new(0),
                    duration: TickDuration::new(PPQ * 2).expect("ndur"),
                    pitch: MidiPitch::new(60 + (idx as u8) * 4).expect("pitch"),
                    velocity: MidiVelocity::new(100).expect("vel"),
                    extra_fields: BTreeMap::new(),
                },
            );
            clips.insert(
                cid,
                MidiClip {
                    id: cid,
                    name: NonEmptyString::new(format!("片段-{}", bar_idx)).expect("cname"),
                    start: Tick::new(bar_idx * BAR),
                    duration: TickDuration::new(BAR * 2).expect("cdur"),
                    notes,
                    extra_fields: BTreeMap::new(),
                },
            );
        }

        let mut audio_clips = BTreeMap::new();
        let ac1 = project.id_allocator.allocate_audio_clip().expect("ac1");
        let ac2 = project.id_allocator.allocate_audio_clip().expect("ac2");
        audio_clips.insert(
            ac1,
            AudioClip {
                id: ac1,
                asset_id,
                name: NonEmptyString::new("人声甲").expect("ac1 name"),
                start: Tick::new(0),
                duration: TickDuration::new(BAR * 2).expect("dur"),
                source_offset_frames: 0,
                gain_db: GainDb::new(0.0).expect("gain"),
                fade_in_ticks: 0,
                fade_out_ticks: 0,
                fade_curve: AudioFadeCurve::EqualPower,
                muted: false,
                stretch_mode: Default::default(),
                stretch_ratio_milli: Default::default(),
                source_bpm_milli: None,
                extra_fields: BTreeMap::new(),
            },
        );
        audio_clips.insert(
            ac2,
            AudioClip {
                id: ac2,
                asset_id,
                name: NonEmptyString::new("人声乙").expect("ac2 name"),
                start: Tick::new(BAR * 4),
                duration: TickDuration::new(BAR * 2).expect("dur"),
                source_offset_frames: 48_000 * 4,
                gain_db: GainDb::new(0.0).expect("gain"),
                fade_in_ticks: 0,
                fade_out_ticks: 0,
                fade_curve: AudioFadeCurve::EqualPower,
                muted: false,
                stretch_mode: Default::default(),
                stretch_ratio_milli: Default::default(),
                source_bpm_milli: None,
                extra_fields: BTreeMap::new(),
            },
        );

        project.tracks.insert(
            tid,
            Track {
                id: tid,
                name: NonEmptyString::new(format!("音轨 {}", idx + 1)).expect("tname"),
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).expect("g"),
                pan: Pan::new(0.0).expect("p"),
                color_index: idx as u8,
                output_target: Default::default(),
                sends: BTreeMap::new(),
                record_arm: Default::default(),
                patch: PatchGraph::new(output),
                clips,
                audio_clips,
                freeze_state: Default::default(),
                extra_fields: BTreeMap::new(),
            },
        );

        let lane_id = project
            .id_allocator
            .allocate_automation_lane()
            .expect("lane");
        let mut points = BTreeMap::new();
        for (p_idx, tick_val) in [0u64, BAR * 2, BAR * 6, BAR * 10].into_iter().enumerate() {
            let pid = project
                .id_allocator
                .allocate_automation_point()
                .expect("pt");
            points.insert(
                pid,
                AutomationPoint {
                    id: pid,
                    tick: Tick::new(tick_val),
                    value: FiniteF64::new(-6.0 + (p_idx as f64) * 2.0).expect("val"),
                    curve: AutomationCurve::Linear,
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        project.automation_lanes.insert(
            lane_id,
            AutomationLane {
                id: lane_id,
                target: AutomationTarget::TrackGainDb { track_id: tid },
                enabled: true,
                points,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    project.tempo_map = Some(TempoMap {
        tempo_points: vec![
            TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: BpmMilli::new(120_000).expect("bpm"),
                curve: TempoCurve::Step,
            },
            TempoPoint {
                tick: Tick::new(BAR * 4),
                bpm_milli: BpmMilli::new(128_000).expect("bpm"),
                curve: TempoCurve::Step,
            },
            TempoPoint {
                tick: Tick::new(BAR * 8),
                bpm_milli: BpmMilli::new(116_000).expect("bpm"),
                curve: TempoCurve::Linear,
            },
        ],
        time_signature_points: vec![
            TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
            },
            TimeSignaturePoint {
                tick: Tick::new(BAR * 8),
                time_signature: TimeSignature::new(3, BeatUnit::Quarter).expect("sig"),
            },
        ],
    });

    let mut doc = ArrangerTrackDocument::new();
    let specs = [
        ("前奏", ArrangerSectionKind::Intro, 0u64, 4u64),
        ("主歌甲", ArrangerSectionKind::Verse, 4, 4),
        ("副歌", ArrangerSectionKind::Chorus, 8, 4),
        ("尾奏", ArrangerSectionKind::Outro, 12, 4),
    ];
    for (name, kind, start_bar, dur_bars) in specs {
        let id = doc.allocate_section_id().expect("sec id");
        doc.sections.push(ArrangerSection {
            id,
            name: NonEmptyString::new(name).expect("sec name"),
            kind,
            start_tick: Tick::new(start_bar * BAR),
            duration_ticks: TickDuration::new(dur_bars * BAR).expect("sec dur"),
            color_index: kind.default_color_index(),
            extra_fields: BTreeMap::new(),
        });
    }
    store_arranger_track(&mut project, &doc).expect("store arranger");

    let _ = (
        AudioAssetId::new(1),
        AudioClipId::new(1),
        AutomationLaneId::new(1),
        AutomationPointId::new(1),
        ClipId::new(1),
        NoteId::new(1),
        PatchNodeId::new(1),
        TrackId::new(1),
    );
    project
}

#[test]
fn single_track_and_all_tracks_ripple_preserve_exact_spacing_and_byte_undo() {
    let mut project = build_test_project();
    let original_snap = snapshot_project(&project).expect("snap");
    let mut history = ArrangementHistory::new();
    let track_ids: Vec<TrackId> = project.tracks.keys().copied().collect();
    let t1 = track_ids[0];
    let t2 = track_ids[1];
    let t3 = track_ids[2];

    let single_cfg = RippleEditConfig {
        mode: RippleEditMode::SingleTrack,
        locked_tracks: BTreeSet::new(),
        sync_automation: true,
        sync_tempo_map: true,
        sync_arranger_sections: true,
    };

    let insert_op = RippleOperation::InsertGap {
        track_id: t1,
        at_tick: Tick::new(BAR * 4),
        duration_ticks: TickDuration::new(BAR * 2).expect("gap"),
    };
    let preview = apply_ripple_operation(&mut project, &single_cfg, &insert_op, Some(&mut history))
        .expect("single ripple insert");
    assert_eq!(preview.delta_ticks, (BAR * 2) as i64);
    assert_eq!(preview.affected_track_ids, vec![t1]);

    let t1_starts: Vec<u64> = {
        let mut s: Vec<u64> = project.tracks[&t1]
            .clips
            .values()
            .map(|c| c.start.get())
            .collect();
        s.sort_unstable();
        s
    };
    assert_eq!(t1_starts, vec![0, BAR * 6, BAR * 10, BAR * 14]);

    let t2_starts: Vec<u64> = {
        let mut s: Vec<u64> = project.tracks[&t2]
            .clips
            .values()
            .map(|c| c.start.get())
            .collect();
        s.sort_unstable();
        s
    };
    assert_eq!(t2_starts, vec![0, BAR * 4, BAR * 8, BAR * 12]);

    assert!(undo_arrangement(&mut project, &mut history).expect("undo"));
    let after_undo_snap = snapshot_project(&project).expect("after undo");
    assert_eq!(after_undo_snap.project_json, original_snap.project_json);
    assert_eq!(after_undo_snap.content_hash, original_snap.content_hash);

    let mut locked = BTreeSet::new();
    locked.insert(t3);
    let all_cfg = RippleEditConfig {
        mode: RippleEditMode::AllTracks,
        locked_tracks: locked,
        sync_automation: true,
        sync_tempo_map: true,
        sync_arranger_sections: true,
    };
    let del_op = RippleOperation::DeleteRange {
        track_id: t1,
        start_tick: Tick::new(BAR * 4),
        duration_ticks: TickDuration::new(BAR * 2).expect("del"),
    };
    let del_preview = apply_ripple_operation(&mut project, &all_cfg, &del_op, Some(&mut history))
        .expect("all ripple delete");
    assert_eq!(del_preview.skipped_locked_tracks, vec![t3]);
    assert!(del_preview.affected_tempo_points >= 1);
    assert!(del_preview.affected_arranger_sections >= 1);

    let t3_starts: Vec<u64> = {
        let mut s: Vec<u64> = project.tracks[&t3]
            .clips
            .values()
            .map(|c| c.start.get())
            .collect();
        s.sort_unstable();
        s
    };
    assert_eq!(t3_starts, vec![0, BAR * 4, BAR * 8, BAR * 12]);

    let t2_after_del: Vec<u64> = {
        let mut s: Vec<u64> = project.tracks[&t2]
            .clips
            .values()
            .map(|c| c.start.get())
            .collect();
        s.sort_unstable();
        s
    };
    assert_eq!(t2_after_del, vec![0, BAR * 6, BAR * 10]);

    let tempo_ticks: Vec<u64> = project
        .effective_tempo_map()
        .tempo_points
        .iter()
        .map(|p| p.tick.get())
        .collect();
    assert_eq!(tempo_ticks, vec![0, BAR * 6]);

    let doc = load_arranger_track(&project).expect("doc");
    assert_eq!(doc.sections.len(), 4);
    assert_eq!(doc.sections[1].start_tick.get(), BAR * 4);
    assert_eq!(doc.sections[1].duration_ticks.get(), BAR * 2);
    assert_eq!(doc.sections[2].start_tick.get(), BAR * 6);
    assert_eq!(doc.sections[3].start_tick.get(), BAR * 10);

    assert!(undo_arrangement(&mut project, &mut history).expect("undo all"));
    assert_eq!(
        snapshot_project(&project).expect("snap").project_json,
        original_snap.project_json
    );
    assert!(redo_arrangement(&mut project, &mut history).expect("redo all"));
    assert_eq!(
        load_arranger_track(&project).expect("doc").sections[2]
            .start_tick
            .get(),
        BAR * 6
    );
}

#[test]
fn ripple_rejects_negative_underflow_and_locked_target_atomically() {
    let mut project = build_test_project();
    let before = snapshot_project(&project).expect("snap");
    let t1 = *project.tracks.keys().next().expect("t1");
    let first_clip_id = *project.tracks[&t1].clips.keys().next().expect("c1");

    let cfg = RippleEditConfig::default();
    let bad_shift = RippleOperation::ShiftClip {
        track_id: t1,
        clip_id: first_clip_id,
        delta_ticks: -(BAR as i64),
    };
    let preview = preview_ripple_operation(&project, &cfg, &bad_shift).expect("preview");
    assert!(preview.would_underflow);
    let err = apply_ripple_operation(&mut project, &cfg, &bad_shift, None).unwrap_err();
    assert!(matches!(
        err,
        ArrangementErgonomicsError::NegativeTickUnderflow { .. }
    ));
    assert_eq!(
        snapshot_project(&project).expect("after").project_json,
        before.project_json
    );

    let mut locked_cfg = RippleEditConfig::default();
    locked_cfg.locked_tracks.insert(t1);
    let locked_err = apply_ripple_operation(
        &mut project,
        &locked_cfg,
        &RippleOperation::InsertGap {
            track_id: t1,
            at_tick: Tick::new(BAR),
            duration_ticks: TickDuration::new(BAR).expect("dur"),
        },
        None,
    )
    .unwrap_err();
    assert_eq!(locked_err, ArrangementErgonomicsError::TrackLocked(t1));
}

#[test]
fn auto_crossfade_detects_overlaps_verifies_click_free_and_clears_stale_zones() {
    let mut project = build_test_project();
    let t1 = *project.tracks.keys().next().expect("t1");
    let clip_ids: Vec<AudioClipId> = project.tracks[&t1].audio_clips.keys().copied().collect();
    let ac1 = clip_ids[0];
    let ac2 = clip_ids[1];

    project
        .tracks
        .get_mut(&t1)
        .expect("t1")
        .audio_clips
        .get_mut(&ac2)
        .expect("ac2")
        .start = Tick::new(BAR + PPQ * 2);

    let cfg = AutoCrossfadeConfig::default();
    let mut history = ArrangementHistory::new();
    let zones = apply_auto_crossfades_to_project(&mut project, &cfg, Some(&mut history))
        .expect("auto crossfade");
    assert_eq!(zones.len(), 1);
    let mut zone = zones[0].clone();
    assert_eq!(zone.outgoing_clip_id, ac1);
    assert_eq!(zone.incoming_clip_id, ac2);
    assert_eq!(zone.start_tick.get(), BAR + PPQ * 2);
    assert_eq!(zone.end_tick.get(), BAR * 2);

    for curve in [
        CrossfadeCurveKind::EqualPower,
        CrossfadeCurveKind::Linear,
        CrossfadeCurveKind::SCurve,
    ] {
        zone.curve = curve;
        let samples = sample_crossfade_curve(&zone, 65);
        assert_eq!(samples.len(), 65);
        if curve == CrossfadeCurveKind::EqualPower {
            for s in &samples {
                assert!((s.power_sum - 1.0).abs() < 1e-4);
            }
        }
        let report = verify_crossfade_click_free(&zone, 48_000, 120_000, 440.0);
        assert!(report.endpoint_continuity_ok);
        assert!(report.click_free);
    }

    let g_mid = evaluate_crossfade_gains(0.5, CrossfadeCurveKind::EqualPower, 0.0, 0.25);
    assert!((g_mid.power_sum - 1.0).abs() < 1e-6);

    let r_a = project.tracks[&t1].audio_clips[&ac1]
        .tick_range()
        .expect("ra");
    let r_b = project.tracks[&t1].audio_clips[&ac2]
        .tick_range()
        .expect("rb");
    adjust_crossfade_boundary(
        &mut zone,
        r_a,
        r_b,
        Tick::new(BAR + PPQ * 2 + 120),
        Tick::new(BAR * 2 - 120),
        -0.35,
    )
    .expect("adjust boundary");
    assert_eq!(zone.start_tick.get(), BAR + PPQ * 2 + 120);
    assert_eq!(zone.end_tick.get(), BAR * 2 - 120);
    assert!((zone.center_bias + 0.35).abs() < 1e-9);

    project
        .tracks
        .get_mut(&t1)
        .expect("t1")
        .audio_clips
        .get_mut(&ac2)
        .expect("ac2")
        .start = Tick::new(BAR * 5);
    let cleared = detect_track_crossfades(&project, t1, &cfg).expect("detect cleared");
    assert!(cleared.is_empty());

    project
        .tracks
        .get_mut(&t1)
        .expect("t1")
        .audio_clips
        .get_mut(&ac2)
        .expect("ac2")
        .start = Tick::new(BAR * 2);
    let micro_zones =
        apply_micro_crossfade_at_abutments(&mut project, t1, &cfg, Some(&mut history))
            .expect("micro fade");
    assert_eq!(micro_zones.len(), 1);
    assert!(micro_zones[0].is_micro_fade);
    assert!(project.tracks[&t1].audio_clips[&ac1].fade_out_ticks > 0);
    assert!(project.tracks[&t1].audio_clips[&ac2].fade_in_ticks > 0);
}

#[test]
fn arranger_chain_preview_and_flatten_conserves_clips_automation_and_tempo() {
    let mut project = build_test_project();
    let before = snapshot_project(&project).expect("before");
    let doc = load_arranger_track(&project).expect("doc");

    let intro = doc.sections[0].id;
    let verse = doc.sections[1].id;
    let chorus = doc.sections[2].id;
    let outro = doc.sections[3].id;

    let mut plan = ArrangerChainPlan::new();
    let e_intro = plan.append_section(intro, 1).expect("intro");
    let _e_verse1 = plan.append_section(verse, 1).expect("verse1");
    let e_chorus1 = plan.append_section(chorus, 1).expect("chorus1");
    let _e_verse2 = plan.append_section(verse, 1).expect("verse2");
    let e_chorus2 = plan.append_section(chorus, 2).expect("chorus2");
    let e_outro = plan.append_section(outro, 1).expect("outro");

    plan.move_entry(e_outro, 5).expect("move");
    assert_eq!(plan.entries[0].id, e_intro);
    assert_eq!(plan.entries[2].id, e_chorus1);
    assert_eq!(plan.entries[4].id, e_chorus2);

    let steps = plan.build_playback_sequence(&doc).expect("sequence");
    assert_eq!(steps.len(), 7);
    let resolved = resolve_playback_position(&steps, Tick::new(BAR * 16 + PPQ)).expect("resolve");
    assert_eq!(resolved.0, 4);
    assert_eq!(resolved.1.get(), BAR * 8 + PPQ);

    let mut history = ArrangementHistory::new();
    let report = flatten_arranger_chain(&mut project, &plan, Some(&mut history)).expect("flatten");
    assert_eq!(report.sections_written, 7);
    assert_eq!(report.total_ticks, BAR * 4 * 7);
    assert!(report.midi_clips_written >= 18);
    assert!(report.automation_points_written >= 12);
    assert!(report.tempo_points_written >= 4);

    let flattened_doc = load_arranger_track(&project).expect("flat doc");
    assert_eq!(flattened_doc.sections.len(), 7);
    assert_eq!(flattened_doc.sections[4].name.as_str(), "副歌 1");
    assert_eq!(flattened_doc.sections[5].name.as_str(), "副歌 2");
    assert_eq!(flattened_doc.sections[6].start_tick.get(), BAR * 24);

    let flattened_tempo = project.effective_tempo_map();
    assert_eq!(flattened_tempo.tempo_points[0].tick, Tick::ZERO);
    assert!(
        flattened_tempo
            .tempo_points
            .windows(2)
            .all(|w| w[0].tick < w[1].tick)
    );

    assert!(undo_arrangement(&mut project, &mut history).expect("undo flatten"));
    let restored = snapshot_project(&project).expect("restored");
    assert_eq!(restored.project_json, before.project_json);
    assert_eq!(restored.content_hash, before.content_hash);
}

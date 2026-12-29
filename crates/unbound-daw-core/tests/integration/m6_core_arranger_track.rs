use std::collections::BTreeMap;

use unbound_daw_core::arranger_track::{
    ARRANGER_TRACK_EXTENSION_KEY, ArrangerCommand, ArrangerHistory, ArrangerSection,
    ArrangerSectionId, ArrangerSectionKind, ArrangerTrackDocument, ArrangerTrackError,
    MAX_ARRANGER_COLOR_INDEX, apply_arranger_command, load_arranger_track, store_arranger_track,
    validate_arranger_document,
};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget,
};
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::PatchNodeId;
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, PortDirection,
    PortKind, PortName, PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TickRange, TimeSignature, Timebase,
};

const BAR_TICKS: u64 = PPQ * 4;

fn test_timebase() -> Timebase {
    Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    )
}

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

fn pass_patch(node_id: u64) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: PatchNodeId::new(node_id),
        kind: NodeKindId::new("audio.pass").expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn non_empty(text: &str) -> NonEmptyString {
    NonEmptyString::new(text).expect("valid non-empty string")
}

fn dur(ticks: u64) -> TickDuration {
    TickDuration::new(ticks).expect("positive tick duration")
}

fn build_multi_track_project() -> Project {
    let mut project = Project::new(non_empty("M6 曲式编排测试工程"), test_timebase());

    let asset_id = project
        .id_allocator
        .allocate_audio_asset()
        .expect("asset id");
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: non_empty("主唱干声"),
            relative_path: "audio/vocal.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 48_000 * 60,
            content_fnv1a_64: 0xABCD_1234,
            extra_fields: BTreeMap::new(),
        },
    );

    let track_midi_id = project.id_allocator.allocate_track().expect("track 1");
    let midi_clip_cross_id = project.id_allocator.allocate_clip().expect("clip 1");
    let note_left_id = project.id_allocator.allocate_note().expect("note 1");
    let note_straddle_id = project.id_allocator.allocate_note().expect("note 2");
    let note_right_id = project.id_allocator.allocate_note().expect("note 3");

    let mut cross_notes = BTreeMap::new();
    cross_notes.insert(
        note_left_id,
        MidiNote {
            id: note_left_id,
            start_offset: Tick::new(PPQ),
            duration: dur(PPQ),
            pitch: MidiPitch::new(60).expect("pitch"),
            velocity: MidiVelocity::new(100).expect("vel"),
            extra_fields: BTreeMap::new(),
        },
    );
    cross_notes.insert(
        note_straddle_id,
        MidiNote {
            id: note_straddle_id,
            start_offset: Tick::new(BAR_TICKS * 3),
            duration: dur(BAR_TICKS * 2),
            pitch: MidiPitch::new(64).expect("pitch"),
            velocity: MidiVelocity::new(110).expect("vel"),
            extra_fields: BTreeMap::new(),
        },
    );
    cross_notes.insert(
        note_right_id,
        MidiNote {
            id: note_right_id,
            start_offset: Tick::new(BAR_TICKS * 5),
            duration: dur(PPQ * 2),
            pitch: MidiPitch::new(67).expect("pitch"),
            velocity: MidiVelocity::new(96).expect("vel"),
            extra_fields: BTreeMap::new(),
        },
    );

    let mut track_midi_clips = BTreeMap::new();
    track_midi_clips.insert(
        midi_clip_cross_id,
        MidiClip {
            id: midi_clip_cross_id,
            name: non_empty("跨段落主旋律"),
            start: Tick::ZERO,
            duration: dur(BAR_TICKS * 6),
            notes: cross_notes,
            extra_fields: BTreeMap::new(),
        },
    );

    let chorus_clip_id = project.id_allocator.allocate_clip().expect("clip 2");
    let chorus_note_id = project.id_allocator.allocate_note().expect("note 4");
    let mut chorus_notes = BTreeMap::new();
    chorus_notes.insert(
        chorus_note_id,
        MidiNote {
            id: chorus_note_id,
            start_offset: Tick::ZERO,
            duration: dur(BAR_TICKS * 2),
            pitch: MidiPitch::new(72).expect("pitch"),
            velocity: MidiVelocity::new(120).expect("vel"),
            extra_fields: BTreeMap::new(),
        },
    );
    track_midi_clips.insert(
        chorus_clip_id,
        MidiClip {
            id: chorus_clip_id,
            name: non_empty("副歌高潮和弦"),
            start: Tick::new(BAR_TICKS * 8),
            duration: dur(BAR_TICKS * 4),
            notes: chorus_notes,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_midi_id,
        Track {
            id: track_midi_id,
            name: non_empty("主合成器"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 1,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: pass_patch(1001),
            clips: track_midi_clips,
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let track_audio_id = project.id_allocator.allocate_track().expect("track 2");
    let audio_clip_id = project
        .id_allocator
        .allocate_audio_clip()
        .expect("audio clip");
    let mut audio_clips = BTreeMap::new();
    audio_clips.insert(
        audio_clip_id,
        AudioClip {
            id: audio_clip_id,
            asset_id,
            name: non_empty("跨边界人声长句"),
            start: Tick::new(BAR_TICKS * 2),
            duration: dur(BAR_TICKS * 8),
            source_offset_frames: 0,
            gain_db: GainDb::new(-1.5).expect("gain"),
            fade_in_ticks: PPQ,
            fade_out_ticks: PPQ,
            fade_curve: AudioFadeCurve::EqualPower,
            muted: false,
            stretch_mode: AudioStretchMode::Off,
            stretch_ratio_milli: StretchRatioMilli::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_audio_id,
        Track {
            id: track_audio_id,
            name: non_empty("主唱音频轨"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 3,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: pass_patch(1001),
            clips: BTreeMap::new(),
            audio_clips,
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let lane_id = project
        .id_allocator
        .allocate_automation_lane()
        .expect("lane id");
    let pt_intro = project
        .id_allocator
        .allocate_automation_point()
        .expect("pt 1");
    let pt_verse = project
        .id_allocator
        .allocate_automation_point()
        .expect("pt 2");
    let pt_chorus = project
        .id_allocator
        .allocate_automation_point()
        .expect("pt 3");

    let mut points = BTreeMap::new();
    points.insert(
        pt_intro,
        AutomationPoint {
            id: pt_intro,
            tick: Tick::new(BAR_TICKS),
            value: FiniteF64::new(-6.0).expect("finite"),
            curve: AutomationCurve::Linear,
            extra_fields: BTreeMap::new(),
        },
    );
    points.insert(
        pt_verse,
        AutomationPoint {
            id: pt_verse,
            tick: Tick::new(BAR_TICKS * 5),
            value: FiniteF64::new(-3.0).expect("finite"),
            curve: AutomationCurve::Linear,
            extra_fields: BTreeMap::new(),
        },
    );
    points.insert(
        pt_chorus,
        AutomationPoint {
            id: pt_chorus,
            tick: Tick::new(BAR_TICKS * 9),
            value: FiniteF64::new(0.0).expect("finite"),
            curve: AutomationCurve::Step,
            extra_fields: BTreeMap::new(),
        },
    );

    project.automation_lanes.insert(
        lane_id,
        AutomationLane {
            id: lane_id,
            target: AutomationTarget::TrackGainDb {
                track_id: track_midi_id,
            },
            enabled: true,
            points,
            extra_fields: BTreeMap::new(),
        },
    );

    project
}

fn seed_three_sections(
    project: &mut Project,
    history: &mut ArrangerHistory,
) -> (ArrangerSectionId, ArrangerSectionId, ArrangerSectionId) {
    let intro = history
        .apply(
            project,
            ArrangerCommand::AddSection {
                name: non_empty("前奏"),
                kind: ArrangerSectionKind::Intro,
                start_tick: Tick::ZERO,
                duration_ticks: dur(BAR_TICKS * 4),
                color_index: None,
            },
        )
        .expect("add intro")
        .affected_section_id
        .expect("intro id");

    let verse = history
        .apply(
            project,
            ArrangerCommand::AddSection {
                name: non_empty("主歌 A"),
                kind: ArrangerSectionKind::Verse,
                start_tick: Tick::new(BAR_TICKS * 4),
                duration_ticks: dur(BAR_TICKS * 4),
                color_index: None,
            },
        )
        .expect("add verse")
        .affected_section_id
        .expect("verse id");

    let chorus = history
        .apply(
            project,
            ArrangerCommand::AddSection {
                name: non_empty("副歌"),
                kind: ArrangerSectionKind::Chorus,
                start_tick: Tick::new(BAR_TICKS * 8),
                duration_ticks: dur(BAR_TICKS * 4),
                color_index: None,
            },
        )
        .expect("add chorus")
        .affected_section_id
        .expect("chorus id");

    (intro, verse, chorus)
}

#[test]
fn schema_v1_backward_and_roundtrip_compatibility() {
    let mut legacy_project = Project::new(non_empty("旧版工程"), test_timebase());
    legacy_project.extra_fields.insert(
        "future_custom_plugin_v2".to_string(),
        serde_json::json!({ "enabled": true, "preset": "warm" }),
    );
    let legacy_json = encode_json(&legacy_project).expect("encode legacy");
    assert!(!legacy_json.contains(ARRANGER_TRACK_EXTENSION_KEY));

    let reg = test_registry();
    let decoded = decode_json(&legacy_json, &reg).expect("decode legacy");
    let loaded_doc = load_arranger_track(&decoded.project).expect("load empty arranger");
    assert!(loaded_doc.is_empty());

    let mut enriched = decoded.project;
    let mut history = ArrangerHistory::new();
    let _ = seed_three_sections(&mut enriched, &mut history);

    let roundtrip_json = encode_json(&enriched).expect("encode with arranger");
    assert!(roundtrip_json.contains(ARRANGER_TRACK_EXTENSION_KEY));
    let roundtrip = decode_json(&roundtrip_json, &reg).expect("decode with arranger");
    assert_eq!(
        roundtrip
            .project
            .extra_fields
            .get("future_custom_plugin_v2"),
        Some(&serde_json::json!({ "enabled": true, "preset": "warm" }))
    );

    let doc_after = load_arranger_track(&roundtrip.project).expect("reload arranger");
    assert_eq!(doc_after.len(), 3);
    assert_eq!(doc_after.sections[0].kind, ArrangerSectionKind::Intro);
    assert_eq!(doc_after.sections[1].kind, ArrangerSectionKind::Verse);
    assert_eq!(doc_after.sections[2].kind, ArrangerSectionKind::Chorus);
}

#[test]
fn non_overlapping_and_color_validation_enforced() {
    let mut project = Project::new(non_empty("校验测试"), test_timebase());
    let mut history = ArrangerHistory::new();

    history
        .apply(
            &mut project,
            ArrangerCommand::AddSection {
                name: non_empty("主歌"),
                kind: ArrangerSectionKind::Verse,
                start_tick: Tick::ZERO,
                duration_ticks: dur(BAR_TICKS * 4),
                color_index: None,
            },
        )
        .expect("first section");

    let overlap_err = history
        .apply(
            &mut project,
            ArrangerCommand::AddSection {
                name: non_empty("重叠副歌"),
                kind: ArrangerSectionKind::Chorus,
                start_tick: Tick::new(BAR_TICKS * 2),
                duration_ticks: dur(BAR_TICKS * 4),
                color_index: None,
            },
        )
        .expect_err("must reject overlap");
    assert!(matches!(
        overlap_err,
        ArrangerTrackError::OverlappingSections { .. }
    ));

    let color_err = history
        .apply(
            &mut project,
            ArrangerCommand::AddSection {
                name: non_empty("越界色卡"),
                kind: ArrangerSectionKind::Outro,
                start_tick: Tick::new(BAR_TICKS * 4),
                duration_ticks: dur(BAR_TICKS * 2),
                color_index: Some(MAX_ARRANGER_COLOR_INDEX + 1),
            },
        )
        .expect_err("must reject out-of-range color");
    assert!(matches!(
        color_err,
        ArrangerTrackError::InvalidColorIndex(_)
    ));

    let mut out_of_order = ArrangerTrackDocument::new();
    out_of_order.sections.push(ArrangerSection {
        id: ArrangerSectionId::new(1),
        name: non_empty("后段"),
        kind: ArrangerSectionKind::Chorus,
        start_tick: Tick::new(BAR_TICKS * 4),
        duration_ticks: dur(BAR_TICKS * 4),
        color_index: 3,
        extra_fields: BTreeMap::new(),
    });
    out_of_order.sections.push(ArrangerSection {
        id: ArrangerSectionId::new(2),
        name: non_empty("前段"),
        kind: ArrangerSectionKind::Intro,
        start_tick: Tick::ZERO,
        duration_ticks: dur(BAR_TICKS * 4),
        color_index: 0,
        extra_fields: BTreeMap::new(),
    });
    assert!(matches!(
        validate_arranger_document(&out_of_order),
        Err(ArrangerTrackError::SectionsOutOfOrder { .. })
    ));
    assert!(store_arranger_track(&mut project, &out_of_order).is_err());
}

#[test]
fn reorder_section_splits_cross_boundary_clips_and_undo_redo_is_byte_exact() {
    let mut project = build_multi_track_project();
    let mut history = ArrangerHistory::new();
    let (intro, verse, chorus) = seed_three_sections(&mut project, &mut history);

    let json_before_reorder = encode_json(&project).expect("json before reorder");

    history
        .apply(
            &mut project,
            ArrangerCommand::ReorderSection {
                section_id: chorus,
                target_index: 0,
            },
        )
        .expect("reorder chorus to index 0");

    let doc = load_arranger_track(&project).expect("doc after reorder");
    assert_eq!(doc.sections[0].id, chorus);
    assert_eq!(doc.sections[0].start_tick, Tick::ZERO);
    assert_eq!(doc.sections[1].id, intro);
    assert_eq!(doc.sections[1].start_tick, Tick::new(BAR_TICKS * 4));
    assert_eq!(doc.sections[2].id, verse);
    assert_eq!(doc.sections[2].start_tick, Tick::new(BAR_TICKS * 8));

    let midi_track = project.tracks.values().next().expect("midi track");
    assert_eq!(midi_track.clips.len(), 3);
    let chorus_clip = midi_track
        .clips
        .values()
        .find(|clip| clip.name.as_str() == "副歌高潮和弦")
        .expect("chorus clip");
    assert_eq!(chorus_clip.start, Tick::ZERO);

    let split_parts: Vec<&MidiClip> = midi_track
        .clips
        .values()
        .filter(|clip| clip.name.as_str() == "跨段落主旋律")
        .collect();
    assert_eq!(split_parts.len(), 2);
    let left_part = split_parts
        .iter()
        .find(|c| c.start == Tick::new(BAR_TICKS * 4))
        .expect("left split part in moved intro");
    assert_eq!(left_part.duration.get(), BAR_TICKS * 4);
    assert_eq!(left_part.notes.len(), 2);

    let right_part = split_parts
        .iter()
        .find(|c| c.start == Tick::new(BAR_TICKS * 8))
        .expect("right split part in moved verse");
    assert_eq!(right_part.duration.get(), BAR_TICKS * 2);
    assert_eq!(right_part.notes.len(), 2);

    let audio_track = project.tracks.values().nth(1).expect("audio track");
    assert_eq!(audio_track.audio_clips.len(), 3);
    let audio_in_chorus = audio_track
        .audio_clips
        .values()
        .find(|clip| clip.start == Tick::ZERO)
        .expect("audio slice moved to chorus start");
    assert_eq!(audio_in_chorus.duration.get(), BAR_TICKS * 2);
    assert!(audio_in_chorus.source_offset_frames > 0);
    for clip in audio_track.audio_clips.values() {
        let asset = project
            .audio_assets
            .get(&clip.asset_id)
            .expect("audio asset");
        clip.validate(asset).expect("valid split audio clip");
    }

    let lane = project.automation_lanes.values().next().expect("lane");
    let mut ticks: Vec<u64> = lane.points.values().map(|pt| pt.tick.get()).collect();
    ticks.sort_unstable();
    assert_eq!(ticks, vec![BAR_TICKS, BAR_TICKS * 5, BAR_TICKS * 9]);
    let pt_at_bar1 = lane
        .points
        .values()
        .find(|pt| pt.tick.get() == BAR_TICKS)
        .expect("chorus automation moved to bar 1");
    assert_eq!(pt_at_bar1.value.get(), 0.0);

    let json_after_reorder = encode_json(&project).expect("json after reorder");

    assert!(history.undo(&mut project).expect("undo reorder"));
    let json_after_undo = encode_json(&project).expect("json after undo");
    assert_eq!(json_after_undo, json_before_reorder);

    assert!(history.redo(&mut project).expect("redo reorder"));
    let json_after_redo = encode_json(&project).expect("json after redo");
    assert_eq!(json_after_redo, json_after_reorder);
}

#[test]
fn duplicate_section_ripples_clips_automation_and_sections_reversibly() {
    let mut project = build_multi_track_project();
    let mut history = ArrangerHistory::new();
    let (_intro, verse, chorus) = seed_three_sections(&mut project, &mut history);

    let json_before = encode_json(&project).expect("before duplicate");

    let record = history
        .apply(
            &mut project,
            ArrangerCommand::DuplicateSection {
                section_id: verse,
                target_index: None,
            },
        )
        .expect("duplicate verse");
    let duplicated_id = record.affected_section_id.expect("duplicated section id");

    let doc = load_arranger_track(&project).expect("doc after duplicate");
    assert_eq!(doc.len(), 4);
    assert_eq!(doc.sections[1].id, verse);
    assert_eq!(doc.sections[2].id, duplicated_id);
    assert_eq!(doc.sections[2].name.as_str(), "主歌 A (副本)");
    assert_eq!(doc.sections[2].start_tick, Tick::new(BAR_TICKS * 8));
    assert_eq!(doc.sections[3].id, chorus);
    assert_eq!(doc.sections[3].start_tick, Tick::new(BAR_TICKS * 12));

    let midi_track = project.tracks.values().next().expect("midi track");
    let shifted_chorus = midi_track
        .clips
        .values()
        .find(|clip| clip.name.as_str() == "副歌高潮和弦")
        .expect("chorus clip");
    assert_eq!(shifted_chorus.start, Tick::new(BAR_TICKS * 12));

    let duplicated_verse_clip = midi_track
        .clips
        .values()
        .find(|clip| clip.start == Tick::new(BAR_TICKS * 8))
        .expect("duplicated verse midi slice");
    assert_eq!(duplicated_verse_clip.duration.get(), BAR_TICKS * 2);

    let lane = project.automation_lanes.values().next().expect("lane");
    let mut ticks: Vec<u64> = lane.points.values().map(|pt| pt.tick.get()).collect();
    ticks.sort_unstable();
    assert_eq!(
        ticks,
        vec![BAR_TICKS, BAR_TICKS * 5, BAR_TICKS * 9, BAR_TICKS * 13]
    );

    assert!(history.undo(&mut project).expect("undo duplicate"));
    assert_eq!(encode_json(&project).expect("after undo"), json_before);
}

#[test]
fn loop_section_aligns_transport_loop_region_and_is_undoable() {
    let mut project = build_multi_track_project();
    let mut history = ArrangerHistory::new();
    let (_intro, _verse, chorus) = seed_three_sections(&mut project, &mut history);

    assert!(!project.loop_enabled);
    assert!(project.loop_region.is_none());

    history
        .apply(
            &mut project,
            ArrangerCommand::LoopSection { section_id: chorus },
        )
        .expect("loop chorus");

    assert!(project.loop_enabled);
    let expected = TickRange::from_start_and_duration(Tick::new(BAR_TICKS * 8), dur(BAR_TICKS * 4))
        .expect("expected range");
    assert_eq!(project.loop_region, Some(expected));

    assert!(history.undo(&mut project).expect("undo loop"));
    assert!(!project.loop_enabled);
    assert!(project.loop_region.is_none());

    assert!(history.redo(&mut project).expect("redo loop"));
    assert!(project.loop_enabled);
    assert_eq!(project.loop_region, Some(expected));
}

#[test]
fn rename_recolor_resize_and_remove_section_commands() {
    let mut project = Project::new(non_empty("编辑测试"), test_timebase());
    let rec = apply_arranger_command(
        &mut project,
        &ArrangerCommand::AddSection {
            name: non_empty("段落一"),
            kind: ArrangerSectionKind::Bridge,
            start_tick: Tick::ZERO,
            duration_ticks: dur(BAR_TICKS * 4),
            color_index: None,
        },
    )
    .expect("add");
    let id = rec.affected_section_id.expect("id");

    let _ = apply_arranger_command(
        &mut project,
        &ArrangerCommand::RenameSection {
            section_id: id,
            name: non_empty("高潮桥段"),
        },
    )
    .expect("rename");
    let _ = apply_arranger_command(
        &mut project,
        &ArrangerCommand::SetSectionKind {
            section_id: id,
            kind: ArrangerSectionKind::Outro,
            sync_color: true,
        },
    )
    .expect("set kind");
    let _ = apply_arranger_command(
        &mut project,
        &ArrangerCommand::ResizeSection {
            section_id: id,
            start_tick: Tick::new(BAR_TICKS),
            duration_ticks: dur(BAR_TICKS * 6),
        },
    )
    .expect("resize");

    let doc = load_arranger_track(&project).expect("load");
    assert_eq!(doc.sections[0].name.as_str(), "高潮桥段");
    assert_eq!(doc.sections[0].kind, ArrangerSectionKind::Outro);
    assert_eq!(
        doc.sections[0].color_index,
        ArrangerSectionKind::Outro.default_color_index()
    );
    assert_eq!(doc.sections[0].start_tick, Tick::new(BAR_TICKS));
    assert_eq!(doc.sections[0].duration_ticks.get(), BAR_TICKS * 6);

    let _ = apply_arranger_command(
        &mut project,
        &ArrangerCommand::RemoveSection { section_id: id },
    )
    .expect("remove");
    assert!(load_arranger_track(&project).expect("load").is_empty());
    assert!(
        !project
            .extra_fields
            .contains_key(ARRANGER_TRACK_EXTENSION_KEY)
    );
}

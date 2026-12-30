use std::collections::BTreeMap;

use unbound_daw_core::arranger_track::{
    ArrangerCommand, ArrangerSectionKind, apply_arranger_command, load_arranger_track,
};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::audio_slicing::{
    AudioSlicePlan, AudioSlicingCommand, AutoCrossfadeConfig, SliceMarker, SliceMarkerId,
    SliceMode, apply_audio_slicing_command, load_project_audio_slicing,
};
use unbound_daw_core::bus::Command;
use unbound_daw_core::folder_vca::{
    FolderVcaCommand, apply_folder_vca_command, load_project_folder_vca,
};
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::groove_pool::{
    GroovePoolCommand, apply_groove_pool_command, load_project_groove_pool,
};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, PatchNodeId, TrackId};
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::session_launcher::{SceneId, SessionCommand, load_session_document};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

fn build_empty_project() -> Project {
    let mut project = Project::new(
        NonEmptyString::new("M6 总装测试工程").expect("project name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
        ),
    );
    project.id_allocator.ensure_above(500).expect("alloc");
    let asset_id = AudioAssetId::new(40);
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("loop.wav").expect("asset"),
            relative_path: "assets/loop.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 96_000,
            content_fnv1a_64: 0x1122_3344_5566_7788,
            extra_fields: BTreeMap::new(),
        },
    );
    let track_id = TrackId::new(1);
    let clip_id = AudioClipId::new(50);
    let mut audio_clips = BTreeMap::new();
    audio_clips.insert(
        clip_id,
        AudioClip {
            id: clip_id,
            asset_id,
            name: NonEmptyString::new("鼓组循环").expect("clip"),
            start: Tick::new(0),
            duration: TickDuration::new(3_840).expect("dur"),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).expect("gain"),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::EqualPower,
            muted: false,
            stretch_mode: AudioStretchMode::Wsola,
            stretch_ratio_milli: StretchRatioMilli::UNITY,
            source_bpm_milli: Some(BpmMilli::new(120_000).expect("bpm")),
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new("鼓组轨").expect("track"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 0,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: PatchGraph::new(PatchNode {
                id: PatchNodeId::new(2),
                kind: NodeKindId::new("audio.pass").expect("kind"),
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            }),
            clips: BTreeMap::new(),
            audio_clips,
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        },
    );
    project
}

#[test]
fn m6_wave3_core_commands_and_schema_v1_roundtrip() {
    let mut project = build_empty_project();

    let scene_cmd = SessionCommand::AddScene {
        scene_id: Some(SceneId::new(100)),
        name: NonEmptyString::new("主歌场景").expect("scene"),
        color_index: 1,
        bpm_override: Some(124.0),
        time_signature_override: None,
    };
    assert!(
        load_session_document(&project)
            .expect("doc")
            .scenes
            .is_empty()
    );

    let arr_cmd = ArrangerCommand::AddSection {
        name: NonEmptyString::new("前奏").expect("sec"),
        kind: ArrangerSectionKind::Intro,
        start_tick: Tick::new(0),
        duration_ticks: TickDuration::new(1920).expect("dur"),
        color_index: Some(2),
    };
    let _ = apply_arranger_command(&mut project, &arr_cmd).expect("arranger");
    assert_eq!(
        load_arranger_track(&project).expect("arr").sections.len(),
        1
    );

    let folder_cmd = FolderVcaCommand::CreateFolder {
        name: NonEmptyString::new("鼓组文件夹").expect("folder"),
        color_index: 3,
        parent_folder_id: None,
        members: Vec::new(),
    };
    let _ = apply_folder_vca_command(&mut project, &folder_cmd).expect("folder");
    assert_eq!(
        load_project_folder_vca(&project)
            .expect("vca")
            .folders
            .len(),
        1
    );

    let _ = apply_groove_pool_command(&mut project, &GroovePoolCommand::LoadFactoryPresets)
        .expect("groove");
    assert!(
        !load_project_groove_pool(&project)
            .expect("pool")
            .templates
            .is_empty()
    );

    let slice_plan = AudioSlicePlan {
        clip_id: AudioClipId::new(50),
        asset_id: AudioAssetId::new(40),
        mode: SliceMode::EqualDivisions { divisions: 4 },
        crossfade: AutoCrossfadeConfig::default(),
        markers: vec![SliceMarker {
            id: SliceMarkerId::new(1).expect("id"),
            start_frame: 0,
            end_frame: 12_000,
            strength: 1.0,
            snapped_zero_crossing: false,
        }],
    };
    let slice_cmd = AudioSlicingCommand::UpsertSlicePlan {
        track_id: TrackId::new(1),
        plan: slice_plan,
    };
    let _ = apply_audio_slicing_command(&mut project, &slice_cmd).expect("slicing");
    assert_eq!(
        load_project_audio_slicing(&project)
            .expect("slice")
            .plans
            .len(),
        1
    );

    let wrapped = Command::ApplySessionCommand { command: scene_cmd };
    let cmd_json = serde_json::to_string(&wrapped).expect("serialize cmd");
    let cmd_back: Command = serde_json::from_str(&cmd_json).expect("deserialize cmd");
    assert_eq!(wrapped, cmd_back);

    let json = serde_json::to_string(&project).expect("serialize project");
    let decoded: Project = serde_json::from_str(&json).expect("deserialize project");
    assert_eq!(decoded, project);
}

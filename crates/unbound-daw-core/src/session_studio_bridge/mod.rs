use std::collections::BTreeMap;

use crate::audio_clip::AudioFadeCurve;
use crate::id::{AudioAssetId, AudioClipId, ClipId, TrackId};
use crate::model::{GainDb, Project};
use crate::session_arrangement_bridge::{
    LaunchQuantizeDto, LiveSetlist, MatrixCaptureInput, MidiNoteTemplate, PerformanceSnapshot,
    SessionBridgeError, SetlistEntry, SetlistTransitionPolicy, SlotCatalog, SlotCoordinate,
    SlotMediaSource, SlotPlaybackState as BridgeSlotPlaybackState,
};
use crate::session_launcher::{
    FollowAction as LegacyFollowAction, LaunchQuantize as LegacyLaunchQuantize,
    SESSION_LAUNCHER_EXTENSION_KEY, SessionDocument, SlotClipSource as LegacySlotClipSource,
    load_session_document,
};
use crate::session_launcher_model::{
    ClipLaunchMode, FollowActionSpec, FollowActionTarget, LIVE_SESSION_EXTENSION_KEY,
    LaunchQuantizeGrid, LegatoPolicy, MAX_SESSION_SCENES, MAX_SESSION_TRACKS, SessionClipRef,
    SessionClipSlot, SessionLauncherModelError, SessionMatrixModel, SessionSceneSpec,
    SlotPlaybackState, load_session_matrix_from_project, save_session_matrix_to_project,
};
use crate::tempo_map::{AudioStretchMode, StretchRatioMilli};
use crate::timebase::{BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature};

pub const LIVE_SESSION_BRIDGE_EXTENSION_KEY: &str = LIVE_SESSION_EXTENSION_KEY;
pub const DEFAULT_SESSION_PROJECT_SEED: u64 = 0x5E55_1041_C0DE_0633;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionStudioPersistenceHealth {
    PresentValid,
    Missing,
    MigratedFromLegacy,
    TamperedOrCorrupted { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionStudioLoadOutcome {
    pub model: SessionMatrixModel,
    pub health: SessionStudioPersistenceHealth,
}

fn common_time_signature() -> TimeSignature {
    match TimeSignature::new(4, BeatUnit::Quarter) {
        Ok(ts) => ts,
        Err(_) => unreachable!(),
    }
}

#[must_use]
pub fn default_live_session_matrix_model() -> SessionMatrixModel {
    match SessionMatrixModel::new(DEFAULT_SESSION_PROJECT_SEED, LaunchQuantizeGrid::Bar1) {
        Ok(mut model) => {
            let _ = model.refresh_checksum();
            model
        }
        Err(_) => SessionMatrixModel {
            schema_version: 1,
            project_seed: DEFAULT_SESSION_PROJECT_SEED,
            global_quantize: LaunchQuantizeGrid::Bar1,
            default_time_signature: common_time_signature(),
            tracks: std::collections::BTreeSet::new(),
            scenes: BTreeMap::new(),
            slots: BTreeMap::new(),
            checksum_fnv1a: 0,
        },
    }
}

#[must_use]
pub fn showcase_live_session_matrix_model() -> SessionMatrixModel {
    let mut model = default_live_session_matrix_model();
    let track_ids: [TrackId; 8] = [
        TrackId::new(1),
        TrackId::new(2),
        TrackId::new(3),
        TrackId::new(4),
        TrackId::new(5),
        TrackId::new(6),
        TrackId::new(7),
        TrackId::new(8),
    ];
    for track_id in track_ids {
        let _ = model.add_track(track_id);
    }

    type SceneSeed = (&'static str, Option<u32>, Option<(u8, BeatUnit)>, u8);
    let scene_specs: [SceneSeed; 8] = [
        ("前奏铺垫", Some(122_000), Some((4, BeatUnit::Quarter)), 0),
        ("主歌律动", Some(124_000), None, 1),
        ("预副歌推升", Some(124_000), None, 2),
        ("高潮副歌", Some(126_000), Some((4, BeatUnit::Quarter)), 3),
        ("间奏器乐", Some(126_000), Some((7, BeatUnit::Eighth)), 4),
        ("桥段呼吸", Some(118_000), Some((4, BeatUnit::Quarter)), 5),
        ("终章爆发", Some(128_000), None, 6),
        ("尾声淡出", Some(116_000), None, 7),
    ];

    for (idx, (name, bpm_opt, ts_opt, color)) in scene_specs.into_iter().enumerate() {
        let mut scene = SessionSceneSpec::new(idx as u16, name);
        scene.bpm_override = bpm_opt.and_then(|v| BpmMilli::new(v).ok());
        scene.time_signature_override =
            ts_opt.and_then(|(num, den)| TimeSignature::new(num, den).ok());
        scene.color_index = Some(color);
        let _ = model.upsert_scene(scene);
    }

    let bar_ticks = PPQ * 4;
    for (t_idx, &track_id) in track_ids.iter().enumerate() {
        for s_idx in 0..8_u16 {
            let clip_id_raw = ((t_idx as u64) + 1) * 100 + u64::from(s_idx) + 1;
            let clip_ref = if t_idx % 2 == 0 {
                SessionClipRef::Midi(ClipId::new(clip_id_raw))
            } else {
                SessionClipRef::Audio(AudioClipId::new(clip_id_raw))
            };
            let loop_bars = match (t_idx + usize::from(s_idx)) % 3 {
                0 => 2,
                1 => 4,
                _ => 1,
            };
            let mut slot =
                SessionClipSlot::new_clip(track_id, s_idx, clip_ref, 0, bar_ticks * loop_bars);
            slot.launch_mode = match (t_idx + usize::from(s_idx)) % 4 {
                0 => ClipLaunchMode::Trigger,
                1 => ClipLaunchMode::Gate,
                2 => ClipLaunchMode::Toggle,
                _ => ClipLaunchMode::Repeat,
            };
            slot.quantize_override = if s_idx == 0 {
                LaunchQuantizeGrid::Global
            } else if t_idx == 0 {
                LaunchQuantizeGrid::Bar1
            } else {
                LaunchQuantizeGrid::Quarter
            };
            slot.legato = LegatoPolicy {
                enabled: (t_idx + usize::from(s_idx)) % 2 == 1,
                crossfade_samples: 240,
            };
            slot.follow_action = FollowActionSpec {
                enabled: s_idx < 6,
                after_bars: 2,
                after_beats: 0,
                action_a: if s_idx < 7 {
                    FollowActionTarget::Next
                } else {
                    FollowActionTarget::First
                },
                action_b: FollowActionTarget::PlayAgain,
                chance_a_pct: 75,
                chance_b_pct: 25,
            };
            slot.playback_state = if s_idx == 1 && t_idx < 4 {
                SlotPlaybackState::Playing
            } else if s_idx == 2 && t_idx == 1 {
                SlotPlaybackState::QueuedToPlay
            } else {
                SlotPlaybackState::Stopped
            };
            let _ = model.upsert_slot(slot);
        }
    }

    let _ = model.refresh_checksum();
    model
}

pub fn store_project_live_session_optional(
    project: &mut Project,
    model: Option<&SessionMatrixModel>,
) -> Result<(), SessionLauncherModelError> {
    match model {
        Some(value) => save_session_matrix_to_project(project, value),
        None => {
            project.extra_fields.remove(LIVE_SESSION_EXTENSION_KEY);
            Ok(())
        }
    }
}

pub fn save_project_live_session_model(
    project: &mut Project,
    model: &SessionMatrixModel,
) -> Result<(), SessionLauncherModelError> {
    save_session_matrix_to_project(project, model)
}

#[must_use]
pub const fn map_legacy_quantize(legacy: LegacyLaunchQuantize) -> LaunchQuantizeGrid {
    match legacy {
        LegacyLaunchQuantize::None => LaunchQuantizeGrid::None,
        LegacyLaunchQuantize::Beat1 => LaunchQuantizeGrid::Quarter,
        LegacyLaunchQuantize::Bar1 => LaunchQuantizeGrid::Bar1,
        LegacyLaunchQuantize::Bar2 => LaunchQuantizeGrid::Bar2,
        LegacyLaunchQuantize::Bar4 => LaunchQuantizeGrid::Bar4,
        LegacyLaunchQuantize::Global => LaunchQuantizeGrid::Global,
    }
}

#[must_use]
pub const fn map_legacy_follow_action(legacy: LegacyFollowAction) -> FollowActionTarget {
    match legacy {
        LegacyFollowAction::None => FollowActionTarget::None,
        LegacyFollowAction::Stop => FollowActionTarget::Stop,
        LegacyFollowAction::PlayAgain => FollowActionTarget::PlayAgain,
        LegacyFollowAction::Previous => FollowActionTarget::Prev,
        LegacyFollowAction::Next => FollowActionTarget::Next,
        LegacyFollowAction::First => FollowActionTarget::First,
        LegacyFollowAction::Last => FollowActionTarget::Last,
        LegacyFollowAction::Any => FollowActionTarget::Any,
        LegacyFollowAction::Other => FollowActionTarget::Other,
    }
}

pub fn migrate_legacy_session_document_to_matrix(
    legacy: &SessionDocument,
) -> Result<SessionMatrixModel, SessionLauncherModelError> {
    let global_q = match map_legacy_quantize(legacy.global_quantize) {
        LaunchQuantizeGrid::Global => LaunchQuantizeGrid::Bar1,
        other => other,
    };
    let mut model = SessionMatrixModel::new(legacy.prng_seed, global_q)?;
    let mut scene_id_to_index: BTreeMap<u64, u16> = BTreeMap::new();

    for (idx, legacy_scene) in legacy.scenes.iter().take(MAX_SESSION_SCENES).enumerate() {
        let scene_index = idx as u16;
        scene_id_to_index.insert(legacy_scene.id.get(), scene_index);
        let mut scene = SessionSceneSpec::new(scene_index, legacy_scene.name.as_str());
        scene.bpm_override = legacy_scene.bpm_override.and_then(|bpm| {
            if bpm.is_finite() {
                let milli = (bpm * 1000.0).round();
                if milli >= 0.0 && milli <= f64::from(u32::MAX) {
                    BpmMilli::new(milli as u32).ok()
                } else {
                    None
                }
            } else {
                None
            }
        });
        scene.time_signature_override = legacy_scene.time_signature_override;
        scene.color_index = Some(legacy_scene.color_index.min(11));
        model.upsert_scene(scene)?;
    }

    for legacy_slot in &legacy.slots {
        let Some(&scene_index) = scene_id_to_index.get(&legacy_slot.scene_id.get()) else {
            continue;
        };
        if !model.tracks.contains(&legacy_slot.track_id) && model.tracks.len() < MAX_SESSION_TRACKS
        {
            model.add_track(legacy_slot.track_id)?;
        }
        if !model.tracks.contains(&legacy_slot.track_id) {
            continue;
        }
        let Some(ref clip_ref_legacy) = legacy_slot.clip else {
            continue;
        };
        let clip_ref = match clip_ref_legacy.source {
            LegacySlotClipSource::Midi { clip_id } => SessionClipRef::Midi(clip_id),
            LegacySlotClipSource::Audio { clip_id, .. } => SessionClipRef::Audio(clip_id),
        };
        let loop_len = clip_ref_legacy.loop_length_ticks.get().max(1);
        let mut slot = SessionClipSlot::new_clip(
            legacy_slot.track_id,
            scene_index,
            clip_ref,
            clip_ref_legacy.loop_start_ticks,
            loop_len,
        );
        slot.quantize_override = map_legacy_quantize(legacy_slot.quantize);
        let chance_a = legacy_slot.follow_action.chance_a_percent.min(100);
        let chance_b = 100_u8.saturating_sub(chance_a);
        let after_bars = legacy_slot
            .follow_action
            .follow_after_bars_beats
            .bars
            .min(u32::from(u16::MAX)) as u16;
        let after_beats = legacy_slot
            .follow_action
            .follow_after_bars_beats
            .beats
            .min(u32::from(u8::MAX)) as u8;
        let safe_bars = if legacy_slot.follow_action.enabled && after_bars == 0 && after_beats == 0
        {
            1
        } else {
            after_bars
        };
        slot.follow_action = FollowActionSpec {
            enabled: legacy_slot.follow_action.enabled,
            after_bars: safe_bars,
            after_beats,
            action_a: map_legacy_follow_action(legacy_slot.follow_action.action_a),
            action_b: map_legacy_follow_action(legacy_slot.follow_action.action_b),
            chance_a_pct: chance_a,
            chance_b_pct: chance_b,
        };
        model.upsert_slot(slot)?;
    }

    let _ = model.refresh_checksum();
    Ok(model)
}

#[must_use]
pub fn load_project_live_session_model_or_fallback(project: &Project) -> SessionStudioLoadOutcome {
    if project
        .extra_fields
        .contains_key(LIVE_SESSION_EXTENSION_KEY)
    {
        match load_session_matrix_from_project(project) {
            Ok(Some(model)) => {
                return SessionStudioLoadOutcome {
                    model,
                    health: SessionStudioPersistenceHealth::PresentValid,
                };
            }
            Ok(None) => {}
            Err(err) => {
                return SessionStudioLoadOutcome {
                    model: default_live_session_matrix_model(),
                    health: SessionStudioPersistenceHealth::TamperedOrCorrupted {
                        reason: err.to_string(),
                    },
                };
            }
        }
    }

    if project
        .extra_fields
        .contains_key(SESSION_LAUNCHER_EXTENSION_KEY)
        && let Ok(legacy_doc) = load_session_document(project)
        && let Ok(migrated) = migrate_legacy_session_document_to_matrix(&legacy_doc)
    {
        return SessionStudioLoadOutcome {
            model: migrated,
            health: SessionStudioPersistenceHealth::MigratedFromLegacy,
        };
    }

    SessionStudioLoadOutcome {
        model: default_live_session_matrix_model(),
        health: SessionStudioPersistenceHealth::Missing,
    }
}

#[must_use]
pub const fn map_quantize_to_bridge_dto(grid: LaunchQuantizeGrid) -> LaunchQuantizeDto {
    match grid {
        LaunchQuantizeGrid::None => LaunchQuantizeDto::None,
        LaunchQuantizeGrid::Sixteenth => LaunchQuantizeDto::Sixteenth,
        LaunchQuantizeGrid::Eighth => LaunchQuantizeDto::Eighth,
        LaunchQuantizeGrid::Quarter => LaunchQuantizeDto::Quarter,
        LaunchQuantizeGrid::Half => LaunchQuantizeDto::Half,
        LaunchQuantizeGrid::Bar1 => LaunchQuantizeDto::Bar1,
        LaunchQuantizeGrid::Bar2 => LaunchQuantizeDto::Bar2,
        LaunchQuantizeGrid::Bar4 => LaunchQuantizeDto::Bar4,
        LaunchQuantizeGrid::Bar8 => LaunchQuantizeDto::Bar8,
        LaunchQuantizeGrid::Global => LaunchQuantizeDto::Global,
    }
}

#[must_use]
pub fn build_slot_catalog_from_matrix(model: &SessionMatrixModel) -> SlotCatalog {
    let mut catalog = SlotCatalog::new();
    let note_dur_opt = TickDuration::new(PPQ / 2).ok();
    for (&track_id, scene_map) in &model.slots {
        for (&scene_index, slot) in scene_map {
            let Some(clip_ref) = slot.clip_ref else {
                continue;
            };
            let coord = SlotCoordinate::new(track_id, scene_index);
            let scene_name = model
                .scenes
                .get(&scene_index)
                .map(|s| s.name.as_str())
                .unwrap_or("场景");
            let clip_name = format!("{scene_name}·轨{}", track_id.get());
            let loop_ticks = slot.loop_length_ticks.max(PPQ);
            let media = match clip_ref {
                SessionClipRef::Midi(source_clip_id) => {
                    let pitch_raw = (48_u8).saturating_add(
                        ((track_id.get() as u8).wrapping_mul(3) + (scene_index as u8)) % 24,
                    );
                    let notes = if let Some(note_dur) = note_dur_opt {
                        vec![
                            MidiNoteTemplate {
                                start_offset: Tick::ZERO,
                                duration: note_dur,
                                pitch_raw,
                                velocity_raw: 108,
                            },
                            MidiNoteTemplate {
                                start_offset: Tick::new(PPQ),
                                duration: note_dur,
                                pitch_raw: pitch_raw.saturating_add(7).min(120),
                                velocity_raw: 96,
                            },
                        ]
                    } else {
                        Vec::new()
                    };
                    SlotMediaSource::Midi {
                        source_clip_id,
                        clip_name,
                        loop_enabled: true,
                        loop_start_ticks: slot.loop_start_tick,
                        loop_length_ticks: loop_ticks,
                        notes,
                    }
                }
                SessionClipRef::Audio(audio_clip_id) => {
                    let loop_frames = loop_ticks.saturating_mul(50);
                    let Ok(gain_db) = GainDb::new(0.0) else {
                        continue;
                    };
                    SlotMediaSource::Audio {
                        asset_id: AudioAssetId::new(audio_clip_id.get()),
                        clip_name,
                        loop_enabled: true,
                        loop_start_frames: 0,
                        loop_length_frames: loop_frames.max(4_800),
                        loop_length_ticks: loop_ticks,
                        gain_db,
                        fade_curve: AudioFadeCurve::EqualPower,
                        stretch_mode: AudioStretchMode::default(),
                        stretch_ratio_milli: StretchRatioMilli::UNITY,
                        source_bpm_milli: None,
                    }
                }
            };
            catalog.insert(coord, media);
        }
    }
    catalog
}

pub fn capture_performance_snapshot_from_matrix(
    snapshot_id: u64,
    name: &str,
    project: &Project,
    model: &SessionMatrixModel,
    active_scene_index: Option<u16>,
) -> Result<PerformanceSnapshot, SessionBridgeError> {
    let mut input = MatrixCaptureInput {
        active_scene_index,
        queued_scene_index: None,
        global_quantize: map_quantize_to_bridge_dto(model.global_quantize),
        active_slots: BTreeMap::new(),
        queued_slots: BTreeMap::new(),
        playback_states: BTreeMap::new(),
        custom_tags: BTreeMap::new(),
    };

    for (&track_id, scene_map) in &model.slots {
        for (&scene_index, slot) in scene_map {
            match slot.playback_state {
                SlotPlaybackState::Playing => {
                    input.active_slots.insert(track_id, scene_index);
                    input.playback_states.insert(
                        track_id,
                        BridgeSlotPlaybackState::Playing { phase_ticks: 0 },
                    );
                }
                SlotPlaybackState::QueuedToPlay => {
                    input.queued_slots.insert(track_id, scene_index);
                    input
                        .playback_states
                        .entry(track_id)
                        .or_insert(BridgeSlotPlaybackState::Queued);
                }
                SlotPlaybackState::QueuedToStop => {
                    input
                        .playback_states
                        .insert(track_id, BridgeSlotPlaybackState::Stopping);
                }
                SlotPlaybackState::Empty | SlotPlaybackState::Stopped => {}
            }
        }
    }

    PerformanceSnapshot::capture_from_project(snapshot_id, name, project, &input)
}

pub fn showcase_live_setlist(
    project: &Project,
    model: &SessionMatrixModel,
) -> Result<LiveSetlist, SessionBridgeError> {
    let mut setlist = LiveSetlist::new("巡演主演出曲目单")?;
    let snap_a =
        capture_performance_snapshot_from_matrix(1, "主歌编配快照", project, model, Some(1))?;
    let snap_b =
        capture_performance_snapshot_from_matrix(2, "高潮副歌快照", project, model, Some(3))?;
    setlist.snapshots.insert(snap_a.snapshot_id, snap_a);
    setlist.snapshots.insert(snap_b.snapshot_id, snap_b);

    let common_ts = TimeSignature::new(4, BeatUnit::Quarter)
        .map_err(|err| SessionBridgeError::SnapshotInvalidField(err.to_string()))?;
    let bpm_124 = BpmMilli::new(124_000)
        .map_err(|err| SessionBridgeError::SnapshotInvalidField(err.to_string()))?;
    let bpm_126 = BpmMilli::new(126_000)
        .map_err(|err| SessionBridgeError::SnapshotInvalidField(err.to_string()))?;
    let bpm_128 = BpmMilli::new(128_000)
        .map_err(|err| SessionBridgeError::SnapshotInvalidField(err.to_string()))?;

    setlist.add_entry(SetlistEntry {
        entry_id: 1,
        title: "第一幕 · 夜航启程".to_owned(),
        start_scene_index: 0,
        end_scene_index: 2,
        target_bpm_milli: bpm_124,
        target_time_signature: common_ts,
        transition_policy: SetlistTransitionPolicy::QuantizedNextBar,
        cue_notes: "预副歌自动推进至高潮段落".to_owned(),
        snapshot_id: Some(1),
    })?;
    setlist.add_entry(SetlistEntry {
        entry_id: 2,
        title: "第二幕 · 脉冲核心".to_owned(),
        start_scene_index: 3,
        end_scene_index: 5,
        target_bpm_milli: bpm_126,
        target_time_signature: common_ts,
        transition_policy: SetlistTransitionPolicy::AutoOnSceneEnd,
        cue_notes: "开启连奏无缝切入主律动".to_owned(),
        snapshot_id: Some(2),
    })?;
    setlist.add_entry(SetlistEntry {
        entry_id: 3,
        title: "第三幕 · 终章余韵".to_owned(),
        start_scene_index: 6,
        end_scene_index: 7,
        target_bpm_milli: bpm_128,
        target_time_signature: common_ts,
        transition_policy: SetlistTransitionPolicy::Manual,
        cue_notes: "人工控制淡出并写入编排轨".to_owned(),
        snapshot_id: None,
    })?;

    Ok(setlist)
}

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use crate::autosave::fnv1a_64;
use crate::freeze::TrackFreezeState;
use crate::id::{AudioAssetId, AudioClipId, PatchNodeId, TrackId};
use crate::midi_record::TrackRecordArm;
use crate::model::{BusTarget, GainDb, Pan, Project, Track};
use crate::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use crate::persistence::encode_json;
use crate::tempo_map::{AudioStretchMode, StretchRatioMilli};
use crate::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

use super::ops::{
    apply_audio_elastic_command, load_project_audio_elastic, store_project_audio_elastic,
};
use super::types::{
    AudioElasticCommand, AudioElasticError, ClipFadeEnvelope, CrossfadeOverlap, FadeCurvature,
    ProjectAudioElasticState, TransientMarker, WarpMarker, WarpMarkerId,
};
use super::validate::validate_project_audio_elastic;

pub const M2_AUDIO_ELASTIC_BASELINE_SCENARIO_ID: &str = "m2_audio_elastic_baseline_v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct M2ElasticBaselineSummary {
    pub track_count: usize,
    pub audio_clip_count: usize,
    pub crossfade_count: usize,
    pub total_warp_markers: usize,
    pub total_transients: usize,
    pub non_uniform_segment_count: usize,
    pub min_segment_ratio_milli: u32,
    pub max_segment_ratio_milli: u32,
    pub canonical_json_fnv1a_64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct M2ElasticVisualBaseline {
    pub scenario_id: String,
    pub project: Project,
    pub elastic_state: ProjectAudioElasticState,
    pub summary: M2ElasticBaselineSummary,
}

pub fn build_m2_audio_elastic_baseline() -> Result<M2ElasticVisualBaseline, AudioElasticError> {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).map_err(baseline_err)?,
        TimeSignature::new(4, BeatUnit::Quarter).map_err(baseline_err)?,
    );
    let mut project = Project::new(
        NonEmptyString::new("M2 Audio Elastic Visual Baseline".to_string())
            .map_err(baseline_err)?,
        timebase,
    );

    let asset_drums_id = AudioAssetId::new(101);
    let asset_vocal_id = AudioAssetId::new(102);
    project
        .id_allocator
        .ensure_above(1000)
        .map_err(baseline_err)?;

    project.audio_assets.insert(
        asset_drums_id,
        AudioAssetRef {
            id: asset_drums_id,
            name: NonEmptyString::new("drums_120bpm_loop.wav".to_string()).map_err(baseline_err)?,
            relative_path: "assets/drums_120bpm_loop.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 192_000,
            content_fnv1a_64: fnv1a_64(b"m2-baseline-drums-120bpm-v1"),
            extra_fields: BTreeMap::new(),
        },
    );
    project.audio_assets.insert(
        asset_vocal_id,
        AudioAssetRef {
            id: asset_vocal_id,
            name: NonEmptyString::new("vocal_phrase_elastic.wav".to_string())
                .map_err(baseline_err)?,
            relative_path: "assets/vocal_phrase_elastic.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 192_000,
            content_fnv1a_64: fnv1a_64(b"m2-baseline-vocal-phrase-v1"),
            extra_fields: BTreeMap::new(),
        },
    );

    let drums_track_id = TrackId::new(1);
    let vocal_track_id = TrackId::new(2);
    let clip_drums_a_id = AudioClipId::new(201);
    let clip_drums_b_id = AudioClipId::new(202);
    let clip_vocal_id = AudioClipId::new(203);

    let mut drums_clips = BTreeMap::new();
    drums_clips.insert(
        clip_drums_a_id,
        AudioClip {
            id: clip_drums_a_id,
            asset_id: asset_drums_id,
            name: NonEmptyString::new("Drums Loop A".to_string()).map_err(baseline_err)?,
            start: Tick::new(0),
            duration: TickDuration::new(3_840).map_err(baseline_err)?,
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).map_err(baseline_err)?,
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: AudioStretchMode::Wsola,
            stretch_ratio_milli: StretchRatioMilli::UNITY,
            source_bpm_milli: Some(BpmMilli::new(120_000).map_err(baseline_err)?),
            extra_fields: BTreeMap::new(),
        },
    );
    drums_clips.insert(
        clip_drums_b_id,
        AudioClip {
            id: clip_drums_b_id,
            asset_id: asset_drums_id,
            name: NonEmptyString::new("Drums Fill B".to_string()).map_err(baseline_err)?,
            start: Tick::new(3_840),
            duration: TickDuration::new(3_840).map_err(baseline_err)?,
            source_offset_frames: 0,
            gain_db: GainDb::new(-1.5).map_err(baseline_err)?,
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: AudioStretchMode::Wsola,
            stretch_ratio_milli: StretchRatioMilli::UNITY,
            source_bpm_milli: Some(BpmMilli::new(120_000).map_err(baseline_err)?),
            extra_fields: BTreeMap::new(),
        },
    );

    let mut vocal_clips = BTreeMap::new();
    vocal_clips.insert(
        clip_vocal_id,
        AudioClip {
            id: clip_vocal_id,
            asset_id: asset_vocal_id,
            name: NonEmptyString::new("Vocal Hook Elastic".to_string()).map_err(baseline_err)?,
            start: Tick::new(960),
            duration: TickDuration::new(3_840).map_err(baseline_err)?,
            source_offset_frames: 0,
            gain_db: GainDb::new(-0.5).map_err(baseline_err)?,
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: AudioStretchMode::TransientPhaseVocoder,
            stretch_ratio_milli: StretchRatioMilli::UNITY,
            source_bpm_milli: Some(BpmMilli::new(120_000).map_err(baseline_err)?),
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        drums_track_id,
        Track {
            id: drums_track_id,
            name: NonEmptyString::new("Drums Elastic".to_string()).map_err(baseline_err)?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).map_err(baseline_err)?,
            pan: Pan::new(0.0).map_err(baseline_err)?,
            color_index: 1,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: baseline_pass_patch(301)?,
            clips: BTreeMap::new(),
            audio_clips: drums_clips,
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(
        vocal_track_id,
        Track {
            id: vocal_track_id,
            name: NonEmptyString::new("Vocal Stretch".to_string()).map_err(baseline_err)?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-1.0).map_err(baseline_err)?,
            pan: Pan::new(0.1).map_err(baseline_err)?,
            color_index: 4,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: baseline_pass_patch(302)?,
            clips: BTreeMap::new(),
            audio_clips: vocal_clips,
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        },
    );

    let commands = [
        AudioElasticCommand::SetClipFade {
            track_id: drums_track_id,
            clip_id: clip_drums_a_id,
            envelope: ClipFadeEnvelope::new(
                240,
                480,
                AudioFadeCurve::Exponential,
                AudioFadeCurve::EqualPower,
                FadeCurvature::new(-0.35)?,
                FadeCurvature::new(0.20)?,
            ),
        },
        AudioElasticCommand::SetClipFade {
            track_id: vocal_track_id,
            clip_id: clip_vocal_id,
            envelope: ClipFadeEnvelope::new(
                360,
                600,
                AudioFadeCurve::Linear,
                AudioFadeCurve::Exponential,
                FadeCurvature::new(0.0)?,
                FadeCurvature::new(0.45)?,
            ),
        },
        AudioElasticCommand::SetCrossfade {
            track_id: drums_track_id,
            crossfade: CrossfadeOverlap::new(
                clip_drums_a_id,
                clip_drums_b_id,
                Tick::new(3_360),
                TickDuration::new(960).map_err(baseline_err)?,
                AudioFadeCurve::EqualPower,
                FadeCurvature::new(0.25)?,
            ),
        },
        AudioElasticCommand::UpsertWarpMarker {
            track_id: drums_track_id,
            clip_id: clip_drums_a_id,
            marker: WarpMarker::new(WarpMarkerId::new(1), 0, Tick::new(0), 0),
        },
        AudioElasticCommand::UpsertWarpMarker {
            track_id: drums_track_id,
            clip_id: clip_drums_a_id,
            marker: WarpMarker::new(WarpMarkerId::new(2), 48_000, Tick::new(720), 36_000),
        },
        AudioElasticCommand::UpsertWarpMarker {
            track_id: drums_track_id,
            clip_id: clip_drums_a_id,
            marker: WarpMarker::new(WarpMarkerId::new(3), 96_000, Tick::new(2_160), 108_000),
        },
        AudioElasticCommand::UpsertWarpMarker {
            track_id: drums_track_id,
            clip_id: clip_drums_a_id,
            marker: WarpMarker::new(WarpMarkerId::new(4), 192_000, Tick::new(3_840), 184_800),
        },
        AudioElasticCommand::UpsertWarpMarker {
            track_id: vocal_track_id,
            clip_id: clip_vocal_id,
            marker: WarpMarker::new(WarpMarkerId::new(11), 0, Tick::new(0), 0),
        },
        AudioElasticCommand::UpsertWarpMarker {
            track_id: vocal_track_id,
            clip_id: clip_vocal_id,
            marker: WarpMarker::new(WarpMarkerId::new(12), 96_000, Tick::new(2_400), 120_000),
        },
        AudioElasticCommand::UpsertWarpMarker {
            track_id: vocal_track_id,
            clip_id: clip_vocal_id,
            marker: WarpMarker::new(WarpMarkerId::new(13), 192_000, Tick::new(3_840), 168_000),
        },
    ];

    for cmd in &commands {
        apply_audio_elastic_command(&mut project, cmd)?;
    }

    let mut elastic_state = load_project_audio_elastic(&project)?;
    if let Some(drums_state) = elastic_state.clip_states.get_mut(&clip_drums_a_id) {
        drums_state.transients = vec![
            TransientMarker::new(0, 0.98, true)?,
            TransientMarker::new(24_000, 0.86, false)?,
            TransientMarker::new(48_000, 0.94, true)?,
            TransientMarker::new(96_000, 0.91, true)?,
        ];
    }
    if let Some(vocal_state) = elastic_state.clip_states.get_mut(&clip_vocal_id) {
        vocal_state.transients = vec![
            TransientMarker::new(12_000, 0.82, false)?,
            TransientMarker::new(96_000, 0.95, true)?,
        ];
    }
    store_project_audio_elastic(&mut project, &elastic_state)?;
    validate_project_audio_elastic(&project, &elastic_state)?;

    let canonical_json = encode_json(&project).map_err(baseline_err)?;
    let summary = compute_baseline_summary(&project, &elastic_state, &canonical_json);

    Ok(M2ElasticVisualBaseline {
        scenario_id: M2_AUDIO_ELASTIC_BASELINE_SCENARIO_ID.to_string(),
        project,
        elastic_state,
        summary,
    })
}

fn compute_baseline_summary(
    project: &Project,
    state: &ProjectAudioElasticState,
    canonical_json: &str,
) -> M2ElasticBaselineSummary {
    let audio_clip_count = project
        .tracks
        .values()
        .map(|track| track.audio_clips.len())
        .sum();
    let mut total_warp_markers = 0_usize;
    let mut total_transients = 0_usize;
    let mut non_uniform_segment_count = 0_usize;
    let mut min_ratio_milli = u32::MAX;
    let mut max_ratio_milli = 0_u32;

    for clip_state in state.clip_states.values() {
        total_warp_markers += clip_state.warp_markers.len();
        total_transients += clip_state.transients.len();
        for pair in clip_state.warp_markers.windows(2) {
            let ds = pair[1].source_frame - pair[0].source_frame;
            let dt = pair[1].target_frame - pair[0].target_frame;
            let ratio_milli = ((dt as f64 / ds as f64) * 1000.0).round() as u32;
            if ratio_milli != 1_000 {
                non_uniform_segment_count += 1;
            }
            min_ratio_milli = min_ratio_milli.min(ratio_milli);
            max_ratio_milli = max_ratio_milli.max(ratio_milli);
        }
    }

    if min_ratio_milli == u32::MAX {
        min_ratio_milli = 1_000;
        max_ratio_milli = 1_000;
    }

    M2ElasticBaselineSummary {
        track_count: project.tracks.len(),
        audio_clip_count,
        crossfade_count: state.crossfades.len(),
        total_warp_markers,
        total_transients,
        non_uniform_segment_count,
        min_segment_ratio_milli: min_ratio_milli,
        max_segment_ratio_milli: max_ratio_milli,
        canonical_json_fnv1a_64: fnv1a_64(canonical_json.as_bytes()),
    }
}

fn baseline_pass_patch(node_id: u64) -> Result<PatchGraph, AudioElasticError> {
    Ok(PatchGraph::new(PatchNode {
        id: PatchNodeId::new(node_id),
        kind: NodeKindId::new("audio.pass").map_err(baseline_err)?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    }))
}

fn baseline_err(err: impl std::fmt::Display) -> AudioElasticError {
    AudioElasticError::InvalidBaselineScenario {
        reason: err.to_string(),
    }
}

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::bus::{BusError, Command, RevisionConflict, collect_affected_entities};
use unbound_daw_core::freeze::{
    BounceInPlaceOptions, BounceTargetMode, FreezeAssetMeta, TrackFreezeState,
};
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{GainDb, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{SampleRate, Tick, TickDuration};
use unbound_daw_dsp::{NODE_KIND_OUTPUT, RenderSeed};

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::service::freeze_adapter::{
    StemAnalysisEntry, StemRenderParams, analyze_single_track_stem, frames_to_ticks_ceil,
    render_track_pre_fader_stem,
};
use crate::telemetry_gate::{
    AcousticGatePolicy, ExportAcousticSummary, GateVerdictStatus, evaluate_acoustic_gate,
};
use crate::tools::ExecutionMode;

pub(crate) struct FreezeTrackRequest {
    pub track_id: TrackId,
    pub expected_revision: Option<ProjectRevision>,
    pub sample_rate: SampleRate,
    pub tail_seconds: f32,
    pub seed: RenderSeed,
    pub mode: ExecutionMode,
    pub label: NonEmptyString,
    pub policy: AcousticGatePolicy,
    pub enforce_acoustic_gate: bool,
}

pub(crate) struct UnfreezeTrackRequest {
    pub track_id: TrackId,
    pub expected_revision: Option<ProjectRevision>,
    pub mode: ExecutionMode,
    pub label: NonEmptyString,
}

pub(crate) struct BounceInPlaceRequest {
    pub track_id: TrackId,
    pub target_mode: BounceTargetMode,
    pub range_ticks: Option<(u64, u64)>,
    pub tail_seconds: f32,
    pub normalize_peak_dbfs: Option<f32>,
    pub sample_rate: SampleRate,
    pub seed: RenderSeed,
    pub expected_revision: Option<ProjectRevision>,
    pub mode: ExecutionMode,
    pub label: NonEmptyString,
    pub policy: AcousticGatePolicy,
    pub enforce_acoustic_gate: bool,
}

pub(crate) struct AnalyzeTrackStemsRequest {
    pub track_ids: Option<Vec<TrackId>>,
    pub mode: ExecutionMode,
    pub range_ticks: Option<(u64, u64)>,
    pub sample_rate: SampleRate,
    pub seed: RenderSeed,
    pub max_duration_secs: f64,
    pub cpu_saving_threshold: f32,
}

impl McpSessionHost {
    fn precheck_expected_revision(
        &self,
        expected_revision: Option<ProjectRevision>,
        mode: ExecutionMode,
    ) -> Result<(), McpError> {
        let Some(exp) = expected_revision else {
            return Ok(());
        };
        match mode {
            ExecutionMode::Commit => self.verify_bus_revision(Some(exp), &[]),
            ExecutionMode::Preview => {
                if let Some(session) = &self.active_preview {
                    if session.base_revision() != exp {
                        let conflict = if self.bus.revision() != exp {
                            self.bus.build_revision_conflict(exp, &[])
                        } else {
                            RevisionConflict {
                                expected_revision: exp,
                                actual_revision: session.base_revision(),
                                latest_actor: Some(session.actor()),
                                latest_label: Some(session.label().as_str().to_string()),
                                affected_entities: collect_affected_entities(&[]),
                            }
                        };
                        return Err(McpError::Bus(BusError::RevisionConflict(conflict)));
                    }
                    Ok(())
                } else {
                    self.verify_bus_revision(Some(exp), &[])
                }
            }
        }
    }

    pub(crate) fn freeze_track(&mut self, req: FreezeTrackRequest) -> Result<Value, McpError> {
        self.precheck_expected_revision(req.expected_revision, req.mode)?;
        let snapshot = self.working_snapshot(req.mode);
        let track = snapshot
            .tracks
            .get(&req.track_id)
            .ok_or(BusError::TrackNotFound(req.track_id))?;
        if matches!(track.freeze_state, TrackFreezeState::Frozen(_)) {
            return Err(McpError::Bus(BusError::TrackAlreadyFrozen(req.track_id)));
        }

        let rendered = render_track_pre_fader_stem(
            &snapshot,
            req.track_id,
            StemRenderParams {
                range_ticks: None,
                sample_rate: req.sample_rate,
                seed: req.seed,
                tail_seconds: req.tail_seconds,
                normalize_peak_dbfs: None,
                max_duration_secs: self.max_render_duration_secs(),
            },
            &self.registry,
        )?;
        let verdict = evaluate_acoustic_gate(&rendered.acoustic_report, &req.policy);
        let export_summary =
            ExportAcousticSummary::from_detailed_report(&rendered.acoustic_report, &verdict);
        let compact_loudness = export_summary.format_compact_loudness();
        if req.enforce_acoustic_gate && verdict.status == GateVerdictStatus::Fail {
            return Err(McpError::AcousticGateFailed {
                summary: compact_loudness,
                verdict: Box::new(verdict),
                export_summary: Box::new(export_summary),
            });
        }

        let mut alloc = snapshot.id_allocator.clone();
        let asset_id = alloc
            .allocate_audio_asset()
            .map_err(|err| McpError::Bus(err.into()))?;
        let mut extra_fields = BTreeMap::new();
        extra_fields.insert("sha256_hex".to_string(), json!(rendered.sha256_hex));
        let asset = AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new(format!("{} Freeze", track.name.as_str()))
                .map_err(McpError::Value)?,
            relative_path: format!("assets/{}.wav", rendered.sha256_hex),
            sample_rate_hz: rendered.sample_rate.get(),
            channels: 2,
            frame_count: rendered.frame_count,
            content_fnv1a_64: rendered.content_fnv1a_64,
            extra_fields,
        };
        let asset_meta = FreezeAssetMeta {
            asset_id,
            sha256_hex: rendered.sha256_hex,
            sample_rate: rendered.sample_rate.get(),
            channels: 2,
            frame_count: rendered.frame_count,
            tail_frames: rendered.tail_frames,
            source_revision: snapshot.revision.get(),
        };

        let commands = vec![
            Command::RegisterAudioAsset { asset },
            Command::FreezeTrack {
                track_id: req.track_id,
                asset_meta: asset_meta.clone(),
            },
        ];
        let mut response =
            self.execute_commands(req.label, commands, req.expected_revision, req.mode)?;
        let revision = self.working_snapshot(req.mode).revision.get();
        if let Some(obj) = response.as_object_mut() {
            obj.insert("track_id".to_string(), json!(req.track_id));
            obj.insert("revision".to_string(), json!(revision));
            obj.insert(
                "freeze_state".to_string(),
                json!({
                    "status": "frozen",
                    "asset_meta": asset_meta,
                }),
            );
            obj.insert(
                "acoustic_report".to_string(),
                serde_json::to_value(rendered.acoustic_report)?,
            );
            obj.insert(
                "acoustic_verdict".to_string(),
                serde_json::to_value(&verdict)?,
            );
            obj.insert(
                "export_summary".to_string(),
                serde_json::to_value(export_summary)?,
            );
            obj.insert("compact_loudness".to_string(), json!(compact_loudness));
        }
        Ok(response)
    }

    pub(crate) fn unfreeze_track(&mut self, req: UnfreezeTrackRequest) -> Result<Value, McpError> {
        self.precheck_expected_revision(req.expected_revision, req.mode)?;
        let snapshot = self.working_snapshot(req.mode);
        let track = snapshot
            .tracks
            .get(&req.track_id)
            .ok_or(BusError::TrackNotFound(req.track_id))?;
        let previous_meta = match &track.freeze_state {
            TrackFreezeState::Frozen(meta) => meta.clone(),
            TrackFreezeState::Unfrozen => {
                return Err(McpError::Bus(BusError::TrackNotFrozen(req.track_id)));
            }
        };

        let commands = vec![Command::UnfreezeTrack {
            track_id: req.track_id,
        }];
        let mut response =
            self.execute_commands(req.label, commands, req.expected_revision, req.mode)?;
        let revision = self.working_snapshot(req.mode).revision.get();
        if let Some(obj) = response.as_object_mut() {
            obj.insert("track_id".to_string(), json!(req.track_id));
            obj.insert("revision".to_string(), json!(revision));
            obj.insert(
                "previous_asset_id".to_string(),
                json!(previous_meta.asset_id),
            );
            obj.insert(
                "previous_sha256_hex".to_string(),
                json!(previous_meta.sha256_hex),
            );
            obj.insert("freeze_state".to_string(), json!({ "status": "unfrozen" }));
        }
        Ok(response)
    }

    pub(crate) fn bounce_in_place(&mut self, req: BounceInPlaceRequest) -> Result<Value, McpError> {
        self.precheck_expected_revision(req.expected_revision, req.mode)?;
        let snapshot = self.working_snapshot(req.mode);
        let source_track = snapshot
            .tracks
            .get(&req.track_id)
            .ok_or(BusError::TrackNotFound(req.track_id))?;
        if req.target_mode == BounceTargetMode::ReplaceClipsInPlace
            && matches!(source_track.freeze_state, TrackFreezeState::Frozen(_))
        {
            return Err(McpError::Bus(BusError::TrackFrozenWriteProtected {
                track_id: req.track_id,
            }));
        }

        let rendered = render_track_pre_fader_stem(
            &snapshot,
            req.track_id,
            StemRenderParams {
                range_ticks: req.range_ticks,
                sample_rate: req.sample_rate,
                seed: req.seed,
                tail_seconds: req.tail_seconds,
                normalize_peak_dbfs: req.normalize_peak_dbfs,
                max_duration_secs: self.max_render_duration_secs(),
            },
            &self.registry,
        )?;
        let verdict = evaluate_acoustic_gate(&rendered.acoustic_report, &req.policy);
        let export_summary =
            ExportAcousticSummary::from_detailed_report(&rendered.acoustic_report, &verdict);
        let compact_loudness = export_summary.format_compact_loudness();
        if req.enforce_acoustic_gate && verdict.status == GateVerdictStatus::Fail {
            return Err(McpError::AcousticGateFailed {
                summary: compact_loudness,
                verdict: Box::new(verdict),
                export_summary: Box::new(export_summary),
            });
        }

        let mut alloc = snapshot.id_allocator.clone();
        let asset_id = alloc
            .allocate_audio_asset()
            .map_err(|err| McpError::Bus(err.into()))?;
        let clip_id = alloc
            .allocate_audio_clip()
            .map_err(|err| McpError::Bus(err.into()))?;
        let mut extra_fields = BTreeMap::new();
        extra_fields.insert("sha256_hex".to_string(), json!(rendered.sha256_hex));
        let asset = AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new(format!("{} Bounce", source_track.name.as_str()))
                .map_err(McpError::Value)?,
            relative_path: format!("assets/{}.wav", rendered.sha256_hex),
            sample_rate_hz: rendered.sample_rate.get(),
            channels: 2,
            frame_count: rendered.frame_count,
            content_fnv1a_64: rendered.content_fnv1a_64,
            extra_fields,
        };

        let content_ticks = rendered
            .content_end_tick
            .saturating_sub(rendered.start_tick)
            .max(1);
        let frame_ticks = frames_to_ticks_ceil(
            &snapshot,
            rendered.sample_rate,
            rendered.start_tick,
            rendered.frame_count,
        )?;
        let clip_duration = TickDuration::new(content_ticks.max(frame_ticks))?;
        let rendered_clip = AudioClip {
            id: clip_id,
            asset_id,
            name: NonEmptyString::new(format!("{} Bounce", source_track.name.as_str()))
                .map_err(McpError::Value)?,
            start: Tick::new(rendered.start_tick),
            duration: clip_duration,
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0)?,
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: AudioStretchMode::Off,
            stretch_ratio_milli: StretchRatioMilli::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        };

        let created_track = match req.target_mode {
            BounceTargetMode::ReplaceClipsInPlace => None,
            BounceTargetMode::NewAudioTrackMuteSource => {
                let new_track_id = alloc
                    .allocate_track()
                    .map_err(|err| McpError::Bus(err.into()))?;
                let output_node_id = alloc
                    .allocate_patch_node()
                    .map_err(|err| McpError::Bus(err.into()))?;
                let patch = PatchGraph::new(PatchNode {
                    id: output_node_id,
                    kind: NodeKindId::new(NODE_KIND_OUTPUT)?,
                    bypass: false,
                    params: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                });
                Some(Track {
                    id: new_track_id,
                    name: NonEmptyString::new(format!("{} (Bounced)", source_track.name.as_str()))
                        .map_err(McpError::Value)?,
                    mute: false,
                    solo: false,
                    gain_db: source_track.gain_db,
                    pan: source_track.pan,
                    color_index: source_track.color_index,
                    output_target: source_track.output_target,
                    sends: BTreeMap::new(),
                    record_arm: TrackRecordArm::default(),
                    patch,
                    clips: BTreeMap::new(),
                    audio_clips: BTreeMap::new(),
                    freeze_state: TrackFreezeState::Unfrozen,
                    extra_fields: BTreeMap::new(),
                })
            }
        };
        let target_track_id = created_track
            .as_ref()
            .map_or(req.track_id, |track| track.id);
        let created_track_flag = created_track.is_some();

        let options = BounceInPlaceOptions {
            track_id: req.track_id,
            range_ticks: req.range_ticks,
            tail_seconds: req.tail_seconds,
            target_mode: req.target_mode,
            normalize_peak_dbfs: req.normalize_peak_dbfs,
        };
        let commands = vec![
            Command::RegisterAudioAsset { asset },
            Command::BounceTrackInPlace {
                options,
                rendered_clip,
                created_track,
            },
        ];
        let mut response =
            self.execute_commands(req.label, commands, req.expected_revision, req.mode)?;
        let revision = self.working_snapshot(req.mode).revision.get();
        if let Some(obj) = response.as_object_mut() {
            obj.insert("source_track_id".to_string(), json!(req.track_id));
            obj.insert("target_track_id".to_string(), json!(target_track_id));
            obj.insert("created_track".to_string(), json!(created_track_flag));
            obj.insert(
                "source_muted".to_string(),
                json!(req.target_mode == BounceTargetMode::NewAudioTrackMuteSource),
            );
            obj.insert("target_mode".to_string(), json!(req.target_mode));
            obj.insert("clip_id".to_string(), json!(clip_id));
            obj.insert("asset_id".to_string(), json!(asset_id));
            obj.insert("sha256_hex".to_string(), json!(rendered.sha256_hex));
            obj.insert(
                "sample_rate_hz".to_string(),
                json!(rendered.sample_rate.get()),
            );
            obj.insert("frame_count".to_string(), json!(rendered.frame_count));
            obj.insert("tail_frames".to_string(), json!(rendered.tail_frames));
            obj.insert("revision".to_string(), json!(revision));
            obj.insert(
                "acoustic_report".to_string(),
                serde_json::to_value(rendered.acoustic_report)?,
            );
            obj.insert(
                "acoustic_verdict".to_string(),
                serde_json::to_value(&verdict)?,
            );
            obj.insert(
                "export_summary".to_string(),
                serde_json::to_value(export_summary)?,
            );
            obj.insert("compact_loudness".to_string(), json!(compact_loudness));
        }
        Ok(response)
    }

    pub(crate) fn analyze_track_stems(
        &self,
        req: AnalyzeTrackStemsRequest,
    ) -> Result<Value, McpError> {
        let snapshot = self.working_snapshot(req.mode);
        let ordered_ids: Vec<TrackId> = match req.track_ids {
            Some(ids) => {
                let mut unique = BTreeSet::new();
                for id in ids {
                    if !snapshot.tracks.contains_key(&id) {
                        return Err(McpError::Bus(BusError::TrackNotFound(id)));
                    }
                    unique.insert(id);
                }
                unique.into_iter().collect()
            }
            None => snapshot.tracks.keys().copied().collect(),
        };

        let mut entries: Vec<StemAnalysisEntry> = Vec::with_capacity(ordered_ids.len());
        for track_id in ordered_ids {
            let entry = analyze_single_track_stem(
                &snapshot,
                track_id,
                req.range_ticks,
                req.sample_rate,
                req.seed,
                req.max_duration_secs,
                &self.registry,
            )?;
            entries.push(entry);
        }

        let frozen_track_count = entries.iter().filter(|e| e.is_frozen).count();
        let mut candidates: Vec<&StemAnalysisEntry> = entries
            .iter()
            .filter(|e| {
                !e.is_frozen
                    && e.report.active_dsp_nodes > 0
                    && (e.report.freeze_recommended
                        || e.report.estimated_cpu_saving_ratio >= req.cpu_saving_threshold)
            })
            .collect();
        candidates.sort_by(|a, b| {
            b.report
                .freeze_recommended
                .cmp(&a.report.freeze_recommended)
                .then_with(|| {
                    b.report
                        .estimated_cpu_saving_ratio
                        .total_cmp(&a.report.estimated_cpu_saving_ratio)
                })
                .then_with(|| b.report.active_dsp_nodes.cmp(&a.report.active_dsp_nodes))
                .then_with(|| a.report.track_id.cmp(&b.report.track_id))
        });

        let stems_json: Vec<Value> = entries
            .iter()
            .map(|e| {
                json!({
                    "track_id": e.report.track_id,
                    "track_name": e.track_name,
                    "is_frozen": e.is_frozen,
                    "rms_dbfs": e.report.rms_dbfs,
                    "lufs_integrated": e.report.lufs_integrated,
                    "true_peak_dbtp": e.report.true_peak_dbtp,
                    "tail_duration_secs": e.tail_duration_secs,
                    "active_dsp_nodes": e.report.active_dsp_nodes,
                    "estimated_cpu_saving_ratio": e.report.estimated_cpu_saving_ratio,
                    "freeze_recommended": e.report.freeze_recommended,
                })
            })
            .collect();

        let recommendations_json: Vec<Value> = candidates
            .iter()
            .enumerate()
            .map(|(idx, e)| {
                let reason = if e.report.freeze_recommended {
                    "high_dsp_load"
                } else {
                    "above_cpu_saving_threshold"
                };
                json!({
                    "rank": idx + 1,
                    "track_id": e.report.track_id,
                    "track_name": e.track_name,
                    "active_dsp_nodes": e.report.active_dsp_nodes,
                    "estimated_cpu_saving_ratio": e.report.estimated_cpu_saving_ratio,
                    "reason": reason,
                })
            })
            .collect();

        let mode_str = match req.mode {
            ExecutionMode::Commit => "commit",
            ExecutionMode::Preview => "preview",
        };
        Ok(json!({
            "mode": mode_str,
            "revision": snapshot.revision.get(),
            "sample_rate_hz": req.sample_rate.get(),
            "seed": req.seed.get(),
            "analyzed_track_count": stems_json.len(),
            "frozen_track_count": frozen_track_count,
            "recommended_freeze_count": recommendations_json.len(),
            "stems": stems_json,
            "freeze_recommendations": recommendations_json,
        }))
    }
}

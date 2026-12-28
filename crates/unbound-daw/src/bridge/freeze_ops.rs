use std::{collections::BTreeMap, fmt::Display, sync::Arc};

use serde_json::json;
use unbound_daw_core::{
    audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve},
    autosave::fnv1a_64,
    bus::{Actor, BusError, Command, Transaction},
    freeze::{
        BounceInPlaceOptions, BounceTargetMode, FreezeAssetMeta, StemTelemetryReport,
        TrackFreezeState,
    },
    id::{AudioAssetId, IdAllocator, TrackId},
    model::{GainDb, Project, Track},
    patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode},
    timebase::{RoundingMode, SampleFrame, Tick, TickDuration},
};
use unbound_daw_dsp::{
    DecodedAudioAsset, NODE_KIND_OUTPUT,
    freeze::{
        BounceRenderConfig, FreezeRenderConfig, FreezeRenderError, compute_wav_sha256_hex,
        encode_stereo_f32_wav_bytes, render_bounce_in_place, render_track_freeze,
    },
    telemetry::{
        analyze_project_stems, analyze_track_stem, estimate_track_cpu_saving_ratio,
        render_and_analyze_project_stems, sort_stem_freeze_recommendations,
    },
};

use crate::bridge::{
    ShellEngineBridge,
    types::{
        BounceInPlaceUiRequest, BridgeError, DEFAULT_RENDER_SEED, FreezeTrackUiSnapshot,
        LOOP_LENGTH_TICKS, StemTelemetryUiSummary,
    },
};

fn err_str(e: impl Display) -> String {
    e.to_string()
}

fn bridge_err(e: BridgeError) -> String {
    match e {
        BridgeError::Bus(BusError::TrackNotFound(_)) => "目标音轨不存在".into(),
        BridgeError::Bus(BusError::TrackAlreadyFrozen(_)) => "该音轨已处于冻结状态".into(),
        BridgeError::Bus(BusError::TrackNotFrozen(_)) => "该音轨未冻结，无需解冻".into(),
        BridgeError::Bus(BusError::TrackFrozenWriteProtected { .. }) => {
            "当前音轨已冻结，请先解冻后再编辑".into()
        }
        BridgeError::Bus(other) => format!("操作未能完成：{other}"),
        other => other.to_string(),
    }
}

fn freeze_render_err(e: FreezeRenderError) -> String {
    match e {
        FreezeRenderError::TrackNotFound { .. } => "目标音轨不存在".into(),
        FreezeRenderError::InvalidTailSeconds { .. } => "尾音时长必须为有效范围内的有限数值".into(),
        FreezeRenderError::InvalidRangeTicks { .. } => "并轨区间结束位置必须大于起始位置".into(),
        FreezeRenderError::InvalidNormalizePeakDbfs { .. } => {
            "归一化峰值必须为有效范围内的有限数值".into()
        }
        other => format!("离轨渲染失败：{other}"),
    }
}

fn get_track(proj: &Project, tid: TrackId) -> Result<&Track, String> {
    proj.tracks.get(&tid).ok_or_else(|| "目标音轨不存在".into())
}

fn content_end_tick(proj: &Project, tr: &Track) -> u64 {
    let mut end = 0_u64;
    for c in tr.clips.values() {
        end = end.max(c.start.get() + c.duration.get());
    }
    for c in tr.audio_clips.values() {
        end = end.max(c.start.get() + c.duration.get());
    }
    let fallback = proj
        .loop_region
        .map_or(LOOP_LENGTH_TICKS, |r| r.end().get());
    if end > 0 { end } else { fallback.max(1) }
}

fn project_analysis_end_frame(
    proj: &Project,
    sr: unbound_daw_core::timebase::SampleRate,
) -> SampleFrame {
    let max_f = (f64::from(sr.get()) * 2.0).round().max(1.0) as u64;
    let max_tick = proj
        .tracks
        .values()
        .map(|tr| content_end_tick(proj, tr))
        .max()
        .unwrap_or(LOOP_LENGTH_TICKS)
        .max(1);
    let end_frames = proj
        .timebase
        .tick_to_sample(Tick::new(max_tick), sr, RoundingMode::Ceil)
        .map_or(max_f, |s| s.get().clamp(1, max_f));
    SampleFrame::new(end_frames)
}

fn new_bounce_track(alloc: &mut IdAllocator, src: &Track) -> Result<Track, String> {
    let patch = PatchGraph::new(PatchNode {
        id: alloc.allocate_patch_node().map_err(err_str)?,
        kind: NodeKindId::new(NODE_KIND_OUTPUT).map_err(err_str)?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    Ok(Track {
        id: alloc.allocate_track().map_err(err_str)?,
        name: NonEmptyString::new(format!("{} (并轨)", src.name.as_str())).map_err(err_str)?,
        mute: false,
        solo: false,
        sends: BTreeMap::new(),
        record_arm: Default::default(),
        patch,
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::Unfrozen,
        extra_fields: BTreeMap::new(),
        ..src.clone()
    })
}

struct RenderedTxPayload {
    asset_id: AudioAssetId,
    left: Vec<f32>,
    right: Vec<f32>,
    wav_bytes: Vec<u8>,
    sha256_hex: String,
}

impl ShellEngineBridge {
    fn commit_rendered_tx(
        &mut self,
        meta: (&str, NonEmptyString, String),
        mut alloc: IdAllocator,
        payload: RenderedTxPayload,
        build_cmd: impl FnOnce(&mut IdAllocator, AudioAssetId, u64, String) -> Result<Command, String>,
    ) -> Result<u64, String> {
        let (label, name, relative_path) = meta;
        let sr = self.sample_rate;
        let wav = if payload.wav_bytes.is_empty() {
            encode_stereo_f32_wav_bytes(sr, &payload.left, &payload.right)
                .map_err(|e| format!("WAV 编码失败：{e}"))?
        } else {
            payload.wav_bytes
        };
        let sha = if payload.sha256_hex.is_empty() {
            compute_wav_sha256_hex(&wav)
        } else {
            payload.sha256_hex
        };
        let h64 = fnv1a_64(&wav);
        let aid = payload.asset_id;
        let dec = DecodedAudioAsset::from_stereo_samples(
            aid,
            sr.get(),
            2,
            payload.left,
            payload.right,
            h64,
        );
        let frames = dec.frame_count();
        let cmd = build_cmd(&mut alloc, aid, frames, sha.clone())?;
        let asset = AudioAssetRef {
            id: aid,
            name,
            relative_path,
            sample_rate_hz: sr.get(),
            channels: 2,
            frame_count: frames,
            content_fnv1a_64: h64,
            extra_fields: BTreeMap::from([("sha256_hex".into(), json!(sha))]),
        };
        let tx = Transaction {
            id: alloc.allocate_transaction().map_err(err_str)?,
            actor: Actor::Human,
            label: NonEmptyString::new(label).map_err(err_str)?,
            commands: vec![Command::RegisterAudioAsset { asset }, cmd],
        };
        let reg = self.host.registry().clone();
        self.host
            .bus_mut()
            .dispatch(tx, &reg)
            .map_err(|e| bridge_err(BridgeError::Bus(e)))?;
        self.waveform_peaks.insert(aid, dec.peaks.clone());
        self.audio_assets.insert(Arc::new(dec));
        self.audio_asset_raw_bytes.insert(aid, wav);
        self.allocator = alloc;
        self.last_actor = Some(Actor::Human);
        self.sync_after_mutation(true, true).map_err(bridge_err)?;
        Ok(frames)
    }

    pub(crate) fn freeze_track_impl(
        &mut self,
        track_id: TrackId,
    ) -> Result<FreezeTrackUiSnapshot, String> {
        let proj = self.host.bus().snapshot();
        let tr = get_track(&proj, track_id)?;
        if matches!(tr.freeze_state, TrackFreezeState::Frozen(_)) {
            return Err("该音轨已处于冻结状态".into());
        }
        let saving = ((estimate_track_cpu_saving_ratio(tr) * 100.0).round() as u32).min(100) as u8;
        let mut alloc = proj.id_allocator.clone();
        let asset_id = alloc.allocate_audio_asset().map_err(err_str)?;
        let mut cfg = FreezeRenderConfig::new(asset_id);
        cfg.sample_rate = self.sample_rate;
        cfg.seed = DEFAULT_RENDER_SEED;
        cfg.tail_seconds = 2.0;
        cfg.enforce_acoustic_gate = false;
        let out = render_track_freeze(
            &proj,
            track_id,
            &cfg,
            self.host.registry(),
            &self.audio_assets,
        )
        .map_err(freeze_render_err)?;
        let name =
            NonEmptyString::new(format!("{} 冻结缓存", tr.name.as_str())).map_err(err_str)?;
        let path = format!("freeze-track-{}.wav", track_id.get());
        let (sr, rev) = (self.sample_rate.get(), proj.revision.get());
        let tail_frames = out.asset_meta.tail_frames;
        let frames = self.commit_rendered_tx(
            ("冻结音轨", name, path),
            alloc,
            RenderedTxPayload {
                asset_id,
                left: out.left,
                right: out.right,
                wav_bytes: out.wav_bytes,
                sha256_hex: out.asset_meta.sha256_hex,
            },
            |_, aid, frame_count, sha256_hex| {
                let asset_meta = FreezeAssetMeta {
                    asset_id: aid,
                    sha256_hex,
                    sample_rate: sr,
                    channels: 2,
                    frame_count,
                    tail_frames,
                    source_revision: rev,
                };
                Ok(Command::FreezeTrack {
                    track_id,
                    asset_meta,
                })
            },
        )?;
        Ok(FreezeTrackUiSnapshot {
            track_id,
            is_frozen: true,
            frozen_duration_secs: Some((frames as f64 / f64::from(sr)) as f32),
            estimated_cpu_saving_pct: saving,
            freeze_recommended: false,
        })
    }

    pub(crate) fn unfreeze_track_impl(&mut self, track_id: TrackId) -> Result<(), String> {
        let cmd = Command::UnfreezeTrack { track_id };
        self.dispatch_single_command(Actor::Human, "解冻音轨", cmd)
            .map_err(bridge_err)?;
        self.sync_after_mutation(true, true).map_err(bridge_err)
    }

    pub(crate) fn bounce_track_in_place_impl(
        &mut self,
        req: BounceInPlaceUiRequest,
    ) -> Result<TrackId, String> {
        if !req.tail_seconds.is_finite() || !(0.0..=10.0).contains(&req.tail_seconds) {
            return Err("尾音时长必须为 0 至 10 秒之间的有限数值".into());
        }
        let proj = self.host.bus().snapshot();
        let src = get_track(&proj, req.track_id)?.clone();
        if req.replace_in_place && matches!(src.freeze_state, TrackFreezeState::Frozen(_)) {
            return Err("当前音轨已冻结，请先解冻后再执行原地替换".into());
        }
        let mut alloc = proj.id_allocator.clone();
        let asset_id = alloc.allocate_audio_asset().map_err(err_str)?;
        let target_mode = if req.replace_in_place {
            BounceTargetMode::ReplaceClipsInPlace
        } else {
            BounceTargetMode::NewAudioTrackMuteSource
        };
        let options = BounceInPlaceOptions {
            track_id: req.track_id,
            range_ticks: req.range_ticks,
            tail_seconds: req.tail_seconds,
            target_mode,
            normalize_peak_dbfs: None,
        };
        let mut cfg = BounceRenderConfig::new(asset_id);
        cfg.sample_rate = self.sample_rate;
        cfg.seed = DEFAULT_RENDER_SEED;
        cfg.enforce_acoustic_gate = false;
        let out = render_bounce_in_place(
            &proj,
            &options,
            &cfg,
            self.host.registry(),
            &self.audio_assets,
        )
        .map_err(freeze_render_err)?;
        let s_tick = req.range_ticks.map_or(0, |(s, _)| s);
        let name =
            NonEmptyString::new(format!("{} 并轨片段", src.name.as_str())).map_err(err_str)?;
        let sr = self.sample_rate;
        let path = format!(
            "bounce-track-{}-{}.wav",
            req.track_id.get(),
            proj.revision.get()
        );
        let mut target_id = req.track_id;
        self.commit_rendered_tx(
            ("原地并轨", name.clone(), path),
            alloc,
            RenderedTxPayload {
                asset_id,
                left: out.left,
                right: out.right,
                wav_bytes: out.wav_bytes,
                sha256_hex: out.asset_meta.sha256_hex,
            },
            |alloc, aid, frames, _| {
                let id = alloc.allocate_audio_clip().map_err(err_str)?;
                let dur = proj
                    .timebase
                    .sample_to_tick(SampleFrame::new(frames), sr, RoundingMode::Ceil)
                    .map_err(|e| format!("时间换算失败：{e}"))?
                    .get()
                    .max(1);
                let rendered_clip = AudioClip {
                    id,
                    asset_id: aid,
                    name,
                    start: Tick::new(s_tick),
                    duration: TickDuration::new(dur).map_err(err_str)?,
                    source_offset_frames: 0,
                    gain_db: GainDb::new(0.0).map_err(err_str)?,
                    fade_in_ticks: 0,
                    fade_out_ticks: 0,
                    fade_curve: AudioFadeCurve::Linear,
                    muted: false,
                    stretch_mode: Default::default(),
                    stretch_ratio_milli: Default::default(),
                    source_bpm_milli: None,
                    extra_fields: BTreeMap::new(),
                };
                let created_track = if req.replace_in_place {
                    None
                } else {
                    let t = new_bounce_track(alloc, &src)?;
                    target_id = t.id;
                    Some(t)
                };
                Ok(Command::BounceTrackInPlace {
                    options,
                    rendered_clip,
                    created_track,
                })
            },
        )?;
        Ok(target_id)
    }

    pub(crate) fn analyze_track_stem_reports_impl(&self) -> Vec<StemTelemetryReport> {
        let proj = self.host.active_audio_snapshot();
        let (sr, reg) = (self.sample_rate, self.host.registry());
        let end = project_analysis_end_frame(&proj, sr);
        let mut reports = render_and_analyze_project_stems(
            &proj,
            sr,
            DEFAULT_RENDER_SEED,
            SampleFrame::ZERO,
            end,
            reg,
            &self.audio_assets,
        )
        .unwrap_or_else(|_| analyze_project_stems(&proj, &BTreeMap::new(), sr));
        let max_len = usize::try_from(end.get()).unwrap_or(usize::MAX);
        for report in &mut reports {
            if let Some(tr) = proj.tracks.get(&report.track_id)
                && let TrackFreezeState::Frozen(meta) = &tr.freeze_state
                && let Some(asset) = self.audio_assets.get(meta.asset_id)
            {
                let take = asset.left.len().min(asset.right.len()).min(max_len);
                *report = analyze_track_stem(tr, &asset.left[..take], &asset.right[..take], sr);
            }
        }
        reports
    }

    pub(crate) fn analyze_track_stems_recommended_impl(&self) -> Vec<StemTelemetryReport> {
        let mut reports = self.analyze_track_stem_reports_impl();
        sort_stem_freeze_recommendations(&mut reports);
        reports
    }

    pub(crate) fn analyze_track_stems_impl(&self) -> Vec<StemTelemetryUiSummary> {
        self.analyze_track_stem_reports_impl()
            .into_iter()
            .map(|rep| StemTelemetryUiSummary {
                track_id: rep.track_id,
                lufs_integrated: rep.lufs_integrated,
                true_peak_dbtp: rep.true_peak_dbtp,
                active_dsp_nodes: rep.active_dsp_nodes,
            })
            .collect()
    }
}

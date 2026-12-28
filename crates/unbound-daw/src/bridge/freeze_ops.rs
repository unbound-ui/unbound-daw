use std::{collections::BTreeMap, fmt::Display, sync::Arc};

use serde_json::json;
use unbound_daw_core::{
    audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve},
    automation::AutomationTarget,
    autosave::fnv1a_64,
    bundle::sha256_hex,
    bus::{Actor, BusError, Command, Transaction},
    freeze::{BounceInPlaceOptions, BounceTargetMode, FreezeAssetMeta, TrackFreezeState},
    id::{AudioAssetId, IdAllocator, TrackId},
    model::{BusTarget, GainDb, Pan, Project, Track},
    patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode},
    timebase::{RoundingMode, SampleFrame, Tick, TickDuration},
};
use unbound_daw_dsp::{
    DecodedAudioAsset, NODE_KIND_OUTPUT, OfflineRenderer, analyze_stereo_slices_detailed,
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

fn get_track(proj: &Project, tid: TrackId) -> Result<&Track, String> {
    proj.tracks.get(&tid).ok_or_else(|| "目标音轨不存在".into())
}

fn encode_f32_wav(sr: u32, left: &[f32], right: &[f32]) -> Vec<u8> {
    let n = left.len().min(right.len());
    let bytes = (n * 8) as u32;
    let mut out = Vec::with_capacity(44 + n * 8);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&36_u32.saturating_add(bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt \x10\0\0\0\x03\0\x02\0");
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&sr.saturating_mul(8).to_le_bytes());
    out.extend_from_slice(b"\x08\0\x20\0data");
    out.extend_from_slice(&bytes.to_le_bytes());
    for (&l, &r) in left.iter().zip(right.iter()).take(n) {
        out.extend_from_slice(&if l.is_finite() { l } else { 0.0 }.to_le_bytes());
        out.extend_from_slice(&if r.is_finite() { r } else { 0.0 }.to_le_bytes());
    }
    out
}

fn active_dsp_stats(track: &Track) -> (u32, f32) {
    let (mut nodes, mut w) = (0_u32, 0.0_f32);
    for n in track.patch.nodes.values() {
        if !n.bypass && n.kind.as_str() != NODE_KIND_OUTPUT {
            nodes += 1;
            w += match n.kind.as_str().split('.').next() {
                Some("synth" | "drum") => 0.85,
                Some("fx") => 0.65,
                _ => 0.35,
            };
        }
    }
    let ratio = (w / (w + 1.0)).clamp(0.0, 0.95);
    (nodes, if w > 0.0 { ratio } else { 0.0 })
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

fn isolate_track(proj: &Project, tid: TrackId) -> Result<Project, String> {
    let src = get_track(proj, tid)?;
    let mut iso = proj.clone();
    let clean = Track {
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).map_err(err_str)?,
        pan: Pan::new(0.0).map_err(err_str)?,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        ..src.clone()
    };
    iso.tracks = BTreeMap::from([(tid, clean)]);
    iso.buses.clear();
    iso.master_fx = None;
    let keep = |t: &AutomationTarget| matches!(t, AutomationTarget::TrackNodeParam { track_id, .. } if *track_id == tid);
    iso.automation_lanes.retain(|_, l| keep(&l.target));
    iso.modulation_routes.retain(|_, r| keep(&r.target));
    Ok(iso)
}

fn trim_tail(left: &mut Vec<f32>, right: &mut Vec<f32>, base: usize) -> u64 {
    let total = left.len().min(right.len());
    if total <= base {
        return 0;
    }
    let (mut quiet, mut cut) = (0_usize, total);
    for i in base..total {
        quiet = if left[i].abs().max(right[i].abs()) <= 1e-5 {
            quiet + 1
        } else {
            0
        };
        if quiet >= 2048 {
            cut = i + 1 - 2048;
            break;
        }
    }
    let len = cut.clamp(base, total);
    left.truncate(len);
    right.truncate(len);
    let tail = len.saturating_sub(base);
    let fade = 64_usize.min(tail);
    for s in 0..fade {
        let g = if fade <= 1 {
            0.0
        } else {
            (fade - 1 - s) as f32 / (fade - 1) as f32
        };
        left[len - fade + s] *= g;
        right[len - fade + s] *= g;
    }
    tail as u64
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

impl ShellEngineBridge {
    fn render_pre_fader(
        &self,
        proj: &Project,
        tid: TrackId,
        range: Option<(u64, u64)>,
        tail_secs: f32,
    ) -> Result<(Vec<f32>, Vec<f32>, u64, u64), String> {
        if !tail_secs.is_finite() || !(0.0..=10.0).contains(&tail_secs) {
            return Err("尾音时长必须为 0 至 10 秒之间的有限数值".into());
        }
        let tr = get_track(proj, tid)?;
        let (s_tick, e_tick) = match range {
            Some((s, e)) if e > s => (s, e),
            Some(_) => return Err("并轨区间结束位置必须大于起始位置".into()),
            None => (0, content_end_tick(proj, tr)),
        };
        let (sr, tb) = (self.sample_rate, &proj.timebase);
        let to_s = |t, m| {
            tb.tick_to_sample(Tick::new(t), sr, m)
                .map_err(|e| format!("时间换算失败：{e}"))
        };
        let (s_f, e_f) = (
            to_s(s_tick, RoundingMode::Floor)?,
            to_s(e_tick, RoundingMode::Ceil)?,
        );
        let c_end = SampleFrame::new(e_f.get().max(s_f.get() + 1));
        let max_tail = (f64::from(tail_secs) * f64::from(sr.get())).ceil() as u64;
        let end = SampleFrame::new(c_end.get().saturating_add(max_tail));
        let iso = Arc::new(isolate_track(proj, tid)?);
        let reg = self.host.registry();
        let mut r = OfflineRenderer::render_buffer_with_assets(
            &iso,
            sr,
            DEFAULT_RENDER_SEED,
            s_f,
            end,
            reg,
            &self.audio_assets,
        )
        .map_err(|e| format!("离轨渲染失败：{e}"))?;
        let tail = trim_tail(
            &mut r.left,
            &mut r.right,
            (c_end.get() - s_f.get()) as usize,
        );
        Ok((r.left, r.right, tail, s_tick))
    }

    fn commit_rendered_tx(
        &mut self,
        meta: (&str, NonEmptyString, String),
        mut alloc: IdAllocator,
        samples: (Vec<f32>, Vec<f32>),
        build_cmd: impl FnOnce(&mut IdAllocator, AudioAssetId, u64, String) -> Result<Command, String>,
    ) -> Result<u64, String> {
        let (label, name, relative_path) = meta;
        let sr = self.sample_rate.get();
        let aid = alloc.allocate_audio_asset().map_err(err_str)?;
        let wav = encode_f32_wav(sr, &samples.0, &samples.1);
        let (sha, h64) = (sha256_hex(&wav), fnv1a_64(&wav));
        let dec = DecodedAudioAsset::from_stereo_samples(aid, sr, 2, samples.0, samples.1, h64);
        let frames = dec.frame_count();
        let cmd = build_cmd(&mut alloc, aid, frames, sha.clone())?;
        let asset = AudioAssetRef {
            id: aid,
            name,
            relative_path,
            sample_rate_hz: sr,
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
        let saving = ((active_dsp_stats(tr).1 * 100.0).round() as u32).min(100) as u8;
        let (left, right, tail_frames, _) = self.render_pre_fader(&proj, track_id, None, 2.0)?;
        let name =
            NonEmptyString::new(format!("{} 冻结缓存", tr.name.as_str())).map_err(err_str)?;
        let path = format!("freeze-track-{}.wav", track_id.get());
        let (sr, rev) = (self.sample_rate.get(), proj.revision.get());
        let frames = self.commit_rendered_tx(
            ("冻结音轨", name, path),
            proj.id_allocator.clone(),
            (left, right),
            |_, asset_id, frame_count, sha256_hex| {
                let asset_meta = FreezeAssetMeta {
                    asset_id,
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
        let proj = self.host.bus().snapshot();
        let src = get_track(&proj, req.track_id)?.clone();
        if req.replace_in_place && matches!(src.freeze_state, TrackFreezeState::Frozen(_)) {
            return Err("当前音轨已冻结，请先解冻后再执行原地替换".into());
        }
        let (left, right, _, s_tick) =
            self.render_pre_fader(&proj, req.track_id, req.range_ticks, req.tail_seconds)?;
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
            proj.id_allocator.clone(),
            (left, right),
            |alloc, asset_id, frames, _| {
                let id = alloc.allocate_audio_clip().map_err(err_str)?;
                let dur = proj
                    .timebase
                    .sample_to_tick(SampleFrame::new(frames), sr, RoundingMode::Ceil)
                    .map_err(|e| format!("时间换算失败：{e}"))?
                    .get()
                    .max(1);
                let rendered_clip = AudioClip {
                    id,
                    asset_id,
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
                let (target_mode, created_track) = if req.replace_in_place {
                    (BounceTargetMode::ReplaceClipsInPlace, None)
                } else {
                    let t = new_bounce_track(alloc, &src)?;
                    target_id = t.id;
                    (BounceTargetMode::NewAudioTrackMuteSource, Some(t))
                };
                let options = BounceInPlaceOptions {
                    track_id: req.track_id,
                    range_ticks: req.range_ticks,
                    tail_seconds: req.tail_seconds,
                    target_mode,
                    normalize_peak_dbfs: None,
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

    pub(crate) fn analyze_track_stems_impl(&self) -> Vec<StemTelemetryUiSummary> {
        let proj = self.host.active_audio_snapshot();
        let (sr, reg) = (self.sample_rate, self.host.registry());
        let max_f = (f64::from(sr.get()) * 8.0).round().max(1.0) as u64;
        let empty = || analyze_stereo_slices_detailed(&[], &[], sr);
        let mut out = Vec::with_capacity(proj.tracks.len());
        for tr in proj.tracks.values() {
            let (nodes, rep) = if let TrackFreezeState::Frozen(m) = &tr.freeze_state {
                let r = self.audio_assets.get(m.asset_id).map_or_else(empty, |a| {
                    analyze_stereo_slices_detailed(&a.left, &a.right, sr)
                });
                (0_u32, r)
            } else {
                let t = Tick::new(content_end_tick(&proj, tr));
                let end = SampleFrame::new(
                    proj.timebase
                        .tick_to_sample(t, sr, RoundingMode::Ceil)
                        .map_or(max_f, |s| s.get().clamp(1, max_f)),
                );
                let r = isolate_track(&proj, tr.id)
                    .ok()
                    .and_then(|iso| {
                        OfflineRenderer::render_buffer_detailed_with_assets(
                            &Arc::new(iso),
                            sr,
                            DEFAULT_RENDER_SEED,
                            SampleFrame::ZERO,
                            end,
                            reg,
                            &self.audio_assets,
                        )
                        .ok()
                    })
                    .map_or_else(empty, |b| b.report);
                (active_dsp_stats(tr).0, r)
            };
            out.push(StemTelemetryUiSummary {
                track_id: tr.id,
                lufs_integrated: rep.integrated_lufs as f32,
                true_peak_dbtp: rep.true_peak_dbtp as f32,
                active_dsp_nodes: nodes,
            });
        }
        out
    }
}

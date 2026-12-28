use std::sync::Arc;

use unbound_daw_core::audio_elastic::{ClipElasticState, ProjectAudioElasticState};
use unbound_daw_core::freeze::{FreezeAssetMeta, TrackFreezeState};
use unbound_daw_core::model::Track;
use unbound_daw_core::tempo_map::AudioStretchMode;
use unbound_daw_core::timebase::{RoundingMode, SampleRate, Tick, TimebaseError};

use crate::DspError;
use crate::audio_clip::{AudioAssetStore, CompiledAudioClip, resample_stereo_sinc};
use crate::nodes::db_to_linear;
use crate::stretch::{
    DEFAULT_LOG_STEEPNESS, ElasticStretchConfig, FadeCurveKind, FadeShapeConfig, MAX_LOG_STEEPNESS,
    MIN_LOG_STEEPNESS, TransientMarker as StretchTransientMarker, WarpMap,
    WarpMarker as StretchWarpMarker, apply_fade_envelope_in_place, render_elastic_offline,
};
use crate::tempo::TempoIntegrator;
use crate::time_stretch::{resolve_clip_stretch_ratio, stretch_stereo_with_mode};

use super::compiler::ResampledStereoCache;
use super::runtime::CompiledFrozenBuffer;

pub(super) fn compile_track_frozen_buffer(
    track: &Track,
    sample_rate: SampleRate,
    assets: &AudioAssetStore,
    resampled_cache: &mut ResampledStereoCache,
) -> Option<CompiledFrozenBuffer> {
    let TrackFreezeState::Frozen(meta) = &track.freeze_state else {
        return None;
    };
    if !FreezeAssetMeta::is_valid_sha256_hex(&meta.sha256_hex)
        || meta.sample_rate == 0
        || meta.channels == 0
        || meta.frame_count == 0
        || meta.tail_frames > meta.frame_count
    {
        return None;
    }
    let decoded = assets.get(meta.asset_id)?;
    let decoded_frames = decoded.frame_count();
    if decoded_frames == 0
        || decoded.sample_rate_hz != meta.sample_rate
        || decoded.original_channels != meta.channels
        || decoded_frames != meta.frame_count
    {
        return None;
    }

    if decoded.sample_rate_hz == sample_rate.get() {
        return Some(CompiledFrozenBuffer {
            asset_id: meta.asset_id,
            frame_count: decoded_frames,
            left: Arc::clone(&decoded.left),
            right: Arc::clone(&decoded.right),
        });
    }

    let (left, right) = if let Some(cached) = resampled_cache.get(&meta.asset_id) {
        (Arc::clone(&cached.0), Arc::clone(&cached.1))
    } else {
        let (l_vec, r_vec) = resample_stereo_sinc(
            &decoded.left,
            &decoded.right,
            decoded.sample_rate_hz,
            sample_rate.get(),
        );
        let pair: (Arc<[f32]>, Arc<[f32]>) = (Arc::from(l_vec), Arc::from(r_vec));
        resampled_cache.insert(meta.asset_id, (Arc::clone(&pair.0), Arc::clone(&pair.1)));
        pair
    };
    let frame_count = left.len().min(right.len()) as u64;
    if frame_count == 0 {
        return None;
    }
    Some(CompiledFrozenBuffer {
        asset_id: meta.asset_id,
        frame_count,
        left,
        right,
    })
}

pub(super) fn compile_track_audio_clips(
    track: &Track,
    tempo: &TempoIntegrator,
    sample_rate: SampleRate,
    assets: &AudioAssetStore,
    resampled_cache: &mut ResampledStereoCache,
    elastic_state: &ProjectAudioElasticState,
) -> Result<Vec<CompiledAudioClip>, DspError> {
    let mut audio_clips = Vec::new();
    for clip in track.audio_clips.values() {
        if clip.muted {
            continue;
        }
        let Some(decoded) = assets.get(clip.asset_id) else {
            continue;
        };
        let end_tick = clip
            .start
            .checked_add(clip.duration)
            .ok_or(TimebaseError::Overflow)?;
        let start_frame = tempo
            .tick_to_sample(clip.start, RoundingMode::Nearest)?
            .get();
        let raw_end_frame = tempo.tick_to_sample(end_tick, RoundingMode::Nearest)?.get();
        let end_frame = raw_end_frame.max(start_frame.saturating_add(1));
        let clip_frames = end_frame - start_frame;

        let (base_left, base_right, base_offset_frames) = if decoded.sample_rate_hz
            == sample_rate.get()
        {
            (
                Arc::clone(&decoded.left),
                Arc::clone(&decoded.right),
                clip.source_offset_frames,
            )
        } else {
            let (rl, rr) = if let Some(cached) = resampled_cache.get(&clip.asset_id) {
                (Arc::clone(&cached.0), Arc::clone(&cached.1))
            } else {
                let (l_vec, r_vec) = resample_stereo_sinc(
                    &decoded.left,
                    &decoded.right,
                    decoded.sample_rate_hz,
                    sample_rate.get(),
                );
                let pair: (Arc<[f32]>, Arc<[f32]>) = (Arc::from(l_vec), Arc::from(r_vec));
                resampled_cache.insert(clip.asset_id, (Arc::clone(&pair.0), Arc::clone(&pair.1)));
                pair
            };
            let scaled_offset = ((u128::from(clip.source_offset_frames)
                * u128::from(sample_rate.get())
                + (u128::from(decoded.sample_rate_hz) / 2))
                / u128::from(decoded.sample_rate_hz)) as u64;
            (rl, rr, scaled_offset)
        };

        let clip_elastic = elastic_state.clip_states.get(&clip.id);
        let mut elastic_fade_applied = false;
        let (left, right, source_offset_frames) = if let Some(elastic) = clip_elastic
            && (!elastic.warp_markers.is_empty() || elastic.fade_envelope.is_some())
        {
            compile_elastic_clip_buffers(
                clip,
                elastic,
                &base_left,
                &base_right,
                base_offset_frames,
                start_frame,
                end_frame,
                clip_frames,
                tempo,
                sample_rate,
                &mut elastic_fade_applied,
            )?
        } else {
            match clip.stretch_mode {
                AudioStretchMode::Off => (base_left, base_right, base_offset_frames),
                AudioStretchMode::Wsola | AudioStretchMode::TransientPhaseVocoder => {
                    let src_len = base_left.len().min(base_right.len());
                    let start_idx = (base_offset_frames as usize).min(src_len);
                    let target_bpm = tempo.bpm_at_tick(clip.start);
                    let ratio = resolve_clip_stretch_ratio(clip, target_bpm);
                    let (sl, sr) = stretch_stereo_with_mode(
                        clip.stretch_mode,
                        &base_left[start_idx..src_len],
                        &base_right[start_idx..src_len],
                        sample_rate.get(),
                        ratio,
                    );
                    (Arc::from(sl), Arc::from(sr), 0)
                }
            }
        };

        let (fade_in_frames, fade_out_frames) = if elastic_fade_applied {
            (0, 0)
        } else {
            let fi = if clip.fade_in_ticks == 0 {
                0
            } else {
                let fi_tick = Tick::new(clip.start.get().saturating_add(clip.fade_in_ticks));
                let fi_frame = tempo.tick_to_sample(fi_tick, RoundingMode::Nearest)?.get();
                fi_frame.saturating_sub(start_frame).min(clip_frames)
            };
            let fo = if clip.fade_out_ticks == 0 {
                0
            } else {
                let fo_tick = Tick::new(end_tick.get().saturating_sub(clip.fade_out_ticks));
                let fo_frame = tempo.tick_to_sample(fo_tick, RoundingMode::Nearest)?.get();
                end_frame
                    .saturating_sub(fo_frame)
                    .min(clip_frames.saturating_sub(fi))
            };
            (fi, fo)
        };

        audio_clips.push(CompiledAudioClip {
            clip_id: clip.id,
            start_frame,
            end_frame,
            source_offset_frames,
            gain_linear: db_to_linear(clip.gain_db.get()),
            fade_in_frames,
            fade_out_frames,
            fade_curve: clip.fade_curve,
            left,
            right,
        });
    }
    audio_clips.sort_by_key(|c| (c.start_frame, c.clip_id.get()));
    Ok(audio_clips)
}

type CompiledElasticClipBuffer = (Arc<[f32]>, Arc<[f32]>, u64);

#[allow(clippy::too_many_arguments)]
fn compile_elastic_clip_buffers(
    clip: &unbound_daw_core::audio_clip::AudioClip,
    elastic: &ClipElasticState,
    base_left: &Arc<[f32]>,
    base_right: &Arc<[f32]>,
    base_offset_frames: u64,
    start_frame: u64,
    end_frame: u64,
    clip_frames: u64,
    tempo: &TempoIntegrator,
    sample_rate: SampleRate,
    elastic_fade_applied: &mut bool,
) -> Result<CompiledElasticClipBuffer, DspError> {
    let src_len = base_left.len().min(base_right.len());
    let start_idx = (base_offset_frames as usize).min(src_len);
    let src_l = &base_left[start_idx..src_len];
    let src_r = &base_right[start_idx..src_len];
    let avail_len = src_l.len();

    let end_tick = clip
        .start
        .checked_add(clip.duration)
        .ok_or(TimebaseError::Overflow)?;
    let fade_cfg = if let Some(env) = &elastic.fade_envelope {
        let fi = if env.fade_in_ticks == 0 {
            0usize
        } else {
            let fi_tick = Tick::new(clip.start.get().saturating_add(env.fade_in_ticks));
            let fi_frame = tempo.tick_to_sample(fi_tick, RoundingMode::Nearest)?.get();
            fi_frame.saturating_sub(start_frame).min(clip_frames) as usize
        };
        let fo = if env.fade_out_ticks == 0 {
            0usize
        } else {
            let fo_tick = Tick::new(end_tick.get().saturating_sub(env.fade_out_ticks));
            let fo_frame = tempo.tick_to_sample(fo_tick, RoundingMode::Nearest)?.get();
            end_frame
                .saturating_sub(fo_frame)
                .min(clip_frames.saturating_sub(fi as u64)) as usize
        };
        let avg_curv = 0.5 * (env.fade_in_curvature.get() + env.fade_out_curvature.get());
        let steepness =
            (DEFAULT_LOG_STEEPNESS * (1.0 + avg_curv)).clamp(MIN_LOG_STEEPNESS, MAX_LOG_STEEPNESS);
        Some(FadeShapeConfig {
            fade_in_frames: fi,
            fade_out_frames: fo,
            in_curve: FadeCurveKind::from(env.fade_in_curve),
            out_curve: FadeCurveKind::from(env.fade_out_curve),
            log_steepness: steepness,
        })
    } else {
        None
    };

    if avail_len == 0 {
        return Ok((
            Arc::clone(base_left),
            Arc::clone(base_right),
            base_offset_frames,
        ));
    }

    if !elastic.warp_markers.is_empty() {
        let mut warp_markers = Vec::with_capacity(elastic.warp_markers.len() + 2);
        warp_markers.push(StretchWarpMarker {
            source_frame: 0.0,
            target_frame: 0.0,
        });
        let mut prev_s = 0.0_f64;
        let mut prev_t = 0.0_f64;
        for m in &elastic.warp_markers {
            let rel_s = m.source_frame.saturating_sub(base_offset_frames) as f64;
            let rel_t = m.target_frame as f64;
            if rel_s > prev_s && rel_s <= avail_len as f64 && rel_t > prev_t {
                let seg_ratio = (rel_t - prev_t) / (rel_s - prev_s);
                if (0.25..=4.0).contains(&seg_ratio) {
                    warp_markers.push(StretchWarpMarker {
                        source_frame: rel_s,
                        target_frame: rel_t,
                    });
                    prev_s = rel_s;
                    prev_t = rel_t;
                }
            }
        }
        let warp_map = if warp_markers.len() >= 2 {
            WarpMap::from_markers(avail_len, warp_markers).or_else(|_| {
                let target_bpm = tempo.bpm_at_tick(clip.start);
                let ratio = resolve_clip_stretch_ratio(clip, target_bpm).clamp(0.25, 4.0);
                WarpMap::from_uniform_ratio(avail_len, ratio)
            })
        } else {
            let target_bpm = tempo.bpm_at_tick(clip.start);
            let ratio = resolve_clip_stretch_ratio(clip, target_bpm).clamp(0.25, 4.0);
            WarpMap::from_uniform_ratio(avail_len, ratio)
        };

        if let Ok(warp_map) = warp_map
            && let Ok(mut cfg) = ElasticStretchConfig::new(sample_rate.get())
        {
            cfg.fade_config = fade_cfg;
            let transients: Vec<StretchTransientMarker> = elastic
                .transients
                .iter()
                .filter_map(|t| {
                    let rel = t.source_frame.checked_sub(base_offset_frames)? as usize;
                    if rel < avail_len {
                        Some(StretchTransientMarker {
                            sample_frame: rel,
                            strength: t.confidence.get(),
                            hf_flux: t.confidence.get(),
                        })
                    } else {
                        None
                    }
                })
                .collect();
            if let Ok((sl, sr)) = render_elastic_offline(src_l, src_r, cfg, warp_map, &transients) {
                if fade_cfg.is_some() {
                    *elastic_fade_applied = true;
                }
                return Ok((Arc::from(sl), Arc::from(sr), 0));
            }
        }
    }

    if let Some(fade) = fade_cfg {
        let mut out_l = src_l.to_vec();
        let mut out_r = src_r.to_vec();
        let total = (clip_frames as usize).min(avail_len);
        apply_fade_envelope_in_place(&mut out_l, &mut out_r, 0, total, &fade);
        *elastic_fade_applied = true;
        return Ok((Arc::from(out_l), Arc::from(out_r), 0));
    }

    Ok((
        Arc::clone(base_left),
        Arc::clone(base_right),
        base_offset_frames,
    ))
}

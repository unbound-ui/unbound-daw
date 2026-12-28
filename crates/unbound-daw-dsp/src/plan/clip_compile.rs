use std::sync::Arc;

use unbound_daw_core::freeze::{FreezeAssetMeta, TrackFreezeState};
use unbound_daw_core::model::Track;
use unbound_daw_core::tempo_map::AudioStretchMode;
use unbound_daw_core::timebase::{RoundingMode, SampleRate, Tick, TimebaseError};

use crate::DspError;
use crate::audio_clip::{AudioAssetStore, CompiledAudioClip, resample_stereo_sinc};
use crate::nodes::db_to_linear;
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

        let (left, right, source_offset_frames) = match clip.stretch_mode {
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
        };

        let fade_in_frames = if clip.fade_in_ticks == 0 {
            0
        } else {
            let fi_tick = Tick::new(clip.start.get().saturating_add(clip.fade_in_ticks));
            let fi_frame = tempo.tick_to_sample(fi_tick, RoundingMode::Nearest)?.get();
            fi_frame.saturating_sub(start_frame).min(clip_frames)
        };
        let fade_out_frames = if clip.fade_out_ticks == 0 {
            0
        } else {
            let fo_tick = Tick::new(end_tick.get().saturating_sub(clip.fade_out_ticks));
            let fo_frame = tempo.tick_to_sample(fo_tick, RoundingMode::Nearest)?.get();
            end_frame
                .saturating_sub(fo_frame)
                .min(clip_frames.saturating_sub(fade_in_frames))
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

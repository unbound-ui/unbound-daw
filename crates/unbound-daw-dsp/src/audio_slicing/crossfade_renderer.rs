use unbound_daw_core::audio_clip::{
    MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};
use unbound_daw_core::audio_slicing::{
    AutoCrossfadeConfig, AutoCrossfadeCurve, SliceMarker, SlicedAudioRegion,
    validate_auto_crossfade_config,
};

use crate::stretch::{
    CrossfadeConfig, FadeCurveKind, FadeShapeConfig, evaluate_clip_envelope, render_crossfade_block,
};

use super::slicer::{AudioSlicingDspError, validate_stereo_and_rate};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlicePlaybackSegment {
    pub src_start: usize,
    pub src_end: usize,
    pub timeline_start: usize,
    pub overlap_with_prev: usize,
    pub fade_in_frames: usize,
    pub fade_out_frames: usize,
}

impl SlicePlaybackSegment {
    pub const fn frame_len(&self) -> usize {
        self.src_end.saturating_sub(self.src_start)
    }

    pub const fn timeline_end(&self) -> usize {
        self.timeline_start.saturating_add(self.frame_len())
    }
}

#[derive(Debug, Clone)]
pub struct CompiledSliceSequence {
    segments: Vec<SlicePlaybackSegment>,
    total_frames: usize,
    crossfade: CrossfadeConfig,
}

impl CompiledSliceSequence {
    pub fn from_markers(
        markers: &[SliceMarker],
        total_source_frames: usize,
        sample_rate_hz: u32,
        config: &AutoCrossfadeConfig,
    ) -> Result<Self, AudioSlicingDspError> {
        if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
            .contains(&sample_rate_hz)
        {
            return Err(AudioSlicingDspError::InvalidSampleRate { sample_rate_hz });
        }
        validate_auto_crossfade_config(config)?;

        let overlap_frames = ((config.overlap_ms / 1_000.0) * f64::from(sample_rate_hz))
            .round()
            .max(0.0) as usize;
        let curve = map_curve(config.curve);
        let crossfade = CrossfadeConfig::with_default_steepness(overlap_frames, curve);

        let mut segments: Vec<SlicePlaybackSegment> = Vec::with_capacity(markers.len());
        let mut cursor = 0_usize;

        for (idx, marker) in markers.iter().enumerate() {
            let src_start = marker.start_frame as usize;
            let src_end = marker.end_frame as usize;
            if src_start >= src_end || src_end > total_source_frames {
                return Err(AudioSlicingDspError::SliceOutOfBounds {
                    start_frame: src_start,
                    end_frame: src_end,
                    total_frames: total_source_frames,
                });
            }
            let cur_len = src_end - src_start;
            let overlap_with_prev = if let Some(prev) = segments.last() {
                let prev_len = prev.frame_len();
                overlap_frames.min(prev_len / 2).min(cur_len / 2)
            } else {
                0
            };
            let timeline_start = cursor.saturating_sub(overlap_with_prev);
            let outer_fade = overlap_frames.min(cur_len / 2);
            let fade_in_frames = if idx == 0 { outer_fade } else { 0 };
            let fade_out_frames = if idx + 1 == markers.len() {
                outer_fade
            } else {
                0
            };

            segments.push(SlicePlaybackSegment {
                src_start,
                src_end,
                timeline_start,
                overlap_with_prev,
                fade_in_frames,
                fade_out_frames,
            });
            cursor = timeline_start.saturating_add(cur_len);
        }

        Ok(Self {
            segments,
            total_frames: cursor,
            crossfade,
        })
    }

    pub fn from_regions_concatenated(
        regions: &[SlicedAudioRegion],
        total_source_frames: usize,
        overlap_frames: usize,
        curve: FadeCurveKind,
    ) -> Result<Self, AudioSlicingDspError> {
        let crossfade = CrossfadeConfig::with_default_steepness(overlap_frames, curve);
        let mut segments: Vec<SlicePlaybackSegment> = Vec::with_capacity(regions.len());
        let mut cursor = 0_usize;

        for (idx, region) in regions.iter().enumerate() {
            let src_start = region.start_frame as usize;
            let src_end = region.end_frame as usize;
            if src_start >= src_end || src_end > total_source_frames {
                return Err(AudioSlicingDspError::SliceOutOfBounds {
                    start_frame: src_start,
                    end_frame: src_end,
                    total_frames: total_source_frames,
                });
            }
            let cur_len = src_end - src_start;
            let overlap_with_prev = if let Some(prev) = segments.last() {
                let prev_len = prev.frame_len();
                overlap_frames.min(prev_len / 2).min(cur_len / 2)
            } else {
                0
            };
            let timeline_start = cursor.saturating_sub(overlap_with_prev);
            let fade_in_frames = if idx == 0 {
                (region.fade_in_frames as usize).min(cur_len / 2)
            } else {
                0
            };
            let fade_out_frames = if idx + 1 == regions.len() {
                (region.fade_out_frames as usize).min(cur_len / 2)
            } else {
                0
            };

            segments.push(SlicePlaybackSegment {
                src_start,
                src_end,
                timeline_start,
                overlap_with_prev,
                fade_in_frames,
                fade_out_frames,
            });
            cursor = timeline_start.saturating_add(cur_len);
        }

        Ok(Self {
            segments,
            total_frames: cursor,
            crossfade,
        })
    }

    pub const fn total_frames(&self) -> usize {
        self.total_frames
    }

    pub fn segments(&self) -> &[SlicePlaybackSegment] {
        &self.segments
    }

    pub fn render_block(
        &self,
        src_l: &[f32],
        src_r: &[f32],
        timeline_offset: usize,
        dst_l: &mut [f32],
        dst_r: &mut [f32],
    ) -> usize {
        let block_len = dst_l.len().min(dst_r.len());
        if block_len == 0 {
            return 0;
        }
        let src_len = src_l.len().min(src_r.len());
        dst_l[..block_len].fill(0.0);
        dst_r[..block_len].fill(0.0);

        if timeline_offset >= self.total_frames || self.segments.is_empty() {
            return block_len;
        }

        let block_start = timeline_offset;
        let block_end = block_start.saturating_add(block_len);

        for (idx, seg) in self.segments.iter().enumerate() {
            let seg_len = seg.frame_len();
            if seg_len == 0 || seg.src_end > src_len {
                continue;
            }
            let seg_start = seg.timeline_start;
            let seg_end = seg.timeline_end();
            if seg_end <= block_start {
                continue;
            }
            if seg_start >= block_end {
                break;
            }

            if seg.overlap_with_prev > 0 && idx > 0 {
                let prev = &self.segments[idx - 1];
                if prev.src_end <= src_len {
                    let ov_start = seg_start;
                    let ov_end = ov_start.saturating_add(seg.overlap_with_prev);
                    let lo = ov_start.max(block_start);
                    let hi = ov_end.min(block_end);
                    if lo < hi {
                        let count = hi - lo;
                        let ov_offset = lo - ov_start;
                        let prev_src_lo = prev.src_start + (lo - prev.timeline_start);
                        let cur_src_lo = seg.src_start + (lo - seg_start);
                        let dst_lo = lo - block_start;
                        let effective_cfg = CrossfadeConfig {
                            overlap_frames: seg.overlap_with_prev,
                            curve: self.crossfade.curve,
                            log_steepness: self.crossfade.log_steepness,
                        };
                        render_crossfade_block(
                            &src_l[prev_src_lo..prev_src_lo + count],
                            &src_r[prev_src_lo..prev_src_lo + count],
                            &src_l[cur_src_lo..cur_src_lo + count],
                            &src_r[cur_src_lo..cur_src_lo + count],
                            ov_offset,
                            &effective_cfg,
                            &mut dst_l[dst_lo..dst_lo + count],
                            &mut dst_r[dst_lo..dst_lo + count],
                        );
                    }
                }
            }

            let next_overlap = self
                .segments
                .get(idx + 1)
                .map_or(0, |next| next.overlap_with_prev);
            let body_start = seg_start.saturating_add(seg.overlap_with_prev);
            let body_end = seg_end.saturating_sub(next_overlap);
            let lo = body_start.max(block_start);
            let hi = body_end.min(block_end);
            if lo < hi {
                let fade_cfg = FadeShapeConfig::symmetric(
                    seg.fade_in_frames,
                    seg.fade_out_frames,
                    self.crossfade.curve,
                );
                for timeline_pos in lo..hi {
                    let local = timeline_pos - seg_start;
                    let src_idx = seg.src_start + local;
                    let dst_idx = timeline_pos - block_start;
                    let gain = evaluate_clip_envelope(local, seg_len, &fade_cfg);
                    dst_l[dst_idx] = (sanitize(src_l[src_idx]) * gain) as f32;
                    dst_r[dst_idx] = (sanitize(src_r[src_idx]) * gain) as f32;
                }
            }
        }

        block_len
    }

    pub fn render_offline(
        &self,
        src_l: &[f32],
        src_r: &[f32],
    ) -> Result<(Vec<f32>, Vec<f32>), AudioSlicingDspError> {
        if src_l.len() != src_r.len() {
            return Err(AudioSlicingDspError::ChannelLengthMismatch {
                left_len: src_l.len(),
                right_len: src_r.len(),
            });
        }
        let mut out_l = vec![0.0_f32; self.total_frames];
        let mut out_r = vec![0.0_f32; self.total_frames];
        if self.total_frames > 0 {
            self.render_block(src_l, src_r, 0, &mut out_l, &mut out_r);
        }
        Ok((out_l, out_r))
    }
}

pub fn render_strip_silence_regions_block(
    src_l: &[f32],
    src_r: &[f32],
    regions: &[SlicedAudioRegion],
    block_start_frame: usize,
    curve: FadeCurveKind,
    dst_l: &mut [f32],
    dst_r: &mut [f32],
) -> usize {
    let block_len = dst_l.len().min(dst_r.len());
    if block_len == 0 {
        return 0;
    }
    let src_len = src_l.len().min(src_r.len());
    dst_l[..block_len].fill(0.0);
    dst_r[..block_len].fill(0.0);

    let block_end = block_start_frame.saturating_add(block_len);

    for region in regions {
        let r_start = region.start_frame as usize;
        let r_end = (region.end_frame as usize).min(src_len);
        if r_start >= r_end {
            continue;
        }
        if r_end <= block_start_frame {
            continue;
        }
        if r_start >= block_end {
            break;
        }

        let lo = r_start.max(block_start_frame);
        let hi = r_end.min(block_end);
        let span = r_end - r_start;
        let fade_cfg = FadeShapeConfig::symmetric(
            region.fade_in_frames as usize,
            region.fade_out_frames as usize,
            curve,
        );

        for frame in lo..hi {
            let local = frame - r_start;
            let dst_idx = frame - block_start_frame;
            let gain = evaluate_clip_envelope(local, span, &fade_cfg);
            dst_l[dst_idx] = (sanitize(src_l[frame]) * gain) as f32;
            dst_r[dst_idx] = (sanitize(src_r[frame]) * gain) as f32;
        }
    }

    block_len
}

pub fn render_strip_silence_regions_offline(
    src_l: &[f32],
    src_r: &[f32],
    sample_rate_hz: u32,
    regions: &[SlicedAudioRegion],
    curve: FadeCurveKind,
) -> Result<(Vec<f32>, Vec<f32>), AudioSlicingDspError> {
    validate_stereo_and_rate(src_l, src_r, sample_rate_hz)?;
    let len = src_l.len();
    let mut out_l = vec![0.0_f32; len];
    let mut out_r = vec![0.0_f32; len];
    if len > 0 {
        render_strip_silence_regions_block(src_l, src_r, regions, 0, curve, &mut out_l, &mut out_r);
    }
    Ok((out_l, out_r))
}

const fn map_curve(curve: AutoCrossfadeCurve) -> FadeCurveKind {
    match curve {
        AutoCrossfadeCurve::Linear => FadeCurveKind::Linear,
        AutoCrossfadeCurve::EqualPower => FadeCurveKind::EqualPower,
        AutoCrossfadeCurve::Logarithmic => FadeCurveKind::Logarithmic,
    }
}

fn sanitize(sample: f32) -> f64 {
    let v = f64::from(sample);
    if v.is_finite() { v } else { 0.0 }
}

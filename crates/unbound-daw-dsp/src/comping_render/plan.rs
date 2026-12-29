use std::sync::Arc;

use thiserror::Error;
use unbound_daw_core::comping::{TakeLaneGroup, TakeLaneId};
use unbound_daw_core::timebase::PPQ;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum CompingRenderError {
    #[error("invalid sample rate {0} Hz; must be greater than zero")]
    InvalidSampleRate(u32),
    #[error("invalid bpm_milli {0}; must be greater than zero")]
    InvalidBpmMilli(u32),
    #[error("take source {0:?} has mismatched left/right channel lengths")]
    MismatchedChannelLengths(TakeLaneId),
    #[error("missing audio source for take {0:?}")]
    MissingTakeSource(TakeLaneId),
    #[error("empty comp plan: group has zero frame duration")]
    ZeroDuration,
}

#[derive(Debug, Clone)]
pub struct TakeAudioSource {
    pub take_id: TakeLaneId,
    pub left: Arc<[f32]>,
    pub right: Arc<[f32]>,
    pub source_offset_frames: usize,
}

impl TakeAudioSource {
    pub fn from_stereo(
        take_id: TakeLaneId,
        left: Arc<[f32]>,
        right: Arc<[f32]>,
        source_offset_frames: usize,
    ) -> Result<Self, CompingRenderError> {
        if left.len() != right.len() {
            return Err(CompingRenderError::MismatchedChannelLengths(take_id));
        }
        Ok(Self {
            take_id,
            left,
            right,
            source_offset_frames,
        })
    }

    #[inline]
    pub fn sample_at(&self, group_frame: usize) -> (f32, f32) {
        let idx = self.source_offset_frames.saturating_add(group_frame);
        let l = self.left.get(idx).copied().unwrap_or(0.0);
        let r = self.right.get(idx).copied().unwrap_or(0.0);
        (l, r)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompiledCompRegion {
    pub source_index: usize,
    pub start_frame: usize,
    pub end_frame: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompiledCompSeam {
    pub from_source_index: usize,
    pub to_source_index: usize,
    pub seam_frame: usize,
    pub start_frame: usize,
    pub end_frame: usize,
}

#[derive(Debug, Clone)]
pub struct CompiledCompPlan {
    pub sample_rate_hz: u32,
    pub total_frames: usize,
    pub sources: Vec<TakeAudioSource>,
    pub regions: Vec<CompiledCompRegion>,
    pub seams: Vec<CompiledCompSeam>,
    pub audition_source_index: Option<usize>,
}

fn ticks_to_frames(ticks: u64, bpm_milli: u32, sample_rate_hz: u32) -> usize {
    if ticks == 0 || bpm_milli == 0 || sample_rate_hz == 0 {
        return 0;
    }
    let numerator = u128::from(ticks) * 60_000_u128 * u128::from(sample_rate_hz);
    let denominator = u128::from(PPQ) * u128::from(bpm_milli);
    ((numerator + denominator / 2) / denominator) as usize
}

fn ms_to_frames(duration_ms: f64, sample_rate_hz: u32) -> usize {
    if !duration_ms.is_finite() || duration_ms <= 0.0 || sample_rate_hz == 0 {
        return 0;
    }
    ((duration_ms * f64::from(sample_rate_hz)) / 1000.0).round() as usize
}

pub fn compile_comp_plan(
    group: &TakeLaneGroup,
    sources: Vec<TakeAudioSource>,
    sample_rate_hz: u32,
    bpm_milli: u32,
) -> Result<CompiledCompPlan, CompingRenderError> {
    if sample_rate_hz == 0 {
        return Err(CompingRenderError::InvalidSampleRate(sample_rate_hz));
    }
    if bpm_milli == 0 {
        return Err(CompingRenderError::InvalidBpmMilli(bpm_milli));
    }
    for src in &sources {
        if src.left.len() != src.right.len() {
            return Err(CompingRenderError::MismatchedChannelLengths(src.take_id));
        }
    }

    let group_ticks = group.end_tick.saturating_sub(group.start_tick);
    let total_frames = ticks_to_frames(group_ticks, bpm_milli, sample_rate_hz);
    if total_frames == 0 {
        return Err(CompingRenderError::ZeroDuration);
    }

    let find_source = |take_id: TakeLaneId| -> Result<usize, CompingRenderError> {
        sources
            .iter()
            .position(|src| src.take_id == take_id)
            .ok_or(CompingRenderError::MissingTakeSource(take_id))
    };

    let mut regions = Vec::with_capacity(group.comp_regions.len());
    for region in &group.comp_regions {
        let source_index = find_source(region.take_id)?;
        let start_frame = ticks_to_frames(
            region.start_tick.saturating_sub(group.start_tick),
            bpm_milli,
            sample_rate_hz,
        )
        .min(total_frames);
        let end_frame = ticks_to_frames(
            region.end_tick.saturating_sub(group.start_tick),
            bpm_milli,
            sample_rate_hz,
        )
        .min(total_frames);
        if start_frame < end_frame {
            regions.push(CompiledCompRegion {
                source_index,
                start_frame,
                end_frame,
            });
        }
    }

    let desired_seam_frames = ms_to_frames(group.micro_crossfade_ms, sample_rate_hz);
    let mut seams = Vec::new();
    if regions.len() >= 2 && desired_seam_frames > 0 {
        for idx in 0..regions.len() - 1 {
            let left = regions[idx];
            let right = regions[idx + 1];
            if left.source_index == right.source_index || left.end_frame != right.start_frame {
                continue;
            }
            let left_half = (left.end_frame - left.start_frame) / 2;
            let right_half = (right.end_frame - right.start_frame) / 2;
            let half = (desired_seam_frames / 2).min(left_half).min(right_half);
            let seam_start = left.end_frame.saturating_sub(half);
            let seam_end = left.end_frame.saturating_add(half).min(total_frames);
            if seam_start < seam_end {
                seams.push(CompiledCompSeam {
                    from_source_index: left.source_index,
                    to_source_index: right.source_index,
                    seam_frame: left.end_frame,
                    start_frame: seam_start,
                    end_frame: seam_end,
                });
            }
        }
    }

    let audition_source_index = match group.audition_take_id {
        Some(tid) => Some(find_source(tid)?),
        None => None,
    };

    Ok(CompiledCompPlan {
        sample_rate_hz,
        total_frames,
        sources,
        regions,
        seams,
        audition_source_index,
    })
}

use thiserror::Error;
use unbound_daw_core::folder_vca::{
    FolderVcaError, ProjectFolderVcaState, evaluate_effective_track_vca,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::Tick;

use crate::smoother::ParamSmoother;

pub const DEFAULT_VCA_SMOOTHING_TAU_MS: f64 = 5.0;
pub const MIN_VCA_SMOOTHING_TAU_MS: f64 = 0.1;
pub const MAX_VCA_SMOOTHING_TAU_MS: f64 = 500.0;
pub const MAX_VCA_LINEAR_GAIN: f64 = 16.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum VcaMixError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(f64),
    #[error("invalid smoothing tau ms: {0}")]
    InvalidSmoothingTauMs(f64),
    #[error("track index {track_index} out of bounds for capacity {capacity}")]
    TrackIndexOutOfBounds { track_index: usize, capacity: usize },
    #[error("invalid non-finite or negative linear gain: {0}")]
    InvalidLinearGain(f64),
    #[error("invalid block size: {0}")]
    InvalidBlockSize(usize),
    #[error("mismatched stereo buffer lengths: left={left}, right={right}")]
    MismatchedBufferLengths { left: usize, right: usize },
    #[error(transparent)]
    Core(#[from] FolderVcaError),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VcaMixConfig {
    pub sample_rate_hz: f64,
    pub max_tracks: usize,
    pub smoothing_tau_ms: f64,
}

impl VcaMixConfig {
    pub fn new(
        sample_rate_hz: f64,
        max_tracks: usize,
        smoothing_tau_ms: f64,
    ) -> Result<Self, VcaMixError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(VcaMixError::InvalidSampleRate(sample_rate_hz));
        }
        if !smoothing_tau_ms.is_finite()
            || !(MIN_VCA_SMOOTHING_TAU_MS..=MAX_VCA_SMOOTHING_TAU_MS).contains(&smoothing_tau_ms)
        {
            return Err(VcaMixError::InvalidSmoothingTauMs(smoothing_tau_ms));
        }
        Ok(Self {
            sample_rate_hz,
            max_tracks,
            smoothing_tau_ms,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VcaTrackGainRamp {
    pub track_id: TrackId,
    pub start_linear_gain: f64,
    pub end_linear_gain: f64,
}

impl VcaTrackGainRamp {
    pub fn new(
        track_id: TrackId,
        start_linear_gain: f64,
        end_linear_gain: f64,
    ) -> Result<Self, VcaMixError> {
        if !start_linear_gain.is_finite() || start_linear_gain < 0.0 {
            return Err(VcaMixError::InvalidLinearGain(start_linear_gain));
        }
        if !end_linear_gain.is_finite() || end_linear_gain < 0.0 {
            return Err(VcaMixError::InvalidLinearGain(end_linear_gain));
        }
        Ok(Self {
            track_id,
            start_linear_gain: start_linear_gain.min(MAX_VCA_LINEAR_GAIN),
            end_linear_gain: end_linear_gain.min(MAX_VCA_LINEAR_GAIN),
        })
    }
}

pub struct VcaPostFaderSend<'a> {
    pub send_linear_gain: f64,
    pub bus_left: &'a mut [f32],
    pub bus_right: &'a mut [f32],
}

pub struct VcaStereoTrackSlice<'a> {
    pub track_index: usize,
    pub start_linear_gain: f64,
    pub end_linear_gain: f64,
    pub left: &'a mut [f32],
    pub right: &'a mut [f32],
}

#[derive(Debug, Clone)]
pub struct VcaGainProcessor {
    config: VcaMixConfig,
    smoothers: Vec<ParamSmoother>,
}

impl VcaGainProcessor {
    pub fn new(config: VcaMixConfig) -> Result<Self, VcaMixError> {
        let validated = VcaMixConfig::new(
            config.sample_rate_hz,
            config.max_tracks,
            config.smoothing_tau_ms,
        )?;
        let mut smoothers = Vec::with_capacity(validated.max_tracks);
        for _ in 0..validated.max_tracks {
            smoothers.push(ParamSmoother::new(
                1.0,
                validated.smoothing_tau_ms,
                validated.sample_rate_hz,
            ));
        }
        Ok(Self {
            config: validated,
            smoothers,
        })
    }

    pub const fn config(&self) -> VcaMixConfig {
        self.config
    }

    pub fn track_capacity(&self) -> usize {
        self.smoothers.len()
    }

    pub fn reset_track(
        &mut self,
        track_index: usize,
        initial_linear_gain: f64,
    ) -> Result<(), VcaMixError> {
        if !initial_linear_gain.is_finite() || initial_linear_gain < 0.0 {
            return Err(VcaMixError::InvalidLinearGain(initial_linear_gain));
        }
        let capacity = self.smoothers.len();
        let smoother =
            self.smoothers
                .get_mut(track_index)
                .ok_or(VcaMixError::TrackIndexOutOfBounds {
                    track_index,
                    capacity,
                })?;
        smoother.reset(initial_linear_gain.min(MAX_VCA_LINEAR_GAIN));
        Ok(())
    }

    pub fn reset_all(&mut self, initial_linear_gain: f64) -> Result<(), VcaMixError> {
        if !initial_linear_gain.is_finite() || initial_linear_gain < 0.0 {
            return Err(VcaMixError::InvalidLinearGain(initial_linear_gain));
        }
        let clamped = initial_linear_gain.min(MAX_VCA_LINEAR_GAIN);
        for smoother in &mut self.smoothers {
            smoother.reset(clamped);
        }
        Ok(())
    }

    pub fn current_gain(&self, track_index: usize) -> Option<f64> {
        self.smoothers.get(track_index).map(ParamSmoother::current)
    }

    pub fn process_track_stereo(
        &mut self,
        track_index: usize,
        left: &mut [f32],
        right: &mut [f32],
        start_linear_gain: f64,
        end_linear_gain: f64,
    ) -> Result<(), VcaMixError> {
        self.process_track_stereo_with_sends(
            track_index,
            left,
            right,
            start_linear_gain,
            end_linear_gain,
            &mut [],
        )
    }

    pub fn process_track_stereo_with_sends(
        &mut self,
        track_index: usize,
        left: &mut [f32],
        right: &mut [f32],
        start_linear_gain: f64,
        end_linear_gain: f64,
        post_fader_sends: &mut [VcaPostFaderSend<'_>],
    ) -> Result<(), VcaMixError> {
        if left.len() != right.len() {
            return Err(VcaMixError::MismatchedBufferLengths {
                left: left.len(),
                right: right.len(),
            });
        }
        if !start_linear_gain.is_finite() || start_linear_gain < 0.0 {
            return Err(VcaMixError::InvalidLinearGain(start_linear_gain));
        }
        if !end_linear_gain.is_finite() || end_linear_gain < 0.0 {
            return Err(VcaMixError::InvalidLinearGain(end_linear_gain));
        }
        let capacity = self.smoothers.len();
        let smoother =
            self.smoothers
                .get_mut(track_index)
                .ok_or(VcaMixError::TrackIndexOutOfBounds {
                    track_index,
                    capacity,
                })?;

        let frames = left.len();
        if frames == 0 {
            return Ok(());
        }

        let start_clamped = start_linear_gain.min(MAX_VCA_LINEAR_GAIN);
        let end_clamped = end_linear_gain.min(MAX_VCA_LINEAR_GAIN);
        let delta = end_clamped - start_clamped;
        let inv_frames = 1.0 / (frames as f64);

        for i in 0..frames {
            let target = start_clamped + delta * ((i as f64) * inv_frames);
            smoother.set_target(target);
            let g = smoother.next() as f32;
            let scaled_l = left[i] * g;
            let scaled_r = right[i] * g;
            left[i] = scaled_l;
            right[i] = scaled_r;

            for send in post_fader_sends.iter_mut() {
                if send.send_linear_gain.is_finite()
                    && send.send_linear_gain > 0.0
                    && i < send.bus_left.len()
                    && i < send.bus_right.len()
                {
                    let sg = send.send_linear_gain.min(MAX_VCA_LINEAR_GAIN) as f32;
                    send.bus_left[i] += scaled_l * sg;
                    send.bus_right[i] += scaled_r * sg;
                }
            }
        }

        Ok(())
    }

    pub fn process_group_stereo(
        &mut self,
        tracks: &mut [VcaStereoTrackSlice<'_>],
    ) -> Result<(), VcaMixError> {
        for slice in tracks.iter_mut() {
            self.process_track_stereo(
                slice.track_index,
                slice.left,
                slice.right,
                slice.start_linear_gain,
                slice.end_linear_gain,
            )?;
        }
        Ok(())
    }
}

pub fn compile_vca_block_ramps(
    project: &Project,
    state: &ProjectFolderVcaState,
    track_ids: &[TrackId],
    start_tick: Tick,
    end_tick: Tick,
) -> Result<Vec<VcaTrackGainRamp>, VcaMixError> {
    let mut ramps = Vec::with_capacity(track_ids.len());
    for &track_id in track_ids {
        let start_eval = evaluate_effective_track_vca(project, state, track_id, start_tick)?;
        let end_eval = evaluate_effective_track_vca(project, state, track_id, end_tick)?;
        ramps.push(VcaTrackGainRamp::new(
            track_id,
            start_eval.effective_linear_gain,
            end_eval.effective_linear_gain,
        )?);
    }
    Ok(ramps)
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaRenderedStereo {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub send_left: Vec<f32>,
    pub send_right: Vec<f32>,
}

pub fn render_vca_offline_single_track(
    config: VcaMixConfig,
    input_left: &[f32],
    input_right: &[f32],
    start_linear_gain: f64,
    end_linear_gain: f64,
    post_fader_send_gain: f64,
) -> Result<VcaRenderedStereo, VcaMixError> {
    if input_left.len() != input_right.len() {
        return Err(VcaMixError::MismatchedBufferLengths {
            left: input_left.len(),
            right: input_right.len(),
        });
    }
    let mut processor = VcaGainProcessor::new(config)?;
    processor.reset_track(0, start_linear_gain)?;
    let mut left = input_left.to_vec();
    let mut right = input_right.to_vec();
    let mut send_left = vec![0.0_f32; left.len()];
    let mut send_right = vec![0.0_f32; right.len()];
    let mut sends = [VcaPostFaderSend {
        send_linear_gain: post_fader_send_gain,
        bus_left: &mut send_left,
        bus_right: &mut send_right,
    }];
    processor.process_track_stereo_with_sends(
        0,
        &mut left,
        &mut right,
        start_linear_gain,
        end_linear_gain,
        &mut sends,
    )?;
    Ok(VcaRenderedStereo {
        left,
        right,
        send_left,
        send_right,
    })
}

pub fn render_vca_chunked_single_track(
    config: VcaMixConfig,
    input_left: &[f32],
    input_right: &[f32],
    start_linear_gain: f64,
    end_linear_gain: f64,
    post_fader_send_gain: f64,
    block_frames: usize,
) -> Result<VcaRenderedStereo, VcaMixError> {
    if block_frames == 0 {
        return Err(VcaMixError::InvalidBlockSize(block_frames));
    }
    if input_left.len() != input_right.len() {
        return Err(VcaMixError::MismatchedBufferLengths {
            left: input_left.len(),
            right: input_right.len(),
        });
    }
    let total = input_left.len();
    let mut processor = VcaGainProcessor::new(config)?;
    processor.reset_track(0, start_linear_gain)?;
    let mut left = input_left.to_vec();
    let mut right = input_right.to_vec();
    let mut send_left = vec![0.0_f32; total];
    let mut send_right = vec![0.0_f32; total];

    let mut offset = 0usize;
    while offset < total {
        let end = (offset + block_frames).min(total);
        let t0 = (offset as f64) / (total as f64);
        let t1 = (end as f64) / (total as f64);
        let block_start = start_linear_gain + (end_linear_gain - start_linear_gain) * t0;
        let block_end = start_linear_gain + (end_linear_gain - start_linear_gain) * t1;
        let mut sends = [VcaPostFaderSend {
            send_linear_gain: post_fader_send_gain,
            bus_left: &mut send_left[offset..end],
            bus_right: &mut send_right[offset..end],
        }];
        processor.process_track_stereo_with_sends(
            0,
            &mut left[offset..end],
            &mut right[offset..end],
            block_start,
            block_end,
            &mut sends,
        )?;
        offset = end;
    }

    Ok(VcaRenderedStereo {
        left,
        right,
        send_left,
        send_right,
    })
}

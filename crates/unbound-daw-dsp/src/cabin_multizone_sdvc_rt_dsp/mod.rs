mod filters;

use filters::{ThreeBandLr4Filter, linear_to_db, sanitize_finite};
use thiserror::Error;

pub const MAX_CABIN_DSP_CHANNELS: usize = 24;
pub const MAX_DELAY_MS: f32 = 30.0;
pub const DEFAULT_SDVC_LOW_SPLIT_HZ: f32 = 160.0;
pub const DEFAULT_SDVC_HIGH_SPLIT_HZ: f32 = 2400.0;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const DELAY_GUARD_SAMPLES: usize = 4;
const OFFLINE_BLOCK_FRAMES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CabinChannelRtParams {
    pub delay_ms: f32,
    pub gain_linear: f32,
    pub polarity_sign: f32,
    pub xtc_cancel_amount: f32,
    pub chime_pan_weight: f32,
    pub enabled: bool,
}

impl Default for CabinChannelRtParams {
    fn default() -> Self {
        Self {
            delay_ms: 0.0,
            gain_linear: 1.0,
            polarity_sign: 1.0,
            xtc_cancel_amount: 0.0,
            chime_pan_weight: 0.0,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CabinSdvcRtParams {
    pub low_band_gain_linear: f32,
    pub mid_band_gain_linear: f32,
    pub high_band_gain_linear: f32,
    pub master_gain_linear: f32,
    pub music_duck_gain_linear: f32,
    pub chime_gain_linear: f32,
    pub duck_smoothing_coeff: f32,
}

impl Default for CabinSdvcRtParams {
    fn default() -> Self {
        Self {
            low_band_gain_linear: 1.0,
            mid_band_gain_linear: 1.0,
            high_band_gain_linear: 1.0,
            master_gain_linear: 1.0,
            music_duck_gain_linear: 1.0,
            chime_gain_linear: 1.0,
            duck_smoothing_coeff: 0.01,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CabinMultizoneRtTelemetry {
    pub active_channels: usize,
    pub peak_output_linear: f32,
    pub current_duck_gain_linear: f32,
    pub current_sdvc_low_db: f32,
    pub current_sdvc_mid_db: f32,
    pub current_sdvc_high_db: f32,
    pub processed_frames: u64,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum CabinDspError {
    #[error("采样率非法：必须为 8000.0 至 192000.0 Hz 之间的有限正数")]
    InvalidSampleRate,
    #[error("通道数超出实时座舱引擎上限（1 至 {MAX_CABIN_DSP_CHANNELS}）")]
    InvalidChannelCount,
    #[error("音频缓冲区长度或通道数不匹配")]
    BufferShapeMismatch,
}

pub struct CabinMultizoneSdvcProcessor {
    sample_rate_hz: f32,
    channel_count: usize,
    max_delay_samples: usize,
    channel_params: [CabinChannelRtParams; MAX_CABIN_DSP_CHANNELS],
    sdvc_params: CabinSdvcRtParams,
    current_duck_gain: f32,
    delay_lines: Vec<Vec<f32>>,
    delay_write_pos: [usize; MAX_CABIN_DSP_CHANNELS],
    sdvc_filter_left: ThreeBandLr4Filter,
    sdvc_filter_right: ThreeBandLr4Filter,
    processed_frames: u64,
}

impl CabinMultizoneSdvcProcessor {
    pub fn new(sample_rate_hz: f32, channel_count: usize) -> Result<Self, CabinDspError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(CabinDspError::InvalidSampleRate);
        }
        if channel_count == 0 || channel_count > MAX_CABIN_DSP_CHANNELS {
            return Err(CabinDspError::InvalidChannelCount);
        }

        let max_delay_samples = (MAX_DELAY_MS * 0.001 * sample_rate_hz).ceil() as usize;
        let line_capacity = max_delay_samples + DELAY_GUARD_SAMPLES;
        let mut delay_lines = Vec::with_capacity(channel_count);
        for _ in 0..channel_count {
            delay_lines.push(vec![0.0_f32; line_capacity]);
        }

        let sdvc_filter_left = ThreeBandLr4Filter::new(
            sample_rate_hz,
            DEFAULT_SDVC_LOW_SPLIT_HZ,
            DEFAULT_SDVC_HIGH_SPLIT_HZ,
        );
        let sdvc_filter_right = ThreeBandLr4Filter::new(
            sample_rate_hz,
            DEFAULT_SDVC_LOW_SPLIT_HZ,
            DEFAULT_SDVC_HIGH_SPLIT_HZ,
        );

        Ok(Self {
            sample_rate_hz,
            channel_count,
            max_delay_samples,
            channel_params: [CabinChannelRtParams::default(); MAX_CABIN_DSP_CHANNELS],
            sdvc_params: CabinSdvcRtParams::default(),
            current_duck_gain: 1.0,
            delay_lines,
            delay_write_pos: [0_usize; MAX_CABIN_DSP_CHANNELS],
            sdvc_filter_left,
            sdvc_filter_right,
            processed_frames: 0,
        })
    }

    pub fn set_channel_params(&mut self, channel_index: usize, params: CabinChannelRtParams) {
        if channel_index < self.channel_count {
            self.channel_params[channel_index] = CabinChannelRtParams {
                delay_ms: sanitize_finite(params.delay_ms, 0.0).clamp(0.0, MAX_DELAY_MS),
                gain_linear: sanitize_finite(params.gain_linear, 0.0).clamp(0.0, 4.0),
                polarity_sign: if params.polarity_sign < 0.0 {
                    -1.0
                } else {
                    1.0
                },
                xtc_cancel_amount: sanitize_finite(params.xtc_cancel_amount, 0.0).clamp(0.0, 0.95),
                chime_pan_weight: sanitize_finite(params.chime_pan_weight, 0.0).clamp(0.0, 4.0),
                enabled: params.enabled,
            };
        }
    }

    pub fn set_sdvc_params(&mut self, params: CabinSdvcRtParams) {
        self.sdvc_params = CabinSdvcRtParams {
            low_band_gain_linear: sanitize_finite(params.low_band_gain_linear, 1.0).clamp(0.0, 4.0),
            mid_band_gain_linear: sanitize_finite(params.mid_band_gain_linear, 1.0).clamp(0.0, 4.0),
            high_band_gain_linear: sanitize_finite(params.high_band_gain_linear, 1.0)
                .clamp(0.0, 4.0),
            master_gain_linear: sanitize_finite(params.master_gain_linear, 1.0).clamp(0.0, 4.0),
            music_duck_gain_linear: sanitize_finite(params.music_duck_gain_linear, 1.0)
                .clamp(0.0, 4.0),
            chime_gain_linear: sanitize_finite(params.chime_gain_linear, 1.0).clamp(0.0, 4.0),
            duck_smoothing_coeff: sanitize_finite(params.duck_smoothing_coeff, 0.01)
                .clamp(0.0, 1.0),
        };
    }

    pub fn reset(&mut self) {
        for line in &mut self.delay_lines {
            for sample in line.iter_mut() {
                *sample = 0.0;
            }
        }
        self.delay_write_pos = [0_usize; MAX_CABIN_DSP_CHANNELS];
        self.sdvc_filter_left.reset();
        self.sdvc_filter_right.reset();
        self.current_duck_gain = 1.0;
        self.processed_frames = 0;
    }

    pub fn process_block_in_place(
        &mut self,
        music_left: &[f32],
        music_right: &[f32],
        chime_mono: &[f32],
        outputs: &mut [&mut [f32]],
    ) -> Result<CabinMultizoneRtTelemetry, CabinDspError> {
        let frames = music_left.len();
        if music_right.len() != frames || chime_mono.len() != frames {
            return Err(CabinDspError::BufferShapeMismatch);
        }
        if outputs.len() != self.channel_count {
            return Err(CabinDspError::BufferShapeMismatch);
        }
        for out_ch in outputs.iter() {
            if out_ch.len() != frames {
                return Err(CabinDspError::BufferShapeMismatch);
            }
        }

        let sdvc = self.sdvc_params;
        let low_g = sdvc.low_band_gain_linear;
        let mid_g = sdvc.mid_band_gain_linear;
        let high_g = sdvc.high_band_gain_linear;
        let master_g = sdvc.master_gain_linear;
        let target_duck = sdvc.music_duck_gain_linear;
        let duck_coeff = sdvc.duck_smoothing_coeff;
        let chime_g = sdvc.chime_gain_linear;
        let max_delay_f = self.max_delay_samples as f32;
        let sr_per_ms = self.sample_rate_hz * 0.001;

        let mut active_channels = 0_usize;
        for ch in 0..self.channel_count {
            if self.channel_params[ch].enabled {
                active_channels += 1;
            }
        }

        let mut peak_output_linear = 0.0_f32;

        for frame_idx in 0..frames {
            let in_l = sanitize_finite(music_left[frame_idx], 0.0);
            let in_r = sanitize_finite(music_right[frame_idx], 0.0);
            let in_chime = sanitize_finite(chime_mono[frame_idx], 0.0);

            self.current_duck_gain += duck_coeff * (target_duck - self.current_duck_gain);
            self.current_duck_gain = sanitize_finite(self.current_duck_gain, 1.0).clamp(0.0, 4.0);
            let duck_g = self.current_duck_gain;

            let sdvc_l = self.sdvc_filter_left.process(in_l, low_g, mid_g, high_g);
            let sdvc_r = self.sdvc_filter_right.process(in_r, low_g, mid_g, high_g);

            for ch in 0..self.channel_count {
                let p = self.channel_params[ch];
                let line = &mut self.delay_lines[ch];
                let buf_len = line.len();
                let write_pos = self.delay_write_pos[ch];

                let (primary, opposite) = if ch % 2 == 0 {
                    (sdvc_l, sdvc_r)
                } else {
                    (sdvc_r, sdvc_l)
                };

                let xtc_sample = primary - p.xtc_cancel_amount * opposite;
                let pre_delay = if p.enabled {
                    xtc_sample * duck_g + in_chime * chime_g * p.chime_pan_weight
                } else {
                    0.0
                };
                line[write_pos] = sanitize_finite(pre_delay, 0.0);

                let delay_samples = (p.delay_ms * sr_per_ms).clamp(0.0, max_delay_f);
                let d_int = delay_samples.floor() as usize;
                let frac = delay_samples - d_int as f32;
                let idx0 = (write_pos + buf_len - (d_int % buf_len)) % buf_len;
                let idx1 = (idx0 + buf_len - 1) % buf_len;
                let delayed = line[idx0] * (1.0 - frac) + line[idx1] * frac;

                let next_pos = write_pos + 1;
                self.delay_write_pos[ch] = if next_pos >= buf_len { 0 } else { next_pos };

                let out_sample = if p.enabled {
                    sanitize_finite(delayed * p.gain_linear * p.polarity_sign * master_g, 0.0)
                } else {
                    0.0
                };

                outputs[ch][frame_idx] = out_sample;
                let abs_val = out_sample.abs();
                if abs_val > peak_output_linear {
                    peak_output_linear = abs_val;
                }
            }
        }

        self.processed_frames = self.processed_frames.saturating_add(frames as u64);

        Ok(CabinMultizoneRtTelemetry {
            active_channels,
            peak_output_linear,
            current_duck_gain_linear: self.current_duck_gain,
            current_sdvc_low_db: linear_to_db(low_g),
            current_sdvc_mid_db: linear_to_db(mid_g),
            current_sdvc_high_db: linear_to_db(high_g),
            processed_frames: self.processed_frames,
        })
    }

    pub fn render_offline_reference(
        sample_rate_hz: f32,
        channel_count: usize,
        channel_params: &[CabinChannelRtParams],
        sdvc_params: CabinSdvcRtParams,
        music_left: &[f32],
        music_right: &[f32],
        chime_mono: &[f32],
    ) -> Result<Vec<Vec<f32>>, CabinDspError> {
        let frames = music_left.len();
        if music_right.len() != frames
            || chime_mono.len() != frames
            || channel_params.len() != channel_count
        {
            return Err(CabinDspError::BufferShapeMismatch);
        }

        let mut processor = Self::new(sample_rate_hz, channel_count)?;
        for (idx, params) in channel_params.iter().copied().enumerate() {
            processor.set_channel_params(idx, params);
        }
        processor.set_sdvc_params(sdvc_params);

        let mut outputs = vec![vec![0.0_f32; frames]; channel_count];
        let mut cursor = 0_usize;
        while cursor < frames {
            let end = (cursor + OFFLINE_BLOCK_FRAMES).min(frames);
            let mut block_slices: Vec<&mut [f32]> = Vec::with_capacity(channel_count);
            let mut rest: &mut [Vec<f32>] = &mut outputs;
            while let Some((first, tail)) = rest.split_first_mut() {
                block_slices.push(&mut first[cursor..end]);
                rest = tail;
            }
            processor.process_block_in_place(
                &music_left[cursor..end],
                &music_right[cursor..end],
                &chime_mono[cursor..end],
                &mut block_slices,
            )?;
            cursor = end;
        }

        Ok(outputs)
    }
}

#[cfg(test)]
mod tests;

use crate::binaural_hrtf_dsp::downmix::{CHANNELS_ATMOS_714, DownmixConfig, downmix_714_to_20};
use crate::binaural_hrtf_dsp::early_reflections::{EarlyReflectionNetwork, RoomDimensions};
use crate::binaural_hrtf_dsp::error::{BinauralHrtfError, sanitize_sample, validate_sample_rate};
use crate::binaural_hrtf_dsp::hrtf_analytic::{
    AnalyticHrtfChannel, AnalyticHrtfConfig, SpatialDirection,
};
use crate::binaural_hrtf_dsp::lfe_crossover::{LfeCrossoverConfig, Lr4CrossoverChannel};
use crate::smoother::flush_denormal;

const ATMOS_714_SPEAKER_DIRECTIONS: [SpatialDirection; CHANNELS_ATMOS_714] = [
    SpatialDirection::new(30.0, 0.0, 2.0),
    SpatialDirection::new(-30.0, 0.0, 2.0),
    SpatialDirection::new(0.0, 0.0, 2.0),
    SpatialDirection::new(0.0, -15.0, 2.0),
    SpatialDirection::new(90.0, 0.0, 2.0),
    SpatialDirection::new(-90.0, 0.0, 2.0),
    SpatialDirection::new(135.0, 0.0, 2.0),
    SpatialDirection::new(-135.0, 0.0, 2.0),
    SpatialDirection::new(45.0, 45.0, 2.0),
    SpatialDirection::new(-45.0, 45.0, 2.0),
    SpatialDirection::new(135.0, 45.0, 2.0),
    SpatialDirection::new(-135.0, 45.0, 2.0),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinauralMonitorMode {
    BinauralHrtf,
    DownmixStereo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralTelemetrySnapshot {
    pub itd_us: f64,
    pub ild_4khz_db: f64,
    pub pinna_notch_hz: f64,
    pub binaural_rms_l: f64,
    pub binaural_rms_r: f64,
    pub downmix_rms_l: f64,
    pub downmix_rms_r: f64,
    pub phase_correlation: f64,
    pub lfe_rms: f64,
    pub processed_frames: u64,
}

impl Default for BinauralTelemetrySnapshot {
    fn default() -> Self {
        Self {
            itd_us: 0.0,
            ild_4khz_db: 0.0,
            pinna_notch_hz: 7_000.0,
            binaural_rms_l: 0.0,
            binaural_rms_r: 0.0,
            downmix_rms_l: 0.0,
            downmix_rms_r: 0.0,
            phase_correlation: 0.0,
            lfe_rms: 0.0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BinauralHrtfEngine {
    sample_rate_hz: f64,
    hrtf_config: AnalyticHrtfConfig,
    lfe_config: LfeCrossoverConfig,
    downmix_config: DownmixConfig,
    monitor_mode: BinauralMonitorMode,
    speaker_channels: [AnalyticHrtfChannel; CHANNELS_ATMOS_714],
    focus_channel: AnalyticHrtfChannel,
    lfe_crossovers: [Lr4CrossoverChannel; CHANNELS_ATMOS_714],
    early_reflections: EarlyReflectionNetwork,
    processed_frames: u64,
}

impl BinauralHrtfEngine {
    pub fn new(
        sample_rate_hz: f64,
        hrtf_config: AnalyticHrtfConfig,
        lfe_config: LfeCrossoverConfig,
        downmix_config: DownmixConfig,
    ) -> Result<Self, BinauralHrtfError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        hrtf_config.validate()?;
        lfe_config.validate(sr)?;
        downmix_config.validate()?;

        let speaker_channels = [
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[0])?,
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[1])?,
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[2])?,
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[3])?,
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[4])?,
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[5])?,
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[6])?,
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[7])?,
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[8])?,
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[9])?,
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[10])?,
            AnalyticHrtfChannel::new(sr, hrtf_config, ATMOS_714_SPEAKER_DIRECTIONS[11])?,
        ];

        let focus_channel = AnalyticHrtfChannel::new(sr, hrtf_config, SpatialDirection::default())?;
        let base_xo = Lr4CrossoverChannel::new(sr, lfe_config)?;
        let lfe_crossovers = [base_xo; CHANNELS_ATMOS_714];
        let early_reflections = EarlyReflectionNetwork::new(
            sr,
            hrtf_config.speed_of_sound_mps,
            RoomDimensions::default(),
            hrtf_config.room_absorption,
            hrtf_config.externalization,
        )?;

        Ok(Self {
            sample_rate_hz: sr,
            hrtf_config,
            lfe_config,
            downmix_config,
            monitor_mode: BinauralMonitorMode::BinauralHrtf,
            speaker_channels,
            focus_channel,
            lfe_crossovers,
            early_reflections,
            processed_frames: 0,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn monitor_mode(&self) -> BinauralMonitorMode {
        self.monitor_mode
    }

    pub fn set_monitor_mode(&mut self, mode: BinauralMonitorMode) {
        self.monitor_mode = mode;
    }

    pub fn set_focus_direction(
        &mut self,
        direction: SpatialDirection,
    ) -> Result<(), BinauralHrtfError> {
        self.focus_channel.set_direction(direction)
    }

    pub fn set_hrtf_config(&mut self, config: AnalyticHrtfConfig) -> Result<(), BinauralHrtfError> {
        config.validate()?;
        for ch in &mut self.speaker_channels {
            ch.set_config(config)?;
        }
        self.focus_channel.set_config(config)?;
        self.early_reflections
            .set_absorption(config.room_absorption)?;
        self.early_reflections.set_mix(config.externalization)?;
        self.hrtf_config = config;
        Ok(())
    }

    pub fn set_lfe_config(&mut self, config: LfeCrossoverConfig) -> Result<(), BinauralHrtfError> {
        config.validate(self.sample_rate_hz)?;
        for xo in &mut self.lfe_crossovers {
            xo.set_config(config)?;
        }
        self.lfe_config = config;
        Ok(())
    }

    pub fn set_downmix_config(&mut self, config: DownmixConfig) -> Result<(), BinauralHrtfError> {
        config.validate()?;
        self.downmix_config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        for ch in &mut self.speaker_channels {
            ch.reset();
        }
        self.focus_channel.reset();
        for xo in &mut self.lfe_crossovers {
            xo.reset();
        }
        self.early_reflections.reset();
        self.processed_frames = 0;
    }

    pub fn process_block(
        &mut self,
        input_714: &[[f64; CHANNELS_ATMOS_714]],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<BinauralTelemetrySnapshot, BinauralHrtfError> {
        let frames = input_714.len();
        if out_left.len() != frames {
            return Err(BinauralHrtfError::InvalidBufferLength {
                expected: frames,
                actual: out_left.len(),
            });
        }
        if out_right.len() != frames {
            return Err(BinauralHrtfError::InvalidBufferLength {
                expected: frames,
                actual: out_right.len(),
            });
        }

        let mut bin_sq_l = 0.0;
        let mut bin_sq_r = 0.0;
        let mut dm_sq_l = 0.0;
        let mut dm_sq_r = 0.0;
        let mut lfe_sq = 0.0;
        let mut cross_lr = 0.0;
        let lfe_gain = self.lfe_config.lfe_gain_linear();

        for idx in 0..frames {
            let raw = input_714[idx];
            let mut lfe_sum = sanitize_sample(raw[3]);
            let mut bin_l = 0.0;
            let mut bin_r = 0.0;

            for ch_idx in 0..CHANNELS_ATMOS_714 {
                if ch_idx == 3 {
                    continue;
                }
                let s = sanitize_sample(raw[ch_idx]);
                let (low, high) = self.lfe_crossovers[ch_idx].process_sample(s);
                lfe_sum += low;
                let (sl, sr) = self.speaker_channels[ch_idx].process_sample(high);
                bin_l += sl;
                bin_r += sr;
            }

            let lfe_mono = flush_denormal(sanitize_sample(lfe_sum * lfe_gain));
            let (lfe_l, lfe_r) = self.speaker_channels[3].process_sample(lfe_mono);
            let (er_l, er_r) = self.early_reflections.process_sample(bin_l, bin_r);
            let full_bin_l = flush_denormal(sanitize_sample((er_l + lfe_l) * 0.35));
            let full_bin_r = flush_denormal(sanitize_sample((er_r + lfe_r) * 0.35));

            let [dm_l, dm_r] = downmix_714_to_20(&raw, &self.downmix_config);

            bin_sq_l += full_bin_l * full_bin_l;
            bin_sq_r += full_bin_r * full_bin_r;
            dm_sq_l += dm_l * dm_l;
            dm_sq_r += dm_r * dm_r;
            lfe_sq += lfe_mono * lfe_mono;

            let (chosen_l, chosen_r) = match self.monitor_mode {
                BinauralMonitorMode::BinauralHrtf => (full_bin_l, full_bin_r),
                BinauralMonitorMode::DownmixStereo => (dm_l, dm_r),
            };
            cross_lr += chosen_l * chosen_r;
            out_left[idx] = chosen_l;
            out_right[idx] = chosen_r;
        }

        self.processed_frames = self.processed_frames.saturating_add(frames as u64);
        let inv_n = if frames > 0 { 1.0 / frames as f64 } else { 0.0 };
        let corr_den = (bin_sq_l * bin_sq_r).sqrt();
        let chosen_corr_den = match self.monitor_mode {
            BinauralMonitorMode::BinauralHrtf => corr_den,
            BinauralMonitorMode::DownmixStereo => (dm_sq_l * dm_sq_r).sqrt(),
        };
        let phase_correlation = if chosen_corr_den > 1e-18 {
            (cross_lr / chosen_corr_den).clamp(-1.0, 1.0)
        } else {
            0.0
        };

        Ok(BinauralTelemetrySnapshot {
            itd_us: self.focus_channel.current_itd_us(),
            ild_4khz_db: self.focus_channel.ild_db_at(4_000.0),
            pinna_notch_hz: self.focus_channel.current_pinna_notch_hz(),
            binaural_rms_l: (bin_sq_l * inv_n).sqrt(),
            binaural_rms_r: (bin_sq_r * inv_n).sqrt(),
            downmix_rms_l: (dm_sq_l * inv_n).sqrt(),
            downmix_rms_r: (dm_sq_r * inv_n).sqrt(),
            phase_correlation,
            lfe_rms: (lfe_sq * inv_n).sqrt(),
            processed_frames: self.processed_frames,
        })
    }

    pub fn process_object_block(
        &mut self,
        input_mono: &[f64],
        direction: SpatialDirection,
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<BinauralTelemetrySnapshot, BinauralHrtfError> {
        let frames = input_mono.len();
        if out_left.len() != frames {
            return Err(BinauralHrtfError::InvalidBufferLength {
                expected: frames,
                actual: out_left.len(),
            });
        }
        if out_right.len() != frames {
            return Err(BinauralHrtfError::InvalidBufferLength {
                expected: frames,
                actual: out_right.len(),
            });
        }
        self.focus_channel.set_direction(direction)?;

        let mut bin_sq_l = 0.0;
        let mut bin_sq_r = 0.0;
        let mut cross_lr = 0.0;

        for idx in 0..frames {
            let s = sanitize_sample(input_mono[idx]);
            let (raw_l, raw_r) = self.focus_channel.process_sample(s);
            let (out_l, out_r) = self.early_reflections.process_sample(raw_l, raw_r);
            out_left[idx] = out_l;
            out_right[idx] = out_r;
            bin_sq_l += out_l * out_l;
            bin_sq_r += out_r * out_r;
            cross_lr += out_l * out_r;
        }

        self.processed_frames = self.processed_frames.saturating_add(frames as u64);
        let inv_n = if frames > 0 { 1.0 / frames as f64 } else { 0.0 };
        let corr_den = (bin_sq_l * bin_sq_r).sqrt();
        let phase_correlation = if corr_den > 1e-18 {
            (cross_lr / corr_den).clamp(-1.0, 1.0)
        } else {
            0.0
        };

        Ok(BinauralTelemetrySnapshot {
            itd_us: self.focus_channel.current_itd_us(),
            ild_4khz_db: self.focus_channel.ild_db_at(4_000.0),
            pinna_notch_hz: self.focus_channel.current_pinna_notch_hz(),
            binaural_rms_l: (bin_sq_l * inv_n).sqrt(),
            binaural_rms_r: (bin_sq_r * inv_n).sqrt(),
            downmix_rms_l: 0.0,
            downmix_rms_r: 0.0,
            phase_correlation,
            lfe_rms: 0.0,
            processed_frames: self.processed_frames,
        })
    }

    pub fn render_offline(
        &mut self,
        input_714: &[[f64; CHANNELS_ATMOS_714]],
    ) -> Result<(Vec<f64>, Vec<f64>, BinauralTelemetrySnapshot), BinauralHrtfError> {
        let mut out_l = vec![0.0; input_714.len()];
        let mut out_r = vec![0.0; input_714.len()];
        let telemetry = self.process_block(input_714, &mut out_l, &mut out_r)?;
        Ok((out_l, out_r, telemetry))
    }

    pub fn render_object_offline(
        &mut self,
        input_mono: &[f64],
        direction: SpatialDirection,
    ) -> Result<(Vec<f64>, Vec<f64>, BinauralTelemetrySnapshot), BinauralHrtfError> {
        let mut out_l = vec![0.0; input_mono.len()];
        let mut out_r = vec![0.0; input_mono.len()];
        let telemetry = self.process_object_block(input_mono, direction, &mut out_l, &mut out_r)?;
        Ok((out_l, out_r, telemetry))
    }
}

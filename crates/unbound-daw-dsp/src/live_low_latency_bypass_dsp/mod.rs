pub mod latency_guard;
pub mod redundancy_ab_switch;
pub mod sanitizer;
pub mod song_crossfader;

#[cfg(test)]
mod tests;

pub use latency_guard::{
    InsertLatencySummary, LowLatencyMode, evaluate_chain_into_mask, evaluate_chain_latency,
};
pub use redundancy_ab_switch::{ActiveBusSource, RedundancyAbSwitch};
pub use sanitizer::{
    DENORMAL_FLUSH_THRESHOLD, SanitizeReport, sanitize_block_in_place, sanitize_sample,
    sanitize_slice_in_place,
};
pub use song_crossfader::{
    DEFAULT_SAMPLE_RATE_HZ, EqualPowerGains, SongCrossfader, equal_power_gains, ms_to_frames,
    sanitize_sample_rate_hz,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveDspTelemetry {
    pub effective_latency_samples: u32,
    pub bypassed_insert_count: u16,
    pub active_bus: ActiveBusSource,
    pub crossfade_progress: f32,
    pub sanitized_non_finite_count: u64,
    pub peak_delta_on_switch: f32,
}

#[derive(Clone, Debug)]
pub struct LiveLowLatencyBypassKernel {
    sample_rate_hz: f32,
    max_channels: usize,
    max_block_frames: usize,
    mode: LowLatencyMode,
    effective_latency_samples: u32,
    bypassed_insert_count: u16,
    sanitized_non_finite_count: u64,
    sanitized_denormal_count: u64,
    peak_delta_on_switch: f32,
    prev_ab_gains: EqualPowerGains,
    song_crossfader: SongCrossfader,
    ab_switch: RedundancyAbSwitch,
    channel_scratch: Vec<f32>,
}

impl LiveLowLatencyBypassKernel {
    pub fn new(sample_rate_hz: f32, max_channels: usize, max_block_frames: usize) -> Self {
        let rate = sanitize_sample_rate_hz(sample_rate_hz);
        let ab_switch = RedundancyAbSwitch::new(rate);
        let prev_ab_gains = ab_switch.current_gains();
        Self {
            sample_rate_hz: rate,
            max_channels,
            max_block_frames,
            mode: LowLatencyMode::NormalPdc,
            effective_latency_samples: 0,
            bypassed_insert_count: 0,
            sanitized_non_finite_count: 0,
            sanitized_denormal_count: 0,
            peak_delta_on_switch: 0.0,
            prev_ab_gains,
            song_crossfader: SongCrossfader::new(rate),
            ab_switch,
            channel_scratch: vec![0.0; max_channels.saturating_mul(max_block_frames)],
        }
    }

    #[inline]
    pub const fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    #[inline]
    pub const fn max_channels(&self) -> usize {
        self.max_channels
    }

    #[inline]
    pub const fn max_block_frames(&self) -> usize {
        self.max_block_frames
    }

    #[inline]
    pub const fn low_latency_mode(&self) -> LowLatencyMode {
        self.mode
    }

    #[inline]
    pub fn set_low_latency_mode(&mut self, mode: LowLatencyMode) {
        self.mode = mode;
    }

    #[inline]
    pub const fn evaluate_insert_bypass(mode: LowLatencyMode, insert_latency_samples: u32) -> bool {
        latency_guard::evaluate_insert_bypass(mode, insert_latency_samples)
    }

    pub fn apply_insert_latencies(
        &mut self,
        insert_latencies: &[u32],
        bypass_mask: &mut [bool],
    ) -> InsertLatencySummary {
        let summary = evaluate_chain_into_mask(self.mode, insert_latencies, bypass_mask);
        self.effective_latency_samples = summary.effective_latency_samples;
        self.bypassed_insert_count = summary.bypassed_insert_count;
        summary
    }

    pub fn begin_song_crossfade(&mut self, duration_ms: f32) {
        self.song_crossfader.begin(duration_ms);
    }

    pub fn command_bus_switch(&mut self, target: ActiveBusSource, ramp_ms: f32) {
        self.peak_delta_on_switch = 0.0;
        self.ab_switch.command_switch(target, ramp_ms);
    }

    pub fn process_ab_switch(
        &mut self,
        primary: &[&[f32]],
        standby: &[&[f32]],
        out: &mut [&mut [f32]],
    ) -> LiveDspTelemetry {
        let channel_count = out.len().min(self.max_channels);
        if channel_count == 0 || self.max_block_frames == 0 {
            return self.telemetry();
        }
        let mut frame_count = self.max_block_frames;
        for channel in out.iter().take(channel_count) {
            if channel.len() < frame_count {
                frame_count = channel.len();
            }
        }
        if frame_count == 0 {
            return self.telemetry();
        }

        for frame in 0..frame_count {
            let gains = self.ab_switch.next_frame_gains();
            for (ch, out_channel) in out.iter_mut().take(channel_count).enumerate() {
                let raw_primary = read_sample_or_zero(primary, ch, frame);
                let raw_standby = read_sample_or_zero(standby, ch, frame);

                let (clean_primary, p_nf, p_den) = sanitize_sample(raw_primary);
                let (clean_standby, s_nf, s_den) = sanitize_sample(raw_standby);
                self.record_sanitize_flags(p_nf, p_den);
                self.record_sanitize_flags(s_nf, s_den);

                let mixed = gains.outgoing * clean_primary + gains.incoming * clean_standby;
                let (clean_out, o_nf, o_den) = sanitize_sample(mixed);
                self.record_sanitize_flags(o_nf, o_den);

                let projected = self.prev_ab_gains.outgoing * clean_primary
                    + self.prev_ab_gains.incoming * clean_standby;
                let switch_delta = (clean_out - projected).abs();
                if switch_delta.is_finite() && switch_delta > self.peak_delta_on_switch {
                    self.peak_delta_on_switch = switch_delta;
                }

                if let Some(slot) = out_channel.get_mut(frame) {
                    *slot = clean_out;
                }
            }
            self.prev_ab_gains = gains;
        }

        self.telemetry()
    }

    pub fn process_song_crossfade(
        &mut self,
        outgoing: &[&[f32]],
        incoming: &[&[f32]],
        out: &mut [&mut [f32]],
    ) -> LiveDspTelemetry {
        let channel_count = out.len().min(self.max_channels);
        if channel_count == 0 || self.max_block_frames == 0 {
            return self.telemetry();
        }
        let mut frame_count = self.max_block_frames;
        for channel in out.iter().take(channel_count) {
            if channel.len() < frame_count {
                frame_count = channel.len();
            }
        }
        if frame_count == 0 {
            return self.telemetry();
        }

        for frame in 0..frame_count {
            let gains = self.song_crossfader.next_frame_gains();
            for (ch, out_channel) in out.iter_mut().take(channel_count).enumerate() {
                let raw_out = read_sample_or_zero(outgoing, ch, frame);
                let raw_in = read_sample_or_zero(incoming, ch, frame);

                let (clean_outgoing, o_nf, o_den) = sanitize_sample(raw_out);
                let (clean_incoming, i_nf, i_den) = sanitize_sample(raw_in);
                self.record_sanitize_flags(o_nf, o_den);
                self.record_sanitize_flags(i_nf, i_den);

                let mixed = gains.outgoing * clean_outgoing + gains.incoming * clean_incoming;
                let (clean_mixed, m_nf, m_den) = sanitize_sample(mixed);
                self.record_sanitize_flags(m_nf, m_den);

                if let Some(slot) = out_channel.get_mut(frame) {
                    *slot = clean_mixed;
                }
            }
        }

        self.telemetry()
    }

    #[inline]
    pub fn telemetry(&self) -> LiveDspTelemetry {
        LiveDspTelemetry {
            effective_latency_samples: self.effective_latency_samples,
            bypassed_insert_count: self.bypassed_insert_count,
            active_bus: self.ab_switch.active_bus(),
            crossfade_progress: self.song_crossfader.progress(),
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            peak_delta_on_switch: self.peak_delta_on_switch,
        }
    }

    #[inline]
    pub const fn sanitized_denormal_count(&self) -> u64 {
        self.sanitized_denormal_count
    }

    pub fn reset(&mut self) {
        self.mode = LowLatencyMode::NormalPdc;
        self.effective_latency_samples = 0;
        self.bypassed_insert_count = 0;
        self.sanitized_non_finite_count = 0;
        self.sanitized_denormal_count = 0;
        self.peak_delta_on_switch = 0.0;
        self.song_crossfader.reset();
        self.ab_switch.reset();
        self.prev_ab_gains = self.ab_switch.current_gains();
        for sample in self.channel_scratch.iter_mut() {
            *sample = 0.0;
        }
    }

    #[inline]
    fn record_sanitize_flags(&mut self, was_non_finite: bool, was_denormal: bool) {
        if was_non_finite {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
        }
        if was_denormal {
            self.sanitized_denormal_count = self.sanitized_denormal_count.saturating_add(1);
        }
    }
}

#[inline]
fn read_sample_or_zero(buffers: &[&[f32]], ch: usize, frame: usize) -> f32 {
    if let Some(channel) = buffers.get(ch)
        && let Some(&sample) = channel.get(frame)
    {
        sample
    } else {
        0.0
    }
}

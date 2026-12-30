use thiserror::Error;
use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput, SILENCE_DBFS, linear_to_dbfs};

use crate::snapshot::{ChannelMeterSnapshot, MAX_METER_BUSES, MAX_METER_TRACKS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TelemetryConfigError {
    #[error("decimation_blocks must be greater than zero")]
    ZeroDecimationBlocks,
    #[error("sample_every_n_blocks must be greater than zero")]
    ZeroProfilerInterval,
    #[error("output firewall ceiling must be finite and positive")]
    InvalidCeiling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FirewallBlockStats {
    pub sanitized_non_finite: u64,
    pub clamped_samples: u64,
    pub total_samples: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct OutputSafetyFirewall {
    ceiling: f32,
    total_non_finite: u64,
    total_clamped: u64,
}

impl OutputSafetyFirewall {
    pub fn new(ceiling: f32) -> Result<Self, TelemetryConfigError> {
        if !ceiling.is_finite() || ceiling <= 0.0 {
            return Err(TelemetryConfigError::InvalidCeiling);
        }
        Ok(Self {
            ceiling,
            total_non_finite: 0,
            total_clamped: 0,
        })
    }

    pub const fn ceiling(&self) -> f32 {
        self.ceiling
    }

    pub const fn total_non_finite(&self) -> u64 {
        self.total_non_finite
    }

    pub const fn total_clamped(&self) -> u64 {
        self.total_clamped
    }

    pub fn reset(&mut self) {
        self.total_non_finite = 0;
        self.total_clamped = 0;
    }

    #[inline]
    pub fn sanitize_sample(&mut self, sample: f32) -> f32 {
        if !sample.is_finite() {
            self.total_non_finite = self.total_non_finite.saturating_add(1);
            return 0.0;
        }
        if sample > self.ceiling {
            self.total_clamped = self.total_clamped.saturating_add(1);
            return self.ceiling;
        }
        if sample < -self.ceiling {
            self.total_clamped = self.total_clamped.saturating_add(1);
            return -self.ceiling;
        }
        sample
    }

    pub fn sanitize_slice_in_place(&mut self, samples: &mut [f32]) -> FirewallBlockStats {
        let mut non_finite = 0_u64;
        let mut clamped = 0_u64;
        for sample in samples.iter_mut() {
            let v = *sample;
            if !v.is_finite() {
                *sample = 0.0;
                non_finite = non_finite.saturating_add(1);
            } else if v > self.ceiling {
                *sample = self.ceiling;
                clamped = clamped.saturating_add(1);
            } else if v < -self.ceiling {
                *sample = -self.ceiling;
                clamped = clamped.saturating_add(1);
            }
        }
        self.total_non_finite = self.total_non_finite.saturating_add(non_finite);
        self.total_clamped = self.total_clamped.saturating_add(clamped);
        FirewallBlockStats {
            sanitized_non_finite: non_finite,
            clamped_samples: clamped,
            total_samples: samples.len() as u64,
        }
    }

    pub fn sanitize_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> FirewallBlockStats {
        let frames = left.len().min(right.len());
        let left_stats = self.sanitize_slice_in_place(&mut left[..frames]);
        let right_stats = self.sanitize_slice_in_place(&mut right[..frames]);
        FirewallBlockStats {
            sanitized_non_finite: left_stats
                .sanitized_non_finite
                .saturating_add(right_stats.sanitized_non_finite),
            clamped_samples: left_stats
                .clamped_samples
                .saturating_add(right_stats.clamped_samples),
            total_samples: left_stats
                .total_samples
                .saturating_add(right_stats.total_samples),
        }
    }

    pub fn sanitize_block_output_in_place(&mut self, out: &mut BlockOutput) -> FirewallBlockStats {
        self.sanitize_stereo_in_place(
            &mut out.left[..BLOCK_FRAMES],
            &mut out.right[..BLOCK_FRAMES],
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearChannelAccumulator {
    pub id: u64,
    pub peak_l: f32,
    pub peak_r: f32,
    pub sum_sq_l: f64,
    pub sum_sq_r: f64,
    pub sample_count: u64,
    pub clipped: bool,
}

impl LinearChannelAccumulator {
    pub const fn empty() -> Self {
        Self {
            id: 0,
            peak_l: 0.0,
            peak_r: 0.0,
            sum_sq_l: 0.0,
            sum_sq_r: 0.0,
            sample_count: 0,
            clipped: false,
        }
    }

    #[inline]
    pub fn accumulate_stereo(&mut self, id: u64, left: &[f32], right: &[f32]) {
        self.id = id;
        let frames = left.len().min(right.len());
        for i in 0..frames {
            let l = left[i];
            let r = right[i];
            if l.is_finite() {
                let al = l.abs();
                if al > self.peak_l {
                    self.peak_l = al;
                }
                if al >= 1.0 {
                    self.clipped = true;
                }
                let l64 = f64::from(l);
                self.sum_sq_l += l64 * l64;
            }
            if r.is_finite() {
                let ar = r.abs();
                if ar > self.peak_r {
                    self.peak_r = ar;
                }
                if ar >= 1.0 {
                    self.clipped = true;
                }
                let r64 = f64::from(r);
                self.sum_sq_r += r64 * r64;
            }
        }
        self.sample_count = self.sample_count.saturating_add(frames as u64);
    }

    pub fn to_dbfs_snapshot(&self, silence_floor_dbfs: f32) -> ChannelMeterSnapshot {
        let rms_l = if self.sample_count > 0 {
            (self.sum_sq_l / (self.sample_count as f64)).sqrt()
        } else {
            0.0
        };
        let rms_r = if self.sample_count > 0 {
            (self.sum_sq_r / (self.sample_count as f64)).sqrt()
        } else {
            0.0
        };
        ChannelMeterSnapshot {
            id: self.id,
            peak_dbfs_l: linear_to_dbfs_clamped(f64::from(self.peak_l), silence_floor_dbfs),
            peak_dbfs_r: linear_to_dbfs_clamped(f64::from(self.peak_r), silence_floor_dbfs),
            rms_dbfs_l: linear_to_dbfs_clamped(rms_l, silence_floor_dbfs),
            rms_dbfs_r: linear_to_dbfs_clamped(rms_r, silence_floor_dbfs),
            clipped: self.clipped,
        }
    }
}

impl Default for LinearChannelAccumulator {
    fn default() -> Self {
        Self::empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearTelemetryFrame {
    pub sequence: u64,
    pub block_counter: u64,
    pub master_peak_l: f32,
    pub master_peak_r: f32,
    pub master_sum_sq_l: f64,
    pub master_sum_sq_r: f64,
    pub master_sample_count: u64,
    pub clip_count: u64,
    pub nan_inf_count: u64,
    pub track_count: u8,
    pub tracks: [LinearChannelAccumulator; MAX_METER_TRACKS],
    pub bus_count: u8,
    pub buses: [LinearChannelAccumulator; MAX_METER_BUSES],
    pub sampled_track_slot: u16,
    pub sampled_track_render_ns: u64,
}

impl LinearTelemetryFrame {
    pub const fn empty() -> Self {
        Self {
            sequence: 0,
            block_counter: 0,
            master_peak_l: 0.0,
            master_peak_r: 0.0,
            master_sum_sq_l: 0.0,
            master_sum_sq_r: 0.0,
            master_sample_count: 0,
            clip_count: 0,
            nan_inf_count: 0,
            track_count: 0,
            tracks: [LinearChannelAccumulator::empty(); MAX_METER_TRACKS],
            bus_count: 0,
            buses: [LinearChannelAccumulator::empty(); MAX_METER_BUSES],
            sampled_track_slot: 0,
            sampled_track_render_ns: 0,
        }
    }
}

impl Default for LinearTelemetryFrame {
    fn default() -> Self {
        Self::empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecimatedDbfsTelemetry {
    pub sequence: u64,
    pub block_counter: u64,
    pub master_peak_dbfs_l: f32,
    pub master_peak_dbfs_r: f32,
    pub master_rms_dbfs_l: f32,
    pub master_rms_dbfs_r: f32,
    pub clip_count: u64,
    pub nan_inf_count: u64,
    pub track_count: u8,
    pub track_meters: [ChannelMeterSnapshot; MAX_METER_TRACKS],
    pub bus_count: u8,
    pub bus_meters: [ChannelMeterSnapshot; MAX_METER_BUSES],
    pub sampled_track_slot: u16,
    pub sampled_track_render_us: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct DecimatedTelemetryConfig {
    pub decimation_blocks: u32,
    pub silence_floor_dbfs: f32,
}

impl DecimatedTelemetryConfig {
    pub fn new(
        decimation_blocks: u32,
        silence_floor_dbfs: f32,
    ) -> Result<Self, TelemetryConfigError> {
        if decimation_blocks == 0 {
            return Err(TelemetryConfigError::ZeroDecimationBlocks);
        }
        Ok(Self {
            decimation_blocks,
            silence_floor_dbfs,
        })
    }
}

pub struct RtLinearTelemetryCollector {
    decimation_blocks: u32,
    blocks_in_window: u32,
    sequence: u64,
    block_counter: u64,
    staging: LinearTelemetryFrame,
    tx: Input<LinearTelemetryFrame>,
}

pub struct DecimatedTelemetryConsumer {
    silence_floor_dbfs: f32,
    rx: Output<LinearTelemetryFrame>,
}

pub fn create_decimated_telemetry_channel(
    config: DecimatedTelemetryConfig,
) -> (RtLinearTelemetryCollector, DecimatedTelemetryConsumer) {
    let (tx, rx) = TripleBuffer::new(&LinearTelemetryFrame::empty()).split();
    (
        RtLinearTelemetryCollector {
            decimation_blocks: config.decimation_blocks,
            blocks_in_window: 0,
            sequence: 0,
            block_counter: 0,
            staging: LinearTelemetryFrame::empty(),
            tx,
        },
        DecimatedTelemetryConsumer {
            silence_floor_dbfs: config.silence_floor_dbfs,
            rx,
        },
    )
}

impl RtLinearTelemetryCollector {
    #[inline]
    pub fn accumulate_master_stereo(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len());
        for i in 0..frames {
            let l = left[i];
            let r = right[i];
            if l.is_finite() {
                let al = l.abs();
                if al > self.staging.master_peak_l {
                    self.staging.master_peak_l = al;
                }
                if al >= 1.0 {
                    self.staging.clip_count = self.staging.clip_count.saturating_add(1);
                }
                let l64 = f64::from(l);
                self.staging.master_sum_sq_l += l64 * l64;
            } else {
                self.staging.nan_inf_count = self.staging.nan_inf_count.saturating_add(1);
            }

            if r.is_finite() {
                let ar = r.abs();
                if ar > self.staging.master_peak_r {
                    self.staging.master_peak_r = ar;
                }
                if ar >= 1.0 {
                    self.staging.clip_count = self.staging.clip_count.saturating_add(1);
                }
                let r64 = f64::from(r);
                self.staging.master_sum_sq_r += r64 * r64;
            } else {
                self.staging.nan_inf_count = self.staging.nan_inf_count.saturating_add(1);
            }
        }
        self.staging.master_sample_count = self
            .staging
            .master_sample_count
            .saturating_add(frames as u64);
    }

    #[inline]
    pub fn accumulate_track_stereo(&mut self, slot: usize, id: u64, left: &[f32], right: &[f32]) {
        if slot >= MAX_METER_TRACKS {
            return;
        }
        self.staging.tracks[slot].accumulate_stereo(id, left, right);
        let needed = (slot + 1) as u8;
        if needed > self.staging.track_count {
            self.staging.track_count = needed;
        }
    }

    #[inline]
    pub fn accumulate_bus_stereo(&mut self, slot: usize, id: u64, left: &[f32], right: &[f32]) {
        if slot >= MAX_METER_BUSES {
            return;
        }
        self.staging.buses[slot].accumulate_stereo(id, left, right);
        let needed = (slot + 1) as u8;
        if needed > self.staging.bus_count {
            self.staging.bus_count = needed;
        }
    }

    #[inline]
    pub fn record_sampled_track_timing(&mut self, slot: u16, render_ns: u64) {
        self.staging.sampled_track_slot = slot;
        self.staging.sampled_track_render_ns = render_ns;
    }

    #[inline]
    pub fn finish_block(&mut self) -> bool {
        self.block_counter = self.block_counter.saturating_add(1);
        self.blocks_in_window = self.blocks_in_window.saturating_add(1);
        if self.blocks_in_window < self.decimation_blocks {
            return false;
        }
        self.publish_now();
        true
    }

    #[inline]
    pub fn publish_now(&mut self) {
        self.sequence = self.sequence.saturating_add(1);
        self.staging.sequence = self.sequence;
        self.staging.block_counter = self.block_counter;
        self.tx.write(self.staging);
        self.blocks_in_window = 0;

        let preserved_clips = self.staging.clip_count;
        let preserved_nan_inf = self.staging.nan_inf_count;
        self.staging = LinearTelemetryFrame::empty();
        self.staging.clip_count = preserved_clips;
        self.staging.nan_inf_count = preserved_nan_inf;
    }

    pub const fn published_sequence(&self) -> u64 {
        self.sequence
    }
}

impl DecimatedTelemetryConsumer {
    pub fn read_latest_linear(&mut self) -> LinearTelemetryFrame {
        *self.rx.read()
    }

    pub fn read_latest_dbfs(&mut self) -> DecimatedDbfsTelemetry {
        let frame = *self.rx.read();
        let master_rms_l = if frame.master_sample_count > 0 {
            (frame.master_sum_sq_l / (frame.master_sample_count as f64)).sqrt()
        } else {
            0.0
        };
        let master_rms_r = if frame.master_sample_count > 0 {
            (frame.master_sum_sq_r / (frame.master_sample_count as f64)).sqrt()
        } else {
            0.0
        };

        let mut track_meters = [ChannelMeterSnapshot::silent(); MAX_METER_TRACKS];
        let track_limit = usize::from(frame.track_count).min(MAX_METER_TRACKS);
        for (dst, src) in track_meters[..track_limit]
            .iter_mut()
            .zip(frame.tracks[..track_limit].iter())
        {
            *dst = src.to_dbfs_snapshot(self.silence_floor_dbfs);
        }

        let mut bus_meters = [ChannelMeterSnapshot::silent(); MAX_METER_BUSES];
        let bus_limit = usize::from(frame.bus_count).min(MAX_METER_BUSES);
        for (dst, src) in bus_meters[..bus_limit]
            .iter_mut()
            .zip(frame.buses[..bus_limit].iter())
        {
            *dst = src.to_dbfs_snapshot(self.silence_floor_dbfs);
        }

        DecimatedDbfsTelemetry {
            sequence: frame.sequence,
            block_counter: frame.block_counter,
            master_peak_dbfs_l: linear_to_dbfs_clamped(
                f64::from(frame.master_peak_l),
                self.silence_floor_dbfs,
            ),
            master_peak_dbfs_r: linear_to_dbfs_clamped(
                f64::from(frame.master_peak_r),
                self.silence_floor_dbfs,
            ),
            master_rms_dbfs_l: linear_to_dbfs_clamped(master_rms_l, self.silence_floor_dbfs),
            master_rms_dbfs_r: linear_to_dbfs_clamped(master_rms_r, self.silence_floor_dbfs),
            clip_count: frame.clip_count,
            nan_inf_count: frame.nan_inf_count,
            track_count: frame.track_count,
            track_meters,
            bus_count: frame.bus_count,
            bus_meters,
            sampled_track_slot: frame.sampled_track_slot,
            sampled_track_render_us: (frame.sampled_track_render_ns as f32) / 1_000.0,
        }
    }
}

fn linear_to_dbfs_clamped(linear: f64, silence_floor_dbfs: f32) -> f32 {
    if !linear.is_finite() || linear <= 0.0 {
        return silence_floor_dbfs.max(SILENCE_DBFS as f32);
    }
    (linear_to_dbfs(linear) as f32).max(silence_floor_dbfs)
}

#[derive(Debug, Clone, Copy)]
pub struct RoundRobinTrackProfiler {
    sample_every_n_blocks: u32,
    blocks_until_sample: u32,
    next_track_cursor: usize,
    ema_render_ns: [f32; MAX_METER_TRACKS],
}

impl RoundRobinTrackProfiler {
    pub fn new(sample_every_n_blocks: u32) -> Result<Self, TelemetryConfigError> {
        if sample_every_n_blocks == 0 {
            return Err(TelemetryConfigError::ZeroProfilerInterval);
        }
        Ok(Self {
            sample_every_n_blocks,
            blocks_until_sample: 0,
            next_track_cursor: 0,
            ema_render_ns: [0.0; MAX_METER_TRACKS],
        })
    }

    #[inline]
    pub fn select_track_for_block(&mut self, track_count: usize) -> Option<usize> {
        if track_count == 0 {
            return None;
        }
        if self.blocks_until_sample > 0 {
            self.blocks_until_sample -= 1;
            return None;
        }
        self.blocks_until_sample = self.sample_every_n_blocks.saturating_sub(1);
        let selected = self.next_track_cursor % track_count;
        self.next_track_cursor = (selected + 1) % track_count;
        Some(selected)
    }

    #[inline]
    pub fn record_track_ns(&mut self, track_slot: usize, elapsed_ns: u64) {
        if track_slot >= MAX_METER_TRACKS {
            return;
        }
        let measured = elapsed_ns as f32;
        let prev = self.ema_render_ns[track_slot];
        self.ema_render_ns[track_slot] = if prev == 0.0 {
            measured
        } else {
            prev * 0.75 + measured * 0.25
        };
    }

    #[inline]
    pub fn track_render_us(&self, track_slot: usize) -> f32 {
        if track_slot >= MAX_METER_TRACKS {
            return 0.0;
        }
        self.ema_render_ns[track_slot] / 1_000.0
    }

    pub fn reset(&mut self) {
        self.blocks_until_sample = 0;
        self.next_track_cursor = 0;
        self.ema_render_ns = [0.0; MAX_METER_TRACKS];
    }
}

#[cfg(test)]
mod tests {
    use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput, SILENCE_DBFS};

    use super::{
        DecimatedTelemetryConfig, OutputSafetyFirewall, RoundRobinTrackProfiler,
        TelemetryConfigError, create_decimated_telemetry_channel,
    };
    use crate::rt_safety::alloc_guard::RtZeroAllocVerifier;

    #[test]
    fn firewall_sanitizes_nan_inf_and_out_of_range_samples_in_place() {
        let Ok(mut firewall) = OutputSafetyFirewall::new(1.0) else {
            return;
        };
        let mut samples = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 4.0, -4.0, 0.25];

        let run_res = RtZeroAllocVerifier::run(|| firewall.sanitize_slice_in_place(&mut samples));
        assert!(run_res.is_ok());
        if let Ok((stats, snap)) = run_res {
            assert_eq!(snap.alloc_calls, 0);
            assert_eq!(snap.alloc_bytes, 0);
            assert_eq!(stats.sanitized_non_finite, 3);
            assert_eq!(stats.clamped_samples, 2);
            assert_eq!(stats.total_samples, 6);
        }

        for s in samples {
            assert!(s.is_finite());
            assert!((-1.0..=1.0).contains(&s));
        }
        assert_eq!(samples[0], 0.0);
        assert_eq!(samples[1], 0.0);
        assert_eq!(samples[2], 0.0);
        assert_eq!(samples[3], 1.0);
        assert_eq!(samples[4], -1.0);
        assert!((samples[5] - 0.25).abs() < 1e-7);
    }

    #[test]
    fn firewall_sanitizes_block_output_in_place() {
        let Ok(mut firewall) = OutputSafetyFirewall::new(1.0) else {
            return;
        };
        let mut out = BlockOutput::zeroed();
        out.left[0] = f32::NAN;
        out.left[1] = f32::INFINITY;
        out.left[2] = f32::NEG_INFINITY;
        out.left[3] = 4.0;
        out.left[4] = -4.0;
        out.right[0] = f32::NAN;
        out.right[1] = 4.0;

        let stats = firewall.sanitize_block_output_in_place(&mut out);
        assert_eq!(stats.sanitized_non_finite, 4);
        assert_eq!(stats.clamped_samples, 3);
        for i in 0..BLOCK_FRAMES {
            assert!(out.left[i].is_finite());
            assert!(out.right[i].is_finite());
            assert!((-1.0..=1.0).contains(&out.left[i]));
            assert!((-1.0..=1.0).contains(&out.right[i]));
        }
    }

    #[test]
    fn decimated_telemetry_collects_linear_on_rt_and_converts_dbfs_on_consumer() {
        let Ok(cfg) = DecimatedTelemetryConfig::new(4, SILENCE_DBFS as f32) else {
            return;
        };
        let (mut collector, mut consumer) = create_decimated_telemetry_channel(cfg);
        let left = [0.5_f32; 128];
        let right = [0.25_f32; 128];

        let rt_res = RtZeroAllocVerifier::run(|| {
            let mut publish_count = 0_u32;
            for _ in 0..4 {
                collector.accumulate_master_stereo(&left, &right);
                collector.accumulate_track_stereo(0, 7, &left, &right);
                collector.accumulate_bus_stereo(0, 99, &left, &right);
                if collector.finish_block() {
                    publish_count += 1;
                }
            }
            publish_count
        });

        assert!(rt_res.is_ok());
        if let Ok((publishes, snap)) = rt_res {
            assert_eq!(publishes, 1);
            assert_eq!(snap.alloc_calls, 0);
            assert_eq!(snap.alloc_bytes, 0);
        }

        let dbfs = consumer.read_latest_dbfs();
        assert_eq!(dbfs.sequence, 1);
        assert_eq!(dbfs.block_counter, 4);
        assert!((dbfs.master_peak_dbfs_l - (-6.0206)).abs() < 0.01);
        assert!((dbfs.master_peak_dbfs_r - (-12.0412)).abs() < 0.01);
        assert!((dbfs.master_rms_dbfs_l - (-6.0206)).abs() < 0.01);
        assert_eq!(dbfs.track_count, 1);
        assert_eq!(dbfs.track_meters[0].id, 7);
        assert_eq!(dbfs.bus_count, 1);
        assert_eq!(dbfs.bus_meters[0].id, 99);
    }

    #[test]
    fn round_robin_profiler_caps_sampling_to_at_most_one_track_per_block() {
        let Ok(mut profiler) = RoundRobinTrackProfiler::new(2) else {
            return;
        };
        let mut selected_slots = [None; 6];
        for slot in &mut selected_slots {
            *slot = profiler.select_track_for_block(3);
            if let Some(track) = *slot {
                profiler.record_track_ns(track, 12_500);
            }
        }
        assert_eq!(
            selected_slots,
            [Some(0), None, Some(1), None, Some(2), None]
        );
        assert!((profiler.track_render_us(0) - 12.5).abs() < 1e-4);
        assert!((profiler.track_render_us(1) - 12.5).abs() < 1e-4);
        assert!((profiler.track_render_us(2) - 12.5).abs() < 1e-4);
    }

    #[test]
    fn rejects_invalid_telemetry_configs() {
        assert_eq!(
            DecimatedTelemetryConfig::new(0, -120.0).err(),
            Some(TelemetryConfigError::ZeroDecimationBlocks)
        );
        assert_eq!(
            RoundRobinTrackProfiler::new(0).err(),
            Some(TelemetryConfigError::ZeroProfilerInterval)
        );
        assert_eq!(
            OutputSafetyFirewall::new(0.0).err(),
            Some(TelemetryConfigError::InvalidCeiling)
        );
        assert_eq!(
            OutputSafetyFirewall::new(f32::NAN).err(),
            Some(TelemetryConfigError::InvalidCeiling)
        );
    }
}

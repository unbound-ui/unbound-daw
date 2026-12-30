use core::f32::consts::FRAC_PI_2;

use thiserror::Error;
use unbound_daw_core::disk_stream_cache::STREAM_BLOCK_FRAMES;

use crate::stream_prefetch_dsp::ring::{PreallocatedBlockRing, PrerollBank, sanitize_rt_sample};
use crate::stream_prefetch_dsp::{
    DEFAULT_CROSSFADE_FRAMES, DEFAULT_PREFETCH_RING_SLOTS, DEFAULT_PREROLL_SLOT_COUNT,
    DEFAULT_UNDERRUN_FADE_FRAMES,
};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum StreamAdapterError {
    #[error("流式适配器配置参数必须大于零")]
    InvalidConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtStreamAdapterConfig {
    pub block_frames: usize,
    pub ring_slots: usize,
    pub preroll_slots: usize,
    pub crossfade_frames: usize,
    pub underrun_fade_frames: usize,
}

impl Default for RtStreamAdapterConfig {
    fn default() -> Self {
        Self {
            block_frames: STREAM_BLOCK_FRAMES,
            ring_slots: DEFAULT_PREFETCH_RING_SLOTS,
            preroll_slots: DEFAULT_PREROLL_SLOT_COUNT,
            crossfade_frames: DEFAULT_CROSSFADE_FRAMES,
            underrun_fade_frames: DEFAULT_UNDERRUN_FADE_FRAMES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekOutcome {
    PrerollHit { slot_index: usize },
    PrerollMissFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RtStreamReadReport {
    pub frames_written: usize,
    pub frames_from_stream: usize,
    pub frames_from_preroll: usize,
    pub frames_underrun: usize,
    pub crossfaded_frames: usize,
    pub total_underrun_events: u64,
    pub cursor_frame_after: u64,
}

#[derive(Debug, Clone)]
pub struct RtStreamPrefetchAdapter {
    config: RtStreamAdapterConfig,
    ring: PreallocatedBlockRing,
    preroll: PrerollBank,
    cursor_frame: u64,
    active_preroll_slot: Option<usize>,
    last_out_l: f32,
    last_out_r: f32,
    fade_in_remaining: usize,
    fade_out_remaining: usize,
    in_underrun: bool,
    underrun_events: u64,
    crossfade_origin_l: f32,
    crossfade_origin_r: f32,
    crossfade_remaining: usize,
}

impl RtStreamPrefetchAdapter {
    pub fn new(config: RtStreamAdapterConfig) -> Result<Self, StreamAdapterError> {
        if config.block_frames == 0 || config.ring_slots == 0 || config.preroll_slots == 0 {
            return Err(StreamAdapterError::InvalidConfig);
        }
        Ok(Self {
            ring: PreallocatedBlockRing::new(config.ring_slots, config.block_frames),
            preroll: PrerollBank::new(config.preroll_slots, config.block_frames),
            config,
            cursor_frame: 0,
            active_preroll_slot: None,
            last_out_l: 0.0,
            last_out_r: 0.0,
            fade_in_remaining: 0,
            fade_out_remaining: 0,
            in_underrun: false,
            underrun_events: 0,
            crossfade_origin_l: 0.0,
            crossfade_origin_r: 0.0,
            crossfade_remaining: 0,
        })
    }

    #[must_use]
    pub const fn cursor_frame(&self) -> u64 {
        self.cursor_frame
    }

    #[must_use]
    pub const fn underrun_events(&self) -> u64 {
        self.underrun_events
    }

    #[must_use]
    pub fn queued_blocks(&self) -> usize {
        self.ring.len()
    }

    pub fn push_prefetched_block(&mut self, start_frame: u64, left: &[f32], right: &[f32]) -> bool {
        self.ring.push_block(start_frame, left, right)
    }

    pub fn register_preroll_block(
        &mut self,
        slot_index: usize,
        start_frame: u64,
        left: &[f32],
        right: &[f32],
    ) -> bool {
        self.preroll
            .register_preroll(slot_index, start_frame, left, right)
    }

    pub fn request_seek(&mut self, target_frame: u64) -> SeekOutcome {
        self.cursor_frame = target_frame;
        self.crossfade_origin_l = self.last_out_l;
        self.crossfade_origin_r = self.last_out_r;
        self.crossfade_remaining = self.config.crossfade_frames;

        if let Some(slot_index) = self.preroll.find_slot_for_frame(target_frame) {
            self.active_preroll_slot = Some(slot_index);
            self.in_underrun = false;
            self.fade_out_remaining = 0;
            SeekOutcome::PrerollHit { slot_index }
        } else {
            self.active_preroll_slot = None;
            SeekOutcome::PrerollMissFallback
        }
    }

    pub fn read_frames(
        &mut self,
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> RtStreamReadReport {
        let total = out_left.len().min(out_right.len());
        let mut report = RtStreamReadReport {
            frames_written: total,
            ..RtStreamReadReport::default()
        };

        for idx in 0..total {
            let sample_opt = self.read_single_frame_source(&mut report);
            let (raw_l, raw_r) = match sample_opt {
                Some((l, r)) => {
                    if self.in_underrun {
                        self.in_underrun = false;
                        self.fade_in_remaining = self.config.underrun_fade_frames;
                    }
                    self.fade_out_remaining = 0;
                    self.cursor_frame = self.cursor_frame.saturating_add(1);
                    (l, r)
                }
                None => {
                    if !self.in_underrun {
                        self.in_underrun = true;
                        self.underrun_events = self.underrun_events.saturating_add(1);
                        self.fade_out_remaining = self.config.underrun_fade_frames;
                    }
                    report.frames_underrun = report.frames_underrun.saturating_add(1);
                    let fade_gain =
                        if self.fade_out_remaining > 0 && self.config.underrun_fade_frames > 0 {
                            let gain = self.fade_out_remaining as f32
                                / self.config.underrun_fade_frames as f32;
                            self.fade_out_remaining -= 1;
                            gain
                        } else {
                            0.0
                        };
                    (self.last_out_l * fade_gain, self.last_out_r * fade_gain)
                }
            };

            let (mut out_l, mut out_r) = (sanitize_rt_sample(raw_l), sanitize_rt_sample(raw_r));

            if self.fade_in_remaining > 0 && self.config.underrun_fade_frames > 0 {
                let done = self
                    .config
                    .underrun_fade_frames
                    .saturating_sub(self.fade_in_remaining)
                    .saturating_add(1);
                let gain = (done as f32 / self.config.underrun_fade_frames as f32).clamp(0.0, 1.0);
                out_l *= gain;
                out_r *= gain;
                self.fade_in_remaining -= 1;
            }

            if self.crossfade_remaining > 0 && self.config.crossfade_frames > 0 {
                let done = self
                    .config
                    .crossfade_frames
                    .saturating_sub(self.crossfade_remaining)
                    .saturating_add(1);
                let t = (done as f32 / self.config.crossfade_frames as f32).clamp(0.0, 1.0);
                let angle = t * FRAC_PI_2;
                let fade_out = angle.cos();
                let fade_in = angle.sin();
                out_l = sanitize_rt_sample(self.crossfade_origin_l * fade_out + out_l * fade_in);
                out_r = sanitize_rt_sample(self.crossfade_origin_r * fade_out + out_r * fade_in);
                self.crossfade_remaining -= 1;
                report.crossfaded_frames = report.crossfaded_frames.saturating_add(1);
            }

            out_left[idx] = out_l;
            out_right[idx] = out_r;
            self.last_out_l = out_l;
            self.last_out_r = out_r;
        }

        report.total_underrun_events = self.underrun_events;
        report.cursor_frame_after = self.cursor_frame;
        report
    }

    fn read_single_frame_source(&mut self, report: &mut RtStreamReadReport) -> Option<(f32, f32)> {
        if let Some(slot_index) = self.active_preroll_slot {
            if let Some(block) = self.preroll.get_slot(slot_index)
                && block.contains_frame(self.cursor_frame)
            {
                let offset = (self.cursor_frame - block.start_frame) as usize;
                report.frames_from_preroll = report.frames_from_preroll.saturating_add(1);
                return Some(block.sample_at(offset));
            }
            self.active_preroll_slot = None;
        }

        while let Some(front) = self.ring.front() {
            let block_end = front.start_frame.saturating_add(front.valid_frames as u64);
            if self.cursor_frame >= block_end {
                self.ring.pop_front();
                continue;
            }
            if self.cursor_frame < front.start_frame {
                return None;
            }
            let offset = (self.cursor_frame - front.start_frame) as usize;
            let sample = front.sample_at(offset);
            report.frames_from_stream = report.frames_from_stream.saturating_add(1);
            return Some(sample);
        }

        None
    }
}

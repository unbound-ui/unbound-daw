use unbound_daw_core::timebase::PPQ;

use super::config::{
    RtClipDescriptor, SESSION_MAX_TRACKS, SessionQuantizeGrid, clamp_crossfade_samples,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduledSlotAction {
    Launch {
        clip: RtClipDescriptor,
        legato: bool,
        crossfade_samples: usize,
    },
    Stop {
        crossfade_samples: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingSlotEvent {
    pub track_slot: u8,
    pub target_sample: u64,
    pub target_tick: u64,
    pub fire_by_tick: bool,
    pub action: ScheduledSlotAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleAccurateLaunchScheduler {
    pending: [Option<PendingSlotEvent>; SESSION_MAX_TRACKS],
}

impl Default for SampleAccurateLaunchScheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl SampleAccurateLaunchScheduler {
    pub const fn new() -> Self {
        Self {
            pending: [None; SESSION_MAX_TRACKS],
        }
    }

    pub fn reset(&mut self) {
        self.pending = [None; SESSION_MAX_TRACKS];
    }

    pub const fn compute_quantized_target_tick(
        current_tick: u64,
        quantize: SessionQuantizeGrid,
        global_quantize: SessionQuantizeGrid,
        time_sig_num: u8,
        time_sig_den: u8,
    ) -> u64 {
        let effective = quantize.effective(global_quantize);
        let q_ticks = effective.ticks(time_sig_num, time_sig_den);
        match current_tick.checked_div(q_ticks) {
            Some(quotient) => quotient.saturating_add(1).saturating_mul(q_ticks),
            None => current_tick,
        }
    }

    pub fn estimate_samples_to_tick(
        current_tick: u64,
        target_tick: u64,
        current_bpm: f64,
        sample_rate_hz: u32,
    ) -> u64 {
        if target_tick <= current_tick {
            return 0;
        }
        let delta_ticks = target_tick.saturating_sub(current_tick);
        let safe_bpm = if current_bpm.is_finite() {
            current_bpm.clamp(20.0, 400.0)
        } else {
            120.0
        };
        let safe_sr = f64::from(sample_rate_hz.max(8_000));
        let samples_per_tick = (60.0 * safe_sr) / (safe_bpm * (PPQ as f64));
        let est = (delta_ticks as f64 * samples_per_tick).round();
        if est.is_finite() && est >= 0.0 {
            est as u64
        } else {
            0
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn schedule_quantized(
        &mut self,
        track_slot: u8,
        action: ScheduledSlotAction,
        quantize: SessionQuantizeGrid,
        global_quantize: SessionQuantizeGrid,
        current_abs_sample: u64,
        current_tick: u64,
        current_bpm: f64,
        sample_rate_hz: u32,
        time_sig_num: u8,
        time_sig_den: u8,
    ) -> bool {
        let idx = usize::from(track_slot);
        if idx >= SESSION_MAX_TRACKS {
            return false;
        }
        let effective = quantize.effective(global_quantize);
        let q_ticks = effective.ticks(time_sig_num, time_sig_den);
        if q_ticks == 0 {
            self.pending[idx] = Some(PendingSlotEvent {
                track_slot,
                target_sample: current_abs_sample,
                target_tick: current_tick,
                fire_by_tick: false,
                action,
            });
        } else {
            let target_tick = Self::compute_quantized_target_tick(
                current_tick,
                quantize,
                global_quantize,
                time_sig_num,
                time_sig_den,
            );
            let delta_samples = Self::estimate_samples_to_tick(
                current_tick,
                target_tick,
                current_bpm,
                sample_rate_hz,
            );
            self.pending[idx] = Some(PendingSlotEvent {
                track_slot,
                target_sample: current_abs_sample.saturating_add(delta_samples),
                target_tick,
                fire_by_tick: true,
                action,
            });
        }
        true
    }

    pub fn schedule_at_exact_sample(
        &mut self,
        track_slot: u8,
        target_sample: u64,
        target_tick: u64,
        action: ScheduledSlotAction,
    ) -> bool {
        let idx = usize::from(track_slot);
        if idx >= SESSION_MAX_TRACKS {
            return false;
        }
        self.pending[idx] = Some(PendingSlotEvent {
            track_slot,
            target_sample,
            target_tick,
            fire_by_tick: false,
            action,
        });
        true
    }

    pub fn cancel_track(&mut self, track_slot: u8) {
        let idx = usize::from(track_slot);
        if idx < SESSION_MAX_TRACKS {
            self.pending[idx] = None;
        }
    }

    pub fn peek(&self, track_slot: u8) -> Option<PendingSlotEvent> {
        let idx = usize::from(track_slot);
        if idx < SESSION_MAX_TRACKS {
            self.pending[idx]
        } else {
            None
        }
    }

    #[inline]
    pub fn take_due(
        &mut self,
        track_slot: usize,
        abs_sample: u64,
        current_tick: u64,
    ) -> Option<ScheduledSlotAction> {
        if track_slot >= SESSION_MAX_TRACKS {
            return None;
        }
        let event = self.pending[track_slot]?;
        let is_due = if event.fire_by_tick {
            current_tick >= event.target_tick
        } else {
            abs_sample >= event.target_sample
        };
        if is_due {
            self.pending[track_slot] = None;
            Some(event.action)
        } else {
            None
        }
    }

    pub fn countdown_samples(
        &self,
        track_slot: usize,
        abs_sample: u64,
        current_tick: u64,
        current_bpm: f64,
        sample_rate_hz: u32,
    ) -> u64 {
        if track_slot >= SESSION_MAX_TRACKS {
            return 0;
        }
        let Some(event) = self.pending[track_slot] else {
            return 0;
        };
        if event.fire_by_tick {
            Self::estimate_samples_to_tick(
                current_tick,
                event.target_tick,
                current_bpm,
                sample_rate_hz,
            )
        } else {
            event.target_sample.saturating_sub(abs_sample)
        }
    }

    pub fn countdown_beats(
        &self,
        track_slot: usize,
        current_tick: u64,
        abs_sample: u64,
        current_bpm: f64,
        sample_rate_hz: u32,
    ) -> f32 {
        if track_slot >= SESSION_MAX_TRACKS {
            return 0.0;
        }
        let Some(event) = self.pending[track_slot] else {
            return 0.0;
        };
        if event.fire_by_tick {
            let delta = event.target_tick.saturating_sub(current_tick);
            (delta as f64 / (PPQ as f64)) as f32
        } else {
            let rem_samples = event.target_sample.saturating_sub(abs_sample);
            let safe_bpm = if current_bpm.is_finite() {
                current_bpm.clamp(20.0, 400.0)
            } else {
                120.0
            };
            let safe_sr = f64::from(sample_rate_hz.max(8_000));
            ((rem_samples as f64) * safe_bpm / (60.0 * safe_sr)) as f32
        }
    }

    pub fn queued_count(&self) -> u8 {
        let mut count = 0_u8;
        let mut i = 0;
        while i < SESSION_MAX_TRACKS {
            if self.pending[i].is_some() {
                count = count.saturating_add(1);
            }
            i += 1;
        }
        count
    }

    pub const fn resolve_crossfade_samples(requested: u16, default_samples: usize) -> usize {
        if requested == 0 {
            clamp_crossfade_samples(default_samples)
        } else {
            clamp_crossfade_samples(requested as usize)
        }
    }
}

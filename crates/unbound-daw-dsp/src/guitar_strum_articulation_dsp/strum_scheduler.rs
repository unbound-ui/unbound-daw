use crate::{DeterministicRng, RenderSeed};

pub const MAX_STRUM_STRINGS: usize = 8;
pub const MAX_PENDING_STRUM_EVENTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickDirection {
    Downstroke,
    Upstroke,
    Alternate,
    Fingerstyle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrumHumanizeParams {
    pub strum_spread_ms: f32,
    pub acceleration_curve: f32,
    pub timing_jitter_ms: f32,
    pub velocity_jitter: f32,
    pub pick_angle_brightness: f32,
    pub pick_direction: PickDirection,
}

impl Default for StrumHumanizeParams {
    fn default() -> Self {
        Self {
            strum_spread_ms: 24.0,
            acceleration_curve: 1.15,
            timing_jitter_ms: 0.0,
            velocity_jitter: 0.0,
            pick_angle_brightness: 0.5,
            pick_direction: PickDirection::Downstroke,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScheduledStringTrigger {
    pub string_index: u8,
    pub fret: u8,
    pub sample_offset_in_block: u32,
    pub humanized_velocity: f32,
    pub pitch_ratio: f32,
    pub pick_direction: PickDirection,
}

impl Default for ScheduledStringTrigger {
    fn default() -> Self {
        Self {
            string_index: 0,
            fret: 0,
            sample_offset_in_block: 0,
            humanized_velocity: 0.0,
            pitch_ratio: 1.0,
            pick_direction: PickDirection::Downstroke,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrumPendingTrigger {
    pub string_index: u8,
    pub fret: u8,
    pub remaining_samples: u64,
    pub sequence_order: u64,
    pub humanized_velocity: f32,
    pub pitch_ratio: f32,
    pub pick_direction: PickDirection,
}

impl Default for StrumPendingTrigger {
    fn default() -> Self {
        Self {
            string_index: 0,
            fret: 0,
            remaining_samples: 0,
            sequence_order: 0,
            humanized_velocity: 0.0,
            pitch_ratio: 1.0,
            pick_direction: PickDirection::Downstroke,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StrumScheduler {
    queue: [StrumPendingTrigger; MAX_PENDING_STRUM_EVENTS],
    len: usize,
    sample_rate: f32,
    params: StrumHumanizeParams,
    seed: RenderSeed,
    rng: DeterministicRng,
    alternate_is_down: bool,
    active_string_mask: u8,
    next_sequence: u64,
}

impl StrumScheduler {
    pub fn new(sample_rate: f32, seed: RenderSeed) -> Self {
        let safe_sr = sanitize_sample_rate(sample_rate);
        Self {
            queue: [StrumPendingTrigger::default(); MAX_PENDING_STRUM_EVENTS],
            len: 0,
            sample_rate: safe_sr,
            params: StrumHumanizeParams::default(),
            seed,
            rng: DeterministicRng::derive(seed, 0x5354_5255_4D5F_3637),
            alternate_is_down: true,
            active_string_mask: 0,
            next_sequence: 0,
        }
    }

    pub fn reset(&mut self) {
        self.len = 0;
        self.rng = DeterministicRng::derive(self.seed, 0x5354_5255_4D5F_3637);
        self.alternate_is_down = true;
        self.active_string_mask = 0;
        self.next_sequence = 0;
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
    }

    pub fn set_params(&mut self, params: StrumHumanizeParams) {
        self.params = StrumHumanizeParams {
            strum_spread_ms: clamp_finite(params.strum_spread_ms, 0.0, 500.0, 24.0),
            acceleration_curve: clamp_finite(params.acceleration_curve, 0.25, 4.0, 1.0),
            timing_jitter_ms: clamp_finite(params.timing_jitter_ms, 0.0, 50.0, 0.0),
            velocity_jitter: clamp_finite(params.velocity_jitter, 0.0, 0.5, 0.0),
            pick_angle_brightness: clamp_finite(params.pick_angle_brightness, 0.0, 1.0, 0.5),
            pick_direction: params.pick_direction,
        };
    }

    pub const fn params(&self) -> StrumHumanizeParams {
        self.params
    }

    pub const fn pending_len(&self) -> usize {
        self.len
    }

    pub const fn active_string_mask(&self) -> u8 {
        self.active_string_mask
    }

    pub fn trigger_chord_strum(
        &mut self,
        frets: [Option<u8>; MAX_STRUM_STRINGS],
        string_count: u8,
        base_velocity: f32,
        direction: PickDirection,
    ) -> usize {
        let count = usize::from(string_count).clamp(1, MAX_STRUM_STRINGS);
        let safe_vel = clamp_finite(base_velocity, 0.01, 1.0, 0.8);

        let mut active_strings = [(0_u8, 0_u8); MAX_STRUM_STRINGS];
        let mut active_count = 0_usize;
        for (idx, fret_opt) in frets.iter().enumerate().take(count) {
            if let Some(fret) = fret_opt {
                let clamped_fret = (*fret).min(24);
                active_strings[active_count] = (idx as u8, clamped_fret);
                active_count += 1;
            }
        }

        if active_count == 0 {
            return 0;
        }

        let (ordered_reverse, emitted_direction) = match direction {
            PickDirection::Downstroke => (false, PickDirection::Downstroke),
            PickDirection::Upstroke => (true, PickDirection::Upstroke),
            PickDirection::Alternate => {
                let is_down = self.alternate_is_down;
                self.alternate_is_down = !self.alternate_is_down;
                if is_down {
                    (false, PickDirection::Downstroke)
                } else {
                    (true, PickDirection::Upstroke)
                }
            }
            PickDirection::Fingerstyle => (false, PickDirection::Fingerstyle),
        };

        if ordered_reverse {
            let mut left = 0_usize;
            let mut right = active_count - 1;
            while left < right {
                active_strings.swap(left, right);
                left += 1;
                right -= 1;
            }
        }

        let spread_ms = f64::from(self.params.strum_spread_ms);
        let gamma = f64::from(self.params.acceleration_curve);
        let jitter_ms = f64::from(self.params.timing_jitter_ms);
        let vel_jitter = f64::from(self.params.velocity_jitter);
        let pick_angle = f64::from(self.params.pick_angle_brightness);
        let sr = f64::from(self.sample_rate);

        let mut scheduled = 0_usize;
        for (rank, &(string_index, fret)) in active_strings.iter().enumerate().take(active_count) {
            if self.len >= MAX_PENDING_STRUM_EVENTS {
                break;
            }

            let u = if active_count <= 1 {
                0.0_f64
            } else {
                (rank as f64) / ((active_count - 1) as f64)
            };
            let curve_pos = u.powf(gamma);
            let base_delay_ms = spread_ms * curve_pos;
            let timing_delta_ms = if jitter_ms > 0.0 {
                self.rng.next_f64_bipolar() * jitter_ms
            } else {
                0.0
            };
            let delay_ms = (base_delay_ms + timing_delta_ms).max(0.0);
            let delay_samples = (delay_ms * 0.001 * sr).round() as u64;

            let vel_delta = if vel_jitter > 0.0 {
                self.rng.next_f64_bipolar() * vel_jitter
            } else {
                0.0
            };
            let direction_taper = match emitted_direction {
                PickDirection::Fingerstyle => {
                    if rank == 0 {
                        1.0
                    } else {
                        0.92 - 0.06 * u
                    }
                }
                PickDirection::Downstroke | PickDirection::Upstroke | PickDirection::Alternate => {
                    1.0 - 0.12 * (1.0 - pick_angle) * u
                }
            };
            let humanized_velocity =
                (f64::from(safe_vel) * direction_taper + vel_delta).clamp(0.01, 1.0) as f32;
            let pitch_ratio = 2.0_f64.powf(f64::from(fret) / 12.0) as f32;

            let seq = self.next_sequence;
            self.next_sequence = self.next_sequence.wrapping_add(1);

            let pending = StrumPendingTrigger {
                string_index,
                fret,
                remaining_samples: delay_samples,
                sequence_order: seq,
                humanized_velocity,
                pitch_ratio,
                pick_direction: emitted_direction,
            };

            self.insert_sorted(pending);
            self.active_string_mask |= 1_u8 << string_index;
            scheduled += 1;
        }

        scheduled
    }

    pub fn pop_block_triggers(
        &mut self,
        block_frames: usize,
        out: &mut [ScheduledStringTrigger],
    ) -> usize {
        let frames_u64 = block_frames as u64;
        let mut emitted = 0_usize;
        let mut write_idx = 0_usize;

        for read_idx in 0..self.len {
            let mut item = self.queue[read_idx];
            if item.remaining_samples < frames_u64 {
                if emitted < out.len() {
                    out[emitted] = ScheduledStringTrigger {
                        string_index: item.string_index,
                        fret: item.fret,
                        sample_offset_in_block: item.remaining_samples as u32,
                        humanized_velocity: item.humanized_velocity,
                        pitch_ratio: item.pitch_ratio,
                        pick_direction: item.pick_direction,
                    };
                    emitted += 1;
                }
            } else {
                item.remaining_samples -= frames_u64;
                self.queue[write_idx] = item;
                write_idx += 1;
            }
        }

        self.len = write_idx;
        emitted
    }

    fn insert_sorted(&mut self, item: StrumPendingTrigger) {
        if self.len >= MAX_PENDING_STRUM_EVENTS {
            return;
        }
        let mut pos = self.len;
        while pos > 0 {
            let prev = self.queue[pos - 1];
            let prev_after = prev.remaining_samples > item.remaining_samples
                || (prev.remaining_samples == item.remaining_samples
                    && prev.sequence_order > item.sequence_order);
            if prev_after {
                self.queue[pos] = prev;
                pos -= 1;
            } else {
                break;
            }
        }
        self.queue[pos] = item;
        self.len += 1;
    }
}

fn sanitize_sample_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() && sample_rate >= 8_000.0 {
        sample_rate.min(384_000.0)
    } else {
        48_000.0
    }
}

fn clamp_finite(value: f32, min_val: f32, max_val: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_val, max_val)
    } else {
        fallback
    }
}

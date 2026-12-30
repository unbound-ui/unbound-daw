use crate::binaural_hrtf_dsp::error::{BinauralHrtfError, sanitize_sample, validate_sample_rate};
use crate::smoother::flush_denormal;

pub const EARLY_REFLECTION_TAPS: usize = 6;
pub const EARLY_REFLECTION_BUFFER_LEN: usize = 8192;
const EARLY_REFLECTION_MASK: usize = EARLY_REFLECTION_BUFFER_LEN - 1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomDimensions {
    pub width_m: f64,
    pub depth_m: f64,
    pub height_m: f64,
}

impl Default for RoomDimensions {
    fn default() -> Self {
        Self {
            width_m: 6.0,
            depth_m: 8.0,
            height_m: 3.2,
        }
    }
}

impl RoomDimensions {
    pub fn validate(&self) -> Result<(), BinauralHrtfError> {
        for dim in [self.width_m, self.depth_m, self.height_m] {
            if !dim.is_finite() || !(2.0..=50.0).contains(&dim) {
                return Err(BinauralHrtfError::InvalidRoomDimension { value: dim });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct ReflectionTap {
    delay_samples: usize,
    gain_left: f64,
    gain_right: f64,
}

#[derive(Debug, Clone)]
pub struct EarlyReflectionNetwork {
    sample_rate_hz: f64,
    speed_of_sound_mps: f64,
    room: RoomDimensions,
    absorption: f64,
    mix: f64,
    taps: [ReflectionTap; EARLY_REFLECTION_TAPS],
    buffer_l: Box<[f64]>,
    buffer_r: Box<[f64]>,
    write_pos: usize,
}

impl EarlyReflectionNetwork {
    pub fn new(
        sample_rate_hz: f64,
        speed_of_sound_mps: f64,
        room: RoomDimensions,
        absorption: f64,
        mix: f64,
    ) -> Result<Self, BinauralHrtfError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        if !speed_of_sound_mps.is_finite() || !(300.0..=380.0).contains(&speed_of_sound_mps) {
            return Err(BinauralHrtfError::InvalidSpeedOfSound {
                value: speed_of_sound_mps,
            });
        }
        room.validate()?;
        if !absorption.is_finite() || !(0.1..=0.95).contains(&absorption) {
            return Err(BinauralHrtfError::InvalidRoomAbsorption { value: absorption });
        }
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(BinauralHrtfError::InvalidExternalization { value: mix });
        }

        let mut net = Self {
            sample_rate_hz: sr,
            speed_of_sound_mps,
            room,
            absorption,
            mix,
            taps: [ReflectionTap {
                delay_samples: 1,
                gain_left: 0.0,
                gain_right: 0.0,
            }; EARLY_REFLECTION_TAPS],
            buffer_l: vec![0.0; EARLY_REFLECTION_BUFFER_LEN].into_boxed_slice(),
            buffer_r: vec![0.0; EARLY_REFLECTION_BUFFER_LEN].into_boxed_slice(),
            write_pos: 0,
        };
        net.recompute_taps();
        Ok(net)
    }

    pub fn set_absorption(&mut self, absorption: f64) -> Result<(), BinauralHrtfError> {
        if !absorption.is_finite() || !(0.1..=0.95).contains(&absorption) {
            return Err(BinauralHrtfError::InvalidRoomAbsorption { value: absorption });
        }
        self.absorption = absorption;
        self.recompute_taps();
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), BinauralHrtfError> {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(BinauralHrtfError::InvalidExternalization { value: mix });
        }
        self.mix = mix;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.buffer_l.fill(0.0);
        self.buffer_r.fill(0.0);
        self.write_pos = 0;
    }

    fn recompute_taps(&mut self) {
        let wall_distances = [
            self.room.width_m * 0.55,
            self.room.width_m * 0.62,
            self.room.depth_m * 0.50,
            self.room.depth_m * 0.72,
            self.room.height_m * 0.85,
            self.room.height_m * 1.15,
        ];
        let pan_l = [0.85, 0.35, 0.65, 0.45, 0.58, 0.52];
        let pan_r = [0.35, 0.85, 0.60, 0.68, 0.55, 0.60];
        let reflectivity = (1.0 - self.absorption).clamp(0.05, 0.9);
        let base_scale = reflectivity * 0.28;

        for i in 0..EARLY_REFLECTION_TAPS {
            let path_m = wall_distances[i] * 2.0;
            let delay_sec = path_m / self.speed_of_sound_mps;
            let delay_samples = (delay_sec * self.sample_rate_hz)
                .round()
                .clamp(1.0, (EARLY_REFLECTION_BUFFER_LEN - 2) as f64)
                as usize;
            let dist_atten = 1.0 / (1.0 + 0.12 * path_m);
            let polarity = if i % 2 == 0 { 1.0 } else { -1.0 };
            let g = base_scale * dist_atten * polarity;
            self.taps[i] = ReflectionTap {
                delay_samples,
                gain_left: g * pan_l[i],
                gain_right: g * pan_r[i],
            };
        }
    }

    #[inline]
    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = flush_denormal(sanitize_sample(left));
        let in_r = flush_denormal(sanitize_sample(right));

        self.buffer_l[self.write_pos] = in_l;
        self.buffer_r[self.write_pos] = in_r;

        let mut ref_l = 0.0;
        let mut ref_r = 0.0;

        for tap in &self.taps {
            let read_idx = self.write_pos.wrapping_sub(tap.delay_samples) & EARLY_REFLECTION_MASK;
            ref_l += self.buffer_l[read_idx] * tap.gain_left;
            ref_r += self.buffer_r[read_idx] * tap.gain_right;
        }

        self.write_pos = (self.write_pos + 1) & EARLY_REFLECTION_MASK;

        let wet = self.mix;
        let out_l = flush_denormal(sanitize_sample(in_l + ref_l * wet));
        let out_r = flush_denormal(sanitize_sample(in_r + ref_r * wet));
        (out_l, out_r)
    }

    pub fn absorption(&self) -> f64 {
        self.absorption
    }

    pub fn mix(&self) -> f64 {
        self.mix
    }
}

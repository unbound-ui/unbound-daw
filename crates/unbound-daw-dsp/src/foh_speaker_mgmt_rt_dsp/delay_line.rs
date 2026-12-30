use crate::foh_speaker_mgmt_rt_dsp::params::{FOH_DELAY_RING_CAPACITY, FOH_MAX_DELAY_MS};

pub struct FractionalDelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
    delay_int: usize,
    delay_frac: f64,
    bypass: bool,
}

impl FractionalDelayLine {
    pub fn new() -> Self {
        Self {
            buffer: vec![0.0_f64; FOH_DELAY_RING_CAPACITY],
            write_pos: 0,
            delay_int: 0,
            delay_frac: 0.0,
            bypass: true,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    pub fn set_delay_ms(&mut self, sample_rate_hz: u32, delay_ms: f32) {
        let clamped_ms = delay_ms.clamp(0.0, FOH_MAX_DELAY_MS) as f64;
        let max_delay_samples = (FOH_DELAY_RING_CAPACITY.saturating_sub(2)) as f64;
        let delay_samples =
            (clamped_ms * 0.001 * sample_rate_hz as f64).clamp(0.0, max_delay_samples);
        if delay_samples <= 1.0e-9 {
            self.delay_int = 0;
            self.delay_frac = 0.0;
            self.bypass = true;
        } else {
            let floored = delay_samples.floor();
            self.delay_int = floored as usize;
            self.delay_frac = delay_samples - floored;
            self.bypass = false;
        }
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let cap = self.buffer.len();
        self.buffer[self.write_pos] = input;
        let out = if self.bypass {
            input
        } else {
            let idx0 = if self.write_pos >= self.delay_int {
                self.write_pos - self.delay_int
            } else {
                self.write_pos + cap - self.delay_int
            };
            if self.delay_frac <= 1.0e-9 {
                self.buffer[idx0]
            } else {
                let idx1 = if idx0 > 0 { idx0 - 1 } else { cap - 1 };
                let s0 = self.buffer[idx0];
                let s1 = self.buffer[idx1];
                s0 + (s1 - s0) * self.delay_frac
            }
        };
        self.write_pos += 1;
        if self.write_pos >= cap {
            self.write_pos = 0;
        }
        out
    }
}

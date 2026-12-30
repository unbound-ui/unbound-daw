use super::params::{FOH_DELAY_RING_CAPACITY, sanitize_sample};

pub struct FractionalDelayLine {
    buffer: Box<[f32]>,
    write_pos: usize,
    delay_samples: f64,
}

impl FractionalDelayLine {
    pub fn new() -> Self {
        Self {
            buffer: vec![0.0_f32; FOH_DELAY_RING_CAPACITY].into_boxed_slice(),
            write_pos: 0,
            delay_samples: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    pub fn set_delay_ms(&mut self, sample_rate_hz: u32, delay_ms: f32) {
        let max_delay = (FOH_DELAY_RING_CAPACITY.saturating_sub(4)) as f64;
        let samples = (delay_ms as f64) * (sample_rate_hz as f64) * 0.001;
        self.delay_samples = samples.clamp(0.0, max_delay);
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let cap = FOH_DELAY_RING_CAPACITY;
        let clean = sanitize_sample(input);
        self.buffer[self.write_pos] = clean;

        let out = if self.delay_samples <= 1.0e-9 {
            clean
        } else {
            let int_part = self.delay_samples.floor() as usize;
            let frac = (self.delay_samples - (int_part as f64)) as f32;
            let base = (self.write_pos + cap - int_part) % cap;
            if int_part < 2 || int_part >= cap.saturating_sub(2) {
                let s0 = self.buffer[base];
                let s1 = self.buffer[(base + cap - 1) % cap];
                s0 + (s1 - s0) * frac
            } else {
                let ym1 = self.buffer[(base + 1) % cap];
                let y0 = self.buffer[base];
                let y1 = self.buffer[(base + cap - 1) % cap];
                let y2 = self.buffer[(base + cap - 2) % cap];
                hermite_interpolate(ym1, y0, y1, y2, frac)
            }
        };

        self.write_pos = (self.write_pos + 1) % cap;
        sanitize_sample(out)
    }
}

#[inline]
fn hermite_interpolate(ym1: f32, y0: f32, y1: f32, y2: f32, t: f32) -> f32 {
    let c0 = y0;
    let c1 = 0.5 * (y1 - ym1);
    let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * t + c2) * t + c1) * t + c0
}

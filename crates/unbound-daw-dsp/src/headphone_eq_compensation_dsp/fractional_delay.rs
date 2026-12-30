use super::biquad::sanitize_f32;

pub const MAX_DELAY_SAMPLES: usize = 4096;

#[derive(Debug, Clone)]
pub struct FractionalDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl Default for FractionalDelayLine {
    fn default() -> Self {
        Self::new()
    }
}

impl FractionalDelayLine {
    pub const fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    pub fn process_sample(&mut self, input: f32, delay_samples: f32) -> (f32, bool) {
        let (clean_in, s_in) = sanitize_f32(input);
        self.buffer[self.write_pos] = clean_in;

        let max_delay = (MAX_DELAY_SAMPLES - 1) as f32;
        let clamped_delay = if delay_samples.is_finite() {
            delay_samples.clamp(0.0, max_delay)
        } else {
            0.0
        };

        let int_delay = clamped_delay.floor() as usize;
        let frac = clamped_delay - int_delay as f32;

        let idx0 = (self.write_pos + MAX_DELAY_SAMPLES - int_delay) % MAX_DELAY_SAMPLES;
        let idx1 = (self.write_pos + MAX_DELAY_SAMPLES - ((int_delay + 1) % MAX_DELAY_SAMPLES))
            % MAX_DELAY_SAMPLES;

        let y0 = self.buffer[idx0];
        let y1 = self.buffer[idx1];
        let interpolated = y0 + frac * (y1 - y0);

        self.write_pos = (self.write_pos + 1) % MAX_DELAY_SAMPLES;

        let (clean_out, s_out) = sanitize_f32(interpolated);
        (clean_out, s_in || s_out)
    }
}

use super::config::MAX_LOOKAHEAD_MS;

#[derive(Debug, Clone)]
pub struct LookaheadDelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
    max_delay_samples: usize,
}

impl LookaheadDelayLine {
    pub fn new(sample_rate_hz: f64) -> Self {
        let max_delay_samples =
            (MAX_LOOKAHEAD_MS * 0.001 * sample_rate_hz).ceil().max(0.0) as usize;
        let capacity = max_delay_samples + 1;
        Self {
            buffer: vec![0.0; capacity],
            write_pos: 0,
            max_delay_samples,
        }
    }

    pub fn max_delay_samples(&self) -> usize {
        self.max_delay_samples
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    #[inline]
    pub fn push_and_read(&mut self, input: f64, delay_samples: usize) -> f64 {
        let len = self.buffer.len();
        if len == 0 {
            return input;
        }
        let clamped_delay = delay_samples.min(self.max_delay_samples);
        self.buffer[self.write_pos] = input;
        let output = if clamped_delay == 0 {
            input
        } else {
            let read_pos = (self.write_pos + len - clamped_delay) % len;
            self.buffer[read_pos]
        };
        self.write_pos += 1;
        if self.write_pos >= len {
            self.write_pos = 0;
        }
        output
    }
}

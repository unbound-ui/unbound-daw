use super::config::{ENVELOPE_RING_LEN, sanitize_sample};

pub struct BandpassEnvelopeFilter {
    prev_x1: f32,
    prev_x2: f32,
    prev_y1: f32,
    prev_y2: f32,
    envelope_state: f32,
    ring_buf: [f32; ENVELOPE_RING_LEN],
    ring_head: usize,
}

impl Default for BandpassEnvelopeFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl BandpassEnvelopeFilter {
    pub const fn new() -> Self {
        Self {
            prev_x1: 0.0,
            prev_x2: 0.0,
            prev_y1: 0.0,
            prev_y2: 0.0,
            envelope_state: 0.0,
            ring_buf: [0.0; ENVELOPE_RING_LEN],
            ring_head: 0,
        }
    }

    pub fn reset(&mut self) {
        self.prev_x1 = 0.0;
        self.prev_x2 = 0.0;
        self.prev_y1 = 0.0;
        self.prev_y2 = 0.0;
        self.envelope_state = 0.0;
        self.ring_buf = [0.0; ENVELOPE_RING_LEN];
        self.ring_head = 0;
    }

    #[inline]
    pub fn step_bandpass(&mut self, input: f32) -> f32 {
        let x_clean = sanitize_sample(input);
        let hp = x_clean - self.prev_x1 + 0.96 * self.prev_y1;
        let bp = sanitize_sample(0.55 * hp + 0.30 * self.prev_y1 - 0.15 * self.prev_y2);
        self.prev_x2 = self.prev_x1;
        self.prev_x1 = x_clean;
        self.prev_y2 = self.prev_y1;
        self.prev_y1 = bp;
        bp
    }

    #[inline]
    pub fn push_envelope(&mut self, abs_val: f32) -> f32 {
        let clean = sanitize_sample(abs_val);
        let next = sanitize_sample(0.985 * self.envelope_state + 0.015 * clean);
        self.envelope_state = next;
        self.ring_buf[self.ring_head] = next;
        self.ring_head = (self.ring_head + 1) % ENVELOPE_RING_LEN;
        next
    }

    pub fn ring_snapshot(&self) -> &[f32; ENVELOPE_RING_LEN] {
        &self.ring_buf
    }

    pub fn ring_head(&self) -> usize {
        self.ring_head
    }

    pub fn current_envelope(&self) -> f32 {
        self.envelope_state
    }
}

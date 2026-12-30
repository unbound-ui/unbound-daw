use super::denormal_guard::sanitize_and_flush_f64;

pub const AUTO_SUBBLOCK_FRAMES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubblockSlice {
    pub block_offset: usize,
    pub len: usize,
    pub abs_frame: u64,
    pub anchor_frame: u64,
    pub phase_in_subblock: usize,
    pub triggers_update: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameAnchoredClock {
    subblock_frames: usize,
    current_frame: u64,
    last_latched_anchor: Option<u64>,
}

impl FrameAnchoredClock {
    pub const fn new(subblock_frames: usize, start_frame: u64) -> Self {
        let safe_subblock = if subblock_frames == 0 {
            1
        } else {
            subblock_frames
        };
        Self {
            subblock_frames: safe_subblock,
            current_frame: start_frame,
            last_latched_anchor: None,
        }
    }

    pub const fn default_automation(start_frame: u64) -> Self {
        Self::new(AUTO_SUBBLOCK_FRAMES, start_frame)
    }

    pub const fn subblock_frames(&self) -> usize {
        self.subblock_frames
    }

    pub const fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub const fn last_latched_anchor(&self) -> Option<u64> {
        self.last_latched_anchor
    }

    pub fn seek(&mut self, abs_frame: u64) {
        self.current_frame = abs_frame;
        self.last_latched_anchor = None;
    }

    pub fn plan_block<F>(&mut self, block_frames: usize, mut on_slice: F)
    where
        F: FnMut(SubblockSlice),
    {
        let subblock_u64 = self.subblock_frames as u64;
        let mut offset = 0_usize;
        while offset < block_frames {
            let abs_frame = self.current_frame;
            let phase = (abs_frame % subblock_u64) as usize;
            let anchor_frame = abs_frame - (phase as u64);
            let until_boundary = self.subblock_frames - phase;
            let len = (block_frames - offset).min(until_boundary);
            let triggers_update = match self.last_latched_anchor {
                Some(prev) => prev != anchor_frame,
                None => true,
            };
            self.last_latched_anchor = Some(anchor_frame);
            on_slice(SubblockSlice {
                block_offset: offset,
                len,
                abs_frame,
                anchor_frame,
                phase_in_subblock: phase,
                triggers_update,
            });
            self.current_frame = self.current_frame.saturating_add(len as u64);
            offset += len;
        }
    }

    pub fn for_each_subblock<F>(
        start_frame: u64,
        block_frames: usize,
        subblock_frames: usize,
        on_slice: F,
    ) where
        F: FnMut(SubblockSlice),
    {
        let mut clock = Self::new(subblock_frames, start_frame);
        clock.plan_block(block_frames, on_slice);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameAnchoredSmoother {
    current: f64,
    target: f64,
    alpha: f64,
}

impl FrameAnchoredSmoother {
    pub fn new(initial: f64, tau_ms: f64, sample_rate_hz: f64) -> Self {
        let safe_initial = sanitize_and_flush_f64(initial);
        let samples = (tau_ms.max(0.1) * 0.001 * sample_rate_hz.max(1.0)).max(1.0);
        let alpha = (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0);
        Self {
            current: safe_initial,
            target: safe_initial,
            alpha,
        }
    }

    pub fn reset(&mut self, value: f64) {
        let safe = sanitize_and_flush_f64(value);
        self.current = safe;
        self.target = safe;
    }

    pub fn set_target(&mut self, target: f64) {
        if target.is_finite() {
            self.target = sanitize_and_flush_f64(target);
        }
    }

    pub const fn current(&self) -> f64 {
        self.current
    }

    pub const fn target(&self) -> f64 {
        self.target
    }

    #[inline]
    pub fn next_sample(&mut self) -> f64 {
        let diff = self.target - self.current;
        if diff.abs() <= 1e-12 {
            self.current = self.target;
        } else {
            self.current = sanitize_and_flush_f64(self.current + diff * self.alpha);
        }
        self.current
    }

    pub fn advance_frames(&mut self, frames: usize) -> f64 {
        for _ in 0..frames {
            let _ = self.next_sample();
        }
        self.current
    }
}

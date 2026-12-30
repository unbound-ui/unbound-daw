pub const SCOPE_CAPACITY: usize = 256;
pub const MAX_TELEMETRY_PORTS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PortLevelSnapshot {
    pub node_idx: usize,
    pub port_idx: usize,
    pub peak: f32,
    pub rms: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModularTelemetrySnapshot {
    pub scope_left: [f32; SCOPE_CAPACITY],
    pub scope_right: [f32; SCOPE_CAPACITY],
    pub scope_write_idx: usize,
    pub scope_downsample_factor: usize,
    pub scope_phase: usize,
    pub active_port_count: usize,
    pub port_levels: [PortLevelSnapshot; MAX_TELEMETRY_PORTS],
    pub total_frames_processed: u64,
    pub feedback_clipped_samples: u64,
    pub master_clipped_samples: u64,
    pub sanitized_non_finite_count: u64,
}

impl Default for ModularTelemetrySnapshot {
    fn default() -> Self {
        Self::new()
    }
}

impl ModularTelemetrySnapshot {
    pub fn new() -> Self {
        Self {
            scope_left: [0.0; SCOPE_CAPACITY],
            scope_right: [0.0; SCOPE_CAPACITY],
            scope_write_idx: 0,
            scope_downsample_factor: 4,
            scope_phase: 0,
            active_port_count: 0,
            port_levels: [PortLevelSnapshot::default(); MAX_TELEMETRY_PORTS],
            total_frames_processed: 0,
            feedback_clipped_samples: 0,
            master_clipped_samples: 0,
            sanitized_non_finite_count: 0,
        }
    }

    pub fn with_downsample_factor(mut self, factor: usize) -> Self {
        self.scope_downsample_factor = factor.max(1);
        self
    }

    pub fn reset(&mut self) {
        self.scope_left = [0.0; SCOPE_CAPACITY];
        self.scope_right = [0.0; SCOPE_CAPACITY];
        self.scope_write_idx = 0;
        self.scope_phase = 0;
        self.active_port_count = 0;
        self.port_levels = [PortLevelSnapshot::default(); MAX_TELEMETRY_PORTS];
        self.total_frames_processed = 0;
        self.feedback_clipped_samples = 0;
        self.master_clipped_samples = 0;
        self.sanitized_non_finite_count = 0;
    }

    #[inline]
    pub fn push_scope_sample(&mut self, left: f32, right: f32) {
        let factor = self.scope_downsample_factor.max(1);
        if self.scope_phase == 0 {
            let idx = self.scope_write_idx % SCOPE_CAPACITY;
            self.scope_left[idx] = left;
            self.scope_right[idx] = right;
            self.scope_write_idx = (idx + 1) % SCOPE_CAPACITY;
        }
        self.scope_phase = (self.scope_phase + 1) % factor;
    }

    #[inline]
    pub fn update_port_level(
        &mut self,
        slot: usize,
        node_idx: usize,
        port_idx: usize,
        peak: f32,
        rms: f32,
    ) {
        if slot >= MAX_TELEMETRY_PORTS {
            return;
        }
        self.port_levels[slot] = PortLevelSnapshot {
            node_idx,
            port_idx,
            peak,
            rms,
        };
    }

    pub fn scope_read_ordered(
        &self,
        dst_left: &mut [f32; SCOPE_CAPACITY],
        dst_right: &mut [f32; SCOPE_CAPACITY],
    ) {
        let start = self.scope_write_idx % SCOPE_CAPACITY;
        for i in 0..SCOPE_CAPACITY {
            let src_idx = (start + i) % SCOPE_CAPACITY;
            dst_left[i] = self.scope_left[src_idx];
            dst_right[i] = self.scope_right[src_idx];
        }
    }
}

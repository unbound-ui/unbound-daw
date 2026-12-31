pub const MAX_AE_CHANNELS: usize = 8;
pub const MAX_ACTIVE_HITS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AeDspConfig {
    pub sample_rate_hz: f64,
    pub hit_threshold_v: f64,
    pub pdt_samples: u32,
    pub hdt_samples: u32,
    pub hlt_samples: u32,
    pub wave_speed_mps: f64,
    pub sensor_positions_m: [f64; MAX_AE_CHANNELS],
    pub active_channels: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtAeHitFrame {
    pub valid: bool,
    pub channel_idx: u8,
    pub peak_v: f64,
    pub peak_db: f64,
    pub rise_time_us: f64,
    pub duration_us: f64,
    pub ring_counts: u32,
    pub abs_energy_aj: f64,
    pub arrival_sample: u64,
}

impl RtAeHitFrame {
    pub const EMPTY: Self = Self {
        valid: false,
        channel_idx: 0,
        peak_v: 0.0,
        peak_db: 0.0,
        rise_time_us: 0.0,
        duration_us: 0.0,
        ring_counts: 0,
        abs_energy_aj: 0.0,
        arrival_sample: 0,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TdoaLocationEstimate {
    pub valid: bool,
    pub position_m: f64,
    pub residual_ms: f64,
    pub pair_count: u8,
}

impl TdoaLocationEstimate {
    pub const INVALID: Self = Self {
        valid: false,
        position_m: 0.0,
        residual_ms: 0.0,
        pair_count: 0,
    };
}

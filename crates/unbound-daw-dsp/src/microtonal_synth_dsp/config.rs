pub const MAX_MICROTONAL_VOICES: usize = 16;
pub const DEFAULT_SMOOTH_MS: f32 = 25.0;
pub const MIN_SMOOTH_MS: f32 = 1.0;
pub const MAX_SMOOTH_MS: f32 = 250.0;
pub const DEFAULT_DRIFT_LIMIT_CENTS: f32 = 20.0;
pub const MIN_FREQ_HZ: f64 = 8.0;
pub const MAX_FREQ_HZ: f64 = 24_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditionTimbre {
    PureSine,
    HarmonicOrgan,
    PluckedHarp,
    WarmEpiano,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdaptiveJustMode {
    Off,
    ClassicTriads,
    FullFiveLimit,
    SevenLimitNatural,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveJustConfig {
    pub mode: AdaptiveJustMode,
    pub depth: f32,
    pub smooth_ms: f32,
    pub anchor_root_hz_drift_limit_cents: f32,
}

impl Default for AdaptiveJustConfig {
    fn default() -> Self {
        Self {
            mode: AdaptiveJustMode::Off,
            depth: 0.0,
            smooth_ms: DEFAULT_SMOOTH_MS,
            anchor_root_hz_drift_limit_cents: DEFAULT_DRIFT_LIMIT_CENTS,
        }
    }
}

impl AdaptiveJustConfig {
    pub fn sanitized(self) -> Self {
        let depth = if self.depth.is_finite() {
            self.depth.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let smooth_ms = if self.smooth_ms.is_finite() {
            self.smooth_ms.clamp(MIN_SMOOTH_MS, MAX_SMOOTH_MS)
        } else {
            DEFAULT_SMOOTH_MS
        };
        let anchor_root_hz_drift_limit_cents = if self.anchor_root_hz_drift_limit_cents.is_finite()
        {
            self.anchor_root_hz_drift_limit_cents.clamp(0.0, 100.0)
        } else {
            DEFAULT_DRIFT_LIMIT_CENTS
        };
        Self {
            mode: self.mode,
            depth,
            smooth_ms,
            anchor_root_hz_drift_limit_cents,
        }
    }
}

pub fn sanitize_freq_hz(freq_hz: f64, fallback_hz: f64) -> f64 {
    if freq_hz.is_finite() && freq_hz > 0.0 {
        freq_hz.clamp(MIN_FREQ_HZ, MAX_FREQ_HZ)
    } else if fallback_hz.is_finite() && fallback_hz > 0.0 {
        fallback_hz.clamp(MIN_FREQ_HZ, MAX_FREQ_HZ)
    } else {
        440.0
    }
}

pub fn standard_12tet_table_hz(a4_hz: f64) -> [f64; 128] {
    let ref_hz = sanitize_freq_hz(a4_hz, 440.0);
    let mut table = [ref_hz; 128];
    let mut key = 0usize;
    while key < 128 {
        let semitones = key as f64 - 69.0;
        let freq = ref_hz * 2.0_f64.powf(semitones / 12.0);
        table[key] = sanitize_freq_hz(freq, ref_hz);
        key += 1;
    }
    table
}

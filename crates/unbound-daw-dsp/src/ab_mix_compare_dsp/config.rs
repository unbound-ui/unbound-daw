use thiserror::Error;

pub const AB_COMPARE_SLOT_COUNT: usize = 3;
pub const MAX_PHASE_ALIGN_SAMPLES: usize = 2048;
pub const DEFAULT_CROSSFADE_MS: f64 = 10.0;
pub const MAX_LOUDNESS_TRIM_DB: f64 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MixCompareSlot {
    #[default]
    SlotA,
    SlotB,
    SlotC,
}

impl MixCompareSlot {
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::SlotA => 0,
            Self::SlotB => 1,
            Self::SlotC => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixAuditionMode {
    Slot(MixCompareSlot),
    DeltaAB,
    DeltaAC,
}

impl Default for MixAuditionMode {
    fn default() -> Self {
        Self::Slot(MixCompareSlot::SlotA)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbMixCompareConfig {
    pub sample_rate_hz: f64,
    pub crossfade_ms: f64,
    pub loudness_match_enabled: bool,
    pub freeze_loudness_trim: bool,
    pub reference_slot: MixCompareSlot,
    pub slot_delay_samples: [usize; AB_COMPARE_SLOT_COUNT],
    pub slot_polarity_invert: [bool; AB_COMPARE_SLOT_COUNT],
    pub manual_trim_db: [f64; AB_COMPARE_SLOT_COUNT],
}

impl Default for AbMixCompareConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            crossfade_ms: DEFAULT_CROSSFADE_MS,
            loudness_match_enabled: true,
            freeze_loudness_trim: false,
            reference_slot: MixCompareSlot::SlotA,
            slot_delay_samples: [0; AB_COMPARE_SLOT_COUNT],
            slot_polarity_invert: [false; AB_COMPARE_SLOT_COUNT],
            manual_trim_db: [0.0; AB_COMPARE_SLOT_COUNT],
        }
    }
}

impl AbMixCompareConfig {
    pub fn validate(&self) -> Result<(), AbCompareDspError> {
        if !self.sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&self.sample_rate_hz)
        {
            return Err(AbCompareDspError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.crossfade_ms.is_finite() || !(0.5..=250.0).contains(&self.crossfade_ms) {
            return Err(AbCompareDspError::InvalidCrossfadeMs(self.crossfade_ms));
        }
        for &delay in &self.slot_delay_samples {
            if delay > MAX_PHASE_ALIGN_SAMPLES {
                return Err(AbCompareDspError::DelayOutOfRange(delay));
            }
        }
        for &trim in &self.manual_trim_db {
            if !trim.is_finite() || !(-MAX_LOUDNESS_TRIM_DB..=MAX_LOUDNESS_TRIM_DB).contains(&trim)
            {
                return Err(AbCompareDspError::InvalidManualTrimDb(trim));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AbMixCompareTelemetry {
    pub active_mode: MixAuditionMode,
    pub short_term_lufs: [f32; AB_COMPARE_SLOT_COUNT],
    pub applied_trim_db: [f32; AB_COMPARE_SLOT_COUNT],
    pub crossfade_active: bool,
    pub delta_rms_dbfs: f32,
    pub ab_correlation: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseAlignmentEstimate {
    pub delay_samples: i32,
    pub inverted_polarity: bool,
    pub peak_correlation: f64,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AbCompareDspError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(f64),
    #[error("invalid crossfade duration ms: {0}")]
    InvalidCrossfadeMs(f64),
    #[error("phase align delay {0} exceeds max {MAX_PHASE_ALIGN_SAMPLES}")]
    DelayOutOfRange(usize),
    #[error("invalid manual trim dB: {0}")]
    InvalidManualTrimDb(f64),
    #[error("mismatched buffer lengths")]
    BufferLengthMismatch,
    #[error("empty input buffer for phase estimation")]
    EmptyBuffer,
}

pub const MAX_CALL_BANDS: usize = 16;
pub const MAX_RT_EVENT_CAPACITY: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallEventClass {
    BiophonyNarrowband,
    BiophonyChirp,
    BroadbandTransient,
    AnthrophonyHum,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CallDetectorConfig {
    pub sample_rate_hz: f32,
    pub biophony_low_hz: f32,
    pub biophony_high_hz: f32,
    pub anthrophony_low_hz: f32,
    pub anthrophony_high_hz: f32,
    pub snr_trigger_db: f32,
    pub snr_release_db: f32,
    pub noise_floor_attack_coeff: f32,
    pub noise_floor_release_coeff: f32,
    pub min_event_samples: u32,
}

impl Default for CallDetectorConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            biophony_low_hz: 2_000.0,
            biophony_high_hz: 8_000.0,
            anthrophony_low_hz: 1_000.0,
            anthrophony_high_hz: 2_000.0,
            snr_trigger_db: 9.0,
            snr_release_db: 4.5,
            noise_floor_attack_coeff: 0.002,
            noise_floor_release_coeff: 0.0005,
            min_event_samples: 480,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtCallEvent {
    pub start_sample: u64,
    pub duration_samples: u32,
    pub peak_freq_hz: f32,
    pub chirp_slope_hz_per_ms: f32,
    pub peak_snr_db: f32,
    pub class: CallEventClass,
}

impl RtCallEvent {
    pub(crate) const fn empty() -> Self {
        Self {
            start_sample: 0,
            duration_samples: 0,
            peak_freq_hz: 0.0,
            chirp_slope_hz_per_ms: 0.0,
            peak_snr_db: 0.0,
            class: CallEventClass::BiophonyNarrowband,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtSoundscapeTelemetry {
    pub biophony_rms: f32,
    pub anthrophony_rms: f32,
    pub noise_floor_rms: f32,
    pub estimated_ndsi: f32,
    pub active_event_count: u32,
    pub dropped_event_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorConfigError {
    InvalidSampleRate,
    InvalidBandRange,
    InvalidHysteresis,
    InvalidMinDuration,
}

impl DetectorConfigError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为正且不超过奈奎斯特上限",
            Self::InvalidBandRange => "频带上下限必须满足 0 < 下限 < 上限 < 奈奎斯特频率",
            Self::InvalidHysteresis => "信噪比触发门限必须严格大于释放门限",
            Self::InvalidMinDuration => "最小叫声持续采样点数必须大于零",
        }
    }
}

impl CallDetectorConfig {
    pub(crate) fn validate(&self) -> Result<(), DetectorConfigError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(DetectorConfigError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        let bio_valid = self.biophony_low_hz.is_finite()
            && self.biophony_high_hz.is_finite()
            && self.biophony_low_hz > 0.0
            && self.biophony_low_hz < self.biophony_high_hz
            && self.biophony_high_hz < nyquist;
        let anthro_valid = self.anthrophony_low_hz.is_finite()
            && self.anthrophony_high_hz.is_finite()
            && self.anthrophony_low_hz > 0.0
            && self.anthrophony_low_hz < self.anthrophony_high_hz
            && self.anthrophony_high_hz < nyquist;
        if !bio_valid || !anthro_valid {
            return Err(DetectorConfigError::InvalidBandRange);
        }
        if !self.snr_trigger_db.is_finite()
            || !self.snr_release_db.is_finite()
            || self.snr_trigger_db <= self.snr_release_db
        {
            return Err(DetectorConfigError::InvalidHysteresis);
        }
        if self.min_event_samples == 0 {
            return Err(DetectorConfigError::InvalidMinDuration);
        }
        Ok(())
    }
}

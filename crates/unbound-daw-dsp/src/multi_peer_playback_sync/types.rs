use std::error::Error;
use std::fmt;

pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-24;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_RING_FRAMES: usize = 8;

#[inline]
pub fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerSyncLockState {
    FreeRunning,
    Acquiring,
    Locked,
    HardCatchupFade,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultiPeerSyncConfig {
    pub sample_rate_hz: f32,
    pub lock_threshold_ms: f32,
    pub hard_resync_threshold_ms: f32,
    pub max_drift_ppm: f32,
    pub proportional_gain: f32,
    pub integral_gain: f32,
    pub catchup_crossfade_frames: usize,
}

impl Default for MultiPeerSyncConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            lock_threshold_ms: 2.0,
            hard_resync_threshold_ms: 50.0,
            max_drift_ppm: 500.0,
            proportional_gain: 18.0,
            integral_gain: 1.2,
            catchup_crossfade_frames: 256,
        }
    }
}

impl MultiPeerSyncConfig {
    pub fn validate(&self) -> Result<(), MultiPeerSyncError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MultiPeerSyncError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.lock_threshold_ms.is_finite() || self.lock_threshold_ms <= 0.0 {
            return Err(MultiPeerSyncError::InvalidConfigParameter(
                "lock_threshold_ms",
            ));
        }
        if !self.hard_resync_threshold_ms.is_finite()
            || self.hard_resync_threshold_ms <= self.lock_threshold_ms
        {
            return Err(MultiPeerSyncError::InvalidConfigParameter(
                "hard_resync_threshold_ms",
            ));
        }
        if !self.max_drift_ppm.is_finite()
            || self.max_drift_ppm <= 0.0
            || self.max_drift_ppm > 10_000.0
        {
            return Err(MultiPeerSyncError::InvalidConfigParameter("max_drift_ppm"));
        }
        if !self.proportional_gain.is_finite() || self.proportional_gain < 0.0 {
            return Err(MultiPeerSyncError::InvalidConfigParameter(
                "proportional_gain",
            ));
        }
        if !self.integral_gain.is_finite() || self.integral_gain < 0.0 {
            return Err(MultiPeerSyncError::InvalidConfigParameter("integral_gain"));
        }
        if self.catchup_crossfade_frames == 0 {
            return Err(MultiPeerSyncError::InvalidConfigParameter(
                "catchup_crossfade_frames",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeerClockSample {
    pub local_tx_us: u64,
    pub remote_rx_us: u64,
    pub remote_tx_us: u64,
    pub local_rx_us: u64,
    pub leader_playhead_frame: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncTelemetrySnapshot {
    pub lock_state: PeerSyncLockState,
    pub estimated_offset_ms: f32,
    pub rtt_ms: f32,
    pub drift_correction_ppm: f32,
    pub resample_ratio: f64,
    pub total_hard_resyncs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MultiPeerSyncError {
    InvalidSampleRate(f32),
    InvalidConfigParameter(&'static str),
    ChannelLengthMismatch,
    NonMonotonicTimestamp,
}

impl fmt::Display for MultiPeerSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => write!(f, "invalid sample rate: {rate}"),
            Self::InvalidConfigParameter(param) => {
                write!(f, "invalid config parameter: {param}")
            }
            Self::ChannelLengthMismatch => write!(f, "channel buffer length mismatch"),
            Self::NonMonotonicTimestamp => write!(f, "non-monotonic clock timestamp"),
        }
    }
}

impl Error for MultiPeerSyncError {}

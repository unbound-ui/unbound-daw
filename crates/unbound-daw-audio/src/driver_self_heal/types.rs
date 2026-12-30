pub const SAFE_RELAXED_SAMPLE_RATES: [u32; 2] = [48_000, 44_100];
pub const SAFE_RELAXED_BUFFER_FRAMES: u32 = 512;
pub const NULL_CLOCK_SAMPLE_RATE_HZ: u32 = 48_000;
pub const NULL_CLOCK_BUFFER_FRAMES: u32 = 512;
pub const MAX_HEAL_DECISION_BUDGET_US: u64 = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriverHealTier {
    Tier1PreferredHardware,
    Tier2RelaxedSampleRateBuffer,
    Tier3SystemDefaultDevice,
    Tier4SafeNullClock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriverHealAttemptStatus {
    Succeeded,
    FailedExclusiveMode,
    FailedSampleRateUnsupported,
    FailedDeviceUnavailable,
    FailedStreamError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDriverCandidate {
    pub device_id: String,
    pub display_name: String,
    pub is_default: bool,
    pub supported_sample_rates: Vec<u32>,
    pub supported_buffer_sizes: Vec<u32>,
    pub exclusive_conflict: bool,
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreferredDriverProfile {
    pub preferred_device_id: Option<String>,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
}

impl Default for PreferredDriverProfile {
    fn default() -> Self {
        Self {
            preferred_device_id: None,
            sample_rate_hz: 48_000,
            buffer_frames: 256,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverHealStepRecord {
    pub tier: DriverHealTier,
    pub device_id: Option<String>,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub status: DriverHealAttemptStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverFallbackPlan {
    pub selected_tier: DriverHealTier,
    pub active_device_id: Option<String>,
    pub active_display_name: Option<String>,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub using_null_clock: bool,
    pub attempts: Vec<DriverHealStepRecord>,
    pub decision_elapsed_us: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtDriverEvent {
    DeviceRemoved,
    SampleRateConflict,
    ExclusiveBlocked,
    DefaultDeviceReady {
        sample_rate_hz: u32,
        buffer_frames: u32,
    },
    PreferredDeviceRestored {
        sample_rate_hz: u32,
        buffer_frames: u32,
    },
    StreamHealthy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtHealTransitionState {
    pub current_tier: DriverHealTier,
    pub active_sample_rate_hz: u32,
    pub active_buffer_frames: u32,
    pub hotplug_count: u32,
    pub fallback_count: u32,
    pub null_clock_active: bool,
    pub fault_streak: u32,
}

impl Default for RtHealTransitionState {
    fn default() -> Self {
        Self {
            current_tier: DriverHealTier::Tier1PreferredHardware,
            active_sample_rate_hz: 48_000,
            active_buffer_frames: 256,
            hotplug_count: 0,
            fallback_count: 0,
            null_clock_active: false,
            fault_streak: 0,
        }
    }
}

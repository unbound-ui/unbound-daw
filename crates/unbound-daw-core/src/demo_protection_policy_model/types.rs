use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MIN_INTERVAL_MS: u32 = 1_000;
pub const MAX_INTERVAL_MS: u32 = 600_000;
pub const MIN_DURATION_MS: u32 = 50;
pub const MAX_DURATION_MS: u32 = 30_000;
pub const MIN_LEVEL_DBFS: f32 = -60.0;
pub const MAX_LEVEL_DBFS: f32 = 0.0;
pub const MIN_CUTOFF_LIMIT_MS: u32 = 5_000;
pub const SILENCE_DROP_ATTENUATION_DB: f32 = -96.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DemoGuardMode {
    PeriodicBeep,
    PeriodicSilenceDrop,
    WhiteNoiseBurst,
    TailFadeCutoff,
}

impl DemoGuardMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PeriodicBeep => "周期提示音",
            Self::PeriodicSilenceDrop => "周期静音跌落",
            Self::WhiteNoiseBurst => "周期白噪声脉冲",
            Self::TailFadeCutoff => "尾部淡出截断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuardWindowSpec {
    pub interval_ms: u32,
    pub duration_ms: u32,
    pub fade_ms: u16,
    pub level_dbfs: f32,
    pub beep_freq_hz: f32,
}

impl Default for GuardWindowSpec {
    fn default() -> Self {
        Self {
            interval_ms: 15_000,
            duration_ms: 500,
            fade_ms: 20,
            level_dbfs: -18.0,
            beep_freq_hz: 1_000.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DemoProtectionPolicy {
    pub policy_id: String,
    pub mode: DemoGuardMode,
    pub window: GuardWindowSpec,
    pub cutoff_limit_ms: Option<u32>,
    pub whitelist_isrc: BTreeSet<String>,
}

impl Default for DemoProtectionPolicy {
    fn default() -> Self {
        Self {
            policy_id: String::from("默认试听防盗策略"),
            mode: DemoGuardMode::PeriodicBeep,
            window: GuardWindowSpec::default(),
            cutoff_limit_ms: None,
            whitelist_isrc: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GuardEventSegment {
    pub start_sample: u64,
    pub end_sample: u64,
    pub mode: DemoGuardMode,
    pub attenuation_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum DemoPolicyError {
    #[error("防盗提示间隔毫秒数无效")]
    InvalidIntervalMs,
    #[error("防盗窗口持续毫秒数无效")]
    InvalidDurationMs,
    #[error("防盗电平分贝值超出允许范围")]
    LevelOutOfRange,
    #[error("试听截断时长过短")]
    CutoffTooShort,
}

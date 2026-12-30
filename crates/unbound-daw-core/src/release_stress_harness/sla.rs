use serde::{Deserialize, Serialize};

use crate::release_stress_harness::error::ReleaseCertError;

pub const DEFAULT_MAX_RT_CPU_PERCENT: f32 = 65.0;
pub const DEFAULT_MAX_RSS_MIB: u32 = 1024;
pub const DEFAULT_MIN_UI_FPS: f32 = 60.0;
pub const DEFAULT_MAX_FRAME_PRIMITIVES: u32 = 2400;
pub const DEFAULT_MAX_RT_OFFLINE_ABS_DIFF: f64 = 1e-6;
pub const DEFAULT_MAX_RECOVERY_RTO_MS: u32 = 1500;
pub const DEFAULT_MAX_XRUN_COUNT: u32 = 0;
pub const DEFAULT_MAX_NAN_INF_COUNT: u32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StressScenarioProfile {
    Commercial128TrackFullStudio,
    DenseAutomationStorm,
    RapidUndoRedoThrash,
    MultiStudioSwitchTorture,
    LongForm60MinMixdown,
}

pub const ALL_STRESS_SCENARIO_PROFILES: [StressScenarioProfile; 5] = [
    StressScenarioProfile::Commercial128TrackFullStudio,
    StressScenarioProfile::DenseAutomationStorm,
    StressScenarioProfile::RapidUndoRedoThrash,
    StressScenarioProfile::MultiStudioSwitchTorture,
    StressScenarioProfile::LongForm60MinMixdown,
];

impl StressScenarioProfile {
    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Commercial128TrackFullStudio => "128 轨全工作台商业混音压力",
            Self::DenseAutomationStorm => "密集自动化曲线风暴",
            Self::RapidUndoRedoThrash => "高频撤销重做冲击",
            Self::MultiStudioSwitchTorture => "多工作台并发切换压测",
            Self::LongForm60MinMixdown => "60 分钟长篇工程混缩",
        }
    }

    #[must_use]
    pub const fn discriminant_u64(self) -> u64 {
        match self {
            Self::Commercial128TrackFullStudio => 1,
            Self::DenseAutomationStorm => 2,
            Self::RapidUndoRedoThrash => 3,
            Self::MultiStudioSwitchTorture => 4,
            Self::LongForm60MinMixdown => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReleaseSlaThresholds {
    pub max_rt_cpu_percent: f32,
    pub max_rss_mib: u32,
    pub min_ui_fps: f32,
    pub max_frame_primitives: u32,
    pub max_rt_offline_abs_diff: f64,
    pub max_recovery_rto_ms: u32,
    pub max_xrun_count: u32,
    pub max_nan_inf_count: u32,
}

impl ReleaseSlaThresholds {
    #[must_use]
    pub const fn default_release_baseline() -> Self {
        Self {
            max_rt_cpu_percent: DEFAULT_MAX_RT_CPU_PERCENT,
            max_rss_mib: DEFAULT_MAX_RSS_MIB,
            min_ui_fps: DEFAULT_MIN_UI_FPS,
            max_frame_primitives: DEFAULT_MAX_FRAME_PRIMITIVES,
            max_rt_offline_abs_diff: DEFAULT_MAX_RT_OFFLINE_ABS_DIFF,
            max_recovery_rto_ms: DEFAULT_MAX_RECOVERY_RTO_MS,
            max_xrun_count: DEFAULT_MAX_XRUN_COUNT,
            max_nan_inf_count: DEFAULT_MAX_NAN_INF_COUNT,
        }
    }

    pub fn validate(&self) -> Result<(), ReleaseCertError> {
        if !self.max_rt_cpu_percent.is_finite()
            || self.max_rt_cpu_percent <= 0.0
            || self.max_rt_cpu_percent > 100.0
        {
            return Err(ReleaseCertError::InvalidThreshold {
                field: "max_rt_cpu_percent".to_owned(),
                reason: "必须在 (0, 100] 有限区间内".to_owned(),
            });
        }
        if self.max_rss_mib == 0 {
            return Err(ReleaseCertError::InvalidThreshold {
                field: "max_rss_mib".to_owned(),
                reason: "必须大于 0".to_owned(),
            });
        }
        if !self.min_ui_fps.is_finite() || self.min_ui_fps <= 0.0 {
            return Err(ReleaseCertError::InvalidThreshold {
                field: "min_ui_fps".to_owned(),
                reason: "必须为大于 0 的有限浮点数".to_owned(),
            });
        }
        if self.max_frame_primitives == 0 {
            return Err(ReleaseCertError::InvalidThreshold {
                field: "max_frame_primitives".to_owned(),
                reason: "必须大于 0".to_owned(),
            });
        }
        if !self.max_rt_offline_abs_diff.is_finite() || self.max_rt_offline_abs_diff < 0.0 {
            return Err(ReleaseCertError::InvalidThreshold {
                field: "max_rt_offline_abs_diff".to_owned(),
                reason: "必须为非负有限浮点数".to_owned(),
            });
        }
        if self.max_recovery_rto_ms == 0 {
            return Err(ReleaseCertError::InvalidThreshold {
                field: "max_recovery_rto_ms".to_owned(),
                reason: "必须大于 0".to_owned(),
            });
        }
        Ok(())
    }
}

impl Default for ReleaseSlaThresholds {
    fn default() -> Self {
        Self::default_release_baseline()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StressTelemetrySample {
    pub profile: StressScenarioProfile,
    pub track_count: u16,
    pub automation_points_total: u32,
    pub active_studios_count: u16,
    pub rt_cpu_percent_p99: f32,
    pub peak_rss_mib: u32,
    pub ui_fps_p01: f32,
    pub peak_frame_primitives: u32,
    pub rt_offline_max_abs_diff: f64,
    pub recovery_rto_ms: u32,
    pub xrun_count: u32,
    pub nan_inf_count: u32,
    pub golden_checksum_u64: u64,
}

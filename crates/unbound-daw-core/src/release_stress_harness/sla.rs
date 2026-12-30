use serde::{Deserialize, Serialize};

use crate::release_stress_harness::error::ReleaseCertError;

pub const RELEASE_STRESS_CERT_EXT_KEY: &str = "release_stress_cert_v1";
pub const RELEASE_CERT_SCHEMA_V1: u32 = 1;
pub const CERT_TARGET_TRACK_COUNT: usize = 128;
pub const CERT_MIN_AUTOMATION_POINTS: usize = 8192;
pub const CERT_ACTIVE_STUDIOS_COUNT: usize = 12;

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

impl StressScenarioProfile {
    pub const ALL: [Self; 5] = [
        Self::Commercial128TrackFullStudio,
        Self::DenseAutomationStorm,
        Self::RapidUndoRedoThrash,
        Self::MultiStudioSwitchTorture,
        Self::LongForm60MinMixdown,
    ];

    pub const fn stable_id(self) -> &'static str {
        match self {
            Self::Commercial128TrackFullStudio => "commercial_128_track_full_studio",
            Self::DenseAutomationStorm => "dense_automation_storm",
            Self::RapidUndoRedoThrash => "rapid_undo_redo_thrash",
            Self::MultiStudioSwitchTorture => "multi_studio_switch_torture",
            Self::LongForm60MinMixdown => "long_form_60min_mixdown",
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Commercial128TrackFullStudio => "商业 128 轨全工作台满载",
            Self::DenseAutomationStorm => "超高密度自动化风暴",
            Self::RapidUndoRedoThrash => "高频撤销重做冲击",
            Self::MultiStudioSwitchTorture => "多工作台连续切换压测",
            Self::LongForm60MinMixdown => "60 分钟长时混音导出",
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

impl Default for ReleaseSlaThresholds {
    fn default() -> Self {
        Self::commercial_default()
    }
}

impl ReleaseSlaThresholds {
    pub const fn commercial_default() -> Self {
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
                reason_zh: "实时音频 CPU 上限必须处于 (0, 100] 区间内".to_owned(),
            });
        }
        if self.max_rss_mib == 0 {
            return Err(ReleaseCertError::InvalidThreshold {
                reason_zh: "峰值内存占用上限必须大于 0 MiB".to_owned(),
            });
        }
        if !self.min_ui_fps.is_finite() || self.min_ui_fps <= 0.0 {
            return Err(ReleaseCertError::InvalidThreshold {
                reason_zh: "界面最低帧率阈值必须为正有限数".to_owned(),
            });
        }
        if self.max_frame_primitives == 0 {
            return Err(ReleaseCertError::InvalidThreshold {
                reason_zh: "单帧图元上限必须大于 0".to_owned(),
            });
        }
        if !self.max_rt_offline_abs_diff.is_finite() || self.max_rt_offline_abs_diff < 0.0 {
            return Err(ReleaseCertError::InvalidThreshold {
                reason_zh: "实时与离线最大绝对误差阈值必须为非负有限数".to_owned(),
            });
        }
        if self.max_recovery_rto_ms == 0 {
            return Err(ReleaseCertError::InvalidThreshold {
                reason_zh: "异常恢复耗时 RTO 上限必须大于 0 ms".to_owned(),
            });
        }
        Ok(())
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

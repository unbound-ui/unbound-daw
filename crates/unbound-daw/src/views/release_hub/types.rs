use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_ui::math::Vec2;

pub const fn release_hub_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const fn indexed_release_hub_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_RELEASE_HUB_ROOT: u64 = release_hub_key("daw_release_hub_root");
pub const KEY_RELEASE_HUB_HEADER: u64 = release_hub_key("daw_release_hub_header");
pub const KEY_RELEASE_HUB_TAB_ROW: u64 = release_hub_key("daw_release_hub_tab_row");
pub const KEY_RELEASE_HUB_SCROLL: u64 = release_hub_key("daw_release_hub_scroll");
pub const KEY_RELEASE_HUB_BODY_GRID: u64 = release_hub_key("daw_release_hub_body_grid");
pub const KEY_RELEASE_HUB_LEFT_COL: u64 = release_hub_key("daw_release_hub_left_col");
pub const KEY_RELEASE_HUB_RIGHT_COL: u64 = release_hub_key("daw_release_hub_right_col");
pub const KEY_RELEASE_HUB_UPDATE_CARD: u64 = release_hub_key("daw_release_hub_update_card");
pub const KEY_RELEASE_HUB_HEALTH_CARD: u64 = release_hub_key("daw_release_hub_health_card");
pub const KEY_RELEASE_HUB_DIAG_CARD: u64 = release_hub_key("daw_release_hub_diag_card");
pub const KEY_RELEASE_HUB_ABOUT_CARD: u64 = release_hub_key("daw_release_hub_about_card");
pub const KEY_RELEASE_HUB_STATUS_LINE: u64 = release_hub_key("daw_release_hub_status_line");

pub const KEY_RELEASE_HUB_TAB_BASE: u64 = release_hub_key("daw_release_hub_tab_btn");
pub const KEY_RELEASE_HUB_CHANNEL_BASE: u64 = release_hub_key("daw_release_hub_channel_btn");
pub const KEY_RELEASE_HUB_PRESET_BASE: u64 = release_hub_key("daw_release_hub_preset_btn");
pub const KEY_RELEASE_HUB_HEALTH_ROW_BASE: u64 = release_hub_key("daw_release_hub_health_row");
pub const KEY_RELEASE_HUB_PREVIEW_ROW_BASE: u64 = release_hub_key("daw_release_hub_preview_row");

pub const KEY_RELEASE_HUB_CHECK_UPDATE_BTN: u64 =
    release_hub_key("daw_release_hub_check_update_btn");
pub const KEY_RELEASE_HUB_DOWNLOAD_BTN: u64 = release_hub_key("daw_release_hub_download_btn");
pub const KEY_RELEASE_HUB_RESTART_BTN: u64 = release_hub_key("daw_release_hub_restart_btn");
pub const KEY_RELEASE_HUB_REFRESH_HEALTH_BTN: u64 =
    release_hub_key("daw_release_hub_refresh_health_btn");
pub const KEY_RELEASE_HUB_EXPORT_DIAG_BTN: u64 = release_hub_key("daw_release_hub_export_diag_btn");
pub const KEY_RELEASE_HUB_TOGGLE_PREVIEW_BTN: u64 =
    release_hub_key("daw_release_hub_toggle_preview_btn");

pub const KEY_RELEASE_HUB_BUDGET_CANVAS: u64 = release_hub_key("daw_release_hub_budget_canvas");
pub const KEY_RELEASE_HUB_HEALTH_CANVAS: u64 = release_hub_key("daw_release_hub_health_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ReleaseHubTab {
    #[default]
    Overview,
    HealthCheck,
    Diagnostics,
    About,
}

impl ReleaseHubTab {
    pub const ALL: [Self; 4] = [
        Self::Overview,
        Self::HealthCheck,
        Self::Diagnostics,
        Self::About,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseChannel {
    #[default]
    Stable,
    Beta,
    Preview,
}

impl ReleaseChannel {
    pub const ALL: [Self; 3] = [Self::Stable, Self::Beta, Self::Preview];
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UpdateStage {
    #[default]
    Idle,
    Checking,
    UpToDate,
    UpdateAvailable {
        latest_version: String,
        release_notes_summary: String,
        delta_patch_bytes: u64,
        full_package_bytes: u64,
        signature_verified: bool,
    },
    Downloading {
        target_version: String,
        progress_percent: u8,
    },
    Verifying {
        target_version: String,
    },
    ReadyToRestart {
        target_version: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UpdateTransitionError {
    #[error("当前更新状态不允许执行该流转操作")]
    InvalidTransition,
    #[error("下载进度百分比超出有效范围")]
    InvalidProgress(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthLevel {
    Healthy,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthCheckItem {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub level: HealthLevel,
    pub metric_badge: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioLatencyPreset {
    LowLatency,
    #[default]
    Balanced,
    HighStability,
}

impl AudioLatencyPreset {
    pub const ALL: [Self; 3] = [Self::LowLatency, Self::Balanced, Self::HighStability];

    pub const fn recommended_buffer_frames(self) -> u32 {
        match self {
            Self::LowLatency => 128,
            Self::Balanced => 256,
            Self::HighStability => 512,
        }
    }

    pub const fn sample_rate_hz(self) -> u32 {
        match self {
            Self::LowLatency => 48_000,
            Self::Balanced => 48_000,
            Self::HighStability => 44_100,
        }
    }

    pub fn estimated_round_trip_ms(self) -> f64 {
        let frames = f64::from(self.recommended_buffer_frames());
        let rate = f64::from(self.sample_rate_hz());
        (frames * 2.0 / rate) * 1000.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReleaseHubViewportMetrics {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub budget_bar_size: Vec2,
    pub health_bar_size: Vec2,
}

impl ReleaseHubViewportMetrics {
    pub fn from_viewport(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        let clamped_w = width_px.max(640.0);
        let clamped_h = height_px.max(480.0);
        let compact = clamped_w < 1120.0;
        let col_w = if compact {
            (clamped_w - 64.0).max(320.0)
        } else {
            ((clamped_w - 72.0) * 0.48).max(320.0)
        };
        Self {
            width_px: clamped_w,
            height_px: clamped_h,
            scale_factor: scale_factor.max(1.0),
            compact,
            budget_bar_size: Vec2::new((col_w - 28.0).max(240.0), 18.0),
            health_bar_size: Vec2::new((col_w - 28.0).max(240.0), 18.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseHubAction {
    SelectTab(ReleaseHubTab),
    SelectChannel(ReleaseChannel),
    SelectLatencyPreset(AudioLatencyPreset),
    CheckForUpdates,
    StartUpdateDownload,
    RequestRestartToApply,
    RefreshHealthChecks,
    ToggleDiagnosticsPreview,
    ExportDiagnosticsBundle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseHubEvent {
    ChannelChanged(ReleaseChannel),
    LatencyPresetSelected(AudioLatencyPreset),
    UpdateCheckRequested,
    UpdateDownloadStarted(String),
    RestartToApplyRequested(String),
    HealthCheckRefreshed,
    DiagnosticsBundleExported {
        file_name: String,
        total_bytes: usize,
        redaction_count: usize,
    },
}

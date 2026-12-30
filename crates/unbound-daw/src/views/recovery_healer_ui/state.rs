use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::recovery_healer_ui::copy::{
    COPY_STATUS_CANCELLED, COPY_STATUS_CLEANED, COPY_STATUS_READY, COPY_STATUS_REDETECTED,
    COPY_STATUS_REPAIRED, COPY_STATUS_RESTORED,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const RECOVERY_HEALER_MAX_PRIMITIVES: usize = 1050;
pub const FOCUS_RING_SLOTS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriverBannerLevel {
    Healthy,
    FallbackSafeOutput,
    SilentClockMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecoveryWizardTab {
    DriverHeal,
    CrashRestore,
    ProjectRepair,
    CacheCleanup,
}

impl RecoveryWizardTab {
    pub const ALL: [Self; 4] = [
        Self::DriverHeal,
        Self::CrashRestore,
        Self::ProjectRepair,
        Self::CacheCleanup,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairDiffSummaryVm {
    pub tracks_before: usize,
    pub tracks_after: usize,
    pub clips_before: usize,
    pub clips_after: usize,
    pub notes_before: usize,
    pub notes_after: usize,
    pub audio_clips_before: usize,
    pub audio_clips_after: usize,
    pub protected_nodes: usize,
    pub backup_ready: bool,
    pub repaired_applied: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPointVm {
    pub label_zh: String,
    pub timestamp_zh: String,
    pub healthy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryHealerWizardState {
    pub theme_id: DawThemeId,
    pub active_tab: RecoveryWizardTab,
    pub driver_level: DriverBannerLevel,
    pub active_device_label: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub recovery_points: Vec<RecoveryPointVm>,
    pub selected_point: usize,
    pub repair_diff: Option<RepairDiffSummaryVm>,
    pub reclaimable_files: usize,
    pub reclaimable_bytes: u64,
    pub protected_files: usize,
    pub banner_dismissed: bool,
    pub focus_index: usize,
    pub status_message: &'static str,
}

impl Default for RecoveryHealerWizardState {
    fn default() -> Self {
        Self::demo()
    }
}

impl RecoveryHealerWizardState {
    #[must_use]
    pub fn demo() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            active_tab: RecoveryWizardTab::ProjectRepair,
            driver_level: DriverBannerLevel::FallbackSafeOutput,
            active_device_label: "系统默认扬声器（安全输出）".to_string(),
            sample_rate_hz: 48_000,
            buffer_frames: 512,
            recovery_points: vec![
                RecoveryPointVm {
                    label_zh: "最近一次自动保存点".to_string(),
                    timestamp_zh: "2 分钟前".to_string(),
                    healthy: true,
                },
                RecoveryPointVm {
                    label_zh: "上一轮编曲检查点".to_string(),
                    timestamp_zh: "15 分钟前".to_string(),
                    healthy: true,
                },
            ],
            selected_point: 0,
            repair_diff: Some(RepairDiffSummaryVm {
                tracks_before: 12,
                tracks_after: 12,
                clips_before: 38,
                clips_after: 37,
                notes_before: 640,
                notes_after: 636,
                audio_clips_before: 9,
                audio_clips_after: 9,
                protected_nodes: 1,
                backup_ready: true,
                repaired_applied: false,
            }),
            reclaimable_files: 6,
            reclaimable_bytes: 42 * 1024 * 1024,
            protected_files: 2,
            banner_dismissed: false,
            focus_index: 0,
            status_message: COPY_STATUS_READY,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryHealerAction {
    SelectTab(RecoveryWizardTab),
    RedetectAudioDevice,
    SelectRecoveryPoint(usize),
    RestoreSelectedPoint,
    ApplyOneClickRepair,
    CleanOrphanCache,
    DismissBanner,
    FocusNext,
    FocusPrev,
    ActivateFocused,
    EscapeCancel,
    SetTheme(DawThemeId),
}

pub fn apply_recovery_healer_action(
    state: &mut RecoveryHealerWizardState,
    action: RecoveryHealerAction,
) {
    match action {
        RecoveryHealerAction::SelectTab(tab) => {
            state.active_tab = tab;
        }
        RecoveryHealerAction::RedetectAudioDevice => {
            state.driver_level = DriverBannerLevel::Healthy;
            state.active_device_label = "专业声卡主输出（已恢复）".to_string();
            state.sample_rate_hz = 48_000;
            state.buffer_frames = 256;
            state.status_message = COPY_STATUS_REDETECTED;
        }
        RecoveryHealerAction::SelectRecoveryPoint(idx) => {
            if !state.recovery_points.is_empty() {
                state.selected_point = idx.min(state.recovery_points.len() - 1);
            }
        }
        RecoveryHealerAction::RestoreSelectedPoint => {
            if !state.recovery_points.is_empty() {
                state.status_message = COPY_STATUS_RESTORED;
            }
        }
        RecoveryHealerAction::ApplyOneClickRepair => {
            if let Some(diff) = &mut state.repair_diff {
                diff.repaired_applied = true;
                diff.backup_ready = true;
                state.status_message = COPY_STATUS_REPAIRED;
            }
        }
        RecoveryHealerAction::CleanOrphanCache => {
            state.reclaimable_files = 0;
            state.reclaimable_bytes = 0;
            state.status_message = COPY_STATUS_CLEANED;
        }
        RecoveryHealerAction::DismissBanner => {
            state.banner_dismissed = true;
        }
        RecoveryHealerAction::FocusNext => {
            state.focus_index = (state.focus_index + 1) % FOCUS_RING_SLOTS;
        }
        RecoveryHealerAction::FocusPrev => {
            state.focus_index = if state.focus_index == 0 {
                FOCUS_RING_SLOTS - 1
            } else {
                state.focus_index - 1
            };
        }
        RecoveryHealerAction::ActivateFocused => match state.focus_index {
            0 => apply_recovery_healer_action(state, RecoveryHealerAction::RedetectAudioDevice),
            1 => state.active_tab = RecoveryWizardTab::DriverHeal,
            2 => state.active_tab = RecoveryWizardTab::CrashRestore,
            3 => state.active_tab = RecoveryWizardTab::ProjectRepair,
            4 => state.active_tab = RecoveryWizardTab::CacheCleanup,
            _ => match state.active_tab {
                RecoveryWizardTab::DriverHeal => {
                    apply_recovery_healer_action(state, RecoveryHealerAction::RedetectAudioDevice)
                }
                RecoveryWizardTab::CrashRestore => {
                    apply_recovery_healer_action(state, RecoveryHealerAction::RestoreSelectedPoint)
                }
                RecoveryWizardTab::ProjectRepair => {
                    apply_recovery_healer_action(state, RecoveryHealerAction::ApplyOneClickRepair)
                }
                RecoveryWizardTab::CacheCleanup => {
                    apply_recovery_healer_action(state, RecoveryHealerAction::CleanOrphanCache)
                }
            },
        },
        RecoveryHealerAction::EscapeCancel => {
            state.banner_dismissed = true;
            state.status_message = COPY_STATUS_CANCELLED;
        }
        RecoveryHealerAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecoveryHealerLayoutMetrics {
    pub root_rect: Rect,
    pub banner_rect: Rect,
    pub tabs_rect: Rect,
    pub body_rect: Rect,
    pub footer_rect: Rect,
}

impl RecoveryHealerLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect, show_banner: bool) -> Self {
        let pad = 12.0;
        let gap = 8.0;
        let inner_w = (rect.size.x - pad * 2.0).max(320.0);
        let banner_h = if show_banner { 52.0 } else { 0.0 };
        let tabs_h = 38.0;
        let footer_h = 34.0;

        let banner_y = rect.origin.y + pad;
        let tabs_y = if show_banner {
            banner_y + banner_h + gap
        } else {
            banner_y
        };
        let body_y = tabs_y + tabs_h + gap;
        let used_h = (body_y - rect.origin.y) + gap + footer_h + pad;
        let body_h = (rect.size.y - used_h).max(160.0);
        let footer_y = body_y + body_h + gap;

        Self {
            root_rect: rect,
            banner_rect: Rect::new(rect.origin.x + pad, banner_y, inner_w, banner_h),
            tabs_rect: Rect::new(rect.origin.x + pad, tabs_y, inner_w, tabs_h),
            body_rect: Rect::new(rect.origin.x + pad, body_y, inner_w, body_h),
            footer_rect: Rect::new(rect.origin.x + pad, footer_y, inner_w, footer_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryHealerRenderStats {
    pub banner_primitives: usize,
    pub tabs_primitives: usize,
    pub body_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

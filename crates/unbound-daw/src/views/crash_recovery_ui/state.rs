use crate::views::crash_recovery_ui::dialog_fsm::{
    CorruptFrameDiagnostic, CorruptFrameReason, RecoveryDialogEvent, RecoveryDialogFsm,
    RecoverySessionCard, WalIntegrityLevel,
};
use crate::views::crash_recovery_ui::export_progress::{
    DiskPreflightStatus, ExportStage, StemExportProgressItem, StemExportStatus,
    StreamingExportMonitorState,
};
use crate::views::crash_recovery_ui::memory_hud::MemoryBudgetHudState;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::Vec2;

pub const CRASH_RECOVERY_MAX_FRAME_PRIMITIVES: usize = 900;

#[must_use]
pub const fn crash_recovery_key(name: &str) -> u64 {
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

#[must_use]
pub const fn indexed_recovery_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_RECOVERY_ROOT: u64 = crash_recovery_key("daw_crash_recovery_root");
pub const KEY_RECOVERY_HEADER: u64 = crash_recovery_key("daw_crash_recovery_header");
pub const KEY_RECOVERY_DIALOG_CANVAS: u64 = crash_recovery_key("daw_crash_recovery_dialog_canvas");
pub const KEY_RECOVERY_ACTION_ROW: u64 = crash_recovery_key("daw_crash_recovery_action_row");
pub const KEY_RECOVERY_BTN_RESTORE: u64 = crash_recovery_key("daw_crash_recovery_btn_restore");
pub const KEY_RECOVERY_BTN_SAVE_COPY: u64 = crash_recovery_key("daw_crash_recovery_btn_save_copy");
pub const KEY_RECOVERY_BTN_DIAGNOSTICS: u64 = crash_recovery_key("daw_crash_recovery_btn_diag");
pub const KEY_RECOVERY_BTN_DISCARD: u64 = crash_recovery_key("daw_crash_recovery_btn_discard");
pub const KEY_RECOVERY_BTN_CONFIRM_DISCARD: u64 =
    crash_recovery_key("daw_crash_recovery_btn_confirm_discard");
pub const KEY_RECOVERY_BTN_CANCEL_DISCARD: u64 =
    crash_recovery_key("daw_crash_recovery_btn_cancel_discard");
pub const KEY_RECOVERY_BTN_RETRY: u64 = crash_recovery_key("daw_crash_recovery_btn_retry");
pub const KEY_RECOVERY_BTN_SAFE_SKIP: u64 = crash_recovery_key("daw_crash_recovery_btn_safe_skip");
pub const KEY_RECOVERY_BTN_CLOSE: u64 = crash_recovery_key("daw_crash_recovery_btn_close");
pub const KEY_RECOVERY_LOWER_ROW: u64 = crash_recovery_key("daw_crash_recovery_lower_row");
pub const KEY_MEMORY_HUD_PANEL: u64 = crash_recovery_key("daw_crash_recovery_memory_panel");
pub const KEY_MEMORY_HUD_CANVAS: u64 = crash_recovery_key("daw_crash_recovery_memory_canvas");
pub const KEY_MEMORY_BTN_COMPACT: u64 = crash_recovery_key("daw_crash_recovery_btn_compact");
pub const KEY_EXPORT_MONITOR_PANEL: u64 = crash_recovery_key("daw_crash_recovery_export_panel");
pub const KEY_EXPORT_MONITOR_CANVAS: u64 = crash_recovery_key("daw_crash_recovery_export_canvas");
pub const KEY_EXPORT_BTN_CANCEL: u64 = crash_recovery_key("daw_crash_recovery_btn_export_cancel");
pub const KEY_EXPORT_BTN_RESUME: u64 = crash_recovery_key("daw_crash_recovery_btn_export_resume");

#[must_use]
pub fn lerp_rgba8(a: Rgba8, b: Rgba8, t: f32) -> Rgba8 {
    let clamped = t.clamp(0.0, 1.0);
    let mix = |ca: u8, cb: u8| -> u8 {
        (f32::from(ca) + (f32::from(cb) - f32::from(ca)) * clamped)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Rgba8::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrashRecoveryPalette {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub card_selected_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_muted: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub status_normal: Rgba8,
    pub status_normal_soft: Rgba8,
    pub status_elevated: Rgba8,
    pub status_high: Rgba8,
    pub status_high_soft: Rgba8,
    pub status_critical: Rgba8,
    pub status_critical_soft: Rgba8,
    pub bar_track_bg: Rgba8,
    pub bar_undo_fill: Rgba8,
    pub bar_cache_fill: Rgba8,
    pub bar_other_fill: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_primary: Rgba8,
    pub lcd_secondary: Rgba8,
}

impl CrashRecoveryPalette {
    #[must_use]
    pub fn from_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let card_selected_bg = lerp_rgba8(tokens.surface.card, tokens.accent.soft, 0.45);
        Self {
            theme_id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            card_selected_bg,
            overlay_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            divider: tokens.border.divider,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_muted: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            status_normal: tokens.status.success,
            status_normal_soft: tokens.status.success_soft,
            status_elevated: tokens.acoustic_meter.yellow,
            status_high: tokens.status.warning,
            status_high_soft: tokens.status.warning_soft,
            status_critical: tokens.status.error,
            status_critical_soft: tokens.status.error_soft,
            bar_track_bg: tokens.acoustic_meter.track_bg,
            bar_undo_fill: tokens.tracks[0].accent_bar,
            bar_cache_fill: tokens.tracks[3].accent_bar,
            bar_other_fill: tokens.tracks[5].accent_bar,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_primary: tokens.lcd.primary_digits,
            lcd_secondary: tokens.lcd.secondary_label,
        }
    }

    #[must_use]
    pub fn contrast_audit_pairs(self) -> [(&'static str, Rgba8, Rgba8, bool); 9] {
        [
            ("主正文/面板底色", self.text_primary, self.panel_bg, true),
            ("主正文/卡片底色", self.text_primary, self.card_bg, true),
            ("次正文/面板底色", self.text_secondary, self.panel_bg, true),
            ("屏显主字/屏显底色", self.lcd_primary, self.lcd_bg, true),
            ("屏显辅字/屏显底色", self.lcd_secondary, self.lcd_bg, true),
            (
                "强调按钮字/强调底色",
                self.text_on_accent,
                self.accent_primary,
                true,
            ),
            ("强边框/面板底色", self.border_strong, self.panel_bg, false),
            ("焦点环/面板底色", self.focus_ring, self.panel_bg, false),
            ("告警色/卡片底色", self.status_critical, self.card_bg, false),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrashRecoveryViewportMetrics {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub dialog_canvas_size: Vec2,
    pub memory_canvas_size: Vec2,
    pub export_canvas_size: Vec2,
}

impl CrashRecoveryViewportMetrics {
    #[must_use]
    pub fn from_viewport(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        let safe_w = width_px.max(960.0);
        let safe_h = height_px.max(640.0);
        let compact = safe_w <= 1080.0 || safe_h <= 740.0;
        let inner_w = (safe_w - 28.0).max(900.0);
        let dialog_h = if compact { 250.0 } else { 290.0 };
        let lower_h = (safe_h - dialog_h - 148.0).max(220.0);
        let split_gap = 12.0;
        let memory_w = ((inner_w - split_gap) * 0.44).max(380.0);
        let export_w = (inner_w - split_gap - memory_w).max(460.0);
        Self {
            width_px: safe_w,
            height_px: safe_h,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            compact,
            dialog_canvas_size: Vec2::new(inner_w, dialog_h),
            memory_canvas_size: Vec2::new(memory_w, lower_h),
            export_canvas_size: Vec2::new(export_w, lower_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrashRecoveryUiAction {
    SelectSession(String),
    TriggerRestoreLatest,
    TriggerSaveAsCopy,
    ToggleDiagnostics,
    RequestIgnoreAndClean,
    ConfirmIgnoreAndClean,
    CancelIgnoreAndClean,
    RetryFromFailure,
    SafeSkipRecovery,
    CloseDialog,
    CompactMemoryAndReleaseCache,
    RequestSafeCancelExport,
    ResumeExportFromCheckpoint,
}

#[derive(Debug, Clone)]
pub struct CrashRecoveryWorkspaceState {
    pub theme_id: DawThemeId,
    pub dialog_fsm: RecoveryDialogFsm,
    pub memory_hud: MemoryBudgetHudState,
    pub export_monitor: StreamingExportMonitorState,
}

impl Default for CrashRecoveryWorkspaceState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            dialog_fsm: RecoveryDialogFsm::new(),
            memory_hud: MemoryBudgetHudState::default(),
            export_monitor: StreamingExportMonitorState::default(),
        }
    }
}

impl CrashRecoveryWorkspaceState {
    #[must_use]
    pub fn sample_full_load(theme_id: DawThemeId) -> Self {
        let mut fsm = RecoveryDialogFsm::new();
        let cards = vec![
            RecoverySessionCard {
                session_id: "session_symphony_01".to_string(),
                project_name: "交响弦乐母带工程".to_string(),
                saved_version: 42,
                wal_recoverable_version: 59,
                delta_transaction_count: 17,
                crash_timestamp_label: "2026-12-30 11:42:18".to_string(),
                crash_timestamp_unix_secs: 1_798_602_138,
                integrity_level: WalIntegrityLevel::TailRepaired,
                tail_frame_healed: true,
                diagnostics: vec![CorruptFrameDiagnostic {
                    frame_index: 59,
                    byte_offset: 184_320,
                    reason: CorruptFrameReason::TruncatedTail,
                    auto_healed: true,
                    preserved_prefix_txs: 17,
                }],
            },
            RecoverySessionCard {
                session_id: "session_vocal_02".to_string(),
                project_name: "人声贴唱与混响编曲".to_string(),
                saved_version: 18,
                wal_recoverable_version: 24,
                delta_transaction_count: 6,
                crash_timestamp_label: "2026-12-30 10:15:04".to_string(),
                crash_timestamp_unix_secs: 1_798_596_904,
                integrity_level: WalIntegrityLevel::Intact,
                tail_frame_healed: false,
                diagnostics: Vec::new(),
            },
        ];
        let _ = fsm.transition(RecoveryDialogEvent::StartScan);
        let _ = fsm.transition(RecoveryDialogEvent::ScanFinished(cards));

        let mut memory_hud = MemoryBudgetHudState::new(512 * 1024 * 1024, 768 * 1024 * 1024);
        memory_hud.apply_telemetry_snapshot(
            628 * 1024 * 1024,
            246 * 1024 * 1024,
            284 * 1024 * 1024,
            128,
            64,
            12,
        );

        let mut export_monitor = StreamingExportMonitorState::new();
        export_monitor.apply_preflight_result(DiskPreflightStatus::Passed {
            required_bytes: 1_640 * 1024 * 1024,
            available_bytes: 48_200 * 1024 * 1024,
        });
        export_monitor.begin_stage(ExportStage::StreamRendering);
        export_monitor.set_stems(vec![
            StemExportProgressItem {
                stem_name: "母带总输出".to_string(),
                status: StemExportStatus::Completed,
                completed_frames: 14_400_000,
                total_frames: 14_400_000,
                in_checkpoint: true,
            },
            StemExportProgressItem {
                stem_name: "鼓组编组总线".to_string(),
                status: StemExportStatus::Completed,
                completed_frames: 14_400_000,
                total_frames: 14_400_000,
                in_checkpoint: true,
            },
            StemExportProgressItem {
                stem_name: "弦乐合奏分轨".to_string(),
                status: StemExportStatus::Rendering,
                completed_frames: 9_648_000,
                total_frames: 14_400_000,
                in_checkpoint: false,
            },
            StemExportProgressItem {
                stem_name: "主唱人声分轨".to_string(),
                status: StemExportStatus::Pending,
                completed_frames: 0,
                total_frames: 14_400_000,
                in_checkpoint: false,
            },
        ]);
        export_monitor.update_stem_progress(
            2,
            9_648_000,
            14_400_000,
            42.0,
            21.0,
            892 * 1024 * 1024,
        );

        Self {
            theme_id,
            dialog_fsm: fsm,
            memory_hud,
            export_monitor,
        }
    }

    pub fn apply_action(&mut self, action: CrashRecoveryUiAction) -> bool {
        match action {
            CrashRecoveryUiAction::SelectSession(session_id) => self
                .dialog_fsm
                .transition(RecoveryDialogEvent::SelectSession(session_id))
                .is_ok(),
            CrashRecoveryUiAction::TriggerRestoreLatest => self
                .dialog_fsm
                .selected_session_id()
                .map(str::to_string)
                .is_some_and(|session_id| {
                    self.dialog_fsm
                        .transition(RecoveryDialogEvent::ChooseRestoreLatest { session_id })
                        .is_ok()
                }),
            CrashRecoveryUiAction::TriggerSaveAsCopy => self
                .dialog_fsm
                .selected_session_id()
                .map(str::to_string)
                .is_some_and(|session_id| {
                    self.dialog_fsm
                        .transition(RecoveryDialogEvent::ChooseSaveAsCopy { session_id })
                        .is_ok()
                }),
            CrashRecoveryUiAction::ToggleDiagnostics => {
                if self.dialog_fsm.is_diagnostic_drawer_open() {
                    self.dialog_fsm
                        .transition(RecoveryDialogEvent::CloseDiagnostics)
                        .is_ok()
                } else {
                    self.dialog_fsm
                        .selected_session_id()
                        .map(str::to_string)
                        .is_some_and(|session_id| {
                            self.dialog_fsm
                                .transition(RecoveryDialogEvent::ChooseInspectDiagnostics {
                                    session_id,
                                })
                                .is_ok()
                        })
                }
            }
            CrashRecoveryUiAction::RequestIgnoreAndClean => self
                .dialog_fsm
                .selected_session_id()
                .map(str::to_string)
                .is_some_and(|session_id| {
                    self.dialog_fsm
                        .transition(RecoveryDialogEvent::RequestIgnoreAndClean { session_id })
                        .is_ok()
                }),
            CrashRecoveryUiAction::ConfirmIgnoreAndClean => self
                .dialog_fsm
                .pending_discard_confirmation()
                .map(|c| c.session_id.clone())
                .is_some_and(|session_id| {
                    self.dialog_fsm
                        .transition(RecoveryDialogEvent::ConfirmIgnoreAndClean { session_id })
                        .is_ok()
                }),
            CrashRecoveryUiAction::CancelIgnoreAndClean => self
                .dialog_fsm
                .transition(RecoveryDialogEvent::CancelIgnoreAndClean)
                .is_ok(),
            CrashRecoveryUiAction::RetryFromFailure => self
                .dialog_fsm
                .transition(RecoveryDialogEvent::RetryToPrompting)
                .is_ok(),
            CrashRecoveryUiAction::SafeSkipRecovery => self
                .dialog_fsm
                .transition(RecoveryDialogEvent::SafeSkipToWorkspace)
                .is_ok(),
            CrashRecoveryUiAction::CloseDialog => self
                .dialog_fsm
                .transition(RecoveryDialogEvent::Dismiss)
                .is_ok(),
            CrashRecoveryUiAction::CompactMemoryAndReleaseCache => {
                self.memory_hud.trigger_compact_and_release().is_some()
            }
            CrashRecoveryUiAction::RequestSafeCancelExport => {
                self.export_monitor.request_safe_cancel()
            }
            CrashRecoveryUiAction::ResumeExportFromCheckpoint => {
                self.export_monitor.resume_from_checkpoint()
            }
        }
    }
}

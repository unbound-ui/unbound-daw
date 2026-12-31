use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use super::copy::{
    COPY_STATUS_ARCHIVE_OPENED, COPY_STATUS_ARCHIVE_SEALED, COPY_STATUS_ARCHIVE_WEAK_KEY,
    COPY_STATUS_CRL_REFRESHED, COPY_STATUS_KEY_RESTORED, COPY_STATUS_KEY_REVOKED,
    COPY_STATUS_READY, COPY_STATUS_SANDBOX_BYPASSED, COPY_STATUS_SANDBOX_RECOVERED,
    COPY_STATUS_SIG_REJECTED, COPY_STATUS_SIG_VERIFIED,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const EXTENSION_HUB_MAX_PRIMITIVES: usize = 1100;
pub const EXTENSION_HUB_PACK_COMBINED_MAX_PRIMITIVES: usize = 2100;
pub const MAX_VISIBLE_EXTENSION_ROWS: usize = 8;
pub const MAX_VISIBLE_TRUST_KEY_ROWS: usize = 6;
pub const MAX_VISIBLE_ARCHIVE_ROWS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ExtensionDistHubTab {
    #[default]
    InstalledExtensions,
    SecurityTrust,
    ProjectArchive,
}

impl ExtensionDistHubTab {
    pub const ALL: [Self; 3] = [
        Self::InstalledExtensions,
        Self::SecurityTrust,
        Self::ProjectArchive,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExtensionTrustStatus {
    Verified,
    Unsigned,
    Revoked,
    Incompatible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SandboxHealthStatus {
    Healthy,
    SafeBypass,
    FaultIsolated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PassphraseStrength {
    Empty,
    Weak,
    Medium,
    Strong,
}

impl PassphraseStrength {
    #[must_use]
    pub const fn ratio(self) -> f32 {
        match self {
            Self::Empty => 0.0,
            Self::Weak => 0.30,
            Self::Medium => 0.65,
            Self::Strong => 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionItemVm {
    pub extension_id: String,
    pub display_name_zh: String,
    pub publisher_zh: String,
    pub version_label: String,
    pub trust_status: ExtensionTrustStatus,
    pub sandbox_status: SandboxHealthStatus,
    pub missing_for_project: bool,
    pub fault_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustKeyEntryVm {
    pub key_id: String,
    pub publisher_zh: String,
    pub valid_range_zh: String,
    pub revoked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEntryVm {
    pub archive_id: String,
    pub display_name_zh: String,
    pub dependency_count: usize,
    pub missing_count: usize,
    pub signature_valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionDistHubState {
    pub theme_id: DawThemeId,
    pub active_tab: ExtensionDistHubTab,
    pub extensions: Vec<ExtensionItemVm>,
    pub selected_ext_index: usize,
    pub ext_scroll_offset: usize,
    pub trust_keys: Vec<TrustKeyEntryVm>,
    pub selected_key_index: usize,
    pub crl_sequence: u64,
    pub archives: Vec<ArchiveEntryVm>,
    pub selected_archive_index: usize,
    pub passphrase_strength: PassphraseStrength,
    pub focus_index: usize,
    pub status_message: &'static str,
}

impl Default for ExtensionDistHubState {
    fn default() -> Self {
        Self::demo()
    }
}

impl ExtensionDistHubState {
    #[must_use]
    pub fn demo() -> Self {
        let extensions = vec![
            ExtensionItemVm {
                extension_id: "ext.analog_tape".to_string(),
                display_name_zh: "模拟磁带饱和处理器".to_string(),
                publisher_zh: "无界官方音频工坊".to_string(),
                version_label: "1.4.2".to_string(),
                trust_status: ExtensionTrustStatus::Verified,
                sandbox_status: SandboxHealthStatus::Healthy,
                missing_for_project: false,
                fault_count: 0,
            },
            ExtensionItemVm {
                extension_id: "ext.hall_reverb".to_string(),
                display_name_zh: "音乐厅卷积混响引擎".to_string(),
                publisher_zh: "声景律动工作室".to_string(),
                version_label: "2.1.0".to_string(),
                trust_status: ExtensionTrustStatus::Verified,
                sandbox_status: SandboxHealthStatus::SafeBypass,
                missing_for_project: true,
                fault_count: 1,
            },
            ExtensionItemVm {
                extension_id: "ext.legacy_comp".to_string(),
                display_name_zh: "旧版动态压限扩展".to_string(),
                publisher_zh: "独立声音实验室".to_string(),
                version_label: "0.8.5".to_string(),
                trust_status: ExtensionTrustStatus::Incompatible,
                sandbox_status: SandboxHealthStatus::FaultIsolated,
                missing_for_project: false,
                fault_count: 3,
            },
            ExtensionItemVm {
                extension_id: "ext.revoked_filter".to_string(),
                display_name_zh: "实验型谐振滤波器".to_string(),
                publisher_zh: "未验证发布者".to_string(),
                version_label: "1.0.0".to_string(),
                trust_status: ExtensionTrustStatus::Revoked,
                sandbox_status: SandboxHealthStatus::FaultIsolated,
                missing_for_project: false,
                fault_count: 2,
            },
        ];

        let trust_keys = vec![
            TrustKeyEntryVm {
                key_id: "key.official.root".to_string(),
                publisher_zh: "无界官方根证书".to_string(),
                valid_range_zh: "长期有效".to_string(),
                revoked: false,
            },
            TrustKeyEntryVm {
                key_id: "key.partner.soundscape".to_string(),
                publisher_zh: "声景律动工作室".to_string(),
                valid_range_zh: "正常有效".to_string(),
                revoked: false,
            },
            TrustKeyEntryVm {
                key_id: "key.legacy.deprecated".to_string(),
                publisher_zh: "已撤回测试密钥".to_string(),
                valid_range_zh: "已过期吊销".to_string(),
                revoked: true,
            },
        ];

        let archives = vec![
            ArchiveEntryVm {
                archive_id: "arc.master.001".to_string(),
                display_name_zh: "专辑母带交付归档".to_string(),
                dependency_count: 4,
                missing_count: 0,
                signature_valid: true,
            },
            ArchiveEntryVm {
                archive_id: "arc.film.002".to_string(),
                display_name_zh: "配乐分轨协作包".to_string(),
                dependency_count: 3,
                missing_count: 1,
                signature_valid: true,
            },
        ];

        Self {
            theme_id: DawThemeId::Dark,
            active_tab: ExtensionDistHubTab::InstalledExtensions,
            extensions,
            selected_ext_index: 0,
            ext_scroll_offset: 0,
            trust_keys,
            selected_key_index: 0,
            crl_sequence: 12,
            archives,
            selected_archive_index: 0,
            passphrase_strength: PassphraseStrength::Strong,
            focus_index: 0,
            status_message: COPY_STATUS_READY,
        }
    }

    #[must_use]
    pub fn selected_extension(&self) -> Option<&ExtensionItemVm> {
        self.extensions.get(self.selected_ext_index)
    }

    #[must_use]
    pub fn selected_key(&self) -> Option<&TrustKeyEntryVm> {
        self.trust_keys.get(self.selected_key_index)
    }

    #[must_use]
    pub fn selected_archive(&self) -> Option<&ArchiveEntryVm> {
        self.archives.get(self.selected_archive_index)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionDistHubAction {
    SelectTab(ExtensionDistHubTab),
    SelectExtensionRow(usize),
    SetExtensionScrollOffset(usize),
    VerifySelectedSignature,
    RecoverSelectedSandbox,
    ToggleSelectedBypass,
    SelectTrustKeyRow(usize),
    RevokeSelectedKey,
    RestoreSelectedKey,
    RefreshRevocationList,
    SelectArchiveRow(usize),
    SetPassphraseStrength(PassphraseStrength),
    SealArchive,
    OpenArchive,
    FocusNext,
    FocusPrev,
    SetTheme(DawThemeId),
}

pub fn apply_extension_hub_action(
    state: &mut ExtensionDistHubState,
    action: ExtensionDistHubAction,
) {
    match action {
        ExtensionDistHubAction::SelectTab(tab) => {
            state.active_tab = tab;
            state.status_message = COPY_STATUS_READY;
        }
        ExtensionDistHubAction::SelectExtensionRow(idx) => {
            if !state.extensions.is_empty() {
                state.selected_ext_index = idx.min(state.extensions.len() - 1);
            } else {
                state.selected_ext_index = 0;
            }
        }
        ExtensionDistHubAction::SetExtensionScrollOffset(offset) => {
            let max_off = state
                .extensions
                .len()
                .saturating_sub(MAX_VISIBLE_EXTENSION_ROWS);
            state.ext_scroll_offset = offset.min(max_off);
        }
        ExtensionDistHubAction::VerifySelectedSignature => {
            if let Some(ext) = state.extensions.get(state.selected_ext_index) {
                state.status_message = match ext.trust_status {
                    ExtensionTrustStatus::Verified => COPY_STATUS_SIG_VERIFIED,
                    ExtensionTrustStatus::Unsigned
                    | ExtensionTrustStatus::Revoked
                    | ExtensionTrustStatus::Incompatible => COPY_STATUS_SIG_REJECTED,
                };
            }
        }
        ExtensionDistHubAction::RecoverSelectedSandbox => {
            if let Some(ext) = state.extensions.get_mut(state.selected_ext_index) {
                if ext.trust_status == ExtensionTrustStatus::Verified {
                    ext.sandbox_status = SandboxHealthStatus::Healthy;
                    ext.fault_count = 0;
                    state.status_message = COPY_STATUS_SANDBOX_RECOVERED;
                } else {
                    ext.sandbox_status = SandboxHealthStatus::FaultIsolated;
                    state.status_message = COPY_STATUS_SIG_REJECTED;
                }
            }
        }
        ExtensionDistHubAction::ToggleSelectedBypass => {
            if let Some(ext) = state.extensions.get_mut(state.selected_ext_index) {
                if ext.sandbox_status == SandboxHealthStatus::SafeBypass {
                    ext.sandbox_status = SandboxHealthStatus::Healthy;
                    state.status_message = COPY_STATUS_SANDBOX_RECOVERED;
                } else {
                    ext.sandbox_status = SandboxHealthStatus::SafeBypass;
                    state.status_message = COPY_STATUS_SANDBOX_BYPASSED;
                }
            }
        }
        ExtensionDistHubAction::SelectTrustKeyRow(idx) => {
            if !state.trust_keys.is_empty() {
                state.selected_key_index = idx.min(state.trust_keys.len() - 1);
            } else {
                state.selected_key_index = 0;
            }
        }
        ExtensionDistHubAction::RevokeSelectedKey => {
            if let Some(key) = state.trust_keys.get_mut(state.selected_key_index) {
                key.revoked = true;
                state.crl_sequence = state.crl_sequence.saturating_add(1);
                state.status_message = COPY_STATUS_KEY_REVOKED;
            }
        }
        ExtensionDistHubAction::RestoreSelectedKey => {
            if let Some(key) = state.trust_keys.get_mut(state.selected_key_index) {
                key.revoked = false;
                state.crl_sequence = state.crl_sequence.saturating_add(1);
                state.status_message = COPY_STATUS_KEY_RESTORED;
            }
        }
        ExtensionDistHubAction::RefreshRevocationList => {
            state.crl_sequence = state.crl_sequence.saturating_add(1);
            state.status_message = COPY_STATUS_CRL_REFRESHED;
        }
        ExtensionDistHubAction::SelectArchiveRow(idx) => {
            if !state.archives.is_empty() {
                state.selected_archive_index = idx.min(state.archives.len() - 1);
            } else {
                state.selected_archive_index = 0;
            }
        }
        ExtensionDistHubAction::SetPassphraseStrength(strength) => {
            state.passphrase_strength = strength;
        }
        ExtensionDistHubAction::SealArchive => {
            state.status_message = match state.passphrase_strength {
                PassphraseStrength::Empty | PassphraseStrength::Weak => {
                    COPY_STATUS_ARCHIVE_WEAK_KEY
                }
                PassphraseStrength::Medium | PassphraseStrength::Strong => {
                    COPY_STATUS_ARCHIVE_SEALED
                }
            };
        }
        ExtensionDistHubAction::OpenArchive => {
            if let Some(arc) = state.archives.get(state.selected_archive_index) {
                state.status_message = if arc.signature_valid {
                    COPY_STATUS_ARCHIVE_OPENED
                } else {
                    COPY_STATUS_SIG_REJECTED
                };
            }
        }
        ExtensionDistHubAction::FocusNext => {
            state.focus_index = (state.focus_index + 1) % 6;
        }
        ExtensionDistHubAction::FocusPrev => {
            state.focus_index = if state.focus_index == 0 {
                5
            } else {
                state.focus_index - 1
            };
        }
        ExtensionDistHubAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtensionHubLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub tab_bar_rect: Rect,
    pub primary_rect: Rect,
    pub side_rect: Rect,
    pub footer_rect: Rect,
}

impl ExtensionHubLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let gap = 8.0;
        let inner_w = (rect.size.x - pad * 2.0).max(320.0);
        let header_h = 56.0;
        let tab_h = 40.0;
        let footer_h = 38.0;
        let body_y = rect.origin.y + pad + header_h + gap + tab_h + gap;
        let body_h =
            (rect.size.y - (pad * 2.0 + header_h + tab_h + footer_h + gap * 3.0)).max(160.0);
        let primary_w = (inner_w * 0.60).max(200.0);
        let side_w = (inner_w - primary_w - gap).max(160.0);

        Self {
            root_rect: rect,
            header_rect: Rect::new(rect.origin.x + pad, rect.origin.y + pad, inner_w, header_h),
            tab_bar_rect: Rect::new(
                rect.origin.x + pad,
                rect.origin.y + pad + header_h + gap,
                inner_w,
                tab_h,
            ),
            primary_rect: Rect::new(rect.origin.x + pad, body_y, primary_w, body_h),
            side_rect: Rect::new(
                rect.origin.x + pad + primary_w + gap,
                body_y,
                side_w,
                body_h,
            ),
            footer_rect: Rect::new(
                rect.origin.x + pad,
                body_y + body_h + gap,
                inner_w,
                footer_h,
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtensionHubRenderStats {
    pub header_primitives: usize,
    pub tab_primitives: usize,
    pub primary_primitives: usize,
    pub side_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

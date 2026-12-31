use super::state::{
    ExtensionDistHubTab, ExtensionTrustStatus, PassphraseStrength, SandboxHealthStatus,
};

pub const COPY_PANEL_TITLE: &str = "扩展与归档分发中心";
pub const COPY_PANEL_SUBTITLE: &str = "白盒扩展签名核验 · 实时沙箱隔离状态 · 加密工程归档向导";
pub const COPY_ACC_ROOT: &str = "扩展与归档分发中心主面板";
pub const COPY_ACC_CANVAS: &str = "已装扩展、安全信任与工程归档管理画布";
pub const COPY_ACC_TAB_BAR: &str = "扩展与归档分发中心功能页签栏";

pub const COPY_TAB_EXTENSIONS: &str = "已装扩展";
pub const COPY_TAB_TRUST: &str = "安全信任";
pub const COPY_TAB_ARCHIVE: &str = "工程归档";

pub const COPY_TRUST_VERIFIED: &str = "已验证";
pub const COPY_TRUST_UNSIGNED: &str = "未签名";
pub const COPY_TRUST_REVOKED: &str = "已吊销";
pub const COPY_TRUST_INCOMPATIBLE: &str = "版本不兼容";

pub const COPY_SANDBOX_HEALTHY: &str = "正常运行";
pub const COPY_SANDBOX_BYPASS: &str = "安全旁通";
pub const COPY_SANDBOX_ISOLATED: &str = "故障隔离";
pub const COPY_BTN_RECOVER_SANDBOX: &str = "一键恢复";

pub const COPY_SECTION_EXT_LIST: &str = "本地已登记白盒扩展";
pub const COPY_SECTION_EXT_DETAIL: &str = "扩展签名与运行详情";
pub const COPY_EMPTY_EXTENSIONS: &str = "当前暂无已登记的白盒扩展";
pub const COPY_LABEL_PUBLISHER: &str = "发布者";
pub const COPY_LABEL_VERSION: &str = "版本";
pub const COPY_LABEL_SIGNATURE_STATE: &str = "签名状态";
pub const COPY_LABEL_SANDBOX_STATE: &str = "沙箱状态";
pub const COPY_LABEL_MISSING_HINT: &str = "工程依赖此扩展，当前已自动切换为安全旁通预览";
pub const COPY_BTN_INSPECT_SIG: &str = "重新核验签名";
pub const COPY_BTN_TOGGLE_BYPASS: &str = "切换安全旁通";

pub const COPY_SECTION_TRUST_KEYS: &str = "受信任发布密钥账本";
pub const COPY_LABEL_KEY_ACTIVE: &str = "生效中";
pub const COPY_LABEL_KEY_REVOKED: &str = "已吊销";
pub const COPY_LABEL_CRL_SEQ: &str = "吊销列表序号";
pub const COPY_BTN_REVOKE_KEY: &str = "吊销此密钥";
pub const COPY_BTN_RESTORE_KEY: &str = "恢复信任";
pub const COPY_BTN_REFRESH_TRUST: &str = "刷新吊销列表";
pub const COPY_EMPTY_KEYS: &str = "暂无已登记的发布者密钥";

pub const COPY_SECTION_ARCHIVE_WIZARD: &str = "加密工程归档封包与解包向导";
pub const COPY_LABEL_ARCHIVE_LIST: &str = "最近分发归档记录";
pub const COPY_LABEL_PASSPHRASE_STRENGTH: &str = "口令强度";
pub const COPY_STRENGTH_EMPTY: &str = "未输入";
pub const COPY_STRENGTH_WEAK: &str = "偏弱";
pub const COPY_STRENGTH_MEDIUM: &str = "适中";
pub const COPY_STRENGTH_STRONG: &str = "较强";
pub const COPY_LABEL_DEP_CHECKLIST: &str = "扩展依赖核验清单";
pub const COPY_LABEL_DEP_READY: &str = "已就绪";
pub const COPY_LABEL_DEP_BYPASS_PREVIEW: &str = "缺失扩展，将安全旁通预览";
pub const COPY_BTN_SEAL_ARCHIVE: &str = "生成加密归档";
pub const COPY_BTN_OPEN_ARCHIVE: &str = "校验并解包";
pub const COPY_EMPTY_ARCHIVES: &str = "暂无加密工程归档记录";

pub const COPY_STATUS_READY: &str = "已就绪，可查看扩展签名、密钥信任与加密归档状态";
pub const COPY_STATUS_SIG_VERIFIED: &str = "扩展签名核验通过，可安全加载运行";
pub const COPY_STATUS_SIG_REJECTED: &str = "签名异常或已吊销，已阻止加载并保持安全隔离";
pub const COPY_STATUS_SANDBOX_RECOVERED: &str = "已恢复扩展至正常运行状态";
pub const COPY_STATUS_SANDBOX_BYPASSED: &str = "已将选中扩展切换为安全旁通";
pub const COPY_STATUS_KEY_REVOKED: &str = "已吊销目标密钥，相关扩展将在下次校验时被拦截";
pub const COPY_STATUS_KEY_RESTORED: &str = "已恢复目标密钥的信任状态";
pub const COPY_STATUS_CRL_REFRESHED: &str = "已刷新本地吊销列表与密钥信任账本";
pub const COPY_STATUS_ARCHIVE_SEALED: &str = "加密工程归档封包已完成";
pub const COPY_STATUS_ARCHIVE_OPENED: &str = "归档完整性核验通过，已准备安全解包";
pub const COPY_STATUS_ARCHIVE_WEAK_KEY: &str = "口令强度不足，请先提升口令复杂度再封包";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_ACC_TAB_BAR,
    COPY_TAB_EXTENSIONS,
    COPY_TAB_TRUST,
    COPY_TAB_ARCHIVE,
    COPY_TRUST_VERIFIED,
    COPY_TRUST_UNSIGNED,
    COPY_TRUST_REVOKED,
    COPY_TRUST_INCOMPATIBLE,
    COPY_SANDBOX_HEALTHY,
    COPY_SANDBOX_BYPASS,
    COPY_SANDBOX_ISOLATED,
    COPY_BTN_RECOVER_SANDBOX,
    COPY_SECTION_EXT_LIST,
    COPY_SECTION_EXT_DETAIL,
    COPY_EMPTY_EXTENSIONS,
    COPY_LABEL_PUBLISHER,
    COPY_LABEL_VERSION,
    COPY_LABEL_SIGNATURE_STATE,
    COPY_LABEL_SANDBOX_STATE,
    COPY_LABEL_MISSING_HINT,
    COPY_BTN_INSPECT_SIG,
    COPY_BTN_TOGGLE_BYPASS,
    COPY_SECTION_TRUST_KEYS,
    COPY_LABEL_KEY_ACTIVE,
    COPY_LABEL_KEY_REVOKED,
    COPY_LABEL_CRL_SEQ,
    COPY_BTN_REVOKE_KEY,
    COPY_BTN_RESTORE_KEY,
    COPY_BTN_REFRESH_TRUST,
    COPY_EMPTY_KEYS,
    COPY_SECTION_ARCHIVE_WIZARD,
    COPY_LABEL_ARCHIVE_LIST,
    COPY_LABEL_PASSPHRASE_STRENGTH,
    COPY_STRENGTH_EMPTY,
    COPY_STRENGTH_WEAK,
    COPY_STRENGTH_MEDIUM,
    COPY_STRENGTH_STRONG,
    COPY_LABEL_DEP_CHECKLIST,
    COPY_LABEL_DEP_READY,
    COPY_LABEL_DEP_BYPASS_PREVIEW,
    COPY_BTN_SEAL_ARCHIVE,
    COPY_BTN_OPEN_ARCHIVE,
    COPY_EMPTY_ARCHIVES,
    COPY_STATUS_READY,
    COPY_STATUS_SIG_VERIFIED,
    COPY_STATUS_SIG_REJECTED,
    COPY_STATUS_SANDBOX_RECOVERED,
    COPY_STATUS_SANDBOX_BYPASSED,
    COPY_STATUS_KEY_REVOKED,
    COPY_STATUS_KEY_RESTORED,
    COPY_STATUS_CRL_REFRESHED,
    COPY_STATUS_ARCHIVE_SEALED,
    COPY_STATUS_ARCHIVE_OPENED,
    COPY_STATUS_ARCHIVE_WEAK_KEY,
];

#[must_use]
pub const fn tab_label(tab: ExtensionDistHubTab) -> &'static str {
    match tab {
        ExtensionDistHubTab::InstalledExtensions => COPY_TAB_EXTENSIONS,
        ExtensionDistHubTab::SecurityTrust => COPY_TAB_TRUST,
        ExtensionDistHubTab::ProjectArchive => COPY_TAB_ARCHIVE,
    }
}

#[must_use]
pub const fn trust_status_label(status: ExtensionTrustStatus) -> &'static str {
    match status {
        ExtensionTrustStatus::Verified => COPY_TRUST_VERIFIED,
        ExtensionTrustStatus::Unsigned => COPY_TRUST_UNSIGNED,
        ExtensionTrustStatus::Revoked => COPY_TRUST_REVOKED,
        ExtensionTrustStatus::Incompatible => COPY_TRUST_INCOMPATIBLE,
    }
}

#[must_use]
pub const fn sandbox_status_label(status: SandboxHealthStatus) -> &'static str {
    match status {
        SandboxHealthStatus::Healthy => COPY_SANDBOX_HEALTHY,
        SandboxHealthStatus::SafeBypass => COPY_SANDBOX_BYPASS,
        SandboxHealthStatus::FaultIsolated => COPY_SANDBOX_ISOLATED,
    }
}

#[must_use]
pub const fn passphrase_strength_label(strength: PassphraseStrength) -> &'static str {
    match strength {
        PassphraseStrength::Empty => COPY_STRENGTH_EMPTY,
        PassphraseStrength::Weak => COPY_STRENGTH_WEAK,
        PassphraseStrength::Medium => COPY_STRENGTH_MEDIUM,
        PassphraseStrength::Strong => COPY_STRENGTH_STRONG,
    }
}

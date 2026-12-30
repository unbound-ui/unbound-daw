use crate::views::extension_sdk_ui::view_model::ExtensionCardStatus;

pub const COPY_PANEL_TITLE: &str = "诊断反馈与扩展市场";
pub const COPY_PANEL_SUBTITLE: &str = "离线脱敏诊断包审阅导出 · 白盒纯 Rust 扩展签名与沙箱治理";
pub const COPY_HEADER_BADGE_SAFE: &str = "可信链已就绪";
pub const COPY_HEADER_BADGE_ALERT: &str = "存在隔离或异常项";

pub const COPY_TAB_DIAGNOSTICS: &str = "离线诊断包";
pub const COPY_TAB_EXTENSIONS: &str = "扩展市场与治理";

pub const COPY_SECTION_CONSENT: &str = "隐私授权门禁（仅限本地导出）";
pub const COPY_CONSENT_ENABLED: &str = "已授权：允许生成脱敏离线诊断包";
pub const COPY_CONSENT_DENIED: &str = "未授权：已禁用诊断包生成与导出";
pub const COPY_BTN_ENABLE_CONSENT: &str = "开启本地授权";
pub const COPY_BTN_REVOKE_CONSENT: &str = "撤回本地授权";
pub const COPY_CONSENT_HINT: &str = "默认不向任何远程服务器上传数据，导出文件仅保存在本机磁盘";

pub const COPY_SECTION_BUNDLE: &str = "最近离线诊断包摘要";
pub const COPY_LABEL_BUNDLE_ID: &str = "诊断包编号";
pub const COPY_VALUE_BUNDLE_NONE: &str = "尚未生成诊断包";
pub const COPY_LABEL_SCRUBBED: &str = "已脱敏敏感项";
pub const COPY_LABEL_INTEGRITY: &str = "完整性校验";
pub const COPY_INTEGRITY_OK: &str = "校验通过（CRC32C / FNV-64 一致）";
pub const COPY_INTEGRITY_FAILED: &str = "校验异常：文件可能已损坏";
pub const COPY_INTEGRITY_PENDING: &str = "待生成";

pub const COPY_SECTION_REDACTION: &str = "脱敏保护范围";
pub const COPY_REDACTION_SUMMARY: &str =
    "自动清除本机用户名、家目录路径、凭证令牌前缀与敏感音频工程文件名";
pub const COPY_BTN_EXPORT_BUNDLE: &str = "导出脱敏诊断包";
pub const COPY_BTN_EXPORT_DISABLED: &str = "未授权 · 导出已禁用";

pub const COPY_METRIC_TOTAL: &str = "已安装扩展";
pub const COPY_METRIC_ENABLED: &str = "已启用";
pub const COPY_METRIC_QUARANTINED: &str = "隔离 / 失效";
pub const COPY_METRIC_AVG_SCORE: &str = "平均认证分";
pub const COPY_METRIC_SCORE_NONE: &str = "暂无";

pub const COPY_EMPTY_EXTENSIONS_TITLE: &str = "暂未安装任何白盒扩展";
pub const COPY_EMPTY_EXTENSIONS_DESC: &str =
    "当前未加载纯 Rust 白盒扩展模块，所有信号处理均由核心内置引擎执行";

pub const COPY_STATUS_VERIFIED_ENABLED: &str = "已验签 · 已启用";
pub const COPY_STATUS_VERIFIED_DISABLED: &str = "已验签 · 已停用";
pub const COPY_STATUS_QUARANTINED: &str = "已隔离保护";
pub const COPY_STATUS_SIGNATURE_INVALID: &str = "签名无效 · 自动隔离";

pub const COPY_LABEL_CERT_SCORE: &str = "沙箱认证";
pub const COPY_LABEL_PARAM_COUNT: &str = "参数数";
pub const COPY_BTN_EXT_ENABLE: &str = "启用";
pub const COPY_BTN_EXT_DISABLE: &str = "停用";
pub const COPY_BTN_EXT_QUARANTINE: &str = "隔离";
pub const COPY_BTN_EXT_REVERIFY: &str = "重新验签";
pub const COPY_BADGE_SIG_VERIFIED: &str = "签名已验证";
pub const COPY_BADGE_SIG_INVALID: &str = "签名失效";
pub const COPY_TRUNCATED_NOTICE: &str = "已按图元预算上限折叠部分扩展卡片";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_HEADER_BADGE_SAFE,
    COPY_HEADER_BADGE_ALERT,
    COPY_TAB_DIAGNOSTICS,
    COPY_TAB_EXTENSIONS,
    COPY_SECTION_CONSENT,
    COPY_CONSENT_ENABLED,
    COPY_CONSENT_DENIED,
    COPY_BTN_ENABLE_CONSENT,
    COPY_BTN_REVOKE_CONSENT,
    COPY_CONSENT_HINT,
    COPY_SECTION_BUNDLE,
    COPY_LABEL_BUNDLE_ID,
    COPY_VALUE_BUNDLE_NONE,
    COPY_LABEL_SCRUBBED,
    COPY_LABEL_INTEGRITY,
    COPY_INTEGRITY_OK,
    COPY_INTEGRITY_FAILED,
    COPY_INTEGRITY_PENDING,
    COPY_SECTION_REDACTION,
    COPY_REDACTION_SUMMARY,
    COPY_BTN_EXPORT_BUNDLE,
    COPY_BTN_EXPORT_DISABLED,
    COPY_METRIC_TOTAL,
    COPY_METRIC_ENABLED,
    COPY_METRIC_QUARANTINED,
    COPY_METRIC_AVG_SCORE,
    COPY_METRIC_SCORE_NONE,
    COPY_EMPTY_EXTENSIONS_TITLE,
    COPY_EMPTY_EXTENSIONS_DESC,
    COPY_STATUS_VERIFIED_ENABLED,
    COPY_STATUS_VERIFIED_DISABLED,
    COPY_STATUS_QUARANTINED,
    COPY_STATUS_SIGNATURE_INVALID,
    COPY_LABEL_CERT_SCORE,
    COPY_LABEL_PARAM_COUNT,
    COPY_BTN_EXT_ENABLE,
    COPY_BTN_EXT_DISABLE,
    COPY_BTN_EXT_QUARANTINE,
    COPY_BTN_EXT_REVERIFY,
    COPY_BADGE_SIG_VERIFIED,
    COPY_BADGE_SIG_INVALID,
    COPY_TRUNCATED_NOTICE,
];

#[must_use]
pub const fn status_label(status: ExtensionCardStatus) -> &'static str {
    match status {
        ExtensionCardStatus::VerifiedEnabled => COPY_STATUS_VERIFIED_ENABLED,
        ExtensionCardStatus::VerifiedDisabled => COPY_STATUS_VERIFIED_DISABLED,
        ExtensionCardStatus::Quarantined => COPY_STATUS_QUARANTINED,
        ExtensionCardStatus::SignatureInvalid => COPY_STATUS_SIGNATURE_INVALID,
    }
}

#[must_use]
pub const fn signature_badge_label(status: ExtensionCardStatus) -> &'static str {
    match status {
        ExtensionCardStatus::SignatureInvalid => COPY_BADGE_SIG_INVALID,
        ExtensionCardStatus::VerifiedEnabled
        | ExtensionCardStatus::VerifiedDisabled
        | ExtensionCardStatus::Quarantined => COPY_BADGE_SIG_VERIFIED,
    }
}

#[must_use]
pub fn format_scrubbed_count(count: u32) -> String {
    format!("{count} 项")
}

#[must_use]
pub fn format_cert_score(score: u8) -> String {
    format!("{score} / 100 分")
}

#[must_use]
pub fn format_param_count(count: u16) -> String {
    format!("{count} 个")
}

#[must_use]
pub fn format_extension_meta(extension_id: &str, version: &str) -> String {
    format!("{extension_id} · 版本 {version}")
}

#[must_use]
pub fn format_tab_with_count(label: &str, count: usize) -> String {
    format!("{label}（{count}）")
}

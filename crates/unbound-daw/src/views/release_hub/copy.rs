use crate::views::release_hub::types::{AudioLatencyPreset, HealthLevel, ReleaseChannel};

pub const COPY_RH_TITLE: &str = "商业发布中心与离线诊断";
pub const COPY_RH_SUBTITLE: &str = "版本更新通道管理、运行环境健康自检与纯离线隐私脱敏诊断包";
pub const COPY_RH_BADGE_OFFLINE: &str = "纯离线 · 零遥测";
pub const COPY_RH_BADGE_PRIVACY_GUARD: &str = "零音频与工程内容打包";

pub const COPY_RH_TAB_OVERVIEW: &str = "发布与更新";
pub const COPY_RH_TAB_HEALTH: &str = "环境自检";
pub const COPY_RH_TAB_DIAGNOSTICS: &str = "离线诊断包";
pub const COPY_RH_TAB_ABOUT: &str = "关于与许可";

pub const COPY_RH_SECTION_UPDATE: &str = "版本与更新通道";
pub const COPY_RH_SECTION_HEALTH: &str = "系统与音频健康巡检";
pub const COPY_RH_SECTION_PRESET: &str = "首启延迟档位建议";
pub const COPY_RH_SECTION_DIAGNOSTICS: &str = "离线脱敏诊断包构建器";
pub const COPY_RH_SECTION_PREVIEW: &str = "包内文件透明预览";
pub const COPY_RH_SECTION_PRIVACY_RULES: &str = "强制隐私脱敏规则";
pub const COPY_RH_SECTION_ABOUT: &str = "软件版本与开源许可";

pub const COPY_RH_BTN_CHECK_UPDATE: &str = "检查更新";
pub const COPY_RH_BTN_DOWNLOAD_UPDATE: &str = "下载增量更新";
pub const COPY_RH_BTN_RESTART_APPLY: &str = "重启并应用更新";
pub const COPY_RH_BTN_RETRY_UPDATE: &str = "重新检查";
pub const COPY_RH_BTN_REFRESH_HEALTH: &str = "重新巡检";
pub const COPY_RH_BTN_EXPORT_BUNDLE: &str = "生成离线诊断包";
pub const COPY_RH_BTN_TOGGLE_PREVIEW_SHOW: &str = "展开内容预览";
pub const COPY_RH_BTN_TOGGLE_PREVIEW_HIDE: &str = "收起内容预览";

pub const COPY_RH_UPDATE_IDLE: &str = "尚未检查更新，可随时手动查询新版本";
pub const COPY_RH_UPDATE_CHECKING: &str = "正在校验远程签名清单并检查可用版本";
pub const COPY_RH_UPDATE_UP_TO_DATE: &str = "当前已是最新版本，无需更新";
pub const COPY_RH_UPDATE_VERIFYING: &str = "正在校验更新包完整性与数字签名";
pub const COPY_RH_UPDATE_SIGNATURE_OK: &str = "签名已验证";
pub const COPY_RH_UPDATE_SIGNATURE_PENDING: &str = "待校验签名";

pub const COPY_RH_PRIVACY_RULE_HOME: &str = "用户主目录路径强制匿名化";
pub const COPY_RH_PRIVACY_RULE_PROJECT: &str = "工程路径自动哈希脱敏，不保留真实文件名";
pub const COPY_RH_PRIVACY_RULE_ENV: &str = "环境变量严格白名单过滤，敏感密钥与令牌自动清除";
pub const COPY_RH_PRIVACY_RULE_ZERO_MEDIA: &str =
    "绝不包含音频采样、音符数据、完整工程或剪贴板内容";

pub const COPY_RH_BUDGET_BAR_LABEL: &str = "诊断包体积上限与当前估算";
pub const COPY_RH_HEALTH_BAR_LABEL: &str = "核心运行链路健康状态分布";

pub const COPY_RH_ABOUT_COPYRIGHT: &str = "桌面专业数字音频工作站商业发行版";
pub const COPY_RH_ABOUT_LICENSE: &str =
    "本软件遵循商业发行与第三方开源组件许可协议，所有本地创作数据归用户完全所有";
pub const COPY_RH_ABOUT_UPDATER: &str =
    "支持增量差分更新与离线完整性校验，升级过程自动保留本地偏好与工程配置";

pub const COPY_RH_THEME_DARK: &str = "深色";
pub const COPY_RH_THEME_LIGHT: &str = "浅色";

pub const COPY_RH_A11Y_ROOT: &str = "商业发布中心与离线诊断主面板";
pub const COPY_RH_A11Y_UPDATE_CARD: &str = "版本与更新通道卡片";
pub const COPY_RH_A11Y_HEALTH_CARD: &str = "系统与音频环境健康自检卡片";
pub const COPY_RH_A11Y_DIAG_CARD: &str = "离线脱敏诊断包构建与透明预览卡片";
pub const COPY_RH_A11Y_BUDGET_CANVAS: &str = "诊断包体积占用指示条";
pub const COPY_RH_A11Y_HEALTH_CANVAS: &str = "运行环境健康指标分布条";

pub const COPY_RH_ENTRY_MANIFEST: &str = "应用版本、平台信息、音频摘要与白名单环境清单";
pub const COPY_RH_ENTRY_RECOVERY: &str = "只读自动保存与崩溃恢复健康巡检报告";
pub const COPY_RH_ENTRY_LOGS: &str = "最近五百行脱敏运行日志摘录";
pub const COPY_RH_ENTRY_PREFS: &str = "非敏感音频与界面偏好配置快照";

pub const COPY_RH_STATUS_READY: &str = "发布中心已就绪，诊断包仅在本地生成且永不自动上传";
pub const COPY_RH_STATUS_HEALTH_REFRESHED: &str = "已完成本机运行环境与音频链路自检";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_RH_TITLE,
    COPY_RH_SUBTITLE,
    COPY_RH_BADGE_OFFLINE,
    COPY_RH_BADGE_PRIVACY_GUARD,
    COPY_RH_TAB_OVERVIEW,
    COPY_RH_TAB_HEALTH,
    COPY_RH_TAB_DIAGNOSTICS,
    COPY_RH_TAB_ABOUT,
    COPY_RH_SECTION_UPDATE,
    COPY_RH_SECTION_HEALTH,
    COPY_RH_SECTION_PRESET,
    COPY_RH_SECTION_DIAGNOSTICS,
    COPY_RH_SECTION_PREVIEW,
    COPY_RH_SECTION_PRIVACY_RULES,
    COPY_RH_SECTION_ABOUT,
    COPY_RH_BTN_CHECK_UPDATE,
    COPY_RH_BTN_DOWNLOAD_UPDATE,
    COPY_RH_BTN_RESTART_APPLY,
    COPY_RH_BTN_RETRY_UPDATE,
    COPY_RH_BTN_REFRESH_HEALTH,
    COPY_RH_BTN_EXPORT_BUNDLE,
    COPY_RH_BTN_TOGGLE_PREVIEW_SHOW,
    COPY_RH_BTN_TOGGLE_PREVIEW_HIDE,
    COPY_RH_UPDATE_IDLE,
    COPY_RH_UPDATE_CHECKING,
    COPY_RH_UPDATE_UP_TO_DATE,
    COPY_RH_UPDATE_VERIFYING,
    COPY_RH_UPDATE_SIGNATURE_OK,
    COPY_RH_UPDATE_SIGNATURE_PENDING,
    COPY_RH_PRIVACY_RULE_HOME,
    COPY_RH_PRIVACY_RULE_PROJECT,
    COPY_RH_PRIVACY_RULE_ENV,
    COPY_RH_PRIVACY_RULE_ZERO_MEDIA,
    COPY_RH_BUDGET_BAR_LABEL,
    COPY_RH_HEALTH_BAR_LABEL,
    COPY_RH_ABOUT_COPYRIGHT,
    COPY_RH_ABOUT_LICENSE,
    COPY_RH_ABOUT_UPDATER,
    COPY_RH_THEME_DARK,
    COPY_RH_THEME_LIGHT,
    COPY_RH_A11Y_ROOT,
    COPY_RH_A11Y_UPDATE_CARD,
    COPY_RH_A11Y_HEALTH_CARD,
    COPY_RH_A11Y_DIAG_CARD,
    COPY_RH_A11Y_BUDGET_CANVAS,
    COPY_RH_A11Y_HEALTH_CANVAS,
    COPY_RH_ENTRY_MANIFEST,
    COPY_RH_ENTRY_RECOVERY,
    COPY_RH_ENTRY_LOGS,
    COPY_RH_ENTRY_PREFS,
    COPY_RH_STATUS_READY,
    COPY_RH_STATUS_HEALTH_REFRESHED,
];

pub fn channel_label(channel: ReleaseChannel) -> &'static str {
    match channel {
        ReleaseChannel::Stable => "稳定版通道",
        ReleaseChannel::Beta => "公测版通道",
        ReleaseChannel::Preview => "预览版通道",
    }
}

pub fn health_level_label(level: HealthLevel) -> &'static str {
    match level {
        HealthLevel::Healthy => "正常",
        HealthLevel::Warning => "建议关注",
        HealthLevel::Critical => "需要处理",
    }
}

pub fn latency_preset_label(preset: AudioLatencyPreset) -> &'static str {
    match preset {
        AudioLatencyPreset::LowLatency => "低延迟录音（64/128 帧）",
        AudioLatencyPreset::Balanced => "均衡编曲（256 帧）",
        AudioLatencyPreset::HighStability => "高稳定混音（512/1024 帧）",
    }
}

pub fn format_version_badge(version: &str, channel: ReleaseChannel) -> String {
    format!("当前版本 v{version} · {}", channel_label(channel))
}

pub fn format_update_available(latest_version: &str, delta_bytes: u64, full_bytes: u64) -> String {
    let delta_mb = (delta_bytes as f64) / (1024.0 * 1024.0);
    let full_mb = (full_bytes as f64) / (1024.0 * 1024.0);
    format!("发现新版本 v{latest_version}（增量包 {delta_mb:.1} MB / 完整包 {full_mb:.1} MB）")
}

pub fn format_download_progress(progress_percent: u8) -> String {
    format!("正在下载增量更新包（{progress_percent}%）")
}

pub fn format_ready_to_restart(target_version: &str) -> String {
    format!("版本 v{target_version} 已校验就绪，重启后立即生效")
}

pub fn format_bundle_budget(used_bytes: usize, max_bytes: usize) -> String {
    let used_kb = (used_bytes as f64) / 1024.0;
    let max_mb = (max_bytes as f64) / (1024.0 * 1024.0);
    format!("预计体积 {used_kb:.1} KB / 上限 {max_mb:.1} MB")
}

pub fn format_export_success(
    file_name: &str,
    total_bytes: usize,
    redaction_count: usize,
) -> String {
    let kb = (total_bytes as f64) / 1024.0;
    format!("已生成离线诊断包 {file_name}（{kb:.1} KB，已脱敏 {redaction_count} 处敏感信息）")
}

pub fn format_entry_meta(bytes: usize, redactions: usize) -> String {
    let kb = (bytes as f64) / 1024.0;
    format!("{kb:.1} KB · 脱敏 {redactions} 处")
}

use crate::views::recovery_healer_ui::state::{DriverBannerLevel, RecoveryWizardTab};

pub const COPY_WIZARD_TITLE: &str = "音频驱动自愈与工程恢复向导";
pub const COPY_WIZARD_SUBTITLE: &str = "零恐慌启动守护 · 声卡自动回退 · 损坏工程一键修复与缓存清理";
pub const COPY_ACC_ROOT: &str = "音频驱动自愈与崩溃恢复交互向导主面板";
pub const COPY_ACC_CANVAS: &str = "驱动自愈横幅、未保存进度恢复、工程修复对比与缓存清理画布";

pub const COPY_BANNER_HEALTHY: &str = "音频输出设备运行正常，低延迟引擎已就绪";
pub const COPY_BANNER_FALLBACK: &str = "已自动切换至安全音频输出，可随时一键重新检测声卡";
pub const COPY_BANNER_SILENT: &str = "安全静音时钟模式运行中，编曲与保存不受影响";

pub const COPY_TAB_DRIVER: &str = "音频驱动自愈";
pub const COPY_TAB_CRASH: &str = "未保存进度恢复";
pub const COPY_TAB_REPAIR: &str = "损坏工程修复";
pub const COPY_TAB_CACHE: &str = "陈旧缓存清理";

pub const COPY_BTN_REDETECT: &str = "一键重新检测声卡";
pub const COPY_BTN_RESTORE: &str = "恢复选中进度点";
pub const COPY_BTN_ONE_CLICK_REPAIR: &str = "一键修复并打开";
pub const COPY_BTN_CLEAN_CACHE: &str = "清理陈旧恢复缓存";
pub const COPY_BTN_DISMISS_BANNER: &str = "收起提示横幅";

pub const COPY_DIFF_TITLE: &str = "工程修复前后内容对比";
pub const COPY_DIFF_BACKUP_READY: &str = "原始文件已安全备份";
pub const COPY_DIFF_COL_METRIC: &str = "工程项目";
pub const COPY_DIFF_COL_BEFORE: &str = "修复前";
pub const COPY_DIFF_COL_AFTER: &str = "修复后";
pub const COPY_DIFF_TRACKS: &str = "音轨数量";
pub const COPY_DIFF_CLIPS: &str = "编曲片段";
pub const COPY_DIFF_NOTES: &str = "音符事件";
pub const COPY_DIFF_AUDIO_CLIPS: &str = "音频素材片段";
pub const COPY_DIFF_PROTECTED_NODES: &str = "已降级保护的异常节点";
pub const COPY_DIFF_EMPTY: &str = "当前工程结构完整，无需执行损坏修复";

pub const COPY_CACHE_TITLE: &str = "孤儿恢复缓存与过期备份空间回收";
pub const COPY_CACHE_PROTECTED_HINT: &str = "当前活跃会话与最新健康快照将自动受到保护";

pub const COPY_STATUS_READY: &str = "向导已就绪，可使用键盘方向键或回车快速操作";
pub const COPY_STATUS_REDETECTED: &str = "已重新扫描可用音频设备并恢复最佳输出通道";
pub const COPY_STATUS_RESTORED: &str = "已加载选中的自动保存恢复点";
pub const COPY_STATUS_REPAIRED: &str = "工程修复完成，原始文件已安全留档备份";
pub const COPY_STATUS_CLEANED: &str = "陈旧恢复缓存已安全清理并释放磁盘空间";
pub const COPY_STATUS_CANCELLED: &str = "已取消当前操作并返回主视图";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WIZARD_TITLE,
    COPY_WIZARD_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_BANNER_HEALTHY,
    COPY_BANNER_FALLBACK,
    COPY_BANNER_SILENT,
    COPY_TAB_DRIVER,
    COPY_TAB_CRASH,
    COPY_TAB_REPAIR,
    COPY_TAB_CACHE,
    COPY_BTN_REDETECT,
    COPY_BTN_RESTORE,
    COPY_BTN_ONE_CLICK_REPAIR,
    COPY_BTN_CLEAN_CACHE,
    COPY_BTN_DISMISS_BANNER,
    COPY_DIFF_TITLE,
    COPY_DIFF_BACKUP_READY,
    COPY_DIFF_COL_METRIC,
    COPY_DIFF_COL_BEFORE,
    COPY_DIFF_COL_AFTER,
    COPY_DIFF_TRACKS,
    COPY_DIFF_CLIPS,
    COPY_DIFF_NOTES,
    COPY_DIFF_AUDIO_CLIPS,
    COPY_DIFF_PROTECTED_NODES,
    COPY_DIFF_EMPTY,
    COPY_CACHE_TITLE,
    COPY_CACHE_PROTECTED_HINT,
    COPY_STATUS_READY,
    COPY_STATUS_REDETECTED,
    COPY_STATUS_RESTORED,
    COPY_STATUS_REPAIRED,
    COPY_STATUS_CLEANED,
    COPY_STATUS_CANCELLED,
];

#[must_use]
pub const fn banner_copy(level: DriverBannerLevel) -> &'static str {
    match level {
        DriverBannerLevel::Healthy => COPY_BANNER_HEALTHY,
        DriverBannerLevel::FallbackSafeOutput => COPY_BANNER_FALLBACK,
        DriverBannerLevel::SilentClockMode => COPY_BANNER_SILENT,
    }
}

#[must_use]
pub const fn tab_copy(tab: RecoveryWizardTab) -> &'static str {
    match tab {
        RecoveryWizardTab::DriverHeal => COPY_TAB_DRIVER,
        RecoveryWizardTab::CrashRestore => COPY_TAB_CRASH,
        RecoveryWizardTab::ProjectRepair => COPY_TAB_REPAIR,
        RecoveryWizardTab::CacheCleanup => COPY_TAB_CACHE,
    }
}

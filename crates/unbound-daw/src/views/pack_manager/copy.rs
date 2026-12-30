use crate::views::pack_manager::state::{PackCategoryFilter, PackConflictChoice, PackTrustBadge};

pub const COPY_PANEL_TITLE: &str = "商业扩展内容包管理器";
pub const COPY_PANEL_SUBTITLE: &str = "离线签名认证音色包 · 多版本安全回退 · 磁盘空间配额管理";
pub const COPY_ACC_ROOT: &str = "商业扩展内容包管理与离线资源库主面板";
pub const COPY_ACC_CANVAS: &str = "扩展内容包分类筛选、列表浏览、版本回退与空间配额画布";

pub const COPY_CAT_ALL: &str = "全部扩展包";
pub const COPY_CAT_SYNTH: &str = "合成器音色";
pub const COPY_CAT_FX: &str = "效果器链";
pub const COPY_CAT_DRUM: &str = "程序化鼓组";
pub const COPY_CAT_TEMPLATE: &str = "工程模板";

pub const COPY_BADGE_OFFICIAL: &str = "官方签名认证";
pub const COPY_BADGE_TRUSTED: &str = "受信任发布者";
pub const COPY_BADGE_BLOCKED: &str = "签名校验未通过，已阻止加载";

pub const COPY_LICENSE_WHITEBOX: &str = "纯内置引擎生成，零外部采样版权限制";
pub const COPY_EMPTY_LIST: &str = "当前筛选条件下暂无匹配的扩展内容包";

pub const COPY_BTN_INSTALL: &str = "一键安装";
pub const COPY_BTN_INSTALLED: &str = "已安装";
pub const COPY_BTN_ROLLBACK: &str = "回退上一版本";
pub const COPY_BTN_UNINSTALL: &str = "卸载扩展包";
pub const COPY_BTN_CONFLICT_POLICY: &str = "冲突处理策略";
pub const COPY_BTN_CONFIRM_UNINSTALL: &str = "确认卸载";
pub const COPY_BTN_CANCEL: &str = "取消";

pub const COPY_CONFLICT_SKIP: &str = "跳过冲突项";
pub const COPY_CONFLICT_RENAME: &str = "保留重命名副本";
pub const COPY_CONFLICT_OVERWRITE: &str = "覆盖既有扩展项";

pub const COPY_QUOTA_TITLE: &str = "本地扩展包存储配额";
pub const COPY_QUOTA_SOFT_WARN: &str = "已接近推荐空间上限，建议清理旧版本";
pub const COPY_QUOTA_HARD_WARN: &str = "已达最大存储配额，请先卸载部分扩展包";
pub const COPY_QUOTA_HEALTHY: &str = "存储空间充足";

pub const COPY_STATUS_READY: &str = "已就绪，可浏览或离线导入已签名扩展内容包";
pub const COPY_STATUS_INSTALLED: &str = "扩展内容包安装完成并已加入本地音色库";
pub const COPY_STATUS_BLOCKED: &str = "签名校验未通过，已阻止加载该扩展包";
pub const COPY_STATUS_ROLLED_BACK: &str = "已安全回退至上一历史版本";
pub const COPY_STATUS_NO_ROLLBACK: &str = "当前扩展包暂无可回退的历史版本";
pub const COPY_STATUS_UNINSTALLED: &str = "已卸载选中的扩展内容包并释放磁盘空间";
pub const COPY_STATUS_CONFLICT_UPDATED: &str = "已更新扩展包冲突处理策略";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_CAT_ALL,
    COPY_CAT_SYNTH,
    COPY_CAT_FX,
    COPY_CAT_DRUM,
    COPY_CAT_TEMPLATE,
    COPY_BADGE_OFFICIAL,
    COPY_BADGE_TRUSTED,
    COPY_BADGE_BLOCKED,
    COPY_LICENSE_WHITEBOX,
    COPY_EMPTY_LIST,
    COPY_BTN_INSTALL,
    COPY_BTN_INSTALLED,
    COPY_BTN_ROLLBACK,
    COPY_BTN_UNINSTALL,
    COPY_BTN_CONFLICT_POLICY,
    COPY_BTN_CONFIRM_UNINSTALL,
    COPY_BTN_CANCEL,
    COPY_CONFLICT_SKIP,
    COPY_CONFLICT_RENAME,
    COPY_CONFLICT_OVERWRITE,
    COPY_QUOTA_TITLE,
    COPY_QUOTA_SOFT_WARN,
    COPY_QUOTA_HARD_WARN,
    COPY_QUOTA_HEALTHY,
    COPY_STATUS_READY,
    COPY_STATUS_INSTALLED,
    COPY_STATUS_BLOCKED,
    COPY_STATUS_ROLLED_BACK,
    COPY_STATUS_NO_ROLLBACK,
    COPY_STATUS_UNINSTALLED,
    COPY_STATUS_CONFLICT_UPDATED,
];

#[must_use]
pub const fn category_label(category: PackCategoryFilter) -> &'static str {
    match category {
        PackCategoryFilter::All => COPY_CAT_ALL,
        PackCategoryFilter::Synth => COPY_CAT_SYNTH,
        PackCategoryFilter::FxChain => COPY_CAT_FX,
        PackCategoryFilter::DrumKit => COPY_CAT_DRUM,
        PackCategoryFilter::ProjectTemplate => COPY_CAT_TEMPLATE,
    }
}

#[must_use]
pub const fn trust_badge_label(badge: PackTrustBadge) -> &'static str {
    match badge {
        PackTrustBadge::Official => COPY_BADGE_OFFICIAL,
        PackTrustBadge::TrustedPublisher => COPY_BADGE_TRUSTED,
        PackTrustBadge::Blocked => COPY_BADGE_BLOCKED,
    }
}

#[must_use]
pub const fn conflict_choice_label(choice: PackConflictChoice) -> &'static str {
    match choice {
        PackConflictChoice::Skip => COPY_CONFLICT_SKIP,
        PackConflictChoice::RenameCopy => COPY_CONFLICT_RENAME,
        PackConflictChoice::Overwrite => COPY_CONFLICT_OVERWRITE,
    }
}

#[must_use]
pub fn format_quota_mb(used_bytes: u64, limit_bytes: u64) -> String {
    let used_mb = (used_bytes as f64) / (1024.0 * 1024.0);
    let limit_mb = (limit_bytes as f64) / (1024.0 * 1024.0);
    format!("{used_mb:.1} / {limit_mb:.0} 兆字节")
}

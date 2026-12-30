pub const COPY_DRAWER_TITLE: &str = "更新中心与版本回滚";
pub const COPY_DRAWER_SUBTITLE: &str = "签名校验 · 增量差分补丁 · 原子回滚槽位";
pub const COPY_CLOSE_BTN: &str = "收起";

pub const COPY_LABEL_CURRENT_VERSION: &str = "当前版本";
pub const COPY_LABEL_TARGET_VERSION: &str = "目标版本";
pub const COPY_LABEL_NO_UPDATE: &str = "当前已是最新版本";
pub const COPY_LABEL_CHANNEL_SECTION: &str = "发布通道";
pub const COPY_CHANNEL_STABLE: &str = "稳定版";
pub const COPY_CHANNEL_PREVIEW: &str = "预览版";
pub const COPY_CHANNEL_LTS: &str = "长期支持版";

pub const COPY_LABEL_STATE: &str = "更新状态";
pub const COPY_STATE_IDLE: &str = "空闲";
pub const COPY_STATE_READY: &str = "待重启应用";
pub const COPY_STATE_ROLLED_BACK: &str = "已回滚至稳定版本";

pub const COPY_BADGE_VERIFIED: &str = "签名已验证";
pub const COPY_BADGE_UNVERIFIED: &str = "未通过验签";
pub const COPY_LABEL_VERIFY_BLOCKED: &str = "签名校验未通过，已禁用应用更新";
pub const COPY_LABEL_DELTA_SAVING: &str = "差分节省流量";
pub const COPY_LABEL_PROGRESS: &str = "下载进度";

pub const COPY_BTN_CHECK_UPDATE: &str = "检查更新";
pub const COPY_BTN_APPLY_UPDATE: &str = "应用更新";
pub const COPY_BTN_APPLY_DISABLED: &str = "已禁用应用";

pub const COPY_SECTION_CHANGELOG: &str = "更新日志";
pub const COPY_CHANGELOG_EMPTY: &str = "暂无更新日志条目";

pub const COPY_SECTION_ROLLBACK: &str = "历史版本回滚槽位";
pub const COPY_ROLLBACK_EMPTY: &str = "暂无可回滚的历史槽位";
pub const COPY_ROLLBACK_SLOT_PREFIX: &str = "槽位";
pub const COPY_BTN_ROLLBACK_SLOT: &str = "回滚此版本";
pub const COPY_ROLLBACK_LOCKED: &str = "不可回滚";

pub const COPY_CONFIRM_TITLE: &str = "双重确认：执行版本回滚";
pub const COPY_CONFIRM_WARNING: &str = "回滚将切换程序槽位至所选历史版本，请确认当前工程已保存。";
pub const COPY_CONFIRM_TARGET_PREFIX: &str = "目标回滚版本";
pub const COPY_CONFIRM_BTN_CANCEL: &str = "取消";
pub const COPY_CONFIRM_BTN_EXECUTE: &str = "确认回滚";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_DRAWER_TITLE,
    COPY_DRAWER_SUBTITLE,
    COPY_CLOSE_BTN,
    COPY_LABEL_CURRENT_VERSION,
    COPY_LABEL_TARGET_VERSION,
    COPY_LABEL_NO_UPDATE,
    COPY_LABEL_CHANNEL_SECTION,
    COPY_CHANNEL_STABLE,
    COPY_CHANNEL_PREVIEW,
    COPY_CHANNEL_LTS,
    COPY_LABEL_STATE,
    COPY_STATE_IDLE,
    COPY_STATE_READY,
    COPY_STATE_ROLLED_BACK,
    COPY_BADGE_VERIFIED,
    COPY_BADGE_UNVERIFIED,
    COPY_LABEL_VERIFY_BLOCKED,
    COPY_LABEL_DELTA_SAVING,
    COPY_LABEL_PROGRESS,
    COPY_BTN_CHECK_UPDATE,
    COPY_BTN_APPLY_UPDATE,
    COPY_BTN_APPLY_DISABLED,
    COPY_SECTION_CHANGELOG,
    COPY_CHANGELOG_EMPTY,
    COPY_SECTION_ROLLBACK,
    COPY_ROLLBACK_EMPTY,
    COPY_ROLLBACK_SLOT_PREFIX,
    COPY_BTN_ROLLBACK_SLOT,
    COPY_ROLLBACK_LOCKED,
    COPY_CONFIRM_TITLE,
    COPY_CONFIRM_WARNING,
    COPY_CONFIRM_TARGET_PREFIX,
    COPY_CONFIRM_BTN_CANCEL,
    COPY_CONFIRM_BTN_EXECUTE,
];

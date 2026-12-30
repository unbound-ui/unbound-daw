pub const COPY_PANEL_TITLE: &str = "协作评审时间线与在线协作者状态";
pub const COPY_PANEL_SUBTITLE: &str = "时间码批注图钉、决议筛选、线程回复与协作者实时跟听";
pub const COPY_FOOTER_HINT: &str = "点击图钉选中批注，点击协作者卡片切换跟听目标";

pub const COPY_ACC_ROOT: &str = "协作评审时间线与在线协作者状态面板";
pub const COPY_ACC_PEERS: &str = "在线协作者与跟听状态栏";
pub const COPY_ACC_TIMELINE: &str = "时间码批注图钉时间轴";
pub const COPY_ACC_DETAIL: &str = "当前选中批注线程详情与决议操作栏";

pub const COPY_FILTER_ALL: &str = "全部";
pub const COPY_FILTER_OPEN: &str = "待处理";
pub const COPY_FILTER_CHANGES: &str = "需修改";
pub const COPY_FILTER_APPROVED: &str = "已批准";
pub const COPY_FILTER_RESOLVED: &str = "已解决";

pub const COPY_FOLLOW_ON: &str = "跟听已开启";
pub const COPY_FOLLOW_OFF: &str = "跟听已关闭";
pub const COPY_FOLLOW_TARGET_NONE: &str = "未锁定协作者";
pub const COPY_FOLLOW_BADGE: &str = "跟听中";
pub const COPY_PEER_PLAYING: &str = "播放中";
pub const COPY_PEER_IDLE: &str = "就绪";

pub const COPY_PEERS_SECTION_TITLE: &str = "在线协作者";
pub const COPY_TIMELINE_SECTION_TITLE: &str = "评审时间轴";
pub const COPY_TIMELINE_EMPTY: &str = "当前筛选条件下暂无批注图钉";

pub const COPY_DETAIL_SECTION_TITLE: &str = "批注线程详情";
pub const COPY_DETAIL_EMPTY: &str = "请在时间轴中选择一条批注图钉查看详情";
pub const COPY_BTN_JUMP_TIMECODE: &str = "跳转时间码";
pub const COPY_BTN_MARK_OPEN: &str = "标记待处理";
pub const COPY_BTN_MARK_CHANGES: &str = "请求修改";
pub const COPY_BTN_MARK_APPROVED: &str = "批准通过";
pub const COPY_BTN_MARK_RESOLVED: &str = "标记已解决";

pub const COPY_STATUS_OPEN: &str = "待处理";
pub const COPY_STATUS_CHANGES_REQUESTED: &str = "需修改";
pub const COPY_STATUS_APPROVED: &str = "已批准";
pub const COPY_STATUS_RESOLVED: &str = "已解决";
pub const COPY_STATUS_ARCHIVED: &str = "已归档";

pub const COPY_ROLE_OWNER: &str = "所有者";
pub const COPY_ROLE_MIX: &str = "混音师";
pub const COPY_ROLE_MASTER: &str = "母带师";
pub const COPY_ROLE_REVIEWER: &str = "审片人";
pub const COPY_ROLE_OBSERVER: &str = "观察者";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_ACC_ROOT,
    COPY_ACC_PEERS,
    COPY_ACC_TIMELINE,
    COPY_ACC_DETAIL,
    COPY_FILTER_ALL,
    COPY_FILTER_OPEN,
    COPY_FILTER_CHANGES,
    COPY_FILTER_APPROVED,
    COPY_FILTER_RESOLVED,
    COPY_FOLLOW_ON,
    COPY_FOLLOW_OFF,
    COPY_FOLLOW_TARGET_NONE,
    COPY_FOLLOW_BADGE,
    COPY_PEER_PLAYING,
    COPY_PEER_IDLE,
    COPY_PEERS_SECTION_TITLE,
    COPY_TIMELINE_SECTION_TITLE,
    COPY_TIMELINE_EMPTY,
    COPY_DETAIL_SECTION_TITLE,
    COPY_DETAIL_EMPTY,
    COPY_BTN_JUMP_TIMECODE,
    COPY_BTN_MARK_OPEN,
    COPY_BTN_MARK_CHANGES,
    COPY_BTN_MARK_APPROVED,
    COPY_BTN_MARK_RESOLVED,
    COPY_STATUS_OPEN,
    COPY_STATUS_CHANGES_REQUESTED,
    COPY_STATUS_APPROVED,
    COPY_STATUS_RESOLVED,
    COPY_STATUS_ARCHIVED,
    COPY_ROLE_OWNER,
    COPY_ROLE_MIX,
    COPY_ROLE_MASTER,
    COPY_ROLE_REVIEWER,
    COPY_ROLE_OBSERVER,
];

#[must_use]
pub const fn status_label_zh(status_code: u8) -> &'static str {
    match status_code {
        0 => COPY_STATUS_OPEN,
        1 => COPY_STATUS_CHANGES_REQUESTED,
        2 => COPY_STATUS_APPROVED,
        3 => COPY_STATUS_RESOLVED,
        _ => COPY_STATUS_ARCHIVED,
    }
}

#[must_use]
pub fn format_summary_counts(open: u32, changes_requested: u32, approved: u32) -> String {
    format!("待处理 {open} · 需修改 {changes_requested} · 已批准 {approved}")
}

#[must_use]
pub fn format_reply_count(count: u16) -> String {
    format!("{count} 条回复")
}

#[must_use]
pub fn format_follow_target(peer_name: Option<&str>) -> String {
    match peer_name {
        Some(name) if !name.is_empty() => format!("跟听：{name}"),
        _ => COPY_FOLLOW_TARGET_NONE.to_string(),
    }
}

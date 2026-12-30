pub const COPY_PANEL_TITLE: &str = "交互音乐实时仿真与过渡控制台";
pub const COPY_ACC_ROOT: &str = "交互音乐实时参数推子、状态切换矩阵与过渡规则编辑面板";
pub const COPY_ACC_CANVAS: &str = "实时参数推子台、状态触发按钮与过渡规则列表画布";

pub const COPY_REGION_A_TITLE: &str = "实时参数推子台";
pub const COPY_REGION_A_HINT: &str = "拖动调节目标值，绿线指示平滑输出";
pub const COPY_REGION_B_STATES_TITLE: &str = "状态与切换矩阵";
pub const COPY_REGION_B_STINGERS_TITLE: &str = "量化提示音触发";
pub const COPY_REGION_C_TITLE: &str = "过渡规则矩阵与剧本回放";

pub const COPY_GROUP_STATE_BADGE: &str = "状态";
pub const COPY_GROUP_SWITCH_BADGE: &str = "切换";
pub const COPY_BTN_REPLAY_START: &str = "回放剧本";
pub const COPY_BTN_REPLAY_STOP: &str = "停止回放";
pub const COPY_BTN_EXPORT_DATA: &str = "导出数据";
pub const COPY_BTN_EXPORT_TABLE: &str = "导出表格";

pub const COPY_STATUS_REPLAYING: &str = "回放中";
pub const COPY_STATUS_IDLE: &str = "实时待机";
pub const COPY_DIAG_OK: &str = "拓扑正常";
pub const COPY_STINGER_QUEUED: &str = "等待同步点";
pub const COPY_STINGER_PLAYING: &str = "播放中";
pub const COPY_STINGER_READY: &str = "待触发";

pub const COPY_COL_SOURCE: &str = "源段落";
pub const COPY_COL_DEST: &str = "目标段落";
pub const COPY_COL_SYNC: &str = "同步点";
pub const COPY_COL_FADE: &str = "淡变策略";
pub const COPY_COL_BRIDGE: &str = "过渡桥段";

pub const COPY_SYNC_IMMEDIATE: &str = "立即切换";
pub const COPY_SYNC_NEXT_BEAT: &str = "下一拍";
pub const COPY_SYNC_NEXT_BAR: &str = "下一小节";
pub const COPY_SYNC_ENTRY_CUE: &str = "进入点";
pub const COPY_SYNC_EXIT_CUE: &str = "退出点";
pub const COPY_SYNC_CUSTOM: &str = "自定义点";
pub const COPY_NO_BRIDGE: &str = "直切无桥段";

pub const COPY_FADER_LEGEND_TARGET: &str = "目标";
pub const COPY_FADER_LEGEND_SMOOTH: &str = "平滑";
pub const COPY_EMPTY_RULES: &str = "当前暂无可显示的过渡规则";
pub const COPY_EMPTY_FADERS: &str = "当前暂无可调节的实时参数";
pub const COPY_EMPTY_STINGERS: &str = "当前暂无已绑定的提示音";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_REGION_A_TITLE,
    COPY_REGION_A_HINT,
    COPY_REGION_B_STATES_TITLE,
    COPY_REGION_B_STINGERS_TITLE,
    COPY_REGION_C_TITLE,
    COPY_GROUP_STATE_BADGE,
    COPY_GROUP_SWITCH_BADGE,
    COPY_BTN_REPLAY_START,
    COPY_BTN_REPLAY_STOP,
    COPY_BTN_EXPORT_DATA,
    COPY_BTN_EXPORT_TABLE,
    COPY_STATUS_REPLAYING,
    COPY_STATUS_IDLE,
    COPY_DIAG_OK,
    COPY_STINGER_QUEUED,
    COPY_STINGER_PLAYING,
    COPY_STINGER_READY,
    COPY_COL_SOURCE,
    COPY_COL_DEST,
    COPY_COL_SYNC,
    COPY_COL_FADE,
    COPY_COL_BRIDGE,
    COPY_SYNC_IMMEDIATE,
    COPY_SYNC_NEXT_BEAT,
    COPY_SYNC_NEXT_BAR,
    COPY_SYNC_ENTRY_CUE,
    COPY_SYNC_EXIT_CUE,
    COPY_SYNC_CUSTOM,
    COPY_NO_BRIDGE,
    COPY_FADER_LEGEND_TARGET,
    COPY_FADER_LEGEND_SMOOTH,
    COPY_EMPTY_RULES,
    COPY_EMPTY_FADERS,
    COPY_EMPTY_STINGERS,
];

#[must_use]
pub fn format_diag_badge(warning_count: usize) -> String {
    if warning_count == 0 {
        COPY_DIAG_OK.to_string()
    } else {
        format!("告警 {warning_count} 项")
    }
}

#[must_use]
pub fn format_ducking_readout(duck_db: f32) -> String {
    let safe = if duck_db.is_finite() {
        duck_db.clamp(-24.0, 0.0)
    } else {
        0.0
    };
    if safe.abs() < 0.05 {
        "闪避 0.0 dB".to_string()
    } else {
        format!("闪避 {safe:+.1} dB")
    }
}

#[must_use]
pub fn format_percent_norm(value_norm: f32) -> String {
    let safe = if value_norm.is_finite() {
        value_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{:.0}%", safe * 100.0)
}

#[must_use]
pub fn next_sync_label(current: &str) -> &'static str {
    match current {
        COPY_SYNC_IMMEDIATE => COPY_SYNC_NEXT_BEAT,
        COPY_SYNC_NEXT_BEAT => COPY_SYNC_NEXT_BAR,
        COPY_SYNC_NEXT_BAR => COPY_SYNC_ENTRY_CUE,
        COPY_SYNC_ENTRY_CUE => COPY_SYNC_EXIT_CUE,
        COPY_SYNC_EXIT_CUE => COPY_SYNC_CUSTOM,
        _ => COPY_SYNC_IMMEDIATE,
    }
}

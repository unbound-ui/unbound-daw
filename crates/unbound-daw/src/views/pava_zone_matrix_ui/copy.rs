pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "公共广播与应急疏散分区矩阵"),
    ("phase_normal", "当前状态：正常值守"),
    ("phase_alert", "当前状态：分阶段预警提示"),
    ("phase_evacuate", "当前状态：紧急语音疏散"),
    ("phase_all_clear", "当前状态：警报已解除"),
    ("line_supervision_label", "双回路线缆与备机监测"),
    ("priority_fireman", "消防强切"),
    ("priority_evac", "紧急疏散"),
    ("priority_paging", "人工寻呼"),
    ("priority_bgm", "背景音乐"),
    ("status_nominal", "线路正常"),
    ("status_failover", "备机接管"),
    ("status_fault", "线路故障"),
    ("action_fireman_override", "一键消防全区强切"),
    ("action_all_clear", "解除应急疏散"),
    ("action_toggle_mute", "切换分区静音"),
];

pub const COPY_PANEL_TITLE: &str = "公共广播与应急疏散分区矩阵";
pub const COPY_PHASE_NORMAL: &str = "当前状态：正常值守";
pub const COPY_PHASE_ALERT: &str = "当前状态：分阶段预警提示";
pub const COPY_PHASE_EVACUATE: &str = "当前状态：紧急语音疏散";
pub const COPY_PHASE_ALL_CLEAR: &str = "当前状态：警报已解除";
pub const COPY_LINE_SUPERVISION_LABEL: &str = "双回路线缆与备机监测";
pub const COPY_PRIORITY_FIREMAN: &str = "消防强切";
pub const COPY_PRIORITY_EVAC: &str = "紧急疏散";
pub const COPY_PRIORITY_PAGING: &str = "人工寻呼";
pub const COPY_PRIORITY_BGM: &str = "背景音乐";
pub const COPY_STATUS_NOMINAL: &str = "线路正常";
pub const COPY_STATUS_FAILOVER: &str = "备机接管";
pub const COPY_STATUS_FAULT: &str = "线路故障";
pub const COPY_ACTION_FIREMAN_OVERRIDE: &str = "一键消防全区强切";
pub const COPY_ACTION_ALL_CLEAR: &str = "解除应急疏散";
pub const COPY_ACTION_TOGGLE_MUTE: &str = "切换分区静音";
pub const COPY_MUTED_BADGE: &str = "已静音";
pub const COPY_ACTIVE_BADGE: &str = "广播中";
pub const COPY_SOURCE_FIREMAN_MIC: &str = "消防应急话筒";
pub const COPY_SOURCE_IDLE: &str = "暂无广播源";
pub const COPY_NO_ZONES: &str = "暂无可显示广播分区";
pub const COPY_EMPTY_FACILITY: &str = "未命名广播设施";

#[must_use]
pub fn copy_for_key(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}

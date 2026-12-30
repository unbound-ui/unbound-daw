pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "导演返送与播控联锁监视器"),
    ("program_meter_label", "节目返送电平"),
    ("duck_meter_label", "插话闪避衰减"),
    ("tally_off_air", "待机未播出"),
    ("tally_preview", "预监就绪"),
    ("tally_on_air", "正在直播红灯"),
    ("tally_rehearsal", "彩排模式"),
    ("badge_speaker_muted", "音箱联锁已静音"),
    ("badge_interlock_blocked", "播出保护已拦截非紧急插话"),
    ("badge_feedback_guard", "防啸叫保护已介入"),
    ("action_emergency_override", "紧急总控覆盖"),
    ("action_export_routing", "导出返送路由表"),
    ("status_all_clear", "全部返送通道与红灯联锁运行正常"),
    ("status_alert", "存在高危播控或回声保护告警"),
];

pub const COPY_METRIC_ON_AIR: &str = "红灯通道";
pub const COPY_METRIC_INTERRUPTS: &str = "插话激活";
pub const COPY_METRIC_ALERTS: &str = "告警计数";
pub const COPY_EMPTY_CHANNELS: &str = "当前暂无已注册的导演返送通道";
pub const COPY_NO_INTERRUPTER: &str = "无当前插话源";
pub const COPY_SELECTED_TAG: &str = "当前选中";

pub fn lookup_copy(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}

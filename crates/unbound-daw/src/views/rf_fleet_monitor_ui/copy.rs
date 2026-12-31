pub const COPY_PANEL_TITLE: &str = "无线接收机群控监视器";
pub const COPY_ANTENNA_A_LABEL: &str = "天线甲信号";
pub const COPY_ANTENNA_B_LABEL: &str = "天线乙信号";
pub const COPY_AUDIO_PEAK_LABEL: &str = "音频峰值";
pub const COPY_BATTERY_LABEL: &str = "电池剩余电量";
pub const COPY_SQUELCH_MUTED_BADGE: &str = "静噪保护已静音";
pub const COPY_PILOT_LOST_BADGE: &str = "导频信号丢失";
pub const COPY_OVERLOAD_BADGE: &str = "射频输入过载";
pub const COPY_ACTION_DEPLOY_BACKUP: &str = "一键切换热备频点";
pub const COPY_ACTION_EXPORT_CUE: &str = "导出现场频点表";
pub const COPY_SPARE_POOL_LABEL: &str = "可用热备频点余量";
pub const COPY_ALERT_NORMAL: &str = "全部无线通道运行正常";
pub const COPY_ALERT_CRITICAL: &str = "存在高危射频告警，建议立即切备";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", COPY_PANEL_TITLE),
    ("antenna_a_label", COPY_ANTENNA_A_LABEL),
    ("antenna_b_label", COPY_ANTENNA_B_LABEL),
    ("audio_peak_label", COPY_AUDIO_PEAK_LABEL),
    ("battery_label", COPY_BATTERY_LABEL),
    ("squelch_muted_badge", COPY_SQUELCH_MUTED_BADGE),
    ("pilot_lost_badge", COPY_PILOT_LOST_BADGE),
    ("overload_badge", COPY_OVERLOAD_BADGE),
    ("action_deploy_backup", COPY_ACTION_DEPLOY_BACKUP),
    ("action_export_cue", COPY_ACTION_EXPORT_CUE),
    ("spare_pool_label", COPY_SPARE_POOL_LABEL),
    ("alert_normal", COPY_ALERT_NORMAL),
    ("alert_critical", COPY_ALERT_CRITICAL),
];

#[must_use]
pub fn copy_text(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    COPY_PANEL_TITLE
}

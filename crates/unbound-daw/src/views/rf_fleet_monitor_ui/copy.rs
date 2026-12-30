pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "无线接收机群控监视器"),
    ("antenna_a_label", "天线甲信号"),
    ("antenna_b_label", "天线乙信号"),
    ("audio_peak_label", "音频峰值"),
    ("battery_label", "电池剩余电量"),
    ("squelch_muted_badge", "静噪保护已静音"),
    ("pilot_lost_badge", "导频信号丢失"),
    ("overload_badge", "射频输入过载"),
    ("action_deploy_backup", "一键切换热备频点"),
    ("action_export_cue", "导出现场频点表"),
    ("spare_pool_label", "可用热备频点余量"),
    ("alert_normal", "全部无线通道运行正常"),
    ("alert_critical", "存在高危射频告警，建议立即切备"),
];

pub const COPY_THEME_DARK: &str = "深色主题";
pub const COPY_THEME_LIGHT: &str = "浅色主题";
pub const COPY_THEME_WARM: &str = "暖模拟主题";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比主题";
pub const COPY_EMPTY_STATE: &str = "当前暂无已注册接收机通道";

pub fn lookup_copy(key: &str) -> &'static str {
    let mut index = 0usize;
    while index < UI_COPY_CATALOG.len() {
        let (entry_key, entry_val) = UI_COPY_CATALOG[index];
        if entry_key == key {
            return entry_val;
        }
        index += 1;
    }
    ""
}

pub fn format_freq_mhz_zh(freq_khz: u32) -> String {
    let whole = freq_khz / 1000;
    let frac = freq_khz % 1000;
    format!("{whole}.{frac:03} 兆赫")
}

pub fn format_spare_summary_zh(available_spares: usize) -> String {
    let label = lookup_copy("spare_pool_label");
    format!("{label}：{available_spares} 路")
}

pub fn format_alert_summary_zh(critical_count: usize, warning_count: usize) -> String {
    if critical_count > 0 {
        let base = lookup_copy("alert_critical");
        format!("{base}（高危 {critical_count}，预警 {warning_count}）")
    } else if warning_count > 0 {
        format!("检测到 {warning_count} 路射频预警，请关注信号与电量")
    } else {
        lookup_copy("alert_normal").to_string()
    }
}

pub fn format_card_header_zh(slot_id: &str, performer_name: &str, freq_khz: u32) -> String {
    let freq_text = format_freq_mhz_zh(freq_khz);
    if performer_name.is_empty() {
        format!("{slot_id} · {freq_text}")
    } else {
        format!("{performer_name} · {freq_text}")
    }
}

pub fn format_battery_badge_zh(battery_percent: u8) -> String {
    let clamped = battery_percent.min(100);
    format!("电量 {clamped}%")
}

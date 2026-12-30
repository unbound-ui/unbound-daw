use crate::views::studio_theme::DawThemeId;

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "影院厅堂频率响应校准分析仪"),
    ("standard_label", "影院声学标准"),
    ("screen_kind_label", "透声银幕类型"),
    ("volume_label", "影厅有效容积"),
    ("target_curve_legend", "目标滚降曲线"),
    ("tolerance_band_legend", "允许容差包络"),
    ("measured_curve_legend", "实测声学响应"),
    ("predicted_curve_legend", "均衡预测响应"),
    ("screen_comp_label", "银幕高频穿孔补偿"),
    ("status_compliant", "全部频段满足影院声学容差标准"),
    ("status_non_compliant", "检测到频段越界，请执行均衡校正"),
    ("action_apply_auto_eq", "一键应用建议均衡"),
    ("action_toggle_bypass", "直通对比"),
];

pub const COPY_DEFAULT_HALL_NAME: &str = "一号巨幕放映厅";
pub const COPY_DEFAULT_STANDARD_LABEL: &str = "标准影院滚降曲线";
pub const COPY_DEFAULT_SCREEN_LABEL: &str = "标准微孔透声幕";
pub const COPY_THEME_DARK: &str = "深色影院主题";
pub const COPY_THEME_LIGHT: &str = "浅色校准主题";
pub const COPY_THEME_WARM_ANALOG: &str = "暖色模拟主题";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度主题";
pub const COPY_MAX_ERROR_PREFIX: &str = "最大偏差";
pub const COPY_UNIT_CUBIC_METER: &str = "立方米";
pub const COPY_UNIT_DB: &str = "分贝";
pub const COPY_UNIT_HZ: &str = "赫兹";
pub const COPY_UNIT_KHZ: &str = "千赫";
pub const COPY_BYPASS_ACTIVE: &str = "直通对比已开启";
pub const COPY_BYPASS_INACTIVE: &str = "均衡预测生效中";
pub const COPY_SELECTED_BAND_PREFIX: &str = "当前选中频段";
pub const COPY_BAND_PASS: &str = "合格";
pub const COPY_BAND_FAIL: &str = "越界";

#[must_use]
pub fn lookup_copy(key: &str) -> &'static str {
    for &(entry_key, entry_val) in UI_COPY_CATALOG {
        if entry_key == key {
            return entry_val;
        }
    }
    ""
}

#[must_use]
pub const fn theme_label_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM_ANALOG,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

#[must_use]
pub fn format_freq_label_zh(freq_hz: f32) -> String {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return format!("0 {COPY_UNIT_HZ}");
    }
    if freq_hz >= 1000.0 {
        let khz = freq_hz / 1000.0;
        if (khz - khz.round()).abs() < 0.05 {
            format!("{:.0} {COPY_UNIT_KHZ}", khz.round())
        } else {
            format!("{khz:.1} {COPY_UNIT_KHZ}")
        }
    } else {
        format!("{freq_hz:.0} {COPY_UNIT_HZ}")
    }
}

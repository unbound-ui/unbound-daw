use crate::views::podcast_loudness_delivery_hud_ui::state::DeliveryQcLamp;
use crate::views::studio_theme::DawThemeId;

pub const COPY_HUD_TITLE: &str = "播客多轨响度合规与平台交付看板";
pub const COPY_HUD_SUBTITLE: &str = "实时监测目标响度、真峰值余量与各轨补偿增益，辅助确认平台交付状态";

pub const COPY_CARD_TARGET_LUFS: &str = "目标响度";
pub const COPY_CARD_PROGRAM_LUFS: &str = "节目集成响度";
pub const COPY_CARD_TRUE_PEAK: &str = "真峰值与上限";
pub const COPY_CARD_OVERALL_STATUS: &str = "综合交付状态";

pub const COPY_METER_SECTION_TITLE: &str = "节目响度标尺与达标区间";
pub const COPY_METER_TARGET_HINT: &str = "基准线";
pub const COPY_METER_PASS_HINT: &str = "达标容差带";
pub const COPY_METER_SCALE_LOW: &str = "极低";
pub const COPY_METER_SCALE_MID: &str = "居中";
pub const COPY_METER_SCALE_HIGH: &str = "峰值";

pub const COPY_TABLE_TITLE: &str = "多轨响度与补偿增益明细";
pub const COPY_COL_TRACK: &str = "轨道名称";
pub const COPY_COL_MEASURED: &str = "实测响度";
pub const COPY_COL_GAIN_BAR: &str = "补偿增益分布";
pub const COPY_COL_GAIN_VAL: &str = "补偿值";
pub const COPY_COL_PEAK: &str = "真峰值";
pub const COPY_COL_LAMP: &str = "校验灯";

pub const COPY_LAMP_PASS: &str = "通过";
pub const COPY_LAMP_WARNING: &str = "预警";
pub const COPY_LAMP_FAIL: &str = "超标";

pub const COPY_DELIVERY_BADGE_HEAD: &str = "交付预设：";
pub const COPY_PRESET_DEFAULT: &str = "通用播客标准";
pub const COPY_EMPTY_TITLE: &str = "暂无轨道响度采样数据";
pub const COPY_EMPTY_HINT: &str = "请先完成多轨响度分析，或切换播客交付预设后刷新监测状态";

pub const COPY_FOOTER_HINT: &str = "状态灯说明：绿灯达标、黄灯预警、红灯超标";
pub const COPY_FOOTER_TRUNCATED: &str = "仅展示前十六条轨道数据";
pub const COPY_FOOTER_UNIT_NOTE: &str = "响度与峰值均按平台目标动态比对";

pub const COPY_THEME_DARK: &str = "深色演播室";
pub const COPY_THEME_LIGHT: &str = "明亮演播室";
pub const COPY_THEME_WARM_ANALOG: &str = "暖色模拟";
pub const COPY_THEME_HIGH_CONTRAST: &str = "高对比度";

pub const COPY_UNKNOWN_VALUE: &str = "无效";
pub const COPY_ZERO_GAIN: &str = "零偏置";

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("hud.title", COPY_HUD_TITLE),
    ("hud.subtitle", COPY_HUD_SUBTITLE),
    ("card.target_lufs", COPY_CARD_TARGET_LUFS),
    ("card.program_lufs", COPY_CARD_PROGRAM_LUFS),
    ("card.true_peak", COPY_CARD_TRUE_PEAK),
    ("card.overall_status", COPY_CARD_OVERALL_STATUS),
    ("meter.title", COPY_METER_SECTION_TITLE),
    ("meter.target_hint", COPY_METER_TARGET_HINT),
    ("meter.pass_hint", COPY_METER_PASS_HINT),
    ("meter.scale_low", COPY_METER_SCALE_LOW),
    ("meter.scale_mid", COPY_METER_SCALE_MID),
    ("meter.scale_high", COPY_METER_SCALE_HIGH),
    ("table.title", COPY_TABLE_TITLE),
    ("table.col.track", COPY_COL_TRACK),
    ("table.col.measured", COPY_COL_MEASURED),
    ("table.col.gain_bar", COPY_COL_GAIN_BAR),
    ("table.col.gain_val", COPY_COL_GAIN_VAL),
    ("table.col.peak", COPY_COL_PEAK),
    ("table.col.lamp", COPY_COL_LAMP),
    ("lamp.pass", COPY_LAMP_PASS),
    ("lamp.warning", COPY_LAMP_WARNING),
    ("lamp.fail", COPY_LAMP_FAIL),
    ("preset.prefix", COPY_DELIVERY_BADGE_HEAD),
    ("preset.default", COPY_PRESET_DEFAULT),
    ("empty.title", COPY_EMPTY_TITLE),
    ("empty.hint", COPY_EMPTY_HINT),
    ("footer.hint", COPY_FOOTER_HINT),
    ("footer.truncated", COPY_FOOTER_TRUNCATED),
    ("footer.unit_note", COPY_FOOTER_UNIT_NOTE),
    ("theme.dark", COPY_THEME_DARK),
    ("theme.light", COPY_THEME_LIGHT),
    ("theme.warm_analog", COPY_THEME_WARM_ANALOG),
    ("theme.high_contrast", COPY_THEME_HIGH_CONTRAST),
    ("value.unknown", COPY_UNKNOWN_VALUE),
    ("value.zero_gain", COPY_ZERO_GAIN),
];

pub const fn lamp_label(lamp: DeliveryQcLamp) -> &'static str {
    match lamp {
        DeliveryQcLamp::Pass => COPY_LAMP_PASS,
        DeliveryQcLamp::Warning => COPY_LAMP_WARNING,
        DeliveryQcLamp::Fail => COPY_LAMP_FAIL,
    }
}

pub const fn theme_label(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM_ANALOG,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

pub fn format_lufs(value: f32) -> String {
    if value.is_finite() {
        format!("{value:.1} LUFS")
    } else {
        COPY_UNKNOWN_VALUE.to_string()
    }
}

pub fn format_dbtp(value: f32) -> String {
    if value.is_finite() {
        format!("{value:.1} dBTP")
    } else {
        COPY_UNKNOWN_VALUE.to_string()
    }
}

pub fn format_peak_pair(peak: f32, ceiling: f32) -> String {
    if peak.is_finite() && ceiling.is_finite() {
        format!("{peak:.1} / {ceiling:.1} dBTP")
    } else {
        COPY_UNKNOWN_VALUE.to_string()
    }
}

pub fn format_signed_db(value: f32) -> String {
    if value.is_finite() {
        if value.abs() < 0.05 {
            "0.0 dB".to_string()
        } else {
            format!("{value:+.1} dB")
        }
    } else {
        COPY_UNKNOWN_VALUE.to_string()
    }
}

pub fn format_delta_lu(program: f32, target: f32) -> String {
    if program.is_finite() && target.is_finite() {
        let delta = program - target;
        if delta.abs() < 0.05 {
            "0.0 LU".to_string()
        } else {
            format!("{delta:+.1} LU")
        }
    } else {
        COPY_UNKNOWN_VALUE.to_string()
    }
}

pub fn format_preset_badge(preset_label: &str) -> String {
    let label = if preset_label.trim().is_empty() {
        COPY_PRESET_DEFAULT
    } else {
        preset_label.trim()
    };
    format!("{COPY_DELIVERY_BADGE_HEAD}{label}")
}

pub fn format_track_count_badge(visible: usize, total: usize) -> String {
    if total > visible {
        format!("展示 {visible}/{total} 轨 · {COPY_FOOTER_TRUNCATED}")
    } else {
        format!("共 {total} 轨 · {COPY_FOOTER_UNIT_NOTE}")
    }
}

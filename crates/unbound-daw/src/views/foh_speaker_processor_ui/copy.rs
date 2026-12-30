pub const UI_COPY_CATALOG: &[&str] = &[
    "现场音箱系统管理处理器",
    "超低频通路",
    "中低频通路",
    "中高频通路",
    "高频通路",
    "四阶林克维茨分频",
    "延时对齐",
    "极性反转",
    "通道静音",
    "全通相位校准",
    "热功率保护限幅",
    "峰值冲程硬限幅",
    "空气吸收高频补偿",
    "现场校准预设",
    "体育馆远投",
    "剧院均衡覆盖",
    "户外草坪防风",
    "俱乐部近场强劲",
    "总输出静音",
    "限幅保护激活",
];

pub const COPY_TITLE: &str = UI_COPY_CATALOG[0];
pub const COPY_SUBTITLE: &str = UI_COPY_CATALOG[5];
pub const COPY_DELAY_LABEL: &str = UI_COPY_CATALOG[6];
pub const COPY_POLARITY_LABEL: &str = UI_COPY_CATALOG[7];
pub const COPY_MUTE_LABEL: &str = UI_COPY_CATALOG[8];
pub const COPY_ALLPASS_LABEL: &str = UI_COPY_CATALOG[9];
pub const COPY_THERMAL_GR_LABEL: &str = UI_COPY_CATALOG[10];
pub const COPY_PEAK_GR_LABEL: &str = UI_COPY_CATALOG[11];
pub const COPY_AIR_SHELF_LABEL: &str = UI_COPY_CATALOG[12];
pub const COPY_PRESET_BAR_LABEL: &str = UI_COPY_CATALOG[13];
pub const COPY_MASTER_MUTE: &str = UI_COPY_CATALOG[18];
pub const COPY_LIMITER_ENGAGED: &str = UI_COPY_CATALOG[19];
pub const COPY_GAIN_LABEL: &str = "通路增益";
pub const COPY_PEAK_METER_LABEL: &str = "输出峰值";
pub const COPY_NORMAL_POLARITY: &str = "正相";
pub const COPY_INVERTED_POLARITY: &str = "反相";
pub const COPY_MUTED_BADGE: &str = "已静音";
pub const COPY_ACTIVE_BADGE: &str = "运行中";
pub const COPY_SUM_CURVE_LEGEND: &str = "总和响应";
pub const COPY_BUDGET_OK: &str = "渲染预算正常";
pub const COPY_BUDGET_OVER: &str = "渲染预算超限";
pub const COPY_MASTER_ACTIVE: &str = "总输出开启";

#[must_use]
pub const fn way_name(way_index: u8) -> &'static str {
    match way_index {
        0 => UI_COPY_CATALOG[1],
        1 => UI_COPY_CATALOG[2],
        2 => UI_COPY_CATALOG[3],
        _ => UI_COPY_CATALOG[4],
    }
}

#[must_use]
pub const fn preset_name(preset_index: u8) -> &'static str {
    match preset_index {
        0 => UI_COPY_CATALOG[14],
        1 => UI_COPY_CATALOG[15],
        2 => UI_COPY_CATALOG[16],
        _ => UI_COPY_CATALOG[17],
    }
}

#[must_use]
pub fn format_freq_hz(freq_hz: f32) -> String {
    let f = if freq_hz.is_finite() {
        freq_hz.max(1.0)
    } else {
        1.0
    };
    if f >= 1000.0 {
        let khz = f / 1000.0;
        if (khz - khz.round()).abs() < 0.05 {
            format!("{:.0}kHz", khz.round())
        } else {
            format!("{khz:.1}kHz")
        }
    } else {
        format!("{f:.0}Hz")
    }
}

#[must_use]
pub fn format_band_range(hpf_hz: f32, lpf_hz: f32) -> String {
    format!("{} - {}", format_freq_hz(hpf_hz), format_freq_hz(lpf_hz))
}

#[must_use]
pub fn format_db(db: f32) -> String {
    let v = if db.is_finite() { db } else { 0.0 };
    if v > 0.05 {
        format!("+{v:.1}dB")
    } else {
        format!("{v:.1}dB")
    }
}

#[must_use]
pub fn format_delay_ms(delay_ms: f32) -> String {
    let v = if delay_ms.is_finite() {
        delay_ms.max(0.0)
    } else {
        0.0
    };
    format!("{v:.2}ms")
}

#[must_use]
pub fn format_air_shelf(shelf_db: f32) -> String {
    format!("{COPY_AIR_SHELF_LABEL}: {}", format_db(shelf_db))
}

#[must_use]
pub fn format_footer_summary(selected_way: u8, engaged_count: usize, primitives: usize) -> String {
    format!(
        "当前选中: {} | 限幅激活: {engaged_count} 路 | 图元: {primitives}",
        way_name(selected_way)
    )
}

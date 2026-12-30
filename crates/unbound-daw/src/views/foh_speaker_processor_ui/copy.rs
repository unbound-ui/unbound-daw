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

pub const COPY_TITLE: &str = "现场音箱系统管理处理器";
pub const COPY_SUBTITLE: &str = "四阶林克维茨分频与双级热峰值保护";
pub const COPY_PRESET_HEADER: &str = "现场校准预设";
pub const COPY_MASTER_MUTE: &str = "总输出静音";
pub const COPY_MASTER_LIVE: &str = "总输出正常";
pub const COPY_AIR_SHELF_PREFIX: &str = "空气吸收高频补偿";
pub const COPY_PLOT_TITLE: &str = "四阶林克维茨分频叠加响应";
pub const COPY_PLOT_HINT: &str = "四路分频曲线与四十八点合成频响";
pub const COPY_COMPOSITE_LABEL: &str = "合成总响应";
pub const COPY_GAIN_LABEL: &str = "通路增益";
pub const COPY_DELAY_LABEL: &str = "延时对齐";
pub const COPY_POLARITY_NORMAL: &str = "正相";
pub const COPY_POLARITY_INVERTED: &str = "极性反转";
pub const COPY_MUTE_ON: &str = "已静音";
pub const COPY_MUTE_OFF: &str = "通道静音";
pub const COPY_PHASE_CAL_BADGE: &str = "全通相位校准";
pub const COPY_OUTPUT_PEAK: &str = "输出峰值";
pub const COPY_THERMAL_GR: &str = "热功率保护限幅";
pub const COPY_PEAK_GR: &str = "峰值冲程硬限幅";
pub const COPY_LIMITER_ENGAGED: &str = "限幅保护激活";
pub const COPY_LIMITER_IDLE: &str = "保护待机";

#[must_use]
pub const fn way_role_label(way_index: u8) -> &'static str {
    match way_index {
        0 => "超低频通路",
        1 => "中低频通路",
        2 => "中高频通路",
        _ => "高频通路",
    }
}

#[must_use]
pub const fn preset_label(preset_index: u8) -> &'static str {
    match preset_index {
        0 => "体育馆远投",
        1 => "剧院均衡覆盖",
        2 => "户外草坪防风",
        _ => "俱乐部近场强劲",
    }
}

#[must_use]
pub fn format_freq_hz(freq_hz: f32) -> String {
    let safe = if freq_hz.is_finite() && freq_hz >= 0.0 {
        freq_hz
    } else {
        0.0
    };
    if safe >= 1000.0 {
        format!("{:.1}k", safe / 1000.0)
    } else {
        format!("{:.0}", safe)
    }
}

#[must_use]
pub fn format_band_range(hpf_hz: f32, lpf_hz: f32) -> String {
    format!("{} - {} Hz", format_freq_hz(hpf_hz), format_freq_hz(lpf_hz))
}

#[must_use]
pub fn format_signed_db(value_db: f32) -> String {
    let safe = if value_db.is_finite() { value_db } else { 0.0 };
    if safe > 0.0 {
        format!("+{:.1} dB", safe)
    } else {
        format!("{:.1} dB", safe)
    }
}

#[must_use]
pub fn format_dbfs(value_dbfs: f32) -> String {
    let safe = if value_dbfs.is_finite() {
        value_dbfs.clamp(-96.0, 12.0)
    } else {
        -96.0
    };
    format!("{:.1} dB", safe)
}

#[must_use]
pub fn format_delay_ms(delay_ms: f32) -> String {
    let safe = if delay_ms.is_finite() {
        delay_ms.clamp(0.0, 250.0)
    } else {
        0.0
    };
    format!("{:.2} ms", safe)
}

#[must_use]
pub fn format_gr_db(gr_db: f32) -> String {
    let safe = if gr_db.is_finite() {
        gr_db.clamp(-36.0, 0.0)
    } else {
        0.0
    };
    format!("{:.1} dB", safe)
}

use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_VIEW_TITLE: &str = "多段谐波激励主画布";
pub const COPY_VIEW_SUBTITLE: &str = "四频段分频频谱、非对称传输特性曲线与十六次奇偶谐波分析";
pub const COPY_FOOTER_HINT: &str =
    "点击频段选中精调 · 拖拽分频手柄调节频点 · 点击独奏或静音实时监听";

pub const COPY_SPECTRUM_TITLE: &str = "四频段分频频谱";
pub const COPY_SPECTRUM_LEGEND_PRE: &str = "染色前频谱";
pub const COPY_SPECTRUM_LEGEND_POST: &str = "染色后频谱";

pub const COPY_TRANSFER_TITLE: &str = "非对称传输曲线";
pub const COPY_TRANSFER_LEGEND_LINEAR: &str = "线性参考";
pub const COPY_TRANSFER_LEGEND_NONLINEAR: &str = "传输响应";
pub const COPY_TRANSFER_LEGEND_BIAS: &str = "偏置零点";
pub const COPY_TRANSFER_AXIS_IN: &str = "输入电平";
pub const COPY_TRANSFER_AXIS_OUT: &str = "输出电平";

pub const COPY_HARMONIC_TITLE: &str = "十六次奇偶谐波分析";
pub const COPY_HARMONIC_LEGEND_FUND: &str = "基波";
pub const COPY_HARMONIC_LEGEND_EVEN: &str = "偶次温暖染色";
pub const COPY_HARMONIC_LEGEND_ODD: &str = "奇次张力染色";

pub const COPY_METRIC_TOTAL_THD: &str = "总谐波失真";
pub const COPY_METRIC_EVEN_SHARE: &str = "偶次占比";
pub const COPY_METRIC_ODD_SHARE: &str = "奇次占比";
pub const COPY_METRIC_AUTO_LEVEL: &str = "自动电平补偿";

pub const COPY_BAND_NAMES: [&str; 4] = ["低频", "中低频", "中高频", "高频"];
pub const COPY_SOLO_LABEL: &str = "独奏";
pub const COPY_MUTE_LABEL: &str = "静音";
pub const COPY_BYPASS_LABEL: &str = "旁路";

pub const COPY_FREQ_TICKS: [&str; 9] = [
    "20 赫兹",
    "50 赫兹",
    "100 赫兹",
    "200 赫兹",
    "500 赫兹",
    "1 千赫",
    "2 千赫",
    "5 千赫",
    "20 千赫",
];

pub const COPY_DB_TICKS: [&str; 5] = ["0 分贝", "-15 分贝", "-30 分贝", "-45 分贝", "-60 分贝"];

pub const COPY_TRANSFER_TICKS: [&str; 3] = ["-1.0", "0.0", "+1.0"];

pub const COPY_ACC_ROOT: &str = "多段谐波激励主画布容器";
pub const COPY_ACC_CANVAS: &str = "交互式四频段分频频谱、非对称传输曲线与十六次谐波分析画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_SPECTRUM_TITLE,
    COPY_SPECTRUM_LEGEND_PRE,
    COPY_SPECTRUM_LEGEND_POST,
    COPY_TRANSFER_TITLE,
    COPY_TRANSFER_LEGEND_LINEAR,
    COPY_TRANSFER_LEGEND_NONLINEAR,
    COPY_TRANSFER_LEGEND_BIAS,
    COPY_TRANSFER_AXIS_IN,
    COPY_TRANSFER_AXIS_OUT,
    COPY_HARMONIC_TITLE,
    COPY_HARMONIC_LEGEND_FUND,
    COPY_HARMONIC_LEGEND_EVEN,
    COPY_HARMONIC_LEGEND_ODD,
    COPY_METRIC_TOTAL_THD,
    COPY_METRIC_EVEN_SHARE,
    COPY_METRIC_ODD_SHARE,
    COPY_METRIC_AUTO_LEVEL,
    COPY_SOLO_LABEL,
    COPY_MUTE_LABEL,
    COPY_BYPASS_LABEL,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "暗夜工作室",
        DawThemeId::Light => "日光工作室",
        DawThemeId::WarmAnalog => "暖模拟硬件",
        DawThemeId::HighContrast => "高对比无障碍",
    }
}

#[must_use]
pub const fn band_name_zh(band_index: usize) -> &'static str {
    match band_index {
        0 => COPY_BAND_NAMES[0],
        1 => COPY_BAND_NAMES[1],
        2 => COPY_BAND_NAMES[2],
        _ => COPY_BAND_NAMES[3],
    }
}

#[must_use]
pub fn format_freq_hz_zh(hz: f32) -> String {
    let clamped = if hz.is_finite() {
        hz.clamp(20.0, 20_000.0)
    } else {
        1_000.0
    };
    if clamped >= 1_000.0 {
        format!("{:.1} 千赫", clamped / 1_000.0)
    } else {
        format!("{:.0} 赫兹", clamped)
    }
}

#[must_use]
pub fn format_db_signed_zh(db: f32) -> String {
    let v = if db.is_finite() {
        db.clamp(-60.0, 36.0)
    } else {
        0.0
    };
    if v >= 0.0 {
        format!("+{v:.1} 分贝")
    } else {
        format!("{v:.1} 分贝")
    }
}

#[must_use]
pub fn format_drive_zh(drive_db: f32) -> String {
    format!("激励 {}", format_db_signed_zh(drive_db))
}

#[must_use]
pub fn format_bias_zh(bias_dc: f32) -> String {
    let v = if bias_dc.is_finite() {
        bias_dc.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if v >= 0.0 {
        format!("偏置 +{v:.2}")
    } else {
        format!("偏置 {v:.2}")
    }
}

#[must_use]
pub fn format_percent_zh(pct: f32) -> String {
    let v = if pct.is_finite() {
        pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{v:.2}%")
}

#[must_use]
pub fn format_harmonic_order_zh(order_1based: usize) -> String {
    if order_1based <= 1 {
        "基".to_owned()
    } else {
        format!("{order_1based}次")
    }
}

#[must_use]
pub fn format_split_hover_zh(split_index: usize, hz: f32) -> String {
    let label = match split_index {
        0 => "低中分频",
        1 => "中频分频",
        _ => "中高分频",
    };
    format!("{label} {}", format_freq_hz_zh(hz))
}

#[must_use]
pub fn format_selected_band_readout_zh(band_index: usize, drive_db: f32, bias_dc: f32) -> String {
    format!(
        "{} · {} · {}",
        band_name_zh(band_index),
        format_drive_zh(drive_db),
        format_bias_zh(bias_dc)
    )
}

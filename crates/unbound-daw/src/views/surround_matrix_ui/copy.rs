pub const COPY_PANEL_TITLE: &str = "多声道扬声器矩阵与双耳监听";
pub const COPY_PANEL_SUBTITLE: &str = "环绕声场能量分布、解析双耳对比与低音管理工作台";
pub const COPY_FOOTER_HINT: &str =
    "点击切换声道制式、双耳对照与低音分频点，支持全声道静音与独奏监听";

pub const COPY_ACC_PANEL_ROOT: &str = "多声道扬声器矩阵、解析双耳监听与低音管理面板";
pub const COPY_ACC_SPEAKER_MATRIX: &str = "多声道扬声器能量矩阵与十二路实时电平表";
pub const COPY_ACC_BINAURAL_PANEL: &str = "解析双耳监听、下混对照、耳廓频响曲线与相位相关表";
pub const COPY_ACC_LFE_PANEL: &str = "超低音声道低音管理与分频控制条";

pub const COPY_MATRIX_SECTION_TITLE: &str = "扬声器矩阵与电平";
pub const COPY_MATRIX_TOPOLOGY_LABEL: &str = "声场拓扑能量图";
pub const COPY_MATRIX_METERS_LABEL: &str = "十二路实时峰值电平";
pub const COPY_MATRIX_STANDARD_BADGE: &str = "ITU 声学布局";
pub const COPY_MATRIX_LISTENER_TAG: &str = "听音位";
pub const COPY_MATRIX_HEIGHT_RING_TAG: &str = "天空声道层";
pub const COPY_MATRIX_EAR_RING_TAG: &str = "平层环绕环";

pub const COPY_LAYOUT_STEREO_20: &str = "2.0 立体声";
pub const COPY_LAYOUT_SURROUND_51: &str = "5.1 环绕声";
pub const COPY_LAYOUT_ATMOS_714: &str = "7.1.4 全景声";

pub const COPY_BINAURAL_SECTION_TITLE: &str = "解析双耳监听与下混对照";
pub const COPY_MODE_BINAURAL: &str = "双耳监听 A";
pub const COPY_MODE_DOWNMIX: &str = "下混对照 B";
pub const COPY_DOWNMIX_TO_20: &str = "下混 2.0";
pub const COPY_DOWNMIX_TO_51: &str = "下混 5.1";
pub const COPY_EXT_ON_BADGE: &str = "外化反射开";
pub const COPY_EXT_OFF_BADGE: &str = "干声头中听";

pub const COPY_LCD_ITD_LABEL: &str = "双耳时间差";
pub const COPY_LCD_ILD_LABEL: &str = "双耳声级差";
pub const COPY_LCD_EXT_LABEL: &str = "早期反射外化";

pub const COPY_PINNA_CURVE_TITLE: &str = "耳廓频响曲线预览";
pub const COPY_PINNA_CONCHA_TAG: &str = "耳甲腔增益";
pub const COPY_PINNA_NOTCH_N1_TAG: &str = "俯仰凹口";
pub const COPY_PINNA_NOTCH_N2_TAG: &str = "前后凹口";
pub const COPY_PHASE_METER_TITLE: &str = "相位相关性监测";
pub const COPY_PHASE_SAFE: &str = "相位稳定";
pub const COPY_PHASE_WARN: &str = "相位偏宽";
pub const COPY_PHASE_INVERT: &str = "反相预警";

pub const COPY_LFE_SECTION_TITLE: &str = "低音管理与超低音发送";
pub const COPY_LFE_CROSSOVER_LABEL: &str = "四阶林克维茨分频";
pub const COPY_LFE_SEND_GAIN_LABEL: &str = "超低音发送增益";
pub const COPY_LFE_BYPASS_OFF: &str = "分频启用";
pub const COPY_LFE_BYPASS_ON: &str = "旁通直通";
pub const COPY_LFE_DOWNMIX_INC: &str = "下混并入低音";
pub const COPY_LFE_DOWNMIX_EXC: &str = "下混剥离低音";
pub const COPY_LFE_STATUS_ACTIVE: &str = "低音管理运行中";
pub const COPY_LFE_STATUS_BYPASSED: &str = "低音管理已旁通";
pub const COPY_LFE_STATUS_STEREO: &str = "立体声直通模式";
pub const COPY_LFE_FLATNESS_LABEL: &str = "通带平坦度";

pub const COPY_CHANNEL_MUTE_SHORT: &str = "静";
pub const COPY_CHANNEL_SOLO_SHORT: &str = "独";
pub const COPY_CHANNEL_CLIP_SHORT: &str = "削";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_SPEAKER_MATRIX,
    COPY_ACC_BINAURAL_PANEL,
    COPY_ACC_LFE_PANEL,
    COPY_MATRIX_SECTION_TITLE,
    COPY_MATRIX_TOPOLOGY_LABEL,
    COPY_MATRIX_METERS_LABEL,
    COPY_MATRIX_STANDARD_BADGE,
    COPY_MATRIX_LISTENER_TAG,
    COPY_MATRIX_HEIGHT_RING_TAG,
    COPY_MATRIX_EAR_RING_TAG,
    COPY_LAYOUT_STEREO_20,
    COPY_LAYOUT_SURROUND_51,
    COPY_LAYOUT_ATMOS_714,
    COPY_BINAURAL_SECTION_TITLE,
    COPY_MODE_BINAURAL,
    COPY_MODE_DOWNMIX,
    COPY_DOWNMIX_TO_20,
    COPY_DOWNMIX_TO_51,
    COPY_EXT_ON_BADGE,
    COPY_EXT_OFF_BADGE,
    COPY_LCD_ITD_LABEL,
    COPY_LCD_ILD_LABEL,
    COPY_LCD_EXT_LABEL,
    COPY_PINNA_CURVE_TITLE,
    COPY_PINNA_CONCHA_TAG,
    COPY_PINNA_NOTCH_N1_TAG,
    COPY_PINNA_NOTCH_N2_TAG,
    COPY_PHASE_METER_TITLE,
    COPY_PHASE_SAFE,
    COPY_PHASE_WARN,
    COPY_PHASE_INVERT,
    COPY_LFE_SECTION_TITLE,
    COPY_LFE_CROSSOVER_LABEL,
    COPY_LFE_SEND_GAIN_LABEL,
    COPY_LFE_BYPASS_OFF,
    COPY_LFE_BYPASS_ON,
    COPY_LFE_DOWNMIX_INC,
    COPY_LFE_DOWNMIX_EXC,
    COPY_LFE_STATUS_ACTIVE,
    COPY_LFE_STATUS_BYPASSED,
    COPY_LFE_STATUS_STEREO,
    COPY_LFE_FLATNESS_LABEL,
    COPY_CHANNEL_MUTE_SHORT,
    COPY_CHANNEL_SOLO_SHORT,
    COPY_CHANNEL_CLIP_SHORT,
];

#[must_use]
pub fn format_db_readout(db: f32) -> String {
    if !db.is_finite() || db <= -90.0 {
        return "-∞ dB".to_string();
    }
    format!("{db:+.1} dB")
}

#[must_use]
pub fn format_meter_peak_short(db: f32) -> String {
    if !db.is_finite() || db <= -60.0 {
        return "-∞".to_string();
    }
    format!("{db:.0}")
}

#[must_use]
pub fn format_itd_us(itd_us: f32) -> String {
    if !itd_us.is_finite() {
        return "-- μs".to_string();
    }
    format!("{itd_us:+.0} μs")
}

#[must_use]
pub fn format_ild_db(ild_db: f32) -> String {
    if !ild_db.is_finite() {
        return "-- dB".to_string();
    }
    format!("{ild_db:+.1} dB")
}

#[must_use]
pub fn format_ext_ratio(wetness: f32, absorption: f32) -> String {
    if !wetness.is_finite() || !absorption.is_finite() {
        return "--".to_string();
    }
    let wet_pct = (wetness.clamp(0.0, 1.0) * 100.0).round();
    let abs_clamped = absorption.clamp(0.1, 0.95);
    format!("{wet_pct:.0}% / 吸声 {abs_clamped:.2}")
}

#[must_use]
pub fn format_phase_correlation(corr: f32) -> String {
    if !corr.is_finite() {
        return "--".to_string();
    }
    let c = corr.clamp(-1.0, 1.0);
    format!("{c:+.2}")
}

#[must_use]
pub fn phase_status_label_zh(corr: f32) -> &'static str {
    if !corr.is_finite() || corr < 0.0 {
        COPY_PHASE_INVERT
    } else if corr < 0.35 {
        COPY_PHASE_WARN
    } else {
        COPY_PHASE_SAFE
    }
}

#[must_use]
pub fn format_crossover_hz(hz: u16) -> String {
    format!("{hz} Hz")
}

#[must_use]
pub fn format_flatness_db(flatness_db: f32) -> String {
    if !flatness_db.is_finite() {
        return "±-- dB".to_string();
    }
    format!("±{:.2} dB", flatness_db.abs())
}

#[must_use]
pub fn format_active_channels_badge(active: usize, total: usize) -> String {
    format!("活跃 {active}/{total} 路")
}

#[must_use]
pub fn format_angle_pair(azimuth_deg: i16, elevation_deg: i16) -> String {
    format!("方位 {azimuth_deg:+}° · 俯仰 {elevation_deg:+}°")
}

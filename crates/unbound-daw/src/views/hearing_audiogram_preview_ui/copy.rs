use super::AUDIOGRAM_UI_BANDS;

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "助听听力图补偿与清晰度监听"),
    ("mode_bypass", "原始直通"),
    ("mode_simulate", "听损仿真"),
    ("mode_compensate", "助听补偿"),
    ("ear_left", "左耳听阈"),
    ("ear_right", "右耳听阈"),
    ("section_wdrc", "多频段补偿增益"),
    ("section_intelligibility", "对白语音清晰度"),
    ("label_snr", "对白信噪比"),
    ("label_sti", "语音传输指数"),
    ("label_ducking", "旁白闪避衰减"),
    ("toggle_notch", "耳鸣陷波保护"),
    ("badge_pass", "清晰度达标"),
    ("badge_warn", "建议提升对白"),
    ("badge_fail", "背景遮蔽超标"),
];

pub const BAND_FREQ_LABELS: [&str; AUDIOGRAM_UI_BANDS] = [
    "125Hz", "250Hz", "500Hz", "1kHz", "2kHz", "4kHz", "6kHz", "8kHz",
];

pub const COPY_NOTCH_ON: &str = "已开启";
pub const COPY_NOTCH_OFF: &str = "已关闭";
pub const COPY_THEME_PREFIX: &str = "主题";
pub const COPY_PROFILE_PREFIX: &str = "当前档案";
pub const COPY_GAIN_LEFT_LABEL: &str = "左耳增益";
pub const COPY_GAIN_RIGHT_LABEL: &str = "右耳增益";
pub const COPY_UNIT_DB: &str = "dB";
pub const COPY_UNIT_DB_HL: &str = "dB HL";

#[must_use]
pub fn copy_value(key: &str) -> &'static str {
    let mut idx = 0;
    while idx < UI_COPY_CATALOG.len() {
        let (k, v) = UI_COPY_CATALOG[idx];
        if k == key {
            return v;
        }
        idx += 1;
    }
    ""
}

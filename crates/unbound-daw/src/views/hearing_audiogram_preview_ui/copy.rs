use crate::views::hearing_audiogram_preview_ui::state::{
    AUDIOGRAM_UI_BANDS, AudiogramPreviewModeTab, IntelligibilityLamp,
};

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

pub const AUDIOGRAM_BAND_LABELS_ZH: [&str; AUDIOGRAM_UI_BANDS] = [
    "125赫", "250赫", "500赫", "1千赫", "2千赫", "4千赫", "6千赫", "8千赫",
];

#[must_use]
pub fn lookup_copy(key: &str) -> &'static str {
    UI_COPY_CATALOG
        .iter()
        .find(|(entry_key, _)| *entry_key == key)
        .map_or("", |(_, value)| *value)
}

#[must_use]
pub const fn mode_label_key(mode: AudiogramPreviewModeTab) -> &'static str {
    match mode {
        AudiogramPreviewModeTab::Bypass => "mode_bypass",
        AudiogramPreviewModeTab::SimulateLoss => "mode_simulate",
        AudiogramPreviewModeTab::ApplyCompensation => "mode_compensate",
    }
}

#[must_use]
pub const fn lamp_badge_key(lamp: IntelligibilityLamp) -> &'static str {
    match lamp {
        IntelligibilityLamp::Pass => "badge_pass",
        IntelligibilityLamp::Warning => "badge_warn",
        IntelligibilityLamp::Fail => "badge_fail",
    }
}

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

#[must_use]
pub fn copy_value(key: &str) -> &'static str {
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

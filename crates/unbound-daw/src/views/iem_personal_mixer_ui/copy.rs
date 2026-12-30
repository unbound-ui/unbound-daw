pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("panel_title", "个人耳返混音台"),
    ("panel_subtitle", "多乐手监听总线与听力保护"),
    ("bus_selector_label", "乐手监听总线"),
    ("bus_empty", "暂无乐手总线"),
    ("bus_overflow", "其余总线已折叠"),
    ("channel_empty", "暂无通道发送"),
    ("channel_overflow", "其余通道已折叠"),
    ("src_click", "节拍器轨"),
    ("src_cue", "语音提示"),
    ("src_backing", "伴奏音轨"),
    ("src_live_vocal", "现场人声"),
    ("src_live_drums", "现场鼓组"),
    ("src_live_instrument", "现场乐器"),
    ("src_audience", "观众环境"),
    ("mute_label", "静音"),
    ("solo_label", "独奏"),
    ("pan_label", "声像"),
    ("gain_label", "增益"),
    ("duck_badge", "闪避联动"),
    ("master_label", "主输出"),
    ("split_mode_on", "分轨：左节拍右伴奏"),
    ("split_mode_off", "立体声镜像监听"),
    ("mono_mode", "单声道汇总"),
    ("protection_title", "听力保护"),
    ("limiter_title", "砖墙限幅"),
    ("limiter_gr", "增益衰减"),
    ("ceiling_label", "保护上限"),
    ("warning_sustained", "连续高能预警"),
    ("warning_normal", "正常监听"),
    ("duck_active", "语音闪避中"),
    ("duck_idle", "伴奏正常"),
    ("limiter_active", "限幅启动"),
    ("limiter_idle", "未触限"),
    ("left_channel", "左"),
    ("right_channel", "右"),
    ("split_left_route", "左耳：节拍与提示"),
    ("split_right_route", "右耳：伴奏与现场"),
    ("exposure_label", "听力暴露"),
];

#[must_use]
pub fn copy_text(key: &str) -> &'static str {
    for (entry_key, entry_val) in UI_COPY_CATALOG {
        if *entry_key == key {
            return entry_val;
        }
    }
    ""
}

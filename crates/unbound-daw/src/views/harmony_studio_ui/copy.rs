pub const COPY_WORKBENCH_TITLE: &str = "和声与和弦垫工作台";
pub const COPY_WORKBENCH_SUBTITLE: &str = "四乘四功能语义和弦垫与交互式二十四调五度圈";
pub const COPY_SECTION_CHORD_PADS: &str = "和弦垫矩阵";
pub const COPY_SECTION_CIRCLE_OF_FIFTHS: &str = "交互式五度圈";
pub const COPY_SECTION_VOICE_LEADING: &str = "实时声部进行";

pub const COPY_FUNC_TONIC: &str = "主功能";
pub const COPY_FUNC_SUBDOMINANT: &str = "下属功能";
pub const COPY_FUNC_DOMINANT: &str = "属功能";
pub const COPY_FUNC_BORROWED: &str = "调式借用";
pub const COPY_FUNC_SECONDARY_DOMINANT: &str = "副属和弦";

pub const COPY_PLAY_MODE_BLOCK: &str = "柱式";
pub const COPY_PLAY_MODE_ARP: &str = "琶音";
pub const COPY_PLAY_MODE_STRUM: &str = "扫弦";
pub const COPY_PLAY_MODE_RHYTHM: &str = "节奏";

pub const COPY_MODE_MAJOR: &str = "自然大调";
pub const COPY_MODE_MINOR: &str = "自然小调";
pub const COPY_RING_OUTER_MAJOR: &str = "外圈大调";
pub const COPY_RING_INNER_MINOR: &str = "内圈小调";

pub const COPY_QUALITY_MAJOR: &str = "大三和弦";
pub const COPY_QUALITY_MINOR: &str = "小三和弦";
pub const COPY_QUALITY_AUGMENTED: &str = "增三和弦";
pub const COPY_QUALITY_DIMINISHED: &str = "减三和弦";
pub const COPY_QUALITY_SUS2: &str = "挂二和弦";
pub const COPY_QUALITY_SUS4: &str = "挂四和弦";
pub const COPY_QUALITY_MAJOR7: &str = "大七和弦";
pub const COPY_QUALITY_MINOR7: &str = "小七和弦";
pub const COPY_QUALITY_DOMINANT7: &str = "属七和弦";
pub const COPY_QUALITY_HALF_DIM7: &str = "半减七和弦";
pub const COPY_QUALITY_NINTH: &str = "九和弦";

pub const COPY_BTN_TOGGLE_MODE: &str = "切换大小调";
pub const COPY_BTN_RESET_VOICE: &str = "重置声部";
pub const COPY_BTN_CYCLE_PLAY: &str = "切换奏法";
pub const COPY_STATUS_PARALLELS_AVOIDED: &str = "已规避平行五八度";
pub const COPY_STATUS_SMOOTH_VOICE: &str = "声部平稳衔接";
pub const COPY_STATUS_READY: &str = "点击和弦垫触发试听并实时更新声部连线";

pub const COPY_ACC_WORKBENCH_ROOT: &str = "和声与和弦垫工作台面板";
pub const COPY_ACC_CHORD_PADS_CANVAS: &str = "十六键功能语义色和弦垫画布";
pub const COPY_ACC_CIRCLE_CANVAS: &str = "二十四调交互式五度圈与声部进行连线画布";

pub fn format_key_badge(tonic_symbol: &str, mode_label: &str) -> String {
    format!("当前调性：{tonic_symbol} {mode_label}")
}

pub fn format_voice_motion_readout(semitones: u32) -> String {
    format!("移动 {semitones} 半音")
}

pub fn format_common_tones_readout(common_tones: u8) -> String {
    format!("共同音 {common_tones} 个")
}

pub fn format_voice_summary_line(
    chord_symbol: &str,
    semitones: u32,
    common_tones: u8,
    avoided_parallels: bool,
) -> String {
    let guard = if avoided_parallels {
        COPY_STATUS_PARALLELS_AVOIDED
    } else {
        COPY_STATUS_SMOOTH_VOICE
    };
    format!("当前 {chord_symbol} · 移动 {semitones} 半音 · 共同音 {common_tones} 个 · {guard}")
}

pub fn format_pad_distance_label(semitones: Option<u32>, func_label: &str) -> String {
    match semitones {
        Some(dist) => format!("{func_label} · 移动 {dist} 半音"),
        None => func_label.to_string(),
    }
}

pub const HARMONY_STUDIO_UI_COPY_CATALOG: &[&str] = &[
    COPY_WORKBENCH_TITLE,
    COPY_WORKBENCH_SUBTITLE,
    COPY_SECTION_CHORD_PADS,
    COPY_SECTION_CIRCLE_OF_FIFTHS,
    COPY_SECTION_VOICE_LEADING,
    COPY_FUNC_TONIC,
    COPY_FUNC_SUBDOMINANT,
    COPY_FUNC_DOMINANT,
    COPY_FUNC_BORROWED,
    COPY_FUNC_SECONDARY_DOMINANT,
    COPY_PLAY_MODE_BLOCK,
    COPY_PLAY_MODE_ARP,
    COPY_PLAY_MODE_STRUM,
    COPY_PLAY_MODE_RHYTHM,
    COPY_MODE_MAJOR,
    COPY_MODE_MINOR,
    COPY_RING_OUTER_MAJOR,
    COPY_RING_INNER_MINOR,
    COPY_QUALITY_MAJOR,
    COPY_QUALITY_MINOR,
    COPY_QUALITY_AUGMENTED,
    COPY_QUALITY_DIMINISHED,
    COPY_QUALITY_SUS2,
    COPY_QUALITY_SUS4,
    COPY_QUALITY_MAJOR7,
    COPY_QUALITY_MINOR7,
    COPY_QUALITY_DOMINANT7,
    COPY_QUALITY_HALF_DIM7,
    COPY_QUALITY_NINTH,
    COPY_BTN_TOGGLE_MODE,
    COPY_BTN_RESET_VOICE,
    COPY_BTN_CYCLE_PLAY,
    COPY_STATUS_PARALLELS_AVOIDED,
    COPY_STATUS_SMOOTH_VOICE,
    COPY_STATUS_READY,
    COPY_ACC_WORKBENCH_ROOT,
    COPY_ACC_CHORD_PADS_CANVAS,
    COPY_ACC_CIRCLE_CANVAS,
];

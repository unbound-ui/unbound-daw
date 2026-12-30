use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_daw_core::timebase::PPQ;

pub const COPY_MARQUEE_TITLE: &str = "框选片段";
pub const COPY_FADE_IN_LABEL: &str = "淡入";
pub const COPY_FADE_OUT_LABEL: &str = "淡出";
pub const COPY_GAIN_LABEL: &str = "增益";
pub const COPY_LOOP_LABEL: &str = "循环";

pub const COPY_CURVE_LINEAR: &str = "淡变曲线：线性";
pub const COPY_CURVE_EQUAL_POWER: &str = "淡变曲线：等功率";
pub const COPY_CURVE_EXPONENTIAL: &str = "淡变曲线：指数";

pub const COPY_MENU_TITLE: &str = "片段操作菜单";
pub const COPY_MENU_SPLIT_AT_PLAYHEAD: &str = "在播放头切分";
pub const COPY_MENU_DUPLICATE: &str = "复制片段";
pub const COPY_MENU_MUTE: &str = "静音片段";
pub const COPY_MENU_UNMUTE: &str = "取消静音";
pub const COPY_MENU_RESET_GAIN: &str = "重置增益";
pub const COPY_MENU_CONVERT_AUDIO_TO_MIDI_DRUMS: &str = "转换为鼓组 MIDI";
pub const COPY_MENU_CONVERT_AUDIO_TO_MIDI_MELODY: &str = "转换为旋律 MIDI";
pub const COPY_MENU_CONVERT_AUDIO_TO_MIDI_HARMONY: &str = "转换为和声 MIDI";
pub const COPY_MENU_ANALYZE_AUDIO_HARMONY: &str = "识别音频和弦进行";
pub const COPY_MENU_RECOLOR: &str = "设置片段颜色";
pub const COPY_MENU_RENAME: &str = "重命名片段";
pub const COPY_MENU_DELETE: &str = "删除片段";

pub const COPY_SHORTCUT_SPLIT: &str = "S";
pub const COPY_SHORTCUT_DUPLICATE: &str = "Ctrl+D";
pub const COPY_SHORTCUT_MUTE: &str = "M";
pub const COPY_SHORTCUT_RESET_GAIN: &str = "Ctrl+0";
pub const COPY_SHORTCUT_RENAME: &str = "F2";
pub const COPY_SHORTCUT_DELETE: &str = "Del";

pub const COPY_STATUS_IDLE: &str = "拖拽空白区域可跨轨框选，右键片段打开菜单";
pub const COPY_STATUS_MARQUEE_ACTIVE: &str = "正在框选时间轴片段";
pub const COPY_STATUS_GAIN_RESET: &str = "已重置片段增益为 0.0 dB";
pub const COPY_STATUS_FADE_CLAMPED: &str = "淡入与淡出时长已自动限制在片段长度内";
pub const COPY_STATUS_LOOP_PREVIEW: &str = "向右拖拽按源乐段长度循环延展";
pub const COPY_STATUS_MENU_OPEN: &str = "方向键选择菜单项，回车确认，退出键关闭";

pub const COPY_ACC_CONTEXT_MENU: &str = "时间轴片段右键上下文菜单";
pub const COPY_ACC_SPLIT_AT_PLAYHEAD: &str = "在当前播放头位置切分选中片段";
pub const COPY_ACC_DUPLICATE: &str = "复制当前选中的片段";
pub const COPY_ACC_MUTE: &str = "静音当前选中的片段";
pub const COPY_ACC_UNMUTE: &str = "取消静音当前选中的片段";
pub const COPY_ACC_CURVE_LINEAR: &str = "将选中音频片段切换为线性淡变曲线";
pub const COPY_ACC_CURVE_EQUAL_POWER: &str = "将选中音频片段切换为等功率淡变曲线";
pub const COPY_ACC_CURVE_EXPONENTIAL: &str = "将选中音频片段切换为指数淡变曲线";
pub const COPY_ACC_RESET_GAIN: &str = "将选中音频片段增益重置为零分贝";
pub const COPY_ACC_CONVERT_AUDIO_TO_MIDI_DRUMS: &str = "将选中音频片段转换为鼓组音符轨道";
pub const COPY_ACC_CONVERT_AUDIO_TO_MIDI_MELODY: &str = "将选中音频片段转换为单音旋律音符轨道";
pub const COPY_ACC_CONVERT_AUDIO_TO_MIDI_HARMONY: &str = "将选中音频片段转换为复音和声音符轨道";
pub const COPY_ACC_ANALYZE_AUDIO_HARMONY: &str = "识别选中音频片段的和弦进行并载入和声工作台";
pub const COPY_ACC_RECOLOR: &str = "更改当前选中片段的显示颜色";
pub const COPY_ACC_RENAME: &str = "重命名当前选中的片段";
pub const COPY_ACC_DELETE: &str = "删除当前选中的片段";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_MARQUEE_TITLE,
    COPY_FADE_IN_LABEL,
    COPY_FADE_OUT_LABEL,
    COPY_GAIN_LABEL,
    COPY_LOOP_LABEL,
    COPY_CURVE_LINEAR,
    COPY_CURVE_EQUAL_POWER,
    COPY_CURVE_EXPONENTIAL,
    COPY_MENU_TITLE,
    COPY_MENU_SPLIT_AT_PLAYHEAD,
    COPY_MENU_DUPLICATE,
    COPY_MENU_MUTE,
    COPY_MENU_UNMUTE,
    COPY_MENU_RESET_GAIN,
    COPY_MENU_CONVERT_AUDIO_TO_MIDI_DRUMS,
    COPY_MENU_CONVERT_AUDIO_TO_MIDI_MELODY,
    COPY_MENU_CONVERT_AUDIO_TO_MIDI_HARMONY,
    COPY_MENU_ANALYZE_AUDIO_HARMONY,
    COPY_MENU_RECOLOR,
    COPY_MENU_RENAME,
    COPY_MENU_DELETE,
    COPY_STATUS_IDLE,
    COPY_STATUS_MARQUEE_ACTIVE,
    COPY_STATUS_GAIN_RESET,
    COPY_STATUS_FADE_CLAMPED,
    COPY_STATUS_LOOP_PREVIEW,
    COPY_STATUS_MENU_OPEN,
    COPY_ACC_CONTEXT_MENU,
    COPY_ACC_SPLIT_AT_PLAYHEAD,
    COPY_ACC_DUPLICATE,
    COPY_ACC_MUTE,
    COPY_ACC_UNMUTE,
    COPY_ACC_CURVE_LINEAR,
    COPY_ACC_CURVE_EQUAL_POWER,
    COPY_ACC_CURVE_EXPONENTIAL,
    COPY_ACC_RESET_GAIN,
    COPY_ACC_CONVERT_AUDIO_TO_MIDI_DRUMS,
    COPY_ACC_CONVERT_AUDIO_TO_MIDI_MELODY,
    COPY_ACC_CONVERT_AUDIO_TO_MIDI_HARMONY,
    COPY_ACC_ANALYZE_AUDIO_HARMONY,
    COPY_ACC_RECOLOR,
    COPY_ACC_RENAME,
    COPY_ACC_DELETE,
];

pub const fn fade_curve_menu_label(curve: AudioFadeCurve) -> &'static str {
    match curve {
        AudioFadeCurve::Linear => COPY_CURVE_LINEAR,
        AudioFadeCurve::EqualPower => COPY_CURVE_EQUAL_POWER,
        AudioFadeCurve::Exponential => COPY_CURVE_EXPONENTIAL,
    }
}

pub fn ticks_to_ms(ticks: u64, bpm_milli: u32) -> f64 {
    let bpm = (f64::from(bpm_milli.max(1_000)) / 1_000.0).max(1.0);
    let beats = ticks as f64 / PPQ as f64;
    beats * (60_000.0 / bpm)
}

pub fn format_selection_count(count: usize) -> String {
    format!("已选 {count} 个片段")
}

pub fn format_fade_capsule(is_fade_in: bool, ticks: u64, bpm_milli: u32) -> String {
    let prefix = if is_fade_in {
        COPY_FADE_IN_LABEL
    } else {
        COPY_FADE_OUT_LABEL
    };
    let ms = ticks_to_ms(ticks, bpm_milli).round() as u64;
    format!("{prefix} {ms} 毫秒 · {ticks} 刻")
}

pub fn format_gain_db_capsule(gain_db: f64) -> String {
    let rounded = (gain_db * 10.0).round() / 10.0;
    if rounded.abs() < 0.05 {
        format!("{COPY_GAIN_LABEL} 0.0 dB")
    } else if rounded > 0.0 {
        format!("{COPY_GAIN_LABEL} +{rounded:.1} dB")
    } else {
        format!("{COPY_GAIN_LABEL} {rounded:.1} dB")
    }
}

pub fn format_loop_capsule(repeats: usize, total_ticks: u64) -> String {
    let beats = total_ticks as f64 / PPQ as f64;
    format!("{COPY_LOOP_LABEL} ×{repeats} · {beats:.1} 拍")
}

pub fn format_batch_action_label(base: &str, count: usize) -> String {
    if count > 1 {
        format!("{base}（{count} 个）")
    } else {
        base.to_string()
    }
}

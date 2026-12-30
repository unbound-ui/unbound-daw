pub const COPY_VIEW_TITLE: &str = "多轨人声音符液滴画布";
pub const COPY_VIEW_SUBTITLE: &str = "钢琴卷帘液滴修音 · 四维微调手柄 · 四声部和声叠层";

pub const COPY_TOOL_PITCH_CENTER: &str = "音高中心";
pub const COPY_TOOL_PITCH_DRIFT: &str = "漂移斜率";
pub const COPY_TOOL_VIBRATO_DEPTH: &str = "颤音深度";
pub const COPY_TOOL_FORMANT_SHIFT: &str = "共振峰";
pub const COPY_TOOL_BREATH_SPLIT: &str = "气音切分";

pub const COPY_TOGGLE_HARMONY: &str = "四声部叠层";
pub const COPY_TOGGLE_RAW_CURVE: &str = "原始音高线";
pub const COPY_TOGGLE_SIBILANCE: &str = "气音隔离区";

pub const COPY_VOICE_ALL: &str = "全部声部";
pub const COPY_VOICE_1: &str = "高音声部";
pub const COPY_VOICE_2: &str = "中音声部";
pub const COPY_VOICE_3: &str = "次中声部";
pub const COPY_VOICE_4: &str = "低音声部";

pub const COPY_LEGEND_RAW: &str = "检测音高";
pub const COPY_LEGEND_CORRECTED: &str = "修正音高";
pub const COPY_LEGEND_SIBILANCE: &str = "唇齿气音";
pub const COPY_LEGEND_HARMONY: &str = "和声叠层";

pub const COPY_SCALE_MAJOR: &str = "自然大调";
pub const COPY_SCALE_MINOR: &str = "自然小调";
pub const COPY_SCALE_CUSTOM: &str = "自定义调式";

pub const COPY_NO_SELECTION: &str = "未选中音符液滴 · 点击画布液滴开启四维微调";
pub const COPY_LOCKED_TAG: &str = "已锁定";
pub const COPY_RULER_TITLE: &str = "音高标尺";

pub const COPY_HANDLE_CENTER: &str = "中心";
pub const COPY_HANDLE_DRIFT: &str = "漂移";
pub const COPY_HANDLE_VIBRATO: &str = "颤音";
pub const COPY_HANDLE_FORMANT: &str = "共振峰";

pub const COPY_THEME_DARK: &str = "深色工作室";
pub const COPY_THEME_LIGHT: &str = "浅色工作室";
pub const COPY_THEME_WARM: &str = "暖模拟";
pub const COPY_THEME_HC: &str = "高对比度";

pub const COPY_FOOTER_HINT: &str = "点击液滴选中 · 切换工具调音高与共振峰 · 点击声部聚焦叠层";
pub const COPY_ACC_ROOT: &str = "多轨人声音符液滴画布根容器";
pub const COPY_ACC_CANVAS: &str = "多轨人声音符液滴与四声部叠层实时绘制画布";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_TOOL_PITCH_CENTER,
    COPY_TOOL_PITCH_DRIFT,
    COPY_TOOL_VIBRATO_DEPTH,
    COPY_TOOL_FORMANT_SHIFT,
    COPY_TOOL_BREATH_SPLIT,
    COPY_TOGGLE_HARMONY,
    COPY_TOGGLE_RAW_CURVE,
    COPY_TOGGLE_SIBILANCE,
    COPY_VOICE_ALL,
    COPY_VOICE_1,
    COPY_VOICE_2,
    COPY_VOICE_3,
    COPY_VOICE_4,
    COPY_LEGEND_RAW,
    COPY_LEGEND_CORRECTED,
    COPY_LEGEND_SIBILANCE,
    COPY_LEGEND_HARMONY,
    COPY_SCALE_MAJOR,
    COPY_SCALE_MINOR,
    COPY_SCALE_CUSTOM,
    COPY_NO_SELECTION,
    COPY_LOCKED_TAG,
    COPY_RULER_TITLE,
    COPY_HANDLE_CENTER,
    COPY_HANDLE_DRIFT,
    COPY_HANDLE_VIBRATO,
    COPY_HANDLE_FORMANT,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_THEME_WARM,
    COPY_THEME_HC,
    COPY_FOOTER_HINT,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
];

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[must_use]
pub const fn voice_label_zh(voice_index: u8) -> &'static str {
    match voice_index {
        0 => COPY_VOICE_1,
        1 => COPY_VOICE_2,
        2 => COPY_VOICE_3,
        _ => COPY_VOICE_4,
    }
}

#[must_use]
pub fn format_midi_note_name(midi: u8) -> String {
    let clamped = midi.min(127);
    let note = NOTE_NAMES[usize::from(clamped % 12)];
    let octave = i32::from(clamped / 12) - 1;
    format!("{note}{octave}")
}

#[must_use]
pub fn format_scale_badge_zh(root_pc: u8, scale_mask_12: u16) -> String {
    let root = NOTE_NAMES[usize::from(root_pc % 12)];
    let mode = match scale_mask_12 & 0x0fff {
        0x0ab5 => COPY_SCALE_MAJOR,
        0x05ad => COPY_SCALE_MINOR,
        _ => COPY_SCALE_CUSTOM,
    };
    format!("调式 {root} {mode}")
}

#[must_use]
pub fn format_beat_marker_zh(beat_one_based: u32) -> String {
    format!("第{beat_one_based}拍")
}

#[must_use]
pub fn format_blob_readout_zh(
    target_midi: f32,
    drift_cents: f32,
    vibrato_depth_pct: f32,
    formant_shift_cents: f32,
    locked: bool,
) -> String {
    let safe_midi = if target_midi.is_finite() {
        target_midi.clamp(0.0, 127.0)
    } else {
        60.0
    };
    let nearest = safe_midi.round() as u8;
    let cents_offset = ((safe_midi - f32::from(nearest)) * 100.0).round() as i32;
    let note = format_midi_note_name(nearest);
    let drift = if drift_cents.is_finite() {
        drift_cents.clamp(-200.0, 200.0).round() as i32
    } else {
        0
    };
    let vib = if vibrato_depth_pct.is_finite() {
        vibrato_depth_pct.clamp(0.0, 200.0).round() as i32
    } else {
        100
    };
    let formant = if formant_shift_cents.is_finite() {
        formant_shift_cents.clamp(-1200.0, 1200.0).round() as i32
    } else {
        0
    };
    let lock_suffix = if locked { " · 已锁定" } else { "" };
    format!(
        "选中 {note}({cents_offset:+}音分) · 漂移 {drift:+} · 颤音 {vib}% · 共振峰 {formant:+}音分{lock_suffix}"
    )
}

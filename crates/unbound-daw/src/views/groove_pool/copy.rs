use unbound_daw_core::audio_slicing::{BeatGridDivision, SliceMode};
use unbound_daw_core::groove_pool::GrooveGrid;

pub const COPY_GROOVE_TITLE: &str = "律动池";
pub const COPY_GROOVE_SUBTITLE: &str = "非破坏性律动量化与人性化微调";
pub const COPY_GROOVE_ACC_ROOT: &str = "律动池面板";
pub const COPY_GROOVE_ACC_CANVAS: &str = "律动时值偏移示意图";
pub const COPY_GROOVE_BIND: &str = "绑定到当前片段";
pub const COPY_GROOVE_UNBIND: &str = "解除片段绑定";
pub const COPY_GROOVE_COMMIT: &str = "固化律动到片段";
pub const COPY_GROOVE_TIMING: &str = "时值强度";
pub const COPY_GROOVE_VELOCITY: &str = "力度强度";
pub const COPY_GROOVE_DURATION: &str = "时值长度";
pub const COPY_GROOVE_HUMANIZE_ON: &str = "人性化：开启";
pub const COPY_GROOVE_HUMANIZE_OFF: &str = "人性化：关闭";
pub const COPY_GROOVE_STATUS_READY: &str = "律动池已就绪";
pub const COPY_GROOVE_NO_CLIP: &str = "请先在编曲区选中一个 MIDI 片段";

pub const COPY_SLICING_TITLE: &str = "切片编辑";
pub const COPY_SLICING_SUBTITLE: &str = "瞬态检测、节拍切分与鼓垫映射";
pub const COPY_SLICING_ACC_ROOT: &str = "音频切片编辑面板";
pub const COPY_SLICING_ACC_CANVAS: &str = "音频切片波形示意图";
pub const COPY_SLICING_AUTO_SLICE: &str = "自动切片";
pub const COPY_SLICING_CLEAR: &str = "清空切片";
pub const COPY_SLICING_TO_DRUM_PAD: &str = "切片发送到鼓垫";
pub const COPY_SLICING_ZERO_CROSS_ON: &str = "过零点吸附：开启";
pub const COPY_SLICING_ZERO_CROSS_OFF: &str = "过零点吸附：关闭";
pub const COPY_SLICING_SENSITIVITY: &str = "瞬态灵敏度";
pub const COPY_SLICING_DIVISIONS: &str = "等分数";
pub const COPY_SLICING_STATUS_READY: &str = "切片编辑器已就绪";
pub const COPY_SLICING_NO_AUDIO_CLIP: &str = "当前轨道尚未选中音频片段";

pub const COPY_TAB_STEP_SEQ: &str = "步进音序器";
pub const COPY_TAB_MIDI_FX: &str = "MIDI 效果链";
pub const COPY_TAB_GROOVE_POOL: &str = "律动池";
pub const COPY_TAB_AUDIO_SLICING: &str = "切片编辑";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_GROOVE_TITLE,
    COPY_GROOVE_SUBTITLE,
    COPY_GROOVE_ACC_ROOT,
    COPY_GROOVE_ACC_CANVAS,
    COPY_GROOVE_BIND,
    COPY_GROOVE_UNBIND,
    COPY_GROOVE_COMMIT,
    COPY_GROOVE_TIMING,
    COPY_GROOVE_VELOCITY,
    COPY_GROOVE_DURATION,
    COPY_GROOVE_HUMANIZE_ON,
    COPY_GROOVE_HUMANIZE_OFF,
    COPY_GROOVE_STATUS_READY,
    COPY_GROOVE_NO_CLIP,
    COPY_SLICING_TITLE,
    COPY_SLICING_SUBTITLE,
    COPY_SLICING_ACC_ROOT,
    COPY_SLICING_ACC_CANVAS,
    COPY_SLICING_AUTO_SLICE,
    COPY_SLICING_CLEAR,
    COPY_SLICING_TO_DRUM_PAD,
    COPY_SLICING_ZERO_CROSS_ON,
    COPY_SLICING_ZERO_CROSS_OFF,
    COPY_SLICING_SENSITIVITY,
    COPY_SLICING_DIVISIONS,
    COPY_SLICING_STATUS_READY,
    COPY_SLICING_NO_AUDIO_CLIP,
    COPY_TAB_STEP_SEQ,
    COPY_TAB_MIDI_FX,
    COPY_TAB_GROOVE_POOL,
    COPY_TAB_AUDIO_SLICING,
];

pub const fn groove_grid_label(grid: GrooveGrid) -> &'static str {
    match grid {
        GrooveGrid::Eighth => "八分网格",
        GrooveGrid::Sixteenth => "十六分网格",
        GrooveGrid::SixteenthTriplet => "十六分三连音",
        GrooveGrid::ThirtySecond => "三十二分网格",
    }
}

pub fn slice_mode_label(mode: SliceMode) -> String {
    match mode {
        SliceMode::Transient { .. } => "瞬态检测".to_string(),
        SliceMode::BeatGrid { division } => match division {
            BeatGridDivision::Quarter => "四分节拍网格".to_string(),
            BeatGridDivision::Eighth => "八分节拍网格".to_string(),
            BeatGridDivision::Sixteenth => "十六分节拍网格".to_string(),
        },
        SliceMode::EqualDivisions { divisions } => format!("等分 {divisions} 段"),
    }
}

pub fn format_percent_ratio(value: f64) -> String {
    format!("{:.0}%", (value.clamp(0.0, 1.0) * 100.0).round())
}

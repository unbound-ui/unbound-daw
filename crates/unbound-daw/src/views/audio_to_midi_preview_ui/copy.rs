pub const COPY_WORKBENCH_TITLE: &str = "音频转 MIDI 与和声工作台";
pub const COPY_WORKBENCH_SUBTITLE: &str = "波形瞬态、音符叠层与和弦识别实时预览";
pub const COPY_SECTION_PREVIEW: &str = "音频转 MIDI 交互预览";
pub const COPY_SECTION_HARMONY_DOCK: &str = "和声工作台停靠面板";
pub const COPY_SECTION_CHORD_PADS: &str = "十六键和弦垫总览";
pub const COPY_SECTION_CIRCLE_OF_FIFTHS: &str = "五度圈调性与声部进行";

pub const COPY_MODE_LABEL: &str = "转换模式";
pub const COPY_MODE_DRUMS: &str = "鼓组";
pub const COPY_MODE_MELODY: &str = "旋律";
pub const COPY_MODE_HARMONY: &str = "和声";

pub const COPY_PARAM_SENSITIVITY: &str = "灵敏度";
pub const COPY_PARAM_QUANTIZE_GRID: &str = "量化网格";
pub const COPY_PARAM_QUANTIZE_STRENGTH: &str = "量化强度";
pub const COPY_PARAM_MIN_NOTE_LEN: &str = "最短音符时长";
pub const COPY_PARAM_MAX_POLYPHONY: &str = "最大复音数";

pub const COPY_GRID_OFF: &str = "关闭量化";
pub const COPY_GRID_QUARTER: &str = "四分音符";
pub const COPY_GRID_EIGHTH: &str = "八分音符";
pub const COPY_GRID_SIXTEENTH: &str = "十六分音符";
pub const COPY_GRID_EIGHTH_TRIPLET: &str = "八分三连音";
pub const COPY_GRID_SIXTEENTH_TRIPLET: &str = "十六分三连音";

pub const COPY_DRUM_KICK: &str = "底鼓";
pub const COPY_DRUM_SNARE: &str = "军鼓";
pub const COPY_DRUM_CLOSED_HIHAT: &str = "闭合踩镲";
pub const COPY_DRUM_OPEN_HIHAT: &str = "开合踩镲";
pub const COPY_DRUM_MID_TOM: &str = "中音通鼓";

pub const COPY_ROLE_TONIC: &str = "主功能";
pub const COPY_ROLE_SUBDOMINANT: &str = "下属功能";
pub const COPY_ROLE_DOMINANT: &str = "属功能";
pub const COPY_ROLE_BORROWED: &str = "色彩借用";

pub const COPY_LAYER_WAVEFORM: &str = "波形包络";
pub const COPY_LAYER_TRANSIENTS: &str = "瞬态标记";
pub const COPY_LAYER_NOTES: &str = "音符预览";
pub const COPY_LAYER_CHORDS: &str = "和弦置信度";

pub const COPY_BTN_REANALYZE: &str = "重新分析";
pub const COPY_BTN_COMMIT_MIDI: &str = "生成新 MIDI 轨道";
pub const COPY_BTN_TOGGLE_DOCK_OPEN: &str = "收起和声面板";
pub const COPY_BTN_TOGGLE_DOCK_CLOSED: &str = "展开和声面板";
pub const COPY_BTN_DEC: &str = "减小";
pub const COPY_BTN_INC: &str = "增大";

pub const COPY_STATUS_READY: &str = "分析完成，可调节参数或一键落轨";
pub const COPY_STATUS_REANALYZED: &str = "已按最新参数重新分析音频素材";
pub const COPY_STATUS_COMMITTED_PREFIX: &str = "已生成新 MIDI 轨道";
pub const COPY_LABEL_CONFIDENCE: &str = "置信度";
pub const COPY_LABEL_CHORD_RIBBON: &str = "识别和弦与置信度";
pub const COPY_LABEL_TRANSIENT_LEGEND: &str = "瞬态图例";
pub const COPY_LABEL_VOICE_LEADING: &str = "平滑声部连接";
pub const COPY_LABEL_PLAY_MODE_BLOCK: &str = "柱式";
pub const COPY_LABEL_PLAY_MODE_ARP: &str = "琶音";
pub const COPY_LABEL_PLAY_MODE_STRUM: &str = "扫弦";
pub const COPY_LABEL_PLAY_MODE_RHYTHM: &str = "节奏型";

pub const COPY_ACC_WORKBENCH_ROOT: &str = "音频转 MIDI 与和声组合工作台";
pub const COPY_ACC_PREVIEW_CANVAS: &str = "波形包络、鼓组瞬态、音符预览块与和弦置信度画布";
pub const COPY_ACC_HARMONY_DOCK_CANVAS: &str = "十六键和弦垫与五度圈调性总览画布";
pub const COPY_ACC_REANALYZE: &str = "按照当前灵敏度与量化参数重新分析音频";
pub const COPY_ACC_COMMIT_MIDI: &str = "将当前预览音符一键生成新的 MIDI 轨道";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WORKBENCH_TITLE,
    COPY_WORKBENCH_SUBTITLE,
    COPY_SECTION_PREVIEW,
    COPY_SECTION_HARMONY_DOCK,
    COPY_SECTION_CHORD_PADS,
    COPY_SECTION_CIRCLE_OF_FIFTHS,
    COPY_MODE_LABEL,
    COPY_MODE_DRUMS,
    COPY_MODE_MELODY,
    COPY_MODE_HARMONY,
    COPY_PARAM_SENSITIVITY,
    COPY_PARAM_QUANTIZE_GRID,
    COPY_PARAM_QUANTIZE_STRENGTH,
    COPY_PARAM_MIN_NOTE_LEN,
    COPY_PARAM_MAX_POLYPHONY,
    COPY_GRID_OFF,
    COPY_GRID_QUARTER,
    COPY_GRID_EIGHTH,
    COPY_GRID_SIXTEENTH,
    COPY_GRID_EIGHTH_TRIPLET,
    COPY_GRID_SIXTEENTH_TRIPLET,
    COPY_DRUM_KICK,
    COPY_DRUM_SNARE,
    COPY_DRUM_CLOSED_HIHAT,
    COPY_DRUM_OPEN_HIHAT,
    COPY_DRUM_MID_TOM,
    COPY_ROLE_TONIC,
    COPY_ROLE_SUBDOMINANT,
    COPY_ROLE_DOMINANT,
    COPY_ROLE_BORROWED,
    COPY_LAYER_WAVEFORM,
    COPY_LAYER_TRANSIENTS,
    COPY_LAYER_NOTES,
    COPY_LAYER_CHORDS,
    COPY_BTN_REANALYZE,
    COPY_BTN_COMMIT_MIDI,
    COPY_BTN_TOGGLE_DOCK_OPEN,
    COPY_BTN_TOGGLE_DOCK_CLOSED,
    COPY_BTN_DEC,
    COPY_BTN_INC,
    COPY_STATUS_READY,
    COPY_STATUS_REANALYZED,
    COPY_STATUS_COMMITTED_PREFIX,
    COPY_LABEL_CONFIDENCE,
    COPY_LABEL_CHORD_RIBBON,
    COPY_LABEL_TRANSIENT_LEGEND,
    COPY_LABEL_VOICE_LEADING,
    COPY_LABEL_PLAY_MODE_BLOCK,
    COPY_LABEL_PLAY_MODE_ARP,
    COPY_LABEL_PLAY_MODE_STRUM,
    COPY_LABEL_PLAY_MODE_RHYTHM,
    COPY_ACC_WORKBENCH_ROOT,
    COPY_ACC_PREVIEW_CANVAS,
    COPY_ACC_HARMONY_DOCK_CANVAS,
    COPY_ACC_REANALYZE,
    COPY_ACC_COMMIT_MIDI,
];

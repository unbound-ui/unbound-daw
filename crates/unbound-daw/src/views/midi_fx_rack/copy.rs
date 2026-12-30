use unbound_daw_core::midi_fx::{
    ArpMode, ChordPreset, MidiFxKind, PitchClass, ScaleSnapMode, ScaleType, StrumDirection,
    SyncRate, VelocityCurveMode,
};

pub const COPY_PANEL_TITLE: &str = "MIDI 效果器机架";
pub const COPY_PANEL_SUBTITLE: &str = "实时串行 MIDI 处理器链";
pub const COPY_ACC_PANEL_ROOT: &str = "MIDI 效果器机架面板";
pub const COPY_ACC_SIGNAL_CANVAS: &str = "MIDI 信号流示意图";
pub const COPY_GLOBAL_ACTIVE: &str = "机架已启用";
pub const COPY_GLOBAL_BYPASSED: &str = "机架已旁通";
pub const COPY_PRINT_TO_CLIP: &str = "烘焙为 MIDI 片段";
pub const COPY_CLEAR_RACK: &str = "清空机架";
pub const COPY_ADD_TOOLBAR_TITLE: &str = "添加效果器";
pub const COPY_EMPTY_RACK_HINT: &str = "当前轨道尚未插入 MIDI 效果器，点击上方按钮添加。";
pub const COPY_SLOT_ACTIVE: &str = "启用";
pub const COPY_SLOT_BYPASSED: &str = "旁通";
pub const COPY_SLOT_MOVE_UP: &str = "上移";
pub const COPY_SLOT_MOVE_DOWN: &str = "下移";
pub const COPY_SLOT_COLLAPSE: &str = "折叠";
pub const COPY_SLOT_EXPAND: &str = "展开";
pub const COPY_SLOT_REMOVE: &str = "移除";
pub const COPY_THEME_DARK: &str = "深色";
pub const COPY_THEME_LIGHT: &str = "浅色";
pub const COPY_STATUS_READY: &str = "MIDI 效果器机架就绪";

pub const COPY_PARAM_MODE: &str = "模式";
pub const COPY_PARAM_OCTAVES: &str = "八度跨度";
pub const COPY_PARAM_RATE: &str = "节拍速率";
pub const COPY_PARAM_GATE: &str = "门限占比";
pub const COPY_PARAM_HOLD: &str = "保持延音";
pub const COPY_PARAM_SWING: &str = "摇摆偏移";
pub const COPY_PARAM_CHORD_PRESET: &str = "和弦类型";
pub const COPY_PARAM_INVERSION: &str = "和弦转位";
pub const COPY_PARAM_STRUM: &str = "扫弦错峰";
pub const COPY_PARAM_STRUM_DIR: &str = "扫弦方向";
pub const COPY_PARAM_DECAY: &str = "力度衰减";
pub const COPY_PARAM_ROOT: &str = "主音根音";
pub const COPY_PARAM_SCALE: &str = "目标音阶";
pub const COPY_PARAM_SNAP_MODE: &str = "吸附策略";
pub const COPY_PARAM_TRIPLET: &str = "三连音";
pub const COPY_PARAM_SLOPE: &str = "力度斜率";
pub const COPY_PARAM_MAX_REPEATS: &str = "连发次数";
pub const COPY_PARAM_CURVE_MODE: &str = "曲线形态";
pub const COPY_PARAM_CURVE_AMOUNT: &str = "弯曲程度";
pub const COPY_PARAM_FIXED_VEL: &str = "固定力度";
pub const COPY_PARAM_OUT_MIN: &str = "输出下限";
pub const COPY_PARAM_OUT_MAX: &str = "输出上限";
pub const COPY_PARAM_RANDOMIZE: &str = "人性化随机";
pub const COPY_SWITCH_ON: &str = "开启";
pub const COPY_SWITCH_OFF: &str = "关闭";
pub const COPY_REPEAT_UNLIMITED: &str = "持续";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_SIGNAL_CANVAS,
    COPY_GLOBAL_ACTIVE,
    COPY_GLOBAL_BYPASSED,
    COPY_PRINT_TO_CLIP,
    COPY_CLEAR_RACK,
    COPY_ADD_TOOLBAR_TITLE,
    COPY_EMPTY_RACK_HINT,
    COPY_SLOT_ACTIVE,
    COPY_SLOT_BYPASSED,
    COPY_SLOT_MOVE_UP,
    COPY_SLOT_MOVE_DOWN,
    COPY_SLOT_COLLAPSE,
    COPY_SLOT_EXPAND,
    COPY_SLOT_REMOVE,
    COPY_THEME_DARK,
    COPY_THEME_LIGHT,
    COPY_STATUS_READY,
    COPY_PARAM_MODE,
    COPY_PARAM_OCTAVES,
    COPY_PARAM_RATE,
    COPY_PARAM_GATE,
    COPY_PARAM_HOLD,
    COPY_PARAM_SWING,
    COPY_PARAM_CHORD_PRESET,
    COPY_PARAM_INVERSION,
    COPY_PARAM_STRUM,
    COPY_PARAM_STRUM_DIR,
    COPY_PARAM_DECAY,
    COPY_PARAM_ROOT,
    COPY_PARAM_SCALE,
    COPY_PARAM_SNAP_MODE,
    COPY_PARAM_TRIPLET,
    COPY_PARAM_SLOPE,
    COPY_PARAM_MAX_REPEATS,
    COPY_PARAM_CURVE_MODE,
    COPY_PARAM_CURVE_AMOUNT,
    COPY_PARAM_FIXED_VEL,
    COPY_PARAM_OUT_MIN,
    COPY_PARAM_OUT_MAX,
    COPY_PARAM_RANDOMIZE,
    COPY_SWITCH_ON,
    COPY_SWITCH_OFF,
    COPY_REPEAT_UNLIMITED,
    "琶音器",
    "和弦生成器",
    "音阶锁定",
    "音符连发",
    "力度曲线",
];

pub const fn effect_kind_label(kind: MidiFxKind) -> &'static str {
    match kind {
        MidiFxKind::Arpeggiator => "琶音器",
        MidiFxKind::ChordTrigger => "和弦生成器",
        MidiFxKind::ScaleQuantizer => "音阶锁定",
        MidiFxKind::NoteRepeat => "音符连发",
        MidiFxKind::VelocityCurve => "力度曲线",
    }
}

pub const fn arp_mode_label(mode: ArpMode) -> &'static str {
    match mode {
        ArpMode::Up => "上行",
        ArpMode::Down => "下行",
        ArpMode::UpDown => "上下往返",
        ArpMode::DownUp => "下上往返",
        ArpMode::AsPlayed => "按键顺序",
        ArpMode::Random => "随机步进",
    }
}

pub const fn sync_rate_label(rate: SyncRate) -> &'static str {
    match rate {
        SyncRate::Quarter => "四分音符",
        SyncRate::QuarterTriplet => "四分三连音",
        SyncRate::Eighth => "八分音符",
        SyncRate::EighthTriplet => "八分三连音",
        SyncRate::Sixteenth => "十六分音符",
        SyncRate::SixteenthTriplet => "十六分三连音",
        SyncRate::ThirtySecond => "三十二分音符",
        SyncRate::ThirtySecondTriplet => "三十二分三连音",
    }
}

pub const fn chord_preset_label(preset: ChordPreset) -> &'static str {
    match preset {
        ChordPreset::MajorTriad => "大三和弦",
        ChordPreset::MinorTriad => "小三和弦",
        ChordPreset::AugmentedTriad => "增三和弦",
        ChordPreset::DiminishedTriad => "减三和弦",
        ChordPreset::MajorSeventh => "大七和弦",
        ChordPreset::MinorSeventh => "小七和弦",
        ChordPreset::DominantSeventh => "属七和弦",
        ChordPreset::Sus2 => "挂二和弦",
        ChordPreset::Sus4 => "挂四和弦",
        ChordPreset::Custom => "自定义和弦",
    }
}

pub const fn strum_direction_label(dir: StrumDirection) -> &'static str {
    match dir {
        StrumDirection::Up => "由低到高",
        StrumDirection::Down => "由高到低",
        StrumDirection::Alternate => "交替往返",
    }
}

pub const fn pitch_class_label(pc: PitchClass) -> &'static str {
    match pc {
        PitchClass::C => "C",
        PitchClass::CSharp => "C#",
        PitchClass::D => "D",
        PitchClass::DSharp => "D#",
        PitchClass::E => "E",
        PitchClass::F => "F",
        PitchClass::FSharp => "F#",
        PitchClass::G => "G",
        PitchClass::GSharp => "G#",
        PitchClass::A => "A",
        PitchClass::ASharp => "A#",
        PitchClass::B => "B",
    }
}

pub const fn scale_type_label(scale: ScaleType) -> &'static str {
    match scale {
        ScaleType::Major => "自然大调",
        ScaleType::NaturalMinor => "自然小调",
        ScaleType::HarmonicMinor => "和声小调",
        ScaleType::MelodicMinor => "旋律小调",
        ScaleType::Dorian => "多利亚调式",
        ScaleType::Mixolydian => "混合利底亚调式",
        ScaleType::MajorPentatonic => "大调五声",
        ScaleType::MinorPentatonic => "小调五声",
        ScaleType::Blues => "布鲁斯音阶",
        ScaleType::Chromatic => "半音阶",
    }
}

pub const fn scale_snap_mode_label(mode: ScaleSnapMode) -> &'static str {
    match mode {
        ScaleSnapMode::Nearest => "就近吸附",
        ScaleSnapMode::SnapUp => "向上吸附",
        ScaleSnapMode::SnapDown => "向下吸附",
        ScaleSnapMode::DropOutOfScale => "过滤音阶外音符",
    }
}

pub const fn velocity_curve_mode_label(mode: VelocityCurveMode) -> &'static str {
    match mode {
        VelocityCurveMode::Linear => "线性",
        VelocityCurveMode::Exponential => "指数",
        VelocityCurveMode::SCurve => "S 型曲线",
        VelocityCurveMode::Fixed => "固定力度",
    }
}

pub fn format_percent(ratio: f64) -> String {
    format!("{:.0}%", (ratio * 100.0).round())
}

pub fn format_signed_percent(ratio: f64) -> String {
    format!("{:+.0}%", (ratio * 100.0).round())
}

pub fn format_slot_count_badge(active: usize, total: usize, max: usize) -> String {
    format!("启用 {active} / {total}（上限 {max}）")
}

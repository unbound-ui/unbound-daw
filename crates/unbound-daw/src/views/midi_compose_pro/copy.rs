use unbound_daw_core::midi_compose_pro::{
    ChordInversionDirection, ClipEditRole, ForceScaleDirection, ScaleKind, ScaleLockMode,
    StrumCurve, StrumDirection, TimeScaleMode,
};

pub const COPY_PANEL_TITLE: &str = "钢琴卷帘高阶创作工作台";
pub const COPY_PANEL_SUBTITLE: &str =
    "调式锁防跑调、扫弦人性化实时预览与多片段幽灵音符同屏协同编辑";
pub const COPY_STATUS_READY: &str = "已就绪，可绘制或批量塑形音符";
pub const COPY_STATUS_SCALE_UPDATED: &str = "已更新调式锁与音阶折叠模式";
pub const COPY_STATUS_FORCE_SCALE_APPLIED: &str = "已将音符一键归入当前音阶";
pub const COPY_STATUS_HUMANIZE_APPLIED: &str = "已按固定种子应用人性化微调";
pub const COPY_STATUS_STRUM_APPLIED: &str = "已应用吉他与钢琴扫弦延迟";
pub const COPY_STATUS_LEGATO_APPLIED: &str = "已执行一键连音对齐";
pub const COPY_STATUS_CLEANUP_APPLIED: &str = "已清理同音高重叠与误触音符";
pub const COPY_STATUS_JOINT_EDIT_APPLIED: &str = "已完成多片段联合移调与平移";
pub const COPY_STATUS_PREVIEW_TOGGLED: &str = "已切换实时预览浮层";
pub const COPY_STATUS_ROLE_UPDATED: &str = "已切换轨道协同编辑与幽灵参考状态";

pub const COPY_SECTION_SCALE: &str = "调式锁与音阶折叠";
pub const COPY_SECTION_TRANSFORMS: &str = "高阶乐理与手感工具";
pub const COPY_SECTION_PREVIEW: &str = "扫弦与人性化实时预览";
pub const COPY_SECTION_MULTI_CLIP: &str = "多片段同屏编辑与幽灵音符";

pub const COPY_LABEL_ROOT: &str = "主音";
pub const COPY_LABEL_SCALE: &str = "调式";
pub const COPY_LABEL_MODE: &str = "锁定模式";
pub const COPY_LABEL_FORCE_DIR: &str = "归调策略";
pub const COPY_LABEL_GHOST_OPACITY: &str = "幽灵透明度";
pub const COPY_LABEL_SEED: &str = "固定种子";
pub const COPY_LABEL_TIMING_JITTER: &str = "时间微偏移";
pub const COPY_LABEL_VELOCITY_JITTER: &str = "力度抖动";
pub const COPY_LABEL_STRUM_STEP: &str = "扫弦步进";
pub const COPY_LABEL_STRUM_DIR: &str = "扫弦方向";
pub const COPY_LABEL_STRUM_CURVE: &str = "扫弦曲线";
pub const COPY_LABEL_VEL_SLOPE: &str = "力度斜坡";

pub const COPY_BTN_FORCE_SCALE: &str = "归入音阶";
pub const COPY_BTN_HUMANIZE: &str = "人性化微调";
pub const COPY_BTN_STRUM: &str = "应用扫弦";
pub const COPY_BTN_LEGATO: &str = "一键连音对齐";
pub const COPY_BTN_CLEANUP: &str = "清理重叠音";
pub const COPY_BTN_TIME_DOUBLE: &str = "时值倍增";
pub const COPY_BTN_TIME_HALVE: &str = "时值减半";
pub const COPY_BTN_REVERSE: &str = "水平反转";
pub const COPY_BTN_INVERT_UP: &str = "和弦向上转位";
pub const COPY_BTN_INVERT_DOWN: &str = "和弦向下转位";
pub const COPY_BTN_JOINT_TRANSPOSE_UP: &str = "多片段升半音";
pub const COPY_BTN_JOINT_TRANSPOSE_DOWN: &str = "多片段降半音";
pub const COPY_BTN_PREVIEW_NONE: &str = "关闭预览";
pub const COPY_BTN_PREVIEW_STRUM: &str = "预览扫弦";
pub const COPY_BTN_PREVIEW_HUMANIZE: &str = "预览人性化";
pub const COPY_BTN_PREVIEW_LEGATO: &str = "预览连音";

pub const COPY_ACC_CANVAS: &str = "钢琴卷帘高阶创作与多轨幽灵音符画布";
pub const COPY_ACC_TOOLBAR: &str = "调式锁与高阶创作工具栏";
pub const COPY_ACC_PREVIEW_CARD: &str = "扫弦与人性化实时预览控制浮层";
pub const COPY_ACC_TRACK_LIST: &str = "多片段轨道编辑角色列表";

pub const COPY_MODE_OFF: &str = "关闭调式锁";
pub const COPY_MODE_HIGHLIGHT: &str = "调式高亮";
pub const COPY_MODE_SNAP: &str = "强制吸附";
pub const COPY_MODE_FOLD: &str = "仅显示调内音";

pub const COPY_DIR_NEAREST: &str = "就近优先";
pub const COPY_DIR_UP: &str = "向上取整";
pub const COPY_DIR_DOWN: &str = "向下取整";

pub const COPY_STRUM_UP: &str = "由低到高";
pub const COPY_STRUM_DOWN: &str = "由高到低";
pub const COPY_STRUM_ALT: &str = "交替扫弦";
pub const COPY_STRUM_CENTER: &str = "由中向外";

pub const COPY_CURVE_LINEAR: &str = "线性均匀";
pub const COPY_CURVE_ACCEL: &str = "渐快加速";
pub const COPY_CURVE_DECEL: &str = "渐慢舒缓";

pub const COPY_ROLE_EDITABLE: &str = "协同可编辑";
pub const COPY_ROLE_GHOST: &str = "幽灵参考轨";
pub const COPY_ROLE_HIDDEN: &str = "已隐藏";

pub const COPY_LEGEND_PRIMARY: &str = "当前主编辑片段";
pub const COPY_LEGEND_COLLAB: &str = "协同可编辑片段";
pub const COPY_LEGEND_GHOST: &str = "他轨幽灵参考音符";
pub const COPY_LEGEND_PREVIEW: &str = "扫弦与人性化实时预览";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_STATUS_READY,
    COPY_STATUS_SCALE_UPDATED,
    COPY_STATUS_FORCE_SCALE_APPLIED,
    COPY_STATUS_HUMANIZE_APPLIED,
    COPY_STATUS_STRUM_APPLIED,
    COPY_STATUS_LEGATO_APPLIED,
    COPY_STATUS_CLEANUP_APPLIED,
    COPY_STATUS_JOINT_EDIT_APPLIED,
    COPY_STATUS_PREVIEW_TOGGLED,
    COPY_STATUS_ROLE_UPDATED,
    COPY_SECTION_SCALE,
    COPY_SECTION_TRANSFORMS,
    COPY_SECTION_PREVIEW,
    COPY_SECTION_MULTI_CLIP,
    COPY_LABEL_ROOT,
    COPY_LABEL_SCALE,
    COPY_LABEL_MODE,
    COPY_LABEL_FORCE_DIR,
    COPY_LABEL_GHOST_OPACITY,
    COPY_LABEL_SEED,
    COPY_LABEL_TIMING_JITTER,
    COPY_LABEL_VELOCITY_JITTER,
    COPY_LABEL_STRUM_STEP,
    COPY_LABEL_STRUM_DIR,
    COPY_LABEL_STRUM_CURVE,
    COPY_LABEL_VEL_SLOPE,
    COPY_BTN_FORCE_SCALE,
    COPY_BTN_HUMANIZE,
    COPY_BTN_STRUM,
    COPY_BTN_LEGATO,
    COPY_BTN_CLEANUP,
    COPY_BTN_TIME_DOUBLE,
    COPY_BTN_TIME_HALVE,
    COPY_BTN_REVERSE,
    COPY_BTN_INVERT_UP,
    COPY_BTN_INVERT_DOWN,
    COPY_BTN_JOINT_TRANSPOSE_UP,
    COPY_BTN_JOINT_TRANSPOSE_DOWN,
    COPY_BTN_PREVIEW_NONE,
    COPY_BTN_PREVIEW_STRUM,
    COPY_BTN_PREVIEW_HUMANIZE,
    COPY_BTN_PREVIEW_LEGATO,
    COPY_ACC_CANVAS,
    COPY_ACC_TOOLBAR,
    COPY_ACC_PREVIEW_CARD,
    COPY_ACC_TRACK_LIST,
    COPY_MODE_OFF,
    COPY_MODE_HIGHLIGHT,
    COPY_MODE_SNAP,
    COPY_MODE_FOLD,
    COPY_DIR_NEAREST,
    COPY_DIR_UP,
    COPY_DIR_DOWN,
    COPY_STRUM_UP,
    COPY_STRUM_DOWN,
    COPY_STRUM_ALT,
    COPY_STRUM_CENTER,
    COPY_CURVE_LINEAR,
    COPY_CURVE_ACCEL,
    COPY_CURVE_DECEL,
    COPY_ROLE_EDITABLE,
    COPY_ROLE_GHOST,
    COPY_ROLE_HIDDEN,
    COPY_LEGEND_PRIMARY,
    COPY_LEGEND_COLLAB,
    COPY_LEGEND_GHOST,
    COPY_LEGEND_PREVIEW,
];

const ROOT_LABELS: [&str; 12] = [
    "C 调", "C# 调", "D 调", "D# 调", "E 调", "F 调", "F# 调", "G 调", "G# 调", "A 调", "A# 调",
    "B 调",
];

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

pub fn root_pitch_label(root_pc: u8) -> &'static str {
    ROOT_LABELS[usize::from(root_pc % 12)]
}

pub fn format_pitch_label(pitch: u8) -> String {
    let name = NOTE_NAMES[usize::from(pitch % 12)];
    let octave = i32::from(pitch / 12) - 1;
    format!("{name}{octave}")
}

pub const fn scale_kind_label(scale: ScaleKind) -> &'static str {
    match scale {
        ScaleKind::Chromatic => "半音阶",
        ScaleKind::Major => "自然大调",
        ScaleKind::NaturalMinor => "自然小调",
        ScaleKind::HarmonicMinor => "和声小调",
        ScaleKind::MelodicMinor => "旋律小调",
        ScaleKind::Dorian => "多利亚调式",
        ScaleKind::Phrygian => "弗里吉亚调式",
        ScaleKind::Lydian => "利底亚调式",
        ScaleKind::Mixolydian => "混合利底亚调式",
        ScaleKind::Locrian => "洛克里亚调式",
        ScaleKind::PentatonicMajor => "大调五声音阶",
        ScaleKind::PentatonicMinor => "小调五声音阶",
        ScaleKind::Blues => "布鲁斯音阶",
        ScaleKind::WholeTone => "全音阶",
        ScaleKind::DiminishedHalfWhole => "半全减音阶",
        ScaleKind::DiminishedWholeHalf => "全半减音阶",
        ScaleKind::HarmonicMajor => "和声大调",
        ScaleKind::DoubleHarmonic => "双和声调式",
        ScaleKind::PhrygianDominant => "弗里吉亚属音阶",
        ScaleKind::LydianDominant => "利底亚属音阶",
        ScaleKind::HungarianMinor => "匈牙利小调",
        ScaleKind::Hirajoshi => "日本平调子",
        ScaleKind::InSen => "日本阴旋",
        ScaleKind::ChineseGong => "中国宫调",
        ScaleKind::Custom(_) => "自定义音阶",
    }
}

pub const fn scale_lock_mode_label(mode: ScaleLockMode) -> &'static str {
    match mode {
        ScaleLockMode::Off => COPY_MODE_OFF,
        ScaleLockMode::HighlightOnly => COPY_MODE_HIGHLIGHT,
        ScaleLockMode::SnapToScale => COPY_MODE_SNAP,
        ScaleLockMode::FoldInScale => COPY_MODE_FOLD,
    }
}

pub const fn force_direction_label(dir: ForceScaleDirection) -> &'static str {
    match dir {
        ForceScaleDirection::Nearest => COPY_DIR_NEAREST,
        ForceScaleDirection::Up => COPY_DIR_UP,
        ForceScaleDirection::Down => COPY_DIR_DOWN,
    }
}

pub const fn strum_direction_label(dir: StrumDirection) -> &'static str {
    match dir {
        StrumDirection::Up => COPY_STRUM_UP,
        StrumDirection::Down => COPY_STRUM_DOWN,
        StrumDirection::Alternate => COPY_STRUM_ALT,
        StrumDirection::CenterOut => COPY_STRUM_CENTER,
    }
}

pub const fn strum_curve_label(curve: StrumCurve) -> &'static str {
    match curve {
        StrumCurve::Linear => COPY_CURVE_LINEAR,
        StrumCurve::Accelerate => COPY_CURVE_ACCEL,
        StrumCurve::Decelerate => COPY_CURVE_DECEL,
    }
}

pub const fn clip_role_label(role: ClipEditRole) -> &'static str {
    match role {
        ClipEditRole::Editable => COPY_ROLE_EDITABLE,
        ClipEditRole::GhostReference => COPY_ROLE_GHOST,
        ClipEditRole::Hidden => COPY_ROLE_HIDDEN,
    }
}

pub const fn time_scale_label(mode: TimeScaleMode) -> &'static str {
    match mode {
        TimeScaleMode::Double => COPY_BTN_TIME_DOUBLE,
        TimeScaleMode::Halve => COPY_BTN_TIME_HALVE,
    }
}

pub const fn chord_inversion_label(dir: ChordInversionDirection) -> &'static str {
    match dir {
        ChordInversionDirection::Up => COPY_BTN_INVERT_UP,
        ChordInversionDirection::Down => COPY_BTN_INVERT_DOWN,
    }
}

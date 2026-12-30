use crate::views::mod_fx_routing_console_ui::state::{
    ConsoleColorMode, ConsoleModInsertion, ConsoleModKind, MODFX_CONSOLE_PRESET_CATEGORIES,
    MODFX_CONSOLE_PRESET_COUNT,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_ACC_ROOT: &str = "模拟染色与双级调制控制台面板";
pub const COPY_ACC_CANVAS: &str = "模拟染色、双级调制路由矩阵与侧链闪避画布";

pub const COPY_VIEW_TITLE: &str = "模拟染色与双级调制控制台";
pub const COPY_VIEW_SUBTITLE: &str = "斗链与磁带染色 · 双级路由矩阵 · 侧链闪避 · 二十四组出厂预设";

pub const COPY_SECTION_PRESET_BAR: &str = "出厂预设库";
pub const COPY_SECTION_COLOR: &str = "模拟染色与扩散";
pub const COPY_SECTION_MOD_MATRIX: &str = "双级调制路由矩阵";
pub const COPY_SECTION_DUCKING: &str = "侧链闪避";

pub const COPY_BTN_PREV_PRESET: &str = "上一预设";
pub const COPY_BTN_NEXT_PRESET: &str = "下一预设";
pub const COPY_BTN_SLOT_A: &str = "对比甲槽";
pub const COPY_BTN_SLOT_B: &str = "对比乙槽";
pub const COPY_BTN_COPY_A_TO_B: &str = "复制到乙";
pub const COPY_BTN_DRY_WET_LOCK: &str = "干湿锁定";
pub const COPY_BTN_DRY_WET_UNLOCK: &str = "干湿随动";
pub const COPY_BTN_BYPASS_ON: &str = "已旁路";
pub const COPY_BTN_BYPASS_OFF: &str = "处理中";

pub const COPY_COLOR_CLEAN: &str = "数字透明";
pub const COPY_COLOR_BBD: &str = "斗链模拟";
pub const COPY_COLOR_TAPE: &str = "磁带回声";
pub const COPY_COLOR_TUBE: &str = "电子管过载";

pub const COPY_PARAM_DRIVE: &str = "饱和激励";
pub const COPY_PARAM_WOW: &str = "慢速抖晃";
pub const COPY_PARAM_FLUTTER: &str = "高频颤动";
pub const COPY_PARAM_TAPE_AGE: &str = "磁带老化";
pub const COPY_PARAM_DIFFUSION: &str = "反馈扩散";
pub const COPY_PARAM_STEREO_WIDTH: &str = "立体声宽度";
pub const COPY_PARAM_DRY_WET: &str = "干湿混合";
pub const COPY_CURVE_TITLE: &str = "非线性染色传输曲线";

pub const COPY_MOD_KIND_BYPASS: &str = "直通";
pub const COPY_MOD_KIND_PHASER: &str = "全通移相";
pub const COPY_MOD_KIND_CHORUS: &str = "维度合唱";
pub const COPY_MOD_KIND_FLANGER: &str = "通零镶边";

pub const COPY_INS_PRE_DELAY: &str = "延迟前";
pub const COPY_INS_IN_FEEDBACK: &str = "反馈环内";
pub const COPY_INS_POST_DELAY: &str = "延迟后";

pub const COPY_FLOW_INPUT: &str = "输入";
pub const COPY_FLOW_DELAY_CORE: &str = "多抽头延迟核";
pub const COPY_FLOW_OUTPUT: &str = "输出";

pub const COPY_STAGE_ONE: &str = "一级调制";
pub const COPY_STAGE_TWO: &str = "二级调制";
pub const COPY_STAGE_ON: &str = "开启";
pub const COPY_STAGE_OFF: &str = "关闭";
pub const COPY_SYNC_TEMPO: &str = "节拍同步";
pub const COPY_SYNC_FREE: &str = "自由速率";
pub const COPY_THRU_ZERO_ON: &str = "通零开";
pub const COPY_THRU_ZERO_OFF: &str = "通零关";
pub const COPY_PARAM_MOD_DEPTH: &str = "调制深度";
pub const COPY_PARAM_MOD_FEEDBACK: &str = "调制反馈";

pub const COPY_DUCK_ENABLED: &str = "闪避开启";
pub const COPY_DUCK_DISABLED: &str = "闪避关闭";
pub const COPY_DUCK_INTERNAL: &str = "内部干声";
pub const COPY_DUCK_EXTERNAL: &str = "外部侧链";
pub const COPY_PARAM_THRESHOLD: &str = "触发门限";
pub const COPY_PARAM_RATIO: &str = "压低比率";
pub const COPY_PARAM_MAX_DEPTH: &str = "最大压低";
pub const COPY_PARAM_ATTACK: &str = "起音时间";
pub const COPY_PARAM_RELEASE: &str = "释音时间";
pub const COPY_METER_TITLE: &str = "实时闪避增益衰减";

pub const COPY_PRESET_CATEGORIES: [&str; MODFX_CONSOLE_PRESET_CATEGORIES] = [
    "经典模拟",
    "磁带回声",
    "空间合唱",
    "动态移相",
    "通零镶边",
    "律动闪避",
];

pub const COPY_FACTORY_PRESETS: [&str; MODFX_CONSOLE_PRESET_COUNT] = [
    "复古斗链暖声延迟",
    "经典摇滚电子管回声",
    "双级模拟宽声场",
    "柔和低通吉他尾音",
    "老式盘式磁带回声",
    "轻度抖晃人声空间",
    "老化磁头暗色反馈",
    "电影感慢速磁带扩散",
    "八十年代维度宽合唱",
    "立体声丝绒铺底扩散",
    "梦幻电钢琴交叉合唱",
    "环绕声场双级延迟",
    "十二级丝滑反馈移相",
    "延迟前律动全通移相",
    "迷幻合成器双级移相",
    "低频稳态反馈移相",
    "通零喷气立体声镶边",
    "金属质感反馈环镶边",
    "轻盈人声微幅镶边",
    "宽阔扫频延迟后镶边",
    "人声清晰自动闪避",
    "底鼓外部侧链抽吸",
    "主奏吉他洁净闪避尾音",
    "鼓组律动空间闪避",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_SECTION_PRESET_BAR,
    COPY_SECTION_COLOR,
    COPY_SECTION_MOD_MATRIX,
    COPY_SECTION_DUCKING,
    COPY_BTN_PREV_PRESET,
    COPY_BTN_NEXT_PRESET,
    COPY_BTN_SLOT_A,
    COPY_BTN_SLOT_B,
    COPY_BTN_COPY_A_TO_B,
    COPY_BTN_DRY_WET_LOCK,
    COPY_BTN_DRY_WET_UNLOCK,
    COPY_BTN_BYPASS_ON,
    COPY_BTN_BYPASS_OFF,
    COPY_COLOR_CLEAN,
    COPY_COLOR_BBD,
    COPY_COLOR_TAPE,
    COPY_COLOR_TUBE,
    COPY_PARAM_DRIVE,
    COPY_PARAM_WOW,
    COPY_PARAM_FLUTTER,
    COPY_PARAM_TAPE_AGE,
    COPY_PARAM_DIFFUSION,
    COPY_PARAM_STEREO_WIDTH,
    COPY_PARAM_DRY_WET,
    COPY_CURVE_TITLE,
    COPY_MOD_KIND_BYPASS,
    COPY_MOD_KIND_PHASER,
    COPY_MOD_KIND_CHORUS,
    COPY_MOD_KIND_FLANGER,
    COPY_INS_PRE_DELAY,
    COPY_INS_IN_FEEDBACK,
    COPY_INS_POST_DELAY,
    COPY_FLOW_INPUT,
    COPY_FLOW_DELAY_CORE,
    COPY_FLOW_OUTPUT,
    COPY_STAGE_ONE,
    COPY_STAGE_TWO,
    COPY_STAGE_ON,
    COPY_STAGE_OFF,
    COPY_SYNC_TEMPO,
    COPY_SYNC_FREE,
    COPY_THRU_ZERO_ON,
    COPY_THRU_ZERO_OFF,
    COPY_PARAM_MOD_DEPTH,
    COPY_PARAM_MOD_FEEDBACK,
    COPY_DUCK_ENABLED,
    COPY_DUCK_DISABLED,
    COPY_DUCK_INTERNAL,
    COPY_DUCK_EXTERNAL,
    COPY_PARAM_THRESHOLD,
    COPY_PARAM_RATIO,
    COPY_PARAM_MAX_DEPTH,
    COPY_PARAM_ATTACK,
    COPY_PARAM_RELEASE,
    COPY_METER_TITLE,
];

#[must_use]
pub const fn theme_name_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => "深色工作室",
        DawThemeId::Light => "浅色工作室",
        DawThemeId::WarmAnalog => "暖模拟",
        DawThemeId::HighContrast => "高对比度",
    }
}

#[must_use]
pub const fn color_mode_zh(mode: ConsoleColorMode) -> &'static str {
    match mode {
        ConsoleColorMode::CleanDigital => COPY_COLOR_CLEAN,
        ConsoleColorMode::VintageBbd => COPY_COLOR_BBD,
        ConsoleColorMode::AnalogTape => COPY_COLOR_TAPE,
        ConsoleColorMode::TubeDrive => COPY_COLOR_TUBE,
    }
}

#[must_use]
pub const fn mod_kind_zh(kind: ConsoleModKind) -> &'static str {
    match kind {
        ConsoleModKind::Bypass => COPY_MOD_KIND_BYPASS,
        ConsoleModKind::PhaserAllpass => COPY_MOD_KIND_PHASER,
        ConsoleModKind::BbdChorusDimension => COPY_MOD_KIND_CHORUS,
        ConsoleModKind::StereoFlanger => COPY_MOD_KIND_FLANGER,
    }
}

#[must_use]
pub const fn mod_insertion_zh(insertion: ConsoleModInsertion) -> &'static str {
    match insertion {
        ConsoleModInsertion::PreDelay => COPY_INS_PRE_DELAY,
        ConsoleModInsertion::InFeedback => COPY_INS_IN_FEEDBACK,
        ConsoleModInsertion::PostDelay => COPY_INS_POST_DELAY,
    }
}

#[must_use]
pub fn preset_name_zh(preset_index: u8) -> &'static str {
    let idx = (preset_index as usize) % MODFX_CONSOLE_PRESET_COUNT;
    COPY_FACTORY_PRESETS[idx]
}

#[must_use]
pub fn preset_category_zh(category_index: u8) -> &'static str {
    let idx = (category_index as usize) % MODFX_CONSOLE_PRESET_CATEGORIES;
    COPY_PRESET_CATEGORIES[idx]
}

#[must_use]
pub fn format_header_summary_zh(
    preset_index: u8,
    active_slot_b: bool,
    color_mode: ConsoleColorMode,
    bypassed: bool,
) -> String {
    let slot = if active_slot_b { "乙槽" } else { "甲槽" };
    let num = (preset_index as usize % MODFX_CONSOLE_PRESET_COUNT) + 1;
    if bypassed {
        format!("预设 {num:02}/24 · {slot} · 已旁路")
    } else {
        format!("预设 {num:02}/24 · {slot} · {}", color_mode_zh(color_mode))
    }
}

#[must_use]
pub fn format_preset_readout_zh(preset_index: u8, category_index: u8) -> String {
    let num = (preset_index as usize % MODFX_CONSOLE_PRESET_COUNT) + 1;
    format!(
        "第 {num:02}/24 组 · {}（{}）",
        preset_name_zh(preset_index),
        preset_category_zh(category_index)
    )
}

#[must_use]
pub fn format_bbd_stages_zh(stages: u16) -> String {
    format!("斗链级数：{stages} 级")
}

#[must_use]
pub fn format_phaser_stages_zh(stages: u8) -> String {
    format!("移相 {stages} 级")
}

#[must_use]
pub fn format_db_zh(db: f32) -> String {
    format!("{db:+.1} 分贝")
}

#[must_use]
pub fn format_percent_zh(norm: f32) -> String {
    let pct = (norm * 100.0).round();
    format!("{pct:.0}%")
}

#[must_use]
pub fn format_ms_zh(ms: f32) -> String {
    format!("{ms:.0} 毫秒")
}

#[must_use]
pub fn format_ratio_zh(ratio: f32) -> String {
    format!("{ratio:.1}:1")
}

#[must_use]
pub fn format_stage_telemetry_zh(
    rate_hz: f32,
    stereo_phase_deg: f32,
    dimension_cross_mix: f32,
    mix: f32,
) -> String {
    let cross_pct = (dimension_cross_mix * 100.0).round();
    let mix_pct = (mix * 100.0).round();
    format!(
        "速率 {rate_hz:.2} 赫兹 · 相位 {stereo_phase_deg:.0} 度 · 交叉 {cross_pct:.0}% · 混合 {mix_pct:.0}%"
    )
}

#[must_use]
pub fn format_ducking_reduction_zh(reduction_db: f32) -> String {
    let clamped = reduction_db.min(0.0);
    format!("实时压低 {clamped:.1} 分贝")
}
